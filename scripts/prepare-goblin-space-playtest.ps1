param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/goblin-space-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/academy-demo")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$scene = Get-Content -LiteralPath (Join-Path $source "scenes/route-found.ron") -Raw
$anchor = 'encounter_id: "academy.encounter.rain-wraith",'
$opponent = 'opponent: Some((kind: Undead, distance_feet: 30, visible: true, magical_resistance: false, size: Some(Medium), on_ground: Some(true))),'
$movement = 'retreat_limit_feet: 120, enemy_speed_feet: 30, enemy_attack_range_feet: 30, player_basic_range_feet: 60'
if ($scene.IndexOf($anchor) -lt 0 -or $scene.IndexOf($anchor) -ne $scene.LastIndexOf($anchor)) {
    throw "The Academy practice encounter could not be identified uniquely."
}
$start = $scene.IndexOf($anchor)
$end = $scene.IndexOf("encounter_id:", $start + $anchor.Length)
if ($end -lt 0) { $end = $scene.Length }
$encounter = $scene.Substring($start, $end - $start)
foreach ($text in @($opponent, $movement)) {
    if ($encounter.IndexOf($text) -lt 0 -or $encounter.IndexOf($text) -ne $encounter.LastIndexOf($text)) {
        throw "The Academy practice encounter setup has changed."
    }
}
$encounter = $encounter.Replace($anchor, "battlefield: Some((cover_areas: [])),`n$anchor")
$encounter = $encounter.Replace($opponent, $opponent.Replace("distance_feet: 30", "distance_feet: 10"))
$encounter = $encounter.Replace($movement, $movement.Replace("enemy_speed_feet: 30", "enemy_speed_feet: 0"))
$scene = $scene.Substring(0, $start) + $encounter + $scene.Substring($end)
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath "scenes/route-found.ron"),
    $scene,
    [System.Text.UTF8Encoding]::new($false)
)
Write-Host "Prepared isolated Academy playtest at $destinationPath"
