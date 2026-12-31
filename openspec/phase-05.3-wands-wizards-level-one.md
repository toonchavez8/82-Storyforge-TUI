# Phase 5.3: Wands & Wizards level-one creation

Impedimenta delays affected action spells on a d20 roll of 11 or higher.
Players and hostile encounter casters can complete the spell on their next
turn. The Phase 6 tasklist records the replay and save checks.

Status: level-one creation and numeric class magic progression are implemented
and verified. The Veela Charm skill choice now survives its prerequisite check
and save/resume; remaining feat actions and class/school rules keep this phase
active.

## Intent

Use the Wands & Wizards source PDF as the design reference for the Academy's
level-one character-creation flow. The runtime must keep the ruleset pack in
charge of vocabulary, ordering, option data, and mechanical effects. The TUI
may present the flow, but it must not encode House, Blood, Casting Style,
School, skill, or spell rules in Rust.

Source reference:

```text
Wands & Wizards - Harry Potter 5e.pdf
```

The PDF is a design and content reference only. It is not a runtime
dependency.

## Accepted decisions

- House maps to the shared `Species`/ancestry slot used by the generic model.
- Blood is a separate `Heritage` selection and is never folded into House. The
  supplied W&W PDF does not give Blood its own character-creation mechanic, so
  the current choice records family history without adding invented modifiers.
- Casting Style maps to the generic `Class` slot.
- School of Magic maps to the generic `Subclass` slot.
- Wand, Background, Starting Equipment, Familiar, Feat, Skills, and Starting
  Magic are separate categories.
- `History of Magic` is the canonical skill label. The ruleset pack does not
  retain the source label `Magical Theory` as a display name or import alias.
- Herbology uses Intelligence. Potion-making uses Wisdom.
- Saving throws and named skills use separate proficiency domains.
- Class-valid skill choices are represented as option prerequisites, not TUI
  conditionals.
- Willpower and Technique choose one of their School of Magic's two level-one
  features. Intellect chooses a School at level one and receives both of its
  features at level 3. Auror Training and Natural Remedies also ask for their
  source-defined skill choices during creation.
- Level-one spells are chosen from ruleset-defined options with declarative
  `LearnSpell` effects. The Academy offers the source's exact class counts:
  Willpower chooses four cantrips and three spells, Technique chooses four and
  four, and Intellect chooses six and six. These remain known spells; the W&W
  profile does not prepare spells during a long rest.
- Source descriptions that need tables or callouts use typed detail blocks,
  not delimiter parsing in the renderer.
- Completed characters retain the generic aggregate as authoritative source
  state. The legacy `PlayerCharacter` remains a compatibility projection while
  gameplay migration finishes.
- Creation-time grants continue to serialize as
  `CharacterAggregate.inventory: Vec<ContentId>`; repeated IDs represent
  multiple copies and older option IDs render through the sheet's option-title
  fallback. Phase 6 adds a separate runtime `GameState.inventory` for stacks
  and unique instances, plus `GameState.equipment`.
- The equipment increment advanced the Academy campaign to `0.1.2` and its
  W&W ruleset to `1.4-storyforge.3`; the standalone W&W pack reached
  `1.4-storyforge.4` for its skill and School of Magic data. The spell-choice
  increment advanced the Academy campaign to `0.1.3` and both W&W rule packs
  to `1.4-storyforge.5`. The final-step spell-order change advances the Academy
  campaign to `0.1.4` and its embedded W&W ruleset to `1.4-storyforge.6`; the
  standalone W&W pack stays at `1.4-storyforge.5`. Campaign-pack and ruleset
  schema versions stay unchanged. Save schema 3 adds runtime
  inventory and equipment to `GameState`; schema-2 saves migrate with empty
  defaults when their campaign and ruleset fingerprints match. Content changes
  remain gated by fingerprints: a schema-2 save with different content
  fingerprints is rejected in place and reported without archiving or rewriting
  the primary save or backup. No automatic migration applies to content
  changes. The ignored Academy save in this workspace still carries version
  `.1` and remains unavailable under the new fingerprints.

## Academy creation order

The campaign-owned ruleset currently declares this order:

1. House
2. Casting Style
3. School of Magic
4. School Feature (Willpower and Technique only)
5. Auror Training Skills when Auror Training is selected
6. Natural Remedies Skill when Natural Remedies is selected
7. Background
8. Wand
9. Starting Equipment
10. Familiar
11. Blood
12. House Feat
13. Wizarding Skills
14. Identity
15. Ability Scores
16. Ability Adjustments
17. Willpower Cantrips (Willpower only)
18. Willpower Spells Known (Willpower only)
19. Technique Cantrips (Technique only)
20. Technique Spells Known (Technique only)
21. Intellect Cantrips (Intellect only)
22. Intellect Spells Known (Intellect only)
23. Review

The starting spell choices are the last creation choices. They follow the wand,
identity, ability scores, and House adjustments, then lead straight to Review.
Keep them in character creation: the W&W level-one tables give each Casting
Style its starting cantrip and known-spell counts. Each spell step is hidden and
rejected until both its Casting Style and a Wand are selected. Later spell
replacement is a level-up choice, not long-rest preparation. The order test
checks the wand, identity, abilities, adjustments, explicit Wand gating,
contiguous spell steps, and immediate Review.
School of Magic spells are separate: the rules grant each automatically when
the character has its source School or feature and gains a spell slot of the
listed level. They are not manual creation or level-up choices. Feature grants
without a slot-level gate become eligible when that feature is active. Bonus
spells keep their source, do not count against class spells-known limits, and
cannot be replaced by class progression.

The order is data. Adding or removing a step must not require a Rust enum
variant or a new TUI branch.

The standalone and Academy catalogs now define all 40 cantrips and 28
first-level spells in the shared list on PDF page 65. The Academy offers 39
manual cantrip and 29 first-level options to each Casting Style; Anapneo is an
automatic grant for characters who chose Healing. Class and school
prerequisites are checked by content tests. Calvorio remains available because
its page 71 entry calls it a first-level Jinx, though page 65 omits it from the
shared index.
The three confirmed second-level records, Engorgio, Expelliarmus, and
Stupefy, are Charms; Incendio is a first-level Transfiguration spell and
Locomotor a first-level Charm. The complete spell text, higher-level spell
options, school-granted learning rules, and level-up flow remain open.

Numeric casting progression for Willpower, Technique, and Intellect covers
levels 1–20 in both packs. The tables include proficiency bonus, cantrips and
spells known, slot maxima, Sorcery Points, Metamagic choices, and two
known-spell replacements on level-up. The W&W PDF's slot table is on page 10;
the class tables are on pages 12, 14, and 16.

## Runtime model

`RulesetCatalog.creation_steps` stores ordered steps. Each step is one of:

- `Category(category-id)` for a ruleset category.
- `Identity` for name and pronouns.
- `AbilityScores` for the existing deterministic roll/point-buy editor.
- `AbilityAdjustments` for assigning flexible increases granted by selected
  ruleset options or features.
- `Review` for final validation and confirmation.

`CharacterDraft.selections` stores selected option IDs by category. Each step
may declare prerequisites. The configured reducer skips inactive steps,
validates category ownership, count limits, and option prerequisites, and
removes dependent selections when an earlier choice changes.

`CharacterOptionDefinition.details` stores prose, callouts, and rectangular
tables. The TUI renders these blocks in the existing creation details drawer.

## Current implementation boundary

Implemented:

- Ordered configured creation steps.
- Campaign-owned Academy ruleset content.
- Category selection and multi-select support.
- Option and step prerequisite filtering, reducer validation, and stale-choice
  cleanup.
- Generic aggregate construction from configured selections.
- Ruleset-driven, Casting Style-filtered choices for the class-specific
  cantrip and leveled-spell counts, with typed `LearnSpell` effects.
- Typed option details and strict table validation.
- HP rendering through Ratatui `LineGauge` with thick symbols and themed
  filled/unfilled styles.
- Level-one class rules follow the supplied class tables: Willpower uses d10,
  Charisma, 4 cantrips, 3 known spells, 2 first-level slots, and Armor Class
  13 + Dexterity; Technique uses d6, Wisdom, 4 cantrips, 4 known spells, and
  2 first-level slots; Intellect uses d8, Intelligence, 6 cantrips, 6 known
  spells, and 2 first-level slots. All three start with zero sorcery points.
  Intellect's Ritual Casting is displayed as a class feature; ritual spell
  resolution still belongs to the later magic phase.
- Typed item definitions, `GrantItem` effects, and a generic Equipment panel
  that resolves item names and groups repeated IDs. Student's Pack contents
  are modeled as campaign data. Strict catalog checks, focused tests, and a
  manual create/save/resume playtest pass.
- Level-one school feature selection for all six Schools of Magic. Willpower
  and Technique choose one feature; Intellect's conditional step is skipped.
  Auror Training grants two class skill choices; Natural Remedies grants one.
  Curse-Breaking and Fortune Teller add their source-defined kits and tool
  proficiencies.
- Automatic School of Magic and feature spell grants at their source-defined
  slot thresholds, including feature grants without a matching slot gate.
  Learning and event replay preserve bonus-spell provenance; class spell limits
  and replacement rules exclude these grants. Exact Academy content migration
  adds only missing grants to older characters so previously known legacy
  spells retain their original status.

Still open:

- Resolve remaining school-feature effects in spell, initiative, check, and
  saving-throw systems and complete missing class and School of Magic level
  rules.
- Full spell text and remaining higher-level class spell options and effects.
- Generic long-rest spell preparation and selection for rulesets that grant
  those actions. The W&W profile uses known spells and has no rest-time
  preparation step.

## Historical spell-grant verification (2026-11-26)

The Academy campaign is `0.1.44`, its embedded W&W ruleset is
`1.4-storyforge.46`, and the standalone W&W ruleset is `1.4-storyforge.40`.
The Academy compatibility path upgrades embedded ruleset `.45` saves to `.46`
and backfills missing bonus spells without marking already-known legacy spells
as bonus grants. Save schema 11 is unchanged. The current Academy doctor
fingerprints are ruleset `0ed9bea0443da8026662ed543d60cd56f9312be4d9f82056ee7f0a109b5b64fc`
and campaign `cd4937ea27fb38fb0ea85a83eb9edc286193803f23adf77a211aa40fc933613a`.

The strict content suite checks all four School tables, the Legilimens feature
grant, Secret-Keeper's Fidelius Mysteria Celare grant, spell levels, source
references, duplicate grants, and exclusion from manual class and creation
choices. Core tests cover slot eligibility, event replay, bonus counts, and
replacement rejection. The Academy migration test preserves an existing
Anapneo choice and adds only the missing Intus Sunt grant. The full workspace
suite reports 423 passing tests; formatting, locked check, strict Clippy,
strict Academy/W&W/2014/2024 validation, and `doctor` pass.

Manual TUI check passed on 2026-11-26 in an isolated Academy copy at 80x24.
Created Mara Vale as a Gryffindor Willpower caster, selected a School of Magic,
feature, Wand, equipment, Familiar, Blood, feat, skills, identity, abilities,
and spell choices. Starting spells appeared only after Wand and the other
required choices; Review followed immediately. The `c` sheet showed the
completed identity and derived HP/AC, and `p` showed four cantrips plus three
known leveled spells. After quitting and reopening the copy, the character and
known spells remained. The broader 36-case creation fixture covers the other
House, Casting Style, and Student's Pack combinations.

## Current source-backed feat slice (2026-12-04)

The page-54 Parseltongue Innate Feat is available in the House feat choice in
both W&W packs. Its feature says the character can speak Parseltongue and
magically comprehend and communicate with snakes and snake-like beasts. A
typed `Language` proficiency records `ww.language.parseltongue`; the generic
configured sheet's `Languages` field displays the resolved name, while its
Features field retains the description. No W&W-specific sheet layout or saved
field was added. The creation order and spell selection step are unchanged.

Academy `.114` / campaign `0.1.106` upgrades to `.115` / `0.1.107` only with
the exact predecessor ruleset/campaign fingerprints
`51b9db01e16458a1fb899d8cd5956d1f6f669ccef8e35ae8ab14fb15aeabbff6` /
`6a12e397ef303d56c8d9676807bf3300e711e4c927dc61ab4992dbf60692461f`.
Standalone W&W `.108` to `.109` patch compatibility is tested. Save schema 11
remains unchanged. The content test applies the feature in both packs; the UI
test renders the actual Academy configured sheet; migration/resume tests
preserve the character and combat state. All 722 workspace tests pass, along
with formatting, locked check, strict Clippy, strict Academy/embedded and
standalone W&W, D&D 2014/2024 validation, and Academy doctor. Current doctor
fingerprints are ruleset
`faf42e1cb7e7fac44f02b4dcb4c3c59e0b0801d908d385be22361befff3b0bed` and
campaign `40bd4735b758ee3a7d9cda64bddec988beb8a8cd4bff6ea35745ea5590f49dab`.

Manual Veela selection, completed-character sheet display, and save/resume are
recorded below. The other Innate Feats and source feat effects, plus
language-aware dialogue, remain open work.

## Veela Charm skill-choice prerequisite repair (2026-12-10)

The page-54 Veela Charm choice grants one untrained Charisma skill. The chosen
option's `Not(HasSkillProficiency(...))` prerequisite had been re-evaluated
after applying that same option's `GrantProficiency` effect, which removed the
choice immediately. Core now checks an option's prerequisites against the
other selected options, and the TUI uses the same rule to keep a selected
choice available when revisiting the step. Other selected choices still block
a duplicate proficiency.

In an isolated 80x24 Academy fixture, selecting Veela Charm showed the skill
step after Casting Style skills; Deception was hidden because the draft already
granted it. Selecting Intimidation advanced to Identity. The character then
completed Review with starting spell picks after Wand and immediately before
Review. The configured `c` sheet displayed Intimidation at +6. After quitting
and reopening the copy, the character and its Veela proficiency remained. Core
regression tests cover selection retention, final draft validation, and
rejection when another choice already grants the skill. The TUI test covers
the selected option remaining available on revisiting the picker. No content
version, fingerprint, or save-schema change was needed. The charm action,
Wisdom save, hostile-target Advantage, timed Charmed condition, and long-rest
recharge remain Phase 6 work.

## Remarkable Aim and cover

The source's Remarkable Aim feat reduces cover for the character's ranged
spell attacks. Both Wands & Wizards packs expose the feat and configure half
and three-quarters cover. Ordinary attacks and Dexterity saves retain their
normal cover bonuses. Full cover still prevents direct targeting.

The Academy includes a separate covered practice lane. The engine records the
adjusted target AC in the spell event and verifies it during replay. Academy
`.160` saves migrate to `.161` only when both predecessor fingerprints match.
The feat adds no persistent character fields.

## Verification requirements

Every change to this slice must pass:

```text
cargo fmt --all
cargo check --workspace --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo run -p storyforge-tui -- validate --pack campaigns/academy-demo --strict
cargo run -p storyforge-tui -- validate-ruleset --ruleset campaigns/academy-demo/ruleset --strict
cargo run -p storyforge-tui -- doctor --pack campaigns/academy-demo
```

Manual TUI checks:

- Start a new Academy campaign and confirm the declared step order.
- Verify a skill option from another Casting Style is hidden and rejected if
  submitted directly.
- Verify Willpower and Technique get a School Feature step, Intellect skips it,
  and changing the Casting Style removes now-invalid school-feature choices.
- Verify each Casting Style sees only its own cantrip and spell steps, can
  choose the source-defined number of entries, and loses those picks when the
  Casting Style changes.
- Choose Jinxes/Auror Training and Healing/Natural Remedies to verify their
  conditional skill-choice steps appear; switch away and verify stale choices
  are removed.
- Open `i` on House, Casting Style, and Wand options and verify the detail
  blocks remain readable.
- Confirm a selected House changes the palette without changing the ruleset
  data.
- Complete creation, open the character sheet with `c`, and verify HP, saves,
  skills, spells, and wand details.
- Quit and resume the campaign to verify the creation state and fingerprints.

## Martial Artist — 2026-12-19

The W&W PDF page 55 grants a d6 for unarmed strike damage. Both packs now
offer the feat and grant a typed damage die. A hit rolls the die with the
Strength modifier, and a critical hit rolls two dice. Other unarmed damage
bonuses still apply. Core verifies the recorded roll during replay.

The exact Academy `.165` save upgrades to `.166` and standalone W&W `.156`
upgrades to `.157`. Save schema 11 remains current. The bonus-action grapple,
advantage against a grappled target, and Pin, Takedown, and Disarm maneuvers
remain open.

Martial Artist also grants Advantage on attacks against a creature grappled
by the character. The current duel tracks the player's grapple through its
Grapple Contest condition. Core combines Advantage with other attack modes
and checks it on replay. Exact Academy `.166` saves upgrade to `.167`, and
standalone W&W `.157` upgrades to `.158`. The bonus-action grapple and
three maneuvers remain open.

A successful unarmed hit now offers the Martial Artist's optional
bonus-action grapple before the opponent acts. The player may take the
grapple or end the turn. The choice persists through save and resume.
Exact Academy `.167` saves upgrade to `.168`, and standalone W&W `.158`
upgrades to `.159`. Pin, Takedown, and Disarm remain open.

Pin spends an action on another grapple contest against a creature held by
the character. Success restrains both participants until the grapple ends.
The player can release the hold without spending an action. An opponent's
successful escape also ends the linked restraint. Core validates the contest
and condition snapshots during replay.

Exact Academy `.168` saves upgrade to `.169`, and standalone W&W `.159`
upgrades to `.160`. Save schema 11 remains current. Takedown and Disarm
remain open.

Takedown spends an action on a grapple contest. Success makes one unarmed
strike and knocks the held opponent prone, even when the strike misses.
Core uses the ordinary unarmed damage rules and validates the contest,
strike, and prone condition during replay. The opponent may still escape
the grapple. Exact Academy `.169` saves upgrade to `.170`, and standalone
W&W `.160` upgrades to `.161`. Disarm remains open.

Lycanthropy's source-defined benefits increase Strength and Constitution by
one, to a maximum of 20, and grant Advantage on smell-based Perception checks.
Both catalogs define these benefits. The feat stays out of default creation
until the full-moon transformation, loss of player control, and recovery
penalties are implemented. An opt-in fixture exercises the benefits in the
terminal. Exact Academy `.171` saves upgrade to `.172`, with schema 11 current.

Full-moon timing comes from an optional campaign lunar cycle. The Academy
example has a 28-day cycle with sunset at 18:00 and sunrise at 06:00. The world
planner shows the current or next night. This calendar supplies timing for the
future transformation and recovery rules. Exact Academy `.172` saves upgrade to
`.173` with schema 11 unchanged.

Lycanthropy now applies the recovery penalties from full-moon sunset through
the end of the third following calendar day. Constitution falls by 3, its saves
have Disadvantage, and two exhaustion levels remain active throughout recovery.
Long rests can remove stored exhaustion while the two lunar levels remain.
The character sheet shows effective scores and exhaustion. The source scores
remain unchanged, and the feat stays outside default creation until full-moon
transformation and Headmaster control are implemented.

Lycanthropy is now selectable in both W&W packs. At full-moon sunset, the
character transforms and their effective alignment becomes Chaotic Evil until
sunrise. The terminal identifies Headmaster control and records the chosen
actions. Ordinary player commands are rejected during the transformation.
Waiting and resting stop at a control boundary, and interrupted rests grant no
recovery. The source does not define additional werewolf combat statistics.
Exact Academy `.174` saves upgrade to `.175` with schema 11 unchanged.

Martial Artist Disarm spends an action on a grapple contest against a held
object. On a win, the player can leave the object at the target's feet or take
its linked inventory item and end the grapple. Taking requires an authored
item and enough inventory space. Core checks the transfer during replay.
Exact Academy `.170` saves upgrade to `.171`, and standalone W&W `.161`
upgrades to `.162`. Save schema 11 remains current.

## Goblin Cunning occupied-space movement — 2026-12-20

Both W&W catalogs grant the typed occupied-space movement feature. In the
current one-dimensional duel, a Small character with Goblin Cunning can cross
an explicitly larger opponent. Crossing requires enough movement for the path
and the occupied space's extra cost. Ordinary movement stops at the space
boundary. Areas remain fixed when the player changes sides.

Exact Academy `.175` saves upgrade to `.176`, and standalone W&W `.165`
upgrades to `.166`. Save schema 11 remains current. Crossing companions and
multi-creature spaces remains open.

Run `./scripts/prepare-goblin-space-playtest.ps1` to create an isolated Academy
copy. Start it with `cargo run -p storyforge-tui -- play --pack target/goblin-space-playtest`.
Choose Goblin Cunning as the House Feat, follow the Academy route to the
practice ring, and choose **Move through the opponent's space** in Actions.
Inspect the movement spent and the new position, then quit and relaunch the
same copy to verify the saved position. The script preserves existing copies.

## Aerial Combatant — 2026-12-20

Both W&W catalogs grant broomstick tool proficiency and remove the attack
Disadvantage caused by broomstick flight. An authored duel can keep the player
in flight throughout the encounter. Other sources of Disadvantage and
Advantage still apply normally. Mounting and landing remain open.

Exact Academy `.176` saves upgrade to `.177`, and standalone W&W `.166`
upgrades to `.167`. Save schema 11 remains current.

Run `./scripts/prepare-aerial-combatant-playtest.ps1` to create an isolated
Academy copy. Start it with `cargo run -p storyforge-tui -- play --pack target/aerial-combatant-playtest`.
Choose Aerial Combatant as the House Feat, enter the practice ring, and make an
unarmed attack. The duel shows broomstick flight. Use `v` to inspect the attack
roll. Quit and relaunch the copy to verify the saved encounter. Repeat with a
different feat to see the flight Disadvantage. The script preserves existing copies.

## Wandless Magic — 2026-12-20

Both W&W catalogs offer Wandless Magic as a House Feat. Its typed effect
permits the seven source-listed known spells when the caster cannot use a wand
or somatic components. Casting this way cannot spend a higher-level slot.
The engine checks the same restrictions during replay and preserves resources
on rejection. Other rulesets can omit the wand requirement.

Exact Academy `.177` saves upgrade to `.178`, and standalone W&W advances
to `.168`. Save schema 11 remains current. The individual spell effects
require separate implementations before the spellbook can resolve them.

## Wandless Magic playtest — 2026-12-20

Incendio Glacia and Pereo now have playable held-flame effects in Phase 6.
Run `./scripts/prepare-wandless-magic-playtest.ps1` to create an isolated
Academy copy. Start it with
`cargo run -p storyforge-tui -- play --pack target/wandless-magic-playtest`.

Choose Wandless Magic as the House Feat and select Incendio Glacia and Pereo
as cantrips. Follow the service stair into the practice ring. Take an action
to trigger the ward. The generic casting actions disappear while the wand is
unavailable. Open the spellbook with `p`, select Incendio Glacia, press `z`,
and confirm. Inspect the blue flame on the character sheet. Select Pereo,
press `z`, use Tab to target yourself, and confirm. The flame disappears.

Quit and relaunch the same copy to verify the saved state. The practice
opponent has a reduced attack bonus to make testing easier. The script
preserves existing destinations.

## Skilled playtest — 2026-12-20

Run `./scripts/prepare-skilled-playtest.ps1` to create an isolated Academy copy.
Start it with `cargo run -p storyforge-tui -- play --pack target/skilled-playtest`.
Choose Skilled as the House Feat and complete the Casting Style Skills step.
The next step offers three additional skills or tools. Already proficient
choices are unavailable. Open the character sheet with `c` after review and
check the skills and tool proficiencies. Quit and relaunch to verify the save.

The choices use the skills and tools defined by the pack. The script preserves
existing destinations. The transcript interface is available with `--transcript`.

## Tough playtest — 2026-12-20

Tough increases maximum hit points by 2 per character level. For a fresh
test, copy `campaigns/academy-demo` into a new directory such as
`target/tough-playtest`. Start it with
`cargo run -p storyforge-tui -- play --pack target/tough-playtest`.

Choose Tough as the House Feat. After review, open the character sheet with
`c` and check maximum health. Compare an otherwise identical character with
another feat. Quit and relaunch the same copy to verify the saved maximum.

## Actor playtest — 2026-12-20

The W&W source lists Actor among the available 5e feats on PDF page 55.
Both catalogs implement the 2014 feat's Charisma increase and its Advantage
on Charisma (Deception or Performance) checks to impersonate another person.
The Academy scene supplies the minute of listening needed to mimic the
prefect's voice. General tracking of heard voices and sounds remains open.

Copy `campaigns/academy-demo` into a new directory such as
`target/actor-playtest`. Start it with
`cargo run -p storyforge-tui -- play --pack target/actor-playtest`.
Choose Actor as the House Feat, finish creation, and select **Rehearse the
prefect's voice** at the Rain Gate. Attempt the greeting. Quit and relaunch
the same copy to verify the saved scene or outcome.

## Athlete playtest — 2026-12-20

Both W&W catalogs offer Athlete with a choice of Strength or Dexterity
increasing by 1, up to 20. In the duel, standing from prone costs 5 feet of
movement. Running-jump benefits remain open.

Run `./scripts/prepare-athlete-playtest.ps1` to create an isolated Academy copy.
Start it with `cargo run -p storyforge-tui -- play --pack target/athlete-playtest`.
Choose Athlete as the House Feat and select an ability increase. Enter the
practice ring and attempt escape to trigger the balance ward. Choose **Stand up
(5 ft)** when it appears. Disable the ward to prevent another fall. Quit and
relaunch the same copy to verify the saved duel. The script preserves existing
destinations.

## Athlete climbing playtest — 2026-12-20

Run `./scripts/prepare-athlete-climbing-playtest.ps1` to create an isolated
Academy copy, then start it with
`cargo run -p storyforge-tui -- play --pack target/athlete-climbing-playtest`.
Choose Athlete and enter the practice ring. The **Move closer** option shows
the distance reachable while climbing. Repeat in a fresh copy with another feat
to compare. Quit and resume to check the movement options persist.

The authored encounter uses a climbing environment throughout. Climbing
normally costs one extra foot per foot traveled, and Athlete removes that
extra cost. Crawling still costs extra. This follows the
[2014 movement rules](https://www.dndbeyond.com/sources/dnd/basic-rules-2014/adventuring).
Academy `.198` accepts exact `.197` saves, and standalone W&W advances to
`.184`. Save schema 11 remains current.

## Observant playtest — 2026-12-20

Copy `campaigns/academy-demo` to a new directory such as
`target/observant-playtest`. Start it with
`cargo run -p storyforge-tui -- play --pack target/observant-playtest`.
Choose Observant as the House Feat and assign the Intelligence or Wisdom increase.
At the Rain Gate, choose **Watch the prefect for a silent signal**. Try the
passive Perception or Investigation checks and inspect the result. Return to
the gate, revisit the scene, and choose **Read the prefect's lips**. Quit and
relaunch the same copy to verify the saved scene.

Repeat in a separate copy with another feat to verify that lip-reading is
unavailable. Passive checks still use the character's normal skill modifier.

## Dungeon Delver playtest — 2026-12-20

Run `./scripts/prepare-dungeon-delver-playtest.ps1` to create an isolated
Academy copy. Start it with
`cargo run -p storyforge-tui -- play --pack target/dungeon-delver-playtest`.
Choose Dungeon Delver as the House Feat. At the Rain Gate, search for a hidden
door or investigate the hinges. The roll uses Advantage. Enter the practice
ring and attempt escape to trigger the trap. Inspect the save and damage in
the log. Disable the trap when ready, then quit and relaunch to verify resume.

Repeat in a separate copy with another feat to compare the trap save and damage.
The script preserves existing destinations. Travel pace remains open.

## Durable — 2026-12-20

Both W&W catalogs offer the 2014 Durable feat. Constitution increases by 1,
up to 20. A Hit Die used for healing restores at least twice the Constitution
modifier, with a minimum of 2 before the hit point maximum is applied.
The same floor applies to Magical Adrenaline's Hit Die.

The W&W source lists Durable on PDF page 55. The
[2014 feat index](https://www.dndbeyond.com/feats) identifies the corresponding
edition. Phase 6 covers the short-rest spending workflow.

## Keen Mind playtest — 2026-12-20

Copy `campaigns/academy-demo` to `target/keen-mind-playtest`. Run
`cargo run -p storyforge-tui -- play --pack target/keen-mind-playtest`.
Choose Keen Mind as the House Feat. Finish creation and press `c` to see the
direction field. Advance time and check the time until the next sunrise or
sunset. Quit and relaunch the copy to verify resume.

The 2014 Player's Handbook, page 167, describes the feat. The W&W source lists
it on PDF page 55. Recall of things seen or heard in the preceding month remains
open.

## Keen Mind scene recall playtest — 2026-12-20

Create a Keen Mind character in an isolated Academy copy. Visit the service
stair from the Rain Gate. Press `l` to open the journal and move right to
**Memories**. Check that the stair and gate narratives appear in newest-first
order. Quit and relaunch the copy to verify the same history.

The tab appears for a character with the recall feature. Scene narratives follow
the current accessibility preferences. Other forms of heard or seen information
remain outside this scene history.

## Linguist cipher writing playtest — 2026-12-20

Create a Linguist in an isolated Academy copy. Press `C` to open **Written
ciphers**, choose **Write a cipher**, and enter a title and message. Confirm
each field. Check the encoded text, original, and difficulty. Quit, relaunch
the copy, and select the saved cipher.

The 2014 Player's Handbook, page 167, supplies the difficulty rule. The W&W
feat list names Linguist on PDF page 55. The deterministic substitution is a
game representation of the written code. Teaching, deciphering another
author's cipher, and magical access remain open.

## Linguist deciphering playtest — 2026-12-20

Create any character in an isolated Academy copy. At the Rain Gate, inspect
the coded note. Press `C` to view its ciphertext and press Enter to attempt
an Intelligence check. A successful check reveals the original. After a
failure, return to the gate and ask Iren to teach you the code. Reopen the
cipher screen and confirm the original is visible. Quit and relaunch the
copy to verify the result persists.

The 2014 Player's Handbook, page 167, describes deciphering another writer's
cipher through an Intelligence check, teaching, or magic. The W&W feat list
names Linguist on PDF page 55. The Academy lesson demonstrates teaching.
The authored effect also supports a magical grant. A specific spell and
teaching another character remain open.

## Teaching a written cipher — 2026-12-20

Create a Linguist in an isolated Academy copy. At the Rain Gate, press `C`
and write a cipher. Select the lesson for Iren and confirm it. The saved
cipher shows Iren as a recipient. Quit and relaunch the copy to verify that
the lesson persists and cannot be repeated.

The 2014 Player's Handbook, page 167, allows a writer to teach the code to
another creature. The Academy demonstrates this with a scene-bound character.
A specific magical spell that deciphers a secret code remains unconfigured.

## Keen Mind heard-report playtest — 2026-12-20

Create a Keen Mind character in an isolated Academy copy. Open the map with
`m`, press `W` and confirm a wait. Open Relationships with `O` and listen
to Iren's report. Open the journal with `l` and move to **Memories**.
The report appears with the time you heard it. Quit and relaunch the copy
to verify the memory persists.

The 2014 Player's Handbook, page 167, describes recall of things seen or
heard within the past month. The W&W source lists Keen Mind on PDF page 55.
Private exchanges between NPCs remain outside the player's memories.

## Revelio cipher playtest — 2026-12-20

Run the following commands from the workspace. The script creates an isolated
copy with a level-five Willpower caster who knows Revelio and has found the
sealed note. The fixture has an empty event history and uses earned experience
from a temporary playtest copy.

```powershell
.\scripts\prepare-cipher-revelio-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/cipher-revelio-playtest
```

Press `C` and choose **Reveal Sealed note with Revelio**. The original message
appears and one level-three slot is spent. Quit and relaunch the copy to verify
the message remains readable. The Academy also offers the sealed note at the
Rain Gate for characters who learn Revelio through level-up.

Revelio exposes the hidden message in this authored enchantment. The ruleset
does not grant general code-breaking to every divination spell.

## Keen Mind cipher recall — 2026-12-20

Create a Keen Mind character in an isolated Academy copy. Inspect the coded
note at the Rain Gate, then ask Iren to teach the code. Open the journal with
`l` and move to **Memories**. The Gate note appears after it is learned.
Quit and relaunch to verify the entry persists.

The memory uses the time the message became readable. Unread inscriptions stay
hidden, and the entry expires from Memories after the 30-day window.

## Keen Mind investigation testimony — 2026-12-20

Create a Keen Mind character in an isolated Academy copy. At the Rain Gate,
press `V` and ask Iren about the gate seal. Press `Esc`, open the journal with
`l`, and move to **Memories**. The account appears with its confidence and
the time it was received. Quit and relaunch the copy to verify the entry.

An unsuccessful investigation contributes only when it provides an authored
account. The recall uses the recorded account and expires after 30 days.
Academy 0.1.184 accepts the exact 0.1.183 predecessor. The standalone W&W
ruleset advances to 1.4-storyforge.182. Save schema 11 remains current.

## Dungeon Delver travel pace — 2026-12-20

Prepare an isolated Academy copy and start it from the workspace.

```powershell
.\scripts\prepare-travel-pace-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/travel-pace-playtest
```

Choose Dungeon Delver as the House Feat. Open the map with `m`, press `x` to
select Fast, and travel to Lantern Row. Advance one segment with `n`, return to
the story with `Esc`, and keep watch for the prefect's signal. Repeat with a
character without Dungeon Delver to compare the passive Perception result.
Quit and relaunch the copy to verify the active journey retains its pace.

The source's fast pace shortens travel time and reduces passive Perception by
five. Dungeon Delver removes that penalty. The isolated route also offers a
stealth approach through cover at Slow pace using `TravelPaceIs(Slow)`.
Select Slow with two presses of `x` to try the approach after advancing.
Academy 0.1.185 accepts exact 0.1.184 saves, and standalone W&W advances to
1.4-storyforge.183. Older journeys default to Normal in save schema 11.

## Keen Mind recipe recall — 2026-12-20

In an isolated Academy copy, create a character with Keen Mind. At the Rain
Gate, ask Iren for a copy of the Mending Tonic recipe. Open the journal with
`l` and move to **Memories**. The recipe appears with its ingredients and
learning time. Quit and relaunch to verify the entry persists.

The journal uses the recorded learning event and the current pack's recipe
definition. Recipes learned outside the 30-day window stay available for
crafting and leave the recall journal. Other unrecorded information remains open.

## Sensing Danger playtest

Copy the Academy to a new directory and start the copy from the workspace.

```powershell
Copy-Item -LiteralPath campaigns/academy-demo -Destination target/sensing-danger-playtest -Recurse
cargo run -p storyforge-tui -- play --pack target/sensing-danger-playtest
```

Choose Willpower or Technique, then Divination and Sensing Danger. Finish
creation and press `c` to open the character sheet. The Combat section shows
Initiative with half the proficiency bonus added, rounded down. Quit and
relaunch the copy to verify the value persists. A Divination character with
Fortune Teller provides a comparison at the same Dexterity.

To compare surprise protection, prepare an isolated Academy copy.

```powershell
.\scripts\prepare-sensing-danger-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/sensing-danger-surprise-playtest
```

Take the service stair and step into the practice ring. Sensing Danger lets
you act in round one. A character with Fortune Teller skips the opening turn.
Quit and relaunch the copy to verify the round persists. The encounter author
sets the initial surprise flag. The duel keeps its player-first turn order.

## Aura Reading playtest

In an isolated Academy copy, level a Divination character to 14 and choose
Aura Reading. Return to the Arrival Hall while Iren is at the grounds. The
story pane shows Iren's broad attitude under **Auras**. Ask Iren for advice
and check the label again. Quit and relaunch to verify the view resumes.

To see an aura during a duel, prepare a separate copy.

```powershell
.\scripts\prepare-aura-reading-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/aura-reading-playtest
```

With Aura Reading, take the service stair and step into the practice ring.
The combat pane shows the Rain Wraith's hostile aura. The isolated copy authors
an aura for this intelligent undead opponent and reduces its attack bonus.

The source is Wands & Wizards page 24. The view uses authored social actors and
their schedules. Duel opponents can specify `enemy_aura` when intelligent.
Humanoids default to their hostility when no aura is authored. Blinding and
blocked sight prevent sensing.
Academy 0.1.189 accepts exact 0.1.188 saves. Standalone W&W advances to
1.4-storyforge.187. Save schema 11 remains current.

## Palmistry playtest

Prepare an isolated Academy copy with a durable practice opponent.

```powershell
.\scripts\prepare-palmistry-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/palmistry-playtest
```

Use a level-10 Divination character with Palmistry. Take the service stair and
enter the practice ring. Complete five rounds while the opponent remains
visible. The story pane counts observation time. Choose **Sense hit points**
when it reaches 30 seconds. The reading appears in the combat log. Quit and
resume to verify the observation and reading persist. The isolated copy gives
the opponent extra hit points and reduces its attack bonus for the playtest.

## Foresight scene checks

Wands & Wizards page 23 grants two stored d20 results after a long rest, rising
to three at casting-style level 10. Both catalogs use the typed feature effect.
The pool is saved, and replay verifies the generated results against the
gameplay random stream. Using a result on an active scene check consumes it
without advancing that stream. In a duel, select a weapon or unarmed strike
and press the number of the stored roll before confirming. The first attack
uses the result, and the duel records its round. The player's stealth approach
can also use a stored result. Detection still rolls independently. Basic duel
spell attacks and named spell casts can use a result, including casts with
Metamagic, free-cast resources, or other adjustments. A targeted spell can also
replace the visible opponent's saving throw. Visible active companions can
use a stored result for a duel strike. A player can also replace either side's
grapple or disarm check while the other side rolls independently. Replacing
the opponent's check requires sight. Other modeled creatures and checks remain
pending. Passive checks have no roll.

For an isolated terminal playtest, prepare a copy and launch it.

```powershell
.\scripts\prepare-foresight-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/foresight-playtest
```

Choose Willpower or Technique, then Divination and Sensing Danger during creation.
This copy grants
Foresight with Sensing Danger for early testing. Press `r` to take a long rest.
Select **Search for another route** in the story choices and press `1` or `2`
to use the displayed result. Rest again in a resting location to refresh the
pool. Quit and resume to verify the unspent results persist.

For a duel check in the isolated copy, take the service stair and enter the
practice ring. Move into range, select **Unarmed strike**, and press a stored
roll number. Press Enter if combat confirmation is enabled. The combat log
records the result. The next round can use the remaining roll.

To test an opposed stealth approach, prepare a separate copy.

```powershell
.\scripts\prepare-foresight-playtest.ps1 -Destination target/foresight-stealth-playtest -Stealth
cargo run -p storyforge-tui -- play --pack target/foresight-stealth-playtest
```

Choose the Divination and Sensing Danger features during creation, then rest.
Select **Slip toward the service stair** and press a stored roll number. The
log shows the independent detection roll and the resulting opening.

In the duel, select **Cast cantrip** or **Cast leveled spell** and press a
stored roll number before confirming. The leveled action spends its normal slot.
For a named spell, open the spellbook and stage an attack spell such as
**Devicto** against the visible opponent. Press `1`, `2`, or `3` in the cast
preview to spend the corresponding stored result. The spell resolves normally
and the combat log records the Foresight attack.
The same keys work after selecting a slot, free cast, or Metamagic option.
Normal costs are paid when the cast resolves.

For a saving throw, learn **Flipendo** and target the visible opponent in the
duel. Press a stored roll number in the cast preview. The selected result
becomes the opponent's save, and the spell applies the matching outcome.

For a companion strike, prepare a separate playtest.

```powershell
.\scripts\prepare-companion-foresight-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/companion-foresight-playtest
```

The isolated Lantern Council copy grants the Wizard Foresight at level 1 for
testing. In the hall, help Iona and discuss the favor, then recruit her in the
Companions screen. Rest to record the rolls, enter the courtyard and practice
circle, then open Companions. Select a strike with a stored result. The
remaining pool and the companion's action are saved.

For a grapple or disarm, approach an opponent with an authored size and
defense check. Select the action and press a stored roll number before
confirming. The Ward Pin encounter in Academy also offers a disarm target.
Press `4`, `5`, or `6` to use the matching stored result on the visible
opponent's defense. Keys `1`, `2`, and `3` apply to the player's check.

For a sustained spell save, prepare the isolated Academy playtest.

```powershell
.\scripts\prepare-foresight-playtest.ps1 -Destination target/foresight-sustained-playtest -SustainedSpell
cargo run -p storyforge-tui -- play --pack target/foresight-sustained-playtest
```

Create an Intellect character with Transfiguration, claim the first practice
seal, and level to 3. Choose Anatomy Textbook and rest. Enter the ward-bearing
echo encounter and cast **Orbis** from the spellbook. Use a stored result to
force the initial save to fail. If necessary, take another action to reach the
next round. Select **Crush with Orbis** and press the number shown for the
opponent's stored save. The combat log shows the outcome and damage. Resume the
save to confirm the round and remaining pool persist.

For a duel escape check, prepare a copy with the default Foresight fixture.

```powershell
.\scripts\prepare-foresight-playtest.ps1 -Destination target/foresight-escape-playtest
cargo run -p storyforge-tui -- play --pack target/foresight-escape-playtest
```

Create a Divination character with Sensing Danger, then rest to record the
stored rolls. Enter a practice duel, select **Attempt escape**, and press a
stored roll number. A successful check leads to the escape scene. Resume the
save to verify the remaining roll and destination.

For stabilization, use a living opponent with an active Ferula Bandaging
condition and 0 hit points. Select **Medicine check to stabilize** and press
a stored roll number. The result replaces the check, including its Advantage,
and a success restores the authored hit points. In an encounter with an
authored intimidation rule, the same selection works on **Intimidate**.

For a higher-level dispel, select **Finite Incantatem** in the spellbook.
Choose the affected creature and press a stored roll number in the cast
preview. The casting ability modifier and dispel DC still apply. A spell
that ends automatically has no check to replace.

## Foresight on an additional opponent's save - 2026-12-31

Wands & Wizards page 23 allows a stored result to replace a saving throw made
by a visible creature. The spellbook can select an additional opponent by its
stable encounter ID, and Foresight uses the selected result for that target's
save. The spell still spends its normal slot. Replay checks the target and
stored face; saving and resuming keeps the remaining pool. No save field or
schema migration was needed.

Core and TUI tests cover the additional target, successful save, consumed
result, replay validation, and resume. Run the focused checks with:

```powershell
cargo test -p storyforge-core --locked foresight_replaces_a_visible_additional_opponents_spell_save_and_replays
cargo test -p storyforge-tui --bin storyforge-tui --all-features --locked spellbook_foresight_replaces_a_visible_additional_opponents_save_and_resumes
```

Prepare and launch the isolated terminal encounter:

```powershell
cargo test -p storyforge-tui --bin storyforge-tui --all-features --locked prepare_foresight_additional_opponent_terminal_fixture -- --ignored --nocapture
cargo run -p storyforge-tui -- play --pack target/foresight-additional-opponent-playtest
```

The fixture opens the practice duel with Incarcerous known and Foresight rolls
20 and 3 recorded. Press `p`, select **Incarcerous**, and press `z`. Press
`Tab` until **Second training shade** is the target, then press `1` in the cast
preview. The shade uses the stored 20 on its Strength save. The combat log
should record the successful save and the pool should retain only the 3. Quit
and reopen the same pack to check the saved encounter state.

Additional-opponent attacks and other checks that resolve automatically need
their own pre-roll prompt and validation. The basic-attack prompt is documented
below. Start-of-turn, spend-action, and end-of-turn condition saves are now
covered; movement-triggered saves and any other active d20 checks remain open.

## Pre-roll Foresight on an additional opponent's basic attack - 2026-12-31

Wands & Wizards page 23 permits a stored result on a visible creature's roll.
When a visible additional opponent is about to make its basic attack, the duel
pauses before rolling. The player can choose a stored Foresight result or let
the attack roll normally. Foresight is still limited to one use per round.
Blinded or blocked sight, an invisible opponent, and an opponent that cannot
attack the player do not open the prompt. If the attack hits, the existing
post-roll reaction path still applies.

The pending attack captures the opponent ID, attack modifier, roll mode, and
target AC so save/resume resolves the same attack. Core replay checks the
selected stored face and attack outcome. The prompt is serialized as an
optional combat field; save schema 13 reads schemas 12 and 11. Content
fingerprints do not change. Automatic checks other than this basic attack,
including movement-triggered condition saves, remain open.

Run the focused core and TUI checks:

```powershell
cargo test -p storyforge-core --lib foresight_additional_opponent_tests --locked
cargo test -p storyforge-tui --bin storyforge-tui --all-features additional_opponent_attack_foresight --locked
cargo test -p storyforge-tui --bin storyforge-tui --all-features schema_twelve_targeted_spell_event_defaults_to_one_target_and_upgrades --locked
cargo test -p storyforge-tui --bin storyforge-tui --all-features schema_eleven_saves_still_upgrade_to_schema_thirteen --locked
```

Prepare and launch the isolated 80x24 encounter:

```powershell
$playtest = Join-Path (Get-Location) "target/foresight-additional-opponent-attack-manual"
$env:STORYFORGE_FORESIGHT_ADDITIONAL_OPPONENT_ATTACK_PLAYTEST_DESTINATION = $playtest
cargo test -p storyforge-tui --bin storyforge-tui --all-features --locked prepare_foresight_additional_opponent_attack_terminal_fixture -- --ignored --nocapture
cargo run -p storyforge-tui -- play --pack $playtest
```

The fixture resumes at the pre-roll prompt. Press `j` to focus Actions, then
press `1` to spend the first stored d20, or Enter/Esc to roll normally. If the
attack hits, Esc declines the ordinary post-roll reaction. Quit and launch the
same pack again to verify the saved round and remaining Foresight pool.

## Pre-roll Foresight on added-opponent condition saves - 2026-12-31

Wands & Wizards page 23 lets a stored d20 replace a visible creature's save.
When an added opponent reaches a save-ended condition at the start of its turn,
while spending its action to recover, or at the end of its turn, the terminal
pauses before the save. The player can use a stored result or let the opponent
roll normally. A successful save removes the condition before the remaining
response; a failed save keeps it. The opponent's stable ID, condition index,
timing, ability, DC, modifier, and any already-rolled saving-throw penalty are
saved so the response resumes without repeating movement or earlier saves.
Foresight still applies only once per round and uses the existing visibility
and blocked-sight checks.

The pending choice is an optional combat field with a Serde default, so older
saves deserialize with no pending save and save schema 13 stays current. No
content fingerprints changed. Core tests cover all three save timings, normal
fallback, invalid pool index, replay, and reusing an already-rolled penalty
after the pause. A TUI test saves while the prompt is open, resumes, selects
the stored result, and resumes again after the opponent's turn. The 80x24
terminal route uses an isolated Academy copy.

Run the focused checks:

```powershell
cargo test -p storyforge-core --lib foresight_additional_opponent_tests --locked
cargo test -p storyforge-tui --bin storyforge-tui --all-features --locked additional_opponent_condition_foresight_prompt_resumes_from_a_saved_turn
```

Prepare and play the isolated encounter:

```powershell
$playtest = Join-Path (Get-Location) "target/foresight-additional-opponent-condition-playtest"
$env:STORYFORGE_FORESIGHT_ADDITIONAL_OPPONENT_CONDITION_PLAYTEST_DESTINATION = $playtest
cargo test -p storyforge-tui --bin storyforge-tui --all-features --locked prepare_foresight_additional_opponent_condition_terminal_fixture -- --ignored --nocapture
cargo run -p storyforge-tui -- play --pack $playtest
```

At 80x24, focus Actions with `j`, press `1` to use the stored 20, and verify
the Unconscious condition clears. Quit and relaunch the same copy; the Foresight
pool should retain only 3 and the duel should resume after the opponent's
response. Movement-triggered condition saves remain a separate open step.

## Cipher Foresight - 2026-12-21

A discovered cipher's Intelligence check can use a stored Foresight result.
The command preserves the random stream and records the selected pool index.
Replay checks the stored value and the original difficulty. The optional event
field defaults to absent for older data.

Prepare `./scripts/prepare-cipher-foresight-playtest.ps1` and run
`cargo run -p storyforge-tui -- play --pack target/cipher-foresight-playtest`.
Press `r` for a long rest, then `C` to open Ciphers. Select Sealed note and press
the number of a stored roll. Quit and reopen the same pack to verify the message
and remaining rolls.

## Crafting Foresight - 2026-12-21

A recipe with an active crafting check can use a stored Foresight result.
The completion records the selected pool index and replay verifies the result.
Ingredient-quality matrices resolve without a roll and retain their existing
selection flow. The optional event field defaults to absent for older saves.

Prepare `./scripts/prepare-crafting-foresight-playtest.ps1` and run
`cargo run -p storyforge-tui -- play --pack target/crafting-foresight-playtest`.
Press `r` for a long rest, then `b` to open Crafting. Select Mending Tonic and
press a stored roll number to brew. Quit and reopen the same pack to verify the
remaining roll, ingredients, and elapsed time.

## Heroic Inspiration on cipher checks

The cipher screen offers an after-roll choice when a character has Heroic
Inspiration. The final Intelligence result determines access to the message.
The isolated Observatory fixture exercises the shared Phase 5.2 contract.

## Heroic Inspiration on final exams

An active final exam offers the shared Phase 5.2 roll preview. The final
result determines the check points while preserving preparation and assistance.

## Heroic Inspiration on checked crafting

The shared Phase 5.2 preview can reroll an active crafting check. The final
result selects the recipe outcome. The isolated Academy playtest supplies a
synthetic Inspiration feature and a checked Mending Tonic recipe.

## Heroic Inspiration on potion analysis

The shared Phase 5.2 preview applies to the active check for analyzing a potion.
The isolated Academy fixture uses Specialis Revelio and a synthetic
Inspiration feature.

## Keen Mind exam recall - 2026-12-21

Memories includes the final exam result the character received. The journal
shows the score, check, preparation, and selected assistance. Preparation
alone does not reveal a result. The saved event timeline supplies the time.

## Keen Mind identified magic items - 2026-12-21

Identify a carried magic item with Specialis Revelio, then sell the item at an
accepting shop. Open the journal with `l` and move to **Memories**. The item
properties and usage remain available after the sale and after resuming.

Use `./scripts/prepare-keen-mind-magic-item-playtest.ps1` to prepare the isolated
Academy fixture. Play `target/keen-mind-magic-item-playtest`, open the inventory
with `I`, select Mending Tonic, and press `Y`. Choose Specialis Revelio and
confirm. Travel to Lantern Row, open the shop with `S`, switch to selling with
Tab, and confirm. The fixture supplies the identification profile and spell.

New identification events retain the revealed definition. Replay checks the
definition and spell expenditure. Older events can recover the definition from
a still-carried item. This optional event field needs no save schema change.

## Extended Assistance - 2026-12-21

The Healing school feature from source page 22 doubles the range of Healing
spells. Touch spells reach 60 feet. Other schools retain their normal ranges.
The ruleset records touch explicitly for Brackium Emendo and Reparifors.
Target restrictions and visibility still apply, including when a feature
permits targeting a beast. Measured ranges and slot-based range increases
are checked for overflow.

The isolated `scripts/prepare-extended-assistance-playtest.ps1` fixture grants
the feature early and places a visible practice opponent 55 feet away. Play
`target/extended-assistance-playtest`, take the service stair, and enter the
practice ring. Open `p`, select Reparifors, press `z`, and confirm the default opponent
target with Enter. Tab cycles targets. Quit and resume to check the saved cast.

## Defensive Arts - 2026-12-21

Source page 22 grants the Jinxes feature two effective levels to Defensive
spells, capped at the caster's highest available spell slot. Both catalogs
record the source classifications from the spell descriptions. Typed feature
effects resolve the increase during casting and retain it in the cast event.
The consumed slot remains the selected slot. Free casts and rituals consume
no slot and receive no increase. Unmodeled spells retain their classifications
without becoming castable.

## Dark Duelist - 2026-12-21

Source page 22 grants Advantage on saves against Dark spells and one effective
level to Dark spells cast, capped at the highest available spell slot. Both
catalogs grant the typed effects. Immediate saves use the spell classification.
Repeated and movement-triggered condition saves use the recorded source spell.
Advantage and Disadvantage cancel through the shared roll-mode rules. The
isolated terminal playtest recorded an Advantage roll and resumed in round two.
All 1,577 tests and the full verification suite passed.

## Beast Whisperer - 2026-12-21

Source page 25 gives Magizoology an action to calm a hostile beast with a Wisdom
(Magical Creatures) check, usable once per short or long rest. The source gives
no DC. Both packs configure DC 15. A success suppresses hostile responses until
the beast takes player-caused damage or receives a condition from the player.

Calm targets any living, visible, hostile beast in a duel, including an
additional opponent selected by its stable ID. Authored links group identical
beasts without inferring identity from names or creature kind. A successful
check calms the selected beast; player damage or a player-applied condition to
any linked beast ends that calm. Links default to no group in older saves, and
older calming events default to the primary opponent, so save schema 11 stays
compatible. Replay validates target, resource, and condition snapshots. The
terminal cycles the action across legal beast targets. Party-member damage and
conditions remain open because the current party model does not route their
actions through the combat command path.

The check uses ordinary proficiency, Folio Bruti, and exhaustion rules. The
use is spent on either outcome. Content validation rejects self, forward,
non-beast, and missing-target links.

The isolated `prepare-beast-whisperer-identical-playtest.ps1` fixture adds a
second linked practice beast without changing the Academy pack. The 2026-12-29
terminal run selected it with Tab, applied Calmed, and resumed in round two
with the condition intact.

## Monster Hunting track study - 2026-12-21

Source page 25 gives ten minutes of track study to identify a beast or dark being,
including its size and speed. The character may mark that individual Hunted
until the next use. Both catalogs grant a typed study capability. An authored
scene supplies the individual and its track facts. The Academy route includes
a mooncalf example with separate study and mark choices.

Study advances the world clock and its schedule hooks. Tracking and recall
checks identify the currently Hunted creature before their tagged Advantage
applies. An optional saved Hunted record defaults to empty in older saves.
Schema 11 remains current. Direction and distance sensing during active tracking
remain open until current creature positions are represented.

## Monster Hunting sensing - 2026-12-22

Source page 25 grants direction and distance within 30 feet while actively
tracking the Hunted creature. Both catalogs declare the sensing range as a
typed feature effect. A scene supplies the creature's current relative
location when the tracking check begins. The engine records the observation
only within range. Another choice, a scene change, travel, rest, or a duel ends
the active observation. A saved observation defaults to empty for older saves.

The Academy route offers a 20-foot northeast observation after marking the
mooncalf. The story panel retains the observation on resume. Creature movement
between scenes remains authored until the world provides live positions.
Academy 0.1.198 accepts exact 0.1.197 saves, and standalone W&W advances to
1.4-storyforge.196. Save schema 11 remains current.

## Survivalist Hit Dice - 2026-12-22

Source page 25 allows a group member to reroll a Hit Die below their proficiency
bonus once and keep the higher result. Both W&W catalogs grant a typed
capability to Survivalist. The solo short-rest flow automatically takes this
beneficial reroll and records the original and replacement. The threshold uses
the die face before the healing modifier. Each die is eligible once.

Individual and batch rests share the same validation and replay logic. Older
events default to no recorded replacements. The current optional event fields
retain save schema 11. Academy 0.1.199 accepts exact 0.1.198 saves. Group-wide
effects await a shared party rest model.

## Survivalist difficult terrain - 2026-12-22

Source page 25 lets the group travel through difficult terrain without a
slowdown. A route can declare difficult terrain, which doubles ordinary
travel time. The typed Survivalist feature removes that factor while
retaining regional and pace modifiers. The map preview and departure use the
same core calculation. The duration is captured at departure and survives
resume. Older routes and saved journeys default to ordinary terrain.

The Academy grounds-to-Ash-Grove route demonstrates the benefit. Academy
0.1.200 accepts exact 0.1.199 saves, and standalone W&W advances to
1.4-storyforge.198. Rest watch remains open pending a shared watch model.

## Keen Mind travel recall - 2026-12-22

The recall timeline now includes travel events the player encountered. It
preserves the title, description, and world time from the triggered event.
Planned events remain private until they occur. The map retains the last
event after arrival, and the Memories journal recalls it after resume.

The timeline derives this information from the existing event log. No save
field or content version changed. The isolated terminal route below reaches
Lantern Row and recalls its lost-letter event after relaunch.

```powershell
./scripts/prepare-keen-mind-hints-playtest.ps1 -Destination target/keen-mind-travel-playtest
cargo run -p storyforge-tui -- play --pack target/keen-mind-travel-playtest
```

Open the map with `m`, select Lantern Row, and advance with `n` until arrival.
Check the event on the map, quit, and relaunch. Open the journal with `l`
and move right to Memories to see the event and its description.

## Detecting Traces - 2026-12-22

Source page 54 grants concentration-based sensing within 30 feet and an action
to inspect a visible aura. Both Wands & Wizards catalogs offer the feat.
Authored scene sources define distance, visibility, school, and barriers.
A foot of stone, an inch of common metal, or three feet of wood and dirt blocks
the sense. The engine stores only sources that pass those checks.

The Academy's narrow route offers an enchanted stair lantern and a hidden
source. Sensing reveals presence. Inspecting the visible lantern reveals its
school. The terminal and transcript withhold hidden source details. Ending
concentration, changing scenes, traveling, resting, or entering a duel clears
the sense. Moving sources and concentration across those boundaries remain open.

The optional save field defaults to empty for older saves. Save schema 11
remains current. Academy 0.1.201 accepts exact 0.1.200 saves, and standalone
Wands & Wizards advances to 1.4-storyforge.199.

```powershell
./scripts/prepare-detecting-traces-playtest.ps1 -Destination target/detecting-traces-playtest
cargo run -p storyforge-tui -- play --pack target/detecting-traces-playtest
```

Take the service stair toward the practice ring. Concentrate to sense nearby
magic, then inspect the stair lantern's aura. Quit and relaunch to confirm the
school remains visible. End the sense to clear the observation.

## Vampirism vision and proficiency - 2026-12-22

Source page 55 grants Persuasion proficiency and 120-foot darkvision. Both
Wands & Wizards catalogs offer these benefits. The shared vision model treats
dim light as bright and darkness as dim within range. Darkvision uses
authored grayscale descriptions. Sight-based Perception in dim light or
darkvision rolls with Disadvantage. An unseen subject cannot be checked.

The Academy's dark alcove lets the player observe a plaque and examine its
markings. A character without darkvision cannot see the plaque. The observation
and its visible description survive resume. Lighting and distances are
authored for this scene.

Sunlight effects, aging, invitations, garlic, and blood sustenance remain open.
The optional observation defaults to empty for older saves. Save schema 11
remains current. Academy 0.1.202 accepts exact 0.1.201 saves, and standalone
Wands & Wizards advances to 1.4-storyforge.200.

```powershell
./scripts/prepare-vampirism-playtest.ps1 -Destination target/vampirism-playtest
cargo run -p storyforge-tui -- play --pack target/vampirism-playtest
```

Take the service stair toward the practice ring. Look into the dark alcove,
quit, and relaunch to check the grayscale observation. Examine the markings
to see the sight-based Perception roll.

## Vampirism provisions - 2026-12-22

Vampirism now replaces the food and drink used for long-rest exhaustion
recovery with one blood-tagged provision. The shared feature declares the
inventory tag. Core checks the tag on consumption and replay. The Academy
apothecary sells an Animal Blood Flask, and older saves retain their stock
and balances when the product is added.

The source does not specify a sustenance interval or quantity. This slice uses
the existing exhaustion-recovery occasion. A general sustenance schedule,
sunlight, aging, invitations, and garlic remain open. Save schema 11 continues
to apply. Academy 0.1.203 accepts the exact 0.1.202 predecessor.

~~~powershell
./scripts/prepare-vampirism-sustenance-playtest.ps1 -Destination target/vampirism-sustenance-playtest
cargo run -p storyforge-tui -- play --pack target/vampirism-sustenance-playtest
~~~

Open the map with `m` and press `r` for a long rest at the grounds. The
character recovers one exhaustion level and consumes one flask.
Quit and resume to inspect the remaining flask.

## Vampirism sunlight checks - 2026-12-22

Direct sunlight is distinct from other bright light. A ruleset feature applies
Disadvantage to attacks and sight-based Perception when the observer or target
is exposed. Tactical zones carry authored sunlight, and the combat panel shows
the current exposure. Scene checks can also mark observer exposure.

The Academy route offers two sight checks and a sunlit practice court.
Use the isolated `prepare-vampirism-playtest.ps1` script, take the service
stair, and choose either sight check. Enter the court and inspect the zone
labels. Quit and resume to verify the encounter remains in the same zone.

The source's one point of damage at turn start remains open, along with aging,
invitations, and garlic. Older saves default to no sunlit zones. Academy
0.1.204 accepts exact 0.1.203 saves and save schema 11 remains current.

## Vampirism turn-start damage - 2026-12-22

A ruleset feature now deals one damage at the start of each combat turn in
direct sunlight. The first turn is included unless surprise skips it.
Moving into sunlight during a turn waits until the next turn. Damage uses the
usual concentration save and can end the duel in defeat.

The combat state records the last damaged round to prevent duplicate replay.
Older saves default to no recorded sunlight damage. Academy 0.1.205 accepts
the exact 0.1.204 predecessor. Save schema 11 remains current.

Use the isolated Vampirism playtest, take the service stair, and enter the
sunlit practice court. The first turn costs one hit point. Move closer to the
shaded arch and finish the turn. Resume to verify that no extra damage occurs.

## Vampirism residence invitations - 2026-12-22

The source requires an invitation from an occupant before a vampire enters a
residence. A ruleset feature declares the restriction. A campaign defines the
residence and its occupants, and gates entry through the shared condition.
Characters without the feature can enter normally.

An occupant's invitation is recorded as a serializable event and saved by
residence. Entry checks that the recorded inviter remains an authorized
occupant. The content validator checks references, conflicting definitions,
and direct routes around a gated entrance. Invitations have no expiry because
the source supplies none. Older saves start with no invitations. Save schema
11 remains current. Academy 0.1.206 accepts the exact 0.1.205 predecessor.

~~~powershell
./scripts/prepare-vampirism-playtest.ps1 -Destination target/vampirism-residence-playtest
cargo run -p storyforge-tui -- play --pack target/vampirism-residence-playtest
~~~

Take the service stair and visit Iren's residence. The vampire cannot enter
until you ask Iren for an invitation. Enter, step outside, quit, and resume.
The invitation remains available for the same residence. A character without
Vampirism can enter immediately.

## Vampirism garlic aversion - 2026-12-22

The source says garlic's smell repels a vampire and touching or eating it
causes intense pain. A typed ruleset feature identifies the affected item.
An authored interaction resolves against the character's active features.
A repelled approach stays in the current scene. Touch and eating report pain
without assigning a damage amount or condition the source does not specify.

The Academy garlic study offers all three interactions. Ordinary characters
can enter the alcove. Replay checks the reported reaction and rejects a
scene transition after repulsion. No additional persistent state is needed.
Academy 0.1.207 accepts the exact 0.1.206 predecessor. Save schema 11 remains
current.

~~~powershell
./scripts/prepare-vampirism-playtest.ps1 -Destination target/vampirism-garlic-playtest
cargo run -p storyforge-tui -- play --pack target/vampirism-garlic-playtest
~~~

Take the service stair and visit the garlic study. Follow the smell, touch the
sample, and eat it. The vampire stays at the table and sees the reaction in
the log. Quit and resume to review the recorded interaction.

## Vampirism aging - 2026-12-22

Wands & Wizards defines a natural year of 365 days. Character creation accepts
an optional starting age with F2. Existing characters keep an unknown age until
a starting age is supplied at creation. The configured character sheet displays
age. The Vampirism feature stops natural aging and prevents magical aging.

The Academy aging study demonstrates quarter, half, three-quarter, and full
Aging Potion doses. Each rolls the source's corresponding number of d10s and
adds those years for one hour. Reapplying the same source replaces its effect.
The game records the roll, checks it during replay, and saves the remaining
duration. Natural aging and temporary effects follow the campaign clock.
There is no general old-age mortality or age-penalty model yet. The feature
prevents age changes, and the source gives no universal mortality threshold.

Academy 0.1.208 accepts the exact 0.1.207 predecessor. Save schema 11 remains
current. Older saves default to unknown age and no temporary effects.

~~~powershell
Copy-Item -LiteralPath campaigns/academy-demo -Destination target/aging-creation-playtest -Recurse
cargo run -p storyforge-tui -- play --pack target/aging-creation-playtest
~~~

Set an age with F2 during creation. Take the service stair and visit the aging
study. Try a dose and open the character sheet with C. Wait 60 minutes and
check the sheet again. Quit and resume while an effect is active to verify
its duration. For a prepared vampire, run the following in a fresh destination.

~~~powershell
./scripts/prepare-vampirism-playtest.ps1 -Destination target/vampirism-aging-playtest
cargo run -p storyforge-tui -- play --pack target/vampirism-aging-playtest
~~~

Visit the study and try each dose. The sheet keeps the vampire's age fixed.

## Keen Mind class recall - 2026-12-22

The Memories journal now records classes the player attended, including late
attendance. It displays the session title and completion time. Skipped, missed,
and excused classes do not appear. The recall window includes the exact
boundary and excludes older sessions.

Class attendance carries its own scene and clock events. The journal walks
those events when reconstructing the timeline, preserving earlier visits and
their times. It checks the recorded attendance against saved class progress.
No new save fields or content versions are required.

Prepare an isolated Keen Mind character and open the school schedule. Attend
Charms practice, then open Memories. The class appears at its completion time.
Quit and resume to verify the same entry. Skipped classes remain absent.

~~~powershell
./scripts/prepare-keen-mind-hints-playtest.ps1 -Destination target/keen-mind-class-playtest
cargo run -p storyforge-tui -- play --pack target/keen-mind-class-playtest
~~~

## Survivalist rest watch - 2026-12-22

The source protects the group while the Survivalist keeps watch during rest.
An encounter may author an interruption before the eight-hour rest ends.
The watch choice and elapsed time are recorded with the encounter. A
conscious Survivalist keeping watch prevents the surprised opening. Other
characters and unwatched rests retain the normal opening rules. General
automatic rest encounter generation remains outside this authored model.

## Crinus Muto recognition - 2026-12-22

The Academy disguise study lets an authored observer use an Investigation
action against the caster's spell save DC. After casting Crinus Muto, describe
the change with `L`. If it is drastic, visit Iren from the service stair and
ask for an inspection. The result shows the roll and DC.

New casts capture the DC. An older active change uses the player's current DC.
The inspection is replayable. Keen Mind Memories keeps the latest validated
inspection per disguise and observer for the existing recall window. It shows
the observer's name, saved DC, Investigation total, outcome, and time. The
saved event log supplies the memory, so no save schema changed. Autonomous
duel actions and persistent observer memory remain open.

For a terminal route, prepare an isolated save with Keen Mind and Crinus Muto:

~~~powershell
./scripts/prepare-crinus-muto-playtest.ps1 -Destination target/crinus-muto-keen-playtest
cargo run -p storyforge-tui -- play --pack target/crinus-muto-keen-playtest
~~~

Cast the spell, describe a drastic change with `L`, visit Iren's disguise
study, and ask for an inspection. Quit and resume, open the journal with `l`,
and press `Left` to reach Memories. The automated Academy transcript verifies
the full route. A focused 80x24 manual check started at the authored
disguise-study checkpoint, cast Crinus Muto, described the change, and asked
Iren to inspect it. The result was Investigation 9 vs DC 10 with no
recognition. After quit and resume, Memories retained the same result and
event time.

## True Alchemist natural aging - 2026-12-22

The level-18 Transfiguration feature advances natural age at one tenth of the
campaign clock's rate. Fractional aging time survives a save and resume.
Age immunity takes precedence. The Stone, Elixir, and general natural-cause
mortality require additional rules.

## Keen Mind active scene-check recall - 2026-12-30

Memories reconstructs the newest active check result for each authored scene
choice from its `SceneChoiceResolved` and `AbilityCheckRolled` events. The
entry retains the ability, selected d20, modifier, DC, total, outcome, optional
dice record, and event-time clock value. Passive checks, unlinked check events,
and opposed stealth checks with a separate outcome event are omitted. The
existing Keen Mind feature and recall window apply. No save fields or migration
are needed because the event log is authoritative.

Core coverage checks latest-per-choice selection, multiple choices, passive,
unlinked, and opposed-stealth omission, expiry, feature gating, and serialized
event-log recovery.
The TUI journal test checks the authored choice label and exact check details
in a TestBackend rendering. An Academy terminal transcript plays the Arrival
check, exits, resumes, and verifies the Memories entry. The isolated
interactive Arrival route is also complete: at 80x24 the check resolved as
Intelligence 18 +2 = 20 vs DC 12 (success), and after quitting and relaunching
the same copy, Memories showed the saved entry with its result and time.

Formatting, locked workspace check, strict Clippy, and the full all-feature
workspace suite pass: 2,043 passed, three ignored, including 637 TUI unit tests
and all 108 terminal transcripts. Strict Academy and W&W validation report
zero diagnostics, and Academy doctor reports `ok`. The implementation uses the
existing event log and adds no save field or migration.

## Keen Mind companion return recall — 2026-12-30

Memories now reconstructs a companion return report when the player reads it
through the Guide 27 acknowledge command. The event must match the saved
unread-to-read summary, assignment, companion, activity, and event-time clock;
stale, mismatched, or still-unread reports are excluded. The entry keeps the
recorded outcome and optional d20 result inside the existing Keen Mind window.
No save fields or migration were added.

Core tests cover event validation, feature gating, expiry, and save
reconstruction. The journal TestBackend test checks the authored companion and
activity labels and the report result. The companion-world terminal transcript
performs the read action and confirms the report stays acknowledged after
resume. Interactive recall in a combined Keen Mind and Guide 27 campaign is
still pending because the current Guide 27 demo does not contain a Keen Mind
character route; the standalone journal rendering is covered by the focused
TestBackend test. The broader authored-information recall task remains open.
`cargo fmt --all --check`, locked workspace check, strict all-target/all-feature
Clippy, and the full all-feature test suite pass (2,047 passed, three ignored;
899 core tests, 638 TUI unit tests, and all 108 terminal transcripts). Strict
Academy and W&W validation report zero warnings and errors; Academy doctor
reports `ok`.
