param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/heroic-inspiration-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/srd-2024-wizard")).Path
$fixture = Join-Path $PSScriptRoot "fixtures/srd2024-wizard-memorize.ron"
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$save = [System.IO.File]::ReadAllText($fixture)
$changes = @(
    @('                    "srd2024.feature.scholar",', ('                    "srd2024.feature.scholar",' + [Environment]::NewLine + '                    "srd2024.feature.resourceful",')),
    @('                resources: {', ('                resources: {' + [Environment]::NewLine + '                    "srd2024.resource.heroic-inspiration": (current: 1, maximum: 1),'))
)
foreach ($change in $changes) {
    if ([regex]::Matches($save, [regex]::Escape($change[0])).Count -ne 1) {
        throw "The Wizard playtest fixture has changed."
    }
    $save = $save.Replace($change[0], $change[1])
}

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath ".storyforge-save.ron"), $save, [System.Text.UTF8Encoding]::new($false))
Write-Host "Prepared the isolated Heroic Inspiration playtest at $destinationPath"
