# Quick test: debug build (no installer), run in place of the Voxophone already open, whose call in progress is cut.
# Same accounts and settings. The logs show here; Ctrl+C or Quit in the tray stops it.
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

& (Join-Path $PSScriptRoot "build-pjsip.ps1")
if ($LASTEXITCODE) { exit $LASTEXITCODE }

if (-not (Test-Path node_modules)) {
    npm ci
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}

# An installed or release copy is closed only once the build worked; a debug copy still running would lock the exe.
Get-Process voxophone -ErrorAction SilentlyContinue | Where-Object Path -Like "*\target\debug\*" | Stop-Process -Force -PassThru | Wait-Process
cargo tauri build --debug --no-bundle
if ($LASTEXITCODE) { exit $LASTEXITCODE }

# Only one instance can run.
Get-Process voxophone -ErrorAction SilentlyContinue | Stop-Process -Force -PassThru | Wait-Process
& .\src-tauri\target\debug\voxophone.exe
