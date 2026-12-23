param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2024-fighting-style-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/srd-2024-wizard")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2024-wizard-chain-lightning.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

# This isolated Wizard save receives the Fighter style for testing while Fighter
# entry remains gated on weapon mastery. The source fixture and pack stay intact.
$save = [System.IO.File]::ReadAllText($fixture)
$replacements = [ordered]@{
    '"srd2024.feature.scholar",' = '"srd2024.feature.scholar", "srd2024.feature.fighter.great-weapon-fighting",'
    'Skill: [' = 'Weapon: ["srd2024.proficiency.martial"], Skill: ['
    'unique_items: {}' = 'unique_items: {(1): (instance_id: (1), definition_id: "srd2024.item.greatsword", charges: None, quality: Standard, custom_name: None)}'
    'next_instance_id: 1,' = 'next_instance_id: 2,'
    'weapon: None,' = 'weapon: Some((1)),'
    'distance_feet: 30,' = 'distance_feet: 5,'
    'rng_seed: 1,' = 'rng_seed: 16,'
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
Write-Host "Prepared isolated Great Weapon Fighting playtest at $destinationPath"
