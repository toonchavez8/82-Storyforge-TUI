param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/protego-totalum-playtest")
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$source = (Resolve-Path -LiteralPath (Join-Path $root "campaigns/academy-demo")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/academy-revelio-cipher.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a fresh directory to preserve its save."
}

Push-Location $root
try {
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $source) -join [Environment]::NewLine
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the Academy campaign." }
} finally {
    Pop-Location
}

$campaignVersion = [regex]::Match($doctor, 'campaign: academy-demo ([^\s]+)').Groups[1].Value
$rulesetVersion = [regex]::Match($doctor, 'ruleset: storyforge\.wands-wizards ([^\s]+)').Groups[1].Value
$rulesetFingerprint = [regex]::Match($doctor, 'ruleset fingerprint: ([a-f0-9]{64})').Groups[1].Value
$contentFingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
if (!$campaignVersion -or !$rulesetVersion -or !$rulesetFingerprint -or !$contentFingerprint) {
    throw "The current Academy content identity could not be read."
}

function Set-UniquePlaytestText([string]$Text, [string]$Pattern, [string]$Replacement) {
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne 1) {
        throw "The playtest fixture structure changed at $Pattern."
    }
    return $expression.Replace($Text, [System.Text.RegularExpressions.MatchEvaluator]{ param($match) $Replacement }, 1)
}

function Set-CountedPlaytestText([string]$Text, [string]$Pattern, [string]$Replacement, [int]$ExpectedCount) {
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne $ExpectedCount) {
        throw "Expected $ExpectedCount playtest fixture matches for $Pattern."
    }
    return $expression.Replace($Text, $Replacement)
}

function Add-AfterEveryPlaytestMatch([string]$Text, [string]$Pattern, [string]$AddedText, [int]$ExpectedCount) {
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne $ExpectedCount) {
        throw "Expected $ExpectedCount playtest fixture matches for $Pattern."
    }
    return $expression.Replace($Text, [System.Text.RegularExpressions.MatchEvaluator]{
        param($match)
        $match.Value + [Environment]::NewLine + $match.Groups[1].Value + $AddedText
    })
}

$save = [System.IO.File]::ReadAllText($fixture)
$save = Set-UniquePlaytestText $save '(?m)^    campaign_version: "[^"]+",' ('    campaign_version: "' + $campaignVersion + '",')
$save = Set-UniquePlaytestText $save '(?m)^    ruleset_version: "[^"]+",' ('    ruleset_version: "' + $rulesetVersion + '",')
$save = [regex]::Replace($save, '(ruleset_fingerprint: )"[a-f0-9]+"', ('$1"' + $rulesetFingerprint + '"'))
$save = Set-UniquePlaytestText $save '(?m)^    content_fingerprint: "[a-f0-9]+",' ('    content_fingerprint: "' + $contentFingerprint + '",')
$save = Set-UniquePlaytestText $save '(?m)^            active_scene: "academy\.scene\.arrival",' '            active_scene: "academy.scene.route-found",'

$save = Set-CountedPlaytestText $save '(?m)^(\s*)experience: 6500,' '$1experience: 225000,' 2
$save = Set-UniquePlaytestText $save '(?m)^                level: 5,' '                level: 17,'
$save = Set-UniquePlaytestText $save '(?m)^                        level: 5,' '                        level: 17,'

$save = Add-AfterEveryPlaytestMatch $save '(?m)^([ \t]*)"ww\.spell\.locomotor",' '"ww.spell.omnifracto",' 2
$save = Add-AfterEveryPlaytestMatch $save '(?m)^([ \t]*)"ww\.spell\.omnifracto",' '"ww.spell.protego-totalum",' 2
$preparedPattern = '(?m)(prepared_spells: \[(?:\r?\n[ \t]+"[^"]+",)*\r?\n)([ \t]*)"ww\.spell\.protego",'
$preparedMatches = [regex]::Matches($save, $preparedPattern)
if ($preparedMatches.Count -ne 2) { throw "The two prepared-spell lists changed shape." }
$save = [regex]::Replace($save, $preparedPattern, [System.Text.RegularExpressions.MatchEvaluator]{
    param($match)
    $match.Groups[1].Value + $match.Groups[2].Value + '"ww.spell.protego",' + [Environment]::NewLine +
        $match.Groups[2].Value + '"ww.spell.omnifracto",' + [Environment]::NewLine +
        $match.Groups[2].Value + '"ww.spell.protego-totalum",'
})

$tuplePattern = '(?s)(slots: \(\()(.*?)(\)\),)'
$tupleMatch = [regex]::Match($save, $tuplePattern)
if (!$tupleMatch.Success) { throw "The player spell-slot tuple changed shape." }
$tuple = @'
remaining: 4,
                        maximum: 4,
                    ), (
                        remaining: 3,
                        maximum: 3,
                    ), (
                        remaining: 2,
                        maximum: 2,
                    ), (
                        remaining: 0,
                        maximum: 0,
                    ), (
                        remaining: 1,
                        maximum: 1,
                    ), (
                        remaining: 1,
                        maximum: 1,
                    ), (
                        remaining: 1,
                        maximum: 1,
                    ), (
                        remaining: 0,
                        maximum: 0,
                    ), (
                        remaining: 0,
                        maximum: 0,
'@.TrimEnd()
$tupleRegex = [regex]::new($tuplePattern)
$save = $tupleRegex.Replace($save, [System.Text.RegularExpressions.MatchEvaluator]{
    param($match)
    $match.Groups[1].Value + $tuple + $match.Groups[3].Value
}, 1)

$aggregateSlotsPattern = '(?m)^([ \t]*)\},(\r?\n[ \t]*temporary_slots: \{\},)'
$aggregateSlotsRegex = [regex]::new($aggregateSlotsPattern)
$aggregateSlotsMatch = [regex]::Match($save, $aggregateSlotsPattern)
if (!$aggregateSlotsMatch.Success) { throw "The character spell-slot map changed shape." }
$slotIndent = $aggregateSlotsMatch.Groups[1].Value + '    '
$extraSlots = $slotIndent + '5: (current: 1, maximum: 1),' + [Environment]::NewLine +
    $slotIndent + '6: (current: 1, maximum: 1),' + [Environment]::NewLine +
    $slotIndent + '7: (current: 1, maximum: 1),' + [Environment]::NewLine
$save = $aggregateSlotsRegex.Replace($save, [System.Text.RegularExpressions.MatchEvaluator]{
    param($match)
    $extraSlots + $match.Groups[1].Value + '},' + $match.Groups[2].Value
}, 1)

$scenePath = Join-Path $source "scenes/route-found.ron"
$scene = [System.IO.File]::ReadAllText($scenePath)
$practiceEncounterPattern = '(?s)(id: "practice-ring".*?)(\r?\n[ \t]*enemy_damage:)'
$practiceEncounter = [regex]::new($practiceEncounterPattern)
if ($practiceEncounter.Matches($scene).Count -ne 1) {
    throw "The practice-ring encounter structure changed."
}
$scene = $practiceEncounter.Replace($scene, [System.Text.RegularExpressions.MatchEvaluator]{
    param($match)
    $match.Groups[1].Value + [Environment]::NewLine +
        '                    enemy_spell_action: Some((spell: "ww.spell.impedimenta", cast_level: 3, caster_level: 17, save_dc: 15, directly_targeted: [Player])),' +
        $match.Groups[2].Value
}, 1)

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath "scenes/route-found.ron"), $scene)

Push-Location $root
try {
    $preparedDoctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join [Environment]::NewLine
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the isolated playtest pack." }
} finally {
    Pop-Location
}
$preparedFingerprint = [regex]::Match($preparedDoctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
if (!$preparedFingerprint) { throw "The isolated playtest fingerprint could not be read." }
$save = Set-UniquePlaytestText $save '(?m)^    content_fingerprint: "[a-f0-9]+",' ('    content_fingerprint: "' + $preparedFingerprint + '",')
[System.IO.File]::WriteAllText((Join-Path $destinationPath ".storyforge-save.ron"), $save)
Write-Host "Prepared Protego Totalum playtest at $destinationPath"
Write-Host "Start with: cargo run -p storyforge-tui -- play --pack `"$destinationPath`""
Write-Host "Choose 'Step into the practice ring', cast Protego Totalum, then inspect the blocked hostile Impedimenta. Resume, cast Omnifracto, switch its target to yourself with Tab, and confirm the barrier is removed."
