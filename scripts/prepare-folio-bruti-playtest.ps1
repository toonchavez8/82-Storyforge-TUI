<#
.SYNOPSIS
Prepares an isolated Academy route for Folio Bruti check playtesting.

.DESCRIPTION
Adds Intelligence and Wisdom Magical Creatures checks plus a proficient
Investigation comparison. Switches can omit Folio Bruti or the Magical
Creatures proficiency to expose each part of the passive's eligibility rule.
#>
param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/folio-bruti-playtest"),
    [switch]$WithoutFolioBruti,
    [switch]$WithoutMagicalCreaturesProficiency
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

# Reuse the established Academy save and edit only this disposable copy.
& (Join-Path $PSScriptRoot "prepare-keen-mind-hints-playtest.ps1") -Destination $destinationPath

function Replace-ExpectedPlaytestText([string]$Text, [string]$Pattern, [string]$Replacement) {
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne 1) {
        throw "The Folio Bruti playtest structure changed at $Pattern."
    }
    return $expression.Replace($Text, [System.Text.RegularExpressions.MatchEvaluator]{ param($match) $Replacement }, 1)
}

$scenePath = Join-Path $destinationPath "scenes/route-found.ron"
$scene = [System.IO.File]::ReadAllText($scenePath)
$fixturePath = Join-Path $PSScriptRoot "fixtures/folio-bruti-checks.ron"
$fixture = [System.IO.File]::ReadAllText($fixturePath).TrimEnd()
$scene = Replace-ExpectedPlaytestText $scene '(?m)^    choices: \[' ("    choices: [`r`n" + $fixture + "`r`n")
[System.IO.File]::WriteAllText($scenePath, $scene, [System.Text.UTF8Encoding]::new($false))

$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
if (!$WithoutFolioBruti) {
    $featuresPattern = [regex]::new('(?m)^                features: \[')
    if ($featuresPattern.Matches($save).Count -ne 1) {
        throw "The Academy character feature list changed."
    }
    $save = $featuresPattern.Replace(
        $save,
        ('                features: [' + [Environment]::NewLine + '                    "ww.feature.school.magizoology.folio-bruti",'),
        1
    )
}

# Seed only the selected proficiencies; the copied character is not levelled up here.
$skillLines = @('                        "ww.skill.investigation",')
if (!$WithoutMagicalCreaturesProficiency) {
    $skillLines = @('                        "ww.skill.magical_creatures",') + $skillLines
}
$skillText = $skillLines -join [Environment]::NewLine
$skillsPattern = [regex]::new('(?m)^                    Skill: \[')
if ($skillsPattern.Matches($save).Count -ne 1) {
    throw "The Academy character skill proficiency list changed."
}
$save = $skillsPattern.Replace(
    $save,
    ('                    Skill: [' + [Environment]::NewLine + $skillText),
    1
)

# The inserted scene checks change the pack fingerprint; pin the save to this copy.
Push-Location $root
try {
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join [Environment]::NewLine
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the Folio Bruti fixture." }
} finally {
    Pop-Location
}
$fingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
if (!$fingerprint) { throw "The Folio Bruti campaign fingerprint could not be read." }
$save = Replace-ExpectedPlaytestText $save '(?m)^    content_fingerprint: "[a-f0-9]+",' ('    content_fingerprint: "' + $fingerprint + '",')
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))

Write-Host "Prepared the isolated Folio Bruti playtest at $destinationPath"
Write-Host "At Arrival, take the service stair. The three Folio checks appear first in A Narrow Route."
if ($WithoutFolioBruti) {
    Write-Host "Baseline: both listed skills are proficient, but checks do not add an extra Intelligence modifier."
} elseif ($WithoutMagicalCreaturesProficiency) {
    Write-Host "Magical Creatures is untrained; Folio Bruti should not add its extra Intelligence modifier."
} else {
    Write-Host "Folio Bruti adds Intelligence only to proficient Magical Creatures checks; Investigation is a control."
}
