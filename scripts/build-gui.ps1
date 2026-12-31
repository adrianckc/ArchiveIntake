$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$csc = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if (-not (Test-Path -LiteralPath $csc)) { throw 'Requires the 64-bit .NET Framework compiler on Windows.' }
$out = Join-Path $root 'target\release'
New-Item -Force -Type Directory -Path $out | Out-Null
& $csc /nologo /target:winexe /platform:x64 /optimize+ /utf8output /codepage:65001 ("/win32manifest:" + (Join-Path $root 'gui\ArchiveIntake.manifest')) /reference:System.Windows.Forms.dll /reference:System.Drawing.dll /reference:System.Web.Extensions.dll ("/out:" + (Join-Path $out 'ArchiveIntake-Desktop.exe')) (Join-Path $root 'gui\ArchiveIntake.cs')
if ($LASTEXITCODE -ne 0) { throw "GUI compilation failed ($LASTEXITCODE)" }
