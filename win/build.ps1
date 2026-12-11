<#
.SYNOPSIS
  Builds Sonance for Windows: the Rust engine (sonance_core.dll) and the WinUI 3 app.

.EXAMPLE
  .\win\build.ps1                    # x64, output in dist\win-x64\Sonance
  .\win\build.ps1 -Arch arm64
  .\win\build.ps1 -Installer         # also build dist\Sonance-<version>-win-x64-setup.exe (needs Inno Setup 6)
  .\win\build.ps1 -Run               # build and start the app
#>
param(
    [ValidateSet('x64', 'arm64')] [string] $Arch = 'x64',
    [switch] $Installer,
    [switch] $Run
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$target = if ($Arch -eq 'x64') { 'x86_64-pc-windows-msvc' } else { 'aarch64-pc-windows-msvc' }
$platform = if ($Arch -eq 'x64') { 'x64' } else { 'ARM64' }

function Check($what) { if ($LASTEXITCODE -ne 0) { throw "$what failed (exit $LASTEXITCODE)" } }

Write-Host "==> Rust core ($target)"
rustup target add $target | Out-Null
Push-Location "$root\core"
cargo build --release --target $target; Check 'cargo build'
Pop-Location
$native = "$PSScriptRoot\Sonance\native\$platform"
New-Item -ItemType Directory -Force $native | Out-Null
Copy-Item "$root\core\target\$target\release\sonance_core.dll" $native -Force

Write-Host "==> WinUI app (win-$Arch)"
$out = "$root\dist\win-$Arch\Sonance"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
dotnet publish "$PSScriptRoot\Sonance\Sonance.csproj" -c Release -r "win-$Arch" -p:Platform=$platform -o $out --nologo; Check 'dotnet publish'
if (-not (Test-Path "$out\Sonance.pri")) { throw "Sonance.pri is missing from $out; XAML resources would not load." }
Write-Host "Built $out\Sonance.exe"

if ($Installer) {
    $version = ([xml](Get-Content "$PSScriptRoot\Sonance\Sonance.csproj")).Project.PropertyGroup.Version | Where-Object { $_ } | Select-Object -First 1
    $iscc = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe", "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe") |
        Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $iscc) { throw 'Inno Setup 6 not found. Install it (winget install JRSoftware.InnoSetup) or omit -Installer.' }
    & $iscc /Qp "/DAppVersion=$version" "/DArch=$Arch" "/DSourceDir=$out" "/DOutputDir=$root\dist" "$PSScriptRoot\installer\Sonance.iss"; Check 'ISCC'
    Write-Host "Built $root\dist\Sonance-$version-win-$Arch-setup.exe"
}

if ($Run) { & "$out\Sonance.exe" }
