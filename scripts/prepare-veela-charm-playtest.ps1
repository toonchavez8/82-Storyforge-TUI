param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/veela-charm-playtest")
)

$ErrorActionPreference = "Stop"
$prepareDuel = Join-Path $PSScriptRoot "prepare-befuddlement-dispel-playtest.ps1"
& $prepareDuel -Destination $Destination 6>$null | Out-Null

$savePath = Join-Path ([System.IO.Path]::GetFullPath($Destination)) ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$newline = [Environment]::NewLine

function Set-UniquePlaytestText([string]$Text, [string]$Pattern, [string]$Replacement) {
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne 1) {
        throw "The playtest fixture structure changed at $Pattern."
    }
    return $expression.Replace($Text, [System.Text.RegularExpressions.MatchEvaluator]{ param($match) $Replacement }, 1)
}

# Reuse the live Academy duel fixture, then grant the persisted Veela feat and its creation choice.
$save = $save.Replace('"ww.feat.remarkable-aim"', '"ww.feat.veela-charm"')
$save = $save.Replace('"ww.feature.feat.remarkable-aim"', '"ww.feature.feat.veela-charm"')

$featSelections = [regex]::new('(?m)^(?<indent>[ \t]*)"ww.category.feat": \[\r?\n(?<choiceIndent>[ \t]*)"ww.feat.veela-charm",\r?\n(?<closeIndent>[ \t]*)\],')
if ($featSelections.Matches($save).Count -ne 2) {
    throw "Expected the feat choice in the draft and saved character selections."
}
$save = $featSelections.Replace($save, [System.Text.RegularExpressions.MatchEvaluator]{
    param($match)
    $indent = $match.Groups["indent"].Value
    $choiceIndent = $match.Groups["choiceIndent"].Value
    $closeIndent = $match.Groups["closeIndent"].Value
    return $indent + '"ww.category.feat": [' + $newline +
        $choiceIndent + '"ww.feat.veela-charm",' + $newline +
        $closeIndent + '],' + $newline +
        $indent + '"ww.category.veela-charm-skill": [' + $newline +
        $choiceIndent + '"ww.veela-charm-skill.intimidation",' + $newline +
        $closeIndent + '],'
}, 2)

$skillChoices = [regex]::new('(?m)^(?<indent>[ \t]*)"ww\.skill\.insight",')
if ($skillChoices.Matches($save).Count -ne 2) {
    throw "Expected the legacy and generic skill-proficiency lists."
}
$save = $skillChoices.Replace($save, [System.Text.RegularExpressions.MatchEvaluator]{
    param($match)
    $indent = $match.Groups["indent"].Value
    return $indent + '"ww.skill.insight",' + $newline + $indent + '"ww.skill.intimidation",'
}, 2)

$save = Set-UniquePlaytestText $save '(?m)^                resources: \{' (
    '                resources: {' + $newline +
    '                    "ww.resource.veela-charm-uses": (' + $newline +
    '                        current: 1,' + $newline +
    '                        maximum: 1,' + $newline +
    '                    ),'
)
$wisdomModifier = [regex]::new('(?m)^(?<indent>[ \t]*)"core\.ability\.wisdom": 0,')
if ($wisdomModifier.Matches($save).Count -ne 1) {
    throw "The duel fixture must have one Wisdom save modifier."
}
$save = $wisdomModifier.Replace($save, [System.Text.RegularExpressions.MatchEvaluator]{
    param($match)
    return $match.Groups["indent"].Value + '"core.ability.wisdom": -20,'
}, 1)

$attraction = [regex]::new('(?m)^(?<indent>[ \t]*)attracted_to_character: false,')
if ($attraction.Matches($save).Count -ne 1) {
    throw "The duel fixture must have one authored attraction flag."
}
$save = $attraction.Replace($save, [System.Text.RegularExpressions.MatchEvaluator]{
    param($match)
    return $match.Groups["indent"].Value + 'attracted_to_character: true,'
}, 1)

# The synthetic Wisdom modifier makes the hostile save fail even with Advantage.
$save = Set-UniquePlaytestText $save '(?ms)^                conditions: \[.*?^                \],(?=\r?\n                enemy_exhaustion_levels:)' '                conditions: [],'

[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))
Write-Host "Prepared isolated Veela Charm playtest at $Destination"
