<#
.SYNOPSIS
Prepares an isolated Academy save for the Guide 13 Infirma Cerebra playtest.

.DESCRIPTION
Keeps Incarcerous as the follow-up saving-throw spell and adds Infirma Cerebra
to the known-spell lists. The opponent AC selects a deterministic hit or miss.
The destination must not already exist.
#>
param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/infirma-cerebra-playtest"),
    [ValidateRange(1, 30)]
    [int]$OpponentArmorClass = 1
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

# Reuse the isolated Academy save and its Incarcerous follow-up spell.
& (Join-Path $PSScriptRoot "prepare-incarcerous-playtest.ps1") `
    -Destination $destinationPath -StrengthSaveModifier -20 6>$null

function Set-UniquePlaytestText([string]$Text, [string]$Pattern, [string]$Replacement) {
    # Fail closed if the authored practice encounter changes around a field.
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne 1) {
        throw "The Infirma Cerebra playtest structure changed at $Pattern."
    }
    return $expression.Replace($Text, $Replacement, 1)
}

function Add-InfirmaCerebraToKnownSpells([string]$Text) {
    # Both the visible character sheet and rules aggregate store known spells.
    $expression = [regex]::new('(?s)(known_spells:\s*\[.*?)([ \t]*"ww\.spell\.incarcerous",)')
    if ($expression.Matches($Text).Count -ne 2) {
        throw "Expected both known-spell lists to include Incarcerous before Infirma Cerebra."
    }
    return $expression.Replace($Text, [System.Text.RegularExpressions.MatchEvaluator]{
        param($match)
        $indent = [regex]::Match($match.Groups[2].Value, '^[ \t]*').Value
        $match.Groups[1].Value + $match.Groups[2].Value + [Environment]::NewLine + $indent + '"ww.spell.infirma-cerebra",'
    })
}

$scenePath = Join-Path $destinationPath "scenes/route-found.ron"
$scene = [System.IO.File]::ReadAllText($scenePath)
$scene = Set-UniquePlaytestText $scene '(?s)(id: "practice-ring".*?enemy_ac: )12,' ('${1}' + $OpponentArmorClass.ToString([System.Globalization.CultureInfo]::InvariantCulture) + ',')
[System.IO.File]::WriteAllText($scenePath, $scene)

$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = Add-InfirmaCerebraToKnownSpells ([System.IO.File]::ReadAllText($savePath))

# Doctor fingerprints describe pack content, so temporarily hide the stale save
# while it calculates the identity after the encounter fixture was changed.
$parkedSavePath = Join-Path $destinationPath ".infirma-cerebra-save-pending.ron"
Move-Item -LiteralPath $savePath -Destination $parkedSavePath
Push-Location $root
try {
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join [Environment]::NewLine
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the isolated playtest pack." }
} finally {
    Pop-Location
    Move-Item -LiteralPath $parkedSavePath -Destination $savePath
}
$contentFingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
if (!$contentFingerprint) { throw "The isolated campaign fingerprint could not be read." }
$save = Set-UniquePlaytestText $save '(?m)^    content_fingerprint: "[a-f0-9]+",' ('    content_fingerprint: "' + $contentFingerprint + '",')
[System.IO.File]::WriteAllText($savePath, $save)

Write-Host "Prepared isolated Infirma Cerebra playtest at $destinationPath"
Write-Host "Validate: cargo run -p storyforge-tui --locked -- validate --pack `"$destinationPath`" --strict"
Write-Host "Play: cargo run -p storyforge-tui --locked -- play --pack `"$destinationPath`""
Write-Host "At Route Found, enter the practice ring. In combat, press p, select Infirma Cerebra, and cast. Then cast Incarcerous on the next turn to inspect its first-save d4 penalty and consumption."
Write-Host "Use -OpponentArmorClass 30 for a deterministic attack miss; the default AC 1 produces a hit with this fixture's fixed roll."
