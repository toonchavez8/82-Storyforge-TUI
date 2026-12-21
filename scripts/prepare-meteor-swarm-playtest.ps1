param(
    [ValidateSet("2014", "2024")]
    [string]$Edition = "2024",
    [string]$Destination = ""
)

$ErrorActionPreference = "Stop"
if ([string]::IsNullOrEmpty($Destination)) {
    $Destination = Join-Path $PSScriptRoot "../target/$Edition-meteor-swarm-playtest"
}
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/srd-$Edition-wizard")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd$Edition-wizard-meteor-swarm.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
Copy-Item -LiteralPath $fixture -Destination (Join-Path $destinationPath ".storyforge-save.ron")
Write-Host "Prepared isolated Meteor Swarm playtest at $destinationPath"
