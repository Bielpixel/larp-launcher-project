param([Parameter(Mandatory = $true)][string]$LarpRoot, [ValidateSet(0,2,4,6,8)][int]$Workers = 0, [switch]$Inspect, [switch]$InstallCompiler)
$ErrorActionPreference = 'Stop'
if ($Inspect -or $InstallCompiler) { [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false) }
$stdout = Join-Path $PSScriptRoot 'offline-cache.log'
$stderr = Join-Path $PSScriptRoot 'offline-cache.err.log'
try {
    if (!$Inspect -and !$InstallCompiler) { [IO.File]::WriteAllText($stdout, [string]::Empty) }
    $bin = Join-Path $LarpRoot 'bin'
    if (-not [IO.File]::Exists((Join-Path $bin 'larp.exe'))) { throw 'O executável oficial bin\larp.exe está ausente.' }
    if ($InstallCompiler) {
        $lock = [Threading.Mutex]::new($false, 'Local\LarpLauncher.Update')
        try { $locked = $lock.WaitOne(0) } catch [Threading.AbandonedMutexException] { $locked = $true }
        if (!$locked) { throw 'Outra operação está em andamento. Tente instalar novamente em instantes.' }
    }
    $officialHash = (Get-FileHash -LiteralPath (Join-Path $bin 'larp.exe') -Algorithm SHA256).Hash
    $runtimeName = switch ($officialHash) {
        '93F99170C67E48DADA1B1025A0C9976BA0FA09DF072A05520721249E5DE261DF' { 'larp-offline.exe' }
        '1E86AF83101442F787865888B61D1760AF4BE6E50C5B5BE5B301976E854A2C21' { 'larp-offline-v1.2.4-amd.exe' }
        '81C91BD9CB52651537B29D1D1E05B83B15B553514357D7AD21EEED4DB2C8F897' { 'larp-offline-v1.2.4-nvidia.exe' }
        '31DC46A7A7C46732B7B8BCA0A7E2EFE91008FC9C763ECA566B15E85564D41E4B' { 'larp-offline-v1.3.0-amd.exe' }
        '486050EC3B81A4688138F298DB549116249FFE67E558EEB55B51638903C4115C' { 'larp-offline-v1.3.0-nvidia.exe' }
        default { $null }
    }
    $generated = !$runtimeName -or !(Test-Path -LiteralPath (Join-Path $bin $runtimeName) -PathType Leaf)
    if ($generated) {
        . (Join-Path $PSScriptRoot 'generated-compiler.ps1')
        $runtimeName = Resolve-GeneratedCompiler $LarpRoot $officialHash -InspectOnly:$Inspect
    }
    if ($Inspect -and !$runtimeName) {
        'AVAILABLE|Preparador não instalado. Há uma versão compatível para baixar.'
        exit 0
    }
    $runtime = Join-Path $bin $runtimeName
    if (!(Test-Path -LiteralPath $runtime -PathType Leaf)) {
        throw 'O compilador offline compatível não foi encontrado na pasta bin.'
    }
    if ($InstallCompiler) {
        "OK|Preparador instalado: bin\$runtimeName"
        exit 0
    }
    $location = Join-Path $LarpRoot 'game-dir.txt'
    $gameDir = if ([IO.File]::Exists($location)) { [IO.File]::ReadAllText($location).Trim() }
    if (-not $gameDir -or -not [IO.File]::Exists((Join-Path $gameDir 'game_scarlett_master.exe'))) {
        throw 'Preparador instalado. Selecione a pasta do jogo em Configurações > Caminhos.'
    }
    if (-not [IO.File]::Exists((Join-Path $bin 'D3D12\D3D12Core.dll'))) { throw 'O DirectX Agility SDK da instalação está incompleto.' }
    $matchManifest = $runtimeName -ne 'larp-offline.exe'
    if ($matchManifest) {
        # Reuse only the configuration portion of the official script, before it opens logs or starts a process.
        $source = [IO.File]::ReadAllText((Join-Path $bin 'launch.ps1'))
        $boundary = [regex]::Match($source, '(?m)^\$logs = Join-Path \$here ''logs''\r?$')
        if (-not $boundary.Success) { throw 'O script oficial mudou e o launcher não pode alinhar a configuração do cache.' }
    }
    if ($Inspect) {
        "OK|Preparador instalado: bin\$runtimeName"
        exit 0
    }
    if ($matchManifest) {
        $binLiteral = "'" + $bin.Replace("'", "''") + "'"
        & ([scriptblock]::Create($source.Substring(0, $boundary.Index).Replace('$PSScriptRoot', $binLiteral)))
    } else {
        Get-ChildItem env:LARP_* | ForEach-Object { Remove-Item "env:$($_.Name)" }
        $env:LARP_CACHE_DIR = Join-Path $LarpRoot 'cache'
        $env:LARP_DATA_DIR = Join-Path $LarpRoot 'data'
        $env:LARP_SHADER_REPLACE = Join-Path $bin 'shader-replace'
    }
    if ($Workers -gt 0) { $env:LARP_PRELOAD_THREADS = [string]$Workers }
    $resolvedTitle = (Get-Item -LiteralPath $gameDir).FullName
    $arguments = 'warm-cache "' + $resolvedTitle.TrimEnd('\') + '\."'
    if ($matchManifest) { $arguments += ' --manifest-for "' + (Join-Path $bin 'larp.exe') + '"' }
    $p = Start-Process -FilePath $runtime -ArgumentList $arguments `
        -WorkingDirectory $LarpRoot -NoNewWindow -Wait -PassThru `
        -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    exit $p.ExitCode
} catch {
    if ($Inspect -or $InstallCompiler) { "ERRO|$($_.Exception.Message)"; exit 1 }
    "ERRO|$($_.Exception.Message)" | Set-Content -LiteralPath $stderr -Encoding UTF8
    exit 1
} finally {
    if ($locked) { $lock.ReleaseMutex() }
    if ($lock) { $lock.Dispose() }
}
