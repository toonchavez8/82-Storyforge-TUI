param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2024-tactical-mind-playtest")
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$source = (Resolve-Path -LiteralPath (Join-Path $root "campaigns/srd-2024-fighter")).Path
$campaignText = [System.IO.File]::ReadAllText((Join-Path $source "campaign.toml"))
$campaignVersion = [regex]::Match($campaignText, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
if (-not $campaignVersion) {
    throw "Could not read the Fighter campaign version."
}
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$parentPath = Split-Path -Parent $destinationPath
New-Item -ItemType Directory -Path $parentPath -Force | Out-Null
$stagePath = Join-Path $parentPath (".tactical-mind-seed-" + [guid]::NewGuid().ToString("N"))
if (Test-Path -LiteralPath $stagePath) {
    throw "The temporary seed path already exists. Run the helper again."
}

try {
    # Reuse the reviewed Fighter save conversion, then adapt its release metadata.
    & (Join-Path $PSScriptRoot "prepare-2024-fighter-style-replacement-playtest.ps1") `
        -Destination $stagePath

    Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
    $arrivalPath = Join-Path $destinationPath "scenes/arrival.ron"
    $arrival = [System.IO.File]::ReadAllText($arrivalPath)
    if ([regex]::Matches($arrival, "(?m)dc: 12,").Count -ne 1) {
        throw "Expected exactly one chart DC in the Fighter arrival scene."
    }
    # DC 100 guarantees the added d10 cannot turn this disposable check into success.
    $arrival = [regex]::Replace($arrival, "(?m)dc: 12,", "dc: 100,", 1)
    [System.IO.File]::WriteAllText(
        $arrivalPath,
        $arrival,
        [System.Text.UTF8Encoding]::new($false)
    )

    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join "`n"
    if ($LASTEXITCODE -ne 0) {
        throw "Could not inspect the copied Fighter campaign."
    }
    $rulesetVersion = [regex]::Match(
        $doctor,
        "ruleset: storyforge\.dnd5e-2024-srd ([^\s]+)"
    ).Groups[1].Value
    $rulesetFingerprint = [regex]::Match(
        $doctor,
        "ruleset fingerprint: ([a-f0-9]{64})"
    ).Groups[1].Value
    $contentFingerprint = [regex]::Match(
        $doctor,
        "(?m)^fingerprint: ([a-f0-9]{64})"
    ).Groups[1].Value
    if (!$rulesetVersion -or !$rulesetFingerprint -or !$contentFingerprint) {
        throw "Could not read the copied campaign's published fingerprints."
    }

    $savePath = Join-Path $stagePath ".storyforge-save.ron"
    $save = [System.IO.File]::ReadAllText($savePath)
    $save = [regex]::Replace(
        $save,
        '(campaign_id: )"[^"]+"',
        [System.Text.RegularExpressions.MatchEvaluator]{
            param($match) $match.Groups[1].Value + '"srd-2024-fighter"'
        },
        1
    )
    $save = [regex]::Replace(
        $save,
        '(campaign_version: )"[^"]+"',
        [System.Text.RegularExpressions.MatchEvaluator]{
            param($match) $match.Groups[1].Value + '"' + $campaignVersion + '"'
        },
        1
    )
    $save = [regex]::Replace(
        $save,
        '(ruleset_version: )"[^"]+"',
        [System.Text.RegularExpressions.MatchEvaluator]{
            param($match) $match.Groups[1].Value + '"' + $rulesetVersion + '"'
        },
        1
    )
    $save = [regex]::Replace(
        $save,
        '(ruleset_fingerprint: )"[a-f0-9]+"',
        [System.Text.RegularExpressions.MatchEvaluator]{
            param($match) $match.Groups[1].Value + '"' + $rulesetFingerprint + '"'
        }
    )
    $save = [regex]::Replace(
        $save,
        '(content_fingerprint: )"[a-f0-9]+"',
        [System.Text.RegularExpressions.MatchEvaluator]{
            param($match) $match.Groups[1].Value + '"' + $contentFingerprint + '"'
        },
        1
    )
    $save = [regex]::Replace(
        $save,
        "(?s)(player_character: Some\(\([\s\S]*?\blevel:\s*)1,",
        [System.Text.RegularExpressions.MatchEvaluator]{
            param($match) $match.Groups[1].Value + "2,"
        },
        1
    )
    $save = [regex]::Replace(
        $save,
        '(class_id: "srd2024\.class\.fighter",\s+level:\s*)1,',
        [System.Text.RegularExpressions.MatchEvaluator]{
            param($match) $match.Groups[1].Value + "2,"
        },
        1
    )
    $save = [regex]::Replace(
        $save,
        'features: \["srd2024\.feature\.fighter\.defense"\]',
        'features: ["srd2024.feature.fighter.second-wind", "srd2024.feature.fighter.defense", "srd2024.feature.fighter.tactical-mind"]',
        1
    )
    $save = [regex]::Replace(
        $save,
        '"srd2024\.resource\.hit-dice": \(current: 1, maximum: 1\),',
        [System.Text.RegularExpressions.MatchEvaluator]{
            param($match) $match.Value + "`n                    `"srd2024.resource.second-wind`": (current: 2, maximum: 2),"
        },
        1
    )

    foreach ($required in @(
        'campaign_id: "srd-2024-fighter"',
        'class_id: "srd2024.class.fighter"',
        'srd2024.feature.fighter.tactical-mind',
        '"srd2024.resource.second-wind": (current: 2, maximum: 2)'
    )) {
        if (-not $save.Contains($required)) {
            throw "The prepared save is missing required content: $required"
        }
    }

    [System.IO.File]::WriteAllText(
        (Join-Path $destinationPath ".storyforge-save.ron"),
        $save,
        [System.Text.UTF8Encoding]::new($false)
    )

    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $destinationPath) -join "`n"
    if ($LASTEXITCODE -ne 0 -or $doctor -notmatch "(?m)^doctor: ok$") {
        throw "The prepared Tactical Mind save did not pass doctor."
    }
    Write-Host "Prepared isolated 2024 Tactical Mind playtest at $destinationPath"
} finally {
    if (Test-Path -LiteralPath $stagePath) {
        $resolvedParent = [System.IO.Path]::GetFullPath($parentPath).TrimEnd('\') + '\'
        $resolvedStage = [System.IO.Path]::GetFullPath($stagePath)
        if (-not $resolvedStage.StartsWith($resolvedParent, [System.StringComparison]::OrdinalIgnoreCase)) {
            throw "Refusing to remove the seed outside the destination parent."
        }
        Remove-Item -LiteralPath $resolvedStage -Recurse -Force
    }
}
