param([switch]$NvidiaNormalPriority)
$ErrorActionPreference = 'Stop'
$target = Join-Path (Split-Path -Parent $PSScriptRoot) 'Larp'
$work = Join-Path $env:LOCALAPPDATA ('LarpLauncherBuild-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
$cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
if (-not (Test-Path -LiteralPath $cargo)) { $cargo = 'cargo.exe' }
[IO.Directory]::CreateDirectory((Join-Path $target 'bin')) | Out-Null
foreach ($build in @(
    @{ Tag='v1.2.3-amd.2'; Output='larp-offline.exe' },
    @{ Tag='v1.2.4-amd'; Output='larp-offline-v1.2.4-amd.exe' },
    @{ Tag='v1.2.4-nvidia'; Output='larp-offline-v1.2.4-nvidia.exe' },
    @{ Tag='v1.3.0-amd'; Output='larp-offline-v1.3.0-amd.exe' },
    @{ Tag='v1.3.0-nvidia'; Output='larp-offline-v1.3.0-nvidia.exe' }
)) {
    $repo = Join-Path $work $build.Tag
    Expand-Archive -LiteralPath (Join-Path $PSScriptRoot "$($build.Tag)-upstream.zip") -DestinationPath $repo
    $patch = Join-Path $PSScriptRoot "$($build.Tag)-offline.patch"
    if ($build.Tag -eq 'v1.2.4-nvidia') {
        $repo = Join-Path $repo 'larp-00af3db58c7dd218888584cac1f94c7232286f49'
    }
    if ($NvidiaNormalPriority -and $build.Tag -like '*-nvidia') {
        $patch = Join-Path $PSScriptRoot "$($build.Tag)-offline-normal.patch"
    }
    Push-Location $repo
    try {
        git apply --ignore-space-change $patch
        if ($LASTEXITCODE) { throw "Falha ao aplicar $patch" }
        $env:CARGO_TARGET_DIR = Join-Path $repo 'build'
        & $cargo build --release -p larp --locked
        if ($LASTEXITCODE) { throw "Falha ao compilar $($build.Tag)" }
        Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\larp.exe') -Destination (Join-Path "$target\bin" $build.Output) -Force
    } finally { Pop-Location }
}
& (Join-Path $PSScriptRoot 'build-launcher.ps1') -Output (Join-Path $target 'LarpLauncher.exe')
