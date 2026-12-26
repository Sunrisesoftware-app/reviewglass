# The install test's scenarios, run inside Windows Sandbox as its user (run.ps1 starts it).
#
# Every check is a step with an expected and an observed value; a failure is written down
# and the next step runs. The report is written after every step, so a sandbox that dies
# leaves what it had seen. It installs, uninstalls and clears profiles: it refuses to run
# anywhere but in the sandbox.
#
# The functions under "the machine" are the only ones that touch it. selftest.ps1 loads
# this file with -LoadOnly, replaces them with a pretend machine in a temp folder, and
# runs every scenario against that.
#
# -LoadOnly gives nobody a way round: every function here that stops, starts, installs,
# deletes or writes anything, or looks for a real process, begins with Assert-Allowed
# (lib.ps1), which throws outside the sandbox. selftest.ps1 fails if one does not.

param(
    [string]$InDir = 'C:\rg-test\in',
    [string]$OutDir = 'C:\rg-test\out',
    [switch]$LoadOnly
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'lib.ps1')
if (-not $LoadOnly -and -not (Test-InSandbox)) {
    Write-Host 'This script installs, uninstalls and clears profiles. It runs in Windows Sandbox only: use run.ps1.'
    exit 4
}

$Port = 9222
$StartedBy = 'Explorer'

# ---- the machine ---------------------------------------------------------------------------

function Get-RegValue([string]$Key, [string]$Name) {
    $k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($Key)
    if ($null -eq $k) { return $null }
    try { , $k.GetValue($Name, $null, 'DoNotExpandEnvironmentNames') } finally { $k.Dispose() }
}

function Get-RegTable([string]$Key) {
    $k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($Key)
    if ($null -eq $k) { return $null }
    try { $t = @{}; foreach ($n in $k.GetValueNames()) { $t[$n] = $k.GetValue($n) }; $t } finally { $k.Dispose() }
}

function Get-RegChild([string]$Key) {
    $k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($Key)
    if ($null -eq $k) { return @() }
    try { $k.GetSubKeyNames() } finally { $k.Dispose() }
}

function Set-RegValue([string]$Key, [string]$Name, $Value) {
    Assert-Allowed "write HKCU\$Key"
    $k = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($Key)
    try {
        if ($Value -is [byte[]]) { $k.SetValue($Name, $Value, 'Binary') } else { $k.SetValue($Name, $Value, 'String') }
    } finally { $k.Dispose() }
}

function Remove-RegValue([string]$Key, [string]$Name) {
    Assert-Allowed "delete $Name from HKCU\$Key"
    $k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($Key, $true)
    if ($null -ne $k) { try { $k.DeleteValue($Name, $false) } finally { $k.Dispose() } }
}

function Remove-RegTree([string]$Key) { Assert-Allowed "delete HKCU\$Key"; [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree($Key, $false) }

# Run a program to its end; its exit code. The handle is taken first, or the code is lost.
function Invoke-Program([string]$Exe, [string]$Arguments, [int]$TimeoutS) {
    Assert-Allowed "run $Exe $Arguments"
    $p = Start-Process -FilePath $Exe -ArgumentList $Arguments -PassThru
    $null = $p.Handle
    if (-not $p.WaitForExit($TimeoutS * 1000)) { $p.Kill(); throw "$Exe $Arguments did not end in $TimeoutS s" }
    $p.ExitCode
}

# As a double click, a Start Menu click or Explorer does it: Explorer is the parent.
function Open-ShellItem([string]$Path) { Assert-Allowed "open $Path"; Start-Process explorer.exe -ArgumentList "`"$Path`"" }

# The same entry, with this script's own environment.
function Open-FromHere([string]$Path) { Assert-Allowed "open $Path"; Start-Process -FilePath $Path }

# As the Run key is run: the command line exactly as it stands in the registry.
function Start-CommandLine([string]$Command) { Assert-Allowed "run $Command"; [void](New-Object -ComObject WScript.Shell).Run($Command, 1, $false) }

function Get-AppProcess { Assert-Allowed 'look for ReviewGlass''s processes'; @(Get-CimInstance Win32_Process -Filter "Name='$($RG.Exe)'" | ForEach-Object { [pscustomobject]@{ Id = $_.ProcessId; Path = $_.ExecutablePath } }) }

function Get-AppWebView { Assert-Allowed 'look for ReviewGlass''s web views'; @(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -match [regex]::Escape($RG.Identifier) } | ForEach-Object { $_.ProcessId }) }

function Get-InstallerProcess {
    Assert-Allowed 'look for the installer''s processes'
    @(Get-Process | Where-Object { $_.ProcessName -match '^(ReviewGlass_.*-setup|uninstall|Au_|Un|Un_.?)$' } | ForEach-Object { $_.Id })
}

function Get-LinkInfo([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path)) { return $null }
    $l = (New-Object -ComObject WScript.Shell).CreateShortcut($Path)
    @{ Target = $l.TargetPath; Arguments = $l.Arguments; Icon = $l.IconLocation }
}

function Get-ExeVersion([string]$Path) { (Get-Item -LiteralPath $Path).VersionInfo.ProductVersion }

function Invoke-AppCommand([string]$Command, $Arguments) { Assert-Allowed "send $Command to a running ReviewGlass"; Invoke-CdpCommand $Port $Command $Arguments }

function Invoke-Collector([string]$Exe, [string]$InputText) { Assert-Allowed "run $Exe"; Invoke-WithInput $Exe '' $InputText }

function Get-WebView2Fact {
    $pv = @()
    foreach ($k in "HKLM:\SOFTWARE\WOW6432Node\$($RG.WebView2Client)", "HKCU:\Software\$($RG.WebView2Client)") {
        $v = (Get-ItemProperty -LiteralPath $k -ErrorAction SilentlyContinue).pv
        if ($v -and $v -ne '0.0.0.0') { $pv += $v }
    }
    $find = { param($n) @(Get-ChildItem -LiteralPath "${env:ProgramFiles(x86)}\Microsoft\$n\Application" -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^\d+(\.\d+){3}$' } | Sort-Object { [version]$_.Name } | ForEach-Object { $_.FullName }) }
    @{ Registered = $pv; Files = @(& $find 'EdgeWebView'); Edge = @(& $find 'Edge') }
}

# The way round MicrosoftEdge/WebView2Feedback#5697: say in the registry, where Tauri's
# installer looks, that the runtime the image already holds is there, and tell its loader.
function Register-WebView2([string]$Folder) {
    Assert-Allowed 'register WebView2 in the registry and the environment'
    $key = "HKLM:\SOFTWARE\WOW6432Node\$($RG.WebView2Client)"
    New-Item -Path $key -Force | Out-Null
    Set-ItemProperty -LiteralPath $key -Name 'pv' -Value (Split-Path $Folder -Leaf)
    [Environment]::SetEnvironmentVariable('WEBVIEW2_BROWSER_EXECUTABLE_FOLDER', $Folder, 'User')
    $env:WEBVIEW2_BROWSER_EXECUTABLE_FOLDER = $Folder
}

# The user's own environment, which Explorer takes up and hands to what it starts.
function Enable-RemoteDebugging {
    Assert-Allowed 'set an environment variable of the user'
    $v = "--remote-debugging-port=$Port --remote-allow-origins=*"
    [Environment]::SetEnvironmentVariable('WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS', $v, 'User')
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = $v
}

function Get-InstallerWindow {
    Assert-Allowed 'read the installer''s windows'
    if (-not ('RgInstallTest.Win' -as [type])) { Add-Type -TypeDefinition ([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'windows.cs'))) }
    [RgInstallTest.Win]::Of([int[]]@(Get-InstallerProcess))
}

function Send-WizardStep($Window, $Step) {
    Assert-Allowed 'press a button of the installer'
    if ($Step.Check) { [RgInstallTest.Win]::SetCheck($Step.Uncheck.Handle, $false); [RgInstallTest.Win]::SetCheck($Step.Check.Handle, $true) }
    [RgInstallTest.Win]::Press($Window.Handle, $Step.Button.Id, $Step.Button.Handle)
}

# ---- waiting and paths ------------------------------------------------------------------------

function Wait-Until([scriptblock]$Test, [int]$TimeoutS, [int]$EveryMs = 500) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($true) {
        if (& $Test) { return $true }
        if ($clock.Elapsed.TotalSeconds -ge $TimeoutS) { return $false }
        Start-Sleep -Milliseconds $EveryMs
    }
}

function New-PathTable([string]$UserHome, [string]$Local, [string]$Roaming) {
    @{
        Home      = $UserHome
        Claude    = "$UserHome\.claude"
        Settings  = "$UserHome\.claude\settings.json"
        Backup    = "$UserHome\.claude\settings.json.bak-reviewglass"
        Data      = "$UserHome\.reviewglass"
        Bin       = "$UserHome\.reviewglass\bin"
        Stall     = "$UserHome\.reviewglass\stall.log"
        Panic     = "$UserHome\.reviewglass\panic.log"
        Record    = "$UserHome\.reviewglass\integration.json"
        Reconnect = "$UserHome\.reviewglass\reconnect.json"
        Restore   = "$UserHome\.reviewglass\autostart-restore.json"
        Local     = $Local
        Roaming   = $Roaming
        Install   = "$Local\ReviewGlass"
        Config    = "$Roaming\$($RG.Identifier)\config.json"
        Web       = "$Local\$($RG.Identifier)"
        Menu      = "$Roaming\Microsoft\Windows\Start Menu\Programs"
        Desktop   = "$UserHome\Desktop"
        Work      = "$UserHome\Downloads"
    }
}

function Read-Text([string]$Path) { if (Test-Path -LiteralPath $Path) { [IO.File]::ReadAllText($Path) } else { $null } }
function Read-Line([string]$Path) { if (Test-Path -LiteralPath $Path) { @(Get-Content -LiteralPath $Path) } else { @() } }
function Write-Text([string]$Path, [string]$Text) {
    Assert-Allowed "write $Path" $Path
    New-Item -ItemType Directory -Force (Split-Path $Path) | Out-Null
    [IO.File]::WriteAllText($Path, $Text, (New-Object Text.UTF8Encoding $false))
}
function Remove-Tree([string]$Path) {
    Assert-Allowed "delete $Path" $Path
    Remove-Item -LiteralPath $Path -Recurse -Force -ErrorAction SilentlyContinue
}
function Save-Step {
    Assert-Allowed 'write the report' $OutDir
    Save-Report $script:Report $OutDir
}
function Get-Name([string]$Dir) { @(Get-ChildItem -LiteralPath $Dir -Force -ErrorAction SilentlyContinue | ForEach-Object { $_.Name }) }
function Get-Relative([string]$Dir) {
    if (-not (Test-Path -LiteralPath $Dir)) { return @() }
    $root = (Get-Item -LiteralPath $Dir -Force).FullName.TrimEnd('\')
    @(Get-ChildItem -LiteralPath $Dir -Recurse -File -Force | ForEach-Object { $_.FullName.Substring($root.Length + 1) })
}

# ---- steps ---------------------------------------------------------------------------------------

# What a step's block gives back. $Known: a difference already reported, in words; it is
# then not a failure.
function Seen([bool]$Ok, $Observed, [string]$Known = '') { @{ Ok = $Ok; Observed = [string]$Observed; Known = $Known } }

function Step([string]$Id, [string]$Title, [string]$Basis, [string]$Ref, [string]$Expected, [scriptblock]$Body, [switch]$Note) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $why = ''
    try {
        $r = & $Body
        if ($r -isnot [hashtable] -or -not $r.ContainsKey('Ok')) { throw "the step gave no answer: $r" }
        $observed = $r.Observed
        if ($Note) { $status = 'note' }
        elseif ($r.Ok) { $status = 'pass' }
        elseif ($r.Known) { $status = 'known'; $why = $r.Known }
        else { $status = 'fail' }
    } catch {
        $status = 'fail'; $why = 'the step itself stopped'
        $observed = "$($_.Exception.Message) (line $($_.InvocationInfo.ScriptLineNumber))"
    }
    Add-Result $script:Report $Id $Title $status $Basis $Expected $observed $Ref $why $clock.Elapsed.TotalSeconds
    Save-Step
    Write-Host ("{0,-6} {1,-5} {2}" -f $status.ToUpper(), $Id, $Title)
}

function Skip([string]$Id, [string]$Title, [string]$Why) {
    Add-Result $script:Report $Id $Title 'skip' 'known' '' '' '' $Why
    Save-Step
    Write-Host ("{0,-6} {1,-5} {2}: {3}" -f 'SKIP', $Id, $Title, $Why)
}

function Save-Evidence([string]$Name) {
    Assert-Allowed 'save the evidence' $OutDir
    $dir = Join-Path $OutDir "evidence\$Name"
    New-Item -ItemType Directory -Force $dir | Out-Null
    foreach ($f in $P.Stall, $P.Panic, $P.Record, $P.Reconnect, $P.Restore, $P.Settings, $P.Backup, $P.Config) {
        if (Test-Path -LiteralPath $f) { Copy-Item -LiteralPath $f -Destination $dir -Force -ErrorAction SilentlyContinue }
    }
    $reg = [ordered]@{
        Uninstall = Get-RegTable $RG.UninstallKey; InstallKey = Get-RegTable $RG.InstallKey
        Run = Get-RegValue $RG.RunKey $RG.Product
        StartupApproved = [string](@(Get-RegValue $RG.ApprovedKey $RG.Product) -join ' ')
    }
    Write-Text "$dir\registry.json" (ConvertTo-Json $reg -Depth 4)
    $files = foreach ($d in $P.Install, $P.Data) {
        if (Test-Path -LiteralPath $d) { Get-ChildItem -LiteralPath $d -Recurse -File -Force | ForEach-Object { '{0,10}  {1}' -f $_.Length, $_.FullName } }
    }
    Write-Text "$dir\files.txt" ((@($files) -join "`n") + "`n")
}

# ---- driving ReviewGlass -----------------------------------------------------------------------------

function Install-Silent([string]$Path) { Assert-Allowed "install $Path" (@($Path) + @($P.Values)); Invoke-Program $Path '/S' 600 }

# The uninstall command Windows has, with the silent switch winget and Settings would add.
# NSIS copies itself to the temp folder and returns at once, so the end is waited for.
function Uninstall-Silent {
    Assert-Allowed 'uninstall ReviewGlass' @($P.Values)
    $entry = Get-RegTable $RG.UninstallKey
    if ($null -eq $entry) { throw 'there is no uninstall entry' }
    $u = Split-CommandLine $entry['UninstallString']
    $code = Invoke-Program $u.Program ($u.Arguments + ' /S').Trim() 120
    $gone = Wait-Until { $null -eq (Get-RegTable $RG.UninstallKey) -and -not (Test-Path -LiteralPath $u.Program) -and @(Get-InstallerProcess).Count -eq 0 } 120
    if (-not $gone) { throw "the uninstaller (exit $code) had not finished after 120 s" }
    $code
}

function Test-AppReady {
    try { $null -ne (Invoke-AppCommand 'glass_state' $null) } catch { $script:LastError = $_.Exception.Message; $false }
}

function Wait-AppReady([int]$TimeoutS = 120) {
    if (-not (Wait-Until { Test-AppReady } $TimeoutS 1000)) { throw "ReviewGlass's page did not answer in $TimeoutS s: $script:LastError" }
}

function Get-StartCount { (Get-LastStart (Read-Line $P.Stall)).Starts }

# Start it from its Start Menu entry, and wait for its page and its line in the stall log.
function Start-App {
    Assert-Allowed 'start ReviewGlass' @($P.Values)
    $before = Get-StartCount
    Open-ShellItem "$($P.Menu)\ReviewGlass.lnk"
    if (-not (Wait-Until { @(Get-AppProcess).Count -gt 0 } 60)) { throw 'no reviewglass.exe 60 s after its Start Menu entry was opened' }
    if (-not (Wait-Until { Test-AppReady } 90 1000)) {
        # Explorer may not have taken up the debugging setting: once more, from here.
        $script:StartedBy = "this script, because no page answered after Explorer's start ($script:LastError)"
        Stop-App
        Open-FromHere "$($P.Menu)\ReviewGlass.lnk"
    }
    Wait-AppReady
    [void](Wait-Until { (Get-StartCount) -gt $before } 20)
}

function Stop-App {
    Assert-Allowed 'stop ReviewGlass' @($P.Values)
    Open-ShellItem "$($P.Menu)\Stop ReviewGlass.lnk"
    if (-not (Wait-Until { @(Get-AppProcess).Count -eq 0 -and @(Get-AppWebView).Count -eq 0 } 30)) {
        throw "still there after 30 s: $(@(Get-AppProcess).Count) reviewglass.exe, $(@(Get-AppWebView).Count) web views"
    }
}

# Between scenarios: a machine that never had ReviewGlass.
function Reset-Profile {
    Assert-Allowed 'clear the profile' @($P.Values)
    if (@(Get-AppProcess).Count) { Stop-App }
    if ($null -ne (Get-RegTable $RG.UninstallKey)) { [void](Uninstall-Silent) }
    foreach ($d in $P.Claude, $P.Data, $P.Web, (Split-Path $P.Config)) {
        [void](Wait-Until { Remove-Tree $d; -not (Test-Path -LiteralPath $d) } 20)
        if (Test-Path -LiteralPath $d) { throw "could not clear $d" }
    }
    Remove-RegTree $RG.InstallKey
    Remove-RegValue $RG.RunKey $RG.Product
    Remove-RegValue $RG.ApprovedKey $RG.Product
}

# Press an installer (and the uninstaller it may bring up) through, page by page.
function Invoke-Wizard([string]$Path, [string]$Choice, [int]$TimeoutS = 420) {
    Assert-Allowed "run $Path" (@($Path) + @($P.Values))
    Open-ShellItem $Path
    if (-not (Wait-Until { @(Get-InstallerProcess).Count -gt 0 } 60)) { throw 'the installer did not start' }
    $pages = New-Object System.Collections.ArrayList
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (@(Get-InstallerProcess).Count -gt 0) {
        if ($clock.Elapsed.TotalSeconds -gt $TimeoutS) { throw "the wizard was not through in $TimeoutS s; pages: $($pages -join ' >> ')" }
        foreach ($w in @(Get-InstallerWindow)) {
            $s = Get-WizardStep $w $Choice
            if ($s.Act -eq 'error') { throw "the installer said: $($s.Page)" }
            if ($s.Act -ne 'press') { continue }
            [void]$pages.Add("[$($s.Button.Text)] $($s.Page)")
            Send-WizardStep $w $s
            Start-Sleep -Milliseconds 700
        }
        Start-Sleep -Milliseconds 300
    }
    , @($pages)
}

function Get-Integration { Invoke-AppCommand 'integration_state' $null }
function Format-Integration($s) {
    "settings=$($s.settings) status_line=$($s.status_line.kind) hook=$($s.hook) connected=$($s.connected) chained=$($s.chained) backup=$($s.backup_exists) collectors=" + (@($s.collectors | ForEach-Object { "$($_.name):installed=$($_.installed),shipped=$($_.shipped),current=$($_.current)" }) -join ' ')
}
function Format-Autostart($s) { "kind=$($s.kind) path=$($s.path) path_exists=$($s.path_exists) off_in_windows=$($s.off_in_windows)" }

function Get-Fixture([string]$Name) { [IO.File]::ReadAllText((Join-Path $InDir "fixtures\$Name")) }

# Everything a scenario checks after an install, whichever way it was made.
function Test-Install([string]$S, [string]$Version, [bool]$DesktopLink) {
    Step "$S.files" 'The install folder' 'source' 'installer.nsi Section Install; tauri.conf.json bundle' 'reviewglass.exe, both collectors, uninstall.exe; LICENSE and THIRD-PARTY-NOTICES after 0.2.0; nothing else' {
        $t = Test-InstalledFile (Get-Relative $P.Install) $Version; Seen $t.Ok $t.Observed
    }
    Step "$S.version" 'The installed exe is this version' 'known' 'Cargo.toml version' "ProductVersion $Version" {
        $v = Get-ExeVersion "$($P.Install)\$($RG.Exe)"; Seen ($v -eq $Version) $v
    }
    Step "$S.entry" 'The entry in Settings > Apps' 'source' 'installer.nsi "Registry information for add/remove programs"' 'HKCU, name, version, publisher, icon and uninstall command' {
        $e = Get-RegTable $RG.UninstallKey
        $wrong = @(Compare-Table (Get-ExpectedUninstallEntry $Version $P.Install) $e)
        Seen ($wrong.Count -eq 0) $(if ($wrong.Count) { $wrong -join '; ' } else { "all as expected; EstimatedSize $($e['EstimatedSize']) KB" })
    }
    Step "$S.menu" 'The Start Menu entry ReviewGlass' 'source' 'shortcuts.nsh CreateOrUpdateStartMenuShortcut' "ReviewGlass.lnk to $($P.Install)\$($RG.Exe)" {
        $l = Get-LinkInfo "$($P.Menu)\ReviewGlass.lnk"
        if ($null -eq $l) { return Seen $false 'no such entry' }
        Seen ($l.Target -eq "$($P.Install)\$($RG.Exe)" -and -not $l.Arguments) "$($l.Target) $($l.Arguments)"
    }
    Step "$S.stop" 'The Start Menu entry Stop ReviewGlass' 'source' 'src-tauri/windows/hooks.nsh:29' 'taskkill.exe /IM reviewglass.exe /F /T, with ReviewGlass''s icon' {
        $l = Get-LinkInfo "$($P.Menu)\Stop ReviewGlass.lnk"
        if ($null -eq $l) { return Seen $false 'no such entry' }
        Seen ($l.Target -match '\\(System32|SysWOW64)\\taskkill\.exe$' -and $l.Arguments -eq "/IM $($RG.Exe) /F /T" -and $l.Icon -like "$($P.Install)\$($RG.Exe)*") "$($l.Target) $($l.Arguments); icon $($l.Icon)"
    }
    Step "$S.desktop" 'The desktop shortcut' 'source' 'installer.nsi: silent and passive installs make it; the finish page offers it' "present: $DesktopLink" {
        $l = Get-LinkInfo "$($P.Desktop)\ReviewGlass.lnk"
        Seen (($null -ne $l) -eq $DesktopLink) $(if ($l) { $l.Target } else { 'none' })
    }
}

# Everything that must be gone, and what stays, after an uninstall.
function Test-Uninstall([string]$S, [string]$UserSettings) {
    Step "$S.files" 'The install folder is gone' 'source' 'installer.nsi Section Uninstall' "no $($P.Install)" {
        $n = @(Get-Relative $P.Install); Seen (-not (Test-Path -LiteralPath $P.Install)) $(if (Test-Path -LiteralPath $P.Install) { "still there with: $(Join-OrNone $n)" } else { 'gone' })
    }
    Step "$S.links" 'The shortcuts are gone' 'source' 'installer.nsi Section Uninstall; hooks.nsh:42' 'neither Start Menu entry, no desktop shortcut' {
        $left = @("$($P.Menu)\ReviewGlass.lnk", "$($P.Menu)\Stop ReviewGlass.lnk", "$($P.Desktop)\ReviewGlass.lnk" | Where-Object { Test-Path -LiteralPath $_ })
        Seen ($left.Count -eq 0) (Join-OrNone $left)
    }
    Step "$S.entry" 'The entry in Settings > Apps is gone' 'source' 'installer.nsi Section Uninstall' 'no uninstall key' {
        Seen ($null -eq (Get-RegTable $RG.UninstallKey)) (Join-OrNone @(if ($null -ne (Get-RegTable $RG.UninstallKey)) { 'the key is there' }))
    }
    Step "$S.run" 'The startup entry is gone' 'readme' 'README "Uninstalling"; adr.rg.039' 'no Run value ReviewGlass' {
        $v = Get-RegValue $RG.RunKey $RG.Product; Seen ($null -eq $v) $(if ($v) { $v } else { 'none' })
    }
    Step "$S.settings" 'settings.json is the user''s own again' 'readme' 'README "Uninstalling"; integration.rs plan_disconnect' 'the same content and order as before Connect' {
        $now = Read-Text $P.Settings
        if ($null -eq $now) { return Seen $false 'the file is gone' }
        $c = Compare-JsonText $UserSettings $now
        Seen ($c.SameContent -and $c.SameOrder) "same content: $($c.SameContent), same order: $($c.SameOrder); missing: $(Join-OrNone $c.Missing); added: $(Join-OrNone $c.Added)"
    }
    Step "$S.bin" 'The collectors are gone' 'readme' 'README "Uninstalling"; adr.rg.038' 'no ~/.reviewglass/bin' {
        Seen (-not (Test-Path -LiteralPath $P.Bin)) $(if (Test-Path -LiteralPath $P.Bin) { "holds $(Join-OrNone (Get-Name $P.Bin))" } else { 'gone' })
    }
    Step "$S.kept" 'The spool and the log are kept' 'source' 'adr.rg.038: "leaves the spool and the logs"' 'spool and stall.log in ~/.reviewglass' {
        $n = @(Get-Name $P.Data); Seen ($n -contains 'spool' -and $n -contains 'stall.log') (Join-OrNone $n)
    }
    Step "$S.left" 'What else is left in ~/.reviewglass' 'readme' 'README "Uninstalling": "keeps only its logs and the spool"' 'nothing but the spool and the logs' {
        $v = Get-ResidueVerdict (Get-Name $P.Data)
        $known = if ($v.Unknown.Count -eq 0) { 'README gap: the uninstaller''s markers stay (integration.rs:623, autostart.rs:316)' } else { '' }
        Seen $v.Ok "besides them: $(Join-OrNone $v.Beyond)" $known
    }
    Step "$S.outside" 'What is left elsewhere' 'readme' 'README "What runs on your machine": web views'' data in %LOCALAPPDATA%, everything else under ~/.reviewglass' 'nothing but the web views'' data' {
        $left = @($P.Config, $P.Backup | Where-Object { Test-Path -LiteralPath $_ })
        if ($null -ne (Get-RegTable $RG.InstallKey)) { $left += "HKCU\$($RG.InstallKey)" }
        Seen ($left.Count -eq 0) (Join-OrNone $left) 'README gap: the app''s config.json, the settings backup and the installer''s key stay, and no text says so'
    }
}

# ---- the scenarios -----------------------------------------------------------------------------------------

function Invoke-ScenarioG {
    Assert-Allowed 'save the installer''s icon' $OutDir
    $file = Join-Path $P.Work $Job.installer
    Step 'G.hash' 'The installer is the one that was staged' 'known' 'SHA256SUMS.txt, or the hash run.ps1 took of a local build' $Job.sha256 {
        $script:Fact = Get-InstallerFact $file; Seen ($Fact.Sha256 -eq $Job.sha256) $Fact.Sha256
    }
    Step 'G.version' 'Its version and product name' 'source' 'installer.nsi VIAddVersionKey' "ReviewGlass $($Job.version)" {
        Seen ($Fact.ProductName -eq 'ReviewGlass' -and $Fact.FileVersion -eq $Job.version -and $Fact.ProductVersion -eq $Job.version) "$($Fact.ProductName), file $($Fact.FileVersion), product $($Fact.ProductVersion)"
    }
    Step 'G.icon' 'Its icon (saved with the evidence, to be looked at)' 'source' 'tauri.conf.json installerIcon' 'an icon' {
        if ($null -eq $Fact.Icon) { return Seen $false 'none' }
        New-Item -ItemType Directory -Force "$OutDir\evidence" | Out-Null
        $Fact.Icon.ToBitmap().Save("$OutDir\evidence\installer-icon.png"); Seen $true "$($Fact.Icon.Width)x$($Fact.Icon.Height), evidence\installer-icon.png"
    }
    Step 'G.sign' 'Its signature' 'readme' 'README "Installing" 1: not code-signed yet' 'NotSigned (SmartScreen is not exercised: a mapped file has no mark of the web)' -Note { Seen $true $Fact.Signature }
}

# Which case of WebView2 this image is, and the first install, which has to deal with it.
# Gives back whether ReviewGlass got installed.
function Invoke-ScenarioW {
    $file = Join-Path $P.Work $Job.installer
    $script:Web = Get-WebView2Fact
    Step 'W.image' 'WebView2 in the sandbox image' 'known' 'webview2.nsh reads pv under EdgeUpdate\Clients' 'recorded: registered, files only, or absent' -Note {
        $case = if ($Web.Registered.Count) { 'registered' } elseif ($Web.Files.Count) { 'files only, not registered (MicrosoftEdge/WebView2Feedback#5697)' } else { 'absent' }
        Seen $true "$case; registered: $(Join-OrNone $Web.Registered); files: $(Join-OrNone $Web.Files); Edge: $(Join-OrNone $Web.Edge); network: $($Job.network)"
    }
    $script:Before = Get-Snapshot
    $first = $null
    try { $first = Install-Silent $file } catch { $first = $_.Exception.Message }
    if ($first -eq 0) {
        Step 'A.exit' 'The silent install (/S, winget''s switch)' 'source' 'winget-manifest.mjs: InstallerType nullsoft' 'exit 0' { Seen $true "exit 0; WebView2 registered after it: $(Join-OrNone (Get-WebView2Fact).Registered)" }
        return $true
    }
    if ($Web.Registered.Count -or -not $Web.Files.Count) {
        Step 'A.exit' 'The silent install (/S, winget''s switch)' 'source' 'winget-manifest.mjs: InstallerType nullsoft' 'exit 0' { Seen $false "exit $first; $(if ($Web.Registered.Count) { 'WebView2 was there' } else { 'WebView2 was absent: the installer fetches it, which needs the network' })" }
        return $false
    }
    Step 'W.repair' 'The image''s own WebView2 fault, worked round' 'known' 'MicrosoftEdge/WebView2Feedback#5697; webview2.nsh aborts when the bootstrapper fails' 'registered by this test, so the rest can run; the installer''s own handling of a missing runtime is not proven here' -Note {
        Register-WebView2 $Web.Files[-1]; Seen $true "the installer ended with $first; registered $($Web.Files[-1])"
    }
    Step 'A.exit' 'The silent install (/S, winget''s switch)' 'source' 'winget-manifest.mjs: InstallerType nullsoft' 'exit 0' { $c = Install-Silent $file; Seen ($c -eq 0) "exit $c, after W.repair" }
    $null -ne (Get-RegTable $RG.UninstallKey)
}

# The places an installer could write to, by name.
function Get-Snapshot {
    $s = @{}
    foreach ($d in $P.Home, $P.Local, $P.Roaming, $P.Menu, $P.Desktop, $env:ProgramFiles, ${env:ProgramFiles(x86)}, $env:ProgramData) { foreach ($n in Get-Name $d) { $s["$d\$n"] = $true } }
    foreach ($n in Get-RegChild 'Software') { $s["HKCU\Software\$n"] = $true }
    foreach ($n in Get-RegChild 'Software\Microsoft\Windows\CurrentVersion\Uninstall') { $s["Uninstall\$n"] = $true }
    $run = Get-RegTable $RG.RunKey
    if ($null -ne $run) { foreach ($n in $run.Keys) { $s["Run\$n"] = $true } }
    $s
}

function Invoke-ScenarioA {
    Test-Install 'A' $Job.version $true
    Step 'A.places' 'Nothing is written anywhere else' 'source' 'installer.nsi; adr.rg.038: the installer places files only' 'the install folder, the shortcuts, the uninstall entry, HKCU\Software\sunrisesoftware; no Run value, no ~/.claude, no ~/.reviewglass' {
        $may = @($P.Install, "$($P.Menu)\ReviewGlass.lnk", "$($P.Menu)\Stop ReviewGlass.lnk", "$($P.Desktop)\ReviewGlass.lnk", 'HKCU\Software\sunrisesoftware', 'Uninstall\ReviewGlass')
        $new = @((Get-Snapshot).Keys | Where-Object { -not $Before.ContainsKey($_) -and $may -notcontains $_ } | Sort-Object)
        # Windows makes things of its own meanwhile; only what could be ours is judged.
        $ours = @($new | Where-Object { $_ -match 'reviewglass|sunrise|\\\.claude$|^Run\\' })
        Seen ($ours.Count -eq 0) "ReviewGlass's: $(Join-OrNone $ours); others' new since: $(Join-OrNone @($new | Where-Object { $ours -notcontains $_ }))"
    }
}

function Invoke-ScenarioB {
    Step 'B.start' 'It starts from the Start Menu' 'known' 'adr.rg.015: one process' 'one reviewglass.exe, from the install folder, its page answering' {
        Start-App; $a = @(Get-AppProcess); Seen ($a.Count -eq 1 -and $a[0].Path -eq "$($P.Install)\$($RG.Exe)") "$(Join-OrNone @($a | ForEach-Object { "$($_.Id) $($_.Path)" })); started by $StartedBy"
    }
    Step 'B.log' 'The start''s lines in the stall log' 'source' 'stall.rs:293, revive.rs:135' "start build=$($Job.version) <commit>, webview watching=N of=N" {
        $s = Get-LastStart (Read-Line $P.Stall)
        Seen ($s.Version -eq $Job.version -and $s.Watching -gt 0 -and $s.Watching -eq $s.Of) "build=$($s.Version) $($s.Commit), watching=$($s.Watching) of=$($s.Of)"
    }
    Step 'B.first' 'The first start opens Settings, once' 'source' 'lib.rs:104 spawn_integration_check' 'the drawer open on settings; integration.offered in config.json' {
        [void](Wait-Until { (Invoke-AppCommand 'dock_state' $null).open } 15)
        $d = Invoke-AppCommand 'dock_state' $null; $c = Read-Text $P.Config
        $offered = $false; if ($c) { $offered = (Read-JsonText $c).integration.offered }
        Seen ($d.open -and $d.drawer_tab -eq 'settings' -and $offered) "open=$($d.open) tab=$($d.drawer_tab) offered=$offered"
    }
    Step 'B.nobin' 'No collector is placed before Connect' 'source' 'integration.rs:523 refresh_collectors(only_installed)' 'no ~/.reviewglass/bin, no ~/.claude' {
        $there = @($P.Bin, $P.Claude | Where-Object { Test-Path -LiteralPath $_ }); Seen ($there.Count -eq 0) (Join-OrNone $there)
    }
    Step 'B.second' 'A second start is not a second process' 'known' 'adr.rg.015' 'the same one process 8 s later' {
        $id = @(Get-AppProcess)[0].Id; Open-ShellItem "$($P.Menu)\ReviewGlass.lnk"; Start-Sleep -Seconds 8
        $a = @(Get-AppProcess); Seen ($a.Count -eq 1 -and $a[0].Id -eq $id) "was $id, now $(Join-OrNone @($a | ForEach-Object { $_.Id }))"
    }
    Step 'B.stop' 'Stop ReviewGlass ends it, web views too, and it stays ended' 'source' 'hooks.nsh:29; revive.rs restarts the app only from inside it' 'none left, and none 6 s later' {
        Stop-App; Start-Sleep -Seconds 6; $a = @(Get-AppProcess); Seen ($a.Count -eq 0) "$($a.Count) reviewglass.exe"
    }
    Step 'B.again' 'A later start opens nothing by itself' 'source' 'lib.rs:112, adr.rg.018' 'the drawer closed, the glass hidden' {
        Start-App; Start-Sleep -Seconds 3; $d = Invoke-AppCommand 'dock_state' $null; $g = Invoke-AppCommand 'glass_state' $null
        Seen (-not $d.open -and -not $g.visible) "drawer open=$($d.open), glass visible=$($g.visible)"
    }
    Step 'B.panic' 'No panic' 'known' 'lib.rs install_panic_log' 'no panic.log' { $t = Read-Text $P.Panic; Seen ($null -eq $t) $(if ($t) { $t } else { 'none' }) }
}

function Connect-App([string]$Existing) { Invoke-AppCommand 'integration_connect' @{ existing = $Existing } }

function Invoke-ScenarioC {
    $own = Get-Fixture 'settings-own.json'
    Step 'C.none' 'Without Claude Code' 'source' 'integration.rs:441 state_at' 'settings absent, no status line, no hook, not connected; both collectors shipped, none installed' {
        $s = Get-Integration
        $c = @($s.collectors)
        Seen ($s.settings -eq 'absent' -and $s.status_line.kind -eq 'none' -and -not $s.hook -and -not $s.connected -and $c.Count -eq 2 -and @($c | Where-Object { $_.shipped -and -not $_.installed }).Count -eq 2) (Format-Integration $s)
    }
    Step 'C.own' 'With settings of the user''s own' 'source' 'integration.rs:182 status_line_state' 'settings ok, status line other: echo my-own-line' {
        Write-Text $P.Settings $own; $s = Get-Integration
        Seen ($s.settings -eq 'ok' -and $s.status_line.kind -eq 'other' -and $s.status_line.command -eq 'echo my-own-line' -and -not $s.connected) "$(Format-Integration $s) command=$($s.status_line.command)"
    }
    Step 'C.chain' 'Connect, keeping the user''s status line' 'source' 'integration.rs:542 connect_at' 'connected and chained; both collectors in ~/.reviewglass/bin, the same as the shipped' {
        $s = Connect-App 'chain'
        Seen ($s.connected -and $s.chained -and @($s.collectors | Where-Object { $_.installed -and $_.current }).Count -eq 2) (Format-Integration $s)
    }
    Step 'C.written' 'What Connect wrote' 'source' 'integration.rs:249 plan_connect; adr.rg.038' 'every key of the user''s own, in its place; ReviewGlass''s status line and one more PostToolUse group, forward slashes' {
        $w = @(Test-ConnectedSetting $own (Read-Text $P.Settings) $P.Bin); Seen ($w.Count -eq 0) $(if ($w.Count) { $w -join '; ' } else { "keys: $((Get-JsonKey (Read-Text $P.Settings)) -join ', ')" })
    }
    Step 'C.backup' 'The backup' 'readme' 'README "Installing" 3' 'settings.json.bak-reviewglass, byte for byte the file before Connect' {
        $b = Read-Text $P.Backup; Seen ($b -ceq $own) $(if ($null -eq $b) { 'no backup' } else { "$($b.Length) characters, the user's file has $($own.Length)" })
    }
    Step 'C.line' 'The status line collector, chained' 'source' 'bin/statusline.rs:40 CHAIN_TIMEOUT, :173 shell_for' 'prints my-own-line, exit 0 (the user''s command has 1.5 s, through PowerShell where there is no Git Bash)' {
        # The first PowerShell of a new machine is slow; the third is what a user has.
        $tries = foreach ($i in 1..3) { $r = Invoke-Collector "$($P.Bin)\reviewglass-statusline.exe" (Get-Fixture 'statusline-payload.json'); $r.Text = $r.Output.Trim(); $r; if ($r.Text -eq 'my-own-line') { break } }
        $last = @($tries)[-1]
        Seen ($last.ExitCode -eq 0 -and $last.Text -eq 'my-own-line') (@($tries | ForEach-Object { "'$($_.Text)' exit $($_.ExitCode) in $($_.Ms) ms" }) -join '; then ')
    }
    Step 'C.record' 'The session record in the spool' 'source' 'bin/statusline.rs:124 store' '~/.reviewglass/spool/sessions/install-test-session.json with the payload' {
        $t = Read-Text "$($P.Data)\spool\sessions\install-test-session.json"
        if ($null -eq $t) { return Seen $false 'no record' }
        $j = Read-JsonText $t; Seen ($j.observed_at_ms -gt 0 -and $j.status.session_id -eq 'install-test-session') "observed_at_ms=$($j.observed_at_ms) session_id=$($j.status.session_id)"
    }
    Step 'C.hook' 'The hook collector' 'source' 'bin/hook.rs:19 "Print nothing", :16 "Never store content"' 'exit 0, prints nothing, one event file naming the path and holding none of the edit' {
        $r = Invoke-Collector "$($P.Bin)\reviewglass-hook.exe" (Get-Fixture 'hook-payload.json')
        $f = @(Get-Name "$($P.Data)\spool\events" | Where-Object { $_ -like '*-toolu_installtest.json' })
        if ($f.Count -ne 1) { return Seen $false "exit $($r.ExitCode), $($f.Count) event files" }
        $t = Read-Text "$($P.Data)\spool\events\$($f[0])"
        Seen ($r.ExitCode -eq 0 -and $r.Output -eq '' -and $t -match 'a\.txt' -and $t -notmatch 'do-not-store-me') "exit $($r.ExitCode), printed '$($r.Output)', $($f[0]): $t"
    }
    Step 'C.junk' 'Both collectors with junk on stdin' 'known' 'CLAUDE.md: collectors always exit 0' 'both exit 0' {
        $a = Invoke-Collector "$($P.Bin)\reviewglass-statusline.exe" 'not json'; $b = Invoke-Collector "$($P.Bin)\reviewglass-hook.exe" ''
        Seen ($a.ExitCode -eq 0 -and $a.Output.Trim() -and $b.ExitCode -eq 0) "status line exit $($a.ExitCode) '$($a.Output.Trim())', hook exit $($b.ExitCode)"
    }
    Step 'C.refresh' 'A start replaces a collector that differs' 'source' 'lib.rs:108; adr.rg.038' 'the hook collector is the shipped one again, no .old or .new beside it' {
        Stop-App; Write-Text "$($P.Bin)\reviewglass-hook.exe" 'an older one'; Start-App
        $same = { (Get-FileHash -LiteralPath "$($P.Bin)\reviewglass-hook.exe").Hash -eq (Get-FileHash -LiteralPath "$($P.Install)\reviewglass-hook.exe").Hash }
        $ok = Wait-Until $same 15; $n = @(Get-Name $P.Bin); Seen ($ok -and $n.Count -eq 2) "same as shipped: $ok; bin holds $(Join-OrNone $n)"
    }
    Step 'C.back' 'Disconnect' 'source' 'integration.rs:308 plan_disconnect' 'the user''s content and order again; the record gone; the collectors left' {
        $s = Invoke-AppCommand 'integration_disconnect' $null; $c = Compare-JsonText $own (Read-Text $P.Settings)
        Seen (-not $s.connected -and $c.SameContent -and $c.SameOrder -and -not (Test-Path -LiteralPath $P.Record) -and @(Get-Name $P.Bin).Count -eq 2) "same content: $($c.SameContent), same order: $($c.SameOrder), record left: $(Test-Path -LiteralPath $P.Record), bin: $(Join-OrNone (Get-Name $P.Bin))"
    }
    Step 'C.backup2' 'The backup after Disconnect' 'readme' 'README "Installing" 3: "keep your Claude Code settings as settings.json.bak-reviewglass"' 'still the user''s file from before Connect' {
        $b = Read-Text $P.Backup; $was = $b -match 'reviewglass-statusline'
        Seen ($b -ceq $own) $(if ($was) { 'the file as it was while connected' } elseif ($null -eq $b) { 'no backup' } else { 'another content' }) $(if ($was) { 'integration.rs:584 writes the connected file over the backup' })
    }
    Step 'C.replace' 'Connect, replacing the user''s status line' 'source' 'integration.rs:267' 'connected, not chained; the collector prints ReviewGlass''s line' {
        $s = Connect-App 'replace'; $r = Invoke-Collector "$($P.Bin)\reviewglass-statusline.exe" (Get-Fixture 'statusline-payload.json')
        $dot = " $([char]0xB7) "; $want = 'proj', 'Opus', 'ctx 5%', '5h 7%' -join $dot
        Seen ($s.connected -and -not $s.chained -and $r.ExitCode -eq 0 -and $r.Output.Trim() -ceq $want) "$(Format-Integration $s); printed '$($r.Output.Trim())'"
    }
    Step 'C.back2' 'Disconnect after replacing' 'source' 'integration.rs:308' 'the user''s own status line back' {
        [void](Invoke-AppCommand 'integration_disconnect' $null); $c = Compare-JsonText $own (Read-Text $P.Settings); Seen ($c.SameContent -and $c.SameOrder) "same content: $($c.SameContent), same order: $($c.SameOrder)"
    }
    Step 'C.later' 'Keys the user adds after Connect, through a Disconnect' 'source' 'adr.rg.038: "removes exactly ReviewGlass''s entries"; CLAUDE.md preserve_order' 'theme, model, env, language, verbose, outputStyle' {
        Write-Text $P.Settings (Get-Fixture 'settings-plain.json'); [void](Connect-App 'chain')
        $t = (Read-Text $P.Settings).TrimEnd(); Write-Text $P.Settings ($t.Substring(0, $t.Length - 1).TrimEnd() + ', "language": "fi", "verbose": true, "outputStyle": "plain"}')
        [void](Invoke-AppCommand 'integration_disconnect' $null)
        $k = (Get-JsonKey (Read-Text $P.Settings)) -join ', '
        $sorted = ($k -split ', ' | Sort-Object) -join ','
        $known = if ($sorted -eq 'env,language,model,outputStyle,theme,verbose') { 'integration.rs:316 and :349 use Map::remove, which moves the last key into the gap' } else { '' }
        Seen ($k -ceq 'theme, model, env, language, verbose, outputStyle') $k $known
    }
    # As the user would have it for the scenarios that follow: connected, chained.
    Step 'C.ready' 'Connected again for the next scenarios' 'known' '' 'connected and chained' { Write-Text $P.Settings $own; $s = Connect-App 'chain'; Seen ($s.connected -and $s.chained) (Format-Integration $s) }
}

function Get-Autostart { Invoke-AppCommand 'autostart_state' $null }

function Invoke-ScenarioD {
    $want = Get-ExpectedRunCommand $P.Install
    Step 'D.off' 'Off until turned on' 'known' 'adr.rg.039' 'kind=off, no Run value' { $s = Get-Autostart; Seen ($s.kind -eq 'off' -and $null -eq (Get-RegValue $RG.RunKey $RG.Product)) (Format-Autostart $s) }
    Step 'D.on' 'Turned on' 'source' 'autostart.rs:37 command_for' $want { $s = Invoke-AppCommand 'autostart_set' @{ on = $true }; $v = Get-RegValue $RG.RunKey $RG.Product; Seen ($s.kind -eq 'on' -and $s.path_exists -and $v -ceq $want) "$(Format-Autostart $s); Run: $v" }
    Step 'D.signin' 'What a sign-in runs: that command line' 'source' 'autostart.rs:374 note_start; adr.rg.018' 'one process, by=windows-sign-in, the drawer closed, the glass hidden' {
        Stop-App; $before = Get-StartCount
        Start-CommandLine (Get-RegValue $RG.RunKey $RG.Product); Wait-AppReady; [void](Wait-Until { (Get-StartCount) -gt $before } 20)
        Start-Sleep -Seconds 3
        $a = @(Get-AppProcess); $l = Get-LastStart (Read-Line $P.Stall); $d = Invoke-AppCommand 'dock_state' $null; $g = Invoke-AppCommand 'glass_state' $null
        Seen ($a.Count -eq 1 -and $l.BySignIn -and -not $d.open -and -not $g.visible) "$($a.Count) process, by sign-in: $($l.BySignIn), drawer open=$($d.open), glass visible=$($g.visible)"
    }
    Step 'D.windows' 'Switched off in Windows (as Task Manager writes it)' 'known' 'StartupApproved\Run, first byte 3; autostart.rs:77' 'kind=off-in-windows' {
        Set-RegValue $RG.ApprovedKey $RG.Product (Get-StartupApprovedData $false); $s = Get-Autostart; Seen ($s.kind -eq 'off-in-windows' -and $s.off_in_windows) (Format-Autostart $s)
    }
    Step 'D.windows2' 'And on again there' 'known' 'StartupApproved\Run, first byte 2' 'kind=on' { Set-RegValue $RG.ApprovedKey $RG.Product (Get-StartupApprovedData $true); $s = Get-Autostart; Seen ($s.kind -eq 'on') (Format-Autostart $s) }
    Step 'D.other' 'The value names another copy' 'source' 'autostart.rs:124' 'kind=other-copy, its path, path_exists=false' {
        Set-RegValue $RG.RunKey $RG.Product '"C:\Another place\reviewglass.exe" --autostart'; $s = Get-Autostart
        Seen ($s.kind -eq 'other-copy' -and $s.path -eq 'C:\Another place\reviewglass.exe' -and -not $s.path_exists) (Format-Autostart $s)
    }
    Step 'D.take' 'Use this copy' 'source' 'autostart.rs:289 set_at' $want { $s = Invoke-AppCommand 'autostart_set' @{ on = $true }; $v = Get-RegValue $RG.RunKey $RG.Product; Seen ($s.kind -eq 'on' -and $v -ceq $want) "$(Format-Autostart $s); Run: $v" }
    Step 'D.toggle' 'Off removes the value; on again for the uninstall' 'source' 'autostart.rs:293' 'kind=off and no value, then on' {
        $s = Invoke-AppCommand 'autostart_set' @{ on = $false }; $v = Get-RegValue $RG.RunKey $RG.Product; $t = Invoke-AppCommand 'autostart_set' @{ on = $true }
        Seen ($s.kind -eq 'off' -and $null -eq $v -and $t.kind -eq 'on') "$(Format-Autostart $s), value: $(if ($v) { $v } else { 'none' }); then kind=$($t.kind)"
    }
}

# Uninstall with ReviewGlass running, connected and starting with Windows; then what an
# install within the hour, and one long after, make of what it left.
function Invoke-ScenarioF {
    $own = Get-Fixture 'settings-own.json'; $file = Join-Path $P.Work $Job.installer
    Step 'F.exit' 'The silent uninstall, with ReviewGlass running' 'source' 'installer.nsi Section Uninstall; process.nsh' 'exit 0, the running app ended' { $n = @(Get-AppProcess).Count; $c = Uninstall-Silent; $a = @(Get-AppProcess).Count; Seen ($c -eq 0 -and $n -eq 1 -and $a -eq 0) "exit $c; running before $n, after $a" }
    Save-Evidence 'after-uninstall'
    Test-Uninstall 'F' $own
    Step 'F.within' 'Installed again within the hour (what an upgrade that uninstalls first is)' 'source' 'integration.rs:638 and autostart.rs:333 restore_at' 'connected and chained as before, the Run value back, both markers gone' {
        $c = Install-Silent $file; $w = @(Test-ConnectedSetting $own (Read-Text $P.Settings) $P.Bin); $v = Get-RegValue $RG.RunKey $RG.Product
        $chain = $false; $r = Read-Text $P.Record; if ($r) { $chain = (Read-JsonText $r).chain }
        $left = @($P.Reconnect, $P.Restore | Where-Object { Test-Path -LiteralPath $_ })
        Seen ($c -eq 0 -and $w.Count -eq 0 -and $chain -and $v -ceq (Get-ExpectedRunCommand $P.Install) -and $left.Count -eq 0) "exit $c; settings: $(Join-OrNone $w) wrong; chain=$chain; Run: $v; markers left: $(Join-OrNone $left)"
    }
    Step 'F.later' 'Installed two hours after an uninstall' 'source' 'integration.rs:604 RECONNECT_WITHIN_S' 'not connected, no Run value, both markers gone' {
        [void](Uninstall-Silent)
        $made = @($P.Reconnect, $P.Restore | Where-Object { Test-Path -LiteralPath $_ })
        foreach ($m in $made) { $t = Read-Text $m; $at = [long](Read-JsonText $t).at; Write-Text $m ($t -replace "\b$at\b", [string]($at - 7200)) }
        $c = Install-Silent $file; $x = Compare-JsonText $own (Read-Text $P.Settings); $v = Get-RegValue $RG.RunKey $RG.Product
        $left = @($P.Reconnect, $P.Restore | Where-Object { Test-Path -LiteralPath $_ })
        Seen ($made.Count -eq 2 -and $c -eq 0 -and $x.SameContent -and $null -eq $v -and $left.Count -eq 0) "markers made: $($made.Count); exit $c; the user's own settings: $($x.SameContent); Run: $(if ($v) { $v } else { 'none' }); markers left: $(Join-OrNone $left)"
    }
}

# A double click on the installer, every page as it is offered.
function Invoke-ScenarioM {
    Reset-Profile
    $file = Join-Path $P.Work $Job.installer
    Step 'M.pages' 'A double click, every page left as offered' 'source' 'installer.nsi pages' 'the wizard goes through to Finish' { $g = Invoke-Wizard $file 'in-place'; Seen ($g.Count -ge 4 -and $null -ne (Get-RegTable $RG.UninstallKey)) ($g -join ' >> ') }
    Test-Install 'M' $Job.version $true
    Step 'M.run' 'Finish starts it' 'readme' 'README "Installing" 2' 'one process, the drawer open on settings' {
        [void](Wait-Until { @(Get-AppProcess).Count -gt 0 } 30); Wait-AppReady; [void](Wait-Until { (Invoke-AppCommand 'dock_state' $null).open } 15)
        $a = @(Get-AppProcess); $d = Invoke-AppCommand 'dock_state' $null; Seen ($a.Count -eq 1 -and $d.open -and $d.drawer_tab -eq 'settings') "$($a.Count) process, open=$($d.open) tab=$($d.drawer_tab)"
    }
}

# The older version installed, connected, starting with Windows if it can, and running;
# then the new one over it, the way $Choice says.
function Invoke-Upgrade([string]$S, [string]$Choice) {
    $own = Get-Fixture 'settings-own.json'; $old = Join-Path $P.Work $Job.fromInstaller; $new = Join-Path $P.Work $Job.installer
    Reset-Profile
    $script:HadRun = $false; $script:OldSettings = $null; $script:OldId = 0
    Step "$S.old" "$($Job.fromVersion) installed, connected and running" 'source' "v$($Job.fromVersion)" 'connected and chained' {
        $c = Install-Silent $old; if ($c -ne 0) { return Seen $false "exit $c" }
        Write-Text $P.Settings $own; Start-App; $i = Connect-App 'chain'
        try { $script:HadRun = (Invoke-AppCommand 'autostart_set' @{ on = $true }).kind -eq 'on'; $run = "Start with Windows: $HadRun" } catch { $run = "no Start with Windows in it ($($_.Exception.Message))" }
        $script:OldSettings = Read-Text $P.Settings; $script:OldId = @(Get-AppProcess)[0].Id
        Write-Text "$($P.Data)\spool\sessions\kept-through-upgrade.json" '{}'
        Seen ($i.connected -and $i.chained) "$(Format-Integration $i); $run"
    }
    if ($null -eq $OldSettings) { Skip "$S.new" "The upgrade ($Choice)" "$($Job.fromVersion) could not be set up"; return }
    if ($Choice -eq 'silent') {
        Step "$S.new" "$($Job.version) installed over it, silently, while it runs" 'source' 'process.nsh: silent closes it by the Restart Manager; winget UpgradeBehavior install' 'exit 0, the old process ended, no new one started' {
            $c = Install-Silent $new; $a = @(Get-AppProcess); Seen ($c -eq 0 -and $a.Count -eq 0) "exit $c; processes: $(Join-OrNone @($a | ForEach-Object { $_.Id })) (was $OldId)"
        }
    } else {
        Step "$S.new" "$($Job.version) by double click over it, `"$Choice`", while it runs" 'source' 'pages/reinstall.nsh; process.nsh asks before closing it' 'the wizard goes through; it says that ReviewGlass is running' {
            $g = (Invoke-Wizard $new $Choice) -join ' >> '; Seen ($g -match 'Do not uninstall' -and $g -match 'is running') $g
        }
    }
    Test-Install $S $Job.version $true
    Step "$S.conn" 'The connection is still there' 'readme' 'README "Upgrading"; adr.rg.038 amended' 'the same settings.json content and order, no marker left' {
        $c = Compare-JsonText $OldSettings (Read-Text $P.Settings); $m = Test-Path -LiteralPath $P.Reconnect; Seen ($c.SameContent -and $c.SameOrder -and -not $m) "same content: $($c.SameContent), same order: $($c.SameOrder), marker left: $m"
    }
    if ($HadRun) {
        Step "$S.run" 'Start with Windows is kept, for this exe' 'readme' 'README "Upgrading"; adr.rg.039' (Get-ExpectedRunCommand $P.Install) { $v = Get-RegValue $RG.RunKey $RG.Product; Seen ($v -ceq (Get-ExpectedRunCommand $P.Install)) $v }
    } else { Skip "$S.run" 'Start with Windows is kept' "$($Job.fromVersion) has no such switch; F.within checks the same path with $($Job.version)" }
    Step "$S.start" 'The new version runs, one of it' 'known' 'adr.rg.015; README "What runs on your machine"' "build=$($Job.version), one process, another than before" {
        if (@(Get-AppProcess).Count -eq 0) { Start-App } else { Wait-AppReady }
        [void](Wait-Until { (Get-LastStart (Read-Line $P.Stall)).Version -eq $Job.version } 20)
        $a = @(Get-AppProcess); $l = Get-LastStart (Read-Line $P.Stall); $g = Invoke-AppCommand 'glass_state' $null
        Seen ($a.Count -eq 1 -and $a[0].Id -ne $OldId -and $l.Version -eq $Job.version -and $g.build -like "$($Job.version) *") "$($a.Count) process, stall.log build=$($l.Version), the app says $($g.build)"
    }
    Step "$S.state" 'It says it is connected, with this version''s collectors' 'source' 'lib.rs:108 refresh_collectors' 'connected, chained, both collectors current; two files in bin' {
        [void](Wait-Until { @((Get-Integration).collectors | Where-Object { $_.current }).Count -eq 2 } 15); $i = Get-Integration; $n = @(Get-Name $P.Bin)
        Seen ($i.connected -and $i.chained -and @($i.collectors | Where-Object { $_.current }).Count -eq 2 -and $n.Count -eq 2) "$(Format-Integration $i); bin: $(Join-OrNone $n)"
    }
    Step "$S.data" 'The user''s data is still there' 'readme' 'release notes "Your settings ... stay"' 'config.json, the spool' {
        $left = @($P.Config, "$($P.Data)\spool\sessions\kept-through-upgrade.json" | Where-Object { -not (Test-Path -LiteralPath $_) }); Seen ($left.Count -eq 0) "missing: $(Join-OrNone $left)"
    }
    Step "$S.panic" 'No panic' 'known' 'lib.rs install_panic_log' 'no panic.log' { $t = Read-Text $P.Panic; Seen ($null -eq $t) $(if ($t) { $t } else { 'none' }) }
    Save-Evidence "upgrade-$Choice"
}

# A scenario that stops between its steps is a failure of its own, and the next one runs.
function Invoke-Scenario([string]$Id, [string]$Title, [scriptblock]$Body) {
    Write-Host "== $Id  $Title"
    try { & $Body } catch {
        $e = $_
        Step "$Id.stopped" "$Title stopped" 'known' '' 'every step of it run' { Seen $false "$($e.Exception.Message) (line $($e.InvocationInfo.ScriptLineNumber))" }
    }
}

function Invoke-AllScenario {
    Assert-Allowed 'run the scenarios' (@($OutDir) + @($P.Values))
    $script:Report = New-Report @{
        version = $Job.version; from = [string]$Job.fromVersion; installer = $Job.installer; source = $Job.source
        windows = [Environment]::OSVersion.Version.ToString(); user = $env:USERNAME
        elevated = [string]([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators')
        network = [string]$Job.network
    }
    Save-Step
    Enable-RemoteDebugging
    Invoke-Scenario 'G' 'The installer file' { Invoke-ScenarioG }
    $script:Installed = $false
    Invoke-Scenario 'W' 'WebView2 and the first install' { $script:Installed = Invoke-ScenarioW }
    if ($Installed) {
        Invoke-Scenario 'A' 'A fresh silent install' { Invoke-ScenarioA; Save-Evidence 'after-install' }
        Invoke-Scenario 'B' 'The first start' { Invoke-ScenarioB }
        Invoke-Scenario 'C' 'The Claude Code integration' { Invoke-ScenarioC }
        Invoke-Scenario 'D' 'Start with Windows' { Invoke-ScenarioD; Save-Evidence 'before-uninstall' }
        Invoke-Scenario 'F' 'Uninstall' { Invoke-ScenarioF }
        Invoke-Scenario 'M' 'An install by double click' { Invoke-ScenarioM }
        if ($Job.fromInstaller) {
            Invoke-Scenario 'E1' 'An upgrade, silent' { Invoke-Upgrade 'E1' 'silent' }
            Invoke-Scenario 'E2' 'An upgrade, uninstalling first' { Invoke-Upgrade 'E2' 'uninstall-first' }
            Invoke-Scenario 'E3' 'An upgrade, in place' { Invoke-Upgrade 'E3' 'in-place' }
        } else { Skip 'E' 'Upgrades' 'no older installer was given (run.ps1 -From v0.1.0)' }
    } else { Skip 'A-F' 'Every other scenario' 'ReviewGlass could not be installed' }
    $Report.finished = $true
    Save-Step
}

if ($LoadOnly) { return }

# ---- in the sandbox ------------------------------------------------------------------------------------------

try { Start-Transcript -Path (Join-Path $OutDir 'transcript.txt') -Force | Out-Null } catch { Write-Host 'no transcript' }
Write-TextAtomic (Join-Path $OutDir 'started.txt') (Get-Date).ToString('s')
$Job = [IO.File]::ReadAllText((Join-Path $InDir 'job.json')) | ConvertFrom-Json
$P = New-PathTable $env:USERPROFILE $env:LOCALAPPDATA $env:APPDATA
# Copied in: a program run from the mapped folder is on the host's disk, not this machine's.
New-Item -ItemType Directory -Force $P.Work | Out-Null
Get-ChildItem -LiteralPath $InDir -Filter '*.exe' | Copy-Item -Destination $P.Work -Force
# The logon command can run before the desktop is up.
[void](Wait-Until { Get-Process explorer -ErrorAction SilentlyContinue } 120)
Start-Sleep -Seconds 5
Invoke-AllScenario
Write-Host ''
Write-Host "Done: $((Get-ReportCount $Report).fail) failed. The report is on the host."
try { Stop-Transcript | Out-Null } catch { Write-Host 'no transcript' }

# The host decides whether this sandbox closes: it writes close.txt, or nothing.
if (Wait-Until { Test-Path -LiteralPath (Join-Path $OutDir 'close.txt') } 60) { shutdown.exe /s /t 0 }
