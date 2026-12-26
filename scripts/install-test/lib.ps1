# The pure parts of the install test: expectations, comparers, the report, the sandbox
# configuration, the installer wizard's next step, and the CDP client. Dot-sourced by
# run.ps1 (the host), in-sandbox.ps1 (the clean machine) and selftest.ps1.
#
# Nothing here touches the registry, the profile or a ReviewGlass. ASCII only and Windows
# PowerShell 5.1 syntax: the sandbox has no other PowerShell, and 5.1 reads a file without
# a byte order mark in the machine's own code page.

$script:RG = @{
    Product    = 'ReviewGlass'
    Exe        = 'reviewglass.exe'
    Collectors = @('reviewglass-statusline.exe', 'reviewglass-hook.exe')
    Identifier = 'app.sunrisesoftware.reviewglass'
    RunKey     = 'Software\Microsoft\Windows\CurrentVersion\Run'
    ApprovedKey = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
    UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\ReviewGlass'
    WebView2Client = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
    HookMatcher = 'Edit|Write|MultiEdit|NotebookEdit'
}

# ---- the guard ---------------------------------------------------------------------

# Set by selftest.ps1 alone, to its own temp folder, while it runs the pretend machine.
$script:PretendRoot = $null

# Windows' own answer, not the environment's, which anyone can set.
function Test-InSandbox { ([Security.Principal.WindowsIdentity]::GetCurrent().Name -split '\\')[-1] -eq 'WDAGUtilityAccount' }

# The one check in front of everything that stops, starts, installs, deletes or writes, and
# in front of looking for real processes. In the sandbox everything is allowed. Anywhere
# else nothing is, except changing files whose resolved paths are all under the self-test's
# temp folder. No path given means it is for the sandbox alone: running a program, a
# process, the registry, the environment.
function Assert-Allowed([string]$What, [string[]]$Path = @()) {
    if (Test-InSandbox) { return }
    $no = "REFUSED: $What. This runs in Windows Sandbox only"
    if ([string]::IsNullOrEmpty($script:PretendRoot)) { throw "$no." }
    if ($Path.Count -eq 0) { throw "$no, also in the self-test." }
    $temp = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
    $root = [IO.Path]::GetFullPath($script:PretendRoot).TrimEnd('\')
    if ([IO.Path]::GetDirectoryName($root) -ne $temp -or [IO.Path]::GetFileName($root) -notmatch '^rg-install-selftest-\d+$') { throw "${no}: $root is not the self-test's folder." }
    $looked = @{}
    foreach ($one in $Path) {
        if ([string]::IsNullOrEmpty($one) -or -not [IO.Path]::IsPathRooted($one)) { throw "${no}: '$one' is not a full path." }
        $full = [IO.Path]::GetFullPath($one).TrimEnd('\')
        if ($full -ne $root -and -not $full.StartsWith("$root\", [StringComparison]::OrdinalIgnoreCase)) { throw "${no}: $full is outside $root." }
        # A junction or a symbolic link on the way would lead out of it.
        for ($at = $full; $at.Length -ge $root.Length -and -not $looked.ContainsKey($at); $at = [IO.Path]::GetDirectoryName($at)) {
            $looked[$at] = $true
            # Asked of the link itself, so one that points nowhere is seen too.
            try { $is = [IO.File]::GetAttributes($at) }
            catch [IO.FileNotFoundException], [IO.DirectoryNotFoundException] { continue }
            if ($is -band [IO.FileAttributes]::ReparsePoint) { throw "${no}: $at is a link." }
        }
    }
}

# ---- versions and names ------------------------------------------------------------

function Get-InstallerVersion([string]$Path) {
    $m = [regex]::Match([IO.Path]::GetFileName($Path), '^ReviewGlass_(\d+\.\d+\.\d+)(-[0-9A-Za-z.-]+)?_x64-setup\.exe$')
    if (-not $m.Success) { throw "not a ReviewGlass installer's name: $Path" }
    $m.Groups[1].Value + $m.Groups[2].Value
}

# -1, 0 or 1. A pre-release sorts before its release; two pre-releases compare by text.
function Compare-AppVersion([string]$A, [string]$B) {
    $pa = $A.Split('-', 2); $pb = $B.Split('-', 2)
    $c = ([version]$pa[0]).CompareTo([version]$pb[0])
    if ($c -ne 0) { return [Math]::Sign($c) }
    if ($pa.Count -eq $pb.Count) {
        if ($pa.Count -eq 1) { return 0 }
        return [Math]::Sign([string]::CompareOrdinal($pa[1], $pb[1]))
    }
    if ($pa.Count -eq 2) { return -1 }
    1
}

# The hash SHA256SUMS.txt gives for a file, lower case, or $null.
function Get-ExpectedHash([string]$SumsText, [string]$FileName) {
    foreach ($line in ($SumsText -split "`r?`n")) {
        $m = [regex]::Match($line, '^([0-9a-fA-F]{64})\s+\*?(.+?)\s*$')
        if ($m.Success -and $m.Groups[2].Value -eq $FileName) { return $m.Groups[1].Value.ToLowerInvariant() }
    }
    $null
}

# The program a command line starts, and the rest: a leading quoted part, or the first word.
function Split-CommandLine([string]$Command) {
    $m = [regex]::Match($Command.Trim(), '^(?:"([^"]*)"|(\S+))\s*(.*)$')
    @{ Program = $m.Groups[1].Value + $m.Groups[2].Value; Arguments = $m.Groups[3].Value }
}

# ---- what a release should leave on the machine --------------------------------------

# tauri.conf.json names the publisher from 0.2.1; before, Tauri took the identifier's
# second part. The installer's own registry key goes by the same name.
function Get-Publisher([string]$Version) { if ((Compare-AppVersion $Version '0.2.0') -gt 0) { 'Sunrise Software Oy' } else { 'sunrisesoftware' } }
function Get-InstallKey([string]$Version) { "Software\$(Get-Publisher $Version)\ReviewGlass" }

# The names about.rs opens and tauri.conf.json's bundle.resources gives the files.
$script:LicenceFiles = @('LICENSE.txt', 'THIRD-PARTY-NOTICES.txt')

# The install folder's files for a version. The licence files came after 0.2.0.
function Test-InstalledFile([string[]]$Names, [string]$Version) {
    $must = @($RG.Exe) + $RG.Collectors + @('uninstall.exe')
    if ((Compare-AppVersion $Version '0.2.0') -gt 0) { $must += $LicenceFiles }
    $missing = @($must | Where-Object { $Names -notcontains $_ })
    $extra = @($Names | Where-Object { $must -notcontains $_ })
    @{
        Ok       = ($missing.Count -eq 0 -and $extra.Count -eq 0)
        Observed = "files: $((@($Names) | Sort-Object) -join ', '); missing: $(Join-OrNone $missing); not expected: $(Join-OrNone $extra)"
    }
}

function Join-OrNone($Items) {
    $list = @($Items | Where-Object { $null -ne $_ })
    if ($list.Count -eq 0) { 'none' } else { $list -join ', ' }
}

function Get-ExpectedUninstallEntry([string]$Version, [string]$InstallDir) {
    [ordered]@{
        DisplayName     = $RG.Product
        DisplayVersion  = $Version
        Publisher       = Get-Publisher $Version
        DisplayIcon     = "`"$InstallDir\$($RG.Exe)`""
        InstallLocation = "`"$InstallDir`""
        UninstallString = "`"$InstallDir\uninstall.exe`""
        MainBinaryName  = $RG.Exe
    }
}

function Get-ExpectedRunCommand([string]$InstallDir) { "`"$InstallDir\$($RG.Exe)`" --autostart" }

# Compare the values named in $Expected; what else is there is not looked at.
function Compare-Table($Expected, $Observed) {
    $wrong = @()
    foreach ($k in $Expected.Keys) {
        $seen = $null
        if ($null -ne $Observed) { $seen = $Observed[$k] }
        if ([string]$seen -cne [string]$Expected[$k]) { $wrong += "$k is '$seen', not '$($Expected[$k])'" }
    }
    $wrong
}

# What Task Manager writes for an entry: 12 bytes, the first says on (2) or off (3), and
# the last eight are the time it was switched off.
function Get-StartupApprovedData([bool]$Enabled, [datetime]$When = [datetime]::UtcNow) {
    $b = New-Object byte[] 12
    if ($Enabled) { $b[0] = 2; return , $b }
    $b[0] = 3
    [BitConverter]::GetBytes($When.ToFileTimeUtc()).CopyTo($b, 4)
    , $b
}

# What README's "Uninstalling" says stays in ~/.reviewglass: the logs, the spool, the
# recordings and three small records. Gives back whatever it does not name.
function Get-UnnamedResidue([string[]]$Names) {
    $readme = @('spool', 'stall.log', 'stall.log.1', 'panic.log', 'panic.log.old', 'measurements', 'reconnect.json', 'autostart-restore.json', 'restarts.json')
    @($Names | Where-Object { $_ -and $readme -notcontains $_ })
}

# ---- JSON with its order -------------------------------------------------------------

# A JSON value as 'path=value' lines in the file's own order, so two files compare by
# content and by order, whatever their whitespace.
function Get-JsonLine($Value, [string]$Path = '$') {
    if ($null -eq $Value) { return "$Path=null" }
    if ($Value -is [System.Management.Automation.PSCustomObject]) {
        $props = @($Value.PSObject.Properties)
        if ($props.Count -eq 0) { return "$Path={}" }
        foreach ($p in $props) { Get-JsonLine $p.Value "$Path.$($p.Name)" }
        return
    }
    if ($Value -is [System.Collections.IList]) {
        if ($Value.Count -eq 0) { return "$Path=[]" }
        for ($i = 0; $i -lt $Value.Count; $i++) { Get-JsonLine $Value[$i] "$Path[$i]" }
        return
    }
    if ($Value -is [bool]) { return "$Path=$($Value.ToString().ToLowerInvariant())" }
    "$Path=" + [Convert]::ToString($Value, [Globalization.CultureInfo]::InvariantCulture)
}

function Read-JsonText([string]$Text) { $Text.TrimStart([char]0xFEFF) | ConvertFrom-Json }

function Compare-JsonText([string]$Expected, [string]$Observed) {
    $a = @(Get-JsonLine (Read-JsonText $Expected)); $b = @(Get-JsonLine (Read-JsonText $Observed))
    @{
        SameContent = ((($a | Sort-Object) -join "`n") -ceq (($b | Sort-Object) -join "`n"))
        SameOrder   = (($a -join "`n") -ceq ($b -join "`n"))
        Missing     = @($a | Where-Object { $b -cnotcontains $_ })
        Added       = @($b | Where-Object { $a -cnotcontains $_ })
    }
}

function Get-JsonKey([string]$Text) { @((Read-JsonText $Text).PSObject.Properties | ForEach-Object { $_.Name }) }

# Is $Connected what Connect makes of $Before? Every key of the user's own in its place,
# the status line and one hook group added, both with forward slashes.
function Test-ConnectedSetting([string]$Before, [string]$Connected, [string]$BinDir) {
    $wrong = @()
    $was = Read-JsonText $Before; $now = Read-JsonText $Connected
    $bin = $BinDir.Replace('\', '/')
    $keysWas = @(Get-JsonKey $Before)
    $want = @($keysWas)
    foreach ($k in 'statusLine', 'hooks') { if ($want -cnotcontains $k) { $want += $k } }
    $keysNow = @(Get-JsonKey $Connected)
    if (($keysNow -join ',') -cne ($want -join ',')) { $wrong += "keys are $($keysNow -join ','), not $($want -join ',')" }
    foreach ($k in $keysWas) {
        if ($k -ceq 'statusLine' -or $k -ceq 'hooks') { continue }
        if ((@(Get-JsonLine $was.$k) -join "`n") -cne (@(Get-JsonLine $now.$k) -join "`n")) { $wrong += "the user's '$k' changed" }
    }
    if ($now.statusLine.command -cne "$bin/reviewglass-statusline.exe") { $wrong += "statusLine.command is '$($now.statusLine.command)'" }
    $groupsWas = @(); if ($was.hooks -and $was.hooks.PostToolUse) { $groupsWas = @($was.hooks.PostToolUse) }
    $groupsNow = @(); if ($now.hooks -and $now.hooks.PostToolUse) { $groupsNow = @($now.hooks.PostToolUse) }
    if ($groupsNow.Count -ne $groupsWas.Count + 1) {
        $wrong += "PostToolUse has $($groupsNow.Count) groups, not $($groupsWas.Count + 1)"
    } else {
        for ($i = 0; $i -lt $groupsWas.Count; $i++) {
            if ((@(Get-JsonLine $groupsWas[$i]) -join "`n") -cne (@(Get-JsonLine $groupsNow[$i]) -join "`n")) { $wrong += "the user's PostToolUse group $i changed" }
        }
        $ours = $groupsNow[-1]
        if ($ours.matcher -cne $RG.HookMatcher) { $wrong += "the hook's matcher is '$($ours.matcher)'" }
        if (@($ours.hooks)[0].command -cne "$bin/reviewglass-hook.exe") { $wrong += "the hook's command is '$(@($ours.hooks)[0].command)'" }
    }
    if ($was.hooks) {
        foreach ($p in $was.hooks.PSObject.Properties) {
            if ($p.Name -ceq 'PostToolUse') { continue }
            if ((@(Get-JsonLine $p.Value) -join "`n") -cne (@(Get-JsonLine $now.hooks.($p.Name)) -join "`n")) { $wrong += "the user's hooks.$($p.Name) changed" }
        }
    }
    $wrong
}

# ---- the stall log ---------------------------------------------------------------------

# The last start in the log: its build, the webview line, whether Windows made it.
function Get-LastStart([string[]]$Lines) {
    $r = @{ Starts = 0; Version = $null; Commit = $null; Watching = $null; Of = $null; BySignIn = $false }
    $signIn = $false; $web = $null
    foreach ($l in $Lines) {
        # The sign-in line and the webview line are written before the build's line.
        if ($l -match ' start by=windows-sign-in\s*$') { $signIn = $true; continue }
        if ($l -match ' webview watching=(\d+) of=(\d+)\s*$') { $web = @([int]$Matches[1], [int]$Matches[2]); continue }
        if ($l -match ' start build=(\S+) (\S+)\s*$') {
            $r.Starts++; $r.Version = $Matches[1]; $r.Commit = $Matches[2]
            $r.BySignIn = $signIn; $signIn = $false
            $r.Watching = $null; $r.Of = $null
            if ($web) { $r.Watching = $web[0]; $r.Of = $web[1]; $web = $null }
        }
    }
    $r
}

# Where each deliberate quit since line $Skip was asked from (tray.rs quit_app).
function Get-QuitSource([string[]]$Lines, [int]$Skip = 0) {
    foreach ($l in ($Lines | Select-Object -Skip $Skip)) { if ($l -match ' quit by=(\S+)\s*$') { $Matches[1] } }
}

# ---- the report ------------------------------------------------------------------------

function New-Report([hashtable]$Facts) {
    @{
        schema   = 1
        started  = (Get-Date).ToString('s')
        updated  = (Get-Date).ToString('s')
        finished = $false
        facts    = $Facts
        steps    = New-Object System.Collections.ArrayList
    }
}

# status: pass, fail, known (differs in a way already reported), note (recorded, not
# judged), skip (not done, and why).
# basis: source (expected from reading the code, never yet seen), known (independent of
# ReviewGlass's code: Windows' behaviour, or this test's own doing), readme (README's words).
function Add-Result($Report, [string]$Id, [string]$Title, [string]$Status, [string]$Basis,
    [string]$Expected, [string]$Observed, [string]$Ref = '', [string]$Why = '', [double]$Seconds = 0) {
    if (@('pass', 'fail', 'known', 'note', 'skip') -notcontains $Status) { throw "no such status: $Status" }
    if (@('source', 'known', 'readme') -notcontains $Basis) { throw "no such basis: $Basis" }
    [void]$Report.steps.Add([ordered]@{
            id = $Id; title = $Title; status = $Status; basis = $Basis; expected = $Expected
            observed = $Observed; ref = $Ref; why = $Why; seconds = [Math]::Round($Seconds, 1)
        })
    $Report.updated = (Get-Date).ToString('s')
}

function Get-ReportCount($Report) {
    $c = [ordered]@{ pass = 0; fail = 0; known = 0; note = 0; skip = 0 }
    foreach ($s in $Report.steps) { $c[[string]$s.status]++ }
    $c
}

# 0 every check passed (or differs as already known), 1 a check failed, 3 not finished.
# A report with no checks in it proves nothing, so it is not a pass.
function Get-ReportExitCode($Report) {
    if (-not $Report.finished) { return 3 }
    $c = Get-ReportCount $Report
    if ($c.fail -gt 0) { return 1 }
    if ($c.pass -eq 0) { return 3 }
    0
}

function ConvertTo-Cell([string]$Text) {
    (($Text -replace '\r?\n', ' ') -replace '\|', '\|') -replace '<', '&lt;'
}

function ConvertTo-ReportMarkdown($Report) {
    $c = Get-ReportCount $Report
    $basisText = @{ source = 'expected from source'; known = 'known'; readme = 'README' }
    $out = New-Object System.Collections.ArrayList
    $verdict = switch (Get-ReportExitCode $Report) { 0 { 'PASSED' } 1 { 'FAILED' } default { 'NOT FINISHED' } }
    [void]$out.Add("# ReviewGlass install test: $verdict")
    [void]$out.Add('')
    [void]$out.Add("$($c.pass) passed, $($c.fail) failed, $($c.known) known differences, $($c.note) notes, $($c.skip) skipped. Started $($Report.started), last written $($Report.updated).")
    [void]$out.Add('')
    foreach ($k in ($Report.facts.Keys | Sort-Object)) { [void]$out.Add("- **$k**: $(ConvertTo-Cell ([string]$Report.facts[$k]))") }
    [void]$out.Add('')
    $bad = @($Report.steps | Where-Object { $_.status -eq 'fail' })
    if ($bad.Count) {
        [void]$out.Add('## Failed')
        [void]$out.Add('')
        foreach ($s in $bad) {
            [void]$out.Add("### $($s.id) $($s.title)")
            [void]$out.Add('')
            [void]$out.Add("- Expected ($($basisText[$s.basis])$(if ($s.ref) { ", $($s.ref)" })): $($s.expected)")
            [void]$out.Add("- Observed: $($s.observed)")
            if ($s.basis -eq 'source') { [void]$out.Add('- This expectation was read from the code, not seen on a machine: check the expectation before the product.') }
            [void]$out.Add('')
        }
    }
    [void]$out.Add('## Every step')
    [void]$out.Add('')
    [void]$out.Add('| Step | Status | Expected | Basis | Observed |')
    [void]$out.Add('|---|---|---|---|---|')
    foreach ($s in $Report.steps) {
        $obs = ConvertTo-Cell $s.observed
        if ($s.why) { $obs += " (**$(ConvertTo-Cell $s.why)**)" }
        $basis = $basisText[$s.basis]; if ($s.ref) { $basis += ": $($s.ref)" }
        [void]$out.Add("| $($s.id) $(ConvertTo-Cell $s.title) | $($s.status) | $(ConvertTo-Cell $s.expected) | $(ConvertTo-Cell $basis) | $obs |")
    }
    ($out -join "`n") + "`n"
}

# Whole or not at all: the host reads the file while the sandbox writes it.
function Write-TextAtomic([string]$Path, [string]$Text) {
    $tmp = "$Path.tmp"
    [IO.File]::WriteAllText($tmp, $Text, (New-Object Text.UTF8Encoding $false))
    for ($i = 0; ; $i++) {
        try { Move-Item -LiteralPath $tmp -Destination $Path -Force; return }
        catch { if ($i -ge 20) { throw }; Start-Sleep -Milliseconds 100 }
    }
}

function Save-Report($Report, [string]$Dir) {
    Write-TextAtomic (Join-Path $Dir 'report.md') (ConvertTo-ReportMarkdown $Report)
    Write-TextAtomic (Join-Path $Dir 'report.json') (ConvertTo-Json $Report -Depth 6)
}

# The report file as written so far, or $null while there is none.
function Read-Report([string]$Dir) {
    $p = Join-Path $Dir 'report.json'
    if (-not (Test-Path -LiteralPath $p)) { return $null }
    try { [IO.File]::ReadAllText($p) | ConvertFrom-Json } catch { $null }
}

# ---- the sandbox's configuration ---------------------------------------------------------

function New-SandboxConfig([string]$InDir, [string]$OutDir, [bool]$Network, [bool]$VGpu, [int]$MemoryMB, [string]$Command) {
    $e = { param($t) [Security.SecurityElement]::Escape($t) }
    $onOff = @{ $true = 'Enable'; $false = 'Disable' }
    @"
<Configuration>
  <vGPU>$($onOff[$VGpu])</vGPU>
  <Networking>$($onOff[$Network])</Networking>
  <AudioInput>Disable</AudioInput>
  <VideoInput>Disable</VideoInput>
  <PrinterRedirection>Disable</PrinterRedirection>
  <ClipboardRedirection>Disable</ClipboardRedirection>
  <MemoryInMB>$MemoryMB</MemoryInMB>
  <MappedFolders>
    <MappedFolder>
      <HostFolder>$(& $e $InDir)</HostFolder>
      <SandboxFolder>C:\rg-test\in</SandboxFolder>
      <ReadOnly>true</ReadOnly>
    </MappedFolder>
    <MappedFolder>
      <HostFolder>$(& $e $OutDir)</HostFolder>
      <SandboxFolder>C:\rg-test\out</SandboxFolder>
      <ReadOnly>false</ReadOnly>
    </MappedFolder>
  </MappedFolders>
  <LogonCommand>
    <Command>$(& $e $Command)</Command>
  </LogonCommand>
</Configuration>
"@
}

# Microsoft publishes the format as prose, not as an XSD: these are the elements and values
# of "Use and configure Windows Sandbox" (learn.microsoft.com, 31.3.2026).
function Test-SandboxConfig([string]$Xml) {
    $wrong = @()
    try { $doc = New-Object xml; $doc.LoadXml($Xml) } catch { return @("not XML: $($_.Exception.Message)") }
    if ($doc.DocumentElement.Name -cne 'Configuration') { return @('the root is not Configuration') }
    $switches = 'vGPU', 'Networking', 'AudioInput', 'VideoInput', 'ProtectedClient', 'PrinterRedirection', 'ClipboardRedirection'
    $seen = @()
    foreach ($n in $doc.DocumentElement.ChildNodes) {
        if ($seen -ccontains $n.Name) { $wrong += "$($n.Name) is there twice" }
        $seen += $n.Name
        if ($switches -ccontains $n.Name) {
            if (@('Enable', 'Disable', 'Default') -cnotcontains $n.InnerText) { $wrong += "$($n.Name) is '$($n.InnerText)'" }
        } elseif ($n.Name -ceq 'MemoryInMB') {
            if ($n.InnerText -notmatch '^\d+$' -or [int]$n.InnerText -lt 2048) { $wrong += 'MemoryInMB is under 2048' }
        } elseif ($n.Name -ceq 'LogonCommand') {
            if ($n.ChildNodes.Count -ne 1 -or $n.FirstChild.Name -cne 'Command' -or -not $n.InnerText) { $wrong += 'LogonCommand has not exactly one Command' }
        } elseif ($n.Name -ceq 'MappedFolders') {
            foreach ($f in $n.ChildNodes) {
                $kids = @($f.ChildNodes | ForEach-Object { $_.Name })
                if ($f.Name -cne 'MappedFolder' -or @($kids | Where-Object { @('HostFolder', 'SandboxFolder', 'ReadOnly') -cnotcontains $_ }).Count) { $wrong += "MappedFolders holds $($f.Name): $($kids -join ',')" }
                if (-not [IO.Path]::IsPathRooted([string]$f.HostFolder)) { $wrong += "HostFolder is not absolute: $($f.HostFolder)" }
                if (@('true', 'false') -notcontains [string]$f.ReadOnly) { $wrong += "ReadOnly is '$($f.ReadOnly)'" }
            }
        } else { $wrong += "no such element: $($n.Name)" }
    }
    $wrong
}

# ---- the installer's wizard -----------------------------------------------------------------

# What to do with one window of the installer or the uninstaller. $Window: Title, Enabled
# and Controls (Id, Class, Text, Visible, Enabled, Checked, Handle). $Choice: how to answer
# the page an older version brings up, 'uninstall-first' or 'in-place'; or 'cancel': no to
# "ReviewGlass is running", and out by Cancel.
function Get-WizardStep($Window, [string]$Choice) {
    $c = @($Window.Controls | Where-Object { $_.Visible })
    $text = (@($c | Where-Object { $_.Class -eq 'Static' -and $_.Text } | ForEach-Object { $_.Text }) -join ' / ')
    $step = @{ Act = 'wait'; Page = $text; Check = $null; Uncheck = $null; Button = $null }
    if (-not $Window.Enabled) { return $step }
    if ($Choice -eq 'cancel' -and $text -match 'is running|has been aborted|was not completed') {
        # After the no, NSIS leaves its page up with Cancel as the way out, or Close.
        $out = @($c | Where-Object { $_.Class -eq 'Button' -and @(1, 2) -contains $_.Id -and $_.Enabled } | Sort-Object Id -Descending)
        if ($out.Count) { $step.Act = 'press'; $step.Button = $out[0] }
        return $step
    }
    if ($text -match 'Unable to uninstall|Failed to|Insufficient permissions|Error opening file|has been aborted|was not completed') {
        $step.Act = 'error'; return $step
    }
    $first = @($c | Where-Object { $_.Class -eq 'Button' -and $_.Text -match '^&?Uninstall before installing' })
    $second = @($c | Where-Object { $_.Class -eq 'Button' -and $_.Text -match '^&?Do not uninstall' })
    if ($first.Count -and $second.Count) {
        $step.Page = "$text / $($first[0].Text) | $($second[0].Text) (chosen: $Choice)"
        if ($Choice -eq 'uninstall-first') { $step.Check = $first[0]; $step.Uncheck = $second[0] }
        else { $step.Check = $second[0]; $step.Uncheck = $first[0] }
    }
    # The way forward has the id 1 on every page (Next, Install, Uninstall, Finish, Close)
    # and in a message box (OK).
    $go = @($c | Where-Object { $_.Class -eq 'Button' -and $_.Id -eq 1 -and $_.Enabled })
    if ($go.Count) { $step.Act = 'press'; $step.Button = $go[0] }
    $step
}

# ---- the app's own commands, over WebView2's remote debugging --------------------------------

function New-CdpCommand([string]$Command, $Arguments) {
    $name = ConvertTo-Json $Command
    $json = '{}'
    if ($Arguments) { $json = ConvertTo-Json $Arguments -Depth 6 -Compress }
    "(async()=>{try{const r=await window.__TAURI_INTERNALS__.invoke($name,$json);return JSON.stringify({ok:true,value:r===undefined?null:r})}catch(e){return JSON.stringify({ok:false,error:String(e&&e.message||e)})}})()"
}

function New-CdpMessage([int]$Id, [string]$Expression) {
    ConvertTo-Json @{
        id = $Id; method = 'Runtime.evaluate'
        params = @{ expression = $Expression; awaitPromise = $true; returnByValue = $true }
    } -Depth 4 -Compress
}

# One request, one answer: whole messages are read, in as many frames as they come, until
# the one with our id; events in between are passed over.
function Invoke-CdpEval([string]$SocketUrl, [string]$Expression, [int]$TimeoutS = 20) {
    $ws = New-Object Net.WebSockets.ClientWebSocket
    $cts = New-Object Threading.CancellationTokenSource
    $cts.CancelAfter($TimeoutS * 1000)
    try {
        $ws.ConnectAsync([uri]$SocketUrl, $cts.Token).GetAwaiter().GetResult() | Out-Null
        $bytes = [Text.Encoding]::UTF8.GetBytes((New-CdpMessage 1 $Expression))
        $seg = New-Object 'ArraySegment[byte]' -ArgumentList (, $bytes)
        $ws.SendAsync($seg, [Net.WebSockets.WebSocketMessageType]::Text, $true, $cts.Token).GetAwaiter().GetResult() | Out-Null
        $buf = New-Object byte[] 16384
        while ($true) {
            $all = New-Object IO.MemoryStream
            do {
                $part = $ws.ReceiveAsync((New-Object 'ArraySegment[byte]' -ArgumentList (, $buf)), $cts.Token).GetAwaiter().GetResult()
                if ($part.MessageType -eq [Net.WebSockets.WebSocketMessageType]::Close) { throw 'the page closed the connection' }
                $all.Write($buf, 0, $part.Count)
            } while (-not $part.EndOfMessage)
            $msg = [Text.Encoding]::UTF8.GetString($all.ToArray()) | ConvertFrom-Json
            if ($msg.id -ne 1) { continue }
            if ($msg.error) { throw "CDP: $($msg.error.message)" }
            if ($msg.result.exceptionDetails) { throw "the page threw: $($msg.result.exceptionDetails.text)" }
            return $msg.result.result.value
        }
    } finally { $ws.Dispose(); $cts.Dispose() }
}

function Get-CdpPage([int]$Port) {
    # Not a WebClient: that one waits 100 seconds for a page that hangs.
    $ask = [Net.WebRequest]::Create("http://127.0.0.1:$Port/json"); $ask.Timeout = 5000; $ask.Proxy = $null
    $answer = $ask.GetResponse()
    try { $text = (New-Object IO.StreamReader $answer.GetResponseStream()).ReadToEnd() } finally { $answer.Dispose() }
    # Enumerated here: Windows PowerShell hands a JSON array on as one object.
    foreach ($p in ($text | ConvertFrom-Json)) { if ($p.type -eq 'page') { $p } }
}

# Call one of ReviewGlass's own commands in its dock page. Throws with the command's error.
function Invoke-CdpCommand([int]$Port, [string]$Command, $Arguments, [int]$TimeoutS = 20) {
    $page = @(Get-CdpPage $Port | Where-Object { $_.url -match '/dock(\.html)?/?([?#].*)?$' })
    if ($page.Count -eq 0) { throw "no dock page on port $Port" }
    $url = ([string]$page[0].webSocketDebuggerUrl) -replace '//localhost', '//127.0.0.1'
    $answer = Invoke-CdpEval $url (New-CdpCommand $Command $Arguments) $TimeoutS | ConvertFrom-Json
    if (-not $answer.ok) { throw "$Command`: $($answer.error)" }
    $answer.value
}

# ---- a program with something on its stdin -----------------------------------------------------

function Invoke-WithInput([string]$Exe, [string]$Arguments, [string]$InputText, [int]$TimeoutS = 20) {
    $i = New-Object Diagnostics.ProcessStartInfo $Exe, $Arguments
    $i.UseShellExecute = $false; $i.CreateNoWindow = $true
    $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true
    $i.StandardOutputEncoding = New-Object Text.UTF8Encoding $false
    # Windows PowerShell opens the pipe with the console's encoding, and a UTF-8 console
    # puts a byte order mark in front of what the program reads.
    $was = [Console]::InputEncoding
    try { [Console]::InputEncoding = New-Object Text.UTF8Encoding $false } catch { $was = $null }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    try { $p = [Diagnostics.Process]::Start($i) } finally { if ($was) { [Console]::InputEncoding = $was } }
    $out = $p.StandardOutput.ReadToEndAsync()
    # Bytes, not the writer: its encoding is the console's.
    $bytes = [Text.Encoding]::UTF8.GetBytes($InputText)
    $p.StandardInput.BaseStream.Write($bytes, 0, $bytes.Length)
    $p.StandardInput.BaseStream.Flush(); $p.StandardInput.Close()
    if (-not $p.WaitForExit($TimeoutS * 1000)) { $p.Kill(); throw "$Exe did not end in $TimeoutS s" }
    @{ ExitCode = $p.ExitCode; Output = $out.GetAwaiter().GetResult(); Ms = [int]$clock.ElapsedMilliseconds }
}

# ---- the installer file itself -------------------------------------------------------------------

function Get-InstallerFact([string]$Path) {
    $v = (Get-Item -LiteralPath $Path).VersionInfo
    Add-Type -AssemblyName System.Drawing
    $icon = [Drawing.Icon]::ExtractAssociatedIcon($Path)
    @{
        Sha256      = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
        FileVersion = $v.FileVersion; ProductVersion = $v.ProductVersion; ProductName = $v.ProductName
        Signature   = [string](Get-AuthenticodeSignature -LiteralPath $Path).Status
        Icon        = $icon
    }
}
