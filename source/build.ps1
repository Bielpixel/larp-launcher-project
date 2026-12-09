$ErrorActionPreference = 'Stop'
$target = Join-Path (Split-Path -Parent $PSScriptRoot) 'Larp'
$work = Join-Path $env:LOCALAPPDATA ('LarpLauncherBuild-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
$cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
if (-not (Test-Path -LiteralPath $cargo)) { $cargo = 'cargo.exe' }
foreach ($build in @(
    @{ Tag='v1.2.3-amd.2'; Output='larp-offline.exe' },
    @{ Tag='v1.2.4-amd'; Output='larp-offline-v1.2.4-amd.exe' }
)) {
    $repo = Join-Path $work $build.Tag
    Expand-Archive -LiteralPath (Join-Path $PSScriptRoot "$($build.Tag)-upstream.zip") -DestinationPath $repo
    $patch = Join-Path $PSScriptRoot "$($build.Tag)-offline.patch"
    Push-Location $repo
    try {
        git apply $patch
        if ($LASTEXITCODE) { throw "Falha ao aplicar $patch" }
        $env:CARGO_TARGET_DIR = Join-Path $repo 'build'
        & $cargo build --release -p larp --locked
        if ($LASTEXITCODE) { throw "Falha ao compilar $($build.Tag)" }
        Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\larp.exe') -Destination (Join-Path "$target\bin" $build.Output) -Force
    } finally { Pop-Location }
}
& (Join-Path $PSScriptRoot 'build-launcher.ps1') -Output (Join-Path $target 'LarpLauncher.exe')
