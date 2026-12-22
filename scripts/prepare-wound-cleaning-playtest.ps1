param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/wound-cleaning-playtest"),
    [switch]$DownedTarget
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
$save = Set-UniquePlaytestText $save '(?m)^                hp: 49,' '                hp: 3,'
$save = Set-UniquePlaytestText $save '(?m)^                        current: 49,' '                        current: 3,'
$save = Set-UniquePlaytestText $save '(?m)^                proficiencies: \{' ("                proficiencies: {" + [Environment]::NewLine + '                    Tool: ["ww.item.potioneers-kit"],')
$save = Set-UniquePlaytestText $save '(?m)^                    Skill: \[' ("                    Skill: [" + [Environment]::NewLine + '                        "ww.skill.potion_making",')
$save = Set-UniquePlaytestText $save '(?m)^                inventory: \[' ("                inventory: [" + [Environment]::NewLine + '                    "ww.item.potioneers-kit",')
$save = Set-UniquePlaytestText $save '(?m)^            known_recipes: \[\],' '            known_recipes: ["ww.recipe.wound-cleaning-potion"],'
$save = Set-UniquePlaytestText $save '(?m)^                stacks: \{\},' '                stacks: {"ww.item.star-grass": 1, "ww.item.vervain-infusion": 1, "ww.item.staghorn-mushroom": 1, "ww.item.spirit-of-myrrh": 1},'
$save = Set-UniquePlaytestText $save '(?m)^                current_location: "academy.location.grounds",' '                current_location: "academy.location.potions-laboratory",'

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath ".storyforge-save.ron"), $save)
if ($DownedTarget) {
    # Create a disposable duel snapshot so the stabilization action can be tested directly.
    $previousSettings = $env:STORYFORGE_SETTINGS
    Push-Location $root
    try {
        $env:STORYFORGE_SETTINGS = Join-Path $destinationPath ".playtest-settings.ron"
        $transcript = @(':keys b', ':confirm', ':back', '4', '21', ':quit') |
            & cargo run --locked -q -p storyforge-tui -- play --pack $destinationPath --transcript
        if ($LASTEXITCODE -ne 0 -or ($transcript -join "`n") -notmatch 'academy.encounter.boggart-study') {
            throw "Could not prepare the isolated boggart encounter."
        }
    } finally {
        $env:STORYFORGE_SETTINGS = $previousSettings
        Pop-Location
    }
    $savePath = Join-Path $destinationPath ".storyforge-save.ron"
    $save = [System.IO.File]::ReadAllText($savePath)
    $start = $save.LastIndexOf("            combat: Some((", [StringComparison]::Ordinal)
    if ($start -lt 0) { throw "The duel snapshot changed." }
    $prefix = $save.Substring(0, $start)
    $duel = $save.Substring($start)
    foreach ($replacement in @(
        @('(?m)^                enemy_hp: 16,\r?$', '                enemy_hp: 0,'),
        @('(?m)^                enemy_life_state: Some\(Conscious\),\r?$', '                enemy_life_state: Some(Downed),'),
        @('(?m)^                        distance_feet: 20,\r?$', '                        distance_feet: 5,')
    )) {
        $pattern = [regex]::new($replacement[0])
        if ($pattern.Matches($duel).Count -ne 1) { throw "The duel snapshot changed." }
        $duel = $pattern.Replace($duel, $replacement[1], 1)
    }
    [System.IO.File]::WriteAllText($savePath, $prefix + $duel)
}
Write-Host "Prepared isolated Wound-Cleaning Potion playtest at $destinationPath"
