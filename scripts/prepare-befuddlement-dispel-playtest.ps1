param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/befuddlement-dispel-playtest")
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$source = (Resolve-Path -LiteralPath (Join-Path $root "campaigns/academy-demo")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/academy-revelio-cipher.ron")).Path
$duelFixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2024-wizard-hold-person.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

function Set-UniquePlaytestText([string]$Text, [string]$Pattern, [string]$Replacement) {
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne 1) {
        throw "The playtest fixture structure changed at $Pattern."
    }
    return $expression.Replace($Text, [System.Text.RegularExpressions.MatchEvaluator]{ param($match) $Replacement }, 1)
}

Push-Location $root
try {
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $source) -join [Environment]::NewLine
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the campaign." }
} finally {
    Pop-Location
}
$campaignVersion = [regex]::Match($doctor, 'campaign: academy-demo ([^\s]+)').Groups[1].Value
$rulesetVersion = [regex]::Match($doctor, 'ruleset: storyforge\.wands-wizards ([^\s]+)').Groups[1].Value
$rulesetFingerprint = [regex]::Match($doctor, 'ruleset fingerprint: ([a-f0-9]{64})').Groups[1].Value
$contentFingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
if (!$campaignVersion -or !$rulesetVersion -or !$rulesetFingerprint -or !$contentFingerprint) {
    throw "The campaign fingerprints could not be read."
}

$save = [System.IO.File]::ReadAllText($fixture)
$save = Set-UniquePlaytestText $save '(?m)^    campaign_version: "[^"]+",' ('    campaign_version: "' + $campaignVersion + '",')
$save = Set-UniquePlaytestText $save '(?m)^    ruleset_version: "[^"]+",' ('    ruleset_version: "' + $rulesetVersion + '",')
$save = [regex]::Replace($save, '(ruleset_fingerprint: )"[a-f0-9]+"', ('$1"' + $rulesetFingerprint + '"'))
$save = Set-UniquePlaytestText $save '(?m)^    content_fingerprint: "[a-f0-9]+",' ('    content_fingerprint: "' + $contentFingerprint + '",')
$save = Set-UniquePlaytestText $save '(?m)^            active_scene: "academy.scene.arrival",' '            active_scene: "academy.scene.duel",'
$save = $save.Replace('casting_style: Willpower,', 'casting_style: Intellect,')
$save = $save.Replace('ww.casting.willpower', 'ww.casting.intellect')
$save = $save.Replace('ww.feature.willpower.spell-deflection', 'ww.feature.ritual-casting')
$save = $save.Replace('ww.feature.willpower', 'ww.feature.intellect')
$save = Set-UniquePlaytestText $save '(?m)^                    casting_ability: Charisma,' '                    casting_ability: Intelligence,'
$save = Set-UniquePlaytestText $save '(?m)^                    casting_ability: Some\("core.ability.charisma"\),' '                    casting_ability: Some("core.ability.intelligence"),'
$save = Set-UniquePlaytestText $save '(?m)^                    "core.casting_ability": Id\("core.ability.charisma"\),' '                    "core.casting_ability": Id("core.ability.intelligence"),'
$spells = [regex]::new('(?m)^([ \t]*)"ww\.spell\.arresto-momentum",')
if ($spells.Matches($save).Count -ne 4) { throw "The spell lists changed." }
$save = $spells.Replace($save, ('${0}' + [Environment]::NewLine + '${1}"ww.spell.finite-incantatem",'))

$duel = [System.IO.File]::ReadAllText($duelFixture)
$combat = [regex]::Match($duel, '(?ms)^            combat: Some\(\(.*?^            \)\),\r?\n(?=            inventory: \()')
if (!$combat.Success) { throw "The duel fixture changed." }
$combatText = $combat.Value.Replace('glass.encounter.practice', 'academy.encounter.dispel-practice')
$combatText = $combatText.Replace('glass.scene.return', 'academy.scene.duel-victory')
$conditions = @'
                conditions: [
                    (
                        target: Player,
                        condition: "ww.condition.befuddlement-draught",
                        source_spell: None,
                        source_spell_level: None,
                        rounds_remaining: 600,
                    ),
                    (
                        target: Enemy,
                        condition: "ww.condition.impedimenta",
                        source_spell: Some("ww.spell.impedimenta"),
                        source_spell_level: Some(3),
                        rounds_remaining: 10,
                    ),
                ],
'@
$combatText = Set-UniquePlaytestText $combatText '(?m)^                conditions: \[\],' $conditions.TrimEnd()
$save = Set-UniquePlaytestText $save '(?m)^            combat: None,' $combatText.TrimEnd()

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath ".storyforge-save.ron"), $save)
Write-Host "Prepared isolated Befuddlement dispel playtest at $destinationPath"
