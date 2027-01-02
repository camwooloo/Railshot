# Puts the built programs and the examples together, makes the installer, and update.json, which tells older versions about it.
#   installer\build.ps1 -Version 0.1.0 [-Built target\release] [-Out dist]
param([Parameter(Mandatory)][string]$Version, [string]$Built = "target\release", [string]$Out = "dist")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
Set-Location $root
$nsis = @("${env:ProgramFiles(x86)}\NSIS\makensis.exe", "$env:ProgramFiles\NSIS\makensis.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $nsis) { throw "NSIS is missing. Install it with: choco install nsis" }

$stage = Join-Path $root "$Out\stage"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force "$stage\examples" | Out-Null
foreach ($p in "railshot", "railshot-mcp", "railshot-start") { Copy-Item "$Built\$p.exe" $stage }
Copy-Item LICENSE-MIT "$stage\LICENSE-MIT.txt"
Copy-Item LICENSE-APACHE "$stage\LICENSE-APACHE.txt"
Copy-Item crates\front\art\Onest-OFL.txt $stage
Copy-Item crates\engine\src\motion\LICENSE-AJIAN-MOTION.txt "$stage\Ajian-Motion-MIT.txt"
# Only what git knows, so nothing private or half made gets in.
foreach ($f in git ls-files scenes scripts models characters materials sounds style.json) {
    $to = Join-Path "$stage\examples" $f
    New-Item -ItemType Directory -Force (Split-Path $to) | Out-Null
    Copy-Item $f $to
}

$file = "Railshot-Setup-$Version.exe"
$path = Join-Path $root "$Out\$file"
& $nsis /V2 "/DVERSION=$Version" "/DSTAGE=$stage" "/DOUT=$path" installer\railshot.nsi
if ($LASTEXITCODE) { throw "makensis failed" }
$list = [ordered]@{ version = $Version; file = $file; sha256 = (Get-FileHash $path -Algorithm SHA256).Hash.ToLower(); size = (Get-Item $path).Length }
[IO.File]::WriteAllText((Join-Path $root "$Out\update.json"), ($list | ConvertTo-Json))
Get-Content "$Out\update.json"
