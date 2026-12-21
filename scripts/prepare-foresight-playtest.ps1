param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/foresight-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/academy-demo")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$catalogPath = Join-Path $source "ruleset/catalog.ron"
$catalog = [System.IO.File]::ReadAllText($catalogPath)
$marker = 'PreventSurpriseWhileConscious])'
if ([regex]::Matches($catalog, [regex]::Escape($marker)).Count -ne 1) {
    throw "The Sensing Danger feature could not be identified uniquely."
}
$catalog = $catalog.Replace($marker, 'PreventSurpriseWhileConscious, GrantForesight(classes: ["ww.casting.willpower", "ww.casting.technique", "ww.casting.intellect"], rolls: 2, improved_at_level: 10, improved_rolls: 3)])')
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath "ruleset/catalog.ron"),
    $catalog,
    [System.Text.UTF8Encoding]::new($false)
)
Write-Host "Prepared isolated Foresight playtest at $destinationPath"
Write-Host "This copy grants Foresight with Sensing Danger for early testing."
