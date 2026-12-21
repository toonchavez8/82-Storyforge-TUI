param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/intimidation-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/shattered-observatory")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}
$scene = [System.IO.File]::ReadAllText((Join-Path $source "scenes/high.ron"))
$anchor = "loss_per_hit_point: 1,"
if ($scene.IndexOf($anchor, [StringComparison]::Ordinal) -lt 0 -or
    $scene.IndexOf($anchor, [StringComparison]::Ordinal) -ne $scene.LastIndexOf($anchor, [StringComparison]::Ordinal)) {
    throw "The Observatory morale definition could not be located uniquely."
}
$updated = $scene.Replace($anchor, 'loss_per_hit_point: 1, intimidation: Some((ability: Charisma, skill: Some("srd2014.skill.intimidation"), dc: 1, loss: 6)),')
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath "scenes/high.ron"), $updated, [System.Text.UTF8Encoding]::new($false))
Write-Host "Prepared isolated intimidation playtest at $destinationPath"
