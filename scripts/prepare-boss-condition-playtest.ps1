param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/boss-condition-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/tactical-demo")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$scene = Get-Content -LiteralPath (Join-Path $source "scenes/courtyard.ron") -Raw
$anchor = 'encounter_id: "tactics.encounter.boss"'
$trigger = "when: HitPointsAtMostPercent(60)"
$effect = "attack_bonus: Some(4), cover: Some(Partial)"
foreach ($text in @($anchor, $trigger, $effect)) {
    if ($scene.IndexOf($text) -lt 0 -or $scene.IndexOf($text) -ne $scene.LastIndexOf($text)) {
        throw "The changing-opponent drill has changed."
    }
}
$start = $scene.IndexOf($anchor)
$scene = $scene.Insert($start + $anchor.Length, ', enemy_saving_throw_modifiers: {"core.ability.constitution": -100}')
$scene = $scene.Replace($trigger, "when: HitPointsAtMostPercent(99)")
$scene = $scene.Replace($effect, "$effect, entry_effect: Some(ApplyCondition(condition: `"srd2014.condition.shield`", rounds: 3))")
$world = Get-Content -LiteralPath (Join-Path $PSScriptRoot "fixtures/boss-cleanse-world.ron") -Raw
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath "scenes/courtyard.ron"),
    $scene,
    [System.Text.UTF8Encoding]::new($false)
)
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath "world.ron"),
    $world,
    [System.Text.UTF8Encoding]::new($false)
)
Write-Host "Prepared isolated boss-condition playtest at $destinationPath"
