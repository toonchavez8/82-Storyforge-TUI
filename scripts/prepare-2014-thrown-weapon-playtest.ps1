param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2014-thrown-weapon-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/srd-2014-wizard")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2014-wizard-ice-storm.ron")).Path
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

$save = Replace-ExpectedPattern -InputText $save -Pattern 'unique_items: \{\},' -Replacement 'unique_items: {(1): (instance_id: (1), definition_id: "srd2014.item.javelin", charges: None, quality: Standard, custom_name: None)},'
$save = Replace-ExpectedPattern -InputText $save -Pattern 'next_instance_id: 1,' -Replacement 'next_instance_id: 2,'
$save = Replace-ExpectedPattern -InputText $save -Pattern 'weapon: None,' -Replacement 'weapon: Some((1)),'
$save = Replace-ExpectedPattern -InputText $save -Pattern 'enemy_hp: 100,' -Replacement 'enemy_hp: 200,' -ExpectedMatches 2
$save = Replace-ExpectedPattern -InputText $save -Pattern 'enemy_ac: 11,' -Replacement 'enemy_ac: 5,'

foreach ($required in @(
    'definition_id: "srd2014.item.javelin"',
    'weapon: Some((1))',
    'distance_feet: 30',
    'enemy_ac: 5'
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
Write-Host "Prepared isolated 2014 thrown weapon playtest at $destinationPath"
