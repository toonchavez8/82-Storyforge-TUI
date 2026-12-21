param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/reach-zone-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/tactical-demo")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$scene = [System.IO.File]::ReadAllText((Join-Path $source "scenes/courtyard.ron"))
$anchor = 'hazards: [], interactables: [], objectives: [(id: "tactics.objective.survive"'
foreach ($text in @($anchor, "SurviveRounds(2)", "Practice holding the courtyard for two rounds.")) {
    if ([regex]::Matches($scene, [regex]::Escape($text)).Count -ne 1) {
        throw "The courtyard holding drill has changed."
    }
}
$scene = $scene.Replace($anchor, ('zones: [(id: "tactics.zone.shelter", title: "Courtyard shelter", start: -30, end: -25)], ' + $anchor))
$scene = $scene.Replace('SurviveRounds(2)', 'ReachZone("tactics.zone.shelter")')
$scene = $scene.Replace('Practice holding the courtyard for two rounds.', 'Practice reaching the shelter.')
$scene = $scene.Replace('Hold for two rounds', 'Reach the shelter')
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath "scenes/courtyard.ron"), $scene, [System.Text.UTF8Encoding]::new($false)
)
Write-Host "Prepared isolated named-zone objective playtest at $destinationPath"
