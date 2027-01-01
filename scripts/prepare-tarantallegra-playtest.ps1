<#
.SYNOPSIS
Prepares an isolated Academy save for the Guide 13 Tarantallegra playtest.

.DESCRIPTION
Builds on the isolated W&W duel fixture, replaces its added spell with
Tarantallegra, and forces the practice-ring attack and Wisdom-save outcomes to
be observable. The destination must not already exist.
#>
param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/tarantallegra-playtest"),
    [ValidateRange(-20, 20)]
    [int]$WisdomSaveModifier = -20
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

# Reuse the proven Academy save setup, then replace only its isolated spell and
# encounter fields so both playtest scripts agree on save compatibility rules.
& (Join-Path $PSScriptRoot "prepare-incarcerous-playtest.ps1") `
    -Destination $destinationPath -StrengthSaveModifier -20 6>$null

function Set-UniquePlaytestText([string]$Text, [string]$Pattern, [string]$Replacement) {
    # Fail closed if the authored practice encounter changes around a field.
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne 1) {
        throw "The Tarantallegra playtest structure changed at $Pattern."
    }
    return $expression.Replace($Text, $Replacement, 1)
}

$scenePath = Join-Path $destinationPath "scenes/route-found.ron"
$scene = [System.IO.File]::ReadAllText($scenePath)
$scene = Set-UniquePlaytestText $scene '(?s)(id: "practice-ring".*?enemy_ac: )12,' '${1}1,'
$wisdomSaveModifiers = '{"core.ability.dexterity": 2, "core.ability.wisdom": ' + $WisdomSaveModifier.ToString([System.Globalization.CultureInfo]::InvariantCulture) + '}'
$scene = Set-UniquePlaytestText $scene '(?s)(id: "practice-ring".*?enemy_saving_throw_modifiers: )\{[^}]*\}' ('${1}' + $wisdomSaveModifiers)
[System.IO.File]::WriteAllText($scenePath, $scene)

$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$spellPattern = [regex]::new('"ww\.spell\.incarcerous"')
if ($spellPattern.Matches($save).Count -ne 2) {
    throw "Expected the isolated save's two known-spell snapshots to include Incarcerous."
}
$save = $spellPattern.Replace($save, '"ww.spell.tarantallegra"')

Push-Location $root
$parkedSavePath = Join-Path $destinationPath ".tarantallegra-save-pending.ron"
Move-Item -LiteralPath $savePath -Destination $parkedSavePath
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

Write-Host "Prepared isolated Tarantallegra playtest at $destinationPath"
Write-Host "Validate: cargo run -p storyforge-tui --locked -- validate --pack `"$destinationPath`" --strict"
Write-Host "Play: cargo run -p storyforge-tui --locked -- play --pack `"$destinationPath`""
Write-Host "At Route Found, enter the practice ring. In combat, open the spellbook, select Tarantallegra, and cast. The opponent's guaranteed failed Wisdom save should spend its action; verify the 30 ft dance movement, then save and resume with the longer condition active."
Write-Host "Use -WisdomSaveModifier 20 to force the action save to succeed; the default -20 forces failure."
