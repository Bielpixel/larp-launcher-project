param([ValidateSet('Check','Stage','Apply')]$Mode,[string]$Exe,[string]$Current,[int]$ParentId)
$ErrorActionPreference='Stop'
$repo='Bielpixel/larp-launcher-project'
$work=Join-Path ([IO.Path]::GetDirectoryName($Exe)) '.studio-update'
$new=Join-Path $work 'new.exe'
$receipt=Join-Path $work 'sha256.txt'
if($Mode -eq 'Apply'){
 $p=Get-Process -Id $ParentId -ErrorAction SilentlyContinue
 if($p -and ($p.Path -ne $Exe -or !$p.WaitForExit(30000))){throw 'Feche o launcher para atualizar.'}
 if((Get-FileHash $new).Hash -ne [IO.File]::ReadAllText($receipt)){throw 'O download mudou.'}
 $old=Join-Path $work 'previous.exe'
 [IO.File]::Replace($new,$Exe,$old)
 try{Start-Process -FilePath $Exe -WorkingDirectory ([IO.Path]::GetDirectoryName($Exe))}catch{[IO.File]::Replace($old,$Exe,$null);throw}
 exit
}
$r=Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest" -Headers @{'User-Agent'='Larp-Studio'} -TimeoutSec 25
if($r.tag_name -notmatch '^v(\d+\.\d+\.\d+)$'){throw 'Tag desconhecida.'}
$v=[version]$Matches[1]
if($Mode -eq 'Check' -and $r.body){"APPNOTES|$($r.tag_name)|$([Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes([string]$r.body)))"}
$own=[version]($Current.Split('-')[0])
if($v -lt $own -or ($v -eq $own -and !$Current.Contains('-'))){"Previa em dia. Release publica: $($r.tag_name)";exit}
$a=@($r.assets | Where-Object {$_.name -ceq 'LarpBiblioteca.exe' -and $_.state -eq 'uploaded'})
if($a.Count -ne 1){'Release sem executavel Rust.';exit}
$url="https://github.com/$repo/releases/download/$($r.tag_name)/LarpBiblioteca.exe"
if($a[0].browser_download_url -cne $url -or $a[0].digest -notmatch '^sha256:([a-f0-9]{64})$' -or $a[0].size -le 0 -or $a[0].size -gt 268435456){throw 'Metadados invalidos.'}
$hash=$Matches[1]
if($Mode -eq 'Check'){"RUSTAVAILABLE|$v";exit}
[void][IO.Directory]::CreateDirectory($work)
$tmp=Join-Path $work ([guid]::NewGuid().ToString()+'.part')
try {
 Invoke-WebRequest $url -UseBasicParsing -OutFile $tmp -TimeoutSec 300
 if((Get-FileHash $tmp).Hash -ne $hash -or (Get-Item $tmp).Length -ne $a[0].size){throw 'Falha na integridade.'}
 [IO.File]::Copy($tmp,$new,$true);[IO.File]::WriteAllText($receipt,$hash)
 'STAGED|Atualizacao pronta para reiniciar.'
}finally{if(Test-Path -LiteralPath $tmp){[IO.File]::Delete($tmp)}}
