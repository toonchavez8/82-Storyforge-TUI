param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/baruffios-brain-elixir-playtest")
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$source = (Resolve-Path -LiteralPath (Join-Path $root "campaigns/academy-demo")).Path
$fixture = Join-Path $PSScriptRoot "fixtures/academy-revelio-cipher.ron"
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
$campaignVersion = [regex]::Match($doctor, 'campaign: academy-demo (\S+)').Groups[1].Value
$rulesetVersion = [regex]::Match($doctor, 'ruleset: storyforge\.wands-wizards (\S+)').Groups[1].Value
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
$save = Set-UniquePlaytestText $save '(?m)^                current_location: "academy.location.grounds",' '                current_location: "academy.location.lantern-row",'
$save = Set-UniquePlaytestText $save '(?m)^                journey: None,' ('                timed_conditions: [(target: Player, condition: "ww.condition.befuddlement-draught", rounds_remaining: 600)],' + [Environment]::NewLine + '                journey: None,')
$shopAnchor = '                    id: "academy.shop.lantern-apothecary",' + "`r?`n" + '                    revision: 10,' + "`r?`n" + '                    products: \{'
$product = '                        "ww.item.baruffios-brain-elixir": (quantity: 2, base_unit_price: 8, modifiers: (shop_markup: 10000, scarcity: 10000, faction: 10000, relationship: 10000, difficulty: 10000, minimum_legal_price: 1), buyback: None),'
$save = Set-UniquePlaytestText $save $shopAnchor ('                    id: "academy.shop.lantern-apothecary",' + [Environment]::NewLine + '                    revision: 10,' + [Environment]::NewLine + '                    products: {' + [Environment]::NewLine + $product)

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath ".storyforge-save.ron"), $save)
Write-Host "Prepared isolated Baruffio's Brain Elixir playtest at $destinationPath"
