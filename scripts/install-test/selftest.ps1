# The install test tested, without a sandbox: run.ps1 -SelfTest. Four parts:
#   1. the pure parts in lib.ps1, one by one;
#   2. the CDP client against a small WebSocket server of our own on localhost;
#   3. the guard: outside the sandbox every function that could stop, start, delete or write
#      refuses, tried on bait in a temp folder;
#   4. every scenario of in-sandbox.ps1 against a pretend machine: a temp folder for the
#      profile, a table for the registry, and a few lines that behave as ReviewGlass's
#      code reads. It proves the test's own steps run and can fail; it says nothing about
#      ReviewGlass.
# Nothing of this machine is touched: no registry, no profile, no ReviewGlass started.

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'lib.ps1')

$script:Good = 0; $script:Bad = 0
function Check([string]$What, [bool]$Ok, $Seen = '') {
    if ($Ok) { $script:Good++ } else { $script:Bad++; Write-Host "FAIL  $What   $Seen" -ForegroundColor Red }
}
function Throws([scriptblock]$Body) { try { [void](& $Body); $false } catch { $true } }

$Temp = Join-Path ([IO.Path]::GetTempPath()) "rg-install-selftest-$PID"
New-Item -ItemType Directory -Force $Temp | Out-Null

try {
    # ---- 1. the pure parts ----------------------------------------------------------------
    foreach ($f in Get-ChildItem $PSScriptRoot -Filter *.ps1) {
        $tokens = $null; $errors = $null
        [void][Management.Automation.Language.Parser]::ParseFile($f.FullName, [ref]$tokens, [ref]$errors)
        Check "$($f.Name) parses" (@($errors).Count -eq 0) $errors
        Check "$($f.Name) is ASCII" (@([IO.File]::ReadAllBytes($f.FullName) | Where-Object { $_ -gt 127 }).Count -eq 0)
    }

    Check 'version from a name' ((Get-InstallerVersion 'C:\x\ReviewGlass_0.2.0_x64-setup.exe') -eq '0.2.0')
    Check 'pre-release version' ((Get-InstallerVersion 'ReviewGlass_0.3.0-rc.1_x64-setup.exe') -eq '0.3.0-rc.1')
    Check 'another file is refused' (Throws { Get-InstallerVersion 'setup.exe' })
    Check 'versions compare as numbers' ((Compare-AppVersion '0.10.0' '0.9.1') -eq 1)
    Check 'equal versions' ((Compare-AppVersion '0.2.0' '0.2.0') -eq 0)
    Check 'a pre-release is before its release' ((Compare-AppVersion '0.3.0-rc.1' '0.3.0') -eq -1 -and (Compare-AppVersion '0.3.0' '0.3.0-rc.1') -eq 1)
    $h = 'a' * 64
    Check 'hash found' ((Get-ExpectedHash "$h  a.exe`n$('b' * 64)  b.exe`n" 'a.exe') -eq $h)
    Check 'no hash is null' ($null -eq (Get-ExpectedHash "$h  a.exe" 'c.exe'))

    $c = Split-CommandLine '"C:\a b\u.exe" --x "y z"'
    Check 'quoted command line' ($c.Program -eq 'C:\a b\u.exe' -and $c.Arguments -eq '--x "y z"') $c
    Check 'bare command line' ((Split-CommandLine 'C:\u.exe /S').Program -eq 'C:\u.exe')

    $base = 'reviewglass.exe', 'reviewglass-statusline.exe', 'reviewglass-hook.exe', 'uninstall.exe'
    Check '0.2.0 needs no licence files' (Test-InstalledFile $base '0.2.0').Ok
    Check '0.2.0 did not have them' (-not (Test-InstalledFile ($base + $LicenceFiles) '0.2.0').Ok)
    Check '0.2.1 needs them' (-not (Test-InstalledFile $base '0.2.1').Ok)
    Check '0.2.1 with them' (Test-InstalledFile ($base + $LicenceFiles) '0.2.1').Ok
    Check 'by the names About opens' (-not (Test-InstalledFile ($base + 'LICENSE' + 'THIRD-PARTY-NOTICES.md') '0.2.1').Ok)
    Check 'the publisher and the installer''s key by version' ((Get-Publisher '0.2.0') -eq 'sunrisesoftware' -and (Get-InstallKey '0.2.1') -eq 'Software\Sunrise Software Oy\ReviewGlass')
    # The names are the product's own: read them where it says them.
    $conf = [IO.File]::ReadAllText((Join-Path $PSScriptRoot '..\..\src-tauri\tauri.conf.json')) | ConvertFrom-Json
    if ((Compare-AppVersion $conf.version '0.2.0') -gt 0 -or $conf.bundle.publisher) {
        Check 'tauri.conf.json says the same publisher' ($conf.bundle.publisher -ceq (Get-Publisher '0.2.1')) $conf.bundle.publisher
        Check 'tauri.conf.json ships the same licence files' ((@($conf.bundle.resources.PSObject.Properties | ForEach-Object { $_.Value } | Sort-Object) -join ',') -ceq (($LicenceFiles | Sort-Object) -join ','))
    }
    Check 'a missing collector is seen' (-not (Test-InstalledFile $base[0, 1, 3] '0.2.0').Ok)
    Check 'a stranger is seen' (-not (Test-InstalledFile ($base + 'x.dll') '0.2.0').Ok)

    $e = Get-ExpectedUninstallEntry '0.2.0' 'C:\i'
    Check 'the entry equals itself' (@(Compare-Table $e $e).Count -eq 0)
    Check 'a missing entry is wrong everywhere' (@(Compare-Table $e $null).Count -eq $e.Count)
    Check 'the Run value' ((Get-ExpectedRunCommand 'C:\a b') -ceq '"C:\a b\reviewglass.exe" --autostart')

    $off = Get-StartupApprovedData $false ([datetime]'2026-12-26T10:00:00Z'); $on = Get-StartupApprovedData $true
    Check 'StartupApproved is 12 bytes' ($off.Length -eq 12 -and $on.Length -eq 12)
    Check 'off is odd with a time, on is even without' ($off[0] -eq 3 -and [BitConverter]::ToInt64($off, 4) -gt 0 -and $on[0] -eq 2 -and [BitConverter]::ToInt64($on, 4) -eq 0)

    Check 'residue: README''s own' (@(Get-UnnamedResidue 'spool', 'stall.log', 'reconnect.json', 'autostart-restore.json', 'restarts.json', 'measurements').Count -eq 0)
    Check 'residue: a stranger is seen' ((Get-UnnamedResidue 'spool', 'bin') -eq 'bin')
    $readme = [IO.File]::ReadAllText((Join-Path $PSScriptRoot '..\..\README.md'))
    Check 'README names what the test lets stay' (@('reconnect.json', 'autostart-restore.json', 'restarts.json', 'measurements', '%APPDATA%\app.sunrisesoftware.reviewglass', '%LOCALAPPDATA%\app.sunrisesoftware.reviewglass', (Get-InstallKey '0.2.1'), 'bak-reviewglass-last' | Where-Object { -not $readme.Contains($_) }).Count -eq 0)
    $log = 'd t start build=0.2.1 a', 'd t quit by=tray-menu', 'd t start build=0.2.1 a', 'd t quit by=dock-button'
    Check 'quit lines are read, from a line on' ((@(Get-QuitSource $log) -join ',') -eq 'tray-menu,dock-button' -and (@(Get-QuitSource $log 2) -join ',') -eq 'dock-button' -and @(Get-QuitSource $log 4).Count -eq 0)

    $a = '{"b":1,"a":[1,{"x":null}],"e":[],"o":{}}'
    Check 'JSON equals itself reformatted' (Compare-JsonText $a "{`r`n `"b`": 1, `"a`": [1, {`"x`": null}], `"e`": [], `"o`": {}}").SameOrder
    $r = Compare-JsonText $a '{"a":[1,{"x":null}],"b":1,"e":[],"o":{}}'
    Check 'JSON order is told from content' ($r.SameContent -and -not $r.SameOrder)
    Check 'a changed value is seen' (-not (Compare-JsonText $a '{"b":2,"a":[1,{"x":null}],"e":[],"o":{}}').SameContent)
    Check 'a changed case is seen' (-not (Compare-JsonText '{"a":"x"}' '{"a":"X"}').SameContent)
    Check 'a byte order mark is passed over' (Compare-JsonText '{"a":1}' ([char]0xFEFF + '{"a":1}')).SameOrder

    # The lines of a real 0.2.0 log, in the order lib.rs writes them.
    $log = '2026-12-26 03:30:00.000 webview watching=4 of=4', '2026-12-26 03:30:00.100 start build=0.1.0 aaaaaaa',
        '2026-12-26 03:31:00.000 webview watching=3 of=4', '2026-12-26 03:31:00.050 start by=windows-sign-in', '2026-12-26 03:31:00.100 start build=0.2.0 5a6cb96'
    $s = Get-LastStart $log
    Check 'the last start is read' ($s.Starts -eq 2 -and $s.Version -eq '0.2.0' -and $s.Watching -eq 3 -and $s.Of -eq 4 -and $s.BySignIn)
    $s = Get-LastStart ($log + '2026-12-26 03:32:00.000 start build=0.2.0 5a6cb96')
    Check 'a start does not inherit the one before' (-not $s.BySignIn -and $null -eq $s.Watching)
    Check 'an empty log' ((Get-LastStart @()).Starts -eq 0)

    $rep = New-Report @{ v = '1' }
    Check 'an unfinished report is no pass' ((Get-ReportExitCode $rep) -eq 3)
    $rep.finished = $true
    Check 'an empty report is no pass' ((Get-ReportExitCode $rep) -eq 3)
    Add-Result $rep 'a' 'one' 'pass' 'known' 'x' 'x'; Add-Result $rep 'b' 'two | <b>' 'known' 'readme' 'x' "y`nz" 'ref' 'told'
    Check 'a known difference does not fail' ((Get-ReportExitCode $rep) -eq 0)
    Add-Result $rep 'c' 'three' 'fail' 'source' 'x' 'y'
    Check 'a failure fails' ((Get-ReportExitCode $rep) -eq 1)
    Check 'a made-up status is refused' (Throws { Add-Result $rep 'd' 'x' 'ok' 'known' '' '' })
    $md = ConvertTo-ReportMarkdown $rep
    Check 'the report names what came from source' ($md -match 'expected from source' -and $md -match 'check the expectation before the product')
    Check 'a table cell stays a cell' ($md -match [regex]::Escape('b two \| &lt;b>') -and $md -match 'y z')
    Save-Report $rep $Temp
    $back = Read-Report $Temp
    Check 'the report reads back' (@($back.steps).Count -eq 3 -and (Get-ReportExitCode $back) -eq 1)

    $xml = New-SandboxConfig 'C:\a & b\in' 'C:\a & b\out' $true $false 4096 'cmd.exe /c start "t" powershell.exe -File C:\rg-test\in\in-sandbox.ps1'
    $w = @(Test-SandboxConfig $xml); Check 'the .wsb is by the documented format' ($w.Count -eq 0) $w
    $doc = [xml]$xml
    Check '.wsb: escaped paths, in read-only, out writable' ($doc.Configuration.MappedFolders.MappedFolder[0].HostFolder -eq 'C:\a & b\in' -and $doc.Configuration.MappedFolders.MappedFolder[0].ReadOnly -eq 'true' -and $doc.Configuration.MappedFolders.MappedFolder[1].ReadOnly -eq 'false')
    foreach ($broken in ($xml -replace 'vGPU', 'Gpu'), ($xml -replace '>Enable<', '>Yes<'), ($xml -replace '4096', '512'), ($xml -replace 'C:\\a', 'a'), ($xml -replace '</Configuration>', '')) { Check 'a broken .wsb is refused' (@(Test-SandboxConfig $broken).Count -gt 0) }

    # The wizard, on windows as windows.cs describes them.
    $ctl = { param($Id, $Class, $Text, $Enabled = $true, $Visible = $true) [pscustomobject]@{ Id = $Id; Class = $Class; Text = $Text; Enabled = $Enabled; Visible = $Visible; Checked = $false; Handle = $Id } }
    $win = { param($Controls, $Enabled = $true) [pscustomobject]@{ Title = 'ReviewGlass Setup'; Enabled = $Enabled; Controls = $Controls } }
    $s = Get-WizardStep (& $win @((& $ctl 1 'Button' '&Next >'), (& $ctl 2 'Button' 'Cancel'), (& $ctl 1201 'Static' 'Welcome'))) 'in-place'
    Check 'a page is left by its button 1' ($s.Act -eq 'press' -and $s.Button.Id -eq 1)
    Check 'a page at work is waited for' ((Get-WizardStep (& $win @((& $ctl 1 'Button' '&Next >' $false), (& $ctl 2 'Button' 'Cancel'))) 'in-place').Act -eq 'wait')
    Check 'a window behind a message box is left alone' ((Get-WizardStep (& $win @(, (& $ctl 1 'Button' '&Next >')) $false) 'in-place').Act -eq 'wait')
    $choice = @((& $ctl 1 'Button' '&Next >'), (& $ctl 1200 'Button' 'Uninstall before installing'), (& $ctl 1201 'Button' 'Do not uninstall'))
    Check 'uninstall first' ((Get-WizardStep (& $win $choice) 'uninstall-first').Check.Id -eq 1200)
    $s = Get-WizardStep (& $win $choice) 'in-place'; Check 'in place' ($s.Check.Id -eq 1201 -and $s.Uncheck.Id -eq 1200)
    $ask = @((& $ctl 1 'Button' 'OK'), (& $ctl 2 'Button' 'Cancel'), (& $ctl 65535 'Static' 'ReviewGlass is running! Click OK to kill it'))
    Check 'the question is answered yes' ((Get-WizardStep (& $win $ask) 'in-place').Button.Id -eq 1)
    Check 'the question is answered no' ((Get-WizardStep (& $win $ask) 'cancel').Button.Id -eq 2)
    $end = @((& $ctl 1 'Button' '&Close' $false), (& $ctl 2 'Button' 'Cancel'), (& $ctl 1038 'Static' 'Uninstallation was not completed successfully.'))
    Check 'after a no, out by Cancel' ((Get-WizardStep (& $win $end) 'cancel').Button.Id -eq 2)
    Check 'the same page unasked for is an error' ((Get-WizardStep (& $win $end) 'in-place').Act -eq 'error')
    Check 'an error is an error' ((Get-WizardStep (& $win @((& $ctl 1 'Button' 'OK'), (& $ctl 65535 'Static' 'Unable to uninstall!'))) 'in-place').Act -eq 'error')

    $r = Invoke-WithInput 'powershell.exe' '-NoProfile -Command "$t=[Console]::In.ReadToEnd(); [Console]::Out.Write($t.Length); exit 7"' '{"a":1}' 60
    Check 'a program''s stdin, stdout and exit code' ($r.ExitCode -eq 7 -and $r.Output -eq '7') "$($r.ExitCode) '$($r.Output)'"

    # Compiled by the PowerShell the sandbox has, whichever this is.
    $cs = Join-Path $PSScriptRoot 'windows.cs'
    $r = Invoke-WithInput 'powershell.exe' "-NoProfile -Command `"Add-Type -TypeDefinition ([IO.File]::ReadAllText('$cs')); [Console]::Out.Write(@([RgInstallTest.Win]::Of([int[]]@())).Count)`"" '' 90
    Check 'windows.cs compiles in Windows PowerShell and finds no window of no process' ($r.Output -eq '0') $r.Output

    # Outside the sandbox the scenarios refuse to start.
    if (-not (Test-InSandbox)) {
        $r = Invoke-WithInput 'powershell.exe' "-NoProfile -ExecutionPolicy Bypass -File `"$PSScriptRoot\in-sandbox.ps1`" -InDir `"$Temp\none`" -OutDir `"$Temp\none`"" '' 60
        Check 'in-sandbox.ps1 refuses to run here' ($r.ExitCode -eq 4 -and -not (Test-Path "$Temp\none")) $r.ExitCode
    }

    # ---- 2. the CDP client -------------------------------------------------------------------
    $probe = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback, 0); $probe.Start(); $cdpPort = $probe.LocalEndpoint.Port; $probe.Stop()
    $server = [PowerShell]::Create()
    [void]$server.AddScript({
            param($Port)
            $l = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback, $Port); $l.Start()
            # One frame of a server: unmasked, with the length in one, three or nine bytes.
            $frame = {
                param($Stream, [int]$Op, [bool]$Last, [byte[]]$Data)
                $first = $Op; if ($Last) { $first = $Op -bor 0x80 }
                $head = [byte[]]@($first)
                if ($Data.Length -lt 126) { $head += [byte]$Data.Length }
                else { $head += [byte]126; $head += [byte]($Data.Length -shr 8); $head += [byte]($Data.Length -band 255) }
                $Stream.Write($head, 0, $head.Length); $Stream.Write($Data, 0, $Data.Length); $Stream.Flush()
            }
            while ($true) {
                # Asked, not waited in: a blocked accept cannot be stopped.
                while (-not $l.Pending()) { Start-Sleep -Milliseconds 20 }
                $c = $l.AcceptTcpClient(); $st = $c.GetStream(); $st.ReadTimeout = 10000
                $text = ''; while ($text -notmatch "`r`n`r`n$") { $b = $st.ReadByte(); if ($b -lt 0) { break }; $text += [char]$b }
                if ($text -match '^GET /json') {
                    $body = "[{`"type`":`"page`",`"url`":`"http://tauri.localhost/glass`",`"webSocketDebuggerUrl`":`"ws://127.0.0.1:$Port/g`"},{`"type`":`"page`",`"url`":`"http://tauri.localhost/dock`",`"webSocketDebuggerUrl`":`"ws://localhost:$Port/d`"}]"
                    $out = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 200 OK`r`nContent-Type: application/json`r`nContent-Length: $($body.Length)`r`nConnection: close`r`n`r`n$body")
                    $st.Write($out, 0, $out.Length); $c.Close(); continue
                }
                if ($text -match '^GET /stop') { $c.Close(); $l.Stop(); return }
                $key = [regex]::Match($text, '(?i)Sec-WebSocket-Key: (\S+)').Groups[1].Value
                $sha = [Security.Cryptography.SHA1]::Create().ComputeHash([Text.Encoding]::ASCII.GetBytes($key + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11'))
                $out = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 101 Switching Protocols`r`nUpgrade: websocket`r`nConnection: Upgrade`r`nSec-WebSocket-Accept: $([Convert]::ToBase64String($sha))`r`n`r`n")
                $st.Write($out, 0, $out.Length)
                # The client's one masked frame.
                $read = { param($Count) $d = New-Object byte[] $Count; $at = 0; while ($at -lt $Count) { $got = $st.Read($d, $at, $Count - $at); if ($got -le 0) { break }; $at += $got }; , $d }
                $h = & $read 2; $len = $h[1] -band 127
                if ($len -eq 126) { $x = & $read 2; $len = ([int]$x[0] -shl 8) + $x[1] }
                $mask = & $read 4; $data = & $read $len
                for ($i = 0; $i -lt $len; $i++) { $data[$i] = $data[$i] -bxor $mask[$i % 4] }
                $ask = [Text.Encoding]::UTF8.GetString($data) | ConvertFrom-Json
                $inner = if ($ask.params.expression -match 'invoke\("refused"') { '{"ok":false,"error":"no such thing"}' }
                else { '{"ok":true,"value":{"path":"' + $text.Split(' ')[1] + '","long":"' + ('x' * 40000) + '","dot":"' + [char]0xB7 + '"}}' }
                $answer = [Text.Encoding]::UTF8.GetBytes((ConvertTo-Json @{ id = $ask.id; result = @{ result = @{ type = 'string'; value = $inner } } } -Depth 5 -Compress))
                & $frame $st 1 $true ([Text.Encoding]::UTF8.GetBytes('{"method":"Runtime.consoleAPICalled","params":{}}'))
                # In three frames, cut where they fall.
                $third = [int]($answer.Length / 3)
                & $frame $st 1 $false ([byte[]]$answer[0..($third - 1)])
                & $frame $st 0 $false ([byte[]]$answer[$third..(2 * $third - 1)])
                & $frame $st 0 $true ([byte[]]$answer[(2 * $third)..($answer.Length - 1)])
                Start-Sleep -Milliseconds 200; $c.Close()
            }
        }).AddArgument($cdpPort)
    $running = $server.BeginInvoke()
    try {
        Start-Sleep -Milliseconds 500
        Check 'the pages are listed one by one' (@(Get-CdpPage $cdpPort).Count -eq 2)
        $v = Invoke-CdpCommand $cdpPort 'integration_connect' @{ existing = 'chain' }
        Check 'a command goes to the dock page and a long answer comes back whole' ($v.path -eq '/d' -and $v.long.Length -eq 40000 -and $v.dot -eq [string][char]0xB7) "$($v.path) $($v.long.Length)"
        $m = ''; try { [void](Invoke-CdpCommand $cdpPort 'refused' $null) } catch { $m = $_.Exception.Message }
        Check 'a command''s error is an error' ($m -eq 'refused: no such thing') $m
        try { [void](New-Object Net.WebClient).DownloadString("http://127.0.0.1:$cdpPort/stop") } catch { $m = 'closed' }
    } finally {
        foreach ($x in $server.Streams.Error) { Check 'the test''s own server' $false $x }
        if (-not $running.IsCompleted) { $server.Stop() }; $server.Dispose()
    }
    Check 'no server is an error, not a wait' (Throws { Invoke-CdpCommand $cdpPort 'glass_state' $null })
    $expr = New-CdpCommand 'autostart_set' @{ on = $true }
    Check 'the expression names the command and its arguments' ($expr -match 'invoke\("autostart_set",\{"on":true\}\)') $expr

    # ---- 3. the guard ------------------------------------------------------------------------------
    # First by reading: whatever can change or watch the real machine starts with the check.
    # Only then by calling, with bait paths: a call that got past it would leave a mark in a
    # temp folder. What would act on the real machine even so is not called at all when the
    # reading has found a fault.
    $danger = '^(Start-Process|Stop-Process|Remove-Item|Copy-Item|Move-Item|New-Item|Set-Item|Set-ItemProperty|Set-Content|Add-Content|Out-File|Get-Process|Get-CimInstance|Stop-Computer|Invoke-Item|Invoke-WithInput|Invoke-CdpCommand|Save-Report|Write-TextAtomic|explorer\.exe|taskkill(\.exe)?|shutdown\.exe|cmd(\.exe)?|reg(\.exe)?)$'
    $member = '^(WriteAllText|WriteAllBytes|Delete|Kill|SetValue|DeleteValue|DeleteSubKeyTree|DeleteSubKey|CreateSubKey|SetEnvironmentVariable|Run|Press|SetCheck|Of|Save|Start)$'
    $guarded = @(); $unguarded = @()
    foreach ($f in 'in-sandbox.ps1', 'pretend.ps1') {
        $ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot $f), [ref]$null, [ref]$null)
        foreach ($fn in $ast.FindAll({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] }, $true)) {
            $calls = @($fn.Body.FindAll({ param($n) $n -is [Management.Automation.Language.CommandAst] -and [string]$n.GetCommandName() -match $danger }, $true)) +
                @($fn.Body.FindAll({ param($n) $n -is [Management.Automation.Language.InvokeMemberExpressionAst] -and [string]$n.Member -match $member }, $true))
            $first = @($fn.Body.EndBlock.Statements)[0]
            $checks = $null -ne $first -and $first.Extent.Text -match '^Assert-Allowed '
            if ($checks) { $guarded += $fn.Name } elseif ($calls.Count) { $unguarded += "$f $($fn.Name)" }
        }
    }
    Check 'every function that can change the machine begins with Assert-Allowed' ($unguarded.Count -eq 0) ($unguarded -join ', ')
    $mustBe = 'Set-RegValue', 'Remove-RegValue', 'Remove-RegTree', 'Invoke-Program', 'Open-ShellItem', 'Open-FromHere', 'Start-CommandLine', 'Get-AppProcess', 'Get-AppWebView',
        'Get-InstallerProcess', 'Get-InstallerWindow', 'Send-WizardStep', 'Register-WebView2', 'Enable-RemoteDebugging', 'Invoke-AppCommand', 'Invoke-Collector', 'Install-Silent',
        'Uninstall-Silent', 'Start-App', 'Stop-App', 'Reset-Profile', 'Invoke-Wizard', 'Write-Text', 'Remove-Tree', 'Save-Evidence', 'Save-Step', 'Invoke-AllScenario'
    $lost = @($mustBe | Where-Object { $guarded -notcontains $_ })
    Check 'the functions known to be dangerous are all guarded' ($lost.Count -eq 0) ($lost -join ', ')

    if (Test-InSandbox) { Write-Host 'In the sandbox everything is allowed: the refusals are not tried.' }
    elseif ($unguarded.Count -eq 0 -and $lost.Count -eq 0) {
        # Outside the self-test's folder, as a real profile is.
        $bait = Join-Path ([IO.Path]::GetTempPath()) "rg-install-bait-$PID"
        try {
            $baitP = & { . (Join-Path $PSScriptRoot 'in-sandbox.ps1') -LoadOnly; New-PathTable "$bait\home" "$bait\home\AppData\Local" "$bait\home\AppData\Roaming" }
            foreach ($d in $baitP.Claude, $baitP.Bin, $baitP.Web, $baitP.Menu, $baitP.Work) { New-Item -ItemType Directory -Force $d | Out-Null }
            [IO.File]::WriteAllText($baitP.Settings, 'the user''s own')
            $mark = "$bait\mark.cmd"; [IO.File]::WriteAllText($mark, "@echo ran> `"$bait\ran.txt`"")
            Copy-Item $mark "$($baitP.Menu)\Stop ReviewGlass.lnk.cmd"
            # Every name, and each file's time and text. Not a folder's time: Windows updates that late.
            $look = { @(Get-ChildItem $bait -Recurse -Force | ForEach-Object { if ($_.PSIsContainer) { $_.FullName } else { "$($_.FullName) $($_.LastWriteTimeUtc.Ticks) $([IO.File]::ReadAllText($_.FullName))" } }) -join "`n" }
            $before = & $look
            $calls = [ordered]@{
                'Set-RegValue' = { Set-RegValue 'Software\rg-install-selftest-bait' 'x' 'y' }
                'Remove-RegValue' = { Remove-RegValue 'Software\rg-install-selftest-bait' 'x' }
                'Remove-RegTree' = { Remove-RegTree 'Software\rg-install-selftest-bait' }
                'Invoke-Program' = { Invoke-Program $mark '/S' 5 }
                'Open-ShellItem' = { Open-ShellItem $mark }
                'Open-FromHere' = { Open-FromHere $mark }
                'Start-CommandLine' = { Start-CommandLine "`"$mark`"" }
                'Get-AppProcess' = { Get-AppProcess }
                'Get-AppWebView' = { Get-AppWebView }
                'Get-InstallerProcess' = { Get-InstallerProcess }
                'Get-InstallerWindow' = { Get-InstallerWindow }
                'Send-WizardStep' = { Send-WizardStep $null $null }
                'Register-WebView2' = { Register-WebView2 'C:\none\1.2.3.4' }
                'Enable-RemoteDebugging' = { Enable-RemoteDebugging }
                'Invoke-AppCommand' = { Invoke-AppCommand 'glass_state' $null }
                'Invoke-Collector' = { Invoke-Collector $mark '' }
                'Install-Silent' = { Install-Silent $mark }
                'Uninstall-Silent' = { Uninstall-Silent }
                'Start-App' = { Start-App }
                'Stop-App' = { Stop-App }
                'Reset-Profile' = { Reset-Profile }
                'Invoke-Wizard' = { Invoke-Wizard $mark 'in-place' }
                'Write-Text' = { Write-Text $P.Settings 'changed' }
                'Remove-Tree' = { Remove-Tree $P.Claude }
                'Save-Evidence' = { Save-Evidence 'x' }
                'Save-Step' = { Save-Step }
                'Invoke-AllScenario' = { Invoke-AllScenario }
            }
            Check 'every dangerous function is tried' (@($mustBe | Where-Object { -not $calls.Contains($_) }).Count -eq 0)
            # Loaded as anyone could load it, with no pretend root and then with a good one.
            foreach ($root in $null, $Temp) {
                $script:PretendRoot = $root
                $through = & {
                    . (Join-Path $PSScriptRoot 'in-sandbox.ps1') -LoadOnly -OutDir "$bait\out"
                    # lib.ps1, loaded again, has cleared it.
                    $script:PretendRoot = $root
                    $P = $baitP; $Report = New-Report @{}; $Job = [pscustomobject]@{ installer = 'x' }
                    foreach ($name in $calls.Keys) {
                        $said = 'nothing'
                        try { [void](& $calls[$name]) } catch { $said = $_.Exception.Message }
                        if ($said -notlike 'REFUSED: *') { "$name said: $said" }
                    }
                }
                Check "outside the sandbox, pretend root '$root': every dangerous function refuses" (@($through).Count -eq 0) (@($through) -join ' || ')
                Check "outside the sandbox, pretend root '$root': the bait is untouched" ((& $look) -ceq $before) "$before
--- now ---
$(& $look)"
                Check "outside the sandbox, pretend root '$root': no registry key was made" ($null -eq [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Software\rg-install-selftest-bait'))
            }
            # The check itself, with a good root.
            $script:PretendRoot = $Temp
            $said = { param($Path) try { Assert-Allowed 'x' $Path; '' } catch { $_.Exception.Message } }
            Check 'a path under the root is allowed' ((& $said "$Temp\a\b") -eq '')
            Check 'a path that climbs out is refused' ((& $said "$Temp\..\rg-install-bait-$PID\home") -match 'is outside')
            Check 'a neighbour with the same beginning is refused' ((& $said "$Temp-2\a") -match 'is outside')
            Check 'one bad path among good ones is refused' ((& $said @("$Temp\a", $env:USERPROFILE)) -match 'is outside')
            Check 'a relative path is refused' ((& $said 'a\b') -match 'not a full path')
            Check 'an empty path is refused' ((& $said @("$Temp\a", '')) -match 'not a full path')
            New-Item -ItemType Junction -Path "$Temp\way-out" -Target "$bait\home" | Out-Null
            Check 'a junction that leads out is refused' ((& $said "$Temp\way-out\.claude") -match 'is a link')
            [IO.Directory]::Delete("$Temp\way-out")
            foreach ($wrongRoot in $env:USERPROFILE, [IO.Path]::GetTempPath(), "$Temp\deeper", 'C:\', "$bait\home") {
                $script:PretendRoot = $wrongRoot
                Check "a pretend root of $wrongRoot is refused" ((& $said "$wrongRoot\x") -match 'not the self-test')
            }
            # The name in the environment can be set by anyone.
            $script:PretendRoot = $null; $name = $env:USERNAME
            try { $env:USERNAME = 'WDAGUtilityAccount'; Check 'a borrowed user name opens nothing' ((& $said "$Temp\a") -like 'REFUSED: *') } finally { $env:USERNAME = $name }
        } finally { $script:PretendRoot = $null; Remove-Item -LiteralPath $bait -Recurse -Force -ErrorAction SilentlyContinue }
    }

    # ---- 4. the scenarios on a pretend machine --------------------------------------------------
    . (Join-Path $PSScriptRoot 'pretend.ps1')
    $script:PretendRoot = $Temp
    foreach ($case in Get-PretendCase) {
        $out = Join-Path $Temp "out-$($case.Name)"
        $r = Invoke-Pretend $case (Join-Path $Temp $case.Name) $out
        $got = @($r.steps | Where-Object { $_.status -eq 'fail' } | ForEach-Object { $_.id })
        $missed = @($case.Fails | Where-Object { $got -notcontains $_ }); $more = @($got | Where-Object { $case.Fails -notcontains $_ })
        $detail = @($r.steps | Where-Object { $more -contains $_.id } | ForEach-Object { "$($_.id): $($_.observed)" }) -join ' || '
        Check "pretend machine '$($case.Name)': fails exactly where it is broken ($($case.Fails -join ', '))" ($missed.Count -eq 0 -and $more.Count -eq 0) "not seen: $($missed -join ','); besides: $detail"
        Check "pretend machine '$($case.Name)': the report is finished" ([bool]$r.finished -and (Test-Path "$out\report.md"))
        if ($case.Known) {
            $known = @($r.steps | Where-Object { $_.status -eq 'known' } | ForEach-Object { $_.id })
            Check "pretend machine '$($case.Name)': the known differences" (($known -join ',') -eq ($case.Known -join ',')) ($known -join ',')
        }
        if ($env:RG_SELFTEST_KEEP) { Copy-Item $out $env:RG_SELFTEST_KEEP -Recurse -Force }
    }
} finally { $script:PretendRoot = $null; Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue }

Write-Host "self-test: $script:Good passed, $script:Bad failed (PowerShell $($PSVersionTable.PSVersion))"
exit $(if ($script:Bad) { 1 } else { 0 })
