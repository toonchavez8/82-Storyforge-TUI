param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/foresight-playtest"),
    [switch]$Stealth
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
if ($Stealth) {
    $scenePath = Join-Path $destinationPath "scenes/arrival.ron"
    $scene = [System.IO.File]::ReadAllText($scenePath)
    $start = $scene.IndexOf('id: "search_route"', [System.StringComparison]::Ordinal)
    $end = $scene.IndexOf('id: "follow_bell"', [System.StringComparison]::Ordinal)
    if ($start -lt 0 -or $end -le $start) {
        throw "The route choice could not be identified."
    }
    $choice = $scene.Substring($start, $end - $start)
    $marker = 'dc: 12,'
    if ([regex]::Matches($choice, [regex]::Escape($marker)).Count -ne 1) {
        throw "The route check could not be identified uniquely."
    }
    $choice = $choice.Replace('Search for another route.', 'Slip toward the service stair.')
    $choice = $choice.Replace('ability: Intelligence,', 'ability: Dexterity,')
    $choice = $choice.Replace('ww.skill.investigation', 'ww.skill.stealth')
    $choice = $choice.Replace('mode: Advantage,', 'mode: Normal,')
    $choice = $choice.Replace($marker, "$marker`n                    stealth: Some((partial_target: `"academy.scene.signal-discovered`")),")
    $scene = $scene.Substring(0, $start) + $choice + $scene.Substring($end)
    [System.IO.File]::WriteAllText($scenePath, $scene, [System.Text.UTF8Encoding]::new($false))
}
Write-Host "Prepared isolated Foresight playtest at $destinationPath"
Write-Host "This copy grants Foresight with Sensing Danger for early testing."
