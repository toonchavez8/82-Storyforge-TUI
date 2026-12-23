param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/wiggenweld-playtest"),
    [switch]$SleepingTarget
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$source = (Resolve-Path -LiteralPath (Join-Path $root "campaigns/academy-demo")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/academy-revelio-cipher.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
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

function Set-UniquePlaytestText([string]$Text, [string]$Pattern, [string]$Replacement) {
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne 1) {
        throw "The playtest fixture structure changed at $Pattern."
    }
    return $expression.Replace($Text, [System.Text.RegularExpressions.MatchEvaluator]{ param($match) $Replacement }, 1)
}

$save = [System.IO.File]::ReadAllText($fixture)
$save = Set-UniquePlaytestText $save '(?m)^    campaign_version: "[^"]+",' ('    campaign_version: "' + $campaignVersion + '",')
$save = Set-UniquePlaytestText $save '(?m)^    ruleset_version: "[^"]+",' ('    ruleset_version: "' + $rulesetVersion + '",')
$save = [regex]::Replace($save, '(ruleset_fingerprint: )"[a-f0-9]+"', ('$1"' + $rulesetFingerprint + '"'))
$save = Set-UniquePlaytestText $save '(?m)^    content_fingerprint: "[a-f0-9]+",' ('    content_fingerprint: "' + $contentFingerprint + '",')
$save = Set-UniquePlaytestText $save '(?m)^                proficiencies: \{' ("                proficiencies: {" + [Environment]::NewLine + '                    Tool: ["ww.item.potioneers-kit"],')
$save = Set-UniquePlaytestText $save '(?m)^                    Skill: \[' ("                    Skill: [" + [Environment]::NewLine + '                        "ww.skill.potion_making",')
$save = Set-UniquePlaytestText $save '(?m)^                inventory: \[' ("                inventory: [" + [Environment]::NewLine + '                    "ww.item.potioneers-kit",')
$save = Set-UniquePlaytestText $save '(?m)^            known_recipes: \[\],' '            known_recipes: ["ww.recipe.wiggenweld-potion"],'
$save = Set-UniquePlaytestText $save '(?m)^                stacks: \{\},' '                stacks: {"ww.item.wiggentree-bark": 1, "ww.item.honeywater": 1, "ww.item.asphodel-root-powder": 1},'
$save = Set-UniquePlaytestText $save '(?m)^                current_location: "academy.location.grounds",' '                current_location: "academy.location.potions-laboratory",'
if ($SleepingTarget) {
    $known = "                    known_spells: [" + [Environment]::NewLine
    $prepared = "                    prepared_spells: [" + [Environment]::NewLine + '                        "ww.spell.arresto-momentum",'
    if (($save.Split($known).Count - 1) -ne 2 -or ($save.Split($prepared).Count - 1) -ne 2) {
        throw "The playtest spell lists changed."
    }
    $save = $save.Replace($known, $known + '                        "ww.spell.stupefy",' + [Environment]::NewLine)
    $save = $save.Replace($prepared, "                    prepared_spells: [" + [Environment]::NewLine + '                        "ww.spell.stupefy",')
}

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath ".storyforge-save.ron"), $save)
if ($SleepingTarget) {
    # Brew the potion and cast Stupefy on the willing practice partner.
    $previousSettings = $env:STORYFORGE_SETTINGS
    Push-Location $root
    try {
        $env:STORYFORGE_SETTINGS = Join-Path $destinationPath ".playtest-settings.ron"
        $opening = @(':keys b', ':confirm', ':back', ':quit') |
            & cargo run --locked -q -p storyforge-tui -- play --pack $destinationPath --transcript
        if ($LASTEXITCODE -ne 0) { throw "Could not brew the isolated potion." }
        $stair = [regex]::Match(($opening -join "`n"), '(?m)^\s*(\d+)\. Take the service stair toward the practice ring\.').Groups[1].Value
        if (!$stair) { throw "Could not find the service stair." }
        $route = @($stair, ':quit') |
            & cargo run --locked -q -p storyforge-tui -- play --pack $destinationPath --transcript
        if ($LASTEXITCODE -ne 0) { throw "Could not reach the practice ring." }
        $partner = [regex]::Match(($route -join "`n"), '(?m)^\s*(\d+)\. Practice with the recovery partner\.').Groups[1].Value
        if (!$partner) { throw "Could not find the recovery partner." }
        $transcript = @($partner, ':keys p', ':keys z', ':confirm', ':back', ':quit') |
            & cargo run --locked -q -p storyforge-tui -- play --pack $destinationPath --transcript
        if ($LASTEXITCODE -ne 0 -or ($transcript -join "`n") -notmatch 'Opponent gained Unconscious') {
            throw "Could not prepare the spell-sleeping recovery partner."
        }
    } finally {
        $env:STORYFORGE_SETTINGS = $previousSettings
        Pop-Location
    }
}
Write-Host "Prepared isolated Wiggenweld Potion playtest at $destinationPath"
