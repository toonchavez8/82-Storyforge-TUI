param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2024-fighter-style-replacement-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/srd-2024-wizard")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2024-wizard-memorize.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$save = [System.IO.File]::ReadAllText($fixture)

function Replace-ExpectedPattern {
    param(
        [string]$InputText,
        [string]$Pattern,
        [string]$Replacement,
        [int]$ExpectedMatches = 1
    )

    $count = [System.Text.RegularExpressions.Regex]::Matches($InputText, $Pattern).Count
    if ($count -ne $ExpectedMatches) {
        throw "Expected $ExpectedMatches fixture match(es) for pattern $Pattern, found $count."
    }
    return [System.Text.RegularExpressions.Regex]::Replace($InputText, $Pattern, $Replacement)
}

$save = Replace-ExpectedPattern -InputText $save -Pattern 'experience: 6500,' -Replacement 'experience: 300,' -ExpectedMatches 2
$save = Replace-ExpectedPattern -InputText $save -Pattern 'level: 5,\s+experience: 300,' -Replacement "level: 1,`n                experience: 300,"
$save = Replace-ExpectedPattern -InputText $save -Pattern 'hp: 15,' -Replacement 'hp: 10,'
$save = Replace-ExpectedPattern -InputText $save -Pattern 'class_id: "srd2024.class.wizard",\s+level: 5,\s+hit_die: 6,' -Replacement "class_id: `"srd2024.class.fighter`",`n                        level: 1,`n                        hit_die: 10,"
$save = Replace-ExpectedPattern -InputText $save -Pattern 'selections: \{\},(?=\s+classes:)' -Replacement 'selections: { "srd2024.category.fighting-style": ["srd2024.option.style-defense"] },'
$save = Replace-ExpectedPattern -InputText $save -Pattern 'features: \[\s*"srd2024.feature.arcane-recovery",\s*"srd2024.feature.memorize-spell",\s*"srd2024.feature.scholar",\s*\],' -Replacement 'features: ["srd2024.feature.fighter.defense"],'
$resources = @'
resources: {
                    "core.resource.hit_points": (current: 10, maximum: 10),
                    "srd2024.resource.hit-dice": (current: 1, maximum: 1),
                },
'@
$save = Replace-ExpectedPattern -InputText $save -Pattern 'resources: \{[\s\S]*?\},(?=\s+inventory:)' -Replacement $resources
$spellcasting = @'
spellcasting: (
                    casting_ability: None,
                    known_spells: [],
                    bonus_spells: [],
                    prepared_spells: [],
                    slots: {},
                    temporary_slots: {},
                ),
'@
$save = Replace-ExpectedPattern -InputText $save -Pattern '(inventory: \[\],\s+)spellcasting: \([\s\S]*?\),(?=\s+modifiers:)' -Replacement ('$1' + $spellcasting)
$provenance = @'
provenance: {
                    "srd2024.feature.fighter.defense": ["srd2024.option.style-defense"],
                },
'@
$save = Replace-ExpectedPattern -InputText $save -Pattern 'provenance: \{[\s\S]*?\},(?=\s*\)\),\s*rng_seed:)' -Replacement $provenance

foreach ($required in @(
    'character: Some(',
    'class_id: "srd2024.class.fighter"',
    'srd2024.category.fighting-style',
    'srd2024.feature.fighter.defense',
    'combat: None'
)) {
    if (-not $save.Contains($required)) {
        throw "The transformed fixture is missing required content: $required."
    }
}

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath ".storyforge-save.ron"),
    $save,
    [System.Text.UTF8Encoding]::new($false)
)
Write-Host "Prepared isolated 2024 Fighter style replacement playtest at $destinationPath"
