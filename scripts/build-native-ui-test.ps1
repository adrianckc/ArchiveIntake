# Optional interactive UI smoke executable, no installation/system settings.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$fx = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
$out = Join-Path $root '.local\NativeUiCheck.exe'
& "$fx\csc.exe" /nologo /target:exe /platform:x64 /codepage:65001 /reference:System.Windows.Forms.dll ("/reference:"+ (Join-Path $fx 'WPF\UIAutomationClient.dll')) ("/reference:"+ (Join-Path $fx 'WPF\UIAutomationTypes.dll')) ("/reference:"+ (Join-Path $fx 'WPF\WindowsBase.dll')) ("/out:"+$out) (Join-Path $root 'tests\NativeUiCheck.cs')
if($LASTEXITCODE){throw 'Native UI test compilation failed'}
Write-Output $out
