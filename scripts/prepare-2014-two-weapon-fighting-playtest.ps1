param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2014-two-weapon-fighting-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-2014-offhand-playtest.ps1") -Destination $Destination
$savePath = Join-Path ([System.IO.Path]::GetFullPath($Destination)) ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
if (!$save.Contains('rng_seed: 42,')) {
    throw "The playtest save seed changed."
}
[System.IO.File]::WriteAllText($savePath, $save.Replace('rng_seed: 42,', 'rng_seed: 43,'))
Write-Host "Prepared the Two-Weapon Fighting playtest at $Destination"
