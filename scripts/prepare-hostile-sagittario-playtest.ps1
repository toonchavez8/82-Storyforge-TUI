param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/hostile-sagittario-playtest")
)

# Builds a disposable Academy save for checking the authored hostile spell path.
$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)

# Reuse its current level-17 save setup; only its encounter action is replaced here.
& (Join-Path $PSScriptRoot "prepare-protego-totalum-playtest.ps1") -Destination $destinationPath 6>$null

$scenePath = Join-Path $destinationPath "scenes/route-found.ron"
$scene = [System.IO.File]::ReadAllText($scenePath)
$practicePattern = '(?s)(id: "practice-ring".*?)(\r?\n[ \t]*enemy_damage:)'
$practiceRegex = [regex]::new($practicePattern)
if ($practiceRegex.Matches($scene).Count -ne 1) {
    throw "The practice-ring encounter structure changed."
}

$actionPattern = '(?m)^([ \t]*)enemy_spell_action: Some\(\(spell: "ww\.spell\.impedimenta", cast_level: 3, caster_level: 17, save_dc: 15, directly_targeted: \[Player\]\)\),$'
$actionRegex = [regex]::new($actionPattern)
$scene = $practiceRegex.Replace($scene, [System.Text.RegularExpressions.MatchEvaluator]{
    param($match)
    $practiceBlock = $match.Groups[1].Value
    if ($actionRegex.Matches($practiceBlock).Count -ne 1) {
        throw "The practice-ring hostile spell action changed."
    }

    # The synthetic +20 attack bonus puts the fixture roll above AC; +4 keeps
    # the casting modifier visible in the deterministic 1d8 damage roll.
    # These are fixture values, not authored creature statistics.
    $updatedBlock = $actionRegex.Replace($practiceBlock, [System.Text.RegularExpressions.MatchEvaluator]{
        param($actionMatch)
        $actionMatch.Groups[1].Value + 'enemy_spell_action: Some((spell: "ww.spell.sagittario", cast_level: 1, caster_level: 17, save_dc: 15, spell_attack_bonus: Some(20), spellcasting_ability_modifier: Some(4), directly_targeted: [Player])),'
    }, 1)
    return $updatedBlock + $match.Groups[2].Value
}, 1)
[System.IO.File]::WriteAllText($scenePath, $scene)

Push-Location $root
try {
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join [Environment]::NewLine
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the isolated Sagittario playtest pack." }
} finally {
    Pop-Location
}
$fingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
if (!$fingerprint) { throw "The isolated playtest fingerprint could not be read." }

$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)

# Spell Deflection is offered only when the player knows the incoming spell.
# Add that eligibility fact to both saved character copies in this fixture.
$knownListsPattern = '(?s)(known_spells: \[.*?)(\r?\n[ \t]*\],\r?\n[ \t]*prepared_spells: \[)'
$knownListsRegex = [regex]::new($knownListsPattern)
if ($knownListsRegex.Matches($save).Count -ne 2) {
    throw "The isolated save's two known-spell lists changed shape."
}
$lastKnownSpellPattern = '(?m)^([ \t]*)"ww\.spell\.protego-totalum",\r?$'
$lastKnownSpellRegex = [regex]::new($lastKnownSpellPattern)
$save = $knownListsRegex.Replace($save, [System.Text.RegularExpressions.MatchEvaluator]{
    param($match)
    $knownList = $match.Groups[1].Value
    if ($knownList.Contains('"ww.spell.sagittario"')) {
        throw "The base fixture already knows Sagittario; review the helper setup."
    }
    if ($lastKnownSpellRegex.Matches($knownList).Count -ne 1) {
        throw "The base fixture's final known spell changed."
    }
    $updatedList = $lastKnownSpellRegex.Replace($knownList, [System.Text.RegularExpressions.MatchEvaluator]{
        param($spellMatch)
        $spellMatch.Groups[1].Value + '"ww.spell.protego-totalum",' + [Environment]::NewLine +
            $spellMatch.Groups[1].Value + '"ww.spell.sagittario",'
    }, 1)
    return $updatedList + $match.Groups[2].Value
}, 2)

$fingerprintPattern = '(?m)^    content_fingerprint: "[a-f0-9]{64}",\r?$'
$fingerprintRegex = [regex]::new($fingerprintPattern)
if ($fingerprintRegex.Matches($save).Count -ne 1) {
    throw "The isolated save content fingerprint changed shape."
}
$save = $fingerprintRegex.Replace($save, '    content_fingerprint: "' + $fingerprint + '",', 1)
[System.IO.File]::WriteAllText($savePath, $save)

Push-Location $root
try {
    $validation = (& cargo run --locked -q -p storyforge-tui -- validate --pack $destinationPath --strict) -join [Environment]::NewLine
    if ($LASTEXITCODE -ne 0) { throw "Strict Academy validation failed for the isolated playtest pack." }
    $verifiedDoctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join [Environment]::NewLine
    if ($LASTEXITCODE -ne 0 -or $verifiedDoctor -notmatch '(?m)^doctor: ok$') {
        throw "The isolated Academy save did not pass doctor after fingerprint update."
    }
} finally {
    Pop-Location
}

Write-Host $validation
Write-Host $verifiedDoctor
Write-Host "Prepared hostile Sagittario playtest at $destinationPath"
Write-Host "Choose 'Step into the practice ring', then cast a cantrip. Decline the reaction to check damage, or choose 'Deflect without redirection' to check Spell Deflection. Save and resume to inspect the event log."
