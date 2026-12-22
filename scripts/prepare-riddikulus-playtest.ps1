param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/riddikulus-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-scene-light-playtest.ps1") -Destination $Destination
$savePath = Join-Path ([System.IO.Path]::GetFullPath($Destination)) ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
foreach ($field in @("known_spells", "prepared_spells")) {
    $pattern = [regex]::new("(?m)^                    ${field}: \[\r?$")
    if ($pattern.Matches($save).Count -ne 2) { throw "The playtest spellbook structure changed." }
    $replacement = "                    ${field}: [" + [Environment]::NewLine + '                        "ww.spell.riddikulus",'
    $save = $pattern.Replace($save, [System.Text.RegularExpressions.MatchEvaluator]{ param($match) $replacement })
}
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))
Write-Host "Prepared the isolated Riddikulus playtest at $Destination"
