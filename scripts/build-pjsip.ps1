# Clones pjproject at a pinned tag into third_party/pjproject and builds its static libs (Release-Dynamic = /MD, x64).
# Idempotent: does nothing when the libs exist and the stamp file matches $PjTag and config_site.h; a changed tag re-checks out the clone.
# -Toolset forces an MSVC platform toolset (e.g. v143); by default the newest one installed with MSBuild is used (v143 = VS 2022, v145 = VS 18).
param([string]$Toolset)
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
$vs = & $vswhere -latest -products * -requires Microsoft.Component.MSBuild -property installationPath | Select-Object -First 1
$msbuild = if ($vs) { Get-ChildItem (Join-Path $vs "MSBuild\*\Bin\MSBuild.exe") | Select-Object -First 1 -ExpandProperty FullName }
if (-not $msbuild) { throw "MSBuild not found (install Visual Studio Build Tools with the C++ workload)" }
if (-not $Toolset) {
    $Toolset = Get-ChildItem (Join-Path $vs "MSBuild\Microsoft\VC\*\Platforms\x64\PlatformToolsets\v*") -Directory | Where-Object Name -match '^v\d+$' | Sort-Object { [int]$_.Name.Substring(1) } | Select-Object -Last 1 -ExpandProperty Name
    if (-not $Toolset) { throw "No MSVC platform toolset found in $vs (install the C++ workload, or pass -Toolset)" }
}
Write-Host "Building PJSIP $PjTag with toolset $Toolset"
$sdk = (Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\Include" -Directory | Where-Object Name -match '^10\.' | Sort-Object { [version]$_.Name } | Select-Object -Last 1).Name

& $msbuild (Join-Path $pj "pjproject-vs14.sln") /p:Configuration=Release-Dynamic /p:Platform=x64 "/p:PlatformToolset=$Toolset" "/p:WindowsTargetPlatformVersion=$sdk" /m /nologo /v:minimal
if ($LASTEXITCODE) { exit $LASTEXITCODE }

[IO.File]::WriteAllText($stamp, $stampValue)
