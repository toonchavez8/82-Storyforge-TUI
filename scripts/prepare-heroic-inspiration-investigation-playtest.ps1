param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/inspiration-investigation-playtest")
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
& (Join-Path $PSScriptRoot "prepare-heroic-inspiration-playtest.ps1") -Destination $destinationPath

Push-Location $root
try {
    # Upgrade the isolated save before adding the authored investigation.
    ":quit" | & cargo run --locked -q -p storyforge-tui -- play --pack $destinationPath --transcript | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Could not migrate the playtest save." }
    foreach ($name in @("relationships", "secrets")) {
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot "fixtures/heroic-inspiration-investigation-$name.ron") -Destination (Join-Path $destinationPath "$name.ron")
    }
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join "`n"
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the investigation pack." }
    $fingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
    if (!$fingerprint) { throw "The investigation pack fingerprint was not found." }
    $savePath = Join-Path $destinationPath ".storyforge-save.ron"
    $save = [System.IO.File]::ReadAllText($savePath)
    if ([regex]::Matches($save, 'content_fingerprint: "[a-f0-9]{64}"').Count -ne 1) {
        throw "The playtest save fingerprint changed."
    }
    $save = [regex]::Replace($save, 'content_fingerprint: "[a-f0-9]{64}"', ('content_fingerprint: "' + $fingerprint + '"'))
    [System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))
} finally {
    Pop-Location
}
Write-Host "Prepared the isolated investigation playtest at $destinationPath"
