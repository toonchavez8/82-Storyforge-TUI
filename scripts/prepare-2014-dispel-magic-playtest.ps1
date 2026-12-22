param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2014-dispel-magic-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/srd-2014-wizard")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2014-wizard-level-two-spells.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$save = [System.IO.File]::ReadAllText($fixture)
$armor = [regex]::new('(?m)^[ \t]*"srd2014\.spell\.mage-armor",\r?\n')
if ($armor.Matches($save).Count -ne 2) { throw "The spellbook fixture changed." }
$save = $armor.Replace($save, '')
$prepared = [regex]::new('(?m)^(\s*prepared_spells: \[\r?\n)(?:[ \t]*"srd2014\.spell\.[a-z-]+",\r?\n)+([ \t]*\])')
if ($prepared.Matches($save).Count -ne 2) { throw "The preparation fixture changed." }
$save = $prepared.Replace($save, ('${1}' + '                        "srd2014.spell.blur",' + [Environment]::NewLine + '                        "srd2014.spell.mage-armor",' + [Environment]::NewLine + '                        "srd2014.spell.dispel-magic",' + [Environment]::NewLine + '${2}'))
$blur = [regex]::new('(?m)^([ \t]*)"srd2014\.spell\.blur",')
if ($blur.Matches($save).Count -ne 4) { throw "The Blur fixture changed." }
$save = $blur.Replace($save, ('${0}' + [Environment]::NewLine + '${1}"srd2014.spell.mage-armor",' + [Environment]::NewLine + '${1}"srd2014.spell.dispel-magic",'))
# Keep the practice attack from opening a Shield reaction during the sequence.
$shield = [regex]::new('(?m)^[ \t]*"srd2014\.spell\.shield",\r?\n')
if ($shield.Matches($save).Count -ne 2) { throw "The Shield fixture changed." }
$save = $shield.Replace($save, '')

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath ".storyforge-save.ron"), $save)
Write-Host "Prepared isolated 2014 Dispel Magic playtest at $destinationPath"
