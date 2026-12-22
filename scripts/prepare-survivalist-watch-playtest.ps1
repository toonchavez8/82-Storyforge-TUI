param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/survivalist-watch-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-keen-mind-hints-playtest.ps1") -Destination $Destination
$savePath = Join-Path ([System.IO.Path]::GetFullPath($Destination)) ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$features = [regex]::new('(?m)^                features: \[')
if ($features.Matches($save).Count -ne 1) { throw "The playtest save structure changed." }
$save = $features.Replace($save, ('                features: [' + [Environment]::NewLine + '                    "ww.feature.school.magizoology.survivalist",'), 1)
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))
Write-Host "Prepared the isolated Survivalist watch playtest at $Destination"
