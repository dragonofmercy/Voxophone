# Clones pjproject at a pinned tag into third_party/pjproject and builds its static libs (Release-Dynamic = /MD, x64).
# Idempotent: does nothing when the libs exist and the stamp file matches $PjTag and config_site.h; a changed tag re-checks out the clone.
$ErrorActionPreference = "Stop"
$PjTag = "2.18"
$root = Split-Path $PSScriptRoot -Parent
$pj = Join-Path $root "third_party\pjproject"
$configSrc = Join-Path $root "src-tauri\pjsip\config_site.h"
$stamp = Join-Path $pj "voxophone.stamp"
$stampValue = "$PjTag $((Get-FileHash $configSrc).Hash)"

$libs = @(Get-ChildItem (Join-Path $pj "*\lib\*-Release-Dynamic.lib") -ErrorAction SilentlyContinue)
if ($libs.Count -gt 0 -and (Test-Path $stamp) -and (Get-Content $stamp -Raw).Trim() -eq $stampValue) {
    Write-Host "PJSIP $PjTag already built"
    exit 0
}

if (-not (Test-Path $pj)) {
    git clone --depth 1 --branch $PjTag https://github.com/pjsip/pjproject.git $pj
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
} elseif (@(git -C $pj tag --points-at HEAD) -notcontains $PjTag) {
    # The pinned tag changed since the last build: move the existing shallow clone to it.
    git -C $pj fetch --depth 1 origin tag $PjTag
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    git -C $pj checkout -q $PjTag
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
Copy-Item $configSrc (Join-Path $pj "pjlib\include\pj\config_site.h") -Force

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$msbuild = & $vswhere -latest -products * -requires Microsoft.Component.MSBuild -find "MSBuild\**\Bin\MSBuild.exe" | Select-Object -First 1
if (-not $msbuild) { throw "MSBuild not found (install VS 2022 Build Tools with the C++ workload)" }
$sdk = (Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\Include" -Directory | Where-Object Name -match '^10\.' | Sort-Object { [version]$_.Name } | Select-Object -Last 1).Name

& $msbuild (Join-Path $pj "pjproject-vs14.sln") /p:Configuration=Release-Dynamic /p:Platform=x64 /p:PlatformToolset=v143 "/p:WindowsTargetPlatformVersion=$sdk" /m /nologo /v:minimal
if ($LASTEXITCODE) { exit $LASTEXITCODE }

[IO.File]::WriteAllText($stamp, $stampValue)
