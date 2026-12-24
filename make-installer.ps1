# Builds the Ely.by launcher and game, then makes "Horizon Ely Setup.zip" on your desktop.
# Run from the horizon-ely folder:  powershell -ExecutionPolicy Bypass -File .\make-installer.ps1
$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
if (-not $env:HORIZON_GAME_BUILD_ID) { $env:HORIZON_GAME_BUILD_ID = "ely-build" }

Push-Location "$root\launcher"
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "Launcher build failed" }
Pop-Location

Push-Location $root
cargo build --release -p horizon-game
if ($LASTEXITCODE -ne 0) { throw "Game build failed" }
Pop-Location

$out = Join-Path ([Environment]::GetFolderPath("Desktop")) "Horizon Ely Setup"
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory $out | Out-Null
Copy-Item "$root\launcher\target\release\horizon-launcher.exe" "$out\horizon-launcher-setup.exe"
Copy-Item "$root\target\release\horizon-client.exe" "$out\horizon-client.exe"

$zip = "$out.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path "$out\*" -DestinationPath $zip
Write-Host "Done: $zip"
Write-Host "To install: unzip it, keep both files together, run horizon-launcher-setup.exe."
