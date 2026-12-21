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
Write-Host "Prepared isolated travel pace playtest at $destinationPath"
