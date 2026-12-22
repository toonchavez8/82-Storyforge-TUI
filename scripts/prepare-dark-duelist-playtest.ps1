param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/dark-duelist-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-keen-mind-hints-playtest.ps1") -Destination $Destination
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$featurePattern = [regex]::new('(?m)^                features: \[')
if ($featurePattern.Matches($save).Count -ne 1) { throw "The character feature list changed." }
$save = $featurePattern.Replace($save, ('                features: [' + [Environment]::NewLine + '                    "ww.feature.school.jinxes.dark-duelist",'), 1)
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))

$scenePath = Join-Path $destinationPath "scenes/route-found.ron"
$scene = [System.IO.File]::ReadAllText($scenePath)
$spellPattern = [regex]::new('enemy_spell_action: Some\(\(spell: "ww.spell.impedimenta", cast_level: 3')
if ($spellPattern.Matches($scene).Count -ne 1) { throw "The practice spell changed." }
$scene = $spellPattern.Replace($scene, 'enemy_spell_action: Some((spell: "ww.spell.incendio", cast_level: 3', 1)
$labelPattern = [regex]::new('Practice against an echo that casts Impedimenta\.')
if ($labelPattern.Matches($scene).Count -ne 1) { throw "The practice route changed." }
$scene = $labelPattern.Replace($scene, 'Practice against an echo that casts Incendio.', 1)
$scene = $scene.Replace('enemy_name: "Impediment Echo"', 'enemy_name: "Incendio Echo"')
$scene = $scene.Replace('label: "Impediment Echo damage"', 'label: "Incendio Echo damage"')
[System.IO.File]::WriteAllText($scenePath, $scene, [System.Text.UTF8Encoding]::new($false))

Push-Location (Join-Path $PSScriptRoot "..")
try {
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join [Environment]::NewLine
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the isolated pack." }
    $fingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
    $contentPattern = [regex]::new('(?m)^    content_fingerprint: "[a-f0-9]{64}",')
    if (!$fingerprint -or $contentPattern.Matches($save).Count -ne 1) { throw "The save fingerprint changed." }
    $save = $contentPattern.Replace($save, ('    content_fingerprint: "' + $fingerprint + '",'), 1)
    [System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))
} finally {
    Pop-Location
}
Write-Host "Prepared the isolated Dark Duelist playtest at $destinationPath"
