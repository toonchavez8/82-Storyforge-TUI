param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/companion-retrieval-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/shattered-observatory")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$scene = [System.IO.File]::ReadAllText((Join-Path $source "scenes/floor.ron"))
$changes = @(
    @('The trapped groundskeeper can also be released.', 'The supply cache must also be recovered.'),
    @('title: "Release the groundskeeper"', 'title: "Recover the rations"'),
    @('title: "Protect the groundskeeper", required: false', 'title: "Recover the rations", required: true'),
    @('DisableInteractable("observatory.interaction.groundskeeper")', 'RetrieveItem(interactable: "observatory.interaction.groundskeeper", item: "core.item.rations")'),
    @('rounds: 3, stopped_by: "observatory.objective.mirror-two"', 'rounds: 6, stopped_by: "observatory.objective.mirror-two"')
)
foreach ($change in $changes) {
    if ($scene.IndexOf($change[0]) -lt 0 -or $scene.IndexOf($change[0]) -ne $scene.LastIndexOf($change[0])) {
        throw "The Observatory retrieval setup has changed."
    }
    $scene = $scene.Replace($change[0], $change[1])
}

$companions = [System.IO.File]::ReadAllText((Join-Path $source "companions.ron"))
$anchor = "movement_feet: 30,"
if ($companions.IndexOf($anchor) -lt 0 -or $companions.IndexOf($anchor) -ne $companions.LastIndexOf($anchor)) {
    throw "The Observatory companion definition has changed."
}
$companions = $companions.Replace($anchor, "$anchor inventory: (stacks: {}, unique_items: {}, quest_items: [], capacity_slots: 2, next_instance_id: 1),")

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
$encoding = [System.Text.UTF8Encoding]::new($false)
[System.IO.File]::WriteAllText((Join-Path $destinationPath "scenes/floor.ron"), $scene, $encoding)
[System.IO.File]::WriteAllText((Join-Path $destinationPath "companions.ron"), $companions, $encoding)
Write-Host "Prepared isolated companion retrieval playtest at $destinationPath"
