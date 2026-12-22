param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/crafting-foresight-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-cipher-foresight-playtest.ps1") -Destination $Destination
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$changes = @(
    @('                stacks: {},', '                stacks: {"academy.item.clean-water": 2, "academy.item.common-herb": 2},'),
    @('                unique_items: {},', '                unique_items: {(1): (instance_id: (1), definition_id: "academy.item.brewing-kit", charges: None, quality: Standard, custom_name: None)},'),
    @('                next_instance_id: 1,', '                next_instance_id: 2,'),
    @('known_recipes: [],', 'known_recipes: ["academy.recipe.mending-tonic"],')
)
foreach ($change in $changes) {
    if ([regex]::Matches($save, [regex]::Escape($change[0])).Count -ne 1) {
        throw "The Academy crafting fixture has changed."
    }
    $save = $save.Replace($change[0], $change[1])
}
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))
Write-Host "The playtest includes a Brewing Kit, two ingredient sets, and the Mending Tonic recipe."
