param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/beast-whisperer-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-keen-mind-hints-playtest.ps1") -Destination $Destination
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$featurePattern = [regex]::new('(?m)^                features: \[')
if ($featurePattern.Matches($save).Count -ne 1) { throw "The character feature list changed." }
$save = $featurePattern.Replace($save, ('                features: [' + [Environment]::NewLine + '                    "ww.feature.school.magizoology.beast-whisperer",'), 1)

$scenePath = Join-Path $destinationPath "scenes/route-found.ron"
$scene = [System.IO.File]::ReadAllText($scenePath)
$kindPattern = [regex]::new('kind: Undead')
if ($kindPattern.Matches($scene).Count -lt 1) { throw "The practice opponent changed." }
$scene = $kindPattern.Replace($scene, 'kind: Beast', 1)
$namePattern = [regex]::new('enemy_name: "Rain Wraith"')
if ($namePattern.Matches($scene).Count -lt 1) { throw "The practice opponent name changed." }
$scene = $namePattern.Replace($scene, 'enemy_name: "Practice Beast"', 1)
$scene = $scene.Replace('label: "Step into the practice ring."', 'label: "Meet the hostile practice beast."')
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
Write-Host "Prepared the isolated Beast Whisperer playtest at $destinationPath"
