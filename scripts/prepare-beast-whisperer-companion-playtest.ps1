param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/beast-whisperer-companion-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-beast-whisperer-identical-playtest.ps1") -Destination $Destination

$destinationPath = [System.IO.Path]::GetFullPath($Destination)
$companionsPath = Join-Path $destinationPath "companions.ron"
$savePath = Join-Path $destinationPath ".storyforge-save.ron"

# Iren already has an authored Academy relationship; this isolated definition
# gives the playtest a direct companion strike without changing campaign content.
$companions = @'
(
    definitions: [
        (
            actor: "academy.actor.iren",
            recruit_scene: "academy.scene.arrival",
            loyalty: 1,
            stress: 0,
            control: Direct,
            tactic: FocusTarget,
            tactics: [FocusTarget],
            strike: Some((
                attack_bonus: 100,
                range_feet: 60,
                damage: (label: "Iren's practice strike", dice: [(count: 1, sides: 4)]),
            )),
        ),
    ],
)
'@
[System.IO.File]::WriteAllText($companionsPath, $companions, [System.Text.UTF8Encoding]::new($false))

Push-Location (Join-Path $PSScriptRoot "..")
try {
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join [Environment]::NewLine
    if ($LASTEXITCODE -ne 0) { throw "Could not validate the isolated companion playtest." }
    $fingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
    $save = [System.IO.File]::ReadAllText($savePath)
    $contentPattern = [regex]::new('(?m)^    content_fingerprint: "[a-f0-9]{64}",')
    if (!$fingerprint -or $contentPattern.Matches($save).Count -ne 1) {
        throw "The isolated save fingerprint could not be updated uniquely."
    }
    $save = $contentPattern.Replace($save, ('    content_fingerprint: "' + $fingerprint + '",'), 1)
    [System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))
} finally {
    Pop-Location
}

Write-Host "Prepared the isolated companion-damage playtest at $destinationPath"
