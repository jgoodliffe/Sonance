<#
.SYNOPSIS
  Signs files with a PFX code-signing certificate using signtool (used by the release workflow).
  -Pfx is the certificate as base64 text.
#>
param([Parameter(Mandatory)] [string] $Pfx, [Parameter(Mandatory)] [string] $Password, [Parameter(Mandatory)] [string[]] $Files)
$ErrorActionPreference = 'Stop'
$signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" | Sort-Object FullName -Descending | Select-Object -First 1
if (-not $signtool) { throw 'signtool.exe not found (install the Windows SDK).' }
$path = Join-Path $env:RUNNER_TEMP 'sign.pfx'
[IO.File]::WriteAllBytes($path, [Convert]::FromBase64String($Pfx))
try {
    & $signtool.FullName sign /f $path /p $Password /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /d Sonance /du https://github.com/jgoodliffe/Sonance @Files
    if ($LASTEXITCODE) { throw "signtool failed ($LASTEXITCODE)" }
} finally { Remove-Item $path -Force }
