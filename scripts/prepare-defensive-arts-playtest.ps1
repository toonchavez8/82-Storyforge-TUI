param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/defensive-arts-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-keen-mind-hints-playtest.ps1") -Destination $Destination
$savePath = Join-Path ([System.IO.Path]::GetFullPath($Destination)) ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$featurePattern = [regex]::new('(?m)^                features: \[')
if ($featurePattern.Matches($save).Count -ne 1) { throw "The character feature list changed." }
$save = $featurePattern.Replace($save, ('                features: [' + [Environment]::NewLine + '                    "ww.feature.school.jinxes.defensive-arts",'), 1)
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))
Write-Host "Prepared the isolated Defensive Arts playtest at $Destination"
