param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/escape-ai-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/shattered-observatory")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$scene = Get-Content -LiteralPath (Join-Path $source "scenes/floor.ron") -Raw
$goalDefinition = (Get-Content -LiteralPath (Join-Path $PSScriptRoot "fixtures/observatory-escape-goal.ron") -Raw).Trim()
$goalsAnchor = "ai_goals: ["
$speedAnchor = "enemy_speed_feet: 0"
foreach ($anchor in @($goalsAnchor, $speedAnchor, "escape_dc: 12")) {
    if ($scene.IndexOf($anchor) -lt 0 -or $scene.IndexOf($anchor) -ne $scene.LastIndexOf($anchor)) {
        throw "The Observatory floor setup has changed."
    }
}
$scene = $scene.Replace($goalsAnchor, "$goalsAnchor`n$goalDefinition")
$scene = $scene.Replace($speedAnchor, "enemy_speed_feet: 15")
$scene = $scene.Replace("escape_dc: 12", "escape_dc: 100")
$scene = $scene.Replace($goalsAnchor, 'opponent_escape_target: Some("observatory.scene.entry"), ' + $goalsAnchor)
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath "scenes/floor.ron"),
    $scene,
    [System.Text.UTF8Encoding]::new($false)
)
Write-Host "Prepared isolated escape AI playtest at $destinationPath"
