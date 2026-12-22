param(
    [ValidateSet("RingMail", "ChainMail", "Splint", "Plate")]
    [string]$Armor = "Plate",
    [ValidateRange(3, 20)]
    [int]$Strength = 12,
    [ValidateRange(3, 20)]
    [int]$Dexterity = 18,
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2014-heavy-armor-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-2014-medium-armor-playtest.ps1") -Armor Hide -Dexterity $Dexterity -Destination $Destination
$armorIds = @{
    RingMail = "srd2014.item.ring-mail"
    ChainMail = "srd2014.item.chain-mail"
    Splint = "srd2014.item.splint"
    Plate = "srd2014.item.plate"
}
$savePath = Join-Path ([System.IO.Path]::GetFullPath($Destination)) ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
if ([regex]::Matches($save, 'definition_id: "srd2014.item.hide-armor"').Count -ne 1) {
    throw "The heavy armor playtest inventory changed."
}
$save = $save.Replace('definition_id: "srd2014.item.hide-armor"', ('definition_id: "' + $armorIds[$Armor] + '"'))
foreach ($original in @('strength: 13', '"core.ability.strength": 13')) {
    if ([regex]::Matches($save, [regex]::Escape($original)).Count -ne 1) {
        throw "The heavy armor playtest ability scores changed."
    }
    $save = $save.Replace($original, $original.Replace("13", [string]$Strength))
}
[System.IO.File]::WriteAllText($savePath, $save)
Write-Host "Prepared the $Armor playtest at $Destination"
