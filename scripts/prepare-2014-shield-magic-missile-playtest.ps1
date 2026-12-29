param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2014-shield-magic-missile-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-2014-shield-playtest.ps1") -Destination $Destination

$packPath = [System.IO.Path]::GetFullPath($Destination)
$scenePath = Join-Path $packPath "scenes/arrival.ron"
$scene = [System.IO.File]::ReadAllText($scenePath)
$enemyDamage = '            enemy_damage:'
if ([regex]::Matches($scene, [regex]::Escape($enemyDamage)).Count -ne 1) {
    throw "The practice-circle encounter structure changed."
}
$enemySpell = '            enemy_spell_action: Some((spell: "srd2014.spell.magic-missile", cast_level: 1, caster_level: 1, save_dc: 12, directly_targeted: [Player])),' + [Environment]::NewLine + $enemyDamage
$scene = $scene.Replace($enemyDamage, $enemySpell)
[System.IO.File]::WriteAllText($scenePath, $scene)

# The copied scene is a local authored test fixture, so its save starts at the
# fixture's current content identity instead of claiming an older pack hash.
$savePath = Join-Path $packPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$saveChanges = @(
    @('campaign_version: "0.1.0"', 'campaign_version: "0.1.2"'),
    @('ruleset_version: "0.1.23"', 'ruleset_version: "0.1.41"'),
    @('e0ad7587f1c0c16586b68537c598fe5fe884634dca10fc94ad5e2d0cc96fc8ba', '87cb8b95f031e4b4ca955e33046d03e3de16edae600b7d8720bd9dcf80a3574d'),
    @('5cbfb206e7c881b26b7ab5b237e44213d5f34e332ecec8e7e4e8414c2b390558', 'e1d63febc9cd169017dde8155e58851d6d82129efc6792507395f87b40198fc7')
)
foreach ($change in $saveChanges) {
    if (!$save.Contains($change[0])) { throw "The Shield playtest save identity changed." }
    $save = $save.Replace($change[0], $change[1])
}
[System.IO.File]::WriteAllText($savePath, $save)

Write-Host "Prepared isolated Shield versus Magic Missile playtest at $Destination"
