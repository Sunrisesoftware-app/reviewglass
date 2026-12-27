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
# Whether the app's page has ever answered: a port that never opened is not waited for in
# every step again (the first real run spent half an hour so).
$PageSeen = $null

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

# WebView2's own policy for one program, for the whole machine. Everything in the sandbox
# runs elevated, and there WebView2 passes over both the environment variable
# WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS and the same policy under HKCU (measured 27.12.2026).
function Enable-RemoteDebugging {
    Assert-Allowed 'write a WebView2 policy to HKLM'
    $key = 'HKLM:\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments'
    New-Item -Path $key -Force | Out-Null
    Set-ItemProperty -LiteralPath $key -Name $RG.Exe -Value "--remote-debugging-port=$Port --remote-allow-origins=*"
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
        Last      = "$UserHome\.claude\settings.json.bak-reviewglass-last"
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

# A difference that is known only of versions before the one it was fixed in.
function Get-KnownBefore([string]$FixedIn, [string]$What) { if ((Compare-AppVersion $Job.version $FixedIn) -lt 0) { "$What; fixed in $FixedIn" } else { '' } }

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
    foreach ($f in $P.Stall, $P.Panic, $P.Record, $P.Reconnect, $P.Restore, $P.Settings, $P.Backup, $P.Last, $P.Config) {
        if (Test-Path -LiteralPath $f) { Copy-Item -LiteralPath $f -Destination $dir -Force -ErrorAction SilentlyContinue }
    }
    $reg = [ordered]@{
        Uninstall = Get-RegTable $RG.UninstallKey; InstallKey = Get-RegTable (Get-InstallKey '0.2.1'); OldInstallKey = Get-RegTable (Get-InstallKey '0.2.0')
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
function Uninstall-Silent([string]$Also = '') {
    Assert-Allowed 'uninstall ReviewGlass' @($P.Values)
    $entry = Get-RegTable $RG.UninstallKey
    if ($null -eq $entry) { throw 'there is no uninstall entry' }
    $u = Split-CommandLine $entry['UninstallString']
    $code = Invoke-Program $u.Program ("$($u.Arguments) $Also".Trim() + ' /S').Trim() 120
    $gone = Wait-Until { $null -eq (Get-RegTable $RG.UninstallKey) -and -not (Test-Path -LiteralPath $u.Program) -and @(Get-InstallerProcess).Count -eq 0 } 120
    if (-not $gone) { throw "the uninstaller (exit $code) had not finished after 120 s" }
    $code
}

function Test-AppReady {
    try { $ok = $null -ne (Invoke-AppCommand 'glass_state' $null); if ($ok) { $script:PageSeen = $true }; $ok } catch { $script:LastError = $_.Exception.Message; $false }
}

function Wait-AppReady([int]$TimeoutS = 60) {
    if ($script:PageSeen -eq $false) { $TimeoutS = 5 }
    if (-not (Wait-Until { Test-AppReady } $TimeoutS 1000)) { if (-not $script:PageSeen) { $script:PageSeen = $false }; throw "ReviewGlass's page did not answer in $TimeoutS s: $script:LastError" }
}

function Get-StartCount { (Get-LastStart (Read-Line $P.Stall)).Starts }

# Start it from its Start Menu entry, and wait for its page and its line in the stall log.
function Start-App {
    Assert-Allowed 'start ReviewGlass' @($P.Values)
    $before = Get-StartCount
    Open-ShellItem "$($P.Menu)\ReviewGlass.lnk"
    if (-not (Wait-Until { @(Get-AppProcess).Count -gt 0 } 60)) { throw 'no reviewglass.exe 60 s after its Start Menu entry was opened' }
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
    foreach ($v in '0.2.0', '0.2.1') { Remove-RegTree (Get-InstallKey $v) }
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
    "settings=$($s.settings) status_line=$($s.status_line.kind) hook=$($s.hook) connected=$($s.connected) chained=$($s.chained) backup=$($s.backup_exists) last=$($null -ne $s.last_backup_path) collectors=" + (@($s.collectors | ForEach-Object { "$($_.name):installed=$($_.installed),shipped=$($_.shipped),current=$($_.current)" }) -join ' ')
}
function Format-Autostart($s) { "kind=$($s.kind) path=$($s.path) path_exists=$($s.path_exists) off_in_windows=$($s.off_in_windows)" }

# The two copies beside settings.json, in words.
function Format-Copy([string]$Own) {
    $say = { param($t) if ($null -eq $t) { 'absent' } elseif ($t -ceq $Own) { 'the user''s file' } elseif ($t -match 'reviewglass-') { "a file with ReviewGlass's entries, $($t.Length) characters" } else { "another file, $($t.Length) characters" } }
    "bak-reviewglass: $(& $say (Read-Text $P.Backup)); bak-reviewglass-last: $(& $say (Read-Text $P.Last))"
}

function Get-Fixture([string]$Name) { [IO.File]::ReadAllText((Join-Path $InDir "fixtures\$Name")) }

# Everything a scenario checks after an install, whichever way it was made.
function Test-Install([string]$S, [string]$Version, [bool]$DesktopLink) {
    Step "$S.files" 'The install folder' 'source' 'installer.nsi Section Install; tauri.conf.json bundle' 'reviewglass.exe, both collectors, uninstall.exe; after 0.2.0 LICENSE.txt and THIRD-PARTY-NOTICES.txt; nothing else' {
        $t = Test-InstalledFile (Get-Relative $P.Install) $Version; Seen $t.Ok $t.Observed
    }
    if ((Compare-AppVersion $Version '0.2.0') -gt 0) {
        # Checked as files: opening them needs Notepad, which the sandbox may not have.
        Step "$S.licence" 'The files Settings > About opens' 'readme' 'README "What is in the package"; about.rs LicenceFile::name' 'LICENSE.txt with the Apache licence, THIRD-PARTY-NOTICES.txt with other licences'' texts' {
            $own = [string](Read-Text "$($P.Install)\LICENSE.txt"); $others = [string](Read-Text "$($P.Install)\THIRD-PARTY-NOTICES.txt")
            Seen ($own -match 'Apache License' -and $others -match 'MIT') "LICENSE.txt $($own.Length) characters, THIRD-PARTY-NOTICES.txt $($others.Length)"
        }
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
    Step "$S.stop" 'The Start Menu entry Stop ReviewGlass' 'source' 'src-tauri/windows/hooks.nsh' 'taskkill.exe /IM reviewglass.exe /F /T, with ReviewGlass''s icon' {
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
function Test-Uninstall([string]$S, [string]$UserSettings, [string]$Connected) {
    Step "$S.files" 'The install folder is gone' 'source' 'installer.nsi Section Uninstall' "no $($P.Install)" {
        $n = @(Get-Relative $P.Install); Seen (-not (Test-Path -LiteralPath $P.Install)) $(if (Test-Path -LiteralPath $P.Install) { "still there with: $(Join-OrNone $n)" } else { 'gone' })
    }
    Step "$S.links" 'The shortcuts are gone' 'source' 'installer.nsi Section Uninstall; hooks.nsh' 'neither Start Menu entry, no desktop shortcut' {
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
    Step "$S.left" 'What is left in ~/.reviewglass' 'readme' 'README "Uninstalling", first point' 'nothing but the logs, the spool, measurements, reconnect.json, autostart-restore.json, restarts.json' {
        $n = @(Get-Name $P.Data); $odd = @(Get-UnnamedResidue $n); Seen ($odd.Count -eq 0) "there: $(Join-OrNone $n); not named: $(Join-OrNone $odd)"
    }
    Step "$S.outside" 'What is left elsewhere' 'readme' 'README "Uninstalling", second and third points' 'the app''s settings, the web views'' data, HKCU\Software\Sunrise Software Oy and the copies of settings.json; nothing else of ReviewGlass''s' {
        $may = @($P.Data, $P.Claude, $P.Web, (Split-Path $P.Config), 'HKCU\Software\Sunrise Software Oy')
        $new = @((Get-Snapshot).Keys | Where-Object { -not $Before.ContainsKey($_) -and $_ -match 'reviewglass|sunrise|\\\.claude$|^Run\\' } | Sort-Object)
        $odd = @($new | Where-Object { $may -notcontains $_ })
        $odd += @(Get-Name $P.Claude | Where-Object { @('settings.json', (Split-Path $P.Backup -Leaf), (Split-Path $P.Last -Leaf)) -notcontains $_ } | ForEach-Object { ".claude\$_" })
        $old = if ($odd.Count -eq 1 -and $odd[0] -eq 'HKCU\Software\sunrisesoftware') { Get-KnownBefore '0.2.1' 'the installer''s key goes by another publisher' }
        Seen ($odd.Count -eq 0) "there: $(Join-OrNone $new); beside settings.json: $(Join-OrNone (Get-Name $P.Claude)); not named: $(Join-OrNone $odd)" $old
    }
    Step "$S.copies" 'The copies of settings.json' 'readme' 'README "Installing" 3; integration.rs keep_backup' 'bak-reviewglass still the user''s own from before Connect; bak-reviewglass-last the connected file' {
        $b = Read-Text $P.Backup; $l = Read-Text $P.Last
        Seen ($b -ceq $UserSettings -and $null -ne $l -and $l -ceq $Connected) (Format-Copy $UserSettings) (Get-KnownBefore '0.2.1' 'the connected file is written over the backup')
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
    Step 'A.places' 'Nothing is written anywhere else' 'source' 'installer.nsi; adr.rg.038: the installer places files only' 'the install folder, the shortcuts, the uninstall entry, the publisher''s key in HKCU\Software; no Run value, no ~/.claude, no ~/.reviewglass' {
        $may = @($P.Install, "$($P.Menu)\ReviewGlass.lnk", "$($P.Menu)\Stop ReviewGlass.lnk", "$($P.Desktop)\ReviewGlass.lnk", "HKCU\Software\$(Get-Publisher $Job.version)", 'Uninstall\ReviewGlass')
        $new = @((Get-Snapshot).Keys | Where-Object { -not $Before.ContainsKey($_) -and $may -notcontains $_ } | Sort-Object)
        # Windows makes things of its own meanwhile; only what could be ours is judged.
        $ours = @($new | Where-Object { $_ -match 'reviewglass|sunrise|\\\.claude$|^Run\\' })
        Seen ($ours.Count -eq 0) "ReviewGlass's: $(Join-OrNone $ours); others' new since: $(Join-OrNone @($new | Where-Object { $ours -notcontains $_ }))"
    }
}

function Invoke-ScenarioB {
    Step 'B.start' 'It starts from the Start Menu' 'known' 'adr.rg.015: one process' 'one reviewglass.exe, from the install folder, its page answering' {
        Start-App; $a = @(Get-AppProcess); Seen ($a.Count -eq 1 -and $a[0].Path -eq "$($P.Install)\$($RG.Exe)") "$(Join-OrNone @($a | ForEach-Object { "$($_.Id) $($_.Path)" }))"
    }
    Step 'B.log' 'The start''s lines in the stall log' 'source' 'stall.rs spawn, revive.rs watch_all' "start build=$($Job.version) <commit>, webview watching=N of=N" {
        $s = Get-LastStart (Read-Line $P.Stall)
        Seen ($s.Version -eq $Job.version -and $s.Watching -gt 0 -and $s.Watching -eq $s.Of) "build=$($s.Version) $($s.Commit), watching=$($s.Watching) of=$($s.Of)"
    }
    Step 'B.first' 'The first start opens Settings, once' 'source' 'lib.rs spawn_integration_check' 'the drawer open on settings; integration.offered in config.json' {
        [void](Wait-Until { (Invoke-AppCommand 'dock_state' $null).open } 15)
        $d = Invoke-AppCommand 'dock_state' $null; $c = Read-Text $P.Config
        $offered = $false; if ($c) { $offered = (Read-JsonText $c).integration.offered }
        Seen ($d.open -and $d.drawer_tab -eq 'settings' -and $offered) "open=$($d.open) tab=$($d.drawer_tab) offered=$offered"
    }
    Step 'B.nobin' 'No collector is placed before Connect' 'source' 'integration.rs refresh_collectors(only_installed)' 'no ~/.reviewglass/bin, no ~/.claude' {
        $there = @($P.Bin, $P.Claude | Where-Object { Test-Path -LiteralPath $_ }); Seen ($there.Count -eq 0) (Join-OrNone $there)
    }
    Step 'B.second' 'A second start is not a second process' 'known' 'adr.rg.015' 'the same one process 8 s later' {
        $id = @(Get-AppProcess)[0].Id; Open-ShellItem "$($P.Menu)\ReviewGlass.lnk"; Start-Sleep -Seconds 8
        $a = @(Get-AppProcess); Seen ($a.Count -eq 1 -and $a[0].Id -eq $id) "was $id, now $(Join-OrNone @($a | ForEach-Object { $_.Id }))"
    }
    Step 'B.stop' 'Stop ReviewGlass ends it, web views too, and it stays ended' 'source' 'hooks.nsh; revive.rs restarts the app only from inside it' 'none left, and none 6 s later; no quit line, because it is ended from outside' {
        $n = @(Read-Line $P.Stall).Count; Stop-App; Start-Sleep -Seconds 6; $a = @(Get-AppProcess); $q = @(Get-QuitSource (Read-Line $P.Stall) $n)
        Seen ($a.Count -eq 0 -and $q.Count -eq 0) "$($a.Count) reviewglass.exe; quit lines: $(Join-OrNone $q)"
    }
    Step 'B.again' 'A later start opens nothing by itself' 'source' 'lib.rs spawn_integration_check, adr.rg.018' 'the drawer closed, the glass hidden' {
        Start-App; Start-Sleep -Seconds 3; $d = Invoke-AppCommand 'dock_state' $null; $g = Invoke-AppCommand 'glass_state' $null
        Seen (-not $d.open -and -not $g.visible) "drawer open=$($d.open), glass visible=$($g.visible)"
    }
    Step 'B.quit' 'Quit from the dock ends it and says so in the stall log' 'source' 'glass.rs app_quit; tray.rs quit_app' 'no process, and quit by=dock-button' {
        $n = @(Read-Line $P.Stall).Count
        # The page ends with the app, so its answer may never come.
        $answer = 'answered'; try { [void](Invoke-AppCommand 'app_quit' $null) } catch { $answer = $_.Exception.Message }
        $gone = Wait-Until { @(Get-AppProcess).Count -eq 0 } 20; $q = @(Get-QuitSource (Read-Line $P.Stall) $n)
        $old = if ($gone -and $q.Count -eq 0) { Get-KnownBefore '0.2.1' 'a quit leaves no line' }
        Seen ($gone -and ($q -join ',') -eq 'dock-button') "ended: $gone; quit lines: $(Join-OrNone $q); the page: $answer" $old
    }
    Step 'B.back' 'It starts again after a quit' 'known' 'adr.rg.015' 'one process' { Start-App; $a = @(Get-AppProcess); Seen ($a.Count -eq 1) "$($a.Count) process" }
    Step 'B.panic' 'No panic' 'known' 'lib.rs install_panic_log' 'no panic.log' { $t = Read-Text $P.Panic; Seen ($null -eq $t) $(if ($t) { $t } else { 'none' }) }
}

function Connect-App([string]$Existing) { Invoke-AppCommand 'integration_connect' @{ existing = $Existing } }

function Invoke-ScenarioC {
    $own = Get-Fixture 'settings-own.json'
    Step 'C.none' 'Without Claude Code' 'source' 'integration.rs state_at' 'settings absent, no status line, no hook, not connected; both collectors shipped, none installed' {
        $s = Get-Integration
        $c = @($s.collectors)
        Seen ($s.settings -eq 'absent' -and $s.status_line.kind -eq 'none' -and -not $s.hook -and -not $s.connected -and $c.Count -eq 2 -and @($c | Where-Object { $_.shipped -and -not $_.installed }).Count -eq 2) (Format-Integration $s)
    }
    Step 'C.own' 'With settings of the user''s own' 'source' 'integration.rs status_line_state' 'settings ok, status line other: echo my-own-line' {
        Write-Text $P.Settings $own; $s = Get-Integration
        Seen ($s.settings -eq 'ok' -and $s.status_line.kind -eq 'other' -and $s.status_line.command -eq 'echo my-own-line' -and -not $s.connected) "$(Format-Integration $s) command=$($s.status_line.command)"
    }
    Step 'C.chain' 'Connect, keeping the user''s status line' 'source' 'integration.rs connect_at' 'connected and chained; both collectors in ~/.reviewglass/bin, the same as the shipped' {
        $s = Connect-App 'chain'
        Seen ($s.connected -and $s.chained -and @($s.collectors | Where-Object { $_.installed -and $_.current }).Count -eq 2) (Format-Integration $s)
    }
    Step 'C.written' 'What Connect wrote' 'source' 'integration.rs plan_connect; adr.rg.038' 'every key of the user''s own, in its place; ReviewGlass''s status line and one more PostToolUse group, forward slashes' {
        $w = @(Test-ConnectedSetting $own (Read-Text $P.Settings) $P.Bin); Seen ($w.Count -eq 0) $(if ($w.Count) { $w -join '; ' } else { "keys: $((Get-JsonKey (Read-Text $P.Settings)) -join ', ')" })
    }
    Step 'C.backup' 'The copy from before Connect' 'readme' 'README "Installing" 3' 'settings.json.bak-reviewglass, byte for byte the file before Connect; no -last' {
        Seen ((Read-Text $P.Backup) -ceq $own -and $null -eq (Read-Text $P.Last)) (Format-Copy $own)
    }
    Step 'C.line' 'The status line collector, chained' 'source' 'bin/statusline.rs CHAIN_TIMEOUT, shell_for' 'prints my-own-line, exit 0 every time (the user''s command has 5 s, through PowerShell where there is no Git Bash)' {
        # Every call counts: a line that comes one time in three is a line lost.
        $tries = foreach ($i in 1..3) { $r = Invoke-Collector "$($P.Bin)\reviewglass-statusline.exe" (Get-Fixture 'statusline-payload.json'); $r.Text = $r.Output.Trim(); $r }
        $lost = @($tries | Where-Object { $_.ExitCode -ne 0 -or $_.Text -ne 'my-own-line' })
        $old = if (@($tries | Where-Object { $_.ExitCode -ne 0 }).Count -eq 0) { Get-KnownBefore '0.2.2' 'the user''s command had 1.5 s' }
        Seen ($lost.Count -eq 0) (@($tries | ForEach-Object { "'$($_.Text)' exit $($_.ExitCode) in $($_.Ms) ms" }) -join '; then ') $old
    }
    Step 'C.record' 'The session record in the spool' 'source' 'bin/statusline.rs store' '~/.reviewglass/spool/sessions/install-test-session.json with the payload' {
        $t = Read-Text "$($P.Data)\spool\sessions\install-test-session.json"
        if ($null -eq $t) { return Seen $false 'no record' }
        $j = Read-JsonText $t; Seen ($j.observed_at_ms -gt 0 -and $j.status.session_id -eq 'install-test-session') "observed_at_ms=$($j.observed_at_ms) session_id=$($j.status.session_id)"
    }
    Step 'C.slow' 'A line of the user''s own that is slow, and one that never ends' 'source' 'bin/statusline.rs CHAIN_TIMEOUT, main' 'after 2.5 s: the user''s line; never: ReviewGlass''s own, and the record stored 3 s or more before it' {
        $was = Read-Text $P.Record
        try {
            $slow, $never = foreach ($c in 'Start-Sleep -Milliseconds 2500; echo my-own-line', 'Start-Sleep 60') {
                Write-Text $P.Record $was.Replace('echo my-own-line', $c)
                $r = Invoke-Collector "$($P.Bin)\reviewglass-statusline.exe" (Get-Fixture 'statusline-payload.json')
                $r.Early = ([DateTime]::UtcNow - (Get-Item -LiteralPath "$($P.Data)\spool\sessions\install-test-session.json").LastWriteTimeUtc).TotalSeconds
                $r.Text = $r.Output.Trim(); $r
            }
        } finally { if ($was) { Write-Text $P.Record $was } }
        $ok = $slow.Text -eq 'my-own-line' -and $never.Text -like 'proj *' -and $never.Early -ge 3 -and $slow.ExitCode -eq 0 -and $never.ExitCode -eq 0
        Seen $ok ("slow: '{0}' in {1} ms; never: '{2}' in {3} ms, stored {4:N1} s before the end" -f $slow.Text, $slow.Ms, $never.Text, $never.Ms, $never.Early) (Get-KnownBefore '0.2.2' 'the user''s command had 1.5 s and the record was stored after it')
    }
    Step 'C.hook' 'The hook collector' 'source' 'bin/hook.rs: "Print nothing", "Never store content"' 'exit 0, prints nothing, one event file naming the path and holding none of the edit' {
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
    Step 'C.refresh' 'A start replaces a collector that differs' 'source' 'lib.rs spawn_integration_check; adr.rg.038' 'the hook collector is the shipped one again, no .old or .new beside it' {
        Stop-App; Write-Text "$($P.Bin)\reviewglass-hook.exe" 'an older one'; Start-App
        $same = { (Get-FileHash -LiteralPath "$($P.Bin)\reviewglass-hook.exe").Hash -eq (Get-FileHash -LiteralPath "$($P.Install)\reviewglass-hook.exe").Hash }
        $ok = Wait-Until $same 15; $n = @(Get-Name $P.Bin); Seen ($ok -and $n.Count -eq 2) "same as shipped: $ok; bin holds $(Join-OrNone $n)"
    }
    # What Disconnect finds, to be told from what it leaves.
    $script:Found = Read-Text $P.Settings
    Step 'C.back' 'Disconnect' 'source' 'integration.rs plan_disconnect' 'the user''s content and order again; the record gone; the collectors left' {
        $s = Invoke-AppCommand 'integration_disconnect' $null; $c = Compare-JsonText $own (Read-Text $P.Settings)
        Seen (-not $s.connected -and $c.SameContent -and $c.SameOrder -and -not (Test-Path -LiteralPath $P.Record) -and @(Get-Name $P.Bin).Count -eq 2) "same content: $($c.SameContent), same order: $($c.SameOrder), record left: $(Test-Path -LiteralPath $P.Record), bin: $(Join-OrNone (Get-Name $P.Bin))"
    }
    $overwrites = 'Disconnect writes the connected file over the backup'
    Step 'C.backup2' 'The copies after Disconnect' 'readme' 'README "Installing" 3; integration.rs keep_backup' 'bak-reviewglass still the file from before Connect; -last the file Disconnect found' {
        Seen ((Read-Text $P.Backup) -ceq $own -and $null -ne $Found -and (Read-Text $P.Last) -ceq $Found) (Format-Copy $own) (Get-KnownBefore '0.2.1' $overwrites)
    }
    $script:Now = Read-Text $P.Settings
    Step 'C.replace' 'Connect again, replacing the user''s status line' 'source' 'integration.rs plan_connect' 'connected, not chained; the collector prints ReviewGlass''s line' {
        $s = Connect-App 'replace'; $r = Invoke-Collector "$($P.Bin)\reviewglass-statusline.exe" (Get-Fixture 'statusline-payload.json')
        $dot = " $([char]0xB7) "; $want = 'proj', 'Opus', 'ctx 5%', '5h 7%' -join $dot
        Seen ($s.connected -and -not $s.chained -and $r.ExitCode -eq 0 -and $r.Output.Trim() -ceq $want) "$(Format-Integration $s); printed '$($r.Output.Trim())'"
    }
    Step 'C.backup3' 'The copies after connecting anew' 'readme' 'README "Installing" 3: "until you connect anew"' 'bak-reviewglass the settings as they were at this Connect; -last gone' {
        Seen ($null -ne $Now -and (Read-Text $P.Backup) -ceq $Now -and $null -eq (Read-Text $P.Last)) (Format-Copy $Now)
    }
    Step 'C.back2' 'Settings changed by hand while connected, then Disconnect' 'source' 'integration.rs plan_disconnect' 'the user''s status line back, the change kept, the order kept' {
        $script:Edited = (Read-Text $P.Settings).Replace('"dark"', '"light"'); Write-Text $P.Settings $Edited
        [void](Invoke-AppCommand 'integration_disconnect' $null); $c = Compare-JsonText $own.Replace('"dark"', '"light"') (Read-Text $P.Settings)
        Seen ($Edited -match '"light"' -and $c.SameContent -and $c.SameOrder) "same content: $($c.SameContent), same order: $($c.SameOrder)"
    }
    Step 'C.backup4' 'The copies after that' 'source' 'integration.rs keep_backup' 'bak-reviewglass from before Connect; -last with the change made by hand' {
        Seen ($null -ne $Now -and (Read-Text $P.Backup) -ceq $Now -and (Read-Text $P.Last) -ceq $Edited) (Format-Copy $Now) (Get-KnownBefore '0.2.1' $overwrites)
    }
    Step 'C.part' 'Another tool takes the status line while connected; Connect; Disconnect' 'source' 'integration.rs connect_with, has_ours' 'Connect says it will keep -last, completes the connection and leaves bak-reviewglass; Disconnect gives the other tool''s line back' {
        Write-Text $P.Settings $own; [void](Connect-App 'chain')
        $part = (Read-Text $P.Settings) -replace '"[^"]*reviewglass-statusline\.exe"', '"echo another-line"'; Write-Text $P.Settings $part
        $says = [string](Get-Integration).connect_backup_path
        $s = Connect-App 'chain'; $first = Read-Text $P.Backup; $kept = Read-Text $P.Last
        [void](Invoke-AppCommand 'integration_disconnect' $null); $line = (Read-JsonText (Read-Text $P.Settings)).statusLine.command
        Seen ($says -like '*/settings.json.bak-reviewglass-last' -and $s.connected -and $first -ceq $own -and $kept -ceq $part -and (Read-Text $P.Backup) -ceq $own -and $line -eq 'echo another-line') "said: '$($says.Split('/')[-1])'; connected=$($s.connected); after Connect the first copy is the user's: $($first -ceq $own), -last is the part file: $($kept -ceq $part); after Disconnect: $(Format-Copy $own); status line: $line" $(if ($s.connected -and $line -eq 'echo another-line') { Get-KnownBefore '0.2.1' $overwrites })
    }
    Step 'C.oldcopy' 'A copy that an older version left with ReviewGlass''s entries in it' 'source' 'integration.rs has_users_backup' 'not offered as the user''s own (backup_exists false)' {
        $keep = Read-Text $P.Backup; Write-Text $P.Backup $Found; $s = Get-Integration; Write-Text $P.Backup $keep
        Seen (-not $s.backup_exists) "backup_exists=$($s.backup_exists)" (Get-KnownBefore '0.2.1' 'any file of that name counts')
    }
    Step 'C.later' 'Keys the user adds after Connect, through a Disconnect' 'source' 'adr.rg.038: "removes exactly ReviewGlass''s entries"' 'theme, model, env, language, verbose, outputStyle' {
        Write-Text $P.Settings (Get-Fixture 'settings-plain.json'); [void](Connect-App 'chain')
        $t = (Read-Text $P.Settings).TrimEnd(); Write-Text $P.Settings ($t.Substring(0, $t.Length - 1).TrimEnd() + ', "language": "fi", "verbose": true, "outputStyle": "plain"}')
        [void](Invoke-AppCommand 'integration_disconnect' $null)
        $k = (Get-JsonKey (Read-Text $P.Settings)) -join ', '
        $old = if ((($k -split ', ' | Sort-Object) -join ',') -eq 'env,language,model,outputStyle,theme,verbose') { Get-KnownBefore '0.2.1' 'the last key moves into the gap' }
        Seen ($k -ceq 'theme, model, env, language, verbose, outputStyle') $k $old
    }
    # As the user would have it for the scenarios that follow: connected, chained.
    Step 'C.ready' 'Connected again for the next scenarios' 'known' '' 'connected and chained' { Write-Text $P.Settings $own; $s = Connect-App 'chain'; Seen ($s.connected -and $s.chained) (Format-Integration $s) }
}

function Get-Autostart { Invoke-AppCommand 'autostart_state' $null }

function Invoke-ScenarioD {
    $want = Get-ExpectedRunCommand $P.Install
    Step 'D.off' 'Off until turned on' 'known' 'adr.rg.039' 'kind=off, no Run value' { $s = Get-Autostart; Seen ($s.kind -eq 'off' -and $null -eq (Get-RegValue $RG.RunKey $RG.Product)) (Format-Autostart $s) }
    Step 'D.on' 'Turned on' 'source' 'autostart.rs command_for' $want { $s = Invoke-AppCommand 'autostart_set' @{ on = $true }; $v = Get-RegValue $RG.RunKey $RG.Product; Seen ($s.kind -eq 'on' -and $s.path_exists -and $v -ceq $want) "$(Format-Autostart $s); Run: $v" }
    Step 'D.signin' 'What a sign-in runs: that command line' 'source' 'autostart.rs note_start; adr.rg.018' 'one process, by=windows-sign-in, the drawer closed, the glass hidden' {
        Stop-App; $before = Get-StartCount
        Start-CommandLine (Get-RegValue $RG.RunKey $RG.Product); Wait-AppReady; [void](Wait-Until { (Get-StartCount) -gt $before } 20)
        Start-Sleep -Seconds 3
        $a = @(Get-AppProcess); $l = Get-LastStart (Read-Line $P.Stall); $d = Invoke-AppCommand 'dock_state' $null; $g = Invoke-AppCommand 'glass_state' $null
        Seen ($a.Count -eq 1 -and $l.BySignIn -and -not $d.open -and -not $g.visible) "$($a.Count) process, by sign-in: $($l.BySignIn), drawer open=$($d.open), glass visible=$($g.visible)"
    }
    Step 'D.windows' 'Switched off in Windows (as Task Manager writes it)' 'known' 'StartupApproved\Run, first byte 3; autostart.rs' 'kind=off-in-windows' {
        Set-RegValue $RG.ApprovedKey $RG.Product (Get-StartupApprovedData $false); $s = Get-Autostart; Seen ($s.kind -eq 'off-in-windows' -and $s.off_in_windows) (Format-Autostart $s)
    }
    Step 'D.windows2' 'And on again there' 'known' 'StartupApproved\Run, first byte 2' 'kind=on' { Set-RegValue $RG.ApprovedKey $RG.Product (Get-StartupApprovedData $true); $s = Get-Autostart; Seen ($s.kind -eq 'on') (Format-Autostart $s) }
    Step 'D.other' 'The value names another copy' 'source' 'autostart.rs classify' 'kind=other-copy, its path, path_exists=false' {
        Set-RegValue $RG.RunKey $RG.Product '"C:\Another place\reviewglass.exe" --autostart'; $s = Get-Autostart
        Seen ($s.kind -eq 'other-copy' -and $s.path -eq 'C:\Another place\reviewglass.exe' -and -not $s.path_exists) (Format-Autostart $s)
    }
    Step 'D.take' 'Use this copy' 'source' 'autostart.rs set_at' $want { $s = Invoke-AppCommand 'autostart_set' @{ on = $true }; $v = Get-RegValue $RG.RunKey $RG.Product; Seen ($s.kind -eq 'on' -and $v -ceq $want) "$(Format-Autostart $s); Run: $v" }
    Step 'D.toggle' 'Off removes the value; on again for the uninstall' 'source' 'autostart.rs set_at' 'kind=off and no value, then on' {
        $s = Invoke-AppCommand 'autostart_set' @{ on = $false }; $v = Get-RegValue $RG.RunKey $RG.Product; $t = Invoke-AppCommand 'autostart_set' @{ on = $true }
        Seen ($s.kind -eq 'off' -and $null -eq $v -and $t.kind -eq 'on') "$(Format-Autostart $s), value: $(if ($v) { $v } else { 'none' }); then kind=$($t.kind)"
    }
}

# The uninstaller's own window, as Settings > Apps opens it, and no to its question.
function Invoke-ScenarioU {
    $exe = "$($P.Install)\uninstall.exe"
    Step 'U.cancel' 'The uninstaller, Cancel at "ReviewGlass is running"' 'readme' 'README "Uninstalling": "Cancel there leaves everything as it was"; hooks.nsh PREUNINSTALL' 'the same process, files, settings.json and Run value; no marker, no -last copy' {
        # With nothing running there is no question to say no to, and it would uninstall.
        if (@(Get-AppProcess).Count -eq 0) { return Seen $false 'ReviewGlass was not running, so this was not tried' }
        $look = { "process $(Join-OrNone @(Get-AppProcess | ForEach-Object { $_.Id }))", "files $((Get-Relative $P.Install | Sort-Object) -join ',')", "entry $($null -ne (Get-RegTable $RG.UninstallKey))", "Run $(Get-RegValue $RG.RunKey $RG.Product)", "bin $(Join-OrNone (Get-Name $P.Bin))",
            "markers $(Join-OrNone @($P.Reconnect, $P.Restore, $P.Last | Where-Object { Test-Path -LiteralPath $_ } | ForEach-Object { Split-Path $_ -Leaf }))", "settings $(Read-Text $P.Settings)" }
        $was = @(& $look); $g = (Invoke-Wizard $exe 'cancel') -join ' >> '; $now = @(& $look)
        $changed = @(for ($i = 0; $i -lt $was.Count; $i++) { if ($was[$i] -cne $now[$i]) { "$($was[$i].Split(' ')[0]): $(if ($was[$i] -like 'settings *') { 'other content' } else { "'$($was[$i])' became '$($now[$i])'" })" } })
        Seen ($g -match 'is running' -and $was[2] -eq 'entry True' -and $changed.Count -eq 0) "changed: $(Join-OrNone $changed); pages: $g" $(if ($now[2] -eq 'entry True') { Get-KnownBefore '0.2.1' 'a cancelled uninstall has already disconnected' })
    }
    Step 'U.ready' 'Connected and starting with Windows, for the uninstall' 'known' '' 'connected, chained, kind=on, one process' {
        $s = Get-Integration; if (-not $s.connected) { Write-Text $P.Settings (Get-Fixture 'settings-own.json'); $s = Connect-App 'chain' }
        $a = Invoke-AppCommand 'autostart_set' @{ on = $true }; $n = @(Get-AppProcess).Count
        Seen ($s.connected -and $s.chained -and $a.kind -eq 'on' -and $n -eq 1) "$(Format-Integration $s); $(Format-Autostart $a); $n process"
    }
}

# Uninstall with ReviewGlass running, connected and starting with Windows; then what an
# install within the hour, and one long after, make of what it left.
function Invoke-ScenarioF {
    $own = Get-Fixture 'settings-own.json'; $file = Join-Path $P.Work $Job.installer
    $lines = @(Read-Line $P.Stall).Count; $connected = [string](Read-Text $P.Settings)
    Step 'F.exit' 'The silent uninstall, with ReviewGlass running' 'source' 'installer.nsi Section Uninstall; process.nsh' 'exit 0, the running app ended' { $n = @(Get-AppProcess).Count; $c = Uninstall-Silent; $a = @(Get-AppProcess).Count; Seen ($c -eq 0 -and $n -eq 1 -and $a -eq 0) "exit $c; running before $n, after $a" }
    Step 'F.quit' 'What the stall log says of that end' 'source' 'session_end.rs: WM_ENDSESSION, which the Restart Manager sends too' 'recorded: by=restart-manager if the Restart Manager''s message reached the app (by=windows-session-end before 0.2.1''s last change), else none' -Note { Seen $true "quit lines: $(Join-OrNone @(Get-QuitSource (Read-Line $P.Stall) $lines))" }
    Save-Evidence 'after-uninstall'
    Test-Uninstall 'F' $own $connected
    Step 'F.within' 'Installed again within the hour (what an upgrade that uninstalls first is)' 'readme' 'README "Uninstalling": "an install within the hour"; restore_at in integration.rs and autostart.rs' 'connected and chained as before, the Run value back, both markers gone' {
        $c = Install-Silent $file; $w = @(Test-ConnectedSetting $own (Read-Text $P.Settings) $P.Bin); $v = Get-RegValue $RG.RunKey $RG.Product
        $chain = $false; $r = Read-Text $P.Record; if ($r) { $chain = (Read-JsonText $r).chain }
        $left = @($P.Reconnect, $P.Restore | Where-Object { Test-Path -LiteralPath $_ })
        Seen ($c -eq 0 -and $w.Count -eq 0 -and $chain -and $v -ceq (Get-ExpectedRunCommand $P.Install) -and $left.Count -eq 0) "exit $c; settings: $(Join-OrNone $w) wrong; chain=$chain; Run: $v; markers left: $(Join-OrNone $left)"
    }
    Step 'F.resumed' 'The copy from before Connect, through that' 'source' 'integration.rs connect_with(resume)' 'bak-reviewglass still the user''s own from before the first Connect' { Seen ((Read-Text $P.Backup) -ceq $own) (Format-Copy $own) (Get-KnownBefore '0.2.1' 'the backup is written again') }
    # The same by hand, with OK: the question comes once, before anything is undone.
    $connected = [string](Read-Text $P.Settings)
    Step 'U.ok' 'The uninstaller, OK at "ReviewGlass is running"' 'source' 'hooks.nsh PREUNINSTALL; process.nsh' 'the question once, then through to Close; the app ended' {
        Start-App; $g = Invoke-Wizard "$($P.Install)\uninstall.exe" 'in-place'; $asked = @($g | Where-Object { $_ -match 'is running' }).Count
        Seen ($asked -eq 1 -and @(Get-AppProcess).Count -eq 0) "asked $asked times; pages: $($g -join ' >> ')"
    }
    Test-Uninstall 'U' $own $connected
    Step 'F.later' 'Installed two hours after an uninstall' 'source' 'integration.rs RECONNECT_WITHIN_S' 'not connected, no Run value, both markers gone' {
        if ($null -ne (Get-RegTable $RG.UninstallKey)) { [void](Uninstall-Silent) }
        $made = @($P.Reconnect, $P.Restore | Where-Object { Test-Path -LiteralPath $_ })
        foreach ($m in $made) { $t = Read-Text $m; $at = [long](Read-JsonText $t).at; Write-Text $m ($t -replace "\b$at\b", [string]($at - 7200)) }
        $c = Install-Silent $file; $x = Compare-JsonText $own (Read-Text $P.Settings); $v = Get-RegValue $RG.RunKey $RG.Product
        $left = @($P.Reconnect, $P.Restore | Where-Object { Test-Path -LiteralPath $_ })
        Seen ($made.Count -eq 2 -and $c -eq 0 -and $x.SameContent -and $null -eq $v -and $left.Count -eq 0) "markers made: $($made.Count); exit $c; the user's own settings: $($x.SameContent); Run: $(if ($v) { $v } else { 'none' }); markers left: $(Join-OrNone $left)"
    }
    Step 'F.stale' 'Uninstalled while not connected, with an old marker about' 'source' 'integration.rs remove_at' 'the marker is gone' {
        $at = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() - 7200
        Write-Text $P.Reconnect "{`"at`": $at, `"record`": {`"previous_status_line`": null, `"chain`": false}}"
        $c = Uninstall-Silent; $there = Test-Path -LiteralPath $P.Reconnect
        Seen ($c -eq 0 -and -not $there) "exit $c; the marker is there: $there" $(if ($c -eq 0) { Get-KnownBefore '0.2.1' 'an old marker stays' })
    }
    Step 'F.data' 'Uninstalled with "Delete the application data"' 'readme' 'README "Uninstalling": it "removes these three"; installer.nsi /DELETEAPPDATA' 'the app''s settings, the web views'' data and the installer''s registry key gone' {
        $c = Install-Silent $file; Start-App; Stop-App; $had = @((Split-Path $P.Config), $P.Web | Where-Object { Test-Path -LiteralPath $_ }).Count
        $c += Uninstall-Silent '/DELETEAPPDATA'; $left = @((Split-Path $P.Config), $P.Web | Where-Object { Test-Path -LiteralPath $_ })
        if ($null -ne (Get-RegTable (Get-InstallKey $Job.version))) { $left += "HKCU\$(Get-InstallKey $Job.version)" }
        Seen ($c -eq 0 -and $had -eq 2 -and $left.Count -eq 0) "exit codes $c; folders before: $had of 2; left: $(Join-OrNone $left)"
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
    Step "$S.key" 'The install is where the old one was, under this version''s publisher' 'source' 'installer.nsi GetPreviousInstallLocation, MANUPRODUCTKEY' "$($P.Install) in HKCU\$(Get-InstallKey $Job.version); one entry in Settings > Apps" {
        $k = Get-RegTable (Get-InstallKey $Job.version); $at = if ($k) { $k[''] }; $n = @(Get-RegChild 'Software\Microsoft\Windows\CurrentVersion\Uninstall' | Where-Object { $_ -match 'reviewglass' })
        Seen ($at -eq $P.Install -and $n.Count -eq 1) "key: $at; entries: $(Join-OrNone $n)"
    }
    if ((Get-Publisher $Job.fromVersion) -ne (Get-Publisher $Job.version)) {
        Step "$S.oldkey" 'The old publisher''s key' 'source' 'installer.nsi: nothing removes it' "recorded: HKCU\$(Get-InstallKey $Job.fromVersion) stays; README does not name it" -Note { Seen $true $(if ($null -ne (Get-RegTable (Get-InstallKey $Job.fromVersion))) { 'still there' } else { 'gone' }) }
    }
    Step "$S.copy" 'The copy from before Connect' 'source' 'integration.rs has_users_backup, keep_backup' 'bak-reviewglass is the user''s settings, with nothing of ReviewGlass''s, whatever the older uninstaller wrote there' {
        $b = Read-Text $P.Backup; if ($null -eq $b) { return Seen $false 'no copy' }
        $c = Compare-JsonText $own $b; Seen ($c.SameContent -and $c.SameOrder) (Format-Copy $own)
    }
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
    Step "$S.state" 'It says it is connected, with this version''s collectors' 'source' 'lib.rs refresh_collectors' 'connected, chained, both collectors current; two files in bin' {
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
        Invoke-Scenario 'U' 'An uninstall cancelled' { Invoke-ScenarioU }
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
