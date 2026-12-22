param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/dispel-magic-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/srd-2024-wizard")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2024-wizard-blur.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$save = [System.IO.File]::ReadAllText($fixture)
$blur = [regex]::new('(?m)^([ \t]*)"srd2024\.spell\.blur",')
if ($blur.Matches($save).Count -ne 4) {
    throw "The playtest fixture structure changed."
}
$save = $blur.Replace($save, ('${0}' + [Environment]::NewLine + '${1}"srd2024.spell.dispel-magic",'))
$prepared = [regex]::new('(?m)^(\s*prepared_spells: \[\r?\n)([ \t]*"srd2024\.spell\.blur",)')
if ($prepared.Matches($save).Count -ne 2) {
    throw "The playtest preparation structure changed."
}
$save = $prepared.Replace($save, ('${1}${2}' + [Environment]::NewLine + '                        "srd2024.spell.mage-armor",'))
# The fixture omits Shield so the practice attack does not interrupt the cast sequence.
$shield = [regex]::new('(?m)^[ \t]*"srd2024\.spell\.shield",\r?\n')
if ($shield.Matches($save).Count -ne 4) {
    throw "The playtest shield structure changed."
}
$save = $shield.Replace($save, '')

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath ".storyforge-save.ron"), $save)
Write-Host "Prepared isolated Dispel Magic playtest at $destinationPath"
