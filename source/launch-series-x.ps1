param([Parameter(Mandatory = $true)][string]$LarpRoot, [switch]$Intro)
$ErrorActionPreference = 'Stop'
$bin = Join-Path $LarpRoot 'bin'
$script = Join-Path $bin 'launch.ps1'
$source = [IO.File]::ReadAllText($script)
$series = [regex]::new('(?m)^([ \t]*if \(\$SeriesS\) \{ \$args_ \+= @\(''--console'', ''series-s''\) \})[ \t]*\r?$')
if ($series.Matches($source).Count -ne 1) {
    throw 'O script oficial mudou. Use series-x.cmd até o launcher receber suporte a esta versão.'
}
$source = $series.Replace($source, '$1 else { $$args_ += @(''--console'', ''series-x'') }', 1)
$binLiteral = "'" + $bin.Replace("'", "''") + "'"
& ([scriptblock]::Create($source.Replace('$PSScriptRoot', $binLiteral))) -Intro:$Intro
exit $LASTEXITCODE
