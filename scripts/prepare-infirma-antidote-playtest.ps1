param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/infirma-antidote-playtest"),
    [ValidateSet("Baruffio", "Wit")]
    [string]$Potion = "Baruffio"
)

$ErrorActionPreference = "Stop"
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

# Reuse the isolated duel setup, then replace its player condition and inventory.
& (Join-Path $PSScriptRoot "prepare-befuddlement-dispel-playtest.ps1") -Destination $destinationPath
$savePath = Join-Path $destinationPath ".storyforge-save.ron"
$save = [System.IO.File]::ReadAllText($savePath)

function Set-UniqueFixtureText([string]$Text, [string]$Pattern, [string]$Replacement) {
    $expression = [regex]::new($Pattern)
    if ($expression.Matches($Text).Count -ne 1) {
        throw "The playtest fixture structure changed at $Pattern."
    }
    return $expression.Replace($Text, [System.Text.RegularExpressions.MatchEvaluator]{ param($match) $Replacement }, 1)
}

$conditionPattern = '(?m)^(\s*)condition: "ww\.condition\.befuddlement-draught",\r?\n\s*source_spell: None,\r?\n\s*source_spell_level: None,\r?\n\s*rounds_remaining: 600,'
$condition = @(
    '                        condition: "ww.condition.infirma-cerebra",'
    '                        source_spell: Some("ww.spell.infirma-cerebra"),'
    '                        source_spell_level: Some(0),'
    '                        rounds_remaining: 2,'
) -join [Environment]::NewLine
$save = Set-UniqueFixtureText $save $conditionPattern $condition

$item = if ($Potion -eq "Baruffio") { "ww.item.baruffios-brain-elixir" } else { "ww.item.wit-sharpening-potion" }
$inventory = @(
    '                unique_items: {'
    '                    (1): ('
    '                        instance_id: (1),'
    ('                        definition_id: "' + $item + '",')
    '                        charges: None,'
    '                        quality: Standard,'
    '                        custom_name: None,'
    '                    ),'
    '                },'
) -join [Environment]::NewLine
$save = Set-UniqueFixtureText $save '(?m)^                unique_items: \{\},' $inventory
$save = Set-UniqueFixtureText $save '(?m)^                next_instance_id: 1,' '                next_instance_id: 2,'
[System.IO.File]::WriteAllText($savePath, $save)
Write-Host "Prepared isolated Infirma Cerebra antidote playtest at $destinationPath"
