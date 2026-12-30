# Phase 5.2: ruleset and character platform

Status: active; milestones 5.2.1, 5.2.2, 5.2.3, and the configured-creation
slice of 5.2.4 are complete. The Academy campaign now drives its level-1
creation order from the campaign-owned Wands & Wizards ruleset pack.

## Intent

Move character rules out of fixed Rust enums and campaign-specific creation
code into versioned ruleset packs. A campaign selects one ruleset pack, and the
same engine can then build, validate, derive, save, and render characters for
2014 5e, 2024 5e, Wands & Wizards, or a user-authored compatible system.

This phase establishes a platform rather than copying rulebook prose into the
engine. Storyforge may bundle redistributable SRD-compatible data. Other
material remains in user-owned or imported packs.

## Accepted Decisions

- Rules live in independent ruleset packs selected by `rules-profile`.
- Ruleset files use RON and stable namespaced IDs.
- Both 2014 and 2024 5e editions are explicit, versioned profiles.
- Generic 5e characters support multiclass progression; individual rulesets
  may forbid multiclassing. Wands & Wizards forbids it.
- Class hit-point formulas maximize the first character level's die. Each
  later class level uses its fixed gain or a recorded roll, including the first
  level of a secondary class. Existing saves retain their recorded rolls.
- Level-up can advance an existing class in a multiclass character when the
  manifest permits it. XP and the level cap use total character level.
  One casting class can coexist with noncasting classes. Wizard entry and
  2014 Fighter entry are available. Combining casting classes remains open.
- Features use a typed declarative effect DSL. Executable scripts are out of
  scope for this phase.
- Character-sheet sections, labels, fields, and visibility are ruleset data.
- The Wands & Wizards source markdown is a reference, not a runtime dependency.
- House replaces race/species for Wands & Wizards. Blood/heritage is a separate
  descriptive choice; the supplied source does not define separate Blood
  mechanics, so the adapter must not invent bonuses or features.
- Wand and narrative background are separate choices.
- `History of Magic` is the canonical Wands & Wizards skill name. Do not retain
  source skill labels such as `Magical Theory` in the ruleset pack.
- The six ability rows on the supplied sheet are saving throws; the eighteen
  named rows are skills.
- House, alignment, casting style, school of magic, wand components, familiar,
  corruption, schedule, and spellcasting are mechanical data. Blood remains a
  descriptive heritage choice unless a source-supported mechanic is identified.

## Pack Layout

```text
rulesets/<ruleset-id>/
  ruleset.ron       # identity, edition, capabilities, terminology, file map
  catalog.ron       # abilities, skills, resources, options, and atomic features
  sheet.ron         # dynamic character-sheet sections
```

Large packs may later split catalog collections into nested files without
changing the compiled runtime model. Paths are relative to the ruleset root.
Campaigns may also own a complete `ruleset/` directory and point to it with a
relative `ruleset-path`; this keeps campaign-specific character creation rules
isolated from other campaigns using the same executable.

## Runtime Boundaries

- `storyforge-content` reads, fingerprints, and validates ruleset packs.
- `storyforge-core` owns serializable ruleset vocabulary, formulas, effects,
  character selections, class levels, resources, and derived character data.
- `storyforge-tui` renders sheet definitions but does not calculate rules.
- Campaign loading fails when its selected ruleset is absent or invalid.
- The default TUI start menu discovers campaign directories, validates their
  selected rulesets, and loads only the campaign selected by the player.
- The start menu streams its embedded transparent GIF through the detected
  terminal image protocol, with a portable text fallback when none is usable.
- A save records the campaign/ruleset compatibility fingerprint, ruleset ID,
  schema version, and fingerprint before generic characters replace the current
  save payload; saves cannot be resumed under a different campaign content
  fingerprint.

## Declarative Effects

The initial DSL must represent ability adjustments and maximums; skill, saving
throw, language, tool, armor, weapon, and spell proficiency; resource grants;
feature grants; hit dice; casting abilities; configured choices; numeric
modifiers; prerequisites; conditions; and deterministic formulas.

Unknown effect variants or unresolved references are validation errors. The
engine must never execute arbitrary pack code.

## Character Model Target

A generic completed character contains identity fields, ability values,
ruleset-defined selections, one or more class-level entries, proficiencies,
features, resources, inventory references, spellcasting state, and extension
values. Derived values are rebuilt from source choices and effects rather than
stored as untraceable UI values.

The Wands & Wizards adapter maps:

| 5e concept | Wands & Wizards concept |
| --- | --- |
| Race/species | House |
| Heritage extension | Blood/heritage |
| Class | Casting style |
| Subclass/archetype | School of magic |
| Background | Narrative background |
| Arcane focus/background extension | Wand |

## Milestones

### 5.2.1 Pack foundation

- Add serializable ruleset schema types to core.
- Load `ruleset.ron`, `catalog.ron`, and `sheet.ron` deterministically.
- Validate IDs, references, formulas, skills, creation categories, and sheets.
- Resolve the campaign's `rules-profile` and include ruleset files in its
  compatibility fingerprint.
- Add initial 2014 SRD, 2024 SRD, and Wands & Wizards packs.

### 5.2.2 Generic character aggregate

- [x] Add ruleset ID/fingerprint and generic selections to character drafts.
- [x] Add class-level entries and multiclass prerequisite validation.
- [x] Add proficiencies, resources, features, extension values, and provenance.
- [x] Migrate current saves without silently changing completed characters.

### 5.2.3 Effect and derivation engine

- [x] Compile options and features into deterministic effects.
- [x] Evaluate formulas with cycle detection and explainable provenance.
- [x] Derive HP, armor class, initiative, speed, proficiency bonus, saves,
  skills, spell attack, spell save DC, slots, and ruleset resources.

### 5.2.4 Data-driven creation and sheets

- [x] Add ordered, ruleset-configured creation steps while retaining the fixed
  stage enum for old saves and the legacy projection.
- [x] Allow empty campaign choice sections to resolve from ruleset categories
  during the fixed-stage migration.
- [x] Render configured option details, prose, callouts, tables, and validation
  problems.
- [x] Render dynamic character-sheet sections at compact and standard sizes,
  including a bordered at-a-glance dashboard for active characters.
- [x] Support RON character import/export with validation diagnostics.
- [x] Discover campaigns in the startup menu and load the selected campaign
  before character creation.

### 5.2.5 Complete baseline adapters

- Complete redistributable 2014 and 2024 SRD baseline packs.
- The Academy slice now includes ordered level-1 creation steps for House,
  Casting Style, School, Background, Wand, equipment, familiar, Blood, feat,
  class-valid skills, starter magic, identity, abilities, and review. It also
  carries typed detail blocks for the creation panel and validates spell-slot
  effects and spell references.
- The adapter is not complete yet. Numeric W&W Casting Style magic tables now
  cover all 20 class levels in the standalone and Academy packs. School-feature
  progression, complete source spell data, and the rest of the class feature
  set remain open. The Academy's 36 House/Casting Style/Student's Pack creation
  fixture passes; 2014 and 2024 SRD fixtures and complete baseline adapters
  remain open.
- Complete Wands & Wizards houses, blood choices, casting styles, schools,
  backgrounds, wands, skills, familiar, corruption, schedule, and spell data.
  Blood is descriptive unless source-backed mechanics are found.
- Add conversion and end-to-end creation fixtures for all three profiles.

## Acceptance Criteria

- A campaign cannot start with a missing, incompatible, or invalid ruleset.
- Pack validation reports all discoverable errors in one run.
- Two packs may use different labels and skill lists without Rust code changes.
- Multiclass support is enabled by the selected ruleset, not globally assumed.
- Wands & Wizards Herbology resolves from Intelligence and Potion-making from
  Wisdom through pack data.
- Saving throws and skills remain distinct proficiency domains.
- Sheet layout and labels come from `sheet.ron`.
- Ruleset selection and fingerprints survive save/resume before the generic
  character migration is declared complete.
- Focused tests cover loading, duplicate IDs, missing references, invalid
  formulas, edition capability differences, and campaign linkage.

## Non-Goals

- Parsing the Obsidian rulebook at runtime.
- Bundling non-redistributable 5e books or proprietary campaign data.
- Executing scripts supplied by ruleset packs.
- Implementing a graphical rules editor in this phase.

## 2024 Wizard Scholar

At level 2 the Wizard chooses Expertise in one eligible proficient skill.
Ruleset progression grants the choice, and the selected option adds the
current proficiency bonus to that skill. The terminal supports the normal
level-up choice and a pending choice for older saves. Exact published
fingerprints govern the save upgrade.

## 2024 Wizard Memorize Spell

At level 5, the Wizard can exchange one prepared spell for another leveled
spell from the spellbook at the end of a short rest. The terminal stages this
choice with Hit Dice and Arcane Recovery. A complete rest batch is required
for replay. Published saves receive the class feature during migration.

## 2024 Wizard level-two spells

Scorching Ray and Shatter are available to the Wizard in both 2024 SRD packs.
Scorching Ray makes three independent attacks and adds one per higher slot.
Shatter uses a shared area damage roll and gives constructs Disadvantage on
Constitution saves. The spell definition carries the creature-kind restriction.
The duel represents the player and one opponent. Unattended objects are outside
its current model. Published 0.1.10 saves migrate to 0.1.11.

## 2024 Wizard Blur

Blur is a level-two Wizard spell with a verbal component and concentration for
up to one minute. The condition gives attacks against the caster Disadvantage.
The duel does not yet model Blindsight or Truesight. Published 0.1.11 saves
migrate to 0.1.12.

## 2024 Wizard level-three damage spells

Fireball uses a point within 150 feet and a 20-foot radius. The terminal
initially selects the opponent's position and lets the player cycle points with
`o`. Both combatants can be affected. Lightning Bolt represents a line aimed
at the duel opponent within 100 feet. Both spells use Dexterity saves for half
damage and add one d6 per slot above level three. The duel has no unattended
object ignition or additional creatures. Version 0.1.13 accepts exact 0.1.12
saves.

## 2014 Wizard level-three damage spells

Both 2014 SRD packs include Fireball and Lightning Bolt with Dexterity saves,
half damage on success, and one extra d6 per higher slot. The duel supports
five-foot Fireball points and represents Lightning Bolt as a line aimed at the
opponent. It does not model corners or ignition of unattended objects.
Version 0.1.8 accepts exact 0.1.7 saves.

## 2014 Wizard spellbook additions and Shatter targeting

The 2014 Wizard gains Blur, Scorching Ray, Shatter, and Fog Cloud. Shatter
selects a point within 60 feet in both editions, so the caster can be affected
and the opponent need not be visible. The 2014 duel applies Shatter's saving
throw Disadvantage to constructs. Other inorganic creatures and unattended
objects remain outside its model. Blur's sight exceptions and fog around
corners are also unmodeled. Versions 0.1.9 and 0.1.14 accept exact predecessor
saves for the 2014 and 2024 packs.

## Wizard advancement through level five

Both editions include Hold Person. It targets a visible humanoid within 60 feet
and requires concentration. A failed Wisdom save paralyzes the target, which
repeats the save at the end of each turn. The duel models one target and does
not automatically turn hits within five feet into critical hits.

The 2014 Wizard gains Ray of Frost as a fourth cantrip. Both bundled spellbooks
now contain enough eligible choices to advance through level five. Versions
0.1.10 and 0.1.15 accept exact predecessor saves.

## Wizard Hold Monster

Both editions offer Hold Monster at spell level five. It requires concentration
and a visible target within 90 feet. The target repeats its Wisdom save at the
end of each turn. The 2014 spell excludes undead. The 2024 spell permits them.
The duel represents one target, including when a higher slot is used.

The [2014 SRD](https://media.dndbeyond.com/compendium-images/srd/5.1/SRD-OGL_V5.1.pdf#page=154)
and [2024 spell rules](https://www.dndbeyond.com/sources/dnd/br-2024/spell-descriptions#HoldMonster)
describe the edition differences. Versions 0.1.11 and 0.1.16 accept exact
predecessor saves. The 2024 campaign includes an isolated terminal playtest.

## Wizard Cone of Cold

Both editions offer Cone of Cold at spell level five. The duel represents one
opponent within the 60-foot cone. A Constitution save halves the 8d8 cold damage.
Each higher slot adds 1d8. The duel does not track frozen statues after a kill.
Versions 0.1.12 and 0.1.17 accept exact predecessor saves.

The [2014 SRD](https://media.dndbeyond.com/compendium-images/srd/5.1/SRD-OGL_V5.1.pdf#page=127)
and [2024 spell rules](https://www.dndbeyond.com/sources/dnd/br-2024/spell-descriptions#ConeOfCold)
describe the spell. The 2024 campaign includes an isolated terminal playtest.

## 2024 Wizard Stoneskin

The 2024 Wizard can cast Stoneskin on the caster during a duel. Concentration
maintains resistance to bludgeoning, piercing, and slashing damage for up to
one hour. The duel does not track other willing targets or costly material
components. The 2014 version still requires a distinction between magical and
nonmagical damage. The [2024 spell rules](https://www.dndbeyond.com/sources/dnd/br-2024/spell-descriptions#Stoneskin)
describe the source rule. Version 0.1.18 accepts exact 0.1.17 saves.

## 2014 Wizard Stoneskin

The 2014 version grants resistance to nonmagical bludgeoning, piercing, and
slashing damage while concentrating. Typed condition resistance can restrict
damage to nonmagical sources. Spells count as magical, and weapon profiles and
enemy basic attacks can declare magical damage. The duel models the caster.
Other willing targets and costly material components remain unmodeled.
Version 0.1.13 accepts exact 0.1.12 saves. The
[2014 SRD](https://www.dndbeyond.com/sources/dnd/basic-rules-2014/spells#Stoneskin)
describes the source rule.

## 2024 Wizard Blight

Blight targets a visible creature within 30 feet. Constitution saves halve
the 8d8 necrotic damage, and higher slots add 1d8 each. The duel does not
model plants as creatures or objects. Version 0.1.19 accepts exact 0.1.18 saves.
The [2024 spell rules](https://www.dndbeyond.com/sources/dnd/br-2024/spell-descriptions#Blight)
describe the source rule.

## 2024 travel pace

Fast travel gives Disadvantage on Wisdom (Perception or Survival) and Dexterity
(Stealth) checks. Normal travel gives Disadvantage on Stealth. Slow travel gives
Advantage on Perception and Survival. Passive checks apply the corresponding
5-point adjustment. The isolated Glass Observatory route verifies active and
passive checks, duration, and resume. Version 0.1.20 accepts exact 0.1.19 saves.
The [2024 travel rules](https://www.dndbeyond.com/sources/dnd/br-2024/playing-the-game#Travel)
and [Passive Perception rules](https://www.dndbeyond.com/sources/dnd/br-2024/rules-glossary#PassivePerception)
describe the source rules.

## 2014 travel pace

The 2014 SRD packs configure fast, normal, and slow travel durations. Fast travel
reduces passive Wisdom (Perception) by 5 while a journey is active. The isolated
Observatory route verifies each duration, the penalty, and resume. Version
0.1.14 accepts exact 0.1.13 saves. The
[2014 travel rules](https://www.dndbeyond.com/sources/dnd/basic-rules-2014/adventuring)
describe the source rule.

The isolated 2014 route also offers a Dexterity (Stealth) approach through
roadside cover at Slow pace. Authors can gate such choices with
`TravelPaceIs(Slow)`. The condition requires an active journey.

## 2014 Wizard Chain Lightning

Both 2014 catalogs grant Chain Lightning to the Wizard. The initial target
within 150 feet makes a Dexterity save against 10d8 lightning damage, taking
half on success. The duel models one opponent. Additional targets, higher-slot
arcs, and objects remain untracked. Version 0.1.15 accepts exact 0.1.14 saves.
The isolated terminal playtest verifies casting and resume. The
[2014 SRD](https://media.dndbeyond.com/compendium-images/srd/5.1/SRD_OGL_V5.1.pdf#page=124)
contains the source rule.

## 2014 Wizard Blight

Both 2014 catalogs grant Blight to the Wizard. A visible living opponent
within 30 feet makes a Constitution save against 8d8 necrotic damage, taking
half on success. Each higher slot adds 1d8. The duel excludes constructs and
undead from living targets. Plant-specific and noncreature effects remain
untracked. Version 0.1.16 accepts exact 0.1.15 saves. The isolated playtest
verifies casting and resume. The [2014 SRD](https://media.dndbeyond.com/compendium-images/srd/5.1/SRD_CC_v5.1.pdf#page=122)
provides the source rule.

## 2024 Wizard Chain Lightning

Both 2024 catalogs grant Chain Lightning to the Wizard. The initial target
within 150 feet makes a Dexterity save against 10d8 lightning damage, taking
half on success. The duel models one opponent. Additional targets, higher-slot
arcs, and objects remain untracked. Version 0.1.21 accepts exact 0.1.20 saves.
The isolated terminal playtest verifies casting and resume. The
[2024 SRD](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=114)
contains the source rule.

## Meteor Swarm - 2026-12-21

The 2014 and 2024 Wizard spell lists include Meteor Swarm. The duel resolves
one visible opponent's Dexterity save against fire and bludgeoning damage.
Other spheres and object ignition remain unmodeled. The
[2014 playtest](../campaigns/srd-2014-wizard/README.md) and
[2024 playtest](../campaigns/srd-2024-wizard/README.md) describe casting and
resume in isolated copies. The catalog and save versions are recorded in the
[tasklist](tasklists/phase-05.2.md).

## 2024 Wizard Sunburst

Sunburst targets a point within 150 feet. Creatures within 60 feet make a
Constitution save against 12d6 radiant damage, taking half on success. A failed
save also blinds the creature for up to one minute, with another save at the
end of each turn. Area saves share the damage roll and record each creature's
outcome for replay.

The duel does not model dispelling Darkness. Version 0.1.23 accepts exact
0.1.22 saves. The [2024 spell rules](https://www.dndbeyond.com/sources/dnd/br-2024/spell-descriptions)
provide the source rule.

## 2014 Wizard Sunburst

The 2014 spell uses the same area, damage, and repeat-save blindness as the
2024 version. Undead and oozes have Disadvantage on the initial save. A
ruleset can name multiple creature kinds for this modifier. Repeat saves
follow the normal condition rules.

Version 0.1.18 accepts exact 0.1.17 saves. The duel does not model dispelling
magical darkness. The [2014 SRD](https://media.dndbeyond.com/compendium-images/srd/5.1/SRD_CC_v5.1.pdf#page=184)
provides the source rule.


## Wizard Ice Storm

Ice Storm targets a point within 300 feet and affects a 20-foot-radius,
40-foot-high cylinder. The duel projects that area onto its distance line.
Each creature makes a Dexterity save for half of the bludgeoning and cold
damage. Each damage type is rolled once for the area and recorded for replay.

The 2014 spell deals 2d8 bludgeoning and 4d6 cold damage. The 2024 spell
uses 2d10 bludgeoning and 4d6 cold damage. Each slot above fourth adds one
bludgeoning die of the edition's size. The ground becomes difficult terrain
through the end of the caster's next turn. Ground movement pays the extra
cost only for the distance inside the area, with overlapping terrain counted
once. Flying movement bypasses it.

Ruleset versions 0.1.20 and 0.1.25 accept exact predecessor fingerprints.
The [2014 SRD](https://media.dndbeyond.com/compendium-images/srd/5.1/SRD_CC_v5.1.pdf)
and [2024 spell rules](https://www.dndbeyond.com/sources/dnd/br-2024/spell-descriptions)
provide the source rules.

## Multiclass Wizard entry

The class picker can offer a configured first level in a new class. Entry
checks every current class and the proposed class, applies the multiclass
grants, and uses total character level for experience. The Wizard receives
its spellbook and class features and selects its starting spells. The
previous class and its resources remain intact.

Both SRD editions support this path from a noncasting Fighter. Fighter entry
and combined spellcasting remain open. Rulesets without an entry definition
do not offer that class during level-up. The updated SRD packs retain exact
predecessor fingerprints for save upgrades.


## Fighter Second Wind

Fighter level one grants Second Wind in both SRD profiles. The terminal offers
it as a bonus action during a duel when the character has lost hit points.
It restores 1d10 plus Fighter level, capped at maximum hit points. The event
records the roll, resource change, and healing for deterministic replay.

The 2014 profile restores its single use on a short or long rest. The 2024
profile starts with two uses, increases to three at Fighter level four and
four at level ten, restores one use on a short rest, and restores all uses on
a long rest. Class level determines both healing and capacity. Ruleset
versions 0.1.23 and 0.1.28 accept exact predecessor saves.

The isolated playtest starts with a Fighter who has Second Wind so the action
can be checked independently. Fighter entry is described below.

## 2014 Fighter multiclass entry

An eligible Wizard can enter Fighter during level-up. The 2014 profile grants
light armor, medium armor, shields, and simple and martial weapon proficiency.
It also grants Second Wind and the currently supported Defense fighting style.
Defense adds one Armor Class while tagged armor is equipped. The character
sheet derives the bonus from the current equipment and preserves its source.

The other fighting styles and 2024 weapon mastery selections remain open.
Version 0.1.24 accepts exact 0.1.23 saves. The isolated playtest exercises
entry, equipping and removing leather armor, and save resume.

## Configured sheet inventory

Inventory fields show creation grants alongside runtime stacks and unique items.
Unique items use their custom name when present and identify equipped and
attuned instances. The terminal and transcript read the same game state.
Equipment and inventory remain authoritative in core, and the sheet adds no
save fields.

The [2014 SRD](https://media.wizards.com/2023/downloads/dnd/SRD_CC_v5.1.pdf)
and [2024 SRD](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf)
provide the source rules.

## 2014 Dueling style

Fighter entry can select Dueling. A tagged one-handed melee profile adds 2 to
its damage rolls while the style is active and no second weapon is equipped. The bonus is
included in replay validation and does not change attack rolls or critical dice.
Ruleset 0.1.25 accepts exact 0.1.24 saves. The remaining styles and 2024 mastery
choices are still open.
The isolated terminal route selected Dueling, equipped the Longsword, and
recorded a damage modifier of 3 with Strength 13. Resume retained the style
and equipped item.

## 2024 Heroic Inspiration for active scene checks

The 2024 Human's Resourceful feature grants a single Heroic Inspiration use
after a long rest. An active scene check previews its dice before the player
accepts the result or rerolls one die. Advantage and Disadvantage retain the
appropriate die after the replacement. The replacement result is binding.
Replay verifies the complete event batch before spending the resource.

This slice covers active, noncombat scene checks. Other roll types and
opportunities to award Inspiration remain open. Passive checks and opposed
stealth openings retain their existing behavior.

Ruleset 0.1.29 and the Glass Observatory campaign 0.1.2 accept their exact
predecessor saves. The [2024 SRD](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf)
describes Heroic Inspiration and the Human's Resourceful feature.

Run `scripts/prepare-heroic-inspiration-playtest.ps1` and play the resulting
`target/heroic-inspiration-playtest` pack. Long rest, select Examine the star
chart, and press Enter. Accept the roll or press 1 or 2 to reroll that die.
Return to the observatory, quit, and resume to verify the recorded result.

## Heroic Inspiration for investigations

An active investigation now offers the same after-roll decision as a scene
check. The player can accept the result or reroll one die. Testimony follows
the final result, including Advantage and Disadvantage selection. Replay
checks the complete event batch before recording testimony and spending the
resource. Passive and automatic investigations remain unchanged.

Run `scripts/prepare-heroic-inspiration-investigation-playtest.ps1`, then
`cargo run -p storyforge-tui -- play --pack target/inspiration-investigation-playtest`.
At the observatory, press `V`, select the keeper's chart inquiry, and press
Enter. Accept the result or press `1` or `2` to reroll. Quit and resume to
check the recorded testimony and remaining use.

## Heroic Inspiration for cipher checks

An undeciphered inscription can preview its active Intelligence check.
The player can accept the roll or spend Inspiration to reroll its die.
Replay validates the replacement, the result, and the resource spend.
Spell access and an explicitly selected Foresight result keep their own flows.

Run scripts/prepare-heroic-inspiration-cipher-playtest.ps1, then play
target/inspiration-cipher-playtest. Focus Actions with j, select Inspect the
coded chart, and press Enter. Open C, select the chart, and press Enter.
Accept or press 1 to reroll. Quit and resume to check the result.

## Heroic Inspiration for final exams

An active final exam check can be accepted or rerolled. The selected
assistance, preparation, and attendance remain in the score. Replay validates
the replacement and recalculated score before spending the resource.
Passive checks and preparation do not offer Inspiration.

Run scripts/prepare-heroic-inspiration-exam-playtest.ps1, then play
target/inspiration-exam-playtest. Press X, select Review the chart, and confirm.
Choose an exam action and confirm. Accept or press 1 or 2 to reroll. Quit and
resume to review the saved score.

## Heroic Inspiration for checked crafting

A checked recipe offers an after-roll decision. The final die determines the
quality and quantity of the crafted output. Ingredients and elapsed time are
applied once. Replay validates the replacement, resource spend, craft, and clock
events together. Recipes without checks and ingredient-quality matrices retain
their existing flows. An explicitly selected Foresight result also retains its
own flow.

Run scripts/prepare-heroic-inspiration-crafting-playtest.ps1, then play
target/inspiration-crafting-playtest. Press B, select Mending Tonic, and press
Enter. Accept or press 1 to reroll. Check the output, ingredients, and time
after quitting and resuming.

## Heroic Inspiration for potion analysis

An active potion analysis can reroll its d20 before determining whether the
recipe is learned. The potion and spell slot are spent once on either outcome.
Replay validates the replacement, result, and spell together. An explicitly
selected Foresight result retains its own flow.

## 2014 Archery style

Fighter entry offers Archery. A tagged ranged weapon receives 2 on its attack
rolls while the feature is active. The shortbow has an 80-foot normal range and
a 320-foot maximum range. The strike model applies Disadvantage beyond normal
range and when a capable hostile opponent is within five feet and can see the
attacker. The duel represents sight with its existing obstruction and Blinded
conditions. Ranged attacks against a prone opponent have Disadvantage.

Replay recomputes the attack modifier and roll mode. Ruleset 0.1.26 accepts
exact 0.1.25 saves. Ammunition consumption and recovery remain open.
Other styles and 2024 mastery choices remain open.

## 2014 Great Weapon Fighting style

Fighter entry offers Great Weapon Fighting. The tagged Greatsword qualifies
for an optional strike action that rerolls each weapon damage die showing 1
or 2 once. A replacement always stands. Critical hits double the weapon dice
before rerolls. Separate dice events preserve the original and replacement
rolls for replay validation.

The current menu chooses the reroll policy before the strike. Choosing
individual dice after seeing their faces remains open. The Greatsword's profile
represents its two-handed use. Ruleset 0.1.27 accepts exact
0.1.26 saves. Protection and 2024 mastery choices remain
open.

## 2014 offhand equipment

The inventory supports a second light melee weapon through the offhand action.
Both weapons must be eligible and must be different instances. Normal equipment
requirements and tag conflicts still apply. A noneligible primary weapon cannot
replace the current weapon while the offhand is occupied. Dueling's typed effect
checks that the offhand is empty.

Ruleset 0.1.28 accepts exact 0.1.27 saves. The new equipment field defaults to
empty in older saves. The Shortsword provides a playable example. This slice
established the equipment needed for the bonus attack.

## 2014 Two-Weapon Fighting

With two distinct light melee weapons equipped, the player can choose a strike
that spends the bonus action on one additional offhand attack. The Attack
action still uses the character's supported number of attacks. The offhand
attack uses its own ability, proficiency, damage type, and critical dice.
Its damage includes a negative ability modifier by default. The Fighter's
Two-Weapon Fighting style also adds a positive modifier.

After the main Attack action resolves, the player may choose the offhand
attack or end the turn. The opponent does not respond until the choice is
resolved. A defaulted pending-choice field lets an in-progress prompt survive
save and resume; save schema 11 remains unchanged. Replay validates the offer,
the selected weapon profiles, and the attack cost. Ruleset 0.1.29 accepts exact 0.1.28
saves. The source is the [2014 SRD](https://media.wizards.com/2023/downloads/dnd/SRD_CC_v5.1.pdf).

The isolated terminal run selected the Fighter style, equipped two Shortswords,
and recorded an offhand hit with a +1 damage modifier. Resume retained the
style and both items. The post-attack prompt is covered by core replay and a
terminal save/resume regression; keyboard choice navigation remains available
while the prompt is pending.

## 2014 thrown weapons

The 2014 catalog exposes Javelin (30/120 feet) and Handaxe (20/60 feet) as
thrown Fighter starting choices. A throw uses the weapon's typed normal and
long ranges, applies Disadvantage beyond normal range, and records one thrown
attack in the duel. A hit or miss, including a lethal hit, drops the exact
inventory instance at the opponent's feet. The player can pick it up within
five feet; recovery keeps the same instance ID and uses a serializable event.
Quest-protected and attuned items cannot be thrown. Save schema 11 stores the
dropped instance through its defaulted player-item field.

Ruleset `.39` accepts exact `.38` saves, including the 2014 Wizard campaign.
Core and content tests cover range modes, invalid ranges, replay, exact-instance
recovery, and rejected distant recovery. The TUI test covers throw, save,
resume, pickup, and another save/resume. The isolated manual route is in the
[generic character playtest guide](guide-05f-generic-character-playtest.md#2014-thrown-weapon-and-recovery).
The source is the [2014 SRD weapon properties and equipment rules, page
66](https://media.wizards.com/2023/downloads/dnd/SRD_CC_v5.1.pdf#page=66).


## 2024 Wizard Spell Mastery

Level 18 grants one level-one and one level-two action spell from the
spellbook. Both remain prepared and can be cast at their base levels without
spending slots. Older characters can select missing choices in Pending Choices.
After the catalog expansion, the natural level-by-level Wizard chooser reaches
level 18 with 40 known spells and completes save/resume acceptance. The
long-rest exchange is available. See the [Phase 5.2 tasklist](tasklists/phase-05.2.md)
for focused coverage and remaining source-model limits. The source is
[SRD 5.2.1](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf).

## Wizard Spell Mastery exchanges

After a long rest, a 2024 Wizard can replace one mastered spell with a known
spell of the same level and action casting time. The exchange updates the
selection and its always-prepared spell together. The rest can also include an
independently authorized cantrip exchange. Both are validated before events
are applied. Ruleset 0.1.31 accepts exact 0.1.30 saves.

The terminal offers the exchange from the long-rest screen and in transcript
mode. The natural level-18 spellbook total is verified by the sequential
chooser regression recorded in the Phase 5.2 tasklist.

## 2024 Wizard Signature Spells

At Wizard level 20, choose two level-three spells from the spellbook. They
remain prepared outside normal preparation capacity. Each can be cast at level
three without a slot once per short or long rest. A normal slot can still be
used for other casts.

The ruleset declares a separate rest-recovering resource for each choice.
Deferred choices support the complete two-spell grant and reject duplicates.
The same level-up can add the chosen spells to the spellbook. Exact 0.1.31
saves migrate to 0.1.32 and can recover missing choices in Pending Choices.

The [2024 SRD](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf)
defines the feature. The authored catalog now supports natural level-20
progression; the sequential chooser regression verifies both selected spells
and their prepared state after save reload.

## 2024 Wizard Dispel Magic

The [2024 SRD](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf)
defines an action that ends each ongoing spell on a target at or below the
cast level. Higher-level spells require separate spellcasting ability checks
against DC 10 plus the source spell level. A higher slot raises the automatic
threshold.

The typed effect resolves every modeled spell condition on one creature within
120 feet. It records and validates each result in stable order, including
Foresight's replacement of one check. The duel does not model independent
magical effects or object targets. Ruleset 0.1.33 accepts exact 0.1.32 saves.

## 2014 Wizard Dispel Magic

The [2014 SRD](https://media.wizards.com/2023/downloads/dnd/SRD_CC_v5.1.pdf)
defines the same level-three dispelling threshold and separate checks for
higher-level spells. The 2014 Wizard catalog uses the shared typed effect
against modeled spell conditions on a creature within 120 feet.

Ruleset 0.1.38 accepts exact 0.1.37 saves. Object and independent magical-effect
targets remain open for both editions.

## 2024 weapon mastery choices, Graze, Sap, Slow, Vex, Topple, Push, and Nick

The catalogs contain eight Weapon Mastery choices and the Fighter's
3/4/5/6-choice progression at levels 1/4/10/16. Weapon profiles carry typed
mastery metadata, and content validation requires each choice to point to a
unique item with a mastery property. The existing character selection map
stores the choices, so these releases add no save field. A long rest can
exchange one mastered weapon while retaining the other choices; replay checks
the exchange. Ruleset 0.1.40 and campaign 0.1.9 add Vex's runtime behavior and
accept exact 0.1.39 / 0.1.8 saves.

Graze applies the nonnegative attack ability modifier when a selected Graze
weapon misses, with no weapon dice or other damage bonuses. Sap applies
Disadvantage to the target's next attack roll before the wielder's next turn
when a selected Sap weapon hits. Slow reduces the target's Speed by 10 feet
until the wielder's next turn after a selected Slow weapon deals positive
damage; the existing movement condition caps overlapping reductions at 10 feet.
Vex grants Advantage on the player's next attack after a selected Vex weapon
deals positive damage. Replay verifies the selected weapon, attack slot, and
condition for these masteries; Slow and Vex additionally require positive
damage. Topple now uses the authored Prone condition and requires a
Constitution save after a selected weapon hit. Push applies after a selected
Greatclub hit when the encounter authors a target size of Large or smaller. It
moves the opponent up to 10 feet straight away, including hits whose typed
damage is zero; unknown and larger targets receive no Push movement. Replay
checks the hit, selected weapon, target size, and exact distance snapshot. The
projected separation changes follow-up weapon reach and the opponent response
in the same action. Nick is implemented for the selected Light Sickle in both
catalogs. Its offhand attack is included in the Attack action and does not
spend the Bonus Action; the action remains available after the Bonus Action is
spent. Other offhand attacks retain their Bonus Action cost. Replay derives
the cost from the selected, equipped Nick weapon while preserving the existing
attack marker and save schema. Cleave now uses the live stable-ID opponent model
to offer one extra melee attack after a qualifying hit. Its saved pending choice
retains the hit target, weapon, and equipment slot; target validation checks
living state, adjacency, reach, and cover. The extra hit omits a positive
ability modifier while retaining a negative one. The Wizard campaign's starting
class category remains Wizard-only, so Fighter creation is a separate release
gate. The
[2024 SRD Fighter
progression on page
47](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=47),
[mastery rules on page 90](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=90),
and [weapon properties on page 91](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=91)
define these rules.

Ruleset 0.1.43 and the Wizard campaign 0.1.13 accept exact 0.1.42 / 0.1.11
saves without changing schema 11. Run `./scripts/prepare-2024-weapon-mastery-playtest.ps1` for the exchange path,
`./scripts/prepare-2024-sap-playtest.ps1` for Sap, or
`./scripts/prepare-2024-slow-playtest.ps1` for Slow, or
`./scripts/prepare-2024-push-playtest.ps1` for Push. In the Sap duel, scroll
the Actions list to Weapon Strike and confirm it. The saved event log records
Sap and the Practice Echo's next attack roll with Disadvantage. The detailed
exchange controls and [Sap terminal steps](guide-05f-generic-character-playtest.md#2024-sap-weapon-mastery-combat-run)
are in the generic character playtest guide. The Slow duel starts at 30 feet;
after a successful Longbow hit, the Practice Echo should close to 10 feet under
the 20-foot reduced Speed. The [Slow terminal steps](guide-05f-generic-character-playtest.md#2024-slow-weapon-mastery-combat-run)
describe the expected event and save-resume check.

The Push duel starts at 5 feet with an authored Medium Practice Echo. A
successful Greatclub hit records a 10-foot push; its zero Speed leaves the
opponent at 15 feet after the response, which remains visible after saving and
resuming. The [Push terminal steps](guide-05f-generic-character-playtest.md#2024-push-weapon-mastery-combat-run)
document the event and controls.

The Nick duel uses two Light Sickles and begins with the Bonus Action spent.
The selected Nick action remains available and resolves the main attack plus
the Light extra attack within the Attack action. The [Nick terminal steps](guide-05f-generic-character-playtest.md#2024-nick-weapon-mastery-combat-run)
cover validation, the visible action, and save/resume. The ruleset fingerprint
is `094c118ed4b7695a8b64673525cfad6eabdd29d342ad757051cd86d37dd7bbb4`; the
campaign fingerprint is `df6c22cd4618d5f120bf643d839bf891cc5ac99ccf536285c0d7da1c1c19def9`.

## Saved multi-opponent combat and Cleave

The current duel keeps its primary-opponent fields and event identity for
existing content and saves. New encounters may add a validated, stable-ID
opponent roster. Additional opponents have nonzero encounter-local numeric IDs,
independent HP/AC/basic attack profiles, movement speeds, signed battlefield
positions, target facts, and saving throw modifiers. The authored vector order
is the response order; stable IDs never derive from vector positions. Runtime
state initializes each opponent's current HP and life state and records its
position in the saved battlefield. Existing one-opponent content and saves
decode with an empty additional roster. The 2024 Wizard campaign now authors a
paired-echo encounter with stable ID 1 on the opposite side of the player. Its
exact `.1.12` to `.1.13` campaign migration accepts only the published prior
campaign fingerprint and keeps save schema 11.

The player's turn remains followed by the encounter's opponent response phase.
Each living opponent gets its response in authored roster order. Its movement,
conditions, attack roll, and damage are resolved against its own snapshot.
This extends the existing one-on-one duel loop without inventing initiative
rolls. Roster validation rejects missing primary-target facts, duplicate or
zero IDs, invalid attack profiles, and initial positions that disagree with
the authored target distance. Resolved attack and damage events can identify
an added opponent by stable ID, and replay updates that opponent's saved HP and
life state without changing the legacy primary. Older attack events infer the
target from the attacker so old enemy attacks continue to target the player.
`CombatOpponentMoved` now records an added opponent's stable ID and absolute
position snapshots. Replay checks the authored identity, prior saved position,
living state, and movement-speed ceiling, then refreshes its target distance.
Legacy player and primary-opponent movement also refreshes added opponents'
distances from the saved battlefield. Living added opponents now respond in
authored order after the primary opponent, with independent movement, basic
attack and damage, condition start/end processing, defeat handling, and stable
reaction continuation. A defaulted attacker ID keeps old pending attack saves
readable, and the TUI transcript identifies added-opponent attacks. The live
paired-echo fixture starts in both the TUI and transcript path; the manual run
records opposing positions, both response turns, and a migrated schema-11 save.

The spellbook now cycles with Tab through targets that the selected spell can
legally affect, including additional opponents identified by stable ID. Core
validation checks each selected opponent's authored target facts and saved
combat state. The focused TUI test casts Rennervate at an additional opponent,
confirms the primary opponent's condition is untouched, and resumes the saved
result. Direct weapon and unarmed strikes now use the same stable-ID target
selection. Reach, cover, target AC, typed defenses, target-specific damage,
replay, and save/resume are checked by deterministic core and TUI tests. The
Sap, Slow, Vex, Topple, and Push now carry the selected stable target through
their event and replay contracts. Replay verifies the effect belongs to the
same successful strike and living opponent. A Vex save records the opponent
that grants Advantage; older saves and event snapshots default to the primary
opponent. The authored campaign fixture, exact fingerprint migration, terminal
response playthrough, and Cleave's distinct-target extra attack are complete.
The Cleave terminal path resumes from a saved target choice and confirms the
selected stable opponent through attack and damage replay.

## Phase 5.2 stable-ID weapon mastery targets — 2026-12-28

Sap and Slow conditions now retain the selected target ID. Vex events record
the damaged opponent and the active saved Vex benefit remains bound to that
opponent, including across a save and resume. Topple and Push events identify
the opponent whose save or position changes. Replay checks each effect against
the triggering hit, target-specific damage where required, selected weapon,
and the target's current life state. Legacy event snapshots without target
fields and saves with an unbound Vex condition continue to resolve against the
primary opponent. The new Vex state fields are optional and serde-defaulted;
the save schema does not change.

Twenty-five focused core weapon-mastery tests pass, including new additional-
opponent Sap, Slow, Vex, Topple, and Push cases, replay equality, Vex target
consumption, legacy Vex save compatibility, and the Cleave target gate. The
all-features workspace suite, locked workspace check, and strict all-target,
all-feature Clippy pass. Strict Academy and W&W validation and Academy doctor
also pass. The live multi-opponent content fixture, exact fingerprint
migration, and manual terminal response playthrough are complete. Cleave's
extra attack remains open, so 2024 Fighter stays gated on that rule.

Cleave is available only after a qualifying hit with an equipped, selected
Cleave mastery. The player can make one extra melee attack per turn against a
different opponent within 5 feet of the first target and within the weapon's
reach. On a hit, the target takes the weapon's damage; positive ability
modifiers are omitted and negative modifiers still apply. The rule is from
the [2024 SRD 5.2.1, page 90](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=90).

## 2024 Cleave mastery implementation

The core saves the pending source target, selected weapon, and equipment slot.
The choice is replay-checked against the successful weapon hit and current
stable-ID roster. Only living distinct targets within 5 feet of the hit target,
within the same weapon's reach, and without full cover are offered. A used-round
marker prevents a second Cleave attack that turn. The extra attack records its
own stable target and uses the same weapon profile; its damage modifier is
`min(ability modifier, 0)`. Both new combat-state fields default when absent, so
existing saves remain schema 11 without a migration.

Focused core tests cover the stable-ID choice and replay projection, distinct
target adjacency, and positive and negative Strength modifiers. The TUI test
cycles between two legal stable-ID targets, saves while the Cleave choice is
pending, resumes, and confirms the chosen target. The isolated terminal run is
in the [Guide 05f Cleave section](guide-05f-generic-character-playtest.md#2024-cleave-weapon-mastery-combat-run).
Its temporary campaign copy assigns Greatclub a synthetic 10-foot reach so the
authored positions remain valid 5-foot-grid encounter data; bundled content
keeps its SRD Push mastery and 5-foot reach.

## 2024 Vex weapon mastery

Vex applies only after a selected, equipped Vex weapon hits and deals positive
damage to a living opponent. The player gains Advantage on the next attack
against that opponent before the end of the next turn. The typed condition is
consumed on either a hit or a miss, and a new Vex hit can refresh it. Extra
Attacks inside one Attack action see the condition immediately. Replay verifies
the attack declaration, selected weapon, equipment slot, positive damage, and
authored condition. Sap, Slow, Vex, Topple, and Push carry the selected stable
opponent ID through their event or condition snapshots. Replay verifies the
effect belongs to the successful strike and same living opponent; legacy
snapshots still default to the primary target.

The isolated Rapier playtest saves with Vex pending, resumes, and confirms the
next attack uses Advantage. The source is the [2024 SRD mastery rule on page
90](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=90).
See the [Vex terminal steps](guide-05f-generic-character-playtest.md#2024-vex-weapon-mastery-combat-run).

## 2024 Topple weapon mastery

After a selected, equipped Topple weapon hits, the target makes a Constitution
save against DC 8 + the weapon's attack ability modifier + proficiency bonus.
On failure, the typed Prone condition makes nearby melee attacks against the
target have Advantage, attacks at greater range have Disadvantage, and the
target's own attacks have Disadvantage. The effect is resolved on a hit even
when damage is reduced to zero. Replay checks the attack declaration, selected
weapon, equipment slot, save roll, DC, and condition snapshot. The deterministic
core tests cover same-action follow-up Advantage, the opponent's disadvantaged
response, zero damage from immunity, and event replay. The TUI test persists
the condition through save and resume.

The isolated maul playtest uses the Wizard campaign's seeded Practice Echo.
See the [Topple terminal steps](guide-05f-generic-character-playtest.md#2024-topple-weapon-mastery-combat-run).

## 2024 Fighter creation and starting equipment — 2026-12-29

The standalone 2024 SRD ruleset now includes a separate Fighter creation path.
It grants Strength and Constitution saves, simple and martial weapon
proficiency, Light/Medium/Heavy Armor and Shield proficiency, two skills from
the nine listed in SRD 5.2.1, one of the four currently modeled Fighting
Styles, and three of the ten currently modeled weapon masteries. The
existing `srd-2024-wizard` campaign keeps its Wizard-only class category. The
new `srd-2024-fighter` campaign is an isolated terminal route built from the
standalone ruleset.

The Fighter starting equipment step includes the three SRD packages: A grants
Chain Mail, Greatsword, Flail, eight Javelins, a Dungeoneer's Pack, and 4 GP;
B grants Studded Leather, Scimitar, Shortsword, Longbow, 20 Arrows, a Quiver,
a Dungeoneer's Pack, and 11 GP; C grants 155 GP and no gear. The package
currency uses a typed `GrantStartingMoney` effect and a serializable
`CharacterStartingMoneyGranted` event. The character aggregate stores the
creation amount so the install event can be replay-checked against the wallet.
That aggregate field defaults to zero in older payloads; save schema 11 stays
current. Starting money is granted on character installation only, not on
later level-up.

Creation categories now support a creation-only maximum. Weapon Mastery uses
three for the level-one creation step while retaining its six-choice
progression maximum. Existing content that omits the field defaults to the
normal category maximum. Content validation rejects a creation maximum below
the minimum or above the progression limit.

The core tests cover option grants, save defaults, event serialization and
replay, and overflow rejection without state mutation. Content tests check all
three GP grants, package inventory counts, and invalid creation bounds. The
TUI test walks the loaded campaign through Fighter class, skills, style,
masteries, and equipment and verifies that the step advances after choice
three. A line-oriented terminal run completed package A, saved the Fighter
with a 4-GP wallet, and resumed at the Observatory. The exact package source is
the [SRD 5.2.1 Fighter equipment list, page
47](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=47).

Prepare the manual route with
`./scripts/prepare-2024-fighter-creation-playtest.ps1`. Strict campaign
validation, doctor, selection order, package descriptions, wallet checks,
combat, and resume steps are in the [Guide 05f Fighter creation section](guide-05f-generic-character-playtest.md#2024-fighter-creation-and-starting-equipment-2026-12-29).

This closes the separate level-one creation-flow slice. Remaining 2024
Fighting Styles, weapon masteries, later class features, and the wider SRD
class/content adapter remain open in the Phase 5.2 tasklist.

The standalone SRD is version `0.1.45`; its exact `0.1.44` predecessor
fingerprint (`ed805c99fee09e8a83aac15fc63c5e37268753da72161c2100e33b8bef73cf7c`)
is registered for save migration. The unchanged Wizard campaign remains at
`0.1.13` with embedded ruleset `0.1.43`. Exact predecessor checks cover both
the standalone ruleset upgrade and the Wizard campaign's published migration;
unknown campaign fingerprints remain rejected. Save schema 11 is unchanged.

The level-one mastery picker also includes Flail/Sap and Javelin/Slow, which
are both weapons in equipment package A. Content tests tie each option to the
weapon's typed mastery property, and the terminal creation regression selects
both before package A. The weapon properties are listed in the
[SRD 5.2.1 weapons table, page 90](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=90).

## 2024 Fighter Action Surge — 2026-12-29

Action Surge is now a typed level-two Fighter feature in the standalone and
isolated Fighter ruleset catalogs. The class resource provides one use through
level 16 and two uses at level 17, with short- or long-rest recovery and a
once-per-turn limit. The saved combat phase records whether the main action is
still required or the additional action is ready. Resolving the main action
defers the opponent response; resolving a second non-Magic action or choosing
End Turn closes the phase and resumes that response. Magic actions are rejected
without spending another resource or advancing the random stream.

New phase fields default for older schema-11 saves. Ruleset `.1.47` registers
the exact `.1.46` predecessor fingerprint, and the migration regression passes.
Core tests cover activation, Fighter 17 uses, per-turn limits, rest recovery,
Magic-action rejection, serialization, and replay. The isolated Fighter
terminal route saves between actions, resumes the additional-action window,
and resolves one opponent response after End Turn. Workspace checks and tests,
strict validation of both SRD editions, Wands & Wizards, Academy, and Fighter,
and Academy/Fighter doctor checks pass.
