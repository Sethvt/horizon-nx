# Builds the Ely.by launcher and game, then makes "Horizon Ely Setup.zip" on your desktop.
# Run from the horizon-ely folder:  powershell -ExecutionPolicy Bypass -File .\make-installer.ps1
# With GAME_263_DIR set to a checkout of the last 26.3 build (d667149, as windows.yml does), it
# also builds that game as horizon-client-26.3.exe, for Game version 26.3 beside Play.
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

$game263 = $null
if ($env:GAME_263_DIR -and (Test-Path "$env:GAME_263_DIR\Cargo.toml")) {
  $target263 = if ($env:GAME_263_TARGET) { $env:GAME_263_TARGET } else { "$root\target-263" }
  $buildId = $env:HORIZON_GAME_BUILD_ID
  $env:HORIZON_GAME_BUILD_ID = "$buildId-26.3"
  Push-Location $env:GAME_263_DIR
  cargo build --release -p horizon-game --target-dir $target263
  $code = $LASTEXITCODE
  Pop-Location
  $env:HORIZON_GAME_BUILD_ID = $buildId
  if ($code -ne 0) { throw "26.3 game build failed" }
  $game263 = "$target263\release\horizon-client.exe"
}

$out = Join-Path ([Environment]::GetFolderPath("Desktop")) "Horizon Ely Setup"
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory $out | Out-Null
Copy-Item "$root\launcher\target\release\horizon-launcher.exe" "$out\horizon-launcher-setup.exe"
Copy-Item "$root\target\release\horizon-client.exe" "$out\horizon-client.exe"
if ($game263) { Copy-Item $game263 "$out\horizon-client-26.3.exe" }

$zip = "$out.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path "$out\*" -DestinationPath $zip
Write-Host "Done: $zip"
Write-Host "To install: unzip it, keep the files together, run horizon-launcher-setup.exe."
