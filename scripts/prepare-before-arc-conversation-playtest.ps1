param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/before-arc-conversation-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/arc-demo")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}
$arcs = Get-Content -LiteralPath (Join-Path $source "arcs.ron") -Raw
$anchor = 'complete_when: [DecisionRecorded("arc.decision.charter")]'
if ($arcs.IndexOf($anchor) -lt 0 -or $arcs.IndexOf($anchor) -ne $arcs.LastIndexOf($anchor)) {
    throw "The Reconstruction arc setup has changed."
}
$arcs = $arcs.Replace($anchor, 'complete_when: [DecisionRecorded("arc.decision.charter"), ConversationStarted("arc.conversation.fracture")]')
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
foreach ($file in @("relationships", "companions")) {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot "fixtures/before-arc-$file.ron") -Destination (Join-Path $destinationPath "$file.ron")
}
Copy-Item -LiteralPath (Join-Path $PSScriptRoot "fixtures/before-arc-conversation-scene.ron") -Destination (Join-Path $destinationPath "scenes/keeper-briefing.ron")
[System.IO.File]::WriteAllText((Join-Path $destinationPath "arcs.ron"), $arcs, [System.Text.UTF8Encoding]::new($false))
Write-Host "Prepared isolated before-arc conversation playtest at $destinationPath"
