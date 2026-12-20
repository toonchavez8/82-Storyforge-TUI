param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/dungeon-delver-playtest")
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

$battlefield = @'
battlefield: Some((cover_areas: [], tactics: Some((
    hazards: [(id: "academy.hazard.practice-trap", warning: "A practice trap guards the floor",
        start: 0, end: 5, duration_rounds: 5, save_ability: "core.ability.dexterity", save_dc: 30,
        damage: 8, half_on_save: true, disabled_by: "academy.interaction.trap-switch", is_trap: true)],
    interactables: [(id: "academy.interaction.trap-switch", title: "Disable the practice trap", position: 0, range_feet: 5)],
    objectives: [],
)))),
'@
$scene = $scene.Replace($anchor, "$battlefield`n$anchor")
$scene = $scene.Replace("enemy_attack_bonus: 2", "enemy_attack_bonus: -20")
$scene = $scene.Replace("escape_dc: 13", "escape_dc: 99")
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath "scenes/route-found.ron"),
    $scene,
    [System.Text.UTF8Encoding]::new($false)
)
Write-Host "Prepared isolated Academy playtest at $destinationPath"
