param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/spell-mastery-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/srd-2024-wizard")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2024-wizard-memorize.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$save = [System.IO.File]::ReadAllText($fixture)
function Set-PlaytestValues([string]$Text, [string]$Pattern, [string]$Replacement) {
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne 2) {
        throw "The playtest fixture structure changed at $Pattern."
    }
    return $expression.Replace($Text, $Replacement)
}

# Both the legacy and ruleset-aware character records describe this fixture.
$save = Set-PlaytestValues $save '(?m)^([ \t]*)level: 5,' '${1}level: 18,'
$save = Set-PlaytestValues $save '(?m)^([ \t]*)experience: 6500,' '${1}experience: 400000,'
$save = Set-PlaytestValues $save '(?m)^([ \t]*)"srd2024\.spell\.ray-of-sickness",' ('${1}"srd2024.spell.ray-of-sickness",' + [Environment]::NewLine + '${1}"srd2024.spell.blur",')

# The old save is migrated through the normal exact-fingerprint path on load.
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath ".storyforge-save.ron"), $save)
Write-Host "Prepared isolated level-18 Spell Mastery playtest at $destinationPath"
