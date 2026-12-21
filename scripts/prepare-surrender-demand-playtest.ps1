param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/surrender-demand-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/tactical-demo")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}
$scene = [System.IO.File]::ReadAllText((Join-Path $source "scenes/courtyard.ron"))
$anchor = '                counters: [(id: "tactics.counter.focus"'
if ([regex]::Matches($scene, [regex]::Escape($anchor)).Count -ne 1) {
    throw "The courtyard counter drill has changed."
}
$goal = [System.IO.File]::ReadAllText((Join-Path $PSScriptRoot "fixtures/tactical-force-surrender-goal.ron"))
$scene = $scene.Replace($anchor, $goal + $anchor)
$scene = $scene.Replace("Practice preparing a counter.", "Practice a surrender demand.")
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath "scenes/courtyard.ron"), $scene, [System.Text.UTF8Encoding]::new($false)
)
Write-Host "Prepared isolated surrender demand playtest at $destinationPath"
