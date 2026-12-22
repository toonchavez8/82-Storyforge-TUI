param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/keen-mind-magic-item-playtest")
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
& (Join-Path $PSScriptRoot "prepare-keen-mind-hints-playtest.ps1") -Destination $destinationPath

Push-Location $root
try {
    # Upgrade the isolated save before changing the ruleset fingerprint.
    ":quit" | & cargo run --locked -q -p storyforge-tui -- play --pack $destinationPath --transcript | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Could not migrate the playtest save." }
    $savePath = Join-Path $destinationPath ".storyforge-save.ron"
    $save = [System.IO.File]::ReadAllText($savePath)
    $oldRuleset = [regex]::Match($save, 'ruleset_fingerprint: "([a-f0-9]{64})"').Groups[1].Value
    $oldContent = [regex]::Match($save, 'content_fingerprint: "([a-f0-9]{64})"').Groups[1].Value
    if (!$oldRuleset -or !$oldContent) { throw "The playtest fingerprints were not found." }

    $catalogPath = Join-Path $destinationPath "ruleset/catalog.ron"
    $catalog = [System.IO.File]::ReadAllText($catalogPath)
    $profilePath = Join-Path $root "crates/storyforge-content/tests/fixtures/academy-magic-item-identifications.ron"
    $profile = [System.IO.File]::ReadAllText($profilePath).Trim()
    if (!$catalog.StartsWith("(") -or $catalog.Contains("magic_item_identifications:")) {
        throw "The Academy ruleset catalog has changed."
    }
    $catalog = $catalog.Insert(1, ([Environment]::NewLine + "    magic_item_identifications: " + $profile + ","))
    [System.IO.File]::WriteAllText($catalogPath, $catalog, [System.Text.UTF8Encoding]::new($false))
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join "`n"
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the playtest pack." }
    $newRuleset = [regex]::Match($doctor, '(?m)^ruleset fingerprint: ([a-f0-9]{64})').Groups[1].Value
    $newContent = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
    if (!$newRuleset -or !$newContent) { throw "The updated fingerprints were not found." }
    $save = $save.Replace($oldRuleset, $newRuleset).Replace($oldContent, $newContent)
    $changes = @(
        @('"ww.spell.accio",', ('"ww.spell.accio",' + [Environment]::NewLine + '                        "ww.spell.specialis-revelio",')),
        @('                unique_items: {},', '                unique_items: {(1): (instance_id: (1), definition_id: "academy.item.mending-tonic", charges: None, quality: Standard, custom_name: None)},'),
        @('                next_instance_id: 1,', '                next_instance_id: 2,')
    )
    foreach ($change in $changes) {
        $count = [regex]::Matches($save, [regex]::Escape($change[0])).Count
        $expected = if ($change[0] -eq '"ww.spell.accio",') { 2 } else { 1 }
        if ($count -ne $expected) { throw "The Academy character fixture has changed." }
        $save = $save.Replace($change[0], $change[1])
    }
    [System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))
} finally {
    Pop-Location
}
Write-Host "Prepared the isolated Keen Mind magic item playtest at $destinationPath"
