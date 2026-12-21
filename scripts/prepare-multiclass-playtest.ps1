param(
    [string]$Destination = (Join-Path $PSScriptRoot "../target/multiclass-playtest"),
    [ValidateRange(1, 12)]
    [int]$HitPoints = 9
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$source = (Resolve-Path -LiteralPath (Join-Path $root "campaigns/srd-2024-wizard")).Path
$fixture = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "fixtures/srd2024-wizard-level-two-spells.ron")).Path
$destinationPath = [System.IO.Path]::GetFullPath($Destination)
if (Test-Path -LiteralPath $destinationPath) {
    throw "The destination already exists. Choose a new directory to preserve its saves."
}

Push-Location $root
try {
    $doctor = (& cargo run --locked -q -p storyforge-tui -- doctor --pack $source) -join "`n"
    if ($LASTEXITCODE -ne 0) { throw "Could not inspect the campaign." }
} finally {
    Pop-Location
}
$rulesetVersion = [regex]::Match($doctor, 'ruleset: storyforge\.dnd5e-2024-srd ([^\s]+)').Groups[1].Value
$rulesetFingerprint = [regex]::Match($doctor, 'ruleset fingerprint: ([a-f0-9]{64})').Groups[1].Value
$contentFingerprint = [regex]::Match($doctor, '(?m)^fingerprint: ([a-f0-9]{64})').Groups[1].Value
if (!$rulesetVersion -or !$rulesetFingerprint -or !$contentFingerprint) {
    throw "The campaign fingerprints could not be read."
}

$save = [System.IO.File]::ReadAllText($fixture)
$save = [regex]::Replace($save, '(ruleset_version: )"[^"]+"', ('$1"' + $rulesetVersion + '"'))
$save = [regex]::Replace($save, '(ruleset_fingerprint: )"[a-f0-9]+"', ('$1"' + $rulesetFingerprint + '"'))
$save = [regex]::Replace($save, '(content_fingerprint: )"[a-f0-9]+"', ('$1"' + $contentFingerprint + '"'))
$save = ([regex]'level: 5,').Replace($save, 'level: 2,', 1)
$save = $save.Replace('experience: 6500,', 'experience: 900,').Replace('hp: 15,', "hp: $HitPoints,")
$classPattern = '(?ms)(classes: \[\s*\(\s*class_id: "srd2024.class.wizard",\s*level: )5(,\s*hit_die: 6,\s*\),)'
if ([regex]::Matches($save, $classPattern).Count -ne 1) {
    throw "The Wizard class in the playtest fixture changed."
}
$save = [regex]::Replace($save, $classPattern, ('${1}1${2}' + "`n                    (class_id: `"srd2024.class.fighter`", level: 1, hit_die: 10),"))
$save = [regex]::Replace($save, '("core.resource.hit_points": \(\s*current: )15(,\s*maximum: )22', ('${1}' + $HitPoints + '${2}12'))
$save = [regex]::Replace($save, '("srd2024.resource.hit-dice": \(\s*current: )5(,\s*maximum: )5', '${1}2${2}2')
$save = [regex]::Replace($save, '(?m)^\s*"srd2024.spell.(scorching-ray|shatter)",\r?\n', '')
$prepared = '${1}["srd2024.spell.magic-missile", "srd2024.spell.shield", "srd2024.spell.burning-hands", "srd2024.spell.thunderwave"]'
$save = [regex]::Replace($save, '(?ms)(prepared_spells: )\[[^\]]*\]', $prepared)
$save = [regex]::Replace($save, '(?ms)\bslots: \{[^}]*\}', 'slots: {1: (current: 1, maximum: 2)}')
$legacySlots = 'slots: ((remaining: 1, maximum: 2), ' + ((1..8 | ForEach-Object { '(remaining: 0, maximum: 0)' }) -join ', ') + ')'
$save = [regex]::Replace($save, '(?ms)slots: \(\(.*?\)\)(?=,)', $legacySlots)
$save = [regex]::Replace($save, '(?m)^\s*"srd2024.feature.(memorize-spell|scholar)",\r?\n', '')
$save = [regex]::Replace($save, '(?ms)\s*"srd2024.feature.(memorize-spell|scholar)": \[[^\]]*\],', '')
$save = [regex]::Replace($save, '(?ms)(identity: \(\s*name: )""(,\s*pronouns: )""', '${1}"Ada"${2}"they/them"')

New-Item -ItemType Directory -Path (Split-Path -Parent $destinationPath) -Force | Out-Null
Copy-Item -LiteralPath $source -Destination $destinationPath -Recurse
[System.IO.File]::WriteAllText((Join-Path $destinationPath ".storyforge-save.ron"), $save)
Write-Host "Prepared isolated Fighter/Wizard playtest at $destinationPath"
