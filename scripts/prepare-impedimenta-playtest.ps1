<#
.SYNOPSIS
Prepares an isolated Academy save for the Guide 13 Impedimenta playtest.

.DESCRIPTION
Reuses the Academy duel save setup, adds Impedimenta in place of the temporary
fixture spell, and configures the opponent's Wisdom saves for reliable failure
or success. The destination must not already exist.
#>
param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/impedimenta-playtest"),
    [ValidateRange(-20, 20)]
    [int]$WisdomSaveModifier = -20
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

# The Incarcerous preparer owns the shared save and fingerprint setup.
& (Join-Path $PSScriptRoot "prepare-incarcerous-playtest.ps1") `
    -Destination $destinationPath -StrengthSaveModifier -20 6>$null

function Set-UniquePlaytestText([string]$Text, [string]$Pattern, [string]$Replacement) {
    # Fail closed if the authored practice encounter changes around a field.
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne 1) {
        throw "The Impedimenta playtest structure changed at $Pattern."
    }
    return $expression.Replace($Text, $Replacement, 1)
}

$scenePath = Join-Path $destinationPath "scenes/route-found.ron"
$scene = [System.IO.File]::ReadAllText($scenePath)
$wisdomSaveModifiers = '{"core.ability.dexterity": 2, "core.ability.wisdom": ' + $WisdomSaveModifier.ToString([System.Globalization.CultureInfo]::InvariantCulture) + '}'
$scene = Set-UniquePlaytestText $scene '(?s)(id: "practice-ring".*?enemy_saving_throw_modifiers: )\{[^}]*\}' ('${1}' + $wisdomSaveModifiers)
[System.IO.File]::WriteAllText($scenePath, $scene)

$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$spellPattern = [regex]::new('"ww\.spell\.incarcerous"')
if ($spellPattern.Matches($save).Count -ne 2) {
    throw "Expected the isolated save's two known-spell snapshots to include Incarcerous."
}
$save = $spellPattern.Replace($save, '"ww.spell.impedimenta"')

# Doctor fingerprints describe pack content, so temporarily hide the stale save
# while it calculates the identity after the encounter fixture was changed.
$parkedSavePath = Join-Path $destinationPath ".impedimenta-save-pending.ron"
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

Write-Host "Prepared isolated Impedimenta playtest at $destinationPath"
Write-Host "Validate: cargo run -p storyforge-tui --locked -- validate --pack `"$destinationPath`" --strict"
Write-Host "Play: cargo run -p storyforge-tui --locked -- play --pack `"$destinationPath`""
Write-Host "At Route Found, enter the practice ring. In combat, open the spellbook, select Impedimenta, and cast. Verify the initial Wisdom save, the end-of-turn save, and condition persistence after resuming."
Write-Host "Use -WisdomSaveModifier 20 to force a successful initial Wisdom save; the default -20 forces failure."
