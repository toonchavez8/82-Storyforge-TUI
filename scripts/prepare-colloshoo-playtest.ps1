<#
.SYNOPSIS
Prepares an isolated Academy save for the Guide 13 Colloshoo playtest.

.DESCRIPTION
Reuses the Academy duel fixture, replaces Incarcerous with Colloshoo, marks the
opponent as visibly wearing shoes, and makes both the Dexterity save and its
Strength-check response configurable. The destination must not already exist.
#>
param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/colloshoo-playtest"),
    [ValidateRange(-20, 20)]
    [int]$DexteritySaveModifier = -20,
    [ValidateRange(-20, 20)]
    [int]$StrengthCheckModifier = -20,
    [switch]$UseActionRemovalInsteadOfCheck
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

# Reuse the isolated save and duel geometry used by the other Guide 13 fixtures.
& (Join-Path $PSScriptRoot "prepare-incarcerous-playtest.ps1") `
    -Destination $destinationPath -StrengthSaveModifier -20 6>$null

function Set-UniquePlaytestText([string]$Text, [string]$Pattern, [string]$Replacement) {
    # Fail closed if the authored encounter layout changes around a target field.
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne 1) {
        throw "The Colloshoo playtest structure changed at $Pattern."
    }
    return $expression.Replace($Text, $Replacement, 1)
}

$scenePath = Join-Path $destinationPath "scenes/route-found.ron"
$scene = [System.IO.File]::ReadAllText($scenePath)
$dexteritySaveModifiers = '{"core.ability.dexterity": ' + $DexteritySaveModifier.ToString([System.Globalization.CultureInfo]::InvariantCulture) + ', "core.ability.strength": -20}'
$scene = Set-UniquePlaytestText $scene '(?s)(id: "practice-ring".*?enemy_saving_throw_modifiers: )\{[^}]*\}' ('${1}' + $dexteritySaveModifiers)
$strengthCheckModifiers = if ($UseActionRemovalInsteadOfCheck) {
    '{}'
} else {
    '{"core.ability.strength": ' + $StrengthCheckModifier.ToString([System.Globalization.CultureInfo]::InvariantCulture) + '}'
}
$scene = Set-UniquePlaytestText $scene '(?s)(id: "practice-ring".*?enemy_ability_check_modifiers: )\{[^}]*\}' ('${1}' + $strengthCheckModifiers)
$scene = Set-UniquePlaytestText $scene '(?s)(id: "practice-ring".*?opponent: Some\(\(kind: Undead, distance_feet: 5,.*?on_ground: Some\(true\))\)' '${1}, wearing_shoes: Some(true))'
[System.IO.File]::WriteAllText($scenePath, $scene)

$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$spellPattern = [regex]::new('"ww\.spell\.incarcerous"')
if ($spellPattern.Matches($save).Count -ne 2) {
    throw "Expected both known-spell snapshots to include Incarcerous."
}
$save = $spellPattern.Replace($save, '"ww.spell.colloshoo"')

# The scene edit changes the pack fingerprint; refresh the disposable save header.
$parkedSavePath = Join-Path $destinationPath ".colloshoo-save-pending.ron"
Move-Item -LiteralPath $savePath -Destination $parkedSavePath
Push-Location $root
try {
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join [Environment]::NewLine
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the isolated playtest pack." }
} finally {
    Pop-Location
    Move-Item -LiteralPath $parkedSavePath -Destination $savePath
}
$contentFingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
if (!$contentFingerprint) { throw "The isolated campaign fingerprint could not be read." }
$save = Set-UniquePlaytestText $save '(?m)^    content_fingerprint: "[a-f0-9]+",' ('    content_fingerprint: "' + $contentFingerprint + '",')
[System.IO.File]::WriteAllText($savePath, $save)

Write-Host "Prepared isolated Colloshoo playtest at $destinationPath"
Write-Host "Validate: cargo run -p storyforge-tui --locked -- validate --pack `"$destinationPath`" --strict"
Write-Host "Play: cargo run -p storyforge-tui --locked -- play --pack `"$destinationPath`""
Write-Host "At Route Found, enter the practice ring and cast Colloshoo. Failure by 5 or more also applies Prone. Use -StrengthCheckModifier 20 for a successful shoe-removal check, or -UseActionRemovalInsteadOfCheck to test the opponent spending its action taking the shoes off."
