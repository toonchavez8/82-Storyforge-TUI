param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/monster-hunting-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-keen-mind-hints-playtest.ps1") -Destination $Destination
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$featurePattern = [regex]::new('(?m)^                features: \[')
if ($featurePattern.Matches($save).Count -ne 1) { throw "The character feature list changed." }
$save = $featurePattern.Replace($save, ('                features: [' + [Environment]::NewLine + '                    "ww.feature.school.magizoology.monster-hunting",'), 1)
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))
Write-Host "Prepared the isolated Monster Hunting playtest at $destinationPath"
