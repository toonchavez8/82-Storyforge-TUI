param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/signature-spells-playtest")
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

# Both character records describe the synthetic level-20 fixture.
$save = Set-PlaytestValues $save '(?m)^([ \t]*)level: 5,' '${1}level: 20,'
$save = Set-PlaytestValues $save '(?m)^([ \t]*)experience: 6500,' '${1}experience: 500000,'
$save = Set-PlaytestValues $save '(?m)^([ \t]*)"srd2024\.spell\.ray-of-sickness",' ('${1}"srd2024.spell.ray-of-sickness",' + [Environment]::NewLine + '${1}"srd2024.spell.fireball",' + [Environment]::NewLine + '${1}"srd2024.spell.lightning-bolt",')

# The old save follows the normal exact-fingerprint migration on load.
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath ".storyforge-save.ron"), $save)
Write-Host "Prepared isolated level-20 Signature Spells playtest at $destinationPath"
