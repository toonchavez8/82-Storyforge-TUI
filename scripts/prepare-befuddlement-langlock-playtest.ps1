param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/befuddlement-langlock-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-befuddlement-dispel-playtest.ps1") -Destination $Destination

$savePath = Join-Path ([System.IO.Path]::GetFullPath($Destination)) ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$spells = [regex]::new('(?m)^([ \t]*)"ww\.spell\.finite-incantatem",')
if ($spells.Matches($save).Count -ne 4) { throw "The spell lists changed." }
$save = $spells.Replace($save, ('${0}' + [Environment]::NewLine + '${1}"ww.spell.langlock",'))
$setup = [regex]::new('(?m)^                    escape_dc: 10,')
if ($setup.Matches($save).Count -ne 1) { throw "The duel setup changed." }
$replacement = '                    enemy_spell_action: Some((spell: "ww.spell.impedimenta", cast_level: 5, caster_level: 5, save_dc: 18, directly_targeted: [Player])),' +
    [Environment]::NewLine + '                    escape_dc: 10,'
$save = $setup.Replace($save, [System.Text.RegularExpressions.MatchEvaluator]{ param($match) $replacement }, 1)
[System.IO.File]::WriteAllText($savePath, $save)
Write-Host "Prepared isolated Befuddlement and Langlock playtest at $Destination"
