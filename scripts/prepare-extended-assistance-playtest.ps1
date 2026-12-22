param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/extended-assistance-playtest")
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
& (Join-Path $PSScriptRoot "prepare-keen-mind-hints-playtest.ps1") -Destination $destinationPath

Push-Location $root
try {
    # The isolated fixture grants the school feature early for a short playtest.
    $savePath = Join-Path $destinationPath ".storyforge-save.ron"
    $save = [System.IO.File]::ReadAllText($savePath)
    $featurePattern = [regex]::new('(?m)^                features: \[')
    if ($featurePattern.Matches($save).Count -ne 1) { throw "The character feature list changed." }
    $save = $featurePattern.Replace($save, ('                features: [' + [Environment]::NewLine + '                    "ww.feature.school.healing.extended-assistance",'), 1)
    $spellPattern = [regex]::new('known_spells: \[')
    if ($spellPattern.Matches($save).Count -ne 2) { throw "The character spell lists changed." }
    $save = $spellPattern.Replace($save, ('known_spells: [' + [Environment]::NewLine + '                        "ww.spell.reparifors",'), 2)

    $scenePath = Join-Path $destinationPath "scenes/route-found.ron"
    $scene = [System.IO.File]::ReadAllText($scenePath)
    $opponent = 'kind: Undead, distance_feet: 30'
    $scenePattern = [regex]::new([regex]::Escape($opponent))
    if ($scenePattern.Matches($scene).Count -lt 1) { throw "The practice opponent changed." }
    $scene = $scenePattern.Replace($scene, 'kind: Living, distance_feet: 55', 1)
    [System.IO.File]::WriteAllText($scenePath, $scene, [System.Text.UTF8Encoding]::new($false))

    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join "`n"
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the isolated pack." }
    $fingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
    if (!$fingerprint) { throw "The updated content fingerprint was not found." }
    $contentPattern = [regex]::new('(?m)^    content_fingerprint: "[a-f0-9]{64}",')
    if ($contentPattern.Matches($save).Count -ne 1) { throw "The save fingerprint changed." }
    $save = $contentPattern.Replace($save, ('    content_fingerprint: "' + $fingerprint + '",'), 1)
    [System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))
} finally {
    Pop-Location
}
Write-Host "Prepared the isolated Extended Assistance playtest at $destinationPath"
