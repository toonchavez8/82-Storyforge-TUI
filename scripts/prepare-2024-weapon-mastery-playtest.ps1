param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2024-weapon-mastery-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/srd-2024-wizard")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2024-wizard-memorize.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$save = [System.IO.File]::ReadAllText($fixture)
$pattern = 'selections: \{\},(?=\s+classes:)'
# Seed the persisted selection map in an isolated save instead of editing the published pack.
$replacement = 'selections: { "srd2024.category.weapon-mastery": ["srd2024.option.mastery-greatsword", "srd2024.option.mastery-longsword", "srd2024.option.mastery-longbow"] },'
$count = [System.Text.RegularExpressions.Regex]::Matches($save, $pattern).Count
if ($count -ne 1) {
    throw "Expected one ruleset-aware character selection map, found $count."
}
$save = [System.Text.RegularExpressions.Regex]::Replace($save, $pattern, $replacement)

foreach ($required in @(
    'srd2024.category.weapon-mastery',
    'srd2024.option.mastery-greatsword',
    'srd2024.option.mastery-longsword',
    'srd2024.option.mastery-longbow'
)) {
    if (-not $save.Contains($required)) {
        throw "The prepared save is missing the expected mastery selection: $required."
    }
}

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath ".storyforge-save.ron"),
    $save,
    [System.Text.UTF8Encoding]::new($false)
)
Write-Host "Prepared isolated Weapon Mastery long-rest playtest at $destinationPath"
