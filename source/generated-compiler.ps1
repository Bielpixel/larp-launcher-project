# Resolve only compilers published for the exact installed runtime.
function Resolve-GeneratedCompiler([string]$Root, [string]$RuntimeHash, [switch]$InspectOnly) {
    $name = 'larp-offline-auto.exe'
    $dest = Join-Path $Root "bin/$name"
    $receiptPath = Join-Path $Root 'launcher/compiler-receipt.txt'
    if ([IO.File]::Exists($dest) -and [IO.File]::Exists($receiptPath)) {
        $receipt = [IO.File]::ReadAllText($receiptPath).Trim().Split(' ')
        if ($receipt.Count -eq 2 -and $receipt[0] -eq $RuntimeHash -and
            $receipt[1] -match '^[a-f0-9]{64}$' -and (Get-FileHash -LiteralPath $dest).Hash -eq $receipt[1]) {
            return $name
        }
    }
    $line = Get-Content -LiteralPath (Join-Path $Root 'BUILD.txt') -TotalCount 1
    if ($line -notmatch '^Larp(?:City)?\s+(v\d+\.\d+\.\d+(?:-(?:amd|nvidia)(?:\.\d+)?)?(?:-rc\.\d+)?)\s+-\s+Windows\s+(AMD|NVIDIA)\b') {
        throw 'Build sem preparador reconhecido. Você pode jogar normalmente.'
    }
    $tag = 'compiler-' + $Matches[2].ToLowerInvariant() + '-' + $Matches[1]
    $slug = 'Bielpixel/larp-launcher-cinema'
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $headers = @{ 'User-Agent' = 'Larp-Launcher' }
    try {
        $release = Invoke-RestMethod "https://api.github.com/repos/$slug/releases/tags/$tag" -Headers $headers -TimeoutSec 8
    } catch {
        if ($_.Exception.Response -and [int]$_.Exception.Response.StatusCode -eq 404) {
            throw 'Preparador ainda não publicado para esta versão. Você pode jogar normalmente.'
        }
        throw 'Consulta de compilador indisponível. Você pode jogar e tentar novamente mais tarde.'
    }
    $assetName = 'larp-offline-' + $RuntimeHash.ToLowerInvariant() + '.exe'
    $asset = @($release.assets | Where-Object { $_.name -ceq $assetName -and $_.state -eq 'uploaded' })
    $url = "https://github.com/$slug/releases/download/$tag/$assetName"
    if ($release.draft -or $release.tag_name -cne $tag -or $asset.Count -ne 1 -or
        $asset[0].browser_download_url -cne $url -or $asset[0].size -le 0 -or $asset[0].size -gt 134217728 -or
        $asset[0].digest -notmatch '^sha256:([a-f0-9]{64})$') {
        throw 'Ainda não há um compilador verificável para a assinatura deste runtime. Você pode jogar normalmente.'
    }
    $digest = $Matches[1]
    if ($InspectOnly) { return $null }
    $tmp = $dest + '.' + [guid]::NewGuid().ToString('N') + '.tmp'
    try {
        $ProgressPreference = 'SilentlyContinue'
        Invoke-WebRequest $url -UseBasicParsing -Headers $headers -OutFile $tmp -TimeoutSec 180
        if ((Get-Item -LiteralPath $tmp).Length -ne $asset[0].size -or (Get-FileHash -LiteralPath $tmp).Hash -ne $digest) {
            throw 'O compilador baixado falhou na verificação de integridade.'
        }
        if ([IO.File]::Exists($dest)) { [IO.File]::Replace($tmp, $dest, [NullString]::Value) }
        else { [IO.File]::Move($tmp, $dest) }
        [IO.File]::WriteAllText($receiptPath, "$RuntimeHash $digest")
    } finally { [IO.File]::Delete($tmp) }
    return $name
}
