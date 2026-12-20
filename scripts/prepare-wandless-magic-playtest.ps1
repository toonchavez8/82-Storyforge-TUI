param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/wandless-magic-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/academy-demo")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$scene = Get-Content -LiteralPath (Join-Path $source "scenes/route-found.ron") -Raw
$anchor = 'encounter_id: "academy.encounter.rain-wraith",'
if ($scene.IndexOf($anchor) -lt 0 -or $scene.IndexOf($anchor) -ne $scene.LastIndexOf($anchor)) {
    throw "The Academy practice encounter could not be identified uniquely."
}
$start = $scene.IndexOf($anchor)
$end = $scene.IndexOf("encounter_id:", $start + $anchor.Length)
if ($end -lt 0) { $end = $scene.Length }
$encounter = $scene.Substring($start, $end - $start)
if ($encounter.IndexOf("enemy_attack_bonus: 2") -lt 0) {
    throw "The Academy practice opponent setup has changed."
}
$encounter = $encounter.Replace("enemy_attack_bonus: 2", "enemy_attack_bonus: -20")
$scene = $scene.Substring(0, $start) + $encounter + $scene.Substring($end)
$battlefield = @'
battlefield: Some((cover_areas: [], tactics: Some((
    hazards: [(id: "academy.hazard.wand-ward", warning: "A ward prevents wand use",
        start: -120, end: 120, duration_rounds: 20, save_ability: "core.ability.dexterity", save_dc: 30,
        damage: 0, half_on_save: false, disabled_by: "academy.interaction.wand-ward-switch",
        magical_condition: Some((condition: "ww.condition.wand-unavailable", rounds: 120)))],
    interactables: [(id: "academy.interaction.wand-ward-switch", title: "Disable the wand ward", position: 0, range_feet: 5)],
    objectives: [],
)))),
'@
$scene = $scene.Replace($anchor, "$battlefield`n$anchor")
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath "scenes/route-found.ron"),
    $scene,
    [System.Text.UTF8Encoding]::new($false)
)
Write-Host "Prepared isolated Academy playtest at $destinationPath"
