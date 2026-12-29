# Prepare a version locally. Does not commit, tag or push.
# After this script: review the diff, commit, merge to main, then:
#   git tag vX.Y.Z
#   git push origin vX.Y.Z
param(
    [ValidateSet("patch", "minor", "major")]
    [string]$Bump = "patch"
)

$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)
$utf8 = New-Object System.Text.UTF8Encoding $false

$tomlPath = Join-Path (Get-Location) "Cargo.toml"
$toml = [System.IO.File]::ReadAllText($tomlPath)
if ($toml -notmatch '(?m)^version = "(\d+)\.(\d+)\.(\d+)"') {
    throw "Cargo.toml has no plain x.y.z version"
}
$major = [int]$Matches[1]
$minor = [int]$Matches[2]
$patch = [int]$Matches[3]
switch ($Bump) {
    "major" { $major++; $minor = 0; $patch = 0 }
    "minor" { $minor++; $patch = 0 }
    default { $patch++ }
}
$version = "$major.$minor.$patch"

$toml = [regex]::Replace($toml, '(?m)^version = "\d+\.\d+\.\d+"', "version = `"$version`"", 1)
[System.IO.File]::WriteAllText($tomlPath, $toml, $utf8)

$changelog = Join-Path (Get-Location) "CHANGELOG.md"
if (-not (Test-Path $changelog)) {
    throw "CHANGELOG.md is missing"
}
$text = [System.IO.File]::ReadAllText($changelog)
$section = "## $version`r`n`r`n- `r`n`r`n"
if ($text -match '(?m)^## Unreleased\s*') {
    $text = [regex]::Replace($text, '(?m)^## Unreleased\s*', "## Unreleased`r`n`r`n$section", 1)
} else {
    $text = $text.TrimEnd() + "`r`n`r`n" + $section
}
[System.IO.File]::WriteAllText($changelog, $text.TrimEnd() + "`r`n", $utf8)

Write-Host "Prepared $version. Cargo.lock updates on the next cargo build."
Write-Host "Fill in CHANGELOG.md, commit on a branch, merge to main, then:"
Write-Host "  git tag v$version"
Write-Host "  git push origin v$version"
