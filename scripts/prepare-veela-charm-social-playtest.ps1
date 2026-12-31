param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/veela-charm-social-playtest")
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
$prepareDuel = Join-Path $PSScriptRoot "prepare-veela-charm-playtest.ps1"
& $prepareDuel -Destination $destinationPath 6>$null | Out-Null

function Set-UniquePlaytestText([string]$Text, [string]$Pattern, [string]$Replacement) {
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne 1) {
        throw "The social playtest fixture structure changed at $Pattern."
    }
    return $expression.Replace($Text, [System.Text.RegularExpressions.MatchEvaluator]{ param($match) $Replacement }, 1)
}

# The synthetic attraction profile is isolated to this disposable playtest copy.
$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$save = Set-UniquePlaytestText $save '(?m)^            active_scene: "academy\.scene\.duel",' '            active_scene: "academy.scene.arrival",'
$save = Set-UniquePlaytestText $save '(?ms)^            combat: Some\(\(.*?^            \)\),\r?\n(?=            inventory: \()' '            combat: None,'
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))

$relationshipsPath = Join-Path $destinationPath "relationships.ron"
$relationships = [System.IO.File]::ReadAllText($relationshipsPath)
if ($relationships.Contains("veela_charm_targets")) {
    throw "The isolated relationship profile already has a Veela Charm target."
}
$closingCatalog = [regex]::new('(?m)^\)\r?$')
if ($closingCatalog.Matches($relationships).Count -ne 1) {
    throw "The relationships catalog structure changed."
}
$relationships = $closingCatalog.Replace(
    $relationships,
    "    veela_charm_targets: [(actor: `"academy.actor.iren`", wisdom_save_modifier: -20)],`r`n)",
    1
)
$duelRelationshipAction = [regex]::new('(?m)^        \(id: "academy\.action\.gate-advice".*\),\r?$')
if ($duelRelationshipAction.Matches($relationships).Count -ne 1) {
    throw "The social playtest relationship action structure changed."
}
$relationships = $duelRelationshipAction.Replace($relationships, [System.Text.RegularExpressions.MatchEvaluator]{
    param($match)
    return $match.Value + "`r`n        (id: `"academy.action.iren-duel`", actor: `"academy.actor.iren`", scene: `"academy.scene.duel`", label: `"Review the duel with Iren`", axis: Respect, amount: 1, memory: `"academy.memory.gate-advice`"),"
}, 1)
[System.IO.File]::WriteAllText($relationshipsPath, $relationships, [System.Text.UTF8Encoding]::new($false))

# Link one disposable practice opponent to Iren so the terminal fixture can
# verify that positive harm ends the saved social charm immediately.
$routePath = Join-Path $destinationPath "scenes/route-found.ron"
$route = [System.IO.File]::ReadAllText($routePath)
$opponentName = [regex]::new('(?ms)(id: "practice-ring".*?enemy_name: )"Rain Wraith",')
if ($opponentName.Matches($route).Count -ne 1) {
    throw "The practice-ring opponent name structure changed."
}
$route = $opponentName.Replace($route, [System.Text.RegularExpressions.MatchEvaluator]{
    param($match)
    return $match.Groups[1].Value + '"Iren",' + "`r`n                    enemy_relationship_actor: Some(`"academy.actor.iren`"),"
}, 1)
$opponentKind = [regex]::new('(?ms)(id: "practice-ring".*?opponent: Some\(\(kind: )Undead,')
if ($opponentKind.Matches($route).Count -ne 1) {
    throw "The practice-ring opponent type structure changed."
}
$route = $opponentKind.Replace($route, [System.Text.RegularExpressions.MatchEvaluator]{
    param($match)
    return $match.Groups[1].Value + 'Humanoid,'
}, 1)
[System.IO.File]::WriteAllText($routePath, $route, [System.Text.UTF8Encoding]::new($false))

# Make the route-to-ring check dependable in this disposable playthrough.
$arrivalPath = Join-Path $destinationPath "scenes/arrival.ron"
$arrival = [System.IO.File]::ReadAllText($arrivalPath)
$routeCheck = [regex]::new('(?ms)(id: "search_route".*?dc: )12,')
if ($routeCheck.Matches($arrival).Count -ne 1) {
    throw "The arrival route-check structure changed."
}
$arrival = $routeCheck.Replace($arrival, [System.Text.RegularExpressions.MatchEvaluator]{
    param($match)
    return $match.Groups[1].Value + '1,'
}, 1)
[System.IO.File]::WriteAllText($arrivalPath, $arrival, [System.Text.UTF8Encoding]::new($false))

Push-Location $root
try {
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join [Environment]::NewLine
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the social playtest copy." }
    $fingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
    if (!$fingerprint) { throw "The social playtest content fingerprint was not reported." }

    $save = [System.IO.File]::ReadAllText($savePath)
    $save = Set-UniquePlaytestText $save '(?m)^    content_fingerprint: "[a-f0-9]+",' ('    content_fingerprint: "' + $fingerprint + '",')
    [System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))

    & cargo run --locked -q -p storyforge-tui -- validate --pack $destinationPath --strict
    if ($LASTEXITCODE -ne 0) { throw "The social playtest copy failed strict validation." }
} finally {
    Pop-Location
}

Write-Host "Prepared isolated social Veela Charm playtest at $destinationPath"
