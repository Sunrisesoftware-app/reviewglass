# Renders the pictures in docs/media with Microsoft Edge in headless mode. Run from
# anywhere:  pwsh docs/media/render.ps1
#   hero.html          -> reviewglass-hero.png   the README's first picture (2400x1200)
#   hero.html?social   -> social-preview.png     GitHub's social preview (1280x640)
#   the app's own page -> drawer-diff.png        the drawer's Diff tab, by scripts/ui-harness
# The last one needs the built pages (pnpm build) and is skipped without them.
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Resolve-Path (Join-Path $here '../..')
$edge = @(
  "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe",
  "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe"
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $edge) { throw 'Microsoft Edge was not found' }

$page = ([System.Uri](Join-Path $here 'hero.html')).AbsoluteUri
$work = Join-Path ([System.IO.Path]::GetTempPath()) 'reviewglass-render'
$harness = Join-Path $work 'harness'
New-Item -ItemType Directory -Force $harness | Out-Null

function Render-Page($url, $out, $scale) {
  & $edge --headless=new --disable-gpu --hide-scrollbars --no-first-run `
    "--user-data-dir=$(Join-Path $work 'edge')" --window-size=1600,800 "--force-device-scale-factor=$scale" `
    "--screenshot=$out" $url 2>$null | Out-Null
}
function Write-Size($out) { Write-Output ("{0}  {1:N0} bytes" -f $out, (Get-Item $out).Length) }

# The README's picture at 1.5x for sharp text.
$hero = Join-Path $here 'reviewglass-hero.png'
Render-Page $page $hero 1.5
Write-Size $hero

# The social preview is smaller than the page, where Edge spaces small letters unevenly:
# drawn at three times its size and reduced.
$large = Join-Path $work 'social-large.png'
$social = Join-Path $here 'social-preview.png'
Render-Page "$page`?social" $large 2.4
Add-Type -AssemblyName System.Drawing
$from = [System.Drawing.Image]::FromFile($large)
$to = [System.Drawing.Bitmap]::new(1280, 640, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
$g = [System.Drawing.Graphics]::FromImage($to)
$g.InterpolationMode = 'HighQualityBicubic'
$g.PixelOffsetMode = 'HighQuality'
$g.DrawImage($from, [System.Drawing.Rectangle]::new(0, 0, 1280, 640))
$to.Save($social, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $to.Dispose(); $from.Dispose()
Write-Size $social

# The Diff tab is the product's own page with the harness's invented data. The harness
# gives a page its size in physical pixels, so a sharp picture is one scenario, twice as
# large, at 200 %; the harness runs from a copy, so its own scenarios stay as they are.
if (-not (Test-Path (Join-Path $root 'build/index.html'))) {
  Write-Warning 'drawer-diff.png not rendered: run "pnpm build" first'
  return
}
Copy-Item (Join-Path $root 'scripts/ui-harness/*') $harness -Force
Move-Item (Join-Path $harness 'fixtures.mjs') (Join-Path $harness 'base.mjs') -Force
Set-Content (Join-Path $harness 'fixtures.mjs') @'
import { scenarios as all } from "./base.mjs";
export const scenarios = all.filter((s) => s.name === "drawer-diff").map((s) => ({ ...s, size: [1760, 1160] }));
'@
node (Join-Path $harness 'shoot.mjs') --build (Join-Path $root 'build') --out $work --theme light --scale 2 --no-audit
if ($LASTEXITCODE) { throw 'The UI harness failed' }
$diff = Join-Path $here 'drawer-diff.png'
Copy-Item (Join-Path $work 'drawer-diff.light.200.png') $diff -Force
Write-Size $diff
