param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2014-fighter-creation-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/srd-2014-wizard")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

New-Item -ItemType Directory -Path $destinationPath | Out-Null
foreach ($name in @("campaign.toml", "creation.ron", "world.ron", "ruleset", "scenes")) {
    Copy-Item -LiteralPath (Join-Path $source $name) -Destination $destinationPath -Recurse
}
Write-Host "Prepared a fresh Fighter creation playtest at $destinationPath"
