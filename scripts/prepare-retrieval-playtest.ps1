param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/retrieval-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/tactical-demo")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}
$scene = Get-Content -LiteralPath (Join-Path $source "scenes/courtyard.ron") -Raw
$changes = @(
    @('title: "Ward switch"', 'title: "Ward control cache"'),
    @('id: "tactics.objective.disable-ward", title: "Disable the ward"', 'id: "tactics.objective.retrieve-supplies", title: "Recover the ward supplies"'),
    @('DisableInteractable("tactics.interaction.ward-switch")', 'RetrieveItem(interactable: "tactics.interaction.ward-switch", item: "core.item.rations")')
)
foreach ($change in $changes) {
    if ($scene.IndexOf($change[0]) -lt 0 -or $scene.IndexOf($change[0]) -ne $scene.LastIndexOf($change[0])) {
        throw "The courtyard ward drill has changed."
    }
    $scene = $scene.Replace($change[0], $change[1])
}
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath "scenes/courtyard.ron"), $scene, [System.Text.UTF8Encoding]::new($false)
)
$manifestPath = Join-Path $destinationPath "campaign.toml"
$manifest = Get-Content -LiteralPath $manifestPath -Raw
if ($manifest.Contains("inventory-capacity")) { throw "The campaign already defines inventory capacity." }
[System.IO.File]::WriteAllText(
    $manifestPath, $manifest + "`n" + "inventory-capacity = 12`n", [System.Text.UTF8Encoding]::new($false)
)
Copy-Item -LiteralPath (Join-Path $PSScriptRoot "fixtures/tactical-courtyard-world.ron") -Destination (Join-Path $destinationPath "world.ron")
Write-Host "Prepared isolated retrieval playtest at $destinationPath"
