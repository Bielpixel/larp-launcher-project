param([Parameter(Mandatory=$true)][string]$LarpRoot,
      [ValidateSet('Check','Install','Library')][string]$Mode='Check', [int]$LauncherPid)
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$slug='Bielpixel/larp-launcher-project'
$headers=@{'User-Agent'='Larp-Launcher-Project'}
$owned='^(LarpLauncher\.exe|launcher/(?:update-launcher\.ps1|launcher-channel\.txt|warm-cache\.ps1|generated-compiler\.ps1|launch-series-x\.ps1|update-larp\.ps1)|bin/larp-offline(?:-v[0-9]+\.[0-9]+\.[0-9]+-(?:amd|nvidia))?\.exe)$'

function Get-AppVersion($Path) {
    $v=[Diagnostics.FileVersionInfo]::GetVersionInfo($Path)
    [version]::new($v.FileMajorPart,$v.FileMinorPart,$v.FileBuildPart)
}

function Get-AppRelease($Root) {
    $channel=[IO.File]::ReadAllText("$Root/launcher/launcher-channel.txt").Trim()
    $package=switch ($channel) {
        'main' { 'Larp-Launcher-Project-AMD-NVIDIA.zip' }
        'nvidia-test' { 'Larp-Launcher-Project-AMD-NVIDIA.zip' }
        default { throw 'Canal do launcher desconhecido.' }
    }
    $release=Invoke-RestMethod "https://api.github.com/repos/$slug/releases/latest" -Headers $headers -TimeoutSec 15
    if ($release.draft -or $release.prerelease -or $release.tag_name -cnotmatch '^v(\d+\.\d+(?:\.\d+)?)$') { throw 'Release estável do launcher indisponível.' }
    $v=[version]$Matches[1]
    $version=[version]::new($v.Major,$v.Minor,[Math]::Max(0,$v.Build))
    $asset=@($release.assets | Where-Object { $_.name -ceq $package -and $_.state -eq 'uploaded' })
    $url="https://github.com/$slug/releases/download/$($release.tag_name)/$package"
    if ($asset.Count -ne 1 -or $asset[0].browser_download_url -cne $url -or $asset[0].size -le 0 -or $asset[0].size -gt 512MB -or
        $asset[0].digest -notmatch '^sha256:([a-f0-9]{64})$') { throw 'Pacote do launcher indisponível para este canal.' }
    [pscustomobject]@{Version=$version;Url=$url;Size=$asset[0].size;Digest=$Matches[1];Channel='main';Notes=[string]$release.body}
}

function Assert-PlainPath($Path) {
    $item=Get-Item -LiteralPath $Path -Force -ErrorAction SilentlyContinue
    if ($item -and ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw "Caminho vinculado: $Path" }
}

function Stage-AppFiles($Root,$Work,$Release) {
    $download=Join-Path $Work 'download.zip'
    $ProgressPreference='SilentlyContinue'
    Invoke-WebRequest $Release.Url -Headers $headers -UseBasicParsing -OutFile $download -TimeoutSec 300
    if ((Get-Item $download).Length -ne $Release.Size -or (Get-FileHash $download).Hash -ne $Release.Digest) { throw 'Falha na verificação do ZIP do launcher.' }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip=[IO.Compression.ZipFile]::OpenRead($download)
    $seen=@{}
    $total=0L
    $plan=@()
    try {
        foreach ($entry in $zip.Entries) {
            if (!$entry.FullName.StartsWith('Larp/')) { continue }
            $rel=$entry.FullName.Substring(5)
            if ($rel -cnotmatch $owned) { continue }
            if ($seen.ContainsKey($rel)) { throw 'Entrada duplicada no pacote.' }
            $seen[$rel]=$true
            $total+=$entry.Length
            if ($total -gt 512MB) { throw 'Pacote excede o limite.' }
            $dest=Join-Path $Root $rel
            Assert-PlainPath $dest
            $flat=$rel.Replace('/','_')
            $stage=Join-Path $Work "new-$flat"
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$stage)
            $exists=[IO.File]::Exists($dest)
            if ($exists -and (Get-FileHash $stage).Hash -eq (Get-FileHash $dest).Hash) { continue }
            if ($exists) { [IO.File]::Copy($dest,(Join-Path $Work "old-$flat")) }
            $plan+=[pscustomobject]@{Path=$rel;Existed=$exists}
        }
    } finally { $zip.Dispose() }
    foreach ($required in 'LarpLauncher.exe','launcher/update-launcher.ps1','launcher/launcher-channel.txt','launcher/update-larp.ps1','launcher/warm-cache.ps1','launcher/generated-compiler.ps1','launcher/launch-series-x.ps1') {
        if (!$seen.ContainsKey($required)) { throw "Pacote incompleto: $required" }
    }
    if ((Get-AppVersion "$Work/new-LarpLauncher.exe") -ne $Release.Version -or
        [IO.File]::ReadAllText("$Work/new-launcher_launcher-channel.txt").Trim() -cne $Release.Channel) { throw 'Versão ou canal do pacote divergente.' }
    $plan | Sort-Object { $_.Path -eq 'LarpLauncher.exe' }
}

function Set-AppFiles($Root,$Work,$Plan,[switch]$Restore) {
    foreach ($file in $Plan) {
        if ($file.Path -cnotmatch $owned) { throw 'Arquivo inválido no plano de atualização.' }
        $dest=Join-Path $Root $file.Path
        Assert-PlainPath $dest
        if ($Restore -and !$file.Existed) { [IO.File]::Delete($dest); continue }
        $prefix=if ($Restore) {'old-'} else {'new-'}
        $src=Join-Path $Work ($prefix+$file.Path.Replace('/','_'))
        $tmp=Join-Path $Work 'swap.tmp'
        [IO.File]::Copy($src,$tmp,$true)
        [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($dest))
        if ([IO.File]::Exists($dest)) { [IO.File]::Replace($tmp,$dest,[NullString]::Value) }
        else { [IO.File]::Move($tmp,$dest) }
    }
}

function Clear-AppWork($Work) {
    if (![IO.Directory]::Exists($Work)) { return }
    foreach ($path in [IO.Directory]::GetFiles($Work)) {
        $name=[IO.Path]::GetFileName($path)
        if ($name -in 'download.zip','swap.tmp','pending.tmp' -or $name -cmatch '^(?:old|new)-(?:LarpLauncher\.exe|launcher_[a-z-]+\.(?:txt|ps1)|bin_larp-offline[a-z0-9.-]*\.exe)$') {
            [IO.File]::Delete($path)
        }
    }
    [IO.Directory]::Delete($Work,$false)
}

if ($Mode -eq 'Library') {return}
$root=(Get-Item -LiteralPath $LarpRoot).FullName
$exe=Join-Path $root 'LarpLauncher.exe'
$work=Join-Path $root '.cinema-update'
$journal=Join-Path $work 'pending.json'
$closed=$false
try {
    foreach ($p in $root,"$root/bin","$root/launcher",$work,$exe) { Assert-PlainPath $p }
    $recovery=[IO.File]::Exists($journal)
    if ($recovery -and $Mode -eq 'Check') { 'RECOVER|Atualização interrompida'; exit 0 }
    if ($Mode -eq 'Install') {
        $parent=Get-Process -Id $LauncherPid
        if ($parent.Path -ne $exe) { throw 'Instância de origem inválida.' }
        $lock=[Threading.Mutex]::new($false,'Local\LarpLauncher.Update')
        try { $locked=$lock.WaitOne(0) } catch [Threading.AbandonedMutexException] { $locked=$true }
        if (!$locked) { throw 'Outra operação está em andamento. Tente novamente.' }
    }
    if (!$recovery) {
        [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12
        $release=Get-AppRelease $root
        if ($release.Version -le (Get-AppVersion $exe)) { "CURRENT|$($release.Version)"; exit 0 }
        if ($Mode -eq 'Check') {
            "NOTES|$($release.Version)|$([Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($release.Notes)))"
            "AVAILABLE|$($release.Version)"
            exit 0
        }
        Clear-AppWork $work
        [void][IO.Directory]::CreateDirectory($work)
        $plan=@(Stage-AppFiles $root $work $release)
    } else { $plan=@(Get-Content $journal -Raw | ConvertFrom-Json) }
    'READY|Pacote verificado'; [Console]::Out.Flush()
    if (!$parent.WaitForExit(30000)) { throw 'O launcher não fechou a tempo.' }
    $closed=$true
    if ($recovery) { Set-AppFiles $root $work $plan -Restore }
    else {
        [IO.File]::WriteAllText("$work/pending.tmp",(ConvertTo-Json -InputObject $plan -Compress))
        [IO.File]::Move("$work/pending.tmp",$journal)
        try { Set-AppFiles $root $work $plan }
        catch { Set-AppFiles $root $work $plan -Restore; [IO.File]::Delete($journal); throw }
    }
    [IO.File]::Delete($journal)
    $message=if ($recovery) {'Atualização interrompida recuperada.'} else {"Launcher atualizado para $($release.Version)."}
    [IO.File]::WriteAllText("$root/launcher/self-update-result.txt",$message)
} catch {
    if ($closed) { [IO.File]::WriteAllText("$root/launcher/self-update-result.txt","Falha ao atualizar o launcher: $($_.Exception.Message)") }
    else { "ERROR|$($_.Exception.Message)" }
    exit 1
} finally {
    if ($locked) {
        try { if (![IO.File]::Exists($journal)) { Clear-AppWork $work } }
        finally { $lock.ReleaseMutex(); $lock.Dispose() }
    }
    if ($closed) { Start-Process -FilePath $exe -WorkingDirectory $root -WindowStyle Normal }
}

