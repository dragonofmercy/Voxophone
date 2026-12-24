# Installers only (MSI and NSIS), from the exe made by build.ps1, in src-tauri/target/release/bundle.
# The updater artifacts (.sig) are signed with ../keys/updater.key, kept outside the repo.
$ErrorActionPreference = "Stop"
$repo = Join-Path $PSScriptRoot ".."
Set-Location $repo

$key = Join-Path $repo "..\keys\updater.key"
if (-not (Test-Path $key)) { throw "Updater signing key not found: $key" }
if (-not (Test-Path src-tauri/target/release/voxophone.exe)) { throw "No exe to package: run build.ps1 first" }

$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content $key -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""
try {
    cargo tauri bundle
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
} finally {
    Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue
}

Get-ChildItem src-tauri/target/release/bundle -Recurse -Include *.msi, *.exe | ForEach-Object { $_.FullName }
