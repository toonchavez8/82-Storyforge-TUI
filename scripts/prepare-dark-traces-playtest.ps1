<#
.SYNOPSIS
Prepares an isolated Academy route for the Dark Traces playtest.

.DESCRIPTION
Adds tagged Investigation, Insight, and Perception checks plus wrong-skill
and wrong-tag controls. The optional baseline omits Dark Traces so the same
checks show whether the feature changes their roll mode.
#>
param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/dark-traces-playtest"),
    [switch]$WithoutDarkTraces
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
        throw "The Dark Traces playtest structure changed at $Pattern."
    }
    return $expression.Replace($Text, [System.Text.RegularExpressions.MatchEvaluator]{ param($match) $Replacement }, 1)
}

$scenePath = Join-Path $destinationPath "scenes/route-found.ron"
$scene = [System.IO.File]::ReadAllText($scenePath)
$fixturePath = Join-Path $PSScriptRoot "fixtures/dark-traces-checks.ron"
$fixture = [System.IO.File]::ReadAllText($fixturePath).TrimEnd()
$scene = Replace-ExpectedPlaytestText $scene '(?m)^    choices: \[' ("    choices: [`r`n" + $fixture + "`r`n")
[System.IO.File]::WriteAllText($scenePath, $scene, [System.Text.UTF8Encoding]::new($false))

$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
if (!$WithoutDarkTraces) {
    # The fixture bypasses level-up, so seed the selected feature directly.
    $featuresPattern = [regex]::new('(?m)^                features: \[')
    if ($featuresPattern.Matches($save).Count -ne 1) {
        throw "The Academy character feature list changed."
    }
    $save = $featuresPattern.Replace(
        $save,
        ('                features: [' + [Environment]::NewLine + '                    "ww.feature.school.jinxes.dark-traces",'),
        1
    )
}

# The inserted scene checks change the pack fingerprint; pin the save to this copy.
Push-Location $root
try {
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join [Environment]::NewLine
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the Dark Traces fixture." }
} finally {
    Pop-Location
}
$fingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
if (!$fingerprint) { throw "The Dark Traces campaign fingerprint could not be read." }
$save = Replace-ExpectedPlaytestText $save '(?m)^    content_fingerprint: "[a-f0-9]+",' ('    content_fingerprint: "' + $fingerprint + '",')
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))

Write-Host "Prepared the isolated Dark Traces playtest at $destinationPath"
Write-Host "At Arrival, take the service stair. The five Dark Traces checks appear first in A Narrow Route."
if ($WithoutDarkTraces) {
    Write-Host "Baseline: all five checks should retain their authored Normal roll mode."
} else {
    Write-Host "The three matching skill/tag checks should use Advantage; wrong-skill and wrong-tag controls should remain Normal."
}
