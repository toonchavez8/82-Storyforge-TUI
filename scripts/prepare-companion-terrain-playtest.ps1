param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/companion-terrain-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/social-demo")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$catalogPath = Join-Path $source "ruleset/catalog.ron"
$catalog = Get-Content -LiteralPath $catalogPath -Raw
$anchors = @('        (id: "srd2014.option.spell-sleep"', '        (id: "srd2014.spell.sleep"')
$replacements = [System.IO.File]::ReadAllLines((Join-Path $PSScriptRoot "fixtures/companion-frost-path.ron"))
if ($replacements.Count -ne $anchors.Count) { throw "The Frost Path fixture has changed." }
for ($index = 0; $index -lt $anchors.Count; $index++) {
    $anchor = $anchors[$index]
    $pattern = '(?m)^' + [regex]::Escape($anchor) + '[^\r\n]*'
    if ([regex]::Matches($catalog, $pattern).Count -ne 1) { throw "The social spell catalog has changed." }
    $replacement = $replacements[$index]
    $catalog = [regex]::Replace($catalog, $pattern, [System.Text.RegularExpressions.MatchEvaluator]{ param($match) $replacement })
}
$catalog = $catalog.Replace('"srd2014.option.spell-sleep"', '"lantern.option.frost-path"')
$catalog = $catalog.Replace('"srd2014.spell.sleep"', '"lantern.spell.frost-path"')
$scene = Get-Content -LiteralPath (Join-Path $source "scenes/yard.ron") -Raw
if ([regex]::Matches($scene, 'enemy_speed_feet: 30').Count -ne 1) {
    throw "The social practice circle has changed."
}
$scene = $scene.Replace('enemy_speed_feet: 30', 'enemy_speed_feet: 0')

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath "ruleset/catalog.ron"), $catalog, [System.Text.UTF8Encoding]::new($false)
)
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath "scenes/yard.ron"), $scene, [System.Text.UTF8Encoding]::new($false)
)
Write-Host "Prepared isolated companion terrain playtest at $destinationPath"
