# Build the portable EXE and, when NSIS is available, the Setup package.
param(
    [string]$Version = "",
    [string]$OutDir = ""
)

$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)

if (-not $Version) {
    $Version = (Select-String -Path Cargo.toml -Pattern '^version = "([^"]+)"').Matches[0].Groups[1].Value
}
if (-not $OutDir) {
    $OutDir = Join-Path (Get-Location) "dist"
} elseif (-not [IO.Path]::IsPathRooted($OutDir)) {
    $OutDir = Join-Path (Get-Location) $OutDir
}
$OutDir = [IO.Path]::GetFullPath($OutDir)

$exe = Join-Path (Get-Location) "target\release\arvix.exe"
if (-not (Test-Path $exe)) {
    throw "Build target\release\arvix.exe first"
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$portable = Join-Path $OutDir "Arvix_${Version}_x64.exe"
Copy-Item $exe $portable -Force

$makensis = @(
    "${env:ProgramFiles(x86)}\NSIS\makensis.exe",
    "$env:ProgramFiles\NSIS\makensis.exe"
) | Where-Object { Test-Path $_ } | Select-Object -First 1

$setup = Join-Path $OutDir "Arvix_${Version}_x64-setup.exe"
if ($makensis) {
    $nsi = Join-Path (Get-Location) "packaging\windows\arvix.nsi"
    $icon = Join-Path (Get-Location) "assets\icon.ico"
    & $makensis "/DVERSION=$Version" "/DEXE=$exe" "/DOUTDIR=$OutDir" "/DICON=$icon" $nsi
    if ($LASTEXITCODE -ne 0) {
        throw "makensis failed"
    }
} else {
    Write-Host "NSIS is not installed; skipped Setup."
}

$lines = @()
foreach ($file in @($portable, $setup)) {
    if (Test-Path $file) {
        $hash = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
        $lines += "$hash  $([IO.Path]::GetFileName($file))"
    }
}
$lines | Set-Content (Join-Path $OutDir "SHA256SUMS.txt") -Encoding ascii
Write-Host "Packaged $Version into $OutDir"
