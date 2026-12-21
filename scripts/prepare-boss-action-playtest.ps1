param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/boss-action-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/tactical-demo")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}
$scene = Get-Content -LiteralPath (Join-Path $source "scenes/courtyard.ron") -Raw
$pattern = '\(id: "tactics\.boss\.shelter", title: "Sheltered", when: HitPointsAtMostPercent\(60\),\s+attack_bonus: Some\(4\), cover: Some\(Partial\)\)'
$matches = [regex]::Matches($scene, $pattern)
$boss = 'boss: Some((phases: ['
$encounter = 'encounter_id: "tactics.encounter.boss"'
if ($matches.Count -ne 1) { throw "The changing-opponent drill has changed." }
foreach ($anchor in @($boss, $encounter)) {
    if ($scene.IndexOf($anchor) -lt 0 -or $scene.IndexOf($anchor) -ne $scene.LastIndexOf($anchor)) {
        throw "The changing-opponent drill has changed."
    }
}
$phases = (Get-Content -LiteralPath (Join-Path $PSScriptRoot "fixtures/boss-action-phases.ron") -Raw).Trim()
$scene = $scene.Replace($matches[0].Value, $phases)
$scene = $scene.Replace($boss, "ai: Some((personality: Strategic)), $boss")
$spell = 'enemy_spell_action: Some((spell: "srd2014.spell.fire-bolt", cast_level: 0, caster_level: 1, save_dc: 12, spell_attack_bonus: Some(3), directly_targeted: [Player]))'
$scene = $scene.Replace($encounter, "$encounter, $spell")
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath "scenes/courtyard.ron"), $scene, [System.Text.UTF8Encoding]::new($false))
Write-Host "Prepared isolated boss-action playtest at $destinationPath"
