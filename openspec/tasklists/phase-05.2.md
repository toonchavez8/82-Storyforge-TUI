# Phase 05.2 tasklist: ruleset and character platform

## 5.2.1 Pack foundation

- [x] Add serializable core ruleset schema types.
- [x] Add deterministic ruleset loading and fingerprinting.
- [x] Add ruleset validation and lookup APIs.
- [x] Link campaign manifests to ruleset packs.
- [x] Add initial 2014 SRD, 2024 SRD, and Wands & Wizards packs.
- [x] Add pack and campaign integration tests.
- [x] Allow campaigns to own a complete relative ruleset directory.

Milestone 5.2.1 evidence: all three bundled profiles pass strict standalone
validation; the academy campaign resolves and fingerprints its Wands & Wizards
profile; focused tests cover edition capabilities, aliases, ability mappings,
missing references, and campaign linkage.

## 5.2.2 Generic character aggregate

- [x] Add generic draft selections and class-level entries.
- [x] Add multiclass capability and prerequisite validation.
- [x] Add generic proficiencies, resources, features, and extension values.
- [x] Add save metadata and migration from the current character aggregate.

Milestone 5.2.2 evidence: `CharacterAggregate` is serialized beside the legacy
projection, class additions enforce ruleset capabilities and prerequisites,
schema 1 saves migrate to schema 2 metadata, and legacy choices are preserved
under `legacy.*` categories with provenance.

Multiclass hit-point derivation now uses the maximum die only for the first
character level. Later classes use the fixed gain or a recorded roll even at
their first class level. The existing save field can store those rolls.

- [x] Advance an existing class in a permitted multiclass character.
  Choose the class in the terminal, use total level for XP and the cap, and
  preserve the other class's spellcasting. Verify Fighter and Wizard play,
  replay, and resume.
- [ ] Add a new class during play with its multiclass prerequisites and
  starting grants. Define combined slots and preparation for multiple
  casting classes.
- [x] Offer Wizard as a new class to an eligible noncasting character.
  Grant its spellbook and features, choose its starting spells, and preserve
  the existing class. Verify both SRD editions and terminal resume.
- [x] Offer 2014 Fighter as a new class with its multiclass proficiencies,
  Second Wind, and the supported Defense style. Verify equipment and resume.
- [x] Offer the 2014 Dueling style for a tagged one-handed melee profile.
  Verify its damage bonus during replay and in the terminal.
- [x] Offer the 2014 Archery style for tagged ranged weapons. Verify range,
  attack modifiers, replay, and the isolated Shortbow playtest.
- [x] Implement the currently modeled 2024 Fighter styles and weapon masteries.
  The dedicated creation route exposes four Fighting Styles and ten weapon
  masteries, including all eight mastery properties. The full Fighter profile
  and remaining source-defined progression stay open in the baseline-adapter
  work below.
  - [x] Add the four SRD 5.2.1 Fighting Style feats and validate their effects.
    Verify Great Weapon Fighting's damage floor and replay in an isolated duel.
  - [x] Model versatile weapons held in two hands and apply Great Weapon
    Fighting to all qualifying damage dice, including critical dice. Verify the
    recorded grip replays and a shield or offhand weapon blocks the action.
  - [x] Add optional Fighter style replacement on every later level-up before
    enabling Fighter entry. Replacements remove the previous style's reversible
    feature and preserve a feature supplied by another source. Core replay and
    a terminal workflow test cover Defense-to-Archery; the published `.35`
    save upgrades to ruleset `.36` and campaign `.1.5` without a schema change.
  - [x] Implement the 2024 weapon mastery choices and properties before enabling
    Fighter entry. Include long-rest changes and progression.
    - [x] Add typed weapon-property metadata, ten selectable weapon options,
      catalog reference validation, and Fighter mastery progression at levels
      1, 4, 10, and 16 (3, 4, 5, and 6 choices).
    - [x] Allow one selected weapon mastery to be exchanged during a long rest;
      preserve the remaining choices and validate the exchange on replay.
    - [x] Apply and replay-check Graze on a miss with a mastered weapon. The
      miss deals only the nonnegative attack ability modifier.
  - [x] Add a separate playable 2024 Fighter creation route for the currently
    implemented level-one choices. It selects two of the nine Fighter skills,
    one modeled Fighting Style, three of the ten modeled masteries, and one
    of equipment packages A, B, or C. Evented currency grants cover 4, 11, and
    155 GP and default to zero when older character saves lack the field.
    Verify the A package through terminal creation and resume; keep the
    existing Wizard campaign's starting class Wizard-only.
    - [x] Make package A's Flail/Sap and Javelin/Slow masteries selectable in
      both 2024 catalog copies. Verify option references match each weapon's
      typed mastery property, walk the Fighter creation route with those
      choices, and register exact `.1.44` save compatibility for `.1.45`.
    - [x] Apply and replay-check Sap on a hit with a mastered weapon. The
      target has Disadvantage on its next attack roll before the wielder's next
      turn; the isolated duel verifies the terminal action and enemy roll.
    - [x] Apply and replay-check Slow after positive damage with a mastered
      weapon. The target loses 10 feet of Speed until the wielder's next turn;
      a deterministic duel verifies the shorter enemy approach.
    - [x] Apply and replay-check Vex after positive damage with a mastered
      weapon. Grant Advantage on the next attack, including a later attack in
      the same action, and verify the saved condition through terminal resume.
    - [x] Apply and replay-check Topple after a selected weapon hit. Roll the
      Constitution save at 8 + attack ability modifier + proficiency bonus;
      apply Prone on failure and carry its attack modes into later attacks and
      the enemy response. Cover zero damage, save replay, and terminal resume.
    - [x] Apply and replay-check Push after a selected Greatclub hit. Push a
      known Large-or-smaller opponent up to 10 feet, update attack reach and
      the response projection, and preserve forced distance through save and
      resume. Cover unknown/oversized targets and zero-damage hits.
    - [x] Apply selected Nick mastery to the Light offhand attack. Keep it in
      the Attack action, do not spend the Bonus Action, and accept the action
      after the Bonus Action is already spent. Cover invalid catalog data,
      replay, terminal action availability, and save/resume.
    - [x] Implement Cleave before enabling 2024 Fighter entry. Its second
      target requires the saved multi-opponent model below. Follow the SRD:
      offer one extra melee attack per turn after a hit, against a distinct
      opponent within 5 feet of the hit target and within the weapon's reach;
      on hit, omit a positive ability modifier from the extra damage.
    - [x] Add a defaulted additional-opponent roster with stable nonzero IDs,
      independent HP/AC/basic attack profiles, movement speed, position, target
      facts, and saving throw modifiers. Keep the legacy primary-opponent
      fields and old-save compatibility path. The authored roster vector is
      response order; duplicate IDs and inconsistent positions fail setup and
      content validation.
    - [x] Initialize each additional opponent's saved HP/life state and stable
      battlefield position from content. Old saves without the roster resume
      with no additional opponents; new combat saves round-trip.
    - [x] Record stable IDs on resolved attacks and applied damage. Infer the
      legacy target from attacker identity when older attack events omit it;
      replay and save individual HP/life-state changes by opponent ID.
    - [x] Record and replay movement by stable opponent ID. Store absolute
      before/after battlefield positions, reject stale or over-speed snapshots,
      and update target distance without relying on roster order.
    - [x] Add the exact `.1.12` to `.1.13` Wizard campaign fingerprint
      migration for the authored paired-echo fixture. Reject unknown predecessor
      fingerprints and preserve save schema 11.
    - [x] Resolve living opponents in validated authored order after the
      primary response, with independent movement, basic attacks, damage,
      conditions, defeat handling, and stable-ID reaction continuation.
      Preserve the existing one-opponent transcript route.
    - [x] Add focused content validation, target-specific damage replay, and
      save/resume coverage for the stable-ID roster.
    - [x] Let the spellbook cycle through legal additional-opponent targets by
      stable ID. Core spell-target validation uses each opponent's authored
      creature, range, sight, and saved life-state facts. A TUI integration test
      casts Rennervate at an added opponent and verifies the effect after save
      and resume.
    - [x] Extend player target selection to direct weapon and unarmed strikes.
      Use stable IDs, validate each target's reach, cover, armor, defenses, and
      saved HP, and replay the target-bearing command. The terminal cycles
      legal direct-strike targets with Tab; deterministic core and TUI tests
      cover target-specific damage, primary-target isolation, and resume.
    - [x] Extend weapon mastery event snapshots to stable opponent IDs for
      Sap, Slow, Vex, Topple, and Push. Replay ties each effect to the hit
      target and rejects defeated or unknown opponents. Legacy event snapshots
      without a target still resolve against the primary opponent. Vex stores
      its target in saved combat state; older saves with Vex active default to
      the primary opponent.
    - [x] Add a live multi-opponent content fixture, exact fingerprint
      migration, and terminal playthrough. The isolated Wizard route starts the
      paired echoes, records both battlefield positions, resolves both response
      turns, and saves the migrated combat under campaign 0.1.13. Stable-ID
      spell, direct-strike, and mastery targeting and save/resume have focused
      coverage.
    - [x] Implement and playtest the Cleave extra attack against a distinct
      nearby opponent. The class category in the Wizard pack remains Wizard-only;
      Fighter entry needs its own creation-flow release.
- [x] Validate the multiclass prerequisites of every current class and the
  proposed class. Configure Fighter and Wizard thresholds in both SRD editions
  and verify the standalone and campaign packs.
- [x] Track spent Hit Dice by size for existing multiclass characters. Offer
  each available size during a short rest and preserve the selection on replay
  and resume. Long rests recover dice according to the profile.

Older saves with a pooled Hit Dice resource assign spent dice in class order.
The 2014 half-pool recovery currently restores smaller dice first. The 2024
profile restores the full pool.

The standalone 2024 SRD is `0.1.45`; the Wizard campaign is `0.1.13` and keeps
its embedded `0.1.43` ruleset. Exact `.43` to `.44` and `.44` to `.45` ruleset
fingerprints are registered for standalone save migration. Exact `.1.12`
Wizard campaign saves and published `.1.42` / `.1.11` saves migrate to the
current campaign without changing save schema 11.
Nick uses the Sickle's typed Light and mastery metadata. When the selected,
equipped offhand weapon has Nick, its Light extra attack keeps the Bonus Action
available and remains usable if that Bonus Action was spent. All eight 2024
mastery properties now resolve and replay. Cleave stores a pending source
target, weapon, and equipment slot, offers a stable-ID target after a qualifying
hit, and limits its extra attack to once per combat round. Its defaulted save
fields preserve schema 11. The isolated terminal route and save/resume tests are
documented in Guide 05f. Package A Flail/Sap and Javelin/Slow choices are now
included in both 2024 catalogs and the creation regression; exact `.1.44`
fingerprint migration to standalone `.1.45` is registered.

The 2014 and 2024 SRD profiles require Strength or Dexterity 13 for Fighter
and Intelligence 13 for Wizard when adding a class. Initial class selection
continues to use the class's creation prerequisites. Wizard entry is available
through the terminal. 2014 Fighter entry supports Defense; Dueling and Archery
are available when their option requirements are met. 2024 Fighter entry
remains omitted from the Wizard pack's starting class category; the 2024 Fighter
creation release is still separate. Nick resolves in the Attack action, and
Cleave now offers one additional attack after a qualifying selected mastery hit.
The extra attack targets a distinct living opponent adjacent to the first hit
target and inside the saved weapon's reach. Its damage omits positive ability
modifiers and retains negative modifiers. Player-facing spell, direct-strike,
and mastery target selection uses stable IDs and can resume a pending Cleave
choice from save.
Combined casting remains open. The
2024 SRD catalog models the Longsword's 1d8 one-hand and 1d10 two-hand damage;
its grip is stored on each combat action, so existing saves need no equipment
migration. The standalone 2024 ruleset is 0.1.45; the Wizard campaign remains
0.1.13 with embedded ruleset 0.1.43. Exact 0.1.42 / 0.1.11 and 0.1.43
standalone predecessors are registered for save upgrades.

## 5.2.3 Effect and derivation engine

- [x] Compile and apply declarative effects.
- [x] Evaluate formulas with cycle detection and provenance.
- [x] Derive common 5e and ruleset-specific statistics.

## 5.2.4 Data-driven creation and sheets

- [x] Replace fixed creation stages with ordered configured steps while keeping
  legacy stage/save compatibility.
- [x] Let configured pack categories supply the bundled creation choices while
  the fixed-stage migration remains active.
- [x] Render dynamic character-sheet sections.
- [x] Show starting grants, carried items, and equipped instances in configured
  inventory fields. Verify changes after equipping and removing an item.
- [x] Add validated RON character import/export.
- [x] Add startup campaign discovery and selection before character creation.
- [x] Stream transparent animated start-menu artwork through the terminal image
  protocol.

## 5.2.5 Complete baseline adapters

- [ ] Complete the redistributable 2014 SRD profile.
- [ ] Complete the redistributable 2024 SRD profile.

The 2014 and 2024 SRD profiles now include Wizard numeric progression through
level 20. Preparation uses the 2014 Intelligence formula or the 2024 class
table. A playable 2014 Human Acolyte Wizard fixture exercises configured
creation, the sheet, long-rest preparation, casting, and resume. It includes a
limited selection of spells and equipment. The full edition adapters, 2024
class features, and spell catalogs remain open. The 2024 Human Criminal
Wizard fixture now covers background ability increases, skill choices, Alert,
and long-rest preparation. The 2024 Wizard can exchange one class cantrip
during a long rest and recover expended slots during a short rest. Arcane
Recovery uses half the Wizard level rounded up, with a maximum slot level of 5.
Ray of Frost supplies a fourth cantrip choice. The fixture
fixes the Human origin feat to Skilled and offers skills for that feat.
The 2014 Wizard also recovers slots during a short rest, once per world day.
Additional Heroic Inspiration uses, initiative swaps, and the remaining
class features still need implementation.
Source credits are in each ruleset's `ATTRIBUTION.md`.
- [x] Add the Academy level-1 Wands & Wizards creation sequence, typed option
  details, class-filtered skill choices, starter magic, and spell-slot effects.
- [x] Add two-choice, Casting Style-filtered skill selections to the standalone
  Wands & Wizards catalog; remove the former hard-coded extra skill grants.
- [ ] Complete the Wands & Wizards profile, including full class and school
  progression, spell data, and remaining ruleset adapters. Numeric Casting
  Style magic tables now cover all 20 levels in both W&W packs; school-feature
  progression, complete spell records, and other class details remain open.
- [x] Add and verify the Academy Wands & Wizards House/Casting Style/Student's
  Pack end-to-end creation and sheet fixture (36 combinations).
- [ ] Add end-to-end creation and sheet fixtures for the 2014 and 2024 SRD
  profiles after their baseline adapters are complete.
Both SRD Wizard profiles now expose class Hit Dice on the configured sheet.
The 2014 profile restores half the pool on a long rest and allows zero healing
from a die. The 2024 profile restores the full pool and heals at least one hit
point per die. Standalone and Wizard campaign copies have matching validation
and exact-fingerprint save upgrades. Social and relationship demos retain their
previous 2014 ruleset revision.

The 2024 Wizard now gains Scholar at level 2. Choose one proficient skill
among Arcana, History, Investigation, Medicine, Nature, and Religion for
Expertise. The bonus follows proficiency progression. Older Wizard saves
receive the feature and can choose their missing skill during play.

## 2024 Wizard spellbook — level-two additions

- [x] Add Scorching Ray and Shatter to both 2024 SRD packs, including slot
  scaling and construct save Disadvantage. Verify replay and terminal casting.
- [x] Add Blur with concentration and attack Disadvantage. Verify release,
  save and resume. Blindsight and Truesight remain outside the duel model.
- [x] Migrate exact published 0.1.10 and 0.1.11 saves to the current pack.

The full edition adapters, class features, and spell catalogs remain open.

## 2024 Wizard level-three damage spells

- [x] Add Fireball and Lightning Bolt to both 2024 SRD packs with slot scaling.
- [x] Support ranged area points, validate their bounds, and replay their targets.
- [x] Verify terminal casting, point selection, and resume. Migrate exact 0.1.12 saves.

## 2014 Wizard level-three damage spells

- [x] Add Fireball and Lightning Bolt to both 2014 SRD packs.
- [x] Verify slot scaling, terminal point selection, casting, and resume.
- [x] Migrate exact 0.1.7 saves to 0.1.8.

## 2014 Wizard spellbook additions and Shatter targeting

- [x] Add Blur, Scorching Ray, Shatter, and Fog Cloud to both 2014 packs.
- [x] Allow Shatter to select any five-foot point within range in both editions.
- [x] Verify casting, slot scaling, resume, and exact predecessor migrations.

## Wizard advancement through level five

- [x] Add Hold Person to both editions and the fourth 2014 Wizard cantrip.
- [x] Verify spellbook choices cover each progression row through level five.
- [x] Verify humanoid targeting, repeated saves, concentration, and resume.

## Wizard Hold Monster

- [x] Add Hold Monster to both SRD editions and their Wizard spell grants.
  Enforce the 2014 undead restriction and the 90-foot visibility requirement.
- [x] Verify repeated Wisdom saves, concentration, terminal resume, and exact
  predecessor migrations. The duel represents one target at every slot level.

## Wizard Cone of Cold

- [x] Add the fifth-level spell to both editions with Constitution saves,
  half damage on success, and one extra d8 per higher slot.
- [x] Verify both catalogs, exact predecessor migrations, and terminal casting
  and resume. The duel represents one opponent in the cone.

## 2024 Wizard Stoneskin

- [x] Add concentration and physical damage resistance to the 2024 Wizard
  spellbook. Verify the caster's protection, concentration save, and resume.
- [x] Accept exact 0.1.17 saves in version 0.1.18. Other willing targets and
  costly material components remain unmodeled. The 2014 version also needs
  nonmagical damage distinctions.

## 2014 Wizard Stoneskin

- [x] Add nonmagical-only physical resistance through the typed condition DSL.
  Distinguish spells, ordinary attacks, and authored magical weapons.
- [x] Verify both 2014 catalogs, damage replay, terminal casting and resume,
  and exact 0.1.12 save migration to 0.1.13. Other willing targets and costly
  material components remain unmodeled.

## 2024 Wizard Blight

- [x] Add the fourth-level spell with Constitution saves, half damage on
  success, and 1d8 extra necrotic damage per higher slot.
- [x] Verify both 2024 catalogs, terminal casting and resume, and exact
  0.1.18 save migration to 0.1.19. Plant creatures and noncreature plants
  remain unmodeled.

## 2014 travel pace

- [x] Configure fast, normal, and slow durations in both 2014 SRD packs.
- [x] Verify passive Perception, terminal travel and resume, and exact 0.1.13
  save migration to 0.1.14.
- [x] Gate the authored roadside stealth approach to Slow pace and verify
  its availability and resolution in the terminal.

## 2024 travel pace

- [x] Configure pace-specific Perception, Survival, and Stealth check modes in
  both 2024 SRD packs.
- [x] Verify active and passive checks, travel duration, terminal resume, and
  exact 0.1.19 save migration to 0.1.20.

## 2014 Wizard Chain Lightning

- [x] Add the sixth-level spell with a visible initial target, Dexterity save,
  and half lightning damage on success in both 2014 catalogs.
- [x] Verify the spellbook, terminal casting and resume, and exact 0.1.14
  save migration to 0.1.15. Additional arcs and objects remain unmodeled.

## 2024 Wizard Chain Lightning

- [x] Add the sixth-level spell with a visible initial target, Dexterity save,
  and half lightning damage on success in both 2024 catalogs.
- [x] Verify the spellbook, terminal casting and resume, and exact 0.1.20
  save migration to 0.1.21. Additional arcs and objects remain unmodeled.

## 2014 Wizard Blight

- [x] Add Constitution saves, half necrotic damage on success, and 1d8 per
  higher slot to both 2014 catalogs.
- [x] Verify living targets, spellbook access, terminal casting and resume,
  and exact 0.1.15 save migration to 0.1.16. Plant and noncreature effects
  remain unmodeled.

## SRD Wizard Meteor Swarm - 2026-12-21

- [x] Add Meteor Swarm to both 2014 and 2024 Wizard spell lists. Resolve one
  Dexterity save for fire and bludgeoning damage, with half damage on success.
- [x] Verify both standalone and campaign catalogs, exact predecessor save
  upgrades, and isolated terminal casting and resume.

The duel represents one visible opponent. The other spheres and ignition of
unattended objects remain outside the duel model. The
[2014](https://www.dndbeyond.com/spells/2189-meteor-swarm) and
[2024](https://www.dndbeyond.com/spells/2619035-meteor-swarm) rules describe the
full area. Use `scripts/prepare-meteor-swarm-playtest.ps1` to prepare a
playtest for either edition.

## 2024 Wizard Sunburst

- [x] Add Sunburst to both 2024 Wizard catalogs with a 60-foot area,
  Constitution saves, shared radiant damage, and repeat-save blindness.
- [x] Verify successful and failed saves, replay, exact 0.1.22 migration,
  and isolated terminal casting and resume.

The duel does not model Sunburst dispelling Darkness.

## 2014 Wizard Sunburst

- [x] Add Sunburst to both 2014 catalogs. Undead and oozes roll the initial
  Constitution save with Disadvantage.
- [x] Verify typed creature filters, repeat saves, replay, exact 0.1.17
  migration, and isolated terminal casting and resume.

Dispelling magical darkness remains unmodeled.


## Wizard Ice Storm

- [x] Add Ice Storm to both edition catalogs with separate bludgeoning and
  cold damage and the edition's upcast dice.
- [x] Share each area damage roll across targets and retain both rolls for replay.
- [x] Validate the catalogs and test casting and resume in the terminal.
- [x] Record exact prior ruleset fingerprints for save compatibility.
- [x] Model temporary difficult terrain through the end of the caster's next
  turn. Test overlapping areas, both duelists, flight, replay, and expiration.
- [x] Verify the duel's distance-line projection and exact predecessor saves.


## Fighter Second Wind

- [x] Add a typed class healing feature with a tracked bonus action and
  class-level healing. Record and validate the roll and resource spend.
- [x] Configure 2014 and 2024 use limits and rest recovery in both SRD packs
  and their campaign copies. Retain exact predecessor save fingerprints.
- [x] Verify deterministic replay, rejected repeated use, class-level
  capacity, and short-rest recovery. Check terminal healing and resume.

Fighter entry supports Defense in the 2014 profile. Other styles and 2024
mastery choices remain open. The isolated
`scripts/prepare-second-wind-playtest.ps1` fixture starts at 3/10 HP
in a duel. Focus Actions with `j`, move down to Second Wind, and press Enter.
Quit and relaunch to confirm the hit points and remaining use.

## 2014 Dueling verification

- [x] Apply Dueling only to tagged one-handed melee profiles. Check active
  features, item tags, critical damage, and replay.
- [x] Validate the feature's bonus and retain the exact 0.1.24 save predecessor.

The equipment model supports one primary weapon slot. Additional Fighting Style
support and runtime handling for most 2024 weapon mastery properties remain open.

## 2024 Heroic Inspiration for active scene checks

- [x] Give Resourceful a typed Heroic Inspiration feature and a single-use
  resource recovered on a long rest.
- [x] Preview active scene dice and allow the player to accept or reroll one
  die. Apply the replacement before resolving the destination.
- [x] Validate the feature resource and verify deterministic replay,
  advantage, disadvantage, invalid choices, and save resume.
- [x] Add the Glass Observatory chart route and an isolated terminal playtest.
- [x] Preserve exact 0.1.28 ruleset and 0.1.1 campaign save compatibility.

Other Heroic Inspiration roll types remain open.

## Heroic Inspiration for investigations

- [x] Preview active investigation checks and allow one die to be rerolled.
- [x] Validate the reroll, testimony, resource spend, and random stream during
  replay. Reject passive, automatic, unavailable, and invalid selections.
- [x] Verify the terminal and line-oriented controls with an isolated
  Glass Observatory investigation and save resume.

## Heroic Inspiration for cipher checks

- [x] Preview an active deciphering check and allow one die to be rerolled.
- [x] Validate the complete replay batch, resource spend, and random stream.
- [x] Verify terminal selection, both outcomes, invalid choices, and resume.

## Heroic Inspiration for final exams

- [x] Preview active final exam checks and allow one die to be rerolled.
- [x] Recalculate the score and validate the complete replay and resource spend.
- [x] Verify terminal selection, passive rejection, and save resume.

## Heroic Inspiration for checked crafting

- [x] Preview checked recipes and reroll one die before applying the outcome.
- [x] Validate the resource, output, ingredients, and clock events during replay.
- [x] Verify all outcome tiers, rejected and altered events, terminal selection,
  and save resume in an isolated Academy pack.

## Heroic Inspiration for potion analysis

- [x] Preview the active check and reroll its die before learning a recipe.
- [x] Validate the resource, spell slot, and destroyed potion during replay.
- [x] Verify both outcomes, invalid choices, terminal selection, and resume.

## 2014 Archery verification

- [x] Offer Archery during Fighter entry and apply its typed attack bonus to
  tagged ranged weapons.
- [x] Validate ranged profiles and feature bonuses, and check normal range,
  long range, nearby opponents, and deterministic strike replay.
- [x] Preserve exact 0.1.25 save compatibility and provide an isolated
  Shortbow playtest.

Ammunition handling, other styles, and 2024 mastery choices remain open.

## 2014 Great Weapon Fighting verification

- [x] Offer the style during Fighter entry and tag the Greatsword's
  two-handed melee profile.
- [x] Provide an optional strike action that rerolls low weapon damage dice
  once and uses each replacement. Validate the feature, critical dice, and
  replay.
- [x] Preserve exact 0.1.26 save compatibility and provide an isolated
  Greatsword playtest.
- [x] Preview initial damage without advancing the game, offer each eligible
  die as an individual choice, and record only selected rerolls. Validate the
  die selection, deterministic random stream, replay, and terminal chooser.

The isolated terminal path is `./scripts/prepare-2014-great-weapon-fighting-playtest.ps1`
followed by `cargo run -p storyforge-tui -- play --pack target/2014-great-weapon-fighting-playtest --transcript`.
Enter the practice circle, move closer, choose the reroll action, toggle one
eligible die, then resolve. The seeded preview shows `[1, 6]`; the selected die
is rerolled once, and the resumed duel retains the resolved damage and round.
Escape cancels the transient chooser without changing gameplay state.

Protection and 2024 mastery choices remain open.

## 2014 offhand equipment verification

- [x] Add a second slot for distinct light melee weapon instances and enforce
  normal equipment requirements and compatibility.
- [x] Validate equipment replay, save defaults, and Dueling's sole-weapon
  condition. Provide inventory controls and an isolated Shortsword playtest.
- [x] Preserve exact 0.1.27 save compatibility.
- [x] Add the Two-Weapon Fighting bonus attack and style modifier.

## 2014 Two-Weapon Fighting verification

- [x] Offer an optional bonus attack with two light melee weapons and apply
  the second weapon's attack profile and damage type.
- [x] Apply negative ability modifiers by default and positive modifiers with
  the Fighter style. Reject an unavailable bonus action and validate replay.
- [x] Preserve exact 0.1.28 saves.
- [x] Verify Fighter selection, offhand damage, and resume in the terminal.
- [x] Add the 2014 Javelin (30/120 feet) and Handaxe (20/60 feet) thrown
  profiles and the optional Fighter starting choice. Throw once as a duel
  action, apply normal/long range attack modes, drop the exact item instance on
  hit or miss, reject protected or attuned items, and offer pickup within five
  feet. Cover content validation, event replay, save/resume, terminal actions,
  and strict pack validation. Ruleset `.39` accepts exact `.38` saves; schema
  11 remains unchanged. The duel still models one opponent.
- [x] Offer the 2014 offhand bonus attack after the main Light-weapon Attack
  action resolves. Save and resume the pending choice, then either spend the
  bonus action on the offhand attack or decline it and end the turn. Core
  replay and a terminal save/resume regression cover both choices and keyboard
  navigation while the prompt is pending. Save schema 11 remains current;
  older combat snapshots default the pending choice to closed.

The thrown weapon test matrix covers both authored range profiles, invalid
range data, long-range rejection, exact-instance recovery after ordinary and
lethal hits, recovery replay and save/resume, plus the isolated terminal action
path. The manual route is recorded in `guide-05f-generic-character-playtest.md`.

## 2014 shield equipment verification

- [x] Add a shield slot and apply its authored Armor Class modifier.
- [x] Enforce hand conflicts with offhand weapons and two-handed weapons.
- [x] Preserve exact 0.1.29 saves and replay shield equipment events.
- [x] Provide an isolated terminal playtest for equipment and resume.
- [x] Apply nonproficient shield penalties to Strength and Dexterity rolls,
  and prevent spellcasting until the shield is removed or proficiency is gained.
- [x] Add Protection's reaction for a visible attacker targeting an ally
  within 5 feet of the defender.

## 2014 Protection reaction — 2026-12-28

Both 2014 SRD catalogs expose Protection as a typed Fighting Style feature.
With a shield equipped, a visible primary opponent pauses before attacking an
encounter ally within 5 feet. The player can impose disadvantage or let the
attack resolve with its original mode. The prompt, reaction use, save, resume,
and event replay are covered by focused core tests. The isolated terminal
playtest used a shield-equipped Fighter in the Observatory practice circle:
the Practice Echo moved into range and targeted the partner, then the player
used Protection before the attack roll. Exact `.1.39` and committed `.1.23`
save fingerprints migrate to `.1.40`; altered fingerprints are rejected, and
the campaign advances from `.1.0` to `.1.1`. The all-features workspace suite
passes (1,902 passed, 0 failed, 3 ignored), as do locked workspace check,
strict Clippy, and strict 2014 campaign/ruleset validation.
Source: [D&D Basic Rules (2014), Fighter](https://www.dndbeyond.com/sources/dnd/basic-rules-2014/classes).

## 2014 Leather Armor and Defense - 2026-12-22

Leather Armor now requires light armor proficiency for unpenalized rolls and
spellcasting. The existing Defense style adds 1 Armor Class while the armor is
worn. A shield alone does not activate the style.

The terminal run equipped Leather Armor on a Wizard and confirmed blocked
casting. After selecting Fighter and Defense, Armor Class reached 12 with armor
and 14 with a shield. Removing the armor left Armor Class at 12 with the shield.
Both items and Armor Class 14 survived resume. Ruleset 0.1.32 accepts exact
0.1.31 saves. All 1,688 workspace tests and strict verification gates passed.

## 2014 light armor options - 2026-12-22

The SRD fixture now includes Padded Armor and Studded Leather alongside Leather
Armor. Padded Armor grants 11 plus Dexterity Armor Class and imposes disadvantage
on Stealth checks. Studded Leather grants 12 plus Dexterity. All three use the
light armor proficiency and activate Defense while worn.

The isolated terminal runs confirmed Padded Armor's Stealth disadvantage with
Fighter proficiency, a normal roll after removal, and normal Stealth with
Studded Leather. Studded Leather and Armor Class 13 survived resume. Ruleset
0.1.33 accepts exact 0.1.32 saves. All 1,690 workspace tests and strict
verification gates passed.

## 2014 medium armor - 2026-12-22

Hide Armor, Chain Shirt, Scale Mail, Breastplate, and Half Plate use the
SRD 5.1 base Armor Class and a Dexterity modifier capped at 2. Scale Mail and
Half Plate impose Stealth disadvantage. Each requires medium armor proficiency
for unpenalized use.

Tests cover negative, zero, capped, and above-cap Dexterity in both 2014 packs.
The terminal run used Dexterity 18 and Defense. Scale Mail and Breastplate each
gave Armor Class 17. Scale Mail imposed Stealth disadvantage, while Breastplate
rolled normally. Scale Mail and its Armor Class survived resume. Ruleset
0.1.34 accepts exact 0.1.33 saves. All 1,691 workspace tests and strict gates
passed.

## 2014 heavy armor - 2026-12-22

Ring Mail, Chain Mail, Splint, and Plate use their SRD 5.1 Armor Class without
Dexterity and impose Stealth disadvantage. Chain Mail requires Strength 13 and
Splint and Plate require Strength 15 to avoid a 10-foot speed reduction. Ring
Mail has no Strength requirement. Heavy armor proficiency controls the usual
armor penalties. A typed feature can exempt a wearer from the speed reduction.

The isolated terminal runs equipped Plate at Strength 12 and 15. Both showed
Armor Class 18 and Stealth disadvantage. Speed was 20 and 30 feet respectively,
and both values survived resume. The fixture currently offers Fighter as a
multiclass, which grants light and medium armor and shields. Starting as a
Fighter with heavy armor proficiency remains open. The exemption is covered by
an authored test feature.

Ruleset 0.1.35 accepts exact 0.1.34 saves. All 1,693 workspace tests and strict
verification gates passed.

## 2014 Fighter creation and starting equipment - 2026-12-22

The 2014 fixture offers Fighter at creation with its starting armor, weapon and
saving throw proficiencies, Second Wind, a Fighting Style, and two class skills.
Wizard steps remain available for Wizards. Changing the class during creation
clears choices from steps that no longer apply.

Starting equipment can move from the character's grants into a tracked item
and be equipped through the inventory. The transfer and equipment events are
validated on replay. The starting Fighter loadout uses one valid SRD combination.
The complete equipment choice catalog remains open.

The terminal playtest creates a Fighter with Defense, equips Chain Mail, and
checks Armor Class and resume. Exact 0.1.35 saves and unfinished Wizard drafts
remain compatible with ruleset 0.1.36. Starting Fighter heavy armor proficiency
now covers the gap recorded in the preceding verification.

The 2024 Fighter entry, Protection reaction, and remaining equipment choices
remain open.

## 2014 Fighter armor and pack choices - 2026-12-22

Fighter creation offers Chain Mail or Leather Armor with a Longbow and 20
Arrows. The player also chooses a Dungeoneer's Pack or an Explorer's Pack.
The choices grant their selected items and remain separate from multiclass
proficiencies. The weapon portion of the starting loadout still uses the
previous fixed combination.

Ruleset 0.1.37 accepts exact 0.1.36 saves. Unfinished Fighter drafts that
passed the new steps retain their previous Chain Mail and Explorer's Pack
choices. Older Wizard drafts keep their place in the creation sequence.

The terminal playtest selected Leather Armor and a Dungeoneer's Pack.
Defense gave Armor Class 13 with the armor equipped, and resume preserved
it. All 1,699 workspace tests and strict verification gates passed.


## 2024 Wizard Spell Mastery - 2026-12-22

- [x] Grant Spell Mastery at Wizard level 18 and choose one known level-one
  action spell and one known level-two action spell from the spellbook.
- [x] Cast each chosen spell at its base level without a slot. Keep both
  spells prepared outside the normal preparation capacity.
- [x] Recover missing choices from older exact-fingerprint saves through
  Pending Choices. Include spells learned during the same level-up.
- [x] Exchange one mastered spell for a same-level eligible spell after a
  long rest. Stage the exchange alongside a cantrip exchange when permitted.
- [x] Expand the bundled spell catalog to support natural progression to level 18.

The terminal fixture uses a synthetic level-18 character with a reduced
spellbook. The level-up regression supplies test-only spells to exercise the
complete chooser. Ruleset 0.1.30 accepts exact 0.1.29 saves.
All 1,710 workspace tests and strict gates passed. An isolated terminal run
selected Mage Armor and Blur, then confirmed both prepared after resume.

All 1,711 workspace tests and strict gates passed. A numbered transcript
exchanged Mage Armor for Magic Missile, completed the rest, and confirmed the
prepared spell after resume.

## 2024 Wizard Signature Spells - 2026-12-22

- [x] Grant two distinct level-three spells from the Wizard spellbook at level 20.
- [x] Keep both prepared outside normal preparation capacity.
- [x] Track each spell's slot-free cast separately and recover it on a short or long rest.
- [x] Recover choices from exact predecessor saves and allow spells learned during the level-up.
- [x] Validate the base cast level and complete class-choice count.
- [x] Expand the bundled spell catalog for natural progression to level 20.

Ruleset 0.1.32 accepts exact 0.1.31 saves. Focused tests cover selection,
duplicate rejection, casting, rest recovery, level-up, and save resume.
The isolated terminal fixture is available through
./scripts/prepare-signature-spells-playtest.ps1.

All 1,715 workspace tests and strict verification gates passed.
The terminal transcript selected both spells
and confirmed them after resume.

### Natural spellbook progression acceptance

The current 2024 Wizard grant contains five cantrips and 44 leveled spells.
Spell choices must fit the highest slot level available to the Wizard. Eligible
leveled spell counts at levels 12–20 are 37, 38, 38, 41, 41, 44, 44, 44, and
44. The sequential chooser and capstone save/resume acceptance is recorded
below.

#### 2024 Wizard level 13 spellbook choices — 2026-12-29

- [x] Add Chill Touch, Disintegrate, Finger of Death, Circle of Death, and
  Sunbeam to the standalone and embedded SRD catalogs and the Wizard grant.
- [x] Cover sourced damage, saves, scaling, concentration, and modeled
  conditions with deterministic content tests. Disclose unsupported healing
  prevention and melee-specific attack interactions, object/creature
  disintegration, Zombie creation, Circle material cost, Sunbeam line geometry,
  sunlight traits, and repeated beams.
- [x] Verify both catalogs have five cantrips, 32 leveled spells, 29 choices
  through level 6, and exactly 30 through level 7. Exercise the exact level-13
  chooser candidates and cast/resume paths for all five spells.
- [x] Preserve save schema 12 and register exact standalone, embedded, and
  Wizard campaign predecessor fingerprints.
- [x] Play the Finger of Death fixture through the line-oriented terminal,
  confirm its failed Constitution save and seventh-level slot spend, then
  relaunch the same copy and confirm the duel resumes in round 2.
- [x] Manually play the other four documented spell fixtures and check their
  source-specific effects and spent slots after resume. Disintegrate failed
  its Dexterity save and spent a sixth-level slot; Circle of Death resolved
  against both modeled targets and spent a sixth-level slot; Sunbeam dealt
  radiant damage, blinded the failed-save target, and spent a sixth-level
  slot; Chill Touch hit at 5 feet for three d10 damage at character level 15.
  Each fixture resumed in round 2 with the spellbook available.

## 2024 Wizard Greater Invisibility — 2026-12-29

- [x] Add Greater Invisibility to the standalone and embedded 2024 SRD catalogs
  and Wizard spell grant. Model its one-minute concentration, self-targeted
  duel condition, Advantage on the caster's attacks, and Disadvantage on
  attacks against the caster. Record that sight-based detection and other
  Invisible-condition interactions are not represented.
- [x] Add exact `.55` standalone, `.51` embedded, and `.21` Wizard campaign
  predecessor fingerprints. Keep save schema 12 unchanged and update natural
  spellbook eligibility checks to 34 authored leveled spells.
- [x] Cast through the isolated terminal route and resume the same save:

  ```powershell
  .\scripts\prepare-wizard-spellbook-progression-playtest.ps1 -Spell GreaterInvisibility
  cargo run -p storyforge-tui -- play --pack target/2024-wizard-greater-invisibility-playtest
  ```

  The level-15 fixture cast at level 4, spent one fourth-level slot, and
  resumed at round 2 with Greater Invisibility active for 9 rounds after the
  Practice Echo's response.

Source: [SRD 5.2.1, Greater Invisibility (page 137)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=137).

Standalone ruleset `.1.57`, embedded Wizard ruleset `.1.53`, and campaign
`.1.23` accept their exact predecessors. The Wizard grant has 34 leveled spells:
31 are tier-eligible at level 12, 32 at level 13, and 33 at level 14. Levels 18
and 20 remain six and ten choices short. Formatting, locked workspace check,
strict Clippy, and the all-feature workspace suite pass.
Strict Academy, standalone Wands & Wizards, D&D 2014/2024, and Wizard campaign
validation report zero diagnostics; Academy and Wizard doctor report `ok`.

Formatting, `cargo check --workspace --locked`, strict Clippy, and
`cargo test --workspace --all-features --locked` pass with 1,963 tests passed
and 3 ignored. Strict Academy, Wands & Wizards, D&D 2014, D&D 2024, and Wizard
campaign validation report zero diagnostics; Academy and Wizard doctor report
`ok`. The full suite includes the accessibility snapshot and 107 terminal
transcript playthroughs.

- [x] Add source-backed Wizard spells and supported effects so a deterministic
  character can learn six leveled spells at level 1, then two at each level
  through level 20, reaching 40 at level 18 and 44 at level 20.
- [x] Check each level-up against the highest spell level available at that
  class level; do not use synthetic spell IDs or repeat a known spell.
- [x] Complete the same playthrough with Spell Mastery at level 18 and two
  distinct eligible Signature Spells at level 20.
- [x] Test the full authored catalog and level-up path, then save, resume, and
  confirm both capstone choices and prepared-spell state.

The sequential chooser regression uses the authored catalog and thresholds,
checks each level's candidates and known-spell totals, selects both capstones,
then saves and reloads the completed character. It isolates XP award behavior
by placing the character at each authored threshold before opening that level's
chooser; terminal capstone casting and rest recovery remain covered by the
manual fixtures below.

## 2024 Wizard Grease — 2026-12-29

- [x] Add source-backed Grease to the standalone 2024 SRD and embedded Wizard
  catalogs, Wizard grants, initial spellbook choices, and level-one Spell
  Mastery choices.
- [x] Model its point range, initial Dexterity save, Prone failure effect, and
  one-minute difficult-terrain area through typed effects. Record that repeat
  saves on entry and at turn end are not modeled.
- [x] Allow area saves with condition-only failure effects while preserving
  shared-damage validation for damage spells. Cover catalog validation,
  deterministic terminal casting, replay, exact predecessor migration, and
  save/resume without changing save schema 12.
- [x] Play the documented isolated terminal route and verify the selected
  point, save result, persistent terrain, and resumed duel. The Practice Echo
  succeeded on its Dexterity save; the one-minute area and spent first-level
  slot remained saved after relaunch.

Source: [SRD 5.2.1, Grease (page 137)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=137).
Standalone ruleset `.1.53`, embedded ruleset `.1.49`, and Wizard campaign
`.1.19` accept exact predecessors. The terminal resumed in round 2 with nine
area rounds remaining after the Echo's response. The new area resolver covers
the initial save and terrain state. Formatting, locked workspace check, strict
Clippy, the all-feature workspace suite, strict standalone/campaign validation,
and Wizard doctor pass. At this Grease milestone, natural spellbook acceptance
was still open; the later sequential acceptance appears below.

## 2024 Wizard Freezing Sphere — 2026-12-29

- [x] Add Freezing Sphere to both 2024 SRD catalogs and the Wizard spell grant.
- [x] Model its immediate point-centered 60-foot explosion, Constitution save,
  cold damage, half damage on success, and one additional d6 per slot above 6.
- [x] Cover source data, the level-eleven Wizard's slot-six terminal cast,
  exact content migration, and save/resume. Keep the save schema unchanged.
- [x] Play the isolated terminal route and verify the slot-six cast and saved
  slot state after relaunch; the resolved save application also survives in the
  serialized cast event.

Source: [SRD 5.2.1, Freezing Sphere (page 134)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=134).
The duel models the immediate explosion. It has no throwable globe or water
state, so the optional held-globe and frozen-water effects remain open.
Standalone ruleset `.1.54`, embedded Wizard ruleset `.1.50`, and campaign
`.1.20` accept exact predecessors `.1.53`, `.1.49`, and `.1.19`. Focused
content and TUI tests pass. Strict standalone/campaign validation reports zero
diagnostics, and Wizard doctor reports `ok`. The isolated route centered the
burst at 30 feet, spent its only sixth-level slot, and resumed on the saved
Shield reaction with that slot still spent. Save schema 12 is unchanged. The
all-feature workspace suite, formatting, locked check, strict Clippy, and
strict content checks pass, including the Windows accessibility snapshot.

## 2024 Wizard Darkness - 2026-12-30

- [x] Add level-two Darkness to the standalone and embedded 2024 SRD catalogs
  and the Wizard spell grants.
- [x] Model the point-centered 60-foot range, 15-foot heavy-obscurement area,
  concentration, and 100-round maximum; make it eligible for level-two Spell
  Mastery.
- [x] Validate the authored data in both packs and preserve exact standalone
  and embedded predecessor fingerprints without changing save schema 12.
- [x] Prepare and play the Darkness fixture, then resume with the area and
  spent slot preserved.
- [x] Remove spell-created light through level two when its bright or dim
  emission overlaps the Darkness area, including an emitter outside it; record
  removed conditions and verify replay, non-overlap, and save restoration.
- [x] Model Darkness centered on unattended objects and opaque coverings.

Standalone SRD is 0.1.68, embedded Wizard ruleset is 0.1.64, and campaign is
0.1.34. Exact predecessor fingerprints cover standalone .1.67
`f161e7208b851a749ed25189403b0253fa24a79014ce93d196f097c9b03e206d`, embedded
.1.63 `0b36225a798237b3c89853396f9551784cea1a1da2d243899fc5fa09b4c627cb`, and
campaign .1.33 `672cc3a966128b8cfe1485768749f718228c8e968f2a8f0eaaff7bf8059795b7`.
Current fingerprints are standalone
`968c7734438442c61bac3cd1ec2367ea445d1ced9eb0b7837492b80e23f97147`, embedded
`b2a231a9c89c5e724840f80c1f47836c337c6c2b9b553e124638fca9b9f58af7`, and
campaign `990ffece0a1c296343caecbe59354020288dbf70de0afd57a390db76724bbd46`.
Save schema 12 is unchanged. Authored unattended objects can center Darkness
when their positions project onto the duel axis; initial scene objects persist
through saves. An opaque covering rejects the cast before its slot is spent.
Cardinal positions outside the duel axis and object movement remain unmodeled.
The duel locates light-emitting conditions at their affected combatant and
checks their authored bright-plus-dim reach against the Darkness area on the
shared encounter axis; cone facing is not persisted.
Natural level-20 progression is covered in the acceptance section above.
Focused core replay and no-slot-spend tests, content profile and setup
validation, terminal spellbook target selection, and exact .1.63/.1.33 save
migration pass. The isolated transcript casts at the 30-foot Practice Lantern,
spends one level-two slot, and resumes the saved duel. Formatting, locked
workspace check, strict all-target/all-feature Clippy, and the full all-feature
workspace test suite pass. All terminal transcripts pass, including the
Windows accessibility snapshot. Strict Academy, Wands & Wizards, 2014 and 2024
SRD, and Wizard campaign validation report zero diagnostics; Academy and
Wizard doctor report `ok`.

## 2024 Wizard Longstrider - 2026-12-29

- [x] Add the SRD 5.2.1 level-one Transmutation spell to both 2024 SRD
  catalogs, grant it to Wizard spellbooks, and make it a Spell Mastery option.
- [x] Model its touch range and one-hour duration with a typed +10-foot speed
  condition; preserve the movement change through deterministic replay.
- [x] Register exact standalone and embedded predecessor fingerprints and the
  Wizard campaign migration; bump save schema to 12 for persisted target lists.
- [x] Add one extra target per slot above 1st and let the spellbook select
  distinct legal creatures with one slot. Validate every target and replay the
  ordered effects before committing the slot spend.
- [x] Cover target limits, duplicate rejection, one-slot spending, per-target
  conditions, event replay, schema-11 defaults, exact migrations, and the TUI
  cast/save/resume flow.
- [x] Play the documented close-range terminal route: move the Practice Echo
  from 30 feet to 5, cast at second level on the Echo and Ada, spend one slot,
  then quit and resume with both 600-round conditions and the slot count intact.

Source: [SRD 5.2.1, Longstrider (page 145)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=145).
Standalone SRD `.1.52` accepts exact `.1.51` saves; embedded Wizard ruleset
`.1.48` accepts `.1.47`; campaign `.1.18` accepts `.1.17`. Current standalone,
embedded, and campaign fingerprints are recorded in the Phase 23 handoff. The
terminal supports player and in-range duel-opponent targets for condition-only
effects. Free casts, Metamagic, ally targets, and mixed effects remain outside
this slice.

## 2024 Wizard Dispel Magic - 2026-12-22

- [x] Add level-three Dispel Magic to the 2024 Wizard spellbook catalog.
- [x] End each modeled ongoing spell on the target at or below the cast level.
- [x] Check separately for higher-level spells and validate the full result on replay.
- [x] Support self and in-range creature targets without requiring sight.
- [x] Add an isolated terminal route that removes Mage Armor and Blur.

Ruleset 0.1.33 accepts exact 0.1.32 saves. Object and independent magical-effect
targets remain open. The 2014 edition and the broader spell catalog still need
coverage.

## 2014 Wizard Dispel Magic - 2026-12-22

- [x] Add level-three Dispel Magic to both 2014 Wizard catalogs.
- [x] Reuse the ordered spell checks and creature targeting from the shared effect.
- [x] Accept exact 0.1.37 saves in ruleset 0.1.38.
- [x] Exercise the spell and resume in an isolated terminal playthrough.

Object and independent magical-effect targets remain open for both editions.

## 2024 Fighting Style feats - 2026-12-23

The 2024 SRD catalog includes Archery, Defense, Great Weapon Fighting, and
Two-Weapon Fighting. The Fighter progression records the level-one choice and
allows optional style replacement at each later level. Fighter entry remains
unavailable until weapon mastery is supported. Versatile weapon grips and
critical damage dice are covered by Great Weapon Fighting. Additional
weapon-specific damage dice remain open until those weapon features are
modeled.

Ruleset 0.1.34 and campaign 0.1.3 accept exact predecessor saves. The isolated
playtest seeds the style on a Wizard because Fighter entry is gated. Run
`./scripts/prepare-2024-fighting-style-playtest.ps1` with a fresh destination,
then play that directory. Select Weapon strike. The raw 2d6 rolls of 2 and 2
deal 6 damage after the minimum is applied. Quit and resume to inspect round 2.
Focused tests also cover critical dice, nonqualifying weapons, and replay.

## 2024 Fighter style replacement - 2026-12-23

Ruleset 0.1.36 and campaign 0.1.5 expose optional Fighting Style replacement
from Fighter level 2 onward. Exact 0.1.35 / 0.1.4 saves migrate without a save
schema change. Source: [SRD 5.2.1 Fighter rules, page 47](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=47).
The isolated terminal route starts as a Fighter with Defense:

```powershell
./scripts/prepare-2024-fighter-style-replacement-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/2024-fighter-style-replacement-playtest
```

Press `u`, choose a replacement such as Archery, press Tab for Review, and
press Enter. The playthrough advanced to level 2, removed Defense, added
Archery, and resumed with doctor reporting `ok`. Core tests cover replay,
optional skip, rejection without mutation, and a feature with another source.

## Stable-ID opponent movement replay - 2026-12-28

- [x] Add `CombatOpponentMoved` with an encounter-local opponent ID and exact
  previous/current battlefield positions.
- [x] Replay only a known, conscious opponent at its recorded prior position;
  enforce its authored movement speed and refresh its target distance.
- [x] Keep distances current after existing player or primary-opponent movement.
- [x] Cover stable IDs in nonnumeric roster order, event RON round-trip, stale
  snapshots, missing IDs, over-speed movement, defeated opponents, and target
  distance updates plus moved-combat save/resume in focused core tests.

The terminal does not expose player-controlled movement events for additional
opponents. Ordered response turns, the live content-fingerprint migration, the
paired-echo terminal route, and the separate Cleave extra attack are complete.
The isolated Cleave setup and terminal route in Guide 05f were validated;
bundled SRD content keeps Greatclub's source-backed Push property.

## 2024 Fighter Tactical Mind - 2026-12-29

- [x] Add the level-two Tactical Mind feature to the standalone SRD and Fighter
  ruleset catalogs.
- [x] Add a deterministic command that adds 1d10 to a failed active check and
  spends Second Wind only when the updated check succeeds.
- [x] Validate and replay the check/resource event; reject ineligible checks
  without spending resources or advancing the random stream.
- [x] Expose the feature through the terminal `T` shortcut and contextual hint.
- [x] Register the exact `0.1.45` SRD fingerprint predecessor; verify a Fighter
  campaign save migrates to `0.1.46` without changing save schema 11.
- [x] Cover success/failure resource behavior, event replay, terminal shortcut
  feedback, exact migration, and strict ruleset validation.
- [x] Play the isolated level-two Fighter route in a terminal and resume after
  using Tactical Mind; verify the new check total and remaining Second Wind.

The reproducible terminal route is documented in the
[Fighter campaign README](../../campaigns/srd-2024-fighter/README.md). Its
disposable chart DC of 100 guarantees that Tactical Mind's added die leaves
the check failed, so the playthrough verifies the no-spend branch and save
resume. The core tests cover a successful adjustment and the corresponding
Second Wind spend.

Source: [SRD 5.2.1 Fighter rules, page 48](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=48).

## 2024 Fighter Action Surge - 2026-12-29

- [x] Add Action Surge as a typed atomic feature and evented command in the
  standalone SRD and isolated Fighter ruleset catalogs.
- [x] Grant one use from Fighter level 2 through 16 and two uses from level 17;
  enforce once per turn and restore uses on a Short or Long Rest.
- [x] Save and replay the main-action/additional-action phase. Defer the
  opponent response after the main action, reject a Magic action in the extra
  phase without mutating state or RNG, and let End Turn close the phase.
- [x] Default the new combat fields for older saves and register the exact
  `.1.46` SRD predecessor fingerprint for `.1.47`; keep save schema 11.
- [x] Expose Action Surge with the terminal `Q` shortcut and contextual combat
  hint; cover unavailable feedback, replay, legacy defaults, and migration.
- [x] Play the isolated Fighter route, save after the first action, resume the
  additional-action phase, and end the turn to resolve one opponent response.
- [x] Pass the full workspace suite and strict campaign/ruleset validation.

The isolated, repeatable terminal route is documented in the
[Fighter campaign README](../../campaigns/srd-2024-fighter/README.md) and the
[generic character playtest guide](../guide-05f-generic-character-playtest.md).
The workspace run passed formatting, locked check, strict Clippy, and all
all-feature tests; the accessibility snapshot passed on Windows. Strict
standalone 2014/2024 SRD and Wands & Wizards ruleset checks, strict Academy and
Fighter campaign checks, and both campaign doctor checks pass.

## SRD Acid Arrow attack outcomes — 2026-12-29

- [x] Extend the typed ranged-spell attack effect with replay-checked effects
  on a miss and optional half damage for those miss effects. Preserve old
  effect and event deserialization with defaults; validate hit and miss
  branches against authored effects and upcast additions.
- [x] Add Acid Arrow to standalone and embedded D&D 2014/2024 Wizard catalogs.
  A hit deals 4d4 acid damage immediately and 2d4 at the end of the target's
  next turn; a miss deals half of the initial damage only. Each slot level
  above 2nd adds 1d4 to the initial and delayed damage. Use only the spell
  definitions in the [2014 SRD, page 114](https://media.dndbeyond.com/compendium-images/srd/5.1/SRD-OGL_V5.1.pdf#page=114)
  and [2024 SRD 5.2.1, page 107](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=107).
- [x] Bump affected content versions and register exact predecessor fingerprints
  for standalone and embedded rulesets and Wizard campaigns; preserve older
  mappings and keep save schema 11 unchanged.
- [x] Test hit/miss branches, half-damage rounding, upcasting, delayed damage
  timing, replay tampering, legacy defaults, exact migrations, and strict
  content validation.
- [x] Play the isolated 2014 and 2024 terminal spellbook routes through the
  delayed damage turn and resume in round two.
- [x] Pass formatting, locked workspace check, strict Clippy, and all-feature
  workspace tests after the final scaling adjustment.

The affected versions are standalone SRD 2014 `.42` and 2024 `.49`, embedded
Wizard rulesets `.42` and `.45`, and Wizard campaigns `.1.3` and `.1.15`. The
terminal setup script is `scripts/prepare-acid-arrow-playtest.ps1`; the two
Wizard campaign READMEs record edition-specific reproduction steps.

## 2024 Wizard Blindness/Deafness — 2026-12-29

- [x] Add Blindness/Deafness to both 2024 SRD catalogs and the Wizard spell
  grant. Model its Blinded choice with a Constitution save, end-of-turn repeat
  saves, and one additional target per slot level above 2.
- [x] Add the spell to level-two Spell Mastery choices. Record that the
  Deafened choice and noncombat sight-check consequences are not represented.
- [x] Cover both catalogs, level-13 spellbook eligibility, deterministic TUI
  casting, exact save migration, and save/resume. Keep save schema 12.
- [x] Play the isolated terminal route and verify the failed save, spent
  second-level slot, and active condition after relaunch. The Practice Echo
  failed its Constitution save, became Blinded, and failed its end-of-turn
  repeat save. The spell spent one second-level slot; after relaunch the duel
  resumed in round 2 with 9 rounds of Blinded remaining.

Sources: [SRD 5.2.1, Wizard spell list (page 80)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=80)
and [Blindness/Deafness (page 113)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=113).

## 2024 Wizard Hideous Laughter — 2026-12-29

- [x] Add the level-one spell to standalone and embedded 2024 SRD catalogs,
  the Wizard grant, initial spellbook choices, and level-one Spell Mastery.
- [x] Model the Wisdom save, Prone and Incapacitated effects, reaction
  prevention, end-of-turn repeat save, concentration, and one extra target per
  slot level above 1.
- [x] Document unsupported damage-triggered repeat saves with Advantage,
  laughter behavior, and movement and condition-removal details.
- [x] Test both catalogs, Wizard grant, Spell Mastery, target range, upcast
  target count, repeat-save condition, and deterministic TUI cast/save/resume.
- [x] Register exact standalone `.1.57`, embedded `.1.53`, and campaign `.1.23`
  save predecessors. Keep save schema 12.
- [x] Play the isolated terminal route through the failed Wisdom save, repeat
  save, and save/resume check. The Echo failed both saves, spent a first-level
  slot, and resumed in round 2 with Hideous Laughter active at 15 feet.

The spell data follows the [SRD 5.2.1 Wizard list, page 80](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=80)
and [Hideous Laughter, page 140](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=140).
The 2024 SRD catalogs now contain 35 leveled Wizard spells. Levels 12, 13,
and 14 have 32, 33, and 33 choices available within their slot tiers. The
level-18 and level-20 pools remain five and nine choices short.

Standalone `.1.58` fingerprint `53679eda1f8da3b794a91cb283bd5500816fdc78e7f31d2f8d1a8c2597e5093f`
accepts exact `.1.57` fingerprint `412dfdaf68a7f1373b749a440e11354ccb7feaa8a00b926508b4059815c78438`.
Embedded Wizard `.1.54` fingerprint `a1b873ae61ed1a267cbd886333110919689a22c1f3b6e7c862e29eb6098eedcd`
accepts `.1.53` fingerprint `f41366ea36c0d16bf148a58a68c41197fe5011ea9ac392e29e2fef241b332e61`.
Campaign `.1.24` fingerprint `ff33a7e44da218e2d94c61c9f6af2293cfddd14dcd73205ced8cf3fdb86ddf39`
accepts `.1.23` fingerprint `6b38f91185ab76ccac9840efb6615647f30fe236da4962712b8d2c111492a9cb`.
Save schema 12 remains unchanged.

## 2024 Wizard Power Word Stun — 2026-12-29

- [x] Add the SRD 5.2.1 level-eight Enchantment spell to both 2024 SRD
  catalogs and the Wizard spell grant.
- [x] Resolve the 150-HP threshold against the target's current HP. At or below
  the threshold, apply Stunned with an end-of-turn Constitution save; above it,
  set Speed to 0 through the target's response. Record the HP snapshot and
  selected branch in the cast application, and validate it during replay.
- [x] Validate that conditional HP branches use a positive threshold and both
  branches are condition effects. Cover both catalog copies and show both
  named outcomes and the threshold in the cast preview.
- [x] Register exact standalone `.1.58`, embedded `.1.54`, and Wizard campaign
  `.1.24` save predecessors. Keep save schema 12 unchanged.
- [x] Play both isolated threshold fixtures. At 150 HP the Echo became Stunned,
  failed its repeat save, and resumed in round 2 with the condition active. At
  151 HP Speed 0 prevented movement through the response, and the saved duel
  resumed in round 2 with the level-eight slot spent.

Sources: [SRD 5.2.1, Wizard spell list (page 81)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=81),
[Power Word Stun (page 154)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=154),
and [Stunned condition (page 189)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=189).

Standalone ruleset `.1.59`, embedded Wizard ruleset `.1.55`, and campaign
`.1.25` accept exact `.1.58`, `.1.54`, and `.1.24` predecessors. At this
milestone, the Wizard grant had 36 leveled spells: 32 were eligible at level
12, 33 at levels 13 and 14, 35 at levels 15 and 16, and 36 at level 17. Later
spell releases closed the natural progression gate recorded below.

Formatting, `cargo check --workspace --locked`, strict all-target/all-feature
Clippy, and `cargo test --workspace --all-features --locked` pass. The TUI
suite passes 612 unit tests and all 107 terminal transcripts, including the
Windows accessibility snapshot. Strict Academy, Wands & Wizards, D&D 2014/2024,
and Wizard campaign validation report zero warnings or errors; Academy and
Wizard doctor report `ok`.

## 2024 Wizard Web — 2026-12-29

- [x] Add the SRD 5.2.1 level-two Conjuration spell to both 2024 SRD catalogs
  and the Wizard spell grant. Keep it out of level-one creation choices and
  offer it as a level-two Spell Mastery choice.
- [x] Model its 60-foot point range, concentration, initial Dexterity save,
  Restrained condition, start-of-turn repeat save, Strength escape check, and
  one-minute difficult-terrain area through typed effects and condition data.
- [x] Cover both catalogs, source tier, Restrained attack/save/movement modes,
  and level-12–17 eligible spell counts. Terminal integration verifies the
  cast, failed repeat save, failed Strength escape, spent slot, replay, and
  save/resume for the condition and area.
- [x] Run the prepared level-fifteen Web route in the terminal and record the
  manual playthrough result below.

Source: [SRD 5.2.1, Wizard spell list (page 80) and Web (page 173)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=173).

The duel tracks one target and persistent difficult terrain. It does not model
the Web's cube geometry, additional creatures, re-entry, anchoring, light
obscurement, fire interactions, or Athletics proficiency on the escape check.
The Strength escape roll uses the existing generic ability-check path.

Standalone ruleset `.1.60` fingerprint
`e12e24aa8f197470e1c8c70aaa4d17c34137ddc31e503f5e8b6c093111328f34`, embedded
Wizard ruleset `.1.56` fingerprint
`d637a5db7071b7801d806246aa592b23bd8de2ffe6a51d48bf82f257412f40e4`, and
campaign `.1.26` fingerprint
`f7189af3d051b6497f442dcd8b75e69a435288fddf90a435e88a24fe7706e496` accept
their exact `.1.59`, `.1.55`, and `.1.25` predecessors. Save schema 12 is
unchanged.

Terminal check: `scripts/prepare-wizard-spellbook-progression-playtest.ps1
-Spell Web -Destination target/2024-wizard-web-2026-12-29`, then
`cargo run --target-dir target/web-playtest-build -p storyforge-tui -- play
--pack target/2024-wizard-web-2026-12-29`. Open the spellbook with `p`, cast
Web with `z` and Enter, then leave the spellbook with Esc. The Practice Echo
failed its start-of-turn Dexterity save, remained Restrained, and the level-two
slot decreased from three to two. The save retained Web's condition and area
with nine rounds remaining at round two. The deterministic integration test
also checks the failed Strength escape response and reloads the saved duel.

The grant now has 37 leveled spells. Eligible choices are 33 at level 12, 34 at
levels 13 and 14, 36 at levels 15 and 16, and 37 at level 17. Natural
progression still lacks three choices at level 18 and seven at level 20.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
the full workspace test suite pass: 365 content tests, 869 core tests, 613 TUI
unit tests, and 107 terminal transcripts. Strict Academy, Wands & Wizards,
D&D 2014/2024, embedded Wizard ruleset, and Wizard campaign validation report
zero warnings or errors; Academy and Wizard doctor report `ok`.

## 2024 Wizard Foresight — 2026-12-29

- [x] Add the SRD 5.2.1 level-nine Divination spell to both 2024 SRD catalogs
  and the Wizard grant. Its self-only touch cast lasts eight hours.
- [x] Model Advantage on attack rolls, all six ability checks, and saving
  throws; impose Disadvantage on incoming attacks through the typed condition.
- [x] Preserve both condition save-roll factors until all other save modifiers
  are combined, so opposing Advantage and Disadvantage cancel correctly.
- [x] Register exact standalone `.1.60`, embedded `.1.56`, and Wizard campaign
  `.1.26` predecessors. Save schema 12 is unchanged.
- [x] Verify both catalogs and eligible spell counts. The Wizard grant has 38
  leveled spells and 38 are eligible at levels 17, 18, and 20. Natural known
  spell progression remains two choices short at 18 and six short at 20.
- [x] Exercise self-target casting and eight-hour condition persistence through
  save/resume in the terminal integration test and the isolated fixture route.

Sources: [SRD 5.2.1, Wizard spell list (page 82)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=82)
and [Foresight (page 134)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=134).

The duel applies Foresight to the player only. It resolves a cast in one combat
action and does not end an existing Foresight condition when recast. These
limits are included in the authored spell description and playtest context.

Standalone `.1.61` fingerprint
`5ee00e24fc37e82c4f05e762db04b01016e87b64ca99e7313263b44b03dfc053` accepts
exact `.1.60`
`e12e24aa8f197470e1c8c70aaa4d17c34137ddc31e503f5e8b6c093111328f34`.
Embedded Wizard `.1.57` fingerprint
`6d7df35d6c06b88fe8b17fdca9eb9efac6bd5ea95a92786cf4abbb41b9772bc8` accepts
`.1.56`
`d637a5db7071b7801d806246aa592b23bd8de2ffe6a51d48bf82f257412f40e4`.
Campaign `.1.27` fingerprint
`97b9bd41466ca5180898a64dd726925ae38cab61ef345931c1552daf0da04964` accepts
`.1.26`
`f7189af3d051b6497f442dcd8b75e69a435288fddf90a435e88a24fe7706e496`.

Focused catalog, save-roll cancellation, exact migration, and TUI cast/save-
resume tests pass. In the isolated terminal fixture, Foresight was cast on
self, the ninth-level slot was spent, and the duel resumed at round 2 with
4,799 rounds remaining on the condition. Formatting, locked workspace check,
strict all-target/all-feature Clippy, and the all-feature workspace suite pass;
the Windows accessibility snapshot and all 107 terminal transcripts pass.
Strict Academy, Wands & Wizards, D&D 2014/2024, Wizard campaign, and isolated
fixture validation report zero warnings or errors. Academy and Wizard doctor
report `ok`.

## 2024 Wizard Power Word Kill — 2026-12-30

- [x] Add the SRD 5.2.1 level-nine Enchantment spell to both 2024 SRD
  catalogs and the Wizard grant.
- [x] Model the 100-HP cutoff as a replay-checked typed effect: at or below
  100 HP, the primary duel opponent is reduced to zero; above 100 HP, it takes
  12d12 Psychic damage.
- [x] Reject zero thresholds and non-primary-opponent instant-death targets.
  Permanent player-death state is not represented by the current life model.
- [x] Add deterministic core boundary, replay, and forged-snapshot tests;
  add cross-pack catalog and Wizard-grant validation.
- [x] Add level-17 spellbook cast and save/resume coverage for both branches.
- [x] Register exact standalone `.1.61`, embedded `.1.57`, and campaign
  `.1.27` predecessors. Save schema 12 is unchanged. Current fingerprints are
  standalone `b8ba0ceeb9df805209ca01e34b13ea76fb49bef76433266b2c04a096e540ca42`,
  embedded `fb8591188c6037582272a79e0e057e9be5431fbce5aba15b2b136e1135fd2a83`,
  and campaign `a2ca6a57d39944a774104a59add2bd144ab1613d08c0ab1d2cc4c6db5cf0412c`.
  Exact predecessor fingerprints are `.1.61` `5ee00e24fc37e82c4f05e762db04b01016e87b64ca99e7313263b44b03dfc053`,
  `.1.57` `6d7df35d6c06b88fe8b17fdca9eb9efac6bd5ea95a92786cf4abbb41b9772bc8`,
  and `.1.27` `97b9bd41466ca5180898a64dd726925ae38cab61ef345931c1552daf0da04964`.
- [x] Assert exact fingerprints and run both isolated terminal routes. At 100
  HP, the target was killed and victory recorded. At 101 HP, the seeded 12d12
  Psychic roll dealt 78 damage, leaving 23 HP; save/resume returned at round 2
  with the ninth-level slot spent. Both fixture doctors reported `ok`.
- [x] Finish locked workspace check, strict Clippy, the all-feature workspace
  suite, and strict pack validations. The Wizard migration gate advances exact
  predecessor saves through campaign `.1.28`; the TUI suite passes 618 tests
  with one ignored and all 107 terminal transcripts pass. Academy, Wands &
  Wizards, both D&D SRDs, and the Wizard campaign validate with zero
  diagnostics; Academy and Wizard doctor report `ok`.

Source: [SRD 5.2.1 Power Word Kill (page 153)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=153)
and [Wizard spell list (page 82)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=82).

The spell's instant-death typed effect is supported for the primary duel
opponent. The current life model has no permanent player-death state, so a
player target is rejected without spending the slot. Additional encounter
targets also remain unsupported by this instant-death effect.

## 2024 Wizard Mind Blank — 2026-12-30

- [x] Add the SRD 5.2.1 level-eight Abjuration spell to both 2024 SRD
  catalogs and the Wizard grant. Its typed condition lasts 14,400 rounds,
  grants Psychic-damage immunity, and carries an `immune_to_charmed` tag.
- [x] Apply Charmed immunity from active conditions in world and duel timelines.
  Spell planning and event replay share the same previous-snapshot check, so an
  immune application records a deterministic no-op and still spends the cast
  slot as expected.
- [x] Add core tests for blocked and unblocked Charmed effects and replay; add
  cross-pack source, duration, grant, condition-tag, and damage-immunity tests.
- [x] Add level-17 spellbook cast and save/resume coverage for the 24-hour
  condition. Mental detection, thought or emotion reading, remote observation,
  and control protections remain unmodeled and are stated in the pack data.
- [x] Register exact standalone `.1.62`, embedded `.1.58`, and campaign `.1.28`
  predecessors, migrating to `.1.63`, `.1.59`, and `.1.29`. The predecessor
  fingerprints are `b8ba0ceeb9df805209ca01e34b13ea76fb49bef76433266b2c04a096e540ca42`,
  `fb8591188c6037582272a79e0e057e9be5431fbce5aba15b2b136e1135fd2a83`, and
  `a2ca6a57d39944a774104a59add2bd144ab1613d08c0ab1d2cc4c6db5cf0412c`.
  Current fingerprints are `63780960f7835132d4b9a961766ea020d37a4ca9306c19875a87e8c46a990a86`,
  `621747b7be55f5e4cc2ce079340353e192f45b7f5b5755ca180f3d2faa3c2fbe`, and
  `a5b7c71f25231a25e79df9fbdd6651f9e0dce34d91d3a26016226bd75b1222ca`.
  Save schema 12 remains unchanged.
- [x] Prepare the isolated level-17 terminal fixture. Strict validation reports
  zero warnings or errors and doctor reports `ok`; Mind Blank spends the
  eighth-level slot and saves 14,400 rounds. Resuming in round 2 shows 14,399
  rounds active. Focused core, content, and TUI tests pass.
- [x] Finish `cargo fmt --all`, locked workspace check, strict all-target and
  all-feature Clippy, and the full all-feature workspace suite. The TUI suite
  passes 619 tests with one ignored; all 107 terminal transcripts pass. Strict
  validation reports zero diagnostics for all 12 campaigns and all three
  rulesets; Academy and Wizard doctor report `ok`.

At this Mind Blank milestone, the grant had five cantrips and 40 leveled
spells. Tier-eligible totals at levels 12–17 were 33, 34, 34, 37, 37, and 40.
The later Charm and Phantasmal Killer release completes the level-20 pool, and
the sequential level 1–20 acceptance is recorded below.

Source: [SRD 5.2.1 Mind Blank (page 149)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=149)
and [Wizard spell list (page 81)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=81).

## 2024 Wizard Disguise Self — 2026-12-30

- [x] Add the source-backed level-one Illusion to both 2024 SRD catalogs, the
  Wizard grant, the starting spellbook choices, and the level-one Spell Mastery
  choices. Its self condition lasts 600 rounds and supports a described
  appearance plus authored Investigation checks against the saved spell DC.
- [x] Document the source-backed apparent height, weight, and carried-gear
  appearance. Physical inspection and touch remain unsupported.
- [x] Add cross-pack validation for the spell, duration, target, grant, initial
  choice, Spell Mastery option, and appearance condition tags.
- [x] Add terminal cast, appearance edit, save, and resume coverage. The
  isolated playthrough spent a first-level slot, advanced to round two with 599
  rounds remaining, saved “A silver-haired academy archivist”, and showed that
  description after reopening the same fixture.
- [x] Advance standalone `.1.63` to `.1.64`, embedded `.1.59` to `.1.60`, and
  campaign `.1.29` to `.1.30` with exact fingerprint predecessors. Save schema
  12 is unchanged. Current fingerprints are standalone
  `b1a4fdfe19f9c005370b3f978e27f49812e2937e02d7e164794ba0c82fd65ab1`, embedded
  `3c1bdea518cc23a9bb4ef7baaff3c042917690b70b922a364babd456d77e6a57`, and
  campaign `33d5a90b703b34540b2a9fd96317b96f0b0142669c46d075bee2404e361e1b60`.
  The exact predecessor fingerprints are standalone
  `63780960f7835132d4b9a961766ea020d37a4ca9306c19875a87e8c46a990a86`, embedded
  `621747b7be55f5e4cc2ce079340353e192f45b7f5b5755ca180f3d2faa3c2fbe`, and
  campaign `a5b7c71f25231a25e79df9fbdd6651f9e0dce34d91d3a26016226bd75b1222ca`.
- [x] Finish `cargo fmt --all`, locked workspace check, strict all-target and
  all-feature Clippy, and the full all-feature workspace suite. The TUI suite
  passes 621 tests with one ignored; all 107 terminal transcripts pass,
  including the Windows accessibility snapshot. Strict validation reports zero
  diagnostics for all 12 campaigns and all three rulesets; Academy and Wizard
  doctor report `ok`.

At the Disguise Self milestone, the grant had five cantrips and 41 leveled
spells. The later Charm and Phantasmal Killer milestone below expands it to 44.

Source: [SRD 5.2.1 Wizard spell list (page 80)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=80)
and [Disguise Self (page 124)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=124).

## 2024 Wizard Charm and Phantasmal Killer — 2026-12-30

- [x] Add Charm Person, Charm Monster, and Phantasmal Killer to both 2024 SRD
  catalogs and the Wizard grant. Add Charm Person to the starting spellbook
  choices and level-one Spell Mastery choices.
- [x] Model Charm's Wisdom save, fighting-target save Advantage, one-hour
  Charmed condition, extra targets from higher slots, and the duel's hostile
  response suppression. Friendly social behavior, recognition, and ally-caused
  harm to the target remain outside the duel model.
- [x] Model Phantasmal Killer's initial 4d10 Psychic damage, half damage on a
  successful save, Frightened condition, attack Disadvantage, and repeated
  end-of-turn Wisdom save. Repeat-save damage, ability-check Disadvantage, and
  fear-based movement limits remain unsupported and are stated in the spell
  description.
- [x] Add cross-pack source-backed tests and terminal casts with save/resume
  coverage. The spellbook pool has 44 leveled spells; eligible totals at levels
  12–20 are 37, 38, 38, 41, 41, 44, 44, 44, and 44. Sequential spell choice
  and capstone acceptance are verified in the natural progression section
  below.
- [x] Register exact standalone `.1.64`, embedded `.1.60`, and campaign `.1.30`
  predecessor fingerprints for `.1.65`, `.1.61`, and `.1.31`, with save schema
  12 unchanged. Current fingerprints are standalone
  `3e518060fe725bf5bb3e7ef5d8eae2ed9d90dede92422f4e04c37987036ef525`, embedded
  `ee2e6bd62eb838f4d7f672a3949cf76e2fe2667eb0f071ec55bf452cf1eef0e5`, and
  campaign `0a75f0352cbfbed69979c86f187492ad7c9b9584de34044688c325d2cf80fc3b`.
  Exact predecessor fingerprints are standalone
  `b1a4fdfe19f9c005370b3f978e27f49812e2937e02d7e164794ba0c82fd65ab1`, embedded
  `3c1bdea518cc23a9bb4ef7baaff3c042917690b70b922a364babd456d77e6a57`, and
  campaign `33d5a90b703b34540b2a9fd96317b96f0b0142669c46d075bee2404e361e1b60`.
- [x] Finish formatting, locked workspace check, strict all-target/all-feature
  Clippy, and the full all-feature workspace suite. The TUI suite passes 624
  tests with one ignored; all 107 terminal transcripts pass, including the
  Windows accessibility snapshot. Strict validation reports zero diagnostics
  for all 12 campaigns and all three rulesets. Academy and Wizard doctor report
  `ok`; the three isolated spell fixtures validate and pass doctor.

## 2024 Wizard sequential natural progression — 2026-12-30

- [x] Run the real level-up chooser at every class level from 1 through 20
  against the authored Wizard catalog, selecting two distinct eligible spells
  per level without synthetic IDs or exceeding that level's slot ceiling.
- [x] Verify the fourth and fifth cantrip grants, level-2 Scholar choice,
  level-18 Spell Mastery, and two eligible level-3 Signature Spells at level 20.
- [x] Save and reload the level-20 character with all 44 leveled spells, five
  cantrips, both capstone selections, and their prepared state.

Focused regression:
`cargo test -p storyforge-tui --bin storyforge-tui wizard_learns_the_full_spellbook_through_level_twenty_and_resumes_capstones --locked`.
It stages each authored XP threshold to isolate progression from XP awards;
spell and feature selection still flows through the TUI chooser and confirm
action. The [Wizard playtest guide](../../campaigns/srd-2024-wizard/README.md)
documents terminal casting, recovery, and resume checks for the capstones.

Source: [SRD 5.2.1 Charm Person and Charm Monster (page 114)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=114),
[Phantasmal Killer (page 152)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=152),
and [Wizard spell list (page 80)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=80).

## Charmed ends after positive player spell damage — 2026-12-30

- [x] Route spell damage through the authored `ends_when_harmed_by_player`
  transition used by player attack replay. Keep the broader condition helper
  unchanged for condition application and grapple resolution.
- [x] Cover positive Fire Bolt damage and fire immunity in core. Replay both
  targeted casts and verify that only positive damage ends Charmed.
- [x] Add a terminal save/resume regression for Charm Person followed by Fire
  Bolt. Charmed ends after positive damage and stays ended after load.
- [x] Finish the manual three-spell route and record each fixture's observed
  combat and resume result in the playtest guide. Charm Person followed by
  Fire Bolt dealt 13 damage, removed Charmed, and resumed at round 3 without
  the condition. Charm Monster resumed with Charmed at 599 rounds;
  Phantasmal Killer resumed with its condition at 9 rounds. All three fixture
  packs passed strict validation and doctor.
- [x] Run formatting, locked workspace check, strict Clippy, the full
  all-feature suite, and bundled content validation. All 2,009 workspace tests
  pass with three ignored, including 627 TUI tests, the Windows accessibility
  snapshot, and 107 terminal transcripts. All 12 campaigns and three rulesets
  validate with zero diagnostics; Academy, Wizard, and all three isolated spell
  fixture doctors report `ok`.

## 2024 Fighter Tactical Shift — 2026-12-30

- [x] Add Tactical Shift as a typed Fighter feature granted at class level 5
  in the standalone SRD and both embedded 2024 catalogs. Validate its class and
  Second Wind resource references.
- [x] Record half of the effective movement speed when the same-class Second
  Wind feature is used. Save the remaining movement separately from ordinary
  speed, spend normal movement first, replay both movement sources, and clear
  the extra pool at turn advance. Old saves default to no extra movement; save
  schema 12 is unchanged.
- [x] Cover level-five eligibility, a full-speed move before Second Wind,
  extra movement after that move, combat serialization, deterministic replay,
  and all three 2024 catalog grants with focused core and content tests.
- [x] Register exact standalone `.1.68` to `.1.69`, Wizard embedded `.1.64`
  to `.1.65`, Wizard campaign `.1.34` to `.1.35`, and Fighter ruleset `.1.47`
  to `.1.48` plus campaign `.1.0` to `.1.1` migrations. The Fighter test
  verifies its published predecessor pair and campaign-version update.
- [x] Prepare an isolated level-five Fighter save. In the terminal, move 30
  feet, use Second Wind, save and reopen the encounter with 15 feet remaining,
  then spend those 15 feet. The save reports the expected 30-foot and 15-foot
  movement events; fixture validation and doctor pass.
- [x] Finish `cargo fmt --all --check`, `cargo check --workspace --locked`,
  strict all-target/all-feature Clippy, and the full locked all-feature
  workspace suite. The suite passes 2,032 tests with three ignored, including
  632 TUI unit tests and all 107 terminal transcripts. All 12 campaigns and
  three rulesets pass strict validation with zero warnings or errors; Academy,
  Wizard, Fighter, and the isolated Tactical Shift fixture pass doctor.

The current one-opponent fixture has no Opportunity Attack resolution. Tactical
Shift's extra movement is playable and persisted; its exception from
Opportunity Attacks remains unmodeled until combat implements those attacks.
