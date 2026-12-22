param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/companion-conservation-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/social-demo")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$companions = [System.IO.File]::ReadAllText((Join-Path $source "companions.ron"))
$scene = [System.IO.File]::ReadAllText((Join-Path $source "scenes/yard.ron"))
$changes = @(
    @('tactics: [ProtectPlayer, FocusTarget, Support, AvoidLethalForce]', 'tactics: [ProtectPlayer, FocusTarget, Support, AvoidLethalForce, ConserveSpellSlots]'),
    @('enemy_hp: 12', 'enemy_hp: 100'),
    @('enemy_attack_bonus: 2', 'enemy_attack_bonus: 100'),
    @('escape_dc: 10', 'escape_dc: 30'),
    @('label: "Practice echo", dice: [(count: 1, sides: 4)]', 'label: "Practice echo", dice: [(count: 1, sides: 1)]')
)
foreach ($change in $changes) {
    $count = [regex]::Matches($companions + $scene, [regex]::Escape($change[0])).Count
    if ($count -ne 1) { throw "The Lantern Council playtest setup has changed." }
    $companions = $companions.Replace($change[0], $change[1])
    $scene = $scene.Replace($change[0], $change[1])
}

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
$encoding = [System.Text.UTF8Encoding]::new($false)
[System.IO.File]::WriteAllText((Join-Path $destinationPath "companions.ron"), $companions, $encoding)
[System.IO.File]::WriteAllText((Join-Path $destinationPath "scenes/yard.ron"), $scene, $encoding)
Write-Host "Prepared isolated companion conservation playtest at $destinationPath"
