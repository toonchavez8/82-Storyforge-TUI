param(
    [ValidateSet("2014", "2024")]
    [string]$Edition = "2014",
    [string]$Destination = (Join-Path $PSScriptRoot "../target/acid-arrow-playtest")
)

$ErrorActionPreference = "Stop"
$campaignName = "srd-$Edition-wizard"
$fixtureName = "srd$Edition-wizard-level-three-spells.ron"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/$campaignName")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/$fixtureName")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
$savePath = Join-Path $destinationPath ".storyforge-save.ron"
Copy-Item -LiteralPath $fixture -Destination $savePath -Force

# The level-three fixture holds a prepared Fireball in both its active
# character and creation draft. Replace those IDs in this disposable save so
# the terminal can exercise Acid Arrow without changing the source fixture.
$save = [System.IO.File]::ReadAllText($savePath)
$oldSpell = "srd$Edition.spell.fireball"
$newSpell = "srd$Edition.spell.acid-arrow"
if ([regex]::Matches($save, [regex]::Escape($oldSpell)).Count -ne 4) {
    throw "The $Edition level-three fixture no longer contains the expected Fireball selections."
}
$save = $save.Replace($oldSpell, $newSpell)
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))

Write-Host "Prepared the isolated $Edition Acid Arrow playtest at $destinationPath"
