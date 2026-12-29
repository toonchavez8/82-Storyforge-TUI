param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/2024-action-surge-playtest")
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$parentPath = Split-Path -Parent $destinationPath
New-Item -ItemType Directory -Path $parentPath -Force | Out-Null
$stagePath = Join-Path $parentPath (".action-surge-seed-" + [guid]::NewGuid().ToString("N"))

try {
    & (Join-Path $PSScriptRoot "prepare-2024-tactical-mind-playtest.ps1") `
        -Destination $stagePath

    $savePath = Join-Path $stagePath ".storyforge-save.ron"
    $save = [System.IO.File]::ReadAllText($savePath)
    $featurePattern = 'features: \[(?<features>[^\]]*srd2024\.feature\.fighter\.tactical-mind[^\]]*)\]'
    if ([regex]::Matches($save, $featurePattern).Count -ne 1) {
        throw "Expected one level-two Fighter feature list with Tactical Mind."
    }
    $save = [regex]::Replace(
        $save,
        $featurePattern,
        [System.Text.RegularExpressions.MatchEvaluator]{
            param($match)
            'features: [' + $match.Groups['features'].Value + ', "srd2024.feature.fighter.action-surge"]'
        },
        1
    )

    $secondWind = '"srd2024.resource.second-wind": (current: 2, maximum: 2),'
    if ([regex]::Matches($save, [regex]::Escape($secondWind)).Count -ne 1) {
        throw "Expected the seeded level-two Second Wind resource."
    }
    $save = $save.Replace(
        $secondWind,
        $secondWind + "`n                    `"srd2024.resource.action-surge`": (current: 1, maximum: 1),"
    )
    [System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))

    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $stagePath) -join "`n"
    if ($LASTEXITCODE -ne 0 -or $doctor -notmatch "(?m)^doctor: ok$") {
        throw "The prepared Action Surge save did not pass doctor."
    }
    if (Test-Path -LiteralPath $destinationPath) {
        throw "The destination appeared while the playtest pack was being prepared."
    }
    Move-Item -LiteralPath $stagePath -Destination $destinationPath
    Write-Host "Prepared isolated 2024 Action Surge playtest at $destinationPath"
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
