param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/cipher-revelio-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/academy-demo")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/academy-revelio-cipher.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
Copy-Item -LiteralPath $fixture -Destination (Join-Path $destinationPath ".storyforge-save.ron")
Write-Host "Prepared isolated Revelio playtest at $destinationPath"
