param(
    [Parameter(Mandatory = $true)]
    [string] $Output,
    [string] $Binary = "target/release/storyforge-tui.exe"
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$destination = [System.IO.Path]::GetFullPath((Join-Path (Get-Location).Path $Output))
if (Test-Path -LiteralPath $destination) {
    throw "The staging directory already exists. Choose a new output directory."
}
$binaryPath = if ([System.IO.Path]::IsPathRooted($Binary)) { $Binary } else { Join-Path $root $Binary }
if (-not (Test-Path -LiteralPath $binaryPath -PathType Leaf)) {
    throw "Build storyforge-tui in release mode or provide -Binary."
}

$demoFiles = @(
    "campaign.toml", "creation.ron", "world.ron", "arcs.ron", "factions.ron", "README.md",
    "scenes/convergence.ron", "scenes/council.ron", "scenes/fracture.ron",
    "scenes/independent.ron", "scenes/reconcile.ron", "scenes/reconstruction.ron",
    "ruleset/ruleset.ron", "ruleset/catalog.ron", "ruleset/sheet.ron", "ruleset/ATTRIBUTION.md",
    "art/beacon/art.ron", "art/beacon/compact.txt", "art/beacon/standard.txt",
    "art/beacon/frame-01.txt", "art/beacon/frame-02.txt", "art/beacon/frame-03.txt"
)
New-Item -ItemType Directory -Path $destination | Out-Null
$binDir = Join-Path $destination "bin"
New-Item -ItemType Directory -Path $binDir | Out-Null
Copy-Item -LiteralPath $binaryPath -Destination (Join-Path $binDir ([System.IO.Path]::GetFileName($binaryPath)))
foreach ($file in @("LICENSE-APACHE", "THIRD_PARTY_LICENSES.md")) {
    Copy-Item -LiteralPath (Join-Path $root $file) -Destination (Join-Path $destination $file)
}
foreach ($file in $demoFiles) {
    $target = Join-Path $destination "campaigns/arc-demo/$file"
    New-Item -ItemType Directory -Path (Split-Path -Parent $target) -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $root "campaigns/arc-demo/$file") -Destination $target
}
Push-Location $root
try {
    cargo run -p release-audit --locked -- --root $destination
    if ($LASTEXITCODE -ne 0) { throw "Public release audit failed." }
} finally {
    Pop-Location
}
Write-Output "Audited public staging directory $destination"
