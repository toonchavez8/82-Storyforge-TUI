<#
.SYNOPSIS
Prepares an isolated Academy save and pack for the Guide 13 Orbis playtest.

.DESCRIPTION
The script copies the campaign under target/, adds Orbis only to the copied
save, and adjusts the practice-ring opponent so a level-three cast and its
Dexterity save can be observed reliably. It refuses to overwrite an existing
destination so prior playtest evidence remains intact.
#>
param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/orbis-playtest")
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$source = (Resolve-Path -LiteralPath (Join-Path $root "campaigns/academy-demo")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/academy-revelio-cipher.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a fresh directory to preserve its save."
}

function Set-UniquePlaytestText([string]$Text, [string]$Pattern, [string]$Replacement) {
    # Fail closed if upstream fixture structure drifts instead of editing the wrong save field.
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne 1) {
        throw "The playtest fixture structure changed at $Pattern."
    }
    return $expression.Replace($Text, $Replacement, 1)
}

function Add-AfterEveryPlaytestMatch([string]$Text, [string]$Pattern, [string]$AddedText, [int]$ExpectedCount) {
    # Add Orbis to both legacy and aggregate known/prepared lists in the disposable save.
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne $ExpectedCount) {
        throw "Expected $ExpectedCount playtest fixture matches for $Pattern."
    }
    return $expression.Replace($Text, [System.Text.RegularExpressions.MatchEvaluator]{
        param($match)
        $match.Value + [Environment]::NewLine + $match.Groups[1].Value + $AddedText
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
$save = [regex]::Replace($save, '(ruleset_fingerprint: )"[a-f0-9]+"', ('$1"' + $rulesetFingerprint + '"'))
$save = Set-UniquePlaytestText $save '(?m)^    content_fingerprint: "[a-f0-9]+",' ('    content_fingerprint: "' + $contentFingerprint + '",')
$save = Set-UniquePlaytestText $save '(?m)^            active_scene: "academy\.scene\.arrival",' '            active_scene: "academy.scene.route-found",'
$save = Add-AfterEveryPlaytestMatch $save '(?m)^([ \t]*)"ww\.spell\.diffindo",' '"ww.spell.orbis",' 4

$scenePath = Join-Path $source "scenes/route-found.ron"
$scene = [System.IO.File]::ReadAllText($scenePath)
$scene = Set-UniquePlaytestText $scene '(?s)(id: "practice-ring".*?enemy_hp: )16,' '${1}120,'
$scene = Set-UniquePlaytestText $scene '(?s)(id: "practice-ring".*?enemy_saving_throw_modifiers: )\{[^}]*\}' '${1}{"core.ability.dexterity": -20, "core.ability.strength": 1}'
$scene = Set-UniquePlaytestText $scene '(?s)(id: "practice-ring".*?enemy_ability_check_modifiers: )\{[^}]*\}' '${1}{"core.ability.strength": -20}'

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

Write-Host "Prepared Orbis upcast and save-mode playtest at $destinationPath"
Write-Host "Start with: cargo run -p storyforge-tui --locked -- play --pack `"$destinationPath`""
Write-Host "Press j then Enter to enter the practice ring. Open the spellbook with p, move down six times to Orbis, press z, then Right and Enter to cast at level 3. Press Esc, reopen the spellbook, move down five times to Diffindo, then press z and Enter to inspect the restrained target's Dexterity save."
