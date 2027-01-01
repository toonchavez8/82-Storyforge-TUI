<#
.SYNOPSIS
Prepares an isolated Academy save for the Guide 13 Incarcerous playtest.

.DESCRIPTION
Copies the Academy pack, adds Incarcerous to the disposable save, and makes
the practice-ring opponent reliable for a visible Strength-save and save/resume
check. The script refuses to overwrite an earlier playtest directory.
#>
param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/incarcerous-playtest"),
    [ValidateRange(-20, 20)]
    [int]$StrengthSaveModifier = -20
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$source = (Resolve-Path -LiteralPath (Join-Path $root "campaigns/academy-demo")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/academy-revelio-cipher.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

function Set-UniquePlaytestText([string]$Text, [string]$Pattern, [string]$Replacement) {
    # Fail closed if the authored fixture changes instead of editing a nearby field.
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne 1) {
        throw "The Incarcerous playtest structure changed at $Pattern."
    }
    return $expression.Replace($Text, $Replacement, 1)
}

function Add-IncarcerousToKnownSpells([string]$Text) {
    # The save duplicates known spells in the sheet and rules aggregate.
    $expression = [regex]::new('(?s)(known_spells:\s*\[.*?)([ \t]*"ww\.spell\.diffindo",)')
    if ($expression.Matches($Text).Count -ne 2) {
        throw "Expected both known-spell lists to include Diffindo before Incarcerous."
    }
    return $expression.Replace($Text, [System.Text.RegularExpressions.MatchEvaluator]{
        param($match)
        $indent = [regex]::Match($match.Groups[2].Value, '^[ \t]*').Value
        $match.Groups[1].Value + $match.Groups[2].Value + [Environment]::NewLine + $indent + '"ww.spell.incarcerous",'
    })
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

$save = [System.IO.File]::ReadAllText($fixture)
$save = Set-UniquePlaytestText $save '(?m)^    campaign_version: "[^"]+",' ('    campaign_version: "' + $campaignVersion + '",')
$save = Set-UniquePlaytestText $save '(?m)^    ruleset_version: "[^"]+",' ('    ruleset_version: "' + $rulesetVersion + '",')
$rulesetFingerprintPattern = [regex]::new('(ruleset_fingerprint: )"[a-f0-9]+"')
if ($rulesetFingerprintPattern.Matches($save).Count -ne 2) {
    throw "Expected the save header and character snapshot to share one ruleset fingerprint."
}
$save = $rulesetFingerprintPattern.Replace($save, ('$1"' + $rulesetFingerprint + '"'))
$save = Set-UniquePlaytestText $save '(?m)^    content_fingerprint: "[a-f0-9]+",' ('    content_fingerprint: "' + $contentFingerprint + '",')
$save = Set-UniquePlaytestText $save '(?m)^            active_scene: "academy\.scene\.arrival",' '            active_scene: "academy.scene.route-found",'
$save = Add-IncarcerousToKnownSpells $save

$scenePath = Join-Path $source "scenes/route-found.ron"
$scene = [System.IO.File]::ReadAllText($scenePath)
$scene = Set-UniquePlaytestText $scene '(?s)(id: "practice-ring".*?enemy_hp: )16,' '${1}1000,'
$scene = Set-UniquePlaytestText $scene '(?s)(id: "practice-ring".*?enemy_attack_bonus: )2,' '${1}-20,'
$strengthSaveModifiers = '{"core.ability.dexterity": 2, "core.ability.strength": ' + $StrengthSaveModifier.ToString([System.Globalization.CultureInfo]::InvariantCulture) + '}'
$scene = Set-UniquePlaytestText $scene '(?s)(id: "practice-ring".*?enemy_saving_throw_modifiers: )\{[^}]*\}' ('${1}' + $strengthSaveModifiers)
$scene = Set-UniquePlaytestText $scene '(?s)(id: "practice-ring".*?opponent: Some\(\(kind: Undead, distance_feet: )30,' '${1}5,'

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

Write-Host "Prepared isolated Incarcerous playtest at $destinationPath"
Write-Host "Validate: cargo run -p storyforge-tui --locked -- validate --pack `"$destinationPath`" --strict"
Write-Host "Play: cargo run -p storyforge-tui --locked -- play --pack `"$destinationPath`""
Write-Host "At route-found, press j then Enter to enter the practice ring. Press p, select Incarcerous, z, then Enter. Verify the Strength save, quit, and resume the same copy."
Write-Host "Use -StrengthSaveModifier 20 for a guaranteed successful Strength save; the default -20 makes failure certain."
