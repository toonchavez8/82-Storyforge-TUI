param(
    [ValidateSet(
        "ChillTouch",
        "Disintegrate",
        "FingerOfDeath",
        "CircleOfDeath",
        "Sunbeam",
        "GreaterInvisibility",
        "BlindnessDeafness",
        "HideousLaughter",
        "PowerWordStun",
        "PowerWordKill",
        "Web",
        "Foresight",
        "MindBlank",
        "DisguiseSelf",
        "CharmPerson",
        "CharmMonster",
        "PhantasmalKiller"
    )]
    [string]$Spell = "FingerOfDeath",
    [ValidateRange(1, 10000)]
    [int]$OpponentHitPoints = 1000,
    [string]$Destination
)

$ErrorActionPreference = "Stop"
$workspace = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$source = Join-Path $workspace "campaigns/srd-2024-wizard"
$fixture = Join-Path $PSScriptRoot "fixtures/srd2024-wizard-sunburst.ron"
$spellId = switch ($Spell) {
    "ChillTouch" { "srd2024.spell.chill-touch" }
    "Disintegrate" { "srd2024.spell.disintegrate" }
    "FingerOfDeath" { "srd2024.spell.finger-of-death" }
    "CircleOfDeath" { "srd2024.spell.circle-of-death" }
    "Sunbeam" { "srd2024.spell.sunbeam" }
    "GreaterInvisibility" { "srd2024.spell.greater-invisibility" }
    "BlindnessDeafness" { "srd2024.spell.blindness-deafness" }
    "HideousLaughter" { "srd2024.spell.hideous-laughter" }
    "PowerWordStun" { "srd2024.spell.power-word-stun" }
    "PowerWordKill" { "srd2024.spell.power-word-kill" }
    "Web" { "srd2024.spell.web" }
    "Foresight" { "srd2024.spell.foresight" }
    "MindBlank" { "srd2024.spell.mind-blank" }
    "DisguiseSelf" { "srd2024.spell.disguise-self" }
    "CharmPerson" { "srd2024.spell.charm-person" }
    "CharmMonster" { "srd2024.spell.charm-monster" }
    "PhantasmalKiller" { "srd2024.spell.phantasmal-killer" }
}
$sourceSpellId = if ($Spell -eq "ChillTouch") {
    "srd2024.spell.fire-bolt"
} else {
    "srd2024.spell.sunburst"
}
$sourceSpellReferences = if ($Spell -eq "ChillTouch") { 2 } else { 4 }
$spellSlug = [regex]::Replace($Spell, "(?<=[a-z0-9])(?=[A-Z])", "-").ToLowerInvariant()
if ([string]::IsNullOrWhiteSpace($Destination)) {
    $Destination = Join-Path $workspace "target/2024-wizard-$spellSlug-playtest"
}
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$fixtureText = [System.IO.File]::ReadAllText($fixture)
$sourceCount = [regex]::Matches($fixtureText, [regex]::Escape($sourceSpellId)).Count
if ($sourceCount -ne $sourceSpellReferences) {
    throw "Expected $sourceSpellReferences references to $sourceSpellId in the Wizard fixture; found $sourceCount."
}
$fixtureText = $fixtureText.Replace($sourceSpellId, $spellId)

$playtestLevel = 15
if ($Spell -in @("Foresight", "PowerWordKill", "MindBlank")) {
    $levelPattern = '(?m)^([ \t]*level:\s*)15,\r?$'
    if ([regex]::Matches($fixtureText, $levelPattern).Count -ne 2) {
        throw "Expected the player and Wizard class level to be 15 before preparing a level-seventeen route."
    }
    $fixtureText = [regex]::Replace($fixtureText, $levelPattern, '${1}17,')
    $experiencePattern = '(?m)^([ \t]*experience:\s*)165000,\r?$'
    if ([regex]::Matches($fixtureText, $experiencePattern).Count -ne 2) {
        throw "Expected player and combat-sheet level-fifteen experience values before preparing a level-seventeen route."
    }
    $fixtureText = [regex]::Replace($fixtureText, $experiencePattern, '${1}225000,')
    $playtestLevel = 17
}

# Restore the level-six and level-seven slots omitted from the older synthetic
# fixture so the cast can use its source-level slot in a real terminal run.
if ($Spell -in @("Disintegrate", "FingerOfDeath", "CircleOfDeath", "Sunbeam", "PowerWordStun", "Foresight", "PowerWordKill", "MindBlank")) {
    $slotMarker = "                        8: (current: 1, maximum: 1),"
    if ([regex]::Matches($fixtureText, [regex]::Escape($slotMarker)).Count -ne 1) {
        throw "The level-fifteen fixture slot map changed; review it before preparing this playtest."
    }
    $slotEntries = @(
        "                        6: (current: 1, maximum: 1),"
        "                        7: (current: 1, maximum: 1),"
        $slotMarker
    )
    if ($Spell -in @("Foresight", "PowerWordKill")) {
        $slotEntries += "                        9: (current: 1, maximum: 1),"
    }
    $slotEntries = $slotEntries -join "`r`n"
    $fixtureText = $fixtureText.Replace($slotMarker, $slotEntries)
}

$hitPointReplacement = '${1}' + $OpponentHitPoints.ToString([System.Globalization.CultureInfo]::InvariantCulture) + ','
$fixtureText = [regex]::Replace($fixtureText, "(?m)^(\s*enemy_hp:\s*)100,\r?`$", $hitPointReplacement)
$fixtureText = [regex]::Replace($fixtureText, "(?m)^(\s*enemy_ac:\s*)11,\r?`$", '${1}0,')
$fixtureText = [regex]::Replace($fixtureText, "(?m)^(\s*enemy_attack_bonus:\s*)2,\r?`$", '${1}-128,')
foreach ($ability in @("constitution", "dexterity")) {
    $pattern = "(?m)^(\s*`"core\.ability\.$ability`":\s*)1,\r?`$"
    $fixtureText = [regex]::Replace($fixtureText, $pattern, '${1}-128,')
}
if ($Spell -in @("HideousLaughter", "CharmPerson", "CharmMonster", "PhantasmalKiller")) {
    $wisdomPattern = '(?m)^(\s*"core\.ability\.wisdom":\s*)0,\r?$'
    if ([regex]::Matches($fixtureText, $wisdomPattern).Count -ne 2) {
        throw "The Practice Echo should have two zero-modifier Wisdom save snapshots. Review the fixture before changing it."
    }
    $fixtureText = [regex]::Replace($fixtureText, $wisdomPattern, '${1}-128,')
}
if ($Spell -eq "Web") {
    $strengthPattern = '(?m)^([ \t]*"core\.ability\.strength":\s*)0,\r?$'
    if ([regex]::Matches($fixtureText, $strengthPattern).Count -ne 1) {
        throw "The Practice Echo should have one zero-modifier Strength check. Review the fixture before changing it."
    }
    $fixtureText = [regex]::Replace($fixtureText, $strengthPattern, '${1}-128,')
}
if ($Spell -eq "ChillTouch") {
    if ([regex]::Matches($fixtureText, "distance_feet: 30").Count -ne 2) {
        throw "The Practice Echo should have two 30-foot fixture snapshots. Review the fixture before changing it."
    }
    $fixtureText = $fixtureText.Replace("distance_feet: 30", "distance_feet: 5")
}

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText($savePath, $fixtureText, [System.Text.UTF8Encoding]::new($false))

Write-Host "Prepared the isolated level-$playtestLevel $Spell playtest at $destinationPath"
