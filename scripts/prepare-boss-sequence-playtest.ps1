param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/boss-sequence-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/tactical-demo")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}
$scene = [System.IO.File]::ReadAllText((Join-Path $source "scenes/courtyard.ron"))
$anchor = 'encounter_id: "tactics.encounter.boss"'
$trigger = "when: HitPointsAtMostPercent(60)"
$effect = "attack_bonus: Some(4), cover: Some(Partial)"
foreach ($text in @($anchor, $trigger, $effect)) {
    if ([regex]::Matches($scene, [regex]::Escape($text)).Count -ne 1) {
        throw "The changing-opponent drill has changed."
    }
}
$scene = $scene.Insert($scene.IndexOf($anchor) + $anchor.Length, ', enemy_saving_throw_modifiers: {"core.ability.constitution": -100}')
$scene = $scene.Replace($trigger, "when: HitPointsAtMostPercent(99)")
$entry = ', entry_effect: Some(Sequence([ClearCondition("srd2014.condition.poisoned"), RestoreHitPoints(3), ApplyCondition(condition: "srd2014.condition.shield", rounds: 3)]))'
$scene = $scene.Replace($effect, $effect + $entry)
$world = [System.IO.File]::ReadAllText((Join-Path $PSScriptRoot "fixtures/boss-cleanse-world.ron"))
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
$encoding = [System.Text.UTF8Encoding]::new($false)
[System.IO.File]::WriteAllText((Join-Path $destinationPath "scenes/courtyard.ron"), $scene, $encoding)
[System.IO.File]::WriteAllText((Join-Path $destinationPath "world.ron"), $world, $encoding)
Write-Host "Prepared isolated boss-sequence playtest at $destinationPath"
