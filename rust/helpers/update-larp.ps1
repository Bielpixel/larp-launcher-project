param(
    [Parameter(Mandatory = $true)][string]$LarpRoot,
    [ValidateSet('Check','Notify','Install','Recover','Library')][string]$Mode = 'Check',
    [string]$Version = ''
)
$ErrorActionPreference = 'Stop'
$headers = @{ 'User-Agent' = 'Larp-Launcher'; 'Accept' = 'application/vnd.github+json' }
$releasesUrl = 'https://api.github.com/repos/larpcity/larp/releases?per_page=100'
$versionPattern = '^v(?<base>[0-9]+\.[0-9]+(?:\.[0-9]+)?)(?:-(?<flavor>amd|nvidia)(?:\.(?<revision>[0-9]+))?)?(?:-rc\.(?<rc>[0-9]+))?$'

function Test-GitHubRateLimit($Response) {
    if (!$Response) { return $false }
    return [int]$Response.StatusCode -eq 429 -or
        ([int]$Response.StatusCode -eq 403 -and
            ($Response.Headers['X-RateLimit-Remaining'] -eq '0' -or $Response.Headers['Retry-After']))
}

function Get-Version([string]$Tag) {
    if ($Tag -notmatch $versionPattern) { return $null }
    $revision = 0
    if ($Matches.revision) { $revision = [int]$Matches.revision }
    $base = [version]$Matches.base
    [version]::new($base.Major, $base.Minor, [Math]::Max(0, $base.Build), $revision)
}

function Get-Build([string]$Path) {
    $contents = Get-Content -LiteralPath $Path -Raw
    if ($contents -notmatch '(?i)^\s*(?:LARP(?:City)?\s+)?(v\S+)\s') {
        throw 'O BUILD.txt não contém uma versão reconhecida.'
    }
    $tag = $Matches[1]
    if ($tag -notmatch $versionPattern) { throw 'O BUILD.txt não contém uma versão reconhecida.' }
    $channel = if ($tag -match '-amd' -or $contents -match '(?im)^Branch:\s*amd-test\s*$|^[^\r\n]*Windows[^\r\n]*AMD') { 'amd' } else { 'nvidia' }
    $hash = if ($contents -match '(?im)^larp\.exe SHA-256:\s*([a-f0-9]{64})\s*$') { $Matches[1] }
    $platform = if ($contents -match '(?i)^\s*(?:Larp(?:City)?\s+)?v[^\s]+\s+-\s+Windows\s+(AMD|NVIDIA)\b') { $Matches[1].ToLowerInvariant() }
    [pscustomobject]@{ Tag = $tag; Channel = $channel; Hash = $hash; Platform = $platform }
}

function Assert-BuildMatch($Build, [string]$Tag, [string]$Channel) {
    # Shared stable releases can put the GPU suffix only in the asset name.
    $shared = $Build.Tag -match '^v\d+\.\d+(?:\.\d+)?$' -and
        $Tag -eq "$($Build.Tag)-$Channel" -and $Build.Platform -eq $Channel
    if ($Build.Channel -ne $Channel -or ($Build.Platform -and $Build.Platform -ne $Channel) -or
        ($Build.Tag -ne $Tag -and !$shared)) {
        throw "Pacote incompatível. Esperado $Tag ($Channel), encontrado $($Build.Tag) ($($Build.Channel))."
    }
}

function Get-Gpu([string]$InstalledChannel) {
    $detected = @(Get-CimInstance Win32_VideoController | ForEach-Object {
        $channel = switch -Regex ($_.PNPDeviceID) {
            '(?i)^PCI\\VEN_1002&' { 'amd'; break }
            '(?i)^PCI\\VEN_10DE&' { 'nvidia'; break }
        }
        if ($channel) { [pscustomobject]@{ Name = $_.Name; Channel = $channel } }
    })
    if (-not $detected.Count) { throw 'Nenhuma GPU AMD Radeon ou NVIDIA reconhecida. A atualização automática está indisponível.' }
    $current = @($detected | Where-Object Channel -eq $InstalledChannel)
    if ($current.Count) { return $current[0] }
    $channels = @($detected.Channel | Select-Object -Unique)
    if ($channels.Count -ne 1) { throw 'Foram detectadas GPUs AMD e NVIDIA. Não foi possível determinar o canal da instalação.' }
    $detected[0]
}

function Find-Update($Releases, [string]$Channel, [int]$Limit = 1, [string]$PackageType = 'UPDATE') {
    $platform = if ($Channel -eq 'amd') { 'windows-amd' } else { 'windows(?:-nvidia)?' }
    $candidates = foreach ($release in $Releases) {
        if ($release.draft) { continue }
        $tag = [string]$release.tag_name
        $version = Get-Version $tag
        if ($null -eq $version) { continue }
        # A shared release can contain a channel-specific build tag in its ZIP name.
        $buildTags = @($tag)
        if ($Channel -eq 'amd' -and $tag -match '^v\d+\.\d+(?:\.\d+)?(?:-rc\.\d+)?$') {
            $buildTags += ($tag -replace '^(v\d+\.\d+(?:\.\d+)?)', '$1-amd')
        }
        $tagAlternatives = ($buildTags | ForEach-Object { [regex]::Escape($_) }) -join '|'
        $assetPattern = '^larp-(?<buildTag>' + $tagAlternatives + ')-' + $platform + '-' + $PackageType + '\.zip$'
        foreach ($asset in $release.assets) {
            if ($asset.name -cmatch $assetPattern -and $asset.state -eq 'uploaded') {
                $buildTag = $Matches.buildTag
                $rc = if ($buildTag -match '-rc\.(\d+)$') { [int]$Matches[1] } else { 0 }
                [pscustomobject]@{ Version = $version; Tag = $buildTag; Candidate = [bool]($rc -gt 0); Rc = $rc; Asset = $asset; Release = $release }
            }
        }
    }
    $candidates | Sort-Object -Property @{Expression="Version";Descending=$true}, @{Expression="Candidate";Descending=$false}, @{Expression="Rc";Descending=$true}, @{Expression={$_.Release.published_at};Descending=$true} | Select-Object -First $Limit
}

function Assert-PackagePath([string]$Relative) {
    if ($Relative -notmatch '^(BUILD\.txt|README\.txt|LICENSE\.txt|configure\.cmd|series-[sx]\.cmd|controls\.example\.ini|user\.example\.(?:ps1|env)|FRAME-GENERATION\.md|options\.ini|update-from-old-folder\.cmd|2b-Optional-Defender-Exclusion-RunAsAdmin\.bat|bin/([a-zA-Z0-9_-]+\.(exe|dll|ps1)|(?:D3D12|dlss|fsr|shader-replace)/[a-zA-Z0-9_./-]+))$' -or
        ($Relative -split '/') -match '^\.{1,2}$' -or
        $Relative -match '(?:\.|/)$|/\.|//') {
        throw "Arquivo fora do modelo de atualização: $Relative"
    }
}

function Assert-NormalPath([string]$Root, [string]$Relative) {
    $path = $Root
    foreach ($component in ($Relative -split '/')) {
        $path = Join-Path $path $component
        $item = Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
        if ($item -and ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "O caminho da atualização contém um vínculo: $path"
        }
    }
}

function Expand-Update([string]$Archive, [string]$Stage, [string]$Tag, [string]$Channel, [bool]$Full = $false) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    $zip = [IO.Compression.ZipFile]::OpenRead($Archive)
    try {
        $bytes = 0L
        foreach ($entry in $zip.Entries) {
            $name = $entry.FullName
            if ($name -eq 'INSTALL-UPDATE.txt' -or $name -eq 'Larp/') { continue }
            if (-not $name.StartsWith('Larp/', [StringComparison]::Ordinal)) { throw "Entrada inesperada no ZIP: $name" }
            if ($name.EndsWith('/')) { continue }
            $relative = $name.Substring(5)
            Assert-PackagePath $relative
            if (!$Full -and $relative -in 'options.ini','update-from-old-folder.cmd','bin/update-from-old-folder.ps1') {
                throw "Arquivo exclusivo do pacote FULL: $relative"
            }
            if (-not $seen.Add($relative)) { throw "Arquivo duplicado no ZIP: $relative" }
            $bytes += $entry.Length
            if ($bytes -gt 1073741824 -or $seen.Count -gt 4000) { throw 'O pacote excede o limite de uma atualização.' }
            $path = Join-Path $Stage $relative
            [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($path)) | Out-Null
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $path, $false)
        }
    } finally { $zip.Dispose() }
    foreach ($required in 'BUILD.txt','bin/larp.exe','bin/launch.ps1','series-s.cmd','series-x.cmd') {
        if (-not $seen.Contains($required)) { throw "Falta $required no pacote de atualização." }
    }
    if ($Full -and !$seen.Contains('bin/D3D12/D3D12Core.dll')) { throw 'O pacote FULL não inclui o DirectX Agility SDK.' }
    $build = Get-Build (Join-Path $Stage 'BUILD.txt')
    Assert-BuildMatch $build $Tag $Channel
    if (-not $build.Hash -or (Get-FileHash -LiteralPath (Join-Path $Stage 'bin/larp.exe') -Algorithm SHA256).Hash -ne $build.Hash) {
        throw 'A integridade do larp.exe não pôde ser confirmada.'
    }
    @($seen | Where-Object { $_ -ne 'BUILD.txt' } | Sort-Object) + 'BUILD.txt'
}

function Set-UpdateFile([string]$Source, [string]$Destination) {
    if ([IO.File]::Exists($Destination)) {
        [IO.File]::Replace($Source, $Destination, [NullString]::Value)
    } else {
        [IO.File]::Move($Source, $Destination)
    }
}

function Restore-Update([string]$Root, [string]$Transaction) {
    $journal = Join-Path $Transaction 'journal.json'
    if (-not [IO.File]::Exists($journal)) { return }
    $plan = @(Get-Content -LiteralPath $journal -Raw | ConvertFrom-Json)
    foreach ($file in $plan) {
        Assert-PackagePath $file.Path
        Assert-NormalPath $Root $file.Path
        $destination = Join-Path $Root $file.Path
        if ($file.Existed) {
            $backup = Join-Path (Join-Path $Transaction 'backup') $file.Path
            $restore = Join-Path $Transaction 'restore.tmp'
            [IO.File]::Copy($backup, $restore, $true)
            Set-UpdateFile $restore $destination
        } elseif ([IO.File]::Exists($destination)) {
            [IO.File]::Delete($destination)
        }
    }
    [IO.File]::Delete($journal)
}

function Clear-Transaction([string]$Root, [string]$Transaction) {
    $expected = Join-Path $Root '.larp-update'
    if ([IO.Path]::GetFullPath($Transaction) -cne [IO.Path]::GetFullPath($expected)) { throw 'Pasta de trabalho inesperada.' }
    Assert-NormalPath $Root '.larp-update'
    if ([IO.Directory]::Exists($Transaction)) { [IO.Directory]::Delete($Transaction, $true) }
}

function Assert-LarpClosed {
    if (Get-Process -Name 'larp','larp-offline','larp-offline-v1.2.4-amd','larp-offline-v1.2.4-nvidia','larp-offline-v1.3.0-amd','larp-offline-v1.3.0-nvidia','larp-offline-auto' -ErrorAction SilentlyContinue) {
        throw 'Feche o jogo e aguarde a preparação do cache antes de atualizar.'
    }
}

function Install-Update([string]$Root, [string]$Transaction, [string]$Archive, [string]$Tag, [string]$Channel, [bool]$Full = $false) {
    $stage = Join-Path $Transaction 'stage'
    [IO.Directory]::CreateDirectory($stage) | Out-Null
    $paths = @(Expand-Update $Archive $stage $Tag $Channel $Full)
    Assert-LarpClosed
    $plan = foreach ($relative in $paths) {
        Assert-NormalPath $Root $relative
        $destination = Join-Path $Root $relative
        if ([IO.Directory]::Exists($destination)) { throw "Uma pasta ocupa o lugar do arquivo $relative." }
        $exists = [IO.File]::Exists($destination)
        if ($Full -and $exists) {
            if ($relative -eq "options.ini") { continue }
            throw "A instalação FULL encontrou um arquivo existente: $relative"
        }
        if ($exists) {
            $backup = Join-Path (Join-Path $Transaction 'backup') $relative
            [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($backup)) | Out-Null
            [IO.File]::Copy($destination, $backup)
        }
        [pscustomobject]@{ Path = $relative; Existed = $exists }
    }
    $journal = Join-Path $Transaction 'journal.json'
    $pending = Join-Path $Transaction 'journal.tmp'
    [IO.File]::WriteAllText($pending, (ConvertTo-Json -InputObject @($plan) -Compress))
    [IO.File]::Move($pending, $journal)
    try {
        foreach ($file in $plan) {
            $destination = Join-Path $Root $file.Path
            [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($destination)) | Out-Null
            Set-UpdateFile (Join-Path $stage $file.Path) $destination
        }
        [IO.File]::Delete($journal)
    } catch {
        $errorRecord = $_
        Restore-Update $Root $Transaction
        throw $errorRecord
    }
}

if ($Mode -eq 'Library') { return }
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$root = (Get-Item -LiteralPath $LarpRoot).FullName
$transaction = Join-Path $root '.larp-update'
$lock = [Threading.Mutex]::new($false, 'Local\LarpLauncher.Update')
$locked = $false
try {
    try { $locked = $lock.WaitOne(0) } catch [Threading.AbandonedMutexException] { $locked = $true }
    if (-not $locked) { throw 'Já existe uma consulta ou atualização do Larp em andamento.' }
    Assert-NormalPath $root '.larp-update'
    if ([IO.File]::Exists((Join-Path $transaction 'journal.json'))) {
        if ($Mode -eq 'Notify') {
            'STATE|recovery'
            'OK|Uma atualização foi interrompida. Recupere a instalação antes de jogar.'
            exit 0
        }
        Assert-LarpClosed
        'Restaurando a instalação após uma atualização interrompida…'
        Restore-Update $root $transaction
    }
    if ($Mode -eq 'Recover') {
        'STATE|recovered'
        'OK|A instalação está pronta para uma nova consulta.'
        exit 0
    }

    $buildPath = Join-Path $root 'BUILD.txt'
    $runtimePath = Join-Path $root 'bin/larp.exe'
    $installed = $null
    $packageType = 'UPDATE'
    if ([IO.File]::Exists($buildPath) -and [IO.File]::Exists($runtimePath)) {
        $installed = Get-Build $buildPath
    } else {
        if ([IO.File]::Exists($buildPath) -or [IO.File]::Exists($runtimePath) -or
            [IO.File]::Exists((Join-Path $root 'series-s.cmd'))) {
            throw 'Instalação incompleta. Para instalar o FULL, extraia o launcher em uma pasta nova.'
        }
        $packageType = 'FULL'
    }
    $gpu = Get-Gpu $installed.Channel
    "GPU: $($gpu.Name) · Canal: $($gpu.Channel.ToUpperInvariant()) · Instalada: $($installed.Tag)"
    "DEVICE|$($gpu.Channel.ToUpperInvariant())|$($gpu.Name)"
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $limited = $false
    try { $releases = Invoke-RestMethod -Uri $releasesUrl -Headers $headers -TimeoutSec 20 } catch {
        $limited = Test-GitHubRateLimit $_.Exception.Response
        $releases = @()
    }
    if (@($releases).Count -le 1) {
        # GitHub can return an empty release list even when individual tags are available.
        $index = Invoke-WebRequest -UseBasicParsing -Uri 'https://raw.githubusercontent.com/Bielpixel/larp-launcher-project/main/port-releases.json' -Headers $headers -TimeoutSec 20
        $catalogReleases = ConvertFrom-Json ([Text.Encoding]::UTF8.GetString($index.RawContentStream.ToArray()))
        $direct = @($releases | Where-Object { $_.tag_name })
        $releases = $direct + @($catalogReleases | Where-Object { $_.tag_name -notin $direct.tag_name })
        if (!$limited) { try {
            $latest = Invoke-RestMethod -Uri 'https://api.github.com/repos/larpcity/larp/releases/latest' -Headers $headers -TimeoutSec 10
            $releases = @($latest) + @($releases | Where-Object tag_name -ne $latest.tag_name)
        } catch { $limited = Test-GitHubRateLimit $_.Exception.Response } }
    }
    $catalog = @(Find-Update $releases $gpu.Channel 100 $packageType)
    foreach ($item in $catalog) {
        $body = [string]$item.Release.body
        if ($body.Length -gt 24000) { $body = $body.Substring(0,24000) }
        $encoded = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($body))
        "RELEASE|$($item.Tag)|$encoded|$($item.Release.tag_name)|$([int]$item.Release.prerelease)"
    }
    if ($installed) {
        $installedVersion = Get-Version $installed.Tag
        $preview = $catalog | Where-Object { $_.Candidate -and $_.Version -gt $installedVersion } | Select-Object -First 1
        if ($preview) { "PREVIEW|$($preview.Tag)" }
    }
    $update = if ($Version) { $catalog | Where-Object Tag -ceq $Version | Select-Object -First 1 }
              else { $catalog | Where-Object { !$_.Candidate -and !$_.Release.prerelease } | Select-Object -First 1 }
    if (-not $update) { throw "Pacote $packageType incompatível ou indisponível para esta versão e GPU." }
    $stage = if ($update.Release.prerelease) { 'Pré-release' } else { 'Estável' }
    $date = ([datetimeoffset]$update.Release.published_at).ToString('yyyy-MM-dd')
    $impact = if ([string]$update.Release.body -match '(?i)shader cache impact:\s*FULL\b') { 'full' } else { 'unknown' }
    "PACKAGE|$($update.Tag)|$($update.Asset.size)|$date|$stage|$impact"
    if ($installed -and !$Version -and $installed.Channel -eq $gpu.Channel -and ((Get-Version $installed.Tag) -gt $update.Version -or ((Get-Version $installed.Tag) -eq $update.Version -and $installed.Tag -notmatch "-rc\."))) {
        "STATE|current|$($installed.Tag)"
        "OK|$($installed.Tag) já é a versão adequada mais recente para $($gpu.Name)."
        exit 0
    }
    if ($Mode -ne 'Install') {
        "STATE|available|$($update.Tag)"
        "OK|$($update.Tag) disponível para $($gpu.Name) no pacote $packageType."
        exit 0
    }

    if (!$limited) {
        try {
            $official = Invoke-RestMethod -Uri ("https://api.github.com/repos/larpcity/larp/releases/tags/" + $update.Release.tag_name) -Headers $headers -TimeoutSec 30
        } catch {
            if (!(Test-GitHubRateLimit $_.Exception.Response)) { throw }
            $limited = $true
        }
        if (!$limited) {
            $selectedTag = $update.Tag
            $update = Find-Update @($official) $gpu.Channel 100 $packageType | Where-Object Tag -ceq $selectedTag | Select-Object -First 1
            if (!$update) { throw 'O pacote selecionado deixou de estar disponível no repositório oficial.' }
        }
    }
    if ($limited) { 'Limite de consultas do GitHub atingido. Usando os dados do catálogo para verificar o download oficial.' }
    Assert-LarpClosed
    if ($update.Asset.digest -notmatch '^sha256:([0-9a-fA-F]{64})$') { throw 'O GitHub não publicou o SHA-256 para este pacote.' }
    $expectedHash = $Matches[1]
    $url = "https://github.com/larpcity/larp/releases/download/$($update.Release.tag_name)/$($update.Asset.name)"
    if ($url -cne $update.Asset.browser_download_url -or $update.Asset.size -le 0 -or $update.Asset.size -gt 536870912) {
        throw 'Os metadados do pacote oficial são inválidos.'
    }
    Clear-Transaction $root $transaction
    [IO.Directory]::CreateDirectory($transaction) | Out-Null
    $archive = Join-Path $transaction 'update.zip'
    "Baixando $($update.Tag) para $($gpu.Name)…"
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -Uri $url -Headers @{ 'User-Agent' = 'Larp-Launcher' } -UseBasicParsing -OutFile $archive -TimeoutSec 7200
    if ((Get-Item -LiteralPath $archive).Length -ne $update.Asset.size -or
        (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $expectedHash) {
        throw 'O download não corresponde ao tamanho e ao SHA-256 informados pelo GitHub.'
    }
    "Instalando $($update.Tag)…"
    if ($packageType -eq 'FULL') {
        Assert-NormalPath $root 'launcher/initial-cache.pending'
        [IO.Directory]::CreateDirectory((Join-Path $root 'launcher')) | Out-Null
    }
    Install-Update $root $transaction $archive $update.Tag $gpu.Channel ($packageType -eq "FULL")
    if ($packageType -eq 'FULL') {
        [IO.File]::WriteAllText((Join-Path $root 'launcher/initial-cache.pending'), $update.Tag)
    }
    Clear-Transaction $root $transaction
    "STATE|current|$($update.Tag)"
    "OK|Instalado $($update.Tag) no canal $($gpu.Channel.ToUpperInvariant())."
} catch {
    "ERROR|$($_.Exception.Message)"
    exit 1
} finally {
    if ($locked) { $lock.ReleaseMutex() }
    $lock.Dispose()
}
