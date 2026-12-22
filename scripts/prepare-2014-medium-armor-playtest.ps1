param(
    [ValidateSet("Hide", "ChainShirt", "ScaleMail", "Breastplate", "HalfPlate")]
    [string]$Armor = "ScaleMail",
    [ValidateRange(3, 20)]
    [int]$Dexterity = 16,
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2014-medium-armor-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-2014-light-armor-playtest.ps1") -Armor Leather -Destination $Destination
$armorIds = @{
    Hide = "srd2014.item.hide-armor"
    ChainShirt = "srd2014.item.chain-shirt"
    ScaleMail = "srd2014.item.scale-mail"
    Breastplate = "srd2014.item.breastplate"
    HalfPlate = "srd2014.item.half-plate"
}
$savePath = Join-Path ([System.IO.Path]::GetFullPath($Destination)) ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
if ([regex]::Matches($save, 'definition_id: "srd2014.item.leather-armor"').Count -ne 1) {
    throw "The medium armor playtest inventory changed."
}
$save = $save.Replace('definition_id: "srd2014.item.leather-armor"', ('definition_id: "' + $armorIds[$Armor] + '"'))
foreach ($original in @('dexterity: 10', '"core.ability.dexterity": 10')) {
    if ([regex]::Matches($save, [regex]::Escape($original)).Count -ne 1) {
        throw "The medium armor playtest ability scores changed."
    }
    $save = $save.Replace($original, $original.Replace("10", [string]$Dexterity))
}
[System.IO.File]::WriteAllText($savePath, $save)
Write-Host "Prepared the $Armor playtest at $Destination"
