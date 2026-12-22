param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2014-defense-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-2014-shield-playtest.ps1") -Destination $Destination
$savePath = Join-Path ([System.IO.Path]::GetFullPath($Destination)) ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$weapon = 'definition_id: "srd2014.item.greatsword"'
if ([regex]::Matches($save, [regex]::Escape($weapon)).Count -ne 1) {
    throw "The Defense playtest inventory changed."
}
$save = $save.Replace($weapon, 'definition_id: "srd2014.item.leather-armor"')
[System.IO.File]::WriteAllText($savePath, $save)
Write-Host "Prepared the Defense playtest at $Destination"
