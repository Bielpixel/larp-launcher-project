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
    if ($line -notmatch '^Larp(?:City)?\s+(v\d+\.\d+(?:\.\d+)?(?:-(?:amd|nvidia)(?:\.\d+)?)?(?:-rc\.\d+)?)\s+-\s+Windows\s+(AMD|NVIDIA)\b') {
        throw 'Build sem preparador reconhecido. Você pode jogar normalmente.'
    }
    $tag = 'compiler-' + $Matches[2].ToLowerInvariant() + '-' + $Matches[1]
    $slug = 'Bielpixel/larp-launcher-project'
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $headers = @{ 'User-Agent' = 'Larp-Launcher' }
    $assetName = 'larp-offline-' + $RuntimeHash.ToLowerInvariant() + '.exe'
    $url = "https://github.com/$slug/releases/download/$tag/$assetName"
    $release = $null
    try {
        $release = Invoke-RestMethod "https://api.github.com/repos/$slug/releases/tags/$tag" -Headers $headers -TimeoutSec 8
    } catch {
        $response = $_.Exception.Response
        if ($response -and [int]$response.StatusCode -eq 404) {
            throw 'Preparador ainda não publicado para esta versão. Você pode jogar normalmente.'
        }
        if (!$response -or !([int]$response.StatusCode -eq 429 -or
            ([int]$response.StatusCode -eq 403 -and ($response.Headers['X-RateLimit-Remaining'] -eq '0' -or $response.Headers['Retry-After'])))) {
            throw 'Consulta de compilador indisponível. Você pode jogar e tentar novamente mais tarde.'
        }
        # Each new compiler release includes its checksum beside the executable.
        $proof = Invoke-WebRequest "$url.sha256" -Headers $headers -UseBasicParsing -TimeoutSec 15
        $digest = [Text.Encoding]::ASCII.GetString($proof.RawContentStream.ToArray()).Trim()
        if ($digest -cnotmatch '^[a-f0-9]{64}$') { throw 'SHA-256 do preparador inválido.' }
        $head = Invoke-WebRequest $url -Method Head -Headers $headers -UseBasicParsing -TimeoutSec 15
        $size = [long]$head.Headers['Content-Length']
    }
    if ($release) {
        $asset = @($release.assets | Where-Object { $_.name -ceq $assetName -and $_.state -eq 'uploaded' })
        if ($release.draft -or $release.tag_name -cne $tag -or $asset.Count -ne 1 -or
            $asset[0].browser_download_url -cne $url -or $asset[0].digest -notmatch '^sha256:([a-f0-9]{64})$') {
            throw 'Ainda não há um compilador verificável para a assinatura deste runtime. Você pode jogar normalmente.'
        }
        $digest = $Matches[1]
        $size = $asset[0].size
    }
    if ($size -le 0 -or $size -gt 134217728) { throw 'Tamanho do preparador inválido.' }
    if ($InspectOnly) { return $null }
    $tmp = $dest + '.' + [guid]::NewGuid().ToString('N') + '.tmp'
    try {
        $ProgressPreference = 'SilentlyContinue'
        Invoke-WebRequest $url -UseBasicParsing -Headers $headers -OutFile $tmp -TimeoutSec 180
        if ((Get-Item -LiteralPath $tmp).Length -ne $size -or (Get-FileHash -LiteralPath $tmp).Hash -ne $digest) {
            throw 'O compilador baixado falhou na verificação de integridade.'
        }
        if ([IO.File]::Exists($dest)) { [IO.File]::Replace($tmp, $dest, [NullString]::Value) }
        else { [IO.File]::Move($tmp, $dest) }
        [IO.File]::WriteAllText($receiptPath, "$RuntimeHash $digest")
    } finally { [IO.File]::Delete($tmp) }
    return $name
}
