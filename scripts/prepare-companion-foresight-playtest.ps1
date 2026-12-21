param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/companion-foresight-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/social-demo")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$catalog = [System.IO.File]::ReadAllText((Join-Path $source "ruleset/catalog.ron"))
$featureList = "    features: ["
$wizardFeatures = 'features: ["srd2014.feature.arcane-recovery"]'
foreach ($marker in @($featureList, $wizardFeatures)) {
    if ([regex]::Matches($catalog, [regex]::Escape($marker)).Count -ne 1) {
        throw "The playtest catalog marker could not be identified uniquely."
    }
}
$catalog = $catalog.Replace(
    $featureList,
    $featureList + [Environment]::NewLine + '        (id: "srd2014.feature.playtest-foresight", title: "Foresight", description: "Playtest access to stored rolls.", effects: [GrantForesight(classes: ["srd2014.class.wizard"], rolls: 2, improved_at_level: 10, improved_rolls: 3)]),'
)
$catalog = $catalog.Replace(
    $wizardFeatures,
    'features: ["srd2014.feature.arcane-recovery", "srd2014.feature.playtest-foresight"]'
)

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath "ruleset/catalog.ron"),
    $catalog,
    [System.Text.UTF8Encoding]::new($false)
)
Write-Host "Prepared isolated companion Foresight playtest at $destinationPath"
Write-Host "The playtest Wizard receives Foresight at level 1."
