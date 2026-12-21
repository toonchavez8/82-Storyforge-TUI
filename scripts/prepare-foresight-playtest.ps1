param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/foresight-playtest"),
    [switch]$Stealth,
    [switch]$SustainedSpell
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/academy-demo")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$catalogPath = Join-Path $source "ruleset/catalog.ron"
$catalog = [System.IO.File]::ReadAllText($catalogPath)
$marker = 'PreventSurpriseWhileConscious])'
if ([regex]::Matches($catalog, [regex]::Escape($marker)).Count -ne 1) {
    throw "The Sensing Danger feature could not be identified uniquely."
}
$catalog = $catalog.Replace($marker, 'PreventSurpriseWhileConscious, GrantForesight(classes: ["ww.casting.willpower", "ww.casting.technique", "ww.casting.intellect"], rolls: 2, improved_at_level: 10, improved_rolls: 3)])')
if ($SustainedSpell) {
    $anatomy = '(id: "ww.feature.school.transfiguration.anatomy-textbook", title: "Anatomy Textbook", description: "A Transfiguration spell that needs a higher slot to affect a living creature can use a slot one level lower.")'
    $award = '"academy.xp.brass-seal": 300'
    foreach ($entry in @($anatomy, $award)) {
        if ([regex]::Matches($catalog, [regex]::Escape($entry)).Count -ne 1) {
            throw "The sustained-spell playtest catalog marker could not be identified uniquely."
        }
    }
    $catalog = $catalog.Replace($anatomy, $anatomy.Substring(0, $anatomy.Length - 1) + ', effects: [GrantForesight(classes: ["ww.casting.intellect"], rolls: 2, improved_at_level: 10, improved_rolls: 3)])')
    $catalog = $catalog.Replace($award, '"academy.xp.brass-seal": 900')
}
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath "ruleset/catalog.ron"),
    $catalog,
    [System.Text.UTF8Encoding]::new($false)
)
if ($Stealth) {
    $scenePath = Join-Path $destinationPath "scenes/arrival.ron"
    $scene = [System.IO.File]::ReadAllText($scenePath)
    $start = $scene.IndexOf('id: "search_route"', [System.StringComparison]::Ordinal)
    $end = $scene.IndexOf('id: "follow_bell"', [System.StringComparison]::Ordinal)
    if ($start -lt 0 -or $end -le $start) {
        throw "The route choice could not be identified."
    }
    $choice = $scene.Substring($start, $end - $start)
    $marker = 'dc: 12,'
    if ([regex]::Matches($choice, [regex]::Escape($marker)).Count -ne 1) {
        throw "The route check could not be identified uniquely."
    }
    $choice = $choice.Replace('Search for another route.', 'Slip toward the service stair.')
    $choice = $choice.Replace('ability: Intelligence,', 'ability: Dexterity,')
    $choice = $choice.Replace('ww.skill.investigation', 'ww.skill.stealth')
    $choice = $choice.Replace('mode: Advantage,', 'mode: Normal,')
    $choice = $choice.Replace($marker, "$marker`n                    stealth: Some((partial_target: `"academy.scene.signal-discovered`")),")
    $scene = $scene.Substring(0, $start) + $choice + $scene.Substring($end)
    [System.IO.File]::WriteAllText($scenePath, $scene, [System.Text.UTF8Encoding]::new($false))
}
if ($SustainedSpell) {
    $scenePath = Join-Path $destinationPath "scenes/route-found.ron"
    $scene = [System.IO.File]::ReadAllText($scenePath)
    $start = $scene.IndexOf('id: "practice-ring"', [System.StringComparison]::Ordinal)
    $end = $scene.IndexOf('id: "covered-practice-ring"', [System.StringComparison]::Ordinal)
    if ($start -lt 0 -or $end -le $start) {
        throw "The first practice encounter could not be identified."
    }
    $firstDuel = $scene.Substring($start, $end - $start)
    foreach ($entry in @('enemy_hp: 16,', 'enemy_ac: 12,', 'enemy_attack_bonus: 2,')) {
        if ([regex]::Matches($firstDuel, [regex]::Escape($entry)).Count -ne 1) {
            throw "The first practice encounter marker could not be identified uniquely."
        }
    }
    $firstDuel = $firstDuel.Replace('enemy_hp: 16,', 'enemy_hp: 1,').Replace('enemy_ac: 12,', 'enemy_ac: 1,').Replace('enemy_attack_bonus: 2,', 'enemy_attack_bonus: -20,')
    $scene = $scene.Substring(0, $start) + $firstDuel + $scene.Substring($end)
    [System.IO.File]::WriteAllText($scenePath, $scene, [System.Text.UTF8Encoding]::new($false))
    $victoryPath = Join-Path $destinationPath "scenes/duel-victory.ron"
    $victory = [System.IO.File]::ReadAllText($victoryPath)
    $endTarget = '"academy.scene.debug-end"'
    if ([regex]::Matches($victory, [regex]::Escape($endTarget)).Count -ne 1) {
        throw "The victory destination could not be identified uniquely."
    }
    $victory = $victory.Replace($endTarget, '"academy.scene.route-found"')
    [System.IO.File]::WriteAllText($victoryPath, $victory, [System.Text.UTF8Encoding]::new($false))
}
Write-Host "Prepared isolated Foresight playtest at $destinationPath"
Write-Host "This copy grants Foresight with Sensing Danger for early testing."
