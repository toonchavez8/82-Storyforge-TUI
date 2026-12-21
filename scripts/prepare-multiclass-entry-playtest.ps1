param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/multiclass-entry-playtest")
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$source = (Resolve-Path -LiteralPath (Join-Path $root "campaigns/srd-2024-wizard")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2024-wizard-level-two-spells.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

Push-Location $root
try {
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $source) -join "`n"
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the campaign." }
} finally {
    Pop-Location
}
$rulesetVersion = [regex]::Match($doctor, 'ruleset: storyforge\.dnd5e-2024-srd ([^\s]+)').Groups[1].Value
$rulesetFingerprint = [regex]::Match($doctor, 'ruleset fingerprint: ([a-f0-9]{64})').Groups[1].Value
$contentFingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
if (!$rulesetVersion -or !$rulesetFingerprint -or !$contentFingerprint) {
    throw "The campaign fingerprints could not be read."
}

$save = [System.IO.File]::ReadAllText($fixture)
$save = [regex]::Replace($save, '(ruleset_version: )"[^"]+"', ('$1"' + $rulesetVersion + '"'))
$save = [regex]::Replace($save, '(ruleset_fingerprint: )"[a-f0-9]+"', ('$1"' + $rulesetFingerprint + '"'))
$save = [regex]::Replace($save, '(content_fingerprint: )"[a-f0-9]+"', ('$1"' + $contentFingerprint + '"'))

# This isolated fixture starts with a Fighter so Wizard can be entered in play.
$player = @'
            player_character: Some((
                name: "Ada",
                pronouns: "they/them",
                level: 1,
                experience: 900,
                abilities: (strength: 13, dexterity: 10, constitution: 10, intelligence: 13, wisdom: 10, charisma: 10),
                background: "srd2024.option.criminal",
                casting_style: Configured(None),
                study_interest: "core.selection.none",
                affiliation: "srd2024.option.human-medium",
                equipment_package: "core.selection.none",
                wand: "core.selection.none",
                companion: "core.selection.none",
                traits: [],
                skill_proficiencies: [],
                hp: 11,
                spellcasting: (
                    casting_ability: Intelligence,
                    known_cantrips: [],
                    known_spells: [],
                    prepared_spells: [],
                    slots: ((remaining: 0, maximum: 0), (remaining: 0, maximum: 0), (remaining: 0, maximum: 0), (remaining: 0, maximum: 0), (remaining: 0, maximum: 0), (remaining: 0, maximum: 0), (remaining: 0, maximum: 0), (remaining: 0, maximum: 0), (remaining: 0, maximum: 0)),
                ),
            )),
'@
$character = @'
            character: Some((
                ruleset_id: "storyforge.dnd5e-2024-srd",
                ruleset_fingerprint: "RULESET_FINGERPRINT",
                origin: Created,
                identity: (name: "Ada", pronouns: "they/them"),
                experience: 900,
                abilities: {
                    "core.ability.strength": 13,
                    "core.ability.dexterity": 10,
                    "core.ability.constitution": 10,
                    "core.ability.intelligence": 13,
                    "core.ability.wisdom": 10,
                    "core.ability.charisma": 10,
                },
                selections: {},
                classes: [(class_id: "srd2024.class.fighter", level: 1, hit_die: 10)],
                proficiencies: {SavingThrow: ["core.ability.strength", "core.ability.constitution"]},
                features: [],
                resources: {
                    "core.resource.hit_points": (current: 11, maximum: 11),
                    "srd2024.resource.hit-dice": (current: 1, maximum: 1),
                },
                inventory: [],
                spellcasting: (casting_ability: None, known_spells: [], bonus_spells: [], prepared_spells: [], slots: {}, temporary_slots: {}),
                modifiers: {},
                extensions: {},
                provenance: {},
            )),
'@
$character = $character.Replace("RULESET_FINGERPRINT", $rulesetFingerprint)
$playerPattern = '(?ms)            player_character: Some\(\(.*?(?=            character: Some\(\()'
$characterPattern = '(?ms)            character: Some\(\(.*?(?=            rng_seed:)'
if ([regex]::Matches($save, $playerPattern).Count -ne 1 -or [regex]::Matches($save, $characterPattern).Count -ne 1) {
    throw "The playtest fixture structure changed."
}
$save = [regex]::Replace($save, $playerPattern, [System.Text.RegularExpressions.MatchEvaluator]{ param($match) $player + "`n" }, 1)
$save = [regex]::Replace($save, $characterPattern, [System.Text.RegularExpressions.MatchEvaluator]{ param($match) $character + "`n" }, 1)

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath ".storyforge-save.ron"), $save)
Write-Host "Prepared isolated Fighter-to-Wizard playtest at $destinationPath"
