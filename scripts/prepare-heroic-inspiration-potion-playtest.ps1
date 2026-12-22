param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/inspiration-potion-playtest")
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
& (Join-Path $PSScriptRoot "prepare-potion-foresight-playtest.ps1") -Destination $destinationPath

Push-Location $root
try {
    # Migrate the isolated save before adding the playtest-only feature.
    ":quit" | & cargo run --locked -q -p storyforge-tui -- play --pack $destinationPath --transcript | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Could not migrate the playtest save." }
    $savePath = Join-Path $destinationPath ".storyforge-save.ron"
    $save = [System.IO.File]::ReadAllText($savePath)
    $oldRuleset = [regex]::Match($save, 'ruleset_fingerprint: "([a-f0-9]{64})"').Groups[1].Value
    $oldContent = [regex]::Match($save, 'content_fingerprint: "([a-f0-9]{64})"').Groups[1].Value
    if (!$oldRuleset -or !$oldContent) { throw "The playtest fingerprints were not found." }
    $catalogPath = Join-Path $destinationPath "ruleset/catalog.ron"
    $catalog = [System.IO.File]::ReadAllText($catalogPath)
    $changes = @(
        @("    features: [", ('    features: [' + [Environment]::NewLine + '        (id: "ww.feature.playtest-resourceful", title: "Resourceful", description: "Playtest Inspiration.", effects: [GrantResource(resource: "ww.resource.playtest-inspiration", maximum: Constant(1)), HeroicInspiration(resource: "ww.resource.playtest-inspiration")]),')),
        @("    resources: [", ('    resources: [' + [Environment]::NewLine + '        (id: "ww.resource.playtest-inspiration", title: "Heroic Inspiration", maximum: Constant(1), recovery: Some("long-rest")),'))
    )
    foreach ($change in $changes) {
        if ([regex]::Matches($catalog, [regex]::Escape($change[0])).Count -ne 1) {
            throw "The Academy ruleset catalog has changed."
        }
        $catalog = $catalog.Replace($change[0], $change[1])
    }
    [System.IO.File]::WriteAllText($catalogPath, $catalog, [System.Text.UTF8Encoding]::new($false))
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join "`n"
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the potion analysis pack." }
    $newRuleset = [regex]::Match($doctor, '(?m)^ruleset fingerprint: ([a-f0-9]{64})').Groups[1].Value
    $newContent = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
    if (!$newRuleset -or !$newContent) { throw "The updated fingerprints were not found." }
    $save = $save.Replace($oldRuleset, $newRuleset).Replace($oldContent, $newContent)
    $changes = @(
        @('                features: [', ('                features: [' + [Environment]::NewLine + '                    "ww.feature.playtest-resourceful",')),
        @('                resources: {', ('                resources: {' + [Environment]::NewLine + '                    "ww.resource.playtest-inspiration": (current: 1, maximum: 1),'))
    )
    foreach ($change in $changes) {
        if ([regex]::Matches($save, [regex]::Escape($change[0])).Count -ne 1) {
            throw "The Academy playtest character has changed."
        }
        $save = $save.Replace($change[0], $change[1])
    }
    [System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))
} finally {
    Pop-Location
}
Write-Host "Prepared the isolated potion analysis Inspiration playtest at $destinationPath"
