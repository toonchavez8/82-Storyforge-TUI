param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/athlete-climbing-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/academy-demo")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$scene = Get-Content -LiteralPath (Join-Path $source "scenes/route-found.ron") -Raw
$pattern = [regex]::new('(?s)(encounter_id: "academy\.encounter\.rain-wraith",.*?movement: Some\(\()')
if ($pattern.Matches($scene).Count -ne 1) {
    throw "The Academy practice encounter could not be identified uniquely."
}
$scene = $pattern.Replace($scene, '${1}environment: Climbing, ', 1)
$attackPattern = [regex]::new('(?s)(encounter_id: "academy\.encounter\.rain-wraith",.*?enemy_attack_bonus: )2,')
if ($attackPattern.Matches($scene).Count -ne 1) {
    throw "The Academy practice attack bonus could not be identified uniquely."
}
$scene = $attackPattern.Replace($scene, '${1}-20,', 1)
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath "scenes/route-found.ron"),
    $scene,
    [System.Text.UTF8Encoding]::new($false)
)
Write-Host "Prepared isolated Academy climbing playtest at $destinationPath"
