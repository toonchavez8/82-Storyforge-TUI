param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/summon-capacity-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/shattered-observatory")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$scene = [System.IO.File]::ReadAllText((Join-Path $source "scenes/high.ron"))
$start = $scene.IndexOf("summons: [", [StringComparison]::Ordinal)
$end = if ($start -ge 0) { $scene.IndexOf("],", $start, [StringComparison]::Ordinal) } else { -1 }
if ($start -lt 0 -or $end -lt 0) {
    throw "The Observatory summon definitions could not be located."
}
$summons = @'
max_active_summons: Some(1), summons: [
    (id: "observatory.summon.mote", title: "lantern mote", rounds: 3, range_feet: 40,
     interactions: ["observatory.interaction.mirror-one", "observatory.interaction.mirror-two"]),
    (id: "observatory.summon.echo", title: "mirror echo", rounds: 3, range_feet: 40,
     interactions: ["observatory.interaction.mirror-one"]),
],
'@
$updated = $scene.Substring(0, $start) + $summons.TrimEnd() + $scene.Substring($end + 2)
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath "scenes/high.ron"), $updated, [System.Text.UTF8Encoding]::new($false))
Write-Host "Prepared isolated summon capacity playtest at $destinationPath"
