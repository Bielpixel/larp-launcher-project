param([string]$LarpRoot,[int]$Workers=0,[ValidateSet('S','X')]$Profile='S')
$ErrorActionPreference='Stop'
$folder=Join-Path $LarpRoot 'cache/pipelines'
$settings=Join-Path $LarpRoot 'data/7952987A/settings.ini'
if(Test-Path -LiteralPath $settings){
 $line=Get-Content -LiteralPath $settings | Where-Object {$_ -match '^\s*pipeline_cache_dir\s*='} | Select -Last 1
 if($line){$value=($line.Split('=',2)[1] -split '[;#]')[0].Trim();if([IO.Path]::IsPathRooted($value)){$folder=$value}}
}
function Has-Catalog {foreach($file in 'created-pipelines.bin','created-shaders.bin'){if(!(Test-Path -LiteralPath "$folder/$file" -PathType Leaf) -or (Get-Item -LiteralPath "$folder/$file").Length -le 64){return $false}};return $true}
$ps=Join-Path $PSHOME powershell.exe
$warm=Join-Path $LarpRoot launcher/warm-cache.ps1
& $ps -NoProfile -ExecutionPolicy Bypass -File $warm -LarpRoot $LarpRoot -InstallCompiler
if($LASTEXITCODE){exit $LASTEXITCODE}
& $ps -NoProfile -ExecutionPolicy Bypass -File $warm -LarpRoot $LarpRoot -Inspect
if($LASTEXITCODE){exit $LASTEXITCODE}
if(!(Has-Catalog)){
 'Registrando o primeiro catalogo em uma sessao curta do jogo...'
 $exe=(Get-Item -LiteralPath "$LarpRoot/bin/larp.exe").FullName
 if(Get-Process larp -ErrorAction SilentlyContinue){throw 'Feche o jogo antes da preparacao.'}
 $args_=if($Profile -eq 'X'){@('-File',('"'+$LarpRoot+'/launcher/launch-series-x.ps1"'),'-LarpRoot',('"'+$LarpRoot+'"'))}else{@('-File',('"'+$LarpRoot+'/bin/launch.ps1"'),'-SeriesS')}
 $session=Start-Process $ps -ArgumentList (@('-NoProfile','-ExecutionPolicy','Bypass')+$args_) -WorkingDirectory $LarpRoot -WindowStyle Hidden -PassThru
 try{
  $clock=[Diagnostics.Stopwatch]::StartNew();$seen=$null
  while(!$session.HasExited -and $clock.Elapsed.TotalSeconds -lt 120){
   $game=Get-Process larp -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe -and $_.StartTime -ge $session.StartTime -and $_.MainWindowHandle } | Select -First 1
   if($game){if($null -eq $seen){$seen=$clock.Elapsed.TotalSeconds};if($clock.Elapsed.TotalSeconds-$seen -ge 10 -and (Has-Catalog)){[void]$game.CloseMainWindow();[void]$session.WaitForExit(5000);break}}
   Start-Sleep -Milliseconds 400
  }
 }finally{if(!$session.HasExited){& taskkill.exe /PID $session.Id /T /F | Out-Null}}
 if(!(Has-Catalog)){throw 'O jogo ainda nao gravou o catalogo. Entre na campanha e tente novamente.'}
}
'Compilando shaders e pipelines...'
& $ps -NoProfile -ExecutionPolicy Bypass -File $warm -LarpRoot $LarpRoot -Workers $Workers
if($LASTEXITCODE){exit $LASTEXITCODE}
$line=Get-Content -LiteralPath "$LarpRoot/launcher/offline-cache.log" -Tail 50|Where-Object {$_ -match '^offline-done\s+[1-9][0-9]*\s'}
if(!$line){throw 'O preparador terminou sem confirmar pipelines processados.'}
$marker=Join-Path $LarpRoot launcher/initial-cache.pending
if(Test-Path -LiteralPath $marker){[IO.File]::Delete($marker)}
$line
