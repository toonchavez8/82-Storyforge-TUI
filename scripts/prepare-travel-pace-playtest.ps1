param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/travel-pace-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/academy-demo")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}
$world = [System.IO.File]::ReadAllText((Join-Path $source "world.ron")).Replace("`r`n", "`n")
$anchor = '                [],' + "`n" + '                [' + "`n" + '                    (' + "`n" + '                        id: "academy.event.lost-letter",'
if ([regex]::Matches($world, [regex]::Escape($anchor)).Count -ne 1) {
    throw "The Academy route has changed."
}
$event = [System.IO.File]::ReadAllText((Join-Path $PSScriptRoot "fixtures/travel-watch-event.ron")).Trim()
$world = $world.Replace($anchor, ('                [' + $event + '],' + $anchor.Substring($anchor.IndexOf("`n"))))
New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath "world.ron"), $world, [System.Text.UTF8Encoding]::new($false))
$watchPath = Join-Path $destinationPath "scenes/observant-watch.ron"
$watch = [System.IO.File]::ReadAllText($watchPath).Replace("`r`n", "`n")
$watchAnchor = "    ],`n    terminal: false,"
if ([regex]::Matches($watch, [regex]::Escape($watchAnchor)).Count -ne 1) {
    throw "The Academy watch scene has changed."
}
$choice = [System.IO.File]::ReadAllText((Join-Path $PSScriptRoot "fixtures/travel-stealth-choice.ron"))
$watch = $watch.Replace($watchAnchor, $choice + $watchAnchor)
[System.IO.File]::WriteAllText($watchPath, $watch, [System.Text.UTF8Encoding]::new($false))
Copy-Item -LiteralPath (Join-Path $PSScriptRoot "fixtures/travel-stealth-result.ron") -Destination (Join-Path $destinationPath "scenes/travel-quiet-passage.ron")
Write-Host "Prepared isolated travel pace playtest at $destinationPath"
