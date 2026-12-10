# Clones pjproject at a pinned tag into third_party/pjproject and builds its static libs (Release-Dynamic = /MD, x64).
# Also fetches RNNoise (pinned tag + trained model) into third_party/rnnoise; src-tauri/build.rs compiles it.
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

$RnTag = "v0.2"
$RnCommit = "904a876dce1f9ab8860c0a5000ed151f9f6eef58"
$RnModel = "0b50c45"
$RnModelSha256 = "4AC81C5C0884EC4BD5907026AAAE16209B7B76CD9D7F71AF582094A2F98F4B43"
$rn = Join-Path $root "third_party\rnnoise"

# RNNoise runs on every call, before the PJSIP early exit below.
if (-not (Test-Path $rn)) {
    git clone --depth 1 --branch $RnTag https://github.com/xiph/rnnoise.git $rn
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
} elseif (@(git -C $rn tag --points-at HEAD) -notcontains $RnTag) {
    git -C $rn fetch --depth 1 origin tag $RnTag
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    git -C $rn checkout -q $RnTag
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
if ((git -C $rn rev-parse HEAD) -ne $RnCommit) { throw "RNNoise $RnTag is not at the pinned commit $RnCommit" }
$modelStamp = Join-Path $rn "rnnoise-model.stamp"
$modelOk = (Test-Path $modelStamp) -and (Test-Path (Join-Path $rn "src\rnnoise_data.c")) -and (Get-Content $modelStamp -Raw).Trim() -eq $RnModel
if (-not $modelOk) {
    $tgz = Join-Path $rn "rnnoise_data-$RnModel.tar.gz"
    Invoke-WebRequest "https://media.xiph.org/rnnoise/models/rnnoise_data-$RnModel.tar.gz" -OutFile $tgz
    if ((Get-FileHash $tgz -Algorithm SHA256).Hash -ne $RnModelSha256) {
        Remove-Item $tgz
        throw "RNNoise model checksum mismatch"
    }
    Remove-Item (Join-Path $rn "src\rnnoise_data.*") -ErrorAction SilentlyContinue
    tar -xf $tgz -C $rn
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    Remove-Item $tgz
    [IO.File]::WriteAllText($modelStamp, $RnModel)
}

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
