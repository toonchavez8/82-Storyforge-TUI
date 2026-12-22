param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/densaugeo-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-scene-light-playtest.ps1") -Destination $Destination
$savePath = Join-Path ([System.IO.Path]::GetFullPath($Destination)) ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$known = [regex]::new('(?m)^                    known_spells: \[\r?\n                        "ww.spell.lumos",\r?$')
if ($known.Matches($save).Count -ne 1) { throw "The playtest spellbook structure changed." }
$save = $known.Replace($save, ('                    known_spells: [' + [Environment]::NewLine + '                        "ww.spell.densaugeo",' + [Environment]::NewLine + '                        "ww.spell.lumos",'), 1)
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))
Write-Host "Prepared the isolated Densaugeo playtest at $Destination"
