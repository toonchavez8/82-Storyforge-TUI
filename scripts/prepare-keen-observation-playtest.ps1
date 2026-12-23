param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/keen-observation-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-scene-light-playtest.ps1") -Destination $Destination

$savePath = Join-Path ([System.IO.Path]::GetFullPath($Destination)) ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$pattern = [regex]::new('(?m)^                    "ww\.feature\.willpower\.spell-deflection",')
if ($pattern.Matches($save).Count -ne 1) {
    throw "The playtest character's feature list changed."
}
$replacement = '                    "ww.feature.willpower.spell-deflection",' +
    [Environment]::NewLine + '                    "ww.feature.feat.keen-mind",'
$save = $pattern.Replace($save, [System.Text.RegularExpressions.MatchEvaluator]{ param($match) $replacement }, 1)
[System.IO.File]::WriteAllText($savePath, $save)
Write-Host "Prepared isolated Keen Mind observation playtest at $Destination"
