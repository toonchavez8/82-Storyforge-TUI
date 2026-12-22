param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/inspiration-cipher-playtest")
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
& (Join-Path $PSScriptRoot "prepare-heroic-inspiration-playtest.ps1") -Destination $destinationPath

Push-Location $root
try {
    # Upgrade the isolated save before changing the pack fingerprint.
    ":quit" | & cargo run --locked -q -p storyforge-tui -- play --pack $destinationPath --transcript | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Could not migrate the playtest save." }
    $scenePath = Join-Path $destinationPath "scenes/arrival.ron"
    $scene = [System.IO.File]::ReadAllText($scenePath)
    $anchor = "    )],"
    if ([regex]::Matches($scene, [regex]::Escape($anchor)).Count -ne 1) {
        throw "The Observatory arrival scene has changed."
    }
    $choice = @'
    ), (
        id: "cipher-chart",
        label: "Inspect the coded chart.",
        target: Some("glass.scene.arrival"),
        effects: [DiscoverCipher(cipher: (
            id: "glass.cipher.chart",
            title: "Coded chart",
            author: "The keeper",
            plaintext: "The winter chart is kept at the reading desk.",
            ability: "core.ability.intelligence",
            author_intelligence: 14,
            author_proficiency: 2,
        ))],
    )],
'@
    $scene = $scene.Replace($anchor, $choice)
    [System.IO.File]::WriteAllText($scenePath, $scene, [System.Text.UTF8Encoding]::new($false))
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join "`n"
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the cipher pack." }
    $fingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
    if (!$fingerprint) { throw "The cipher pack fingerprint was not found." }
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
Write-Host "Prepared the isolated cipher playtest at $destinationPath"
