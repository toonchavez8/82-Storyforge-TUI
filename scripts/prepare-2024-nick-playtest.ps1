param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2024-nick-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/srd-2024-wizard")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2024-wizard-chain-lightning.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

# Seed both Light Sickles and spend the Bonus Action before loading. Nick must
# keep the offhand attack available as part of the Attack action.
$save = [System.IO.File]::ReadAllText($fixture)
$selectionPattern = 'selections: \{\},(?=\s+classes:)'
$selectionReplacement = 'selections: { "srd2024.category.weapon-mastery": ["srd2024.option.mastery-sickle"] },'
if ([System.Text.RegularExpressions.Regex]::Matches($save, $selectionPattern).Count -ne 1) {
    throw "Expected one ruleset-aware character selection map."
}
$save = [System.Text.RegularExpressions.Regex]::Replace($save, $selectionPattern, $selectionReplacement)

$replacements = [ordered]@{
    'Skill: [' = 'Weapon: ["srd2024.proficiency.simple"], Skill: ['
    'unique_items: {}' = 'unique_items: {(1): (instance_id: (1), definition_id: "srd2024.item.sickle", charges: None, quality: Standard, custom_name: None), (2): (instance_id: (2), definition_id: "srd2024.item.sickle", charges: None, quality: Standard, custom_name: None)}'
    'next_instance_id: 1,' = 'next_instance_id: 3,'
    'weapon: None,' = 'weapon: Some((1)), offhand_weapon: Some((2)),'
    'distance_feet: 30,' = 'distance_feet: 5,'
    'enemy_ac: 11,' = 'enemy_ac: 5,'
    'enemy_speed_feet: 30,' = 'enemy_speed_feet: 0,'
    'bonus_action_used: false,' = 'bonus_action_used: true,'
}
foreach ($entry in $replacements.GetEnumerator()) {
    if (-not $save.Contains($entry.Key)) {
        throw "The playtest fixture no longer contains the expected field $($entry.Key)."
    }
    $save = $save.Replace($entry.Key, $entry.Value)
}

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath ".storyforge-save.ron"),
    $save,
    [System.Text.UTF8Encoding]::new($false)
)
Write-Host "Prepared isolated 2024 Nick combat playtest at $destinationPath"
