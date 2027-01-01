<#
.SYNOPSIS
Prepares a level-five Charms save for the Guide 13 Target Practice playtest.

.DESCRIPTION
Grants Target Practice to the disposable Academy character, then casts the
known Devicto cantrip in the practice-ring duel. The fixture keeps Dexterity at
16 so the expected rounded-up bonus is +2. The feature is seeded directly in
the isolated save so this route focuses on the spell-attack calculation.
#>
param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/target-practice-playtest")
)

$ErrorActionPreference = "Stop"
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

# Reuse the established Academy character and grant only the test feature.
& (Join-Path $PSScriptRoot "prepare-keen-mind-hints-playtest.ps1") -Destination $destinationPath
$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$featuresPattern = [regex]::new('(?m)^                features: \[')
if ($featuresPattern.Matches($save).Count -ne 1) {
    throw "The Academy character feature list changed."
}
$save = $featuresPattern.Replace(
    $save,
    ('                features: [' + [Environment]::NewLine + '                    "ww.feature.school.charms.target-practice",'),
    1
)
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))

Write-Host "Prepared the isolated Target Practice fixture at $destinationPath"
Write-Host "At Arrival, take the service stair, then step into the practice ring."
Write-Host "Cast Devicto. Dexterity 16 should add +2 to the spell attack modifier."
