param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2014-level-three-spells-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/srd-2014-wizard")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2014-wizard-level-three-spells.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
Copy-Item -LiteralPath $fixture -Destination (Join-Path $destinationPath ".storyforge-save.ron") -Force
Write-Host "Prepared isolated level-three Wizard playtest at $destinationPath"
