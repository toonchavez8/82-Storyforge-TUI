param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/potion-foresight-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-cipher-foresight-playtest.ps1") -Destination $Destination
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$changes = @(
    @('            flags: {},', '            flags: {"academy.lab-permission": 1},'),
    @('                unique_items: {},', '                unique_items: {(1): (instance_id: (1), definition_id: "academy.item.brewing-kit", charges: None, quality: Standard, custom_name: None), (2): (instance_id: (2), definition_id: "academy.item.mending-tonic", charges: None, quality: Standard, custom_name: None)},'),
    @('                next_instance_id: 1,', '                next_instance_id: 3,')
)
foreach ($change in $changes) {
    if ([regex]::Matches($save, [regex]::Escape($change[0])).Count -ne 1) {
        throw "The Academy potion analysis fixture has changed."
    }
    $save = $save.Replace($change[0], $change[1])
}
$spellAnchor = '                        "ww.spell.accio",'
if ([regex]::Matches($save, [regex]::Escape($spellAnchor)).Count -ne 2) {
    throw "The Academy spell fixture has changed."
}
$save = $save.Replace($spellAnchor, $spellAnchor + [Environment]::NewLine + '                        "ww.spell.specialis-revelio",')
$recipeFixture = Join-Path $PSScriptRoot "../crates/storyforge-content/tests/fixtures/academy-potion-analysis.ron"
Copy-Item -LiteralPath $recipeFixture -Destination (Join-Path $destinationPath "recipes.ron") -Force
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))
Write-Host "The playtest includes an unknown tonic recipe, its potion, a Brewing Kit, and laboratory access."
