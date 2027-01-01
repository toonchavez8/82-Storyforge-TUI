<#
.SYNOPSIS
Prepares a level-five Academy save for the Guide 13 Accelerated Recovery playtest.

.DESCRIPTION
Moves the disposable character to Healing School, grants enough experience for
the level-six choice, adds Episkey to the known spell list, and lowers current
HP. The TUI level-up flow must select Accelerated Recovery before the spell
check. The destination must not already exist.
#>
param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/accelerated-recovery-playtest"),
    [ValidateRange(1, 100)]
    [int]$CurrentHitPoints = 5,
    [ValidateRange(1, 60)]
    [int]$RecoveryPartnerHitPoints = 40
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

# Reuse the established Academy save identity, then customize only its character.
& (Join-Path $PSScriptRoot "prepare-incarcerous-playtest.ps1") `
    -Destination $destinationPath -StrengthSaveModifier -20 6>$null

function Replace-ExpectedPlaytestText([string]$Text, [string]$Pattern, [string]$Replacement, [int]$ExpectedMatches = 1) {
    # Check every authored field before editing so fixture drift fails loudly.
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne $ExpectedMatches) {
        throw "The Accelerated Recovery playtest structure changed at $Pattern."
    }
    return $expression.Replace($Text, $Replacement)
}

$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
# Keep the sheet's score and the rules engine's separately stored ability in sync.
$save = Replace-ExpectedPlaytestText $save '(?m)^([ \t]*)charisma: 8,' '${1}charisma: 10,' 3
$save = Replace-ExpectedPlaytestText $save '"core\.ability\.charisma": 9,' '"core.ability.charisma": 10,'
$save = Replace-ExpectedPlaytestText $save '"ww\.spell\.incarcerous"' '"ww.spell.episkey"' 2
$save = Replace-ExpectedPlaytestText $save '(?s)(player_character: Some\(.*?study_interest: )"ww\.school\.charms"' '${1}"ww.school.healing"'
$save = Replace-ExpectedPlaytestText $save '(?s)(selections: \{.*?"ww\.category\.school": \[\s*)"ww\.school\.charms"' '${1}"ww.school.healing"' 2
$save = Replace-ExpectedPlaytestText $save '"ww\.school\.charms"' '"ww.school.healing"' 2
$save = Replace-ExpectedPlaytestText $save '"ww\.school_feature\.charms\.called-shot"' '"ww.school_feature.healing.unshakable-nerves"' 4
$save = Replace-ExpectedPlaytestText $save '"ww\.feature\.school\.charms\.called-shot"' '"ww.feature.school.healing.unshakable-nerves"' 3
$save = Replace-ExpectedPlaytestText $save '(?m)^[ \t]*"ww\.spell\.locomotor",\r?\n' '' 2
$save = Replace-ExpectedPlaytestText $save '(?m)^                experience: 6500,' '                experience: 14000,' 2
$save = Replace-ExpectedPlaytestText $save '(?m)^                hp: 49,' ('                hp: ' + $CurrentHitPoints.ToString([System.Globalization.CultureInfo]::InvariantCulture) + ',')
$save = Replace-ExpectedPlaytestText $save '(?s)("core\.resource\.hit_points": \(\s*current: )49,' ('${1}' + $CurrentHitPoints.ToString([System.Globalization.CultureInfo]::InvariantCulture) + ',')

[System.IO.File]::WriteAllText($savePath, $save)

$scenePath = Join-Path $destinationPath "scenes/route-found.ron"
$scene = [System.IO.File]::ReadAllText($scenePath)
$scene = Replace-ExpectedPlaytestText $scene '(?s)(id: "recovery-practice".*?enemy_hp: )16,' ('${1}' + $RecoveryPartnerHitPoints.ToString([System.Globalization.CultureInfo]::InvariantCulture) + ',')
$scene = Replace-ExpectedPlaytestText $scene '(?s)(id: "recovery-practice".*?enemy_ac: 12,)' '${1} enemy_saving_throw_modifiers: {"core.ability.dexterity": -20},'
[System.IO.File]::WriteAllText($scenePath, $scene)

# Keep the copied save pinned to the exact disposable campaign fingerprint.
Push-Location $root
try {
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join [Environment]::NewLine
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the Accelerated Recovery fixture." }
} finally {
    Pop-Location
}
$fingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
if (!$fingerprint) { throw "The Accelerated Recovery campaign fingerprint could not be read." }
$save = [System.IO.File]::ReadAllText($savePath)
$save = Replace-ExpectedPlaytestText $save '(?m)^    content_fingerprint: "[a-f0-9]+",' ('    content_fingerprint: "' + $fingerprint + '",')
[System.IO.File]::WriteAllText($savePath, $save)

Write-Host "Prepared Accelerated Recovery level-up fixture at $destinationPath"
Write-Host "Play: cargo run -p storyforge-tui --locked -- play --pack `"$destinationPath`" --transcript"
Write-Host "At Route Found, press u and complete level 6. Choose Accelerated Recovery in the level-6 Healing School feature step, then enter the practice ring. For a wounded-target check, cast Incendio at 3rd level, then cast Episkey with a 1st-level slot; the roll modifier should be +3. Repeat from a fresh copy and upcast Episkey to 2nd level; its modifier should be +4. Use a fresh copy without damaging the Recovery partner to verify its HP cap. Quit and resume each cast to check the feature and spell state are retained."
