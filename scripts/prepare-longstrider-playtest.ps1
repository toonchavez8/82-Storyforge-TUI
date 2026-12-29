param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/longstrider-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/srd-2024-wizard")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2024-wizard-level-three-spells.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
$savePath = Join-Path $destinationPath ".storyforge-save.ron"
Copy-Item -LiteralPath $fixture -Destination $savePath -Force

# Replace the fixture's prepared Fireball references with Longstrider so its
# creation draft and active character continue to agree on the selected spell.
$save = [System.IO.File]::ReadAllText($savePath)
$oldSpell = "srd2024.spell.fireball"
$newSpell = "srd2024.spell.longstrider"
$count = [regex]::Matches($save, [regex]::Escape($oldSpell)).Count
if ($count -ne 4) {
    throw "The level-three fixture no longer has four Fireball references to replace."
}
$save = $save.Replace($oldSpell, $newSpell)
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))

Write-Host "Prepared the isolated 2024 Longstrider playtest at $destinationPath"
