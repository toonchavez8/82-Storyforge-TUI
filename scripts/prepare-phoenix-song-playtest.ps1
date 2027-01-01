<#
.SYNOPSIS
Prepares an isolated Academy route for Phoenix Song check playtesting.

.DESCRIPTION
Adds tagged Charisma (Persuasion) scene checks for pain, composure, and an
untagged comparison. The optional baseline omits Phoenix Song so the same
checks show the feature's proficiency and Advantage changes independently.
#>
param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/phoenix-song-playtest"),
    [switch]$WithoutPhoenixSong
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
        throw "The Phoenix Song playtest structure changed at $Pattern."
    }
    return $expression.Replace($Text, [System.Text.RegularExpressions.MatchEvaluator]{ param($match) $Replacement }, 1)
}

$scenePath = Join-Path $destinationPath "scenes/route-found.ron"
$scene = [System.IO.File]::ReadAllText($scenePath)
$fixturePath = Join-Path $PSScriptRoot "fixtures/phoenix-song-checks.ron"
$fixture = [System.IO.File]::ReadAllText($fixturePath).TrimEnd()
$scene = Replace-ExpectedPlaytestText $scene '(?m)^    choices: \[' ("    choices: [`r`n" + $fixture + "`r`n")
[System.IO.File]::WriteAllText($scenePath, $scene, [System.Text.UTF8Encoding]::new($false))

$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
if (!$WithoutPhoenixSong) {
    # The fixture bypasses level-up, so seed the feature's proficiency result too.
    $featuresPattern = [regex]::new('(?m)^                features: \[')
    if ($featuresPattern.Matches($save).Count -ne 1) {
        throw "The Academy character feature list changed."
    }
    $save = $featuresPattern.Replace(
        $save,
        ('                features: [' + [Environment]::NewLine + '                    "ww.feature.school.healing.phoenix-song",'),
        1
    )
    $skillsPattern = [regex]::new('(?m)^                    Skill: \[')
    if ($skillsPattern.Matches($save).Count -ne 1) {
        throw "The Academy character skill proficiency list changed."
    }
    $save = $skillsPattern.Replace(
        $save,
        ('                    Skill: [' + [Environment]::NewLine + '                        "ww.skill.persuasion",'),
        1
    )
}

# The inserted scene checks change the pack fingerprint; pin the save to this copy.
Push-Location $root
try {
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join [Environment]::NewLine
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the Phoenix Song fixture." }
} finally {
    Pop-Location
}
$fingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
if (!$fingerprint) { throw "The Phoenix Song campaign fingerprint could not be read." }
$save = Replace-ExpectedPlaytestText $save '(?m)^    content_fingerprint: "[a-f0-9]+",' ('    content_fingerprint: "' + $fingerprint + '",')
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))

Write-Host "Prepared the isolated Phoenix Song playtest at $destinationPath"
Write-Host "At Arrival, take the service stair. The four Phoenix checks appear first in A Narrow Route."
if ($WithoutPhoenixSong) {
    Write-Host "Baseline: Persuasion is untrained; tagged checks add no Advantage and authored Disadvantage remains."
} else {
    Write-Host "With Phoenix Song: the two tagged checks should use Advantage; the disadvantaged tagged check should cancel to normal."
    Write-Host "The untagged Persuasion check should remain normal while retaining feature-granted proficiency."
}
