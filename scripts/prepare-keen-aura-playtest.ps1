param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/keen-aura-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-keen-observation-playtest.ps1") -Destination $Destination

$savePath = Join-Path ([System.IO.Path]::GetFullPath($Destination)) ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$pattern = [regex]::new('(?m)^                    "ww\.feature\.feat\.keen-mind",')
if ($pattern.Matches($save).Count -ne 1) {
    throw "The playtest character's feature list changed."
}
$replacement = (
    '                    "ww.feature.feat.keen-mind",' + [Environment]::NewLine +
    '                    "ww.feature.feat.detecting-traces",'
)
$save = $pattern.Replace($save, [System.Text.RegularExpressions.MatchEvaluator]{ param($match) $replacement }, 1)
[System.IO.File]::WriteAllText($savePath, $save)
Write-Host "Prepared isolated Keen Mind aura playtest at $Destination"
