param(
    [ValidateSet("Padded", "Leather", "Studded")]
    [string]$Armor = "Padded",
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2014-light-armor-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-2014-defense-playtest.ps1") -Destination $Destination
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$armorIds = @{
    Padded = "srd2014.item.padded-armor"
    Leather = "srd2014.item.leather-armor"
    Studded = "srd2014.item.studded-leather"
}
$save = [System.IO.File]::ReadAllText($savePath)
if ([regex]::Matches($save, 'definition_id: "srd2014.item.leather-armor"').Count -ne 1) {
    throw "The light armor playtest inventory changed."
}
$save = $save.Replace('definition_id: "srd2014.item.leather-armor"', ('definition_id: "' + $armorIds[$Armor] + '"'))
[System.IO.File]::WriteAllText($savePath, $save)

Push-Location (Join-Path $PSScriptRoot "..")
try {
    # Migrate the isolated save before adding the playtest scene choice.
    ':quit' | & cargo run -p storyforge-tui --locked -- play --pack $destinationPath --transcript | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "The playtest save could not be migrated." }
    $scenePath = Join-Path $destinationPath "scenes/arrival.ron"
    $scene = [System.IO.File]::ReadAllText($scenePath)
    $marker = 'choices: ['
    if ([regex]::Matches($scene, [regex]::Escape($marker)).Count -ne 1) {
        throw "The playtest scene structure changed."
    }
    $choice = @'

        (id: "quiet-gallery", label: "Cross the gallery quietly.", check: Some((
            ability: Dexterity, skill: Some("srd2014.skill.stealth"), dc: 12,
            success_target: Some("observatory.scene.arrival"),
            failure_target: Some("observatory.scene.arrival"),
        ))),
'@
    [System.IO.File]::WriteAllText($scenePath, $scene.Replace($marker, $marker + $choice))
    $doctor = & cargo run -p storyforge-tui --locked -- doctor --pack $destinationPath
    if ($LASTEXITCODE -ne 0) { throw "The playtest pack could not be inspected." }
    $fingerprint = [regex]::Match(($doctor -join [char]10), '(?m)^fingerprint: ([0-9a-f]{64})\s*$')
    if (!$fingerprint.Success) { throw "The playtest pack fingerprint was unavailable." }
    $save = [System.IO.File]::ReadAllText($savePath)
    $header = '(?m)^    content_fingerprint: "[0-9a-f]{64}",'
    if ([regex]::Matches($save, $header).Count -ne 1) {
        throw "The playtest save fingerprint changed."
    }
    $save = [regex]::Replace($save, $header, ('    content_fingerprint: "' + $fingerprint.Groups[1].Value + '",'))
    [System.IO.File]::WriteAllText($savePath, $save)
} finally {
    Pop-Location
}
Write-Host "Prepared the $Armor Armor playtest at $destinationPath"
