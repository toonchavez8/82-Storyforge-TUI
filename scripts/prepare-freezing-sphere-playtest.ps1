param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/freezing-sphere-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/srd-2024-wizard")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2024-wizard-chain-lightning.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
$savePath = Join-Path $destinationPath ".storyforge-save.ron"
Copy-Item -LiteralPath $fixture -Destination $savePath -Force

# The existing level-eleven fixture has one selected level-six spell in each
# character snapshot. Replace all four spell IDs so known and prepared lists agree.
$save = [System.IO.File]::ReadAllText($savePath)
$oldSpell = "srd2024.spell.chain-lightning"
$newSpell = "srd2024.spell.freezing-sphere"
$count = [regex]::Matches($save, [regex]::Escape($oldSpell)).Count
if ($count -ne 4) {
    throw "The level-eleven fixture no longer has four Chain Lightning references to replace."
}
$save = $save.Replace($oldSpell, $newSpell)
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))

Write-Host "Prepared the isolated level-eleven Freezing Sphere playtest at $destinationPath"
