param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2024-cleave-playtest")
)

$ErrorActionPreference = "Stop"
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its contents."
}

function Replace-Once([string]$Text, [string]$Pattern, [string]$Replacement, [string]$Label) {
    $regex = [System.Text.RegularExpressions.Regex]::new(
        $Pattern,
        [System.Text.RegularExpressions.RegexOptions]::Singleline
    )
    if ($regex.Matches($Text).Count -ne 1) {
        throw "Expected exactly one $Label in the source content."
    }
    return $regex.Replace($Text, $Replacement, 1)
}

& (Join-Path $PSScriptRoot "prepare-2024-multi-opponent-playtest.ps1") -Destination $destinationPath

# This isolated copy uses Greatclub to exercise the newly implemented property;
# bundled SRD content and its source-backed Push assignment remain untouched.
$catalogPath = Join-Path $destinationPath "ruleset/catalog.ron"
$catalog = [System.IO.File]::ReadAllText($catalogPath)
$catalog = Replace-Once $catalog '(id: "srd2024\.item\.greatclub".*?mastery: Some\()Push(\))' '$1Cleave$2' "Greatclub mastery"
$catalog = Replace-Once $catalog '(id: "srd2024\.item\.greatclub".*?reach_feet: )5' '${1}10' "Greatclub reach"
$catalog = Replace-Once $catalog 'Master the Greatclub and use Push after a hit against a Large or smaller creature\.' 'Master the Greatclub and use Cleave after a hit.' "Greatclub mastery description"
[System.IO.File]::WriteAllText($catalogPath, $catalog, [System.Text.UTF8Encoding]::new($false))

# Put both echoes within five feet of each other and inside Greatclub reach.
$scenePath = Join-Path $destinationPath "scenes/arrival.ron"
$scene = [System.IO.File]::ReadAllText($scenePath)
$start = $scene.IndexOf('id: "practice-pair"', [System.StringComparison]::Ordinal)
if ($start -lt 0) {
    throw "The paired practice choice is missing from the arrival scene."
}
$closing = [System.Text.RegularExpressions.Regex]::new('(?m)^        \),\s*$')
$endMatch = $closing.Match($scene, $start)
if (-not $endMatch.Success) {
    throw "The paired practice choice has no closing boundary."
}
$pair = $scene.Substring($start, $endMatch.Index - $start)
$pair = Replace-Once $pair 'enemy_hp: 12,' 'enemy_hp: 20,' "paired practice primary HP"
$pair = Replace-Once $pair 'enemy_ac: 11,' 'enemy_ac: 5,' "paired practice primary AC"
$pair = Replace-Once $pair 'enemy_speed_feet: 30,' 'enemy_speed_feet: 0,' "paired practice movement"
$pair = Replace-Once $pair '(opponent: Some\(\(\s*kind: Construct,\s*distance_feet: )30' '${1}5' "paired practice primary distance"
$pair = Replace-Once $pair 'hit_points: 12,' 'hit_points: 20,' "paired practice added opponent HP"
$pair = Replace-Once $pair 'armor_class: 11,' 'armor_class: 5,' "paired practice added opponent AC"
$pair = Replace-Once $pair 'movement_speed_feet: 30,' 'movement_speed_feet: 0,' "paired practice added movement"
$pair = Replace-Once $pair 'position_feet: -30,' 'position_feet: 10,' "paired practice added opponent position"
$pair = Replace-Once $pair '(targeting: \(\s*kind: Construct,\s*distance_feet: )30' '${1}10' "paired practice target distance"
$scene = $scene.Substring(0, $start) + $pair + $scene.Substring($endMatch.Index)
[System.IO.File]::WriteAllText($scenePath, $scene, [System.Text.UTF8Encoding]::new($false))

# The base playtest script writes an equipped-character save. Refresh its
# fingerprints so the isolated content copy loads without a false migration.
$doctorOutput = & cargo run -p storyforge-tui -- doctor --pack $destinationPath
if ($LASTEXITCODE -ne 0) {
    throw "Could not read the isolated campaign fingerprints."
}
$rulesetMatch = [System.Text.RegularExpressions.Regex]::Match(
    ($doctorOutput -join "`n"),
    '(?m)^ruleset fingerprint: ([0-9a-f]{64})$'
)
$campaignMatch = [System.Text.RegularExpressions.Regex]::Match(
    ($doctorOutput -join "`n"),
    '(?m)^fingerprint: ([0-9a-f]{64})$'
)
$campaignVersionMatch = [System.Text.RegularExpressions.Regex]::Match(
    ($doctorOutput -join "`n"),
    '(?m)^campaign: [^ ]+ ([0-9]+\.[0-9]+\.[0-9]+) '
)
$rulesetVersionMatch = [System.Text.RegularExpressions.Regex]::Match(
    ($doctorOutput -join "`n"),
    '(?m)^ruleset: [^ ]+ ([0-9]+\.[0-9]+\.[0-9]+)$'
)
if (-not $rulesetMatch.Success -or -not $campaignMatch.Success -or
    -not $campaignVersionMatch.Success -or -not $rulesetVersionMatch.Success) {
    throw "The doctor report did not contain current versions and fingerprints."
}
$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$save = Replace-Once $save '(?m)^ {4}campaign_version: "[^"]+"' "    campaign_version: `"$($campaignVersionMatch.Groups[1].Value)`"" "save campaign version"
$save = Replace-Once $save '(?m)^ {4}ruleset_version: "[^"]+"' "    ruleset_version: `"$($rulesetVersionMatch.Groups[1].Value)`"" "save ruleset version"
$save = Replace-Once $save '(?m)^ {4}ruleset_fingerprint: "[^"]+"' "    ruleset_fingerprint: `"$($rulesetMatch.Groups[1].Value)`"" "save ruleset fingerprint"
$save = Replace-Once $save '(?m)^ {16}ruleset_fingerprint: "[^"]+"' "                ruleset_fingerprint: `"$($rulesetMatch.Groups[1].Value)`"" "character ruleset fingerprint"
$save = Replace-Once $save '(?m)^ {4}content_fingerprint: "[^"]+"' "    content_fingerprint: `"$($campaignMatch.Groups[1].Value)`"" "save campaign fingerprint"
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))

Write-Host "Prepared isolated Cleave playtest content at $destinationPath"
Write-Host "Greatclub mastery is selected and the weapon is equipped in the seeded save. Choose the paired practice encounter."
