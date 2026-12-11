param(
    [string]$Output = (Join-Path $PSScriptRoot 'LarpLauncher.exe')
)
$ErrorActionPreference = 'Stop'
$compiler = Join-Path $env:windir 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$sources = 'Launcher.cs','SavePanel.cs','AppUpdater.cs','Reading.cs','ConfigEditor.cs','SystemPanel.cs','ShellView.cs','ReleasePanel.cs','Diagnostics.cs','Cinema.cs','GameSession.cs','ChoiceField.cs','ScrollFrame.cs' |
    ForEach-Object { Join-Path $PSScriptRoot $_ }
& $compiler /nologo /target:winexe /platform:x64 /codepage:65001 "/out:$Output" "/win32icon:$PSScriptRoot\launcher.ico" "/resource:$PSScriptRoot\island-dreams.zip,Larp.IslandDreams" "/resource:$PSScriptRoot\..\CHANGELOG.md,Larp.ChangeLog" "/resource:$PSScriptRoot\coast.jpg,Larp.Coast.jpg" "/resource:$PSScriptRoot\RuntimeOptions.tsv,Larp.RuntimeOptions.tsv" /reference:System.Windows.Forms.dll /reference:System.Drawing.dll /reference:System.Management.dll /reference:System.IO.Compression.dll $sources
if ($LASTEXITCODE) { throw 'Falha na compilação do launcher.' }
