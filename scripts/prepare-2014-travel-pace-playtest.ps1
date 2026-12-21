param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2014-travel-pace-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/srd-2014-wizard")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
Copy-Item -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2014-travel-world.ron") -Destination (Join-Path $destinationPath "world.ron")
Copy-Item -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2014-travel-watch.ron") -Destination (Join-Path $destinationPath "scenes/road-watch.ron")
Copy-Item -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2014-travel-stealth-result.ron") -Destination (Join-Path $destinationPath "scenes/quiet-passage.ron")
Write-Host "Prepared isolated 2014 travel pace playtest at $destinationPath"
