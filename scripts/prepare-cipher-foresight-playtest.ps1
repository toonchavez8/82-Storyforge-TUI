param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/cipher-foresight-playtest")
)

$ErrorActionPreference = "Stop"
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "../campaigns/academy-demo")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/academy-revelio-cipher.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

$save = [System.IO.File]::ReadAllText($fixture)
$anchor = '                    "ww.feature.willpower.spell-deflection",'
if ([regex]::Matches($save, [regex]::Escape($anchor)).Count -ne 1) {
    throw "The Academy cipher fixture has changed."
}
$save = $save.Replace($anchor, $anchor + [Environment]::NewLine + '                    "ww.feature.school.divination.foresight",')

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText(
    (Join-Path $destinationPath ".storyforge-save.ron"), $save, [System.Text.UTF8Encoding]::new($false)
)
Write-Host "Prepared isolated cipher Foresight playtest at $destinationPath"
Write-Host "The playtest character has Foresight. Use a long rest to roll its pool."
