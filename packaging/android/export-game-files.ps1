# Always and Forever: zips the game files your PC launcher prepared, for the phone.
# Run it on the PC after the game has run there once on that game version:
#   powershell -ExecutionPolicy Bypass -File packaging\android\export-game-files.ps1 -Version 26.4.1
#   powershell -ExecutionPolicy Bypass -File packaging\android\export-game-files.ps1 -Version 26.3
# It makes "Always and Forever game files <version>.zip" on your Desktop. Copy that to the phone
# and pick it with "Import game files" in the app (Versions): it goes to that game version.
param(
  [ValidateSet('26.4.1', '26.3')]
  [string]$Version = '26.4.1'
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

$roots = @(
  (Join-Path $env:APPDATA 'horizon-launcher'),
  (Join-Path $env:LOCALAPPDATA 'horizon-launcher')
) | Where-Object { Test-Path $_ }

# The Minecraft version a horizon-resources.json was prepared from: its "origin": {"minecraft": ...}
# (or a top-level "minecraft"), read from the start of the file.
function Get-GameVersion([string]$path) {
  $stream = [System.IO.File]::OpenRead($path)
  try {
    $buffer = New-Object byte[] 262144
    $read = $stream.Read($buffer, 0, $buffer.Length)
    $text = [System.Text.Encoding]::UTF8.GetString($buffer, 0, $read)
  } finally {
    $stream.Dispose()
  }
  $m = [regex]::Match($text, '"origin"\s*:\s*\{[^{}]*?"minecraft"\s*:\s*"([^"]+)"')
  if (-not $m.Success) { $m = [regex]::Match($text, '"minecraft"\s*:\s*"([^"]+)"') }
  if ($m.Success) { return $m.Groups[1].Value }
  # Else the version folder's research-lock.json: {"minecraft": {"version": ...}}.
  $dir = Split-Path $path -Parent
  while ($dir) {
    $lock = Join-Path $dir 'research-lock.json'
    if (Test-Path $lock) {
      try { return [string]((Get-Content $lock -Raw | ConvertFrom-Json).minecraft.version) } catch { return '' }
    }
    $dir = Split-Path $dir -Parent
  }
  return ''
}

$all = foreach ($root in $roots) {
  Get-ChildItem -Path $root -Recurse -Filter 'horizon-resources.json' -ErrorAction SilentlyContinue |
    Where-Object { $_.DirectoryName -match '\\\.local\\horizon-client\\' }
}
$found = $all | Where-Object { (Get-GameVersion $_.FullName) -eq $Version }
if (-not $found) {
  $others = ($all | ForEach-Object { Get-GameVersion $_.FullName } | Where-Object { $_ } | Sort-Object -Unique) -join ', '
  Write-Host "Couldn't find prepared game files for Minecraft $Version." -ForegroundColor Red
  if ($others) { Write-Host "Found game files for: $others" }
  Write-Host "Open the Always and Forever launcher, pick Game version $Version next to Play, press Play once, then run this again." -ForegroundColor Red
  exit 1
}
$newest = $found | Sort-Object LastWriteTime -Descending | Select-Object -First 1
$source = $newest.DirectoryName
$size = (Get-ChildItem $source -Recurse -File | Measure-Object Length -Sum).Sum / 1MB
Write-Host ("Minecraft {0} game files: {1} ({2:N0} MB)" -f $Version, $source, $size)

$desktop = [Environment]::GetFolderPath('Desktop')
$zip = Join-Path $desktop "Always and Forever game files $Version.zip"
if (Test-Path $zip) { Remove-Item $zip }
Write-Host "Zipping... this can take a few minutes."
# Entries named with forward slashes, which every zip reader (Android's too) takes as folders.
$archive = [System.IO.Compression.ZipFile]::Open($zip, [System.IO.Compression.ZipArchiveMode]::Create)
try {
  $prefix = $source.TrimEnd('\') + '\'
  foreach ($file in Get-ChildItem $source -Recurse -File) {
    $name = $file.FullName.Substring($prefix.Length).Replace('\', '/')
    [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $file.FullName, $name, [System.IO.Compression.CompressionLevel]::Optimal) | Out-Null
  }
} finally {
  $archive.Dispose()
}
$zipSize = (Get-Item $zip).Length / 1MB
Write-Host ("Done: {0} ({1:N0} MB). Copy it to your phone and pick it with Import game files." -f $zip, $zipSize) -ForegroundColor Green
