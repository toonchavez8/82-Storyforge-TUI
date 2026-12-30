param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/crinus-muto-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-scene-light-playtest.ps1") -Destination $Destination
$savePath = Join-Path ([System.IO.Path]::GetFullPath($Destination)) ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$cantrips = [regex]::new('(?m)^                    known_cantrips: \[\r?$')
if ($cantrips.Matches($save).Count -ne 1) { throw "The playtest save structure changed." }
$save = $cantrips.Replace($save, ('                    known_cantrips: [' + [Environment]::NewLine + '                        "ww.spell.crinus-muto",'), 1)
$known = [regex]::new('(?m)^                    known_spells: \[\r?\n                        "ww.spell.lumos",\r?$')
if ($known.Matches($save).Count -ne 1) { throw "The playtest spellbook structure changed." }
$save = $known.Replace($save, ('                    known_spells: [' + [Environment]::NewLine + '                        "ww.spell.crinus-muto",' + [Environment]::NewLine + '                        "ww.spell.lumos",'), 1)
$features = [regex]::new('(?m)^                features: \[\r?$')
if ($features.Matches($save).Count -ne 1) { throw "The playtest feature list changed." }
$save = $features.Replace($save, ('                features: [' + [Environment]::NewLine + '                    "ww.feature.feat.keen-mind",'), 1)
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))
Write-Host "Prepared the isolated Crinus Muto and Keen Mind playtest at $Destination"
