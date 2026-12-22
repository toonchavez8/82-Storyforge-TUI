param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2014-shield-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-2014-offhand-playtest.ps1") -Destination $Destination
$savePath = Join-Path ([System.IO.Path]::GetFullPath($Destination)) ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$changes = @(
    @('(2): (instance_id: (2), definition_id: "srd2014.item.shortsword"', '(2): (instance_id: (2), definition_id: "srd2014.item.shield"'),
    @('next_instance_id: 3,', 'next_instance_id: 4,')
)
foreach ($change in $changes) {
    if (!$save.Contains($change[0])) { throw "The shield playtest save structure changed." }
    $save = $save.Replace($change[0], $change[1])
}
$save = $save.Replace('unique_items: {(1):', 'unique_items: {(3): (instance_id: (3), definition_id: "srd2014.item.greatsword", charges: None, quality: Standard, custom_name: None), (1):')
if (!$save.Contains('definition_id: "srd2014.item.greatsword"')) { throw "The shield playtest inventory changed." }
[System.IO.File]::WriteAllText($savePath, $save)
Write-Host "Prepared the shield equipment playtest at $Destination"
