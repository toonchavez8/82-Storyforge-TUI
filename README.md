# Storyforge TUI

Storyforge TUI is a Rust terminal RPG engine for story-driven campaigns with deterministic rules, validated content packs, visible dice rolls, tactical choices, saves, and replayable consequences.

Current phase: Phase 6 / Guide 13. The level-one character flow and the
magic, inventory, economy, and crafting screens are in place; source-backed W&W
spell and combat rules remain active work. The goal is Phase 23 / Guide 23 at
version 1.23.1. npm/npx packaging stays out of scope until OpenSpec reopens it.
Current content versions are Academy 0.1.163, embedded W&W 1.4-storyforge.175,
standalone W&W 1.4-storyforge.165, D&D 2014 SRD 0.1.6, and D&D 2024 SRD 0.1.7. Save schema 11
remains current. W&W cantrip and spell picks require a selected Wand and sit
immediately before Review.

The 2024 Wizard can recover expended spell slots during a short rest. Press
`R` after casting a leveled spell, select slots with Enter, and press `R` to
finish. A long rest refreshes the 2024 feature. The 2014 version refreshes
when the world clock enters a new day. The [2024](campaigns/srd-2024-wizard/README.md)
and [2014](campaigns/srd-2014-wizard/README.md) playtests have steps.

The Potioneer background grants the source-named Potioneer's Kit and its typed
Tool proficiency. Regular Customer offers recipe choices and access to the
Academy's special stock. Natural Remedies records the Star Grass Salve recipe as known when its
feature is gained during creation or level-up. Core also supports deterministic
recipes: it checks the authored recipe, location, tool, and ingredients, then
produces the standard result without a roll or RNG use. A zero-minute recipe
completes instantly; authored positive durations advance the world clock. The
preview explains the no-roll rule. W&W Appendix A also defines potion quality
from Potion-Making and potioneer's-kit proficiency plus ingredient quality;
that matrix is available for authored recipes. The source still omits Star
Grass Salve's ingredients, so its specific recipe cannot be authored yet. Its
page-91 star-grass formula belongs to Wound-Cleaning Potion. Academy `.151`
saves with Natural Remedies active backfill the recipe ID and replayable event
during the `.152` migration.

Giant's Blood now grants Strength +1, capped at 20, and a once-per-long-rest
reaction to resist one condition inflicted by a modeled hostile spell. The
combat event spends a typed resource, removes only the selected condition from
that spell, and replays from validated snapshots. This does not yet cover
conditions from non-spell magical effects. Its carrying limits are derived
from the ruleset and shown on the character sheet. Goblin Cunning sets Small
size and limits grapple targets accordingly. Rulesets can enable inventory
weight enforcement with authored weights. Occupied-space movement remains open.

Metamorph Magic opens with A for a character who has the feat. Appearance
changes and aquatic adaptation spend a duel action. The Academy's optional
flooded lane demonstrates swimming speed and saves the transformation.

Melofors records Blinded and Deafened as separate typed conditions in both W&W
packs; hearing-dependent checks and extra targets from higher slots remain
unsupported. Nebulus creates a persistent, replay-checked fog area in the
one-opponent duel model. The spellbook selects a point within 120 feet,
upcasting increases the radius, concentration clears the area, and modeled
movement updates area membership and visibility. Full map geometry, general
obscured-attack rules, and dynamic wind dispersal remain open.

Ruleset-configured exhaustion applies the 2014/W&W penalties or 2024 per-level
penalties, level-six death, and profile-specific long-rest recovery; 2014/W&W
recovery consumes tagged food and drink. Brackium Emendo adds exhaustion while
preserving healing and upcasting. The persistent exhaustion level defaults to
zero for older schema-11 saves. Live TUI checks cover W&W Brackium,
provision-gated rest, and D&D 2024 exhaustion; D&D 2014 level 1–5 penalty
checks remain open.

Ne Ustio (W&W PDF page 81) grants typed fire immunity, doubles its duration at
slots 6–9, and adds dragon-fire immunity at slots 8–9. It is a Charm school
bonus, not a general Casting Style pick. Slots 8–9 waive concentration; the duel
has no Fiendfyre or dragon-fire damage sources. A TUI check combined Fierce
Spell with Ne Ustio at slots 7 and 8; ordinary level-up progression remains
unchecked. Novum Spirare grants a 24-hour breathing condition and immunity only
to `ww.damage.inhaled-poison`; regular poison damage still applies. Intellect
characters can cast known ritual spells on themselves with an extra world
minute, no slot, and no upcasting. Novum Spirare and Exhilaro are the supported
examples. Exhilaro grants typed Advantage on saves against becoming frightened
for 10 minutes; its concentration-based laughter and incapacitation clause is
not modeled. Environmental hazards, willing allies, and 25 other ritual-tagged
spells remain open. Finite player conditions persist through world time and can be dismissed
from the Story Conditions screen. In a current-version 80x24 fixture, ritual
casting advanced the clock by one minute per cast without spending slots;
save/resume kept the 14,400-round breathing ward. The Conditions menu dismissed
it without advancing the clock, and the dismissal survived another resume.

All 961 workspace tests pass (177 content, 402 core, 2 character math,
5 creation flow, 375 TUI). Formatting, locked check, strict Clippy, strict
Academy/W&W/D&D 2014/D&D 2024 validation, and Academy doctor pass. A live 80x24
Giant's Blood encounter verified the Incarcerous resist prompt, resource spend,
and condition removal. After the replay fix, Round 2 and the refreshed reaction
survived quit/relaunch in a disposable fixture. Nebulus opponent area-boundary
testing remains open.

Carpe Retractum from W&W PDF page 66 now has a typed Strength-save pull in both
W&W packs. It pulls both duel combatants closer on a failed save and pulls the
caster on a success; higher slots increase both range and pull distance. The
spellbook permits its source-defined cantrip slot upcast while preserving the
ordinary no-slot cast. The duel model still cannot maintain the one-round light
tether or target non-creature objects.
Current doctor fingerprints are ruleset
`308d9457a93f36fb7ef7b1f42b92d0fa66b306e2416b8162692d6b1804b0076f` and
campaign `ccd527d953bcdcdf0b79351e18c6b319a34c1ca0f795a74dede06401b4485e96`.
Ferula adds its Medicine stabilization benefit during duels, and supported
finite conditions persist in world state and age with the world clock. Duel
combat also offers a replay-checked Disarm
contest for each authored opponent-held object at five feet or less; a win
drops the selected object at the opponent's feet. In an isolated 80x24 TUI
run, Strength (Athletics) 21 beat the opponent's 7, dropping the Practice Wand
and leaving the Field Guide held. Quit and relaunch restored Round 2, the
dropped wand, and the Disarm Field Guide action. Tie/loss and 10-foot manual
cases remain open; encounter grip and two-handed use are not represented. In
an isolated 80x24 duel copy with no authored held objects, the five-foot action
list offered Unarmed strike, Grapple, and Move away, but no Disarm action.
An isolated 80x24 weapon test bought and equipped a disposable Practice Sword.
Weapon strike stayed hidden at 30 feet, appeared at five feet, hit AC 12 for 6
slashing damage (1d6+2), and remained available after resuming at Round 5. The
source campaign and save were untouched.
Capto protects one selected opponent-held object from
nonmagical Disarm with Advantage for 100 duel rounds. In a separate isolated
80x24 pack, the caster selected Capto after Wand, protected Practice Wand at
five feet, and set expiry to round 101. Quit/relaunch restored Round 2 and the
active protection; the Disarm menu displayed Advantage and its event rolled
19 and 13 (kept 19) for the opponent against the player's 8. The source
campaign and save were untouched.
Depulso follows W&W PDF page 70: its typed duel effect contests the caster's
Strength check at +8 against the target creature's authored Strength
(Athletics) check, with Advantage when the target is Medium or smaller. A
strict win pushes a creature or drops a selected opponent-held object; ties and
losses preserve position and ownership. Core replay validates the contest and
snapshots; automated checks cover both creature and held-object targets. In an
isolated 80x24 carried-object check, the spellbook selected Field Guide from
two held objects. The caster rolled 11 + 8 with Advantage (9 discarded) = 19
against the holder's 2 - 20 = -18. Field Guide dropped at the opponent's feet
(the -1 casting modifier computed a 0-foot throw), Practice Wand remained held,
and the level-3 slot fell from 2/2 to 1/2. Quit and relaunch restored Round 3
and the saved object/slot state. A separate 5th-level creature upcast check
rolled 26 with Advantage against -15, pushed the Medium opponent 40 feet from
30 to 70, spent the level-5 slot, and restored at Round 2 / 70 feet / 0 of 1
slots after relaunch. The fixtures seeded test spell access, slots, and target
modifiers; production campaign and save were untouched. Worn gear and targets
outside the represented opponent remain unsupported.

Jinxes' Magical Adrenaline now spends a Hit Die and one proficiency-bonus use
as a duel bonus action; long rests restore half the Hit Dice pool and all
feature uses. Hit Dice are visible on the ruleset-configured character sheet. Flipendo also knocks the target prone on a failed Strength save.
Anapneo now stabilizes a downed living duel opponent within 30 feet; the
player's 0-HP defeat and full death-save rules remain outside the current duel.
Parseltongue is available through the House feat choice in both W&W packs. Its
typed Language proficiency appears by name in the generic configured
Languages field; its feature description remains in the configured Features
field.
Veela Charm is a House feat in both W&W packs. Academy creation asks the player
to choose one Charisma skill the character does not already know. In a duel,
the feat adds a once-per-long-rest action against a visible, attracted Humanoid
within 30 feet. The target makes a Wisdom save against 8 + proficiency bonus +
Charisma modifier, with Advantage if hostile. A failure skips the target's
hostile response until the player harms it; a long rest restores the use.
Social follow-up and a non-duel one-hour timer are not modeled. The Academy
sample has no eligible target, so the manual TUI check remains open.
Protego and Protego Maxima declare the `WhenHitByAttack` reaction trigger in
both W&W packs. The content validator requires a caster-only target and a
condition effect. The duel now pauses a qualifying hit when the character has
an available reaction spell, lets the player cast it or take the hit, and
rechecks the saved attack before damage. The combat prompt survives save and
resume; save schema 11 remains current.
An isolated 80×24 playtest selected Protego against a saved 20-vs-AC-16 hit;
the same roll missed after AC rose to 21, with no HP loss. Manual decline and
pending-prompt save/resume checks remain open.
Willpower now receives the typed Spell Deflection feature at class level 3 in
both W&W packs. Duel content can author a hostile spell by ruleset spell ID,
cast level, save DC, and direct/area target membership; the validated enemy
turn resolver and Spell Deflection reaction are implemented. Langlock now adds
a second source-backed reaction for interrupting hostile spell casts. The
Phase 6 tasklist records the remaining effect and duel-model boundaries.
Typed damage resistance, vulnerability, and immunity now apply to supported
spell, movement-trigger, weapon, unarmed, and typed opponent basic-attack
damage. Encounters can author typed resistance, vulnerability, and immunity;
active conditions can grant resistance or vulnerability; player features can
grant all three. One resistance and one vulnerability cancel after save
adjustments; immunity prevents matching damage. Replay recomputes the recorded
markers. Manual 80x24 checks for immunity and vulnerability remain open.

## Run locally

```bash
cargo run -p storyforge-tui -- play --pack campaigns/academy-demo
```

Running without a subcommand remains an alias for the bundled demo campaign.

The [Quiet Observatory](campaigns/srd-2014-wizard/README.md) provides a
2014 Wizard creation and spell-preparation playtest. Its catalog is limited
to the documented selections. The [Glass Observatory](campaigns/srd-2024-wizard/README.md)
provides a 2024 Human Criminal Wizard playtest.

## Dev loop

Rust TUIs do not have browser-style hot module replacement. The closest loop is
watch, rebuild, and rerun.

Install the watcher once:

```bash
cargo install cargo-watch
```

Then run one of these from the workspace root.

On Windows:

```powershell
.\scripts\dev.ps1
.\scripts\dev.ps1 check
.\scripts\dev.ps1 clippy
.\scripts\dev.ps1 test
```

On macOS/Linux/Git Bash/WSL:

```bash
./scripts/dev.sh
./scripts/dev.sh check
./scripts/dev.sh clippy
./scripts/dev.sh test
```

The default `run` mode restarts `storyforge-tui` after file changes. Because the
TUI process owns the terminal while it is running, some edits may not rerun until
you quit the app with `q` or `Esc`.

## Workspace layout

```text
storyforge-tui/
├── campaigns/
│   └── academy-demo/
├── crates/
│   ├── storyforge-core/
│   ├── storyforge-content/
│   └── storyforge-tui/
├── rulesets/
│   ├── dnd-5e-2014-srd/
│   ├── dnd-5e-2024-srd/
│   └── wands-wizards/
├── Cargo.toml
├── README.md
└── rust-toolchain.toml
```

## Crate boundaries

- `storyforge-core`: deterministic game rules and state transitions. It must not depend on terminal rendering or filesystem behavior.
- `storyforge-content`: campaign loading and validation. It depends on `storyforge-core`.
- `storyforge-tui`: executable boundary for terminal UI, command-line behavior, saves, logs, and user-facing errors.

## Content policy

- `campaigns/academy-demo` is the public original demo campaign.
- Bundled rulesets contain schemas, original adapter data, and
  redistributable SRD-compatible baselines, not complete commercial books.
- Private or licensed reference material must stay out of this repository.
- A private campaign pack such as `wizarding-world-private` should live as a sibling private Git repository, not inside this public workspace.
- Local private paths can be stored in ignored config such as `.storyforge.local.toml`.

## Simplified roadmap

Use these task lists as the live project checklist.

### M0: boot workspace

- [x] Create Rust workspace with three crates.
- [x] Add pinned Rust toolchain.
- [x] Add workspace lints.
- [x] Add generated/private file ignores.
- [x] Print engine and content schema diagnostic.
- [x] Commit the initial workspace.

### M1: terminal shell and character creation

- [x] Add terminal lifecycle setup and cleanup.
- [x] Add responsive dashboard shell.
- [x] Add input handling and app state loop.
- [x] Add player character data model.
- [x] Add character creation flow.
- [x] Validate character choices before confirmation.

### M2: first playable MVP

- [x] Load `academy-demo` content from disk.
- [x] Validate pack manifest and stable content IDs.
- [x] Add one branching scene.
- [x] Add visible d20 skill checks.
- [x] Add one short tactical duel.
- [x] Add one consequence or reward.
- [x] Add save, quit, relaunch, and continue.

### M3: explorable alpha

- [x] Add location graph and travel.
- [x] Add inventory and shops.
- [x] Add world clock, schedule hooks, and rest.
- [ ] Add school classes and full schedule simulation.
- [ ] Add quests and objective tracking.
- [ ] Add NPC schedules.
- [ ] Add cantrips, spell slots, flexible casting, and metamagic.
- [x] Add content validation command.

### M4: campaign beta

- [ ] Add factions and reputation.
- [ ] Add companions and relationship memory.
- [ ] Add world phases and regional consequences.
- [ ] Add deeper enemy AI.
- [ ] Add arc gates.
- [ ] Add ending evaluation from accumulated state.

### M5: public release

- [x] Add `storyforge validate --pack <path>`.
- [x] Add `storyforge doctor --pack <path>`.
- [ ] Add release archives.
- npm/npx packaging is not planned and requires an explicit OpenSpec decision.
- [ ] Add checksum validation for bundled native binaries.
- [ ] Verify private content is absent from release artifacts.

### Later version candidates

- [ ] Living school schedules, restocking, and rumors.
- [ ] Relationship gifts, companion downtime, and loyalty missions.
- [ ] Faction-controlled regions and regional consequences.
- [ ] Reactions, terrain, nonlethal objectives, and expanded combat reports.
- [ ] Investigation, correspondence, crafting, spatial travel, and continuity systems.

## Three-arc campaign support

The engine should support a full three-arc campaign without hard-coding one plot.

- Arc I, Reconstruction, levels 1-10: school life, local mysteries, relationships, factions, and first irreversible decisions.
- Arc II, Fracture, levels 11-16: travel, unstable portals, institutional conflict, alliances, betrayals, and continuity from Arc I.
- Arc III, Convergence, levels 17-20: endgame locations, multi-stage plans, boss encounters, artifacts, alliances, and accumulated-state endings.

The detailed plot belongs in campaign data. The engine should model arcs, conditions, effects, world variables, and ending rules.

| Capability | Reconstruction | Fracture | Convergence |
| --- | --- | --- | --- |
| Locations | School and grounds | Regions and first planes | Endgame and epilogue packs |
| Factions | Introductions and internal groups | Alliances and leadership | Final coalition |
| Companions | Recruitment and bonds | Loyalty and departure | Final commitment and epilogues |
| Pressure | Early warnings | World changes | Ending eligibility |
| Combat | Duels and local threats | Group objectives | Multi-stage encounters |
| Choices | Personal and local | Political and strategic | World-defining |

The [three-watch fixture](campaigns/arc-demo/README.md) exercises the engine
with short level ranges, persistent decisions, faction continuity, protected
transition saves, and three ending families.

## Verification

Run these before milestone commits:

```bash
cargo fmt --all
cargo check --workspace --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo run -p storyforge-tui -- validate --pack campaigns/academy-demo --strict
cargo run -p storyforge-tui -- validate-ruleset --ruleset rulesets/wands-wizards --strict
cargo run -p storyforge-tui -- doctor --pack campaigns/academy-demo
cargo run -p storyforge-tui -- headless --pack campaigns/academy-demo --route victory
git status --short
```

## Manual World Playtest

Run `cargo run -p storyforge-tui -- play --pack campaigns/academy-demo`, finish
character creation, then press `m` to open the map. Select a route with
`Up/Down` and press `Enter`. Press `n` once to advance one travel hour, quit
with `q`, relaunch the same command, and press `m` again to verify the active
journey resumes. Press `n` until arrival, then press `r` to verify rest advances
the clock and restores HP at a rest-enabled location.

## License

This workspace currently declares `Apache-2.0` in `Cargo.toml`.


## Playtest Lumos and Nox — 2026-12-19

Run `cargo run -p storyforge-tui -- play --pack campaigns/academy-demo`.
During creation, select a Casting Style cantrip named Lumos/Nox. At the
Rain Gate, press `p`, select Lumos/Nox, press `z`, then `Enter` to cast.
Return with `Esc` and choose the gate inscription. Press `c` to inspect the
active light. In the story, press `x` and `Enter` to dismiss it with Nox.
Quit with `q` and relaunch to check the saved state.

The sheet reports the bright cone and dim extension. Directed visibility and
opaque coverings still require a spatial lighting model.


## Playtest laboratory permission — 2026-12-19

From the workspace, make an isolated Academy copy and install the two fixtures.

```powershell
New-Item -ItemType Directory -Force target | Out-Null
$pack = Join-Path (Resolve-Path target).Path ('lab-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $pack | Out-Null
Get-ChildItem -LiteralPath campaigns/academy-demo -Force |
    Where-Object Name -NotLike '.storyforge-save.ron*' |
    Copy-Item -Destination $pack -Recurse
Copy-Item crates/storyforge-content/tests/fixtures/academy-brewing-permission.ron (Join-Path $pack 'recipes.ron') -Force
Copy-Item crates/storyforge-content/tests/fixtures/academy-brewing-arrival.ron (Join-Path $pack 'scenes/arrival.ron') -Force
cargo run -p storyforge-tui -- validate --pack $pack --strict
cargo run -p storyforge-tui -- play --pack $pack
```

Copy the recipe at the laboratory, then press `b` to preview it. Brewing
requires permission, the kit, and ingredients. Return with `Esc` and ask Iren
for access. Use `m` to travel to Lantern Row, advancing each hour with `n`.
Press `S` to buy a Brewing Kit, Clean Water, and Common Herb. Return to Academy
Grounds through the map. Press `b`, choose an assessed grade with Left/Right,
and press Enter to brew. Quit with `q` and relaunch to verify the permission
and finished tonic remain saved.

## Playtest potion analysis

Make an isolated copy of the Academy pack and install the analysis fixtures.

```powershell
New-Item -ItemType Directory -Force target | Out-Null
$pack = Join-Path (Resolve-Path target).Path ('analysis-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $pack | Out-Null
Get-ChildItem -LiteralPath campaigns/academy-demo -Force |
    Where-Object Name -NotLike '.storyforge-save.ron*' |
    Copy-Item -Destination $pack -Recurse
Copy-Item crates/storyforge-content/tests/fixtures/academy-potion-analysis.ron (Join-Path $pack 'recipes.ron') -Force
Copy-Item crates/storyforge-content/tests/fixtures/academy-analysis-arrival.ron (Join-Path $pack 'scenes/arrival.ron') -Force
Copy-Item crates/storyforge-content/tests/fixtures/academy-analysis-shops.ron (Join-Path $pack 'shops.ron') -Force
cargo run -p storyforge-tui -- validate --pack $pack --strict
cargo run -p storyforge-tui -- play --pack $pack
```

Choose Willpower and learn Specialis Revelio during creation. Ask Iren for
laboratory access. Travel through the map to Lantern Row. Close the map with
`Esc`, press `S`, and buy a Brewing Kit and Mending Tonic. Return to Academy
Grounds through the map. Open `b`, then press `x` to analyze. The preview
shows the spell slot and Potion-Making check.
Press Enter to confirm. The potion and slot are spent on either outcome.
Success adds the recipe to the `b` list. Quit with `q` and relaunch to verify
the saved result. A long rest restores spell slots for another attempt.

The fixture uses an authored DC of 12. The source leaves the DC unspecified.
The isolated success playtest used DC 1 to make the result deterministic.

## Playtest magic consumable identification

Create an isolated Academy copy and install the identification profile. The
shop fixture makes a Mending Tonic available for purchase.

```powershell
New-Item -ItemType Directory -Force target | Out-Null
$pack = Join-Path (Resolve-Path target).Path ('identification-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $pack | Out-Null
Get-ChildItem -LiteralPath campaigns/academy-demo -Force |
    Where-Object Name -NotLike '.storyforge-save.ron*' |
    Copy-Item -Destination $pack -Recurse
Copy-Item crates/storyforge-content/tests/fixtures/academy-analysis-shops.ron (Join-Path $pack 'shops.ron') -Force
$catalog = Join-Path $pack 'ruleset/catalog.ron'
$source = [IO.File]::ReadAllText($catalog)
$profile = [IO.File]::ReadAllText((Resolve-Path crates/storyforge-content/tests/fixtures/academy-magic-item-identifications.ron).Path).Trim()
[IO.File]::WriteAllText($catalog, $source.Insert(1, "`n    magic_item_identifications: $profile,`n"), [Text.UTF8Encoding]::new($false))
cargo run -p storyforge-tui -- validate --pack $pack --strict
cargo run -p storyforge-tui -- play --pack $pack
```

Choose Willpower and learn Specialis Revelio during creation. Travel to Lantern
Row from `m`, advancing the journey with `n`. Close the map, open `S`, and buy
a Mending Tonic. Close the shop and open `I`. Select the carried tonic and press
`Y` to preview identification. Use left and right to choose the slot and Enter
to cast. An unavailable slot leaves the character and item unchanged. The
identified properties and usage appear in the details panel. Quit and relaunch
with the same pack to verify the identification and spent slot persist.

The fixture covers unique consumables. Area scanning and dynamic spell provenance
remain outside this slice.

## Playtest the Academy school route

Create an isolated copy to keep your existing save untouched.

```powershell
New-Item -ItemType Directory -Force target | Out-Null
$pack = Join-Path (Resolve-Path target).Path ('school-route-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $pack | Out-Null
Get-ChildItem -LiteralPath campaigns/academy-demo -Force |
    Where-Object Name -NotLike '.storyforge-save.ron*' |
    Copy-Item -Destination $pack -Recurse
cargo run -p storyforge-tui --locked -- validate --pack $pack --strict
cargo run -p storyforge-tui --locked -- play --pack $pack
```

After creation, focus the actions with `j`. Study the Charms notes and ask Iren
about the runes at the Rain Gate. Open `K` and attend Charms before the
grace period ends. The class moves the clock to 00:30. Take the service stair
to the grounds. Open `S` to buy rune chalk and `P` to start a puzzle.
Use Left and Right to change puzzles, and choose answers, hints, or a paid
bypass. The side-passage puzzle completes the side quest.

Open `X`, choose a preparation, and take the exam with Iren's help or on your
own. Press `H` to inspect cohort points and `l` to inspect quest progress.
Enter either practice lane to complete the main quest. The `K` screen also
offers Metamorphosis sessions at 01:00 and 02:00. Wait on the map with `m` and
`W` to reach each session. Attending both unlocks the training feature.

Quit with `q` and relaunch the same pack. Check `l`, `K`, `H`, `P`, and
`X` for the saved results. To exercise a missed class, start a fresh copy and
wait past its attendance window. The timed-quest and alternate schedule
fixtures remain available under `crates/storyforge-content/tests/fixtures`.

## Playtest Remarkable Aim

Start an isolated Academy copy using the school-route instructions above. During
creation, select Remarkable Aim as the House Feat and Devicto as a cantrip.
At the Rain Gate, take the service stair and choose the covered practice lane.
The combat panel shows three-quarters cover for the Rain Wraith. Open `p`,
select Devicto, press `z`, and confirm. The spell attack uses the half-cover
bonus. A character with another feat faces the three-quarters-cover bonus.
Quit and reopen the copy to confirm the duel and character persist.

## Playtest reaction blocking

Create an isolated Academy character who knows Devicto and Protego. At the
Rain Gate, take the service stair and choose the Impedimenta practice echo.
Cast Devicto and confirm. If the Wisdom save fails, Impedimenta prevents
reactions. Cast Devicto again and observe the echo's attack resolve without a
Protego prompt. Quit and resume between casts to check the saved condition.
Repeat with a fresh copy if the initial save succeeds.

To test the action restriction, also select Episkey during creation. Once
Impedimenta takes effect, cast Episkey on yourself as a bonus action. The
combat menu offers End turn and available movement. End the turn to let the
echo respond and resolve the next Wisdom save.

With a character who knows Sagittario and has a 2nd-level slot, repeat the
practice and cast Sagittario at 2nd level while Impedimenta is active. The
combat log records one arrow attack. After the condition ends, the same cast
records two.

To test delayed casting, repeat the Impedimenta practice and cast Devicto
while affected. A casting-delay roll of 11 or higher offers Complete delayed
spell on the next turn. Quit and resume to check that the action remains
available. Completing it resolves the spell. Choosing another action lets the
spell expire. Repeat with a fresh copy if the roll is 10 or lower.

The hostile-caster delay and resume playthrough runs against an isolated
Academy fixture with a modified Devicto. Run
`cargo test -p storyforge-tui --test transcript_playthrough academy_hostile_spell_delay --locked`
to exercise the terminal path. The fixture leaves the bundled spell data
unchanged.

## Playtest Martial Artist

Create an isolated Academy copy using the school-route instructions above.
Choose Martial Artist as the House Feat. Take the service stair and choose
the ward-bearing echo practice. Grapple the nearby opponent. Choose
Unarmed strike. On a hit, the combat log records the d6 damage roll and your
Strength modifier. A critical hit rolls two d6. Quit and reopen the copy to
verify the feat remains on the `c` sheet.

The automated terminal test uses a nearby, low-AC target in a disposable
fixture. Run `cargo test -p storyforge-tui --test transcript_playthrough --locked academy_martial_artist`
to repeat it.

After grappling the opponent, resume and choose Unarmed strike again. The
attack roll shows Advantage while the grapple remains active. The isolated
terminal check runs with
`cargo test -p storyforge-tui --test transcript_playthrough --locked academy_martial_artist_attacks_with_advantage`.

After a successful Unarmed strike, choose Grapple (bonus action) to attempt
the contest before the enemy acts. Choose End turn to decline. You can quit
at this prompt and resume with the same choice. The terminal test above
covers accepting the offer after resuming.

While holding the opponent, choose Martial Artist: Pin. A successful contest
restrains both participants. Resume and choose Release grapple to end the
hold and its restraint. An opponent who wins an escape contest also ends
the hold. The terminal test above covers Pin and release.

While holding the opponent, choose Martial Artist: Takedown. A successful
grapple contest makes one unarmed strike and knocks the opponent prone,
including when the strike misses. Resume to inspect the prone condition.
The terminal test above covers Takedown.

While holding the echo, choose Martial Artist: Disarm Ward Pin. Leave on
success drops the pin at the echo's feet. Take on success adds the pin to your
inventory and ends the grapple. The take option requires inventory space.
Quit and resume to inspect the item or the remaining grapple. The isolated
terminal test covers taking the pin after resuming.

## Playtest Lycanthropy benefits

Lycanthropy is available in the House Feat choices. The terminal test creates
an isolated Academy copy and tags a scent check. Run
`cargo test -p storyforge-tui --test transcript_playthrough --locked academy_lycanthropy`
to verify the Advantage and saved feature. Custom scenes can use the `Smell`
check tag with `ww.skill.perception`.

## Playtest the full-moon calendar

In an isolated Academy copy, open the world planner with `D`. It shows the
first full-moon night from Day 1 at 18:00 to Day 2 at 06:00. On the map, use
`W` and select 120 minutes nine times. Open `D` again to see the active night,
then quit and resume. The Academy's 28-day cycle is an example chosen for the
campaign. Lycanthropy changes the character's control at sunset and sunrise.

Run `cargo test -p storyforge-tui --test transcript_playthrough --locked academy_lunar_calendar`
to repeat the terminal and resume check.

## Playtest lunar recovery

Use the isolated Lycanthropy fixture in
`cargo test -p storyforge-tui --test transcript_playthrough --locked academy_lycanthropy_recovery`.
Open the character sheet with `c`, then close it and wait until Day 1 at 18:00.
The sheet shows Constitution reduced by 3 and two exhaustion levels. Resume
and wait until Day 5 at 00:00 to see both penalties expire. Long rests remove
ordinary exhaustion while the two lunar levels remain active.

## Playtest Headmaster control

Choose Lycanthropy as the House Feat in the Academy. On the map, wait until
Day 1 at 18:00. The header shows Headmaster control and the character sheet shows
Chaotic Evil. Choose actions as the Headmaster during the night. At Day 2 at
06:00, normal player control and alignment return. Waiting or resting across a
boundary stops there. Run
`cargo test -p storyforge-tui --test transcript_playthrough --locked academy_lycanthropy_transformation`
to verify the terminal route and resume.

## Playtest carrying limits

Create an isolated Academy copy and add the example weights to its catalog.
The fixture assigns a 100 lb brewing kit for this exercise.

```powershell
New-Item -ItemType Directory -Force target | Out-Null
$pack = Join-Path (Resolve-Path target).Path ('carrying-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $pack | Out-Null
Get-ChildItem -LiteralPath campaigns/academy-demo -Force |
    Where-Object Name -NotLike '.storyforge-save.ron*' |
    Copy-Item -Destination $pack -Recurse
$catalog = Join-Path $pack 'ruleset/catalog.ron'
$source = [IO.File]::ReadAllText($catalog)
$weights = [IO.File]::ReadAllText((Resolve-Path 'crates/storyforge-content/tests/fixtures/academy-inventory-weights.ron').Path)
[IO.File]::WriteAllText($catalog, $source.Insert($source.IndexOf('(') + 1, "`n$weights"), [Text.UTF8Encoding]::new($false))
cargo run -p storyforge-tui -- validate --pack $pack --strict
cargo run -p storyforge-tui -- play --pack $pack
```

Choose a character without Giant's Blood and with Strength 13 or less.
Travel from `m` to Lantern Row, advance both legs with `n`, and open `S`.
Buy the Brewing Kit twice. The second purchase exceeds the carrying limit.
Open `I` to see the weight, then quit and resume to verify it remains saved.
Run `cargo test -p storyforge-tui --test transcript_playthrough --locked academy_carrying_limit`
to repeat the isolated playthrough.

## Playtest scene light - 2026-12-22

Run `./scripts/prepare-scene-light-playtest.ps1` with a fresh destination, then
play the resulting pack. At the Rain Gate, press `p`, select Lumos/Nox, press
`z` and Enter, then return with Esc. Search for another route. Look at the
near, middle, and far alcove markers. They show bright light, dim light, and
darkness respectively. Quit and resume to check the light. Use `x` and Enter
in the story to dismiss it and repeat the near observation.

## Playtest Survivalist rest watch - 2026-12-22

Run `./scripts/prepare-survivalist-watch-playtest.ps1` with a fresh destination
and play the copy. At the Rain Gate, search for another route. Choose
`Rest while keeping watch`. Survivalist prevents the surprised opening after
one hour. Resume during the encounter to check the saved state.

Prepare another copy and choose `Rest without keeping watch` to see the
ordinary opening. For a character without Survivalist, use
`./scripts/prepare-keen-mind-hints-playtest.ps1` with a fresh destination and
choose the watched rest. The interrupted rest grants no long-rest recovery.
