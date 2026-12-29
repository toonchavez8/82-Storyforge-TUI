param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/beast-whisperer-identical-playtest")
)

$ErrorActionPreference = "Stop"
# Reuse the disposable single-beast fixture so the shipped Academy files stay untouched.
& (Join-Path $PSScriptRoot "prepare-beast-whisperer-playtest.ps1") -Destination $Destination
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$scenePath = Join-Path $destinationPath "scenes/route-found.ron"
$scene = [System.IO.File]::ReadAllText($scenePath)

$primary = '                    opponent: Some((kind: Beast, distance_feet: 30, visible: true, magical_resistance: false, size: Some(Medium), on_ground: Some(true))),'
if ([regex]::Matches($scene, [regex]::Escape($primary)).Count -ne 1) {
    throw "The isolated practice-beast encounter changed."
}
# Identity is authored explicitly; matching creature names or kinds never joins beasts.
$additional = @'
                    additional_opponents: [(id: OpponentId(74), name: "Second practice beast", hit_points: 50, armor_class: 1, attack: (attack_bonus: -20, damage: (label: "practice beast damage", dice: [(count: 1, sides: 4)], modifier: 0, mode: Normal, drop_lowest: 0, drop_highest: 0, d20_floor: None)), movement_speed_feet: 0, attack_range_feet: 5, position_feet: 5, targeting: (kind: Beast, distance_feet: 5, visible: true, hostile: true, attracted_to_character: false, magical_resistance: false, size: Some(Medium), on_ground: Some(true)), saving_throw_modifiers: {}, identical_to: Some(Enemy))],
'@
$scene = $scene.Replace($primary, ($primary + [Environment]::NewLine + $additional.TrimEnd()))
[System.IO.File]::WriteAllText($scenePath, $scene, [System.Text.UTF8Encoding]::new($false))

Push-Location (Join-Path $PSScriptRoot "..")
try {
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join [Environment]::NewLine
    if ($LASTEXITCODE -ne 0) { throw "Could not validate the isolated identical-beast pack." }
    $fingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
    $contentPattern = [regex]::new('(?m)^    content_fingerprint: "[a-f0-9]{64}",')
    if (!$fingerprint -or $contentPattern.Matches($save).Count -ne 1) {
        throw "The save fingerprint or compatibility field changed."
    }
    # The isolated content edit changes its fingerprint, so update only the fixture save.
    $save = $contentPattern.Replace($save, ('    content_fingerprint: "' + $fingerprint + '",'), 1)
    [System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))
} finally {
    Pop-Location
}
Write-Host "Prepared the isolated identical-beast playtest at $destinationPath"
