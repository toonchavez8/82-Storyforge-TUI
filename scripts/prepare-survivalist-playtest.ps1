param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/survivalist-playtest")
)

$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "prepare-keen-mind-hints-playtest.ps1") -Destination $Destination
$savePath = Join-Path ([System.IO.Path]::GetFullPath($Destination)) ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)
$features = [regex]::new('(?m)^                features: \[')
$hp = [regex]::new('(?m)^(\s*hp: )\d+,')
$seed = [regex]::new("(?m)^(\s*rng_seed: )\d+,")
$pool = [regex]::new('("core.resource.hit_points": \(\s*current: )\d+,')
foreach ($pattern in @($features, $hp, $pool, $seed)) {
    if ($pattern.Matches($save).Count -ne 1) { throw "The playtest save structure changed." }
}
$save = $features.Replace($save, ('                features: [' + [Environment]::NewLine + '                    "ww.feature.school.magizoology.survivalist",'), 1)
$save = $hp.Replace($save, '${1}1,', 1)
$save = $pool.Replace($save, '${1}1,', 1)
$save = $seed.Replace($save, '${1}1,', 1)
[System.IO.File]::WriteAllText($savePath, $save, [System.Text.UTF8Encoding]::new($false))
Write-Host "Prepared the isolated Survivalist playtest at $Destination"
