<#
.SYNOPSIS
Install, upgrade and uninstall ReviewGlass on a clean Windows 11 (Windows Sandbox), and say
what passed. No administrator rights; this machine's own ReviewGlass is not touched.

.EXAMPLE
pwsh scripts/install-test/run.ps1 -Tag v0.2.0 -From v0.1.0
The release's installer, and the upgrade to it from an older release.

.EXAMPLE
pwsh scripts/install-test/run.ps1
The newest installer built here (pnpm tauri build).

.EXAMPLE
pwsh scripts/install-test/run.ps1 -SelfTest
The test's own logic, without a sandbox and without a ReviewGlass.

.NOTES
Exit codes: 0 every check passed, 1 a check failed, 2 the test could not begin,
3 it began and did not finish.
#>
param(
    # The installer to test. Without it and without -Tag: the newest one built here.
    [string]$Installer,
    # Test a GitHub release instead, drafts too (gh must be signed in): v0.2.0
    [string]$Tag,
    # An older release to upgrade from: v0.1.0
    [string]$From,
    # Or an older installer's file.
    [string]$FromInstaller,
    # Close the sandbox at the end: OnSuccess leaves it open after a failure, to be looked at.
    [ValidateSet('OnSuccess', 'Always', 'Never')] [string]$Close = 'OnSuccess',
    [int]$TimeoutMinutes = 45,
    [int]$MemoryMB = 4096,
    # No network in the sandbox: ReviewGlass itself needs none.
    [switch]$NoNetwork,
    # Share the graphics card. Off, because it crashed sandboxes in 2026 (README).
    [switch]$VGpu,
    # Make the work folder and the .wsb file, and start nothing.
    [switch]$StageOnly,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
if ($SelfTest) { & (Join-Path $PSScriptRoot 'selftest.ps1'); exit $LASTEXITCODE }
. (Join-Path $PSScriptRoot 'lib.ps1')

$Repo = 'Sunrisesoftware-app/reviewglass'
$Root = Split-Path (Split-Path $PSScriptRoot)

function Stop-Because([string]$Why) { Write-Host $Why -ForegroundColor Yellow; exit 2 }

# ---- is there a sandbox ------------------------------------------------------------------

$SandboxExe = Join-Path $env:SystemRoot 'System32\WindowsSandbox.exe'
if (-not $StageOnly) {
    if (-not (Test-Path -LiteralPath $SandboxExe)) {
        $edition = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion').EditionID
        $virtual = (Get-CimInstance Win32_ComputerSystem).HypervisorPresent -or (Get-CimInstance Win32_Processor | Select-Object -First 1).VirtualizationFirmwareEnabled
        Stop-Because @"
Windows Sandbox is not enabled on this PC, so nothing was done. To enable it, once:

  1. Open PowerShell as administrator (Start, type PowerShell, Run as administrator) and run:

       Enable-WindowsOptionalFeature -Online -FeatureName Containers-DisposableClientVM -All

  2. Answer Y to the restart, or restart Windows yourself. Save your work first.
  3. Open Windows Sandbox once from the Start Menu, let it update itself, and close it.
  4. Run this command again.

It needs Windows 11 Pro, Enterprise or Education (this PC: $edition) and virtualization
turned on in the firmware, BIOS/UEFI (this PC: $(if ($virtual) { 'on' } else { 'looks off' })).
"@
    }
    if (Get-Process -Name 'WindowsSandboxClient', 'WindowsSandboxRemoteSession' -ErrorAction SilentlyContinue) {
        Stop-Because 'A Windows Sandbox is already open, and Windows allows one at a time. Close it and run this again.'
    }
}

# ---- the installers --------------------------------------------------------------------------

# Under target/: outside AppData, which Windows virtualises for the Claude app's children
# (adr.rg.019), so a sandbox started from there would be given a folder that is not there.
$Work = Join-Path $Root "src-tauri\target\install-test\$(Get-Date -Format 'yyyyMMdd-HHmmss')"
$In = Join-Path $Work 'in'; $Out = Join-Path $Work 'out'

# A release's installer, checked against the release's own SHA256SUMS.txt.
function Get-Release([string]$ReleaseTag) {
    if ($ReleaseTag -notmatch '^v\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') { Stop-Because "not a release tag: $ReleaseTag (they look like v0.2.0)" }
    if (-not (Get-Command gh -ErrorAction SilentlyContinue)) { Stop-Because 'The GitHub CLI (gh) is not installed; give the installer''s file with -Installer instead.' }
    $dir = Join-Path $Work "release-$ReleaseTag"
    New-Item -ItemType Directory -Force $dir | Out-Null
    # Out-Host: what gh prints is not this function's answer.
    & gh release download $ReleaseTag -R $Repo -D $dir -p '*_x64-setup.exe' -p 'SHA256SUMS.txt' | Out-Host
    if ($LASTEXITCODE -ne 0) { Stop-Because "The release $ReleaseTag could not be downloaded. A draft is visible only to a signed-in owner: gh auth status" }
    $exe = Join-Path $dir "ReviewGlass_$($ReleaseTag.Substring(1))_x64-setup.exe"
    if (-not (Test-Path -LiteralPath $exe)) { Stop-Because "The release $ReleaseTag has no $(Split-Path $exe -Leaf)" }
    $want = Get-ExpectedHash ([IO.File]::ReadAllText((Join-Path $dir 'SHA256SUMS.txt'))) (Split-Path $exe -Leaf)
    $have = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($want -ne $have) { Stop-Because "The installer of $ReleaseTag does not match its SHA256SUMS.txt: $have, not $want" }
    Write-Host "$ReleaseTag`: SHA-256 matches SHA256SUMS.txt"
    $exe
}

if ($Tag -and $Installer) { Stop-Because 'Give -Tag or -Installer, not both.' }
if ($From -and $FromInstaller) { Stop-Because 'Give -From or -FromInstaller, not both.' }
if ($Tag) { $exe = Get-Release $Tag; $source = "release $Tag" }
else {
    if (-not $Installer) {
        $built = Get-ChildItem (Join-Path $Root 'src-tauri\target\release\bundle\nsis') -Filter 'ReviewGlass_*_x64-setup.exe' -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1
        if (-not $built) { Stop-Because 'No installer has been built here. Build one (pnpm tauri build), or test a release: -Tag v0.2.0' }
        $Installer = $built.FullName
    }
    if (-not (Test-Path -LiteralPath $Installer)) { Stop-Because "No such file: $Installer" }
    $exe = (Resolve-Path -LiteralPath $Installer).ProviderPath; $source = "local file $exe"
}
$older = $null
if ($From) { $older = Get-Release $From } elseif ($FromInstaller) {
    if (-not (Test-Path -LiteralPath $FromInstaller)) { Stop-Because "No such file: $FromInstaller" }
    $older = (Resolve-Path -LiteralPath $FromInstaller).ProviderPath
}
$version = Get-InstallerVersion $exe
$fromVersion = $null
if ($older) {
    $fromVersion = Get-InstallerVersion $older
    if ((Compare-AppVersion $fromVersion $version) -ge 0) { Stop-Because "$fromVersion is not older than $version, so there is no upgrade to test." }
}

# ---- the work folder ---------------------------------------------------------------------------

New-Item -ItemType Directory -Force $In, $Out | Out-Null
foreach ($f in 'in-sandbox.ps1', 'lib.ps1', 'windows.cs') { Copy-Item -LiteralPath (Join-Path $PSScriptRoot $f) -Destination $In }
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'fixtures') -Destination $In -Recurse
Copy-Item -LiteralPath $exe -Destination $In
if ($older) { Copy-Item -LiteralPath $older -Destination $In }
Write-TextAtomic (Join-Path $In 'job.json') (ConvertTo-Json ([ordered]@{
            version = $version; installer = Split-Path $exe -Leaf; source = $source
            sha256 = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
            fromVersion = $fromVersion; fromInstaller = $(if ($older) { Split-Path $older -Leaf } else { $null })
            network = -not $NoNetwork
        }))
# start: the logon command's own window is hidden in some versions of the sandbox.
$command = 'cmd.exe /c start "ReviewGlass install test" powershell.exe -NoProfile -NoExit -ExecutionPolicy Bypass -File C:\rg-test\in\in-sandbox.ps1'
$xml = New-SandboxConfig $In $Out (-not $NoNetwork) ([bool]$VGpu) $MemoryMB $command
$wrong = @(Test-SandboxConfig $xml)
if ($wrong.Count) { throw "the sandbox configuration is wrong: $($wrong -join '; ')" }
$wsb = Join-Path $Work 'install-test.wsb'
Write-TextAtomic $wsb $xml
Write-Host "Testing ReviewGlass $version ($source)$(if ($older) { ", and the upgrade from $fromVersion" })"
Write-Host "Work folder: $Work"
if ($StageOnly) { Write-Host "Staged only. To run it: open $wsb"; exit 0 }

# ---- the run --------------------------------------------------------------------------------------

function Test-SandboxOpen { [bool](Get-Process -Name 'WindowsSandboxClient', 'WindowsSandboxRemoteSession' -ErrorAction SilentlyContinue) }

Start-Process -FilePath $SandboxExe -ArgumentList "`"$wsb`""
Write-Host "Windows Sandbox is starting. It works by itself for a few minutes; leave its window alone, and use the rest of this PC as usual."
$clock = [Diagnostics.Stopwatch]::StartNew()
$shown = 0; $wasOpen = $false; $closedAt = $null; $why = $null; $report = $null
while ($true) {
    Start-Sleep -Seconds 3
    $now = Read-Report $Out
    if ($now) {
        $report = $now
        $steps = @($report.steps)
        for (; $shown -lt $steps.Count; $shown++) {
            $s = $steps[$shown]
            $colour = @{ pass = 'Green'; fail = 'Red'; known = 'Yellow'; note = 'Gray'; skip = 'DarkGray' }[[string]$s.status]
            Write-Host ("  {0,-5} {1,-10} {2}" -f $s.status, $s.id, $s.title) -ForegroundColor $colour
            if ($s.status -eq 'fail') { Write-Host "        expected: $($s.expected)`n        observed: $($s.observed)" }
        }
        if ($report.finished) { break }
    }
    if (Test-SandboxOpen) { $wasOpen = $true; $closedAt = $null }
    elseif ($wasOpen) {
        if ($null -eq $closedAt) { $closedAt = $clock.Elapsed }
        elseif (($clock.Elapsed - $closedAt).TotalSeconds -gt 15) { $why = 'The sandbox closed before the test was through. If you did not close it, it crashed: see "When the sandbox itself fails" in the README.'; break }
    }
    if ($clock.Elapsed.TotalMinutes -gt 10 -and -not (Test-Path -LiteralPath (Join-Path $Out 'started.txt'))) { $why = 'The test had not begun after 10 minutes. Look at the sandbox window: it may be updating itself, or have an error.'; break }
    if ($clock.Elapsed.TotalMinutes -gt $TimeoutMinutes) { $why = "The test was not through after $TimeoutMinutes minutes (-TimeoutMinutes)."; break }
}

$code = 3
if ($report) { $code = Get-ReportExitCode $report }
Write-Host ''
if ($why) { Write-Host $why -ForegroundColor Yellow }
if ($report) {
    $c = Get-ReportCount $report
    $verdict = @{ 0 = 'PASSED'; 1 = 'FAILED'; 3 = 'NOT FINISHED' }[$code]
    Write-Host "$verdict`: $($c.pass) passed, $($c.fail) failed, $($c.known) known differences, $($c.note) notes, $($c.skip) skipped" -ForegroundColor $(if ($code -eq 0) { 'Green' } else { 'Red' })
    Write-Host "Report:   $(Join-Path $Out 'report.md')"
    Write-Host "Evidence: $(Join-Path $Out 'evidence')"
}
if ($Close -eq 'Always' -or ($Close -eq 'OnSuccess' -and $code -eq 0)) {
    # The sandbox shuts itself down, but its window stays, empty, and no other sandbox can be
    # opened while it does. None was open when this began, so the one there now is ours.
    Write-TextAtomic (Join-Path $Out 'close.txt') 'close'
    $clock.Restart()
    while ((Get-Process -Name 'vmmemWindowsSandbox' -ErrorAction SilentlyContinue) -and $clock.Elapsed.TotalSeconds -lt 60) { Start-Sleep -Milliseconds 500 }
    Get-Process -Name 'WindowsSandboxClient', 'WindowsSandboxRemoteSession' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}
elseif (Test-SandboxOpen) { Write-Host 'The sandbox is left open. Closing its window deletes everything in it; the report stays.' }
exit $code
