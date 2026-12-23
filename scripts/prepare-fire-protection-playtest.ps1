param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/fire-protection-playtest")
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
$save = Set-UniquePlaytestText $save '(?m)^            known_recipes: \[\],' '            known_recipes: ["ww.recipe.fire-protection-potion"],'
$save = Set-UniquePlaytestText $save '(?m)^                stacks: \{\},' '                stacks: {"ww.item.bursting-mushroom": 1, "ww.item.wartcap-powder": 1, "ww.item.salamander-blood": 1},'
$save = Set-UniquePlaytestText $save '(?m)^                current_location: "academy.location.grounds",' '                current_location: "academy.location.potions-laboratory",'

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath ".storyforge-save.ron"), $save)
Write-Host "Prepared isolated Fire Protection Potion playtest at $destinationPath"
