param([ValidateSet('Check','Stage','Apply')]$Mode,[string]$Exe,[string]$Current,[int]$ParentId,[ValidateSet('stable','beta')][string]$Channel='stable',[string]$Target='')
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
function Find-LauncherRelease($Stable,$List) {
 if($Stable.tag_name -cnotmatch '^v(\d+\.\d+\.\d+)$' -or $Stable.draft -or $Stable.prerelease){throw 'Versao estavel invalida.'}
 $best=[version]$Matches[1]
 $revision=0
 $winner=$Stable
 foreach($entry in $List){
  if($entry.draft -or !$entry.prerelease -or $entry.tag_name -cnotmatch '^v(\d+\.\d+\.\d+)-beta\.([1-9]\d*)$'){continue}
  $base=[version]$Matches[1]
  $number=[int]$Matches[2]
  if($base -lt $best -or ($base -eq $best -and ($revision -eq 0 -or $number -le $revision))){continue}
  if(!($entry.assets | Where-Object {$_.name -ceq 'LarpBiblioteca.exe' -and $_.state -eq 'uploaded'})){continue}
  $winner=$entry
  $best=$base
  $revision=$number
 }
 return $winner
}
function Test-LauncherUpdate([string]$Installed,[string]$Candidate,[string]$Track){
 if($Installed -notmatch '^(\d+\.\d+\.\d+)(?:-beta\.(\d+))?$'){throw 'Versao local invalida.'}
 $own=[version]$Matches[1]
 $oldBeta=[int]$Matches[2]
 if($Candidate -notmatch '^v(\d+\.\d+\.\d+)(?:-beta\.(\d+))?$'){throw 'Versao remota invalida.'}
 $next=[version]$Matches[1]
 $newBeta=[int]$Matches[2]
 if($Track -eq 'stable'){return !$newBeta -and ($oldBeta -gt 0 -or $next -gt $own)}
 return $next -gt $own -or ($next -eq $own -and $oldBeta -gt 0 -and (!$newBeta -or $newBeta -gt $oldBeta))
}
$headers=@{'User-Agent'='Larp-Studio'}
$stable=Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest" -Headers $headers -TimeoutSec 25
$list=@()
if($Channel -eq 'beta'){
 $list=Invoke-RestMethod "https://api.github.com/repos/$repo/releases?per_page=100" -Headers $headers -TimeoutSec 25
}
$r=Find-LauncherRelease $stable $list
$v=$r.tag_name.Substring(1)
if($Mode -eq 'Check' -and $r.body){"APPNOTES|$($r.tag_name)|$([Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes([string]$r.body)))"}
if(!(Test-LauncherUpdate $Current $r.tag_name $Channel)){"Launcher em dia. Canal $Channel / $($r.tag_name)";exit}
if($Mode -eq 'Stage' -and $Target -cne $v){throw 'A versao mudou. Verifique o launcher novamente.'}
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
