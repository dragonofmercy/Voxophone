# Optimized build, without installer: src-tauri/target/release/voxophone.exe. For a quick test, use dev.ps1.
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

& (Join-Path $PSScriptRoot "build-pjsip.ps1")
if ($LASTEXITCODE) { exit $LASTEXITCODE }

if (-not (Test-Path node_modules)) {
    npm ci
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}

cargo tauri build --no-bundle
if ($LASTEXITCODE) { exit $LASTEXITCODE }
