param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2014-great-weapon-fighting-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/srd-2014-wizard")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2014-wizard-ice-storm.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$save = [System.IO.File]::ReadAllText($fixture)
$changes = @(
    @('rng_seed: 42,', 'rng_seed: 43,'),
    @('active_scene: "observatory.scene.circle"', 'active_scene: "observatory.scene.arrival"'),
    @('experience: 165000', 'experience: 300'),
    @('level: 15,', 'level: 1,'),
    @('hp: 60,', 'hp: 6,'),
    @('current: 60,', 'current: 6,'),
    @('maximum: 60,', 'maximum: 6,'),
    @('current: 15,', 'current: 1,'),
    @('maximum: 15,', 'maximum: 1,'),
    @('strength: 10,', 'strength: 13,'),
    @('intelligence: 10,', 'intelligence: 13,'),
    @('"core.ability.strength": 10,', '"core.ability.strength": 13,'),
    @('"core.ability.intelligence": 10,', '"core.ability.intelligence": 13,'),
    @('proficiencies: {', 'proficiencies: { Weapon: ["srd2014.proficiency.martial"],'),
    @('"srd2014.feature.arcane-recovery",', '"srd2014.feature.arcane-recovery", "srd2014.feature.fighter.great-weapon-fighting",'),
    @('unique_items: {},', 'unique_items: {(1): (instance_id: (1), definition_id: "srd2014.item.greatsword", charges: None, quality: Standard, custom_name: None)},'),
    @('next_instance_id: 1,', 'next_instance_id: 2,'),
    @('weapon: None,', 'weapon: Some((1)),')
)
foreach ($change in $changes) {
    if (!$save.Contains($change[0])) { throw "The playtest save structure changed." }
    $save = $save.Replace($change[0], $change[1])
}
foreach ($spell in @('ice-storm', 'fireball', 'lightning-bolt')) {
    $save = [regex]::Replace($save, "(?m)^\s*`"srd2014\.spell\.$spell`",\r?\n", '')
}
$save = $save.Replace('"srd2014.spell.thunderwave",', '"srd2014.spell.thunderwave",' + "`n" + '                        "srd2014.spell.ray-of-sickness",')
$legacySlots = '(?ms)^                    slots: \(\(.*?^                    \)\),'
if ([regex]::Matches($save, $legacySlots).Count -ne 1) { throw "The legacy slot structure changed." }
$save = [regex]::Replace($save, $legacySlots, '                    slots: ((remaining: 2, maximum: 2), (remaining: 0, maximum: 0), (remaining: 0, maximum: 0), (remaining: 0, maximum: 0), (remaining: 0, maximum: 0), (remaining: 0, maximum: 0), (remaining: 0, maximum: 0), (remaining: 0, maximum: 0), (remaining: 0, maximum: 0)),', 1)
$typedSlots = '(?ms)^                    slots: \{.*?^                    \},'
if ([regex]::Matches($save, $typedSlots).Count -ne 1) { throw "The typed slot structure changed." }
$save = [regex]::Replace($save, $typedSlots, '                    slots: {1: (current: 2, maximum: 2)},', 1)
$combatPattern = '(?ms)^            combat: Some\(\(.*?^            \)\),\r?\n(?=            inventory:)'
if ([regex]::Matches($save, $combatPattern).Count -ne 1) {
    throw "The playtest encounter structure changed."
}
$save = [regex]::Replace($save, $combatPattern, "            combat: None,`n", 1)

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath ".storyforge-save.ron"), $save)
Write-Host "Prepared isolated Great Weapon Fighting playtest at $destinationPath"
