# The pretend machine selftest.ps1 runs the scenarios against. It replaces every function
# of in-sandbox.ps1's "the machine" section: the registry is a table, the profile a temp
# folder, and ReviewGlass a few functions that do to files what its code reads as doing.
# A case can break one behaviour, and must then fail exactly the steps that watch it.
#
# What it changes goes through Assert-Allowed as well (lib.ps1): files under the
# self-test's own temp folder and nothing else. The functions it replaces refuse to run
# here, so one forgotten below stops the self-test instead of touching this machine.
#
# Dot-sourced: these definitions must stand after in-sandbox.ps1's own.

. (Join-Path $PSScriptRoot 'in-sandbox.ps1') -LoadOnly

$script:Fake = $null

function Get-PretendCase {
    $known = 'C.backup2', 'C.later', 'F.left', 'F.outside'
    @(
        @{ Name = 'healthy'; Version = '0.2.0'; From = '0.1.0'; Break = ''; Web = 'registered'; Fails = @(); Known = $known }
        @{ Name = 'from-a-version-with-the-switch'; Version = '0.3.0'; From = '0.2.0'; Break = ''; Web = 'registered'; Fails = @(); Known = $known }
        @{ Name = 'webview2-not-registered'; Version = '0.2.1'; From = $null; Break = ''; Web = 'files'; Fails = @(); Known = $known }
        @{ Name = 'no-webview2'; Version = '0.2.0'; From = $null; Break = ''; Web = 'absent'; Fails = @('A.exit') }
        @{ Name = 'licences-missing'; Version = '0.2.1'; From = $null; Break = 'licences'; Web = 'registered'; Fails = @('A.files', 'M.files') }
        @{ Name = 'uninstall-leaves-the-collectors'; Version = '0.2.0'; From = $null; Break = 'bin'; Web = 'registered'; Fails = @('F.bin', 'F.left') }
        @{ Name = 'connection-not-restored'; Version = '0.2.0'; From = '0.1.0'; Break = 'restore'; Web = 'registered'; Fails = @('F.within', 'F.later', 'E2.conn', 'E2.state') }
        @{ Name = 'a-second-process'; Version = '0.2.0'; From = $null; Break = 'second'; Web = 'registered'; Fails = @('B.second') }
        @{ Name = 'app-cannot-be-reached'; Version = '0.2.0'; From = $null; Break = 'port'; Web = 'registered'; Fails = @('B.start', 'B.first', 'B.again', 'C.none', 'C.own', 'C.chain', 'C.written', 'C.backup', 'C.line', 'C.record', 'C.hook', 'C.junk', 'C.refresh', 'C.back', 'C.backup2', 'C.replace', 'C.back2', 'C.later', 'C.ready', 'D.off', 'D.on', 'D.signin', 'D.windows', 'D.windows2', 'D.other', 'D.take', 'D.toggle', 'F.exit', 'F.kept', 'F.within', 'F.later', 'M.run') }
    )
}

# ---- the machine, pretended -----------------------------------------------------------------

function Start-Sleep { }
function Wait-Until([scriptblock]$Test, [int]$TimeoutS, [int]$EveryMs = 500) { foreach ($i in 1..2) { if (& $Test) { return $true } }; $false }

function Get-RegValue([string]$Key, [string]$Name) { if ($Fake.Reg.ContainsKey($Key)) { , $Fake.Reg[$Key][$Name] } else { $null } }
function Get-RegTable([string]$Key) { if ($Fake.Reg.ContainsKey($Key)) { $Fake.Reg[$Key].Clone() } else { $null } }
function Get-RegChild([string]$Key) { $n = $Key.Length + 1; @($Fake.Reg.Keys | Where-Object { $_.StartsWith("$Key\") } | ForEach-Object { $_.Substring($n).Split('\')[0] } | Sort-Object -Unique) }
function Set-RegValue([string]$Key, [string]$Name, $Value) { if (-not $Fake.Reg.ContainsKey($Key)) { $Fake.Reg[$Key] = @{} }; $Fake.Reg[$Key][$Name] = $Value }
function Remove-RegValue([string]$Key, [string]$Name) { if ($Fake.Reg.ContainsKey($Key)) { $Fake.Reg[$Key].Remove($Name) } }
function Remove-RegTree([string]$Key) { $Fake.Reg.Remove($Key) }

function Get-WebView2Fact {
    $v = 'C:\pretend\EdgeWebView\Application\155.0.1.1'
    @{ Registered = @(if ($Fake.Web -eq 'registered') { '155.0.1.1' }); Files = @(if ($Fake.Web -ne 'absent') { $v }); Edge = @() }
}
function Register-WebView2([string]$Folder) { if (-not $Folder) { throw 'no folder' }; $Fake.Web = 'registered' }
function Enable-RemoteDebugging { }
function Get-InstallerFact([string]$Path) {
    $v = Get-InstallerVersion $Path
    @{ Sha256 = 'pretend'; FileVersion = $v; ProductVersion = $v; ProductName = 'ReviewGlass'; Signature = 'NotSigned'; Icon = [Drawing.SystemIcons]::Application }
}

function Set-PretendLink([string]$Path, [string]$Target, [string]$Arguments, [string]$Icon) { Write-Text $Path (ConvertTo-Json @{ Target = $Target; Arguments = $Arguments; Icon = $Icon }) }
function Get-LinkInfo([string]$Path) { $t = Read-Text $Path; if ($null -eq $t) { return $null }; $j = $t | ConvertFrom-Json; @{ Target = $j.Target; Arguments = $j.Arguments; Icon = $j.Icon } }
function Get-ExeVersion([string]$Path) { (Read-Text $Path).Split(' ')[-1] }

function Get-AppProcess { @($Fake.Running | ForEach-Object { [pscustomobject]@{ Id = $_; Path = "$($P.Install)\reviewglass.exe" } }) }
function Get-AppWebView { @($Fake.Running) }
function Get-InstallerProcess { if ($Fake.Wizard.Count) { @(1) } else { @() } }

function Invoke-Program([string]$Exe, [string]$Arguments, [int]$TimeoutS) {
    if ($Arguments -notmatch '/S$') { throw "not silent: $Exe $Arguments" }
    if ((Split-Path $Exe -Leaf) -eq 'uninstall.exe') { Uninstall-Pretend; return 0 }
    if ($Fake.Web -ne 'registered') { return 2 }
    Install-Pretend (Get-InstallerVersion $Exe)
    0
}

function Start-Pretend([bool]$SignIn) {
    Assert-Allowed 'change the pretend machine' @($P.Values)
    if ($Fake.Running.Count) { if ($Fake.Break -eq 'second') { $Fake.Running += 999 }; return }
    $v = Get-ExeVersion "$($P.Install)\reviewglass.exe"
    $Fake.Pid++; $Fake.Running = @($Fake.Pid); $Fake.Drawer = $false
    $lines = @()
    if ((Compare-AppVersion $v '0.2.0') -ge 0) { $lines += 'd t webview watching=4 of=4' }
    if ($SignIn) { $lines += 'd t start by=windows-sign-in' }
    $lines += "d t start build=$v abcdef0"
    New-Item -ItemType Directory -Force $P.Data | Out-Null
    Add-Content -LiteralPath $P.Stall -Value $lines
    foreach ($c in $RG.Collectors) { if (Test-Path -LiteralPath "$($P.Bin)\$c") { Copy-Item -LiteralPath "$($P.Install)\$c" -Destination $P.Bin -Force } }
    if (-not (Test-Path -LiteralPath $P.Config)) { Write-Text $P.Config '{"integration":{"offered":true}}'; $Fake.Drawer = -not (Get-PretendState).connected }
}

function Open-ShellItem([string]$Path) {
    switch -Regex ($Path) {
        'Stop ReviewGlass\.lnk$' { $Fake.Running = @(); break }
        'ReviewGlass\.lnk$' { Start-Pretend $false; break }
        '-setup\.exe$' {
            $Fake.Setup = Get-InstallerVersion $Path
            $Fake.Wizard = New-Object System.Collections.ArrayList
            $old = Get-RegTable $RG.UninstallKey
            [void]$Fake.Wizard.Add('Welcome'); if ($old) { [void]$Fake.Wizard.Add('Choice') }
            foreach ($x in 'Directory', 'Work', 'Finish') { [void]$Fake.Wizard.Add($x) }
            break
        }
        default { throw "nothing opens $Path" }
    }
}
function Open-FromHere([string]$Path) { Open-ShellItem $Path }
function Start-CommandLine([string]$Command) {
    $c = Split-CommandLine $Command
    if (-not (Test-Path -LiteralPath $c.Program)) { throw "no such program: $($c.Program)" }
    Start-Pretend ($c.Arguments -eq '--autostart')
}

function Get-InstallerWindow {
    if (-not $Fake.Wizard.Count) { return }
    $page = [string]$Fake.Wizard[0]
    $c = @([pscustomobject]@{ Id = 1200; Class = 'Static'; Text = $page; Enabled = $true; Visible = $true; Handle = 0 })
    if ($page -eq 'Running') { $c[0].Text = "ReviewGlass is running!`nClick OK to kill it" }
    if ($page -eq 'Choice') { foreach ($t in 'Uninstall before installing', 'Do not uninstall') { $c += [pscustomobject]@{ Id = 1201; Class = 'Button'; Text = $t; Enabled = $true; Visible = $true; Handle = $t } } }
    $c += [pscustomobject]@{ Id = 1; Class = 'Button'; Text = '&Next >'; Enabled = $true; Visible = $true; Handle = 1 }
    [pscustomobject]@{ Handle = 1; Title = 'ReviewGlass Setup'; Enabled = $true; Controls = $c }
}

function Send-WizardStep($Window, $Step) {
    $page = [string]$Fake.Wizard[0]; $Fake.Wizard.RemoveAt(0)
    if ($page -eq 'Choice') {
        $Fake.UninstallFirst = $Step.Check.Handle -like 'Uninstall*'
        if ($Fake.UninstallFirst) { if ($Fake.Running.Count) { $Fake.Wizard.Insert(0, 'Running') }; [void]$Fake.Wizard.Insert($Fake.Wizard.Count - 3, 'Uninstalled') }
    } elseif ($page -eq 'Uninstalled') { Uninstall-Pretend }
    elseif ($page -eq 'Directory' -and $Fake.Running.Count) { $Fake.Wizard.Insert(0, 'Running') }
    elseif ($page -eq 'Running') { $Fake.Running = @() }
    elseif ($page -eq 'Work') { Install-Pretend $Fake.Setup }
    elseif ($page -eq 'Finish') { Start-Pretend $false }
}

# ---- ReviewGlass, pretended ---------------------------------------------------------------------

function Install-Pretend([string]$Version) {
    Assert-Allowed 'change the pretend machine' @($P.Values)
    $Fake.Running = @()
    $files = @('reviewglass.exe', 'uninstall.exe') + $RG.Collectors
    if ((Compare-AppVersion $Version '0.2.0') -gt 0 -and $Fake.Break -ne 'licences') { $files += 'LICENSE', 'THIRD-PARTY-NOTICES.md' }
    foreach ($f in $files) { Write-Text "$($P.Install)\$f" "$f $Version" }
    $e = Get-ExpectedUninstallEntry $Version $P.Install
    $Fake.Reg[$RG.UninstallKey] = @{ EstimatedSize = 1 }
    foreach ($k in $e.Keys) { $Fake.Reg[$RG.UninstallKey][$k] = $e[$k] }
    Set-RegValue $RG.InstallKey '' $P.Install
    $exe = "$($P.Install)\reviewglass.exe"
    Set-PretendLink "$($P.Menu)\ReviewGlass.lnk" $exe '' ''
    Set-PretendLink "$($P.Desktop)\ReviewGlass.lnk" $exe '' ''
    Set-PretendLink "$($P.Menu)\Stop ReviewGlass.lnk" 'C:\Windows\System32\taskkill.exe' '/IM reviewglass.exe /F /T' "$exe,0"
    if ($Fake.Break -eq 'restore') { return }
    $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
    foreach ($m0 in $P.Reconnect, $P.Restore) {
        if (-not (Test-Path -LiteralPath $m0)) { continue }
        $j = Read-JsonText (Read-Text $m0); Remove-Item -LiteralPath $m0
        if ($now - $j.at -gt 3600) { continue }
        if ($m0 -eq $P.Restore) { Set-RegValue $RG.RunKey $RG.Product (Get-ExpectedRunCommand $P.Install) }
        else { Connect-Pretend $(if ($j.record.chain) { 'chain' } else { 'replace' }) }
    }
}

function Uninstall-Pretend {
    Assert-Allowed 'change the pretend machine' @($P.Values)
    $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
    $run = Get-RegValue $RG.RunKey $RG.Product
    if ($run) { Write-Text $P.Restore (ConvertTo-Json @{ at = $now; command = $run; this_copy = $true }); Remove-RegValue $RG.RunKey $RG.Product }
    if ((Get-PretendState).connected) {
        Write-Text $P.Reconnect (ConvertTo-Json @{ at = $now; record = (Read-JsonText (Read-Text $P.Record)) } -Depth 6)
        Disconnect-Pretend
    }
    if ($Fake.Break -ne 'bin' -and (Test-Path -LiteralPath $P.Bin)) { Remove-Item -LiteralPath $P.Bin -Recurse }
    $Fake.Running = @()
    foreach ($f in $P.Install, "$($P.Menu)\ReviewGlass.lnk", "$($P.Menu)\Stop ReviewGlass.lnk", "$($P.Desktop)\ReviewGlass.lnk") { Remove-Item -LiteralPath $f -Recurse -ErrorAction SilentlyContinue }
    Remove-RegTree $RG.UninstallKey
}

function Get-PretendState {
    $t = Read-Text $P.Settings; $kind = 'none'; $cmd = $null; $hook = $false
    if ($t) {
        $j = Read-JsonText $t; $cmd = $j.statusLine.command
        if ($cmd) { $kind = if ($cmd -match 'reviewglass-statusline') { 'ours' } else { 'other' } }
        $hook = $t -match 'reviewglass-hook'
    }
    $col = @(foreach ($c in $RG.Collectors) { $in = Test-Path -LiteralPath "$($P.Bin)\$c"; [pscustomobject]@{ name = $c; installed = $in; shipped = $true; current = ($in -and (Read-Text "$($P.Bin)\$c") -eq (Read-Text "$($P.Install)\$c")) } })
    $rec = Read-Text $P.Record; $chain = $false; if ($rec) { $chain = (Read-JsonText $rec).chain }
    [pscustomobject]@{
        settings = $(if ($t) { 'ok' } else { 'absent' }); status_line = [pscustomobject]@{ kind = $kind; command = $cmd }; hook = $hook
        connected = ($kind -eq 'ours' -and $hook -and @($col | Where-Object { $_.installed }).Count -eq 2); chained = ($kind -eq 'ours' -and $chain)
        backup_exists = (Test-Path -LiteralPath $P.Backup); collectors = $col
    }
}

function Connect-Pretend([string]$Existing) {
    Assert-Allowed 'change the pretend machine' @($P.Values)
    New-Item -ItemType Directory -Force $P.Bin | Out-Null
    foreach ($c in $RG.Collectors) { Copy-Item -LiteralPath "$($P.Install)\$c" -Destination $P.Bin -Force }
    $t = Read-Text $P.Settings; $j = Read-JsonText $t; $bin = $P.Bin.Replace('\', '/')
    Write-Text $P.Backup $t
    $ours = [pscustomobject]@{ type = 'command'; command = "$bin/reviewglass-statusline.exe" }
    $group = [pscustomobject]@{ matcher = $RG.HookMatcher; hooks = @([pscustomobject]@{ type = 'command'; command = "$bin/reviewglass-hook.exe"; timeout = 5 }) }
    $rec = @{ previous_status_line = $null; chain = $false }
    if ($j.statusLine) { $rec = @{ previous_status_line = $j.statusLine; chain = ($Existing -eq 'chain') }; $j.statusLine = $ours } else { $j | Add-Member statusLine $ours }
    if (-not $j.hooks) { $j | Add-Member hooks ([pscustomobject]@{}) }
    if ($j.hooks.PostToolUse) { $j.hooks.PostToolUse = @($j.hooks.PostToolUse) + $group } else { $j.hooks | Add-Member PostToolUse @($group) }
    Write-Text $P.Record (ConvertTo-Json $rec -Depth 6)
    Write-Text $P.Settings (ConvertTo-Json $j -Depth 12)
}

# A key taken out the way serde_json's preserve_order map does it: the last one moves in.
function Remove-PretendKey($Object, [string]$Name) {
    $n = @($Object.PSObject.Properties | ForEach-Object { $_.Name }); $at = [array]::IndexOf($n, $Name); $last = $n[-1]
    $keep = New-Object System.Collections.ArrayList
    for ($i = 0; $i -lt $n.Count - 1; $i++) { if ($i -eq $at) { [void]$keep.Add($last) } else { [void]$keep.Add($n[$i]) } }
    $new = [pscustomobject]@{}
    foreach ($k in $keep) { $new | Add-Member $k $Object.$k }
    $new
}

function Disconnect-Pretend {
    Assert-Allowed 'change the pretend machine' @($P.Values)
    $t = Read-Text $P.Settings; $j = Read-JsonText $t; $rec = Read-JsonText (Read-Text $P.Record)
    Write-Text $P.Backup $t
    if ($rec.previous_status_line) { $j.statusLine = $rec.previous_status_line } else { $j = Remove-PretendKey $j 'statusLine' }
    $left = @($j.hooks.PostToolUse | Where-Object { $_.hooks[0].command -notmatch 'reviewglass-hook' })
    if ($left.Count) { $j.hooks.PostToolUse = $left } else { $j = Remove-PretendKey $j 'hooks' }
    Remove-Item -LiteralPath $P.Record
    Write-Text $P.Settings (ConvertTo-Json $j -Depth 12)
}

function Get-PretendAutostart {
    $v = Get-RegValue $RG.RunKey $RG.Product
    if (-not $v) { return [pscustomobject]@{ kind = 'off'; path = $null; path_exists = $false; off_in_windows = $false } }
    $path = (Split-CommandLine $v).Program; $a = Get-RegValue $RG.ApprovedKey $RG.Product
    $isOff = ($null -ne $a -and $a[0] % 2 -eq 1)
    $kind = if ($path -ne "$($P.Install)\reviewglass.exe") { 'other-copy' } elseif ($isOff) { 'off-in-windows' } else { 'on' }
    [pscustomobject]@{ kind = $kind; path = $path; path_exists = (Test-Path -LiteralPath $path); off_in_windows = $isOff }
}

function Invoke-AppCommand([string]$Command, $Arguments) {
    if (-not $Fake.Running.Count -or $Fake.Break -eq 'port') { throw 'no page' }
    $v = Get-ExeVersion "$($P.Install)\reviewglass.exe"
    if ($Command -like 'autostart_*' -and (Compare-AppVersion $v '0.2.0') -lt 0) { throw "Command $Command not found" }
    switch ($Command) {
        'glass_state' { [pscustomobject]@{ visible = $false; build = "$v abcdef0" } }
        'dock_state' { [pscustomobject]@{ open = $Fake.Drawer; drawer_tab = 'settings' } }
        'integration_state' { Get-PretendState }
        'integration_connect' { Connect-Pretend $Arguments.existing; Get-PretendState }
        'integration_disconnect' { Disconnect-Pretend; Get-PretendState }
        'autostart_state' { Get-PretendAutostart }
        'autostart_set' {
            if ($Arguments.on) { Set-RegValue $RG.RunKey $RG.Product (Get-ExpectedRunCommand $P.Install) } else { Remove-RegValue $RG.RunKey $RG.Product }
            Get-PretendAutostart
        }
        default { throw "Command $Command not found" }
    }
}

function Invoke-Collector([string]$Exe, [string]$InputText) {
    if (-not (Test-Path -LiteralPath $Exe)) { throw "no such program: $Exe" }
    $j = $null; try { $j = $InputText | ConvertFrom-Json } catch { $j = $null }
    if ($Exe -match 'hook') {
        Write-Text "$($P.Data)\spool\events\1-$(if ($j) { $j.tool_use_id } else { 'pid1' }).json" (ConvertTo-Json @{ ts = 1; file_path = $j.tool_input.file_path })
        return @{ ExitCode = 0; Output = ''; Ms = 1 }
    }
    $line = 'ReviewGlass'
    if ($j) {
        Write-Text "$($P.Data)\spool\sessions\$($j.session_id).json" (ConvertTo-Json @{ observed_at_ms = 1; status = $j } -Depth 6)
        $line = 'proj', 'Opus', 'ctx 5%', '5h 7%' -join " $([char]0xB7) "
    }
    $rec = Read-Text $P.Record
    if ($rec -and (Read-JsonText $rec).chain) { $line = 'my-own-line' }
    @{ ExitCode = 0; Output = "$line`n"; Ms = 1 }
}

# Run every scenario against a new pretend machine under $Dir; the report as read back.
function Invoke-Pretend($Case, [string]$Dir, [string]$Out) {
    Assert-Allowed 'make a pretend machine' $Dir, $Out
    New-Item -ItemType Directory -Force $Dir, $Out, "$Dir\in" | Out-Null
    $script:Fake = @{ Reg = @{}; Running = @(); Pid = 100; Drawer = $false; Wizard = (New-Object System.Collections.ArrayList); Web = $Case.Web; Break = $Case.Break; Setup = $null; UninstallFirst = $false }
    $script:InDir = $PSScriptRoot; $script:OutDir = $Out; $script:StartedBy = 'Explorer'
    $script:P = New-PathTable $Dir "$Dir\AppData\Local" "$Dir\AppData\Roaming"
    New-Item -ItemType Directory -Force $P.Desktop, $P.Menu, $P.Work | Out-Null
    $script:Job = [pscustomobject]@{
        version = $Case.Version; installer = "ReviewGlass_$($Case.Version)_x64-setup.exe"; source = 'pretend'; sha256 = 'pretend'
        fromVersion = $Case.From; fromInstaller = $(if ($Case.From) { "ReviewGlass_$($Case.From)_x64-setup.exe" } else { $null }); network = $true
    }
    Add-Type -AssemblyName System.Drawing
    Invoke-AllScenario 6>$null
    Read-Report $Out
}
