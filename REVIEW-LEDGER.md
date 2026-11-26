## 2026-11-17 — Phase 6 Metamagic selection and level-up spell flow

- Implemented the transient `u` level-up screen for configured single-class spell gains, optional replacements, and profile-defined Metamagic choices. Core requires the exact Metamagic increase in the next class row, validates unique options from the active category, stores selections on the character, and checks them again during replay. Picks remain staged until Review.
- Confirmed W&W starting spell picks belong at the end of creation, after the wand and other choices, immediately before Review. These picks satisfy the level-one known-spell totals; later learning and replacement happen during level-up.
- Both W&W packs now define the eight selectable Metamagic options and connect them to all three Casting Style profiles. A defaulted event field reads older level-up payloads; save schema 9 remains unchanged. Metamagic spending, compatibility, and cast transformations remain open.
- Verification: formatting, locked workspace check, strict Clippy, 246 workspace tests plus doc tests, strict Academy validation (9 scenes), standalone W&W validation (76 options), and Academy `doctor` pass with stable Rust 1.99.1.
- Remaining for Guide 13: other class/school feature choices, HP increases, XP thresholds, Metamagic spending and cast effects, and target-based spell effects. Guide 13 / Phase 6 remains active; target Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope.

## 2026-11-17 — Phase 6 targeted spell effects and spellbook casting

- Added replay-checked target spell casts for typed damage, healing, resource restoration, round-limited condition records, and story flags. Combat casts resolve against one opponent and keep the existing enemy turn in the same command batch. Rejections leave spell slots and seeded RNG unchanged.
- The `p` spellbook now stages casts with `z`, previews target, slot, and effects, confirms with Enter, switches duel targets with Tab, changes slots with arrows, and cancels with Esc. Story-flag spells use the existing magic command. Bundled W&W spell records still have no typed effects, so the current catalogs cannot cast them yet.
- Schema 10 adds defaulted duel condition state and migrates schema-9 saves. Conditions are displayed and expire by round, but no gameplay effects are defined for condition IDs. Saves, resistances, and area targeting remain open.
- Verification: formatting, locked workspace check, strict Clippy, 260 workspace tests, strict Academy and W&W validation, and Academy `doctor` pass. Campaign and ruleset versions did not change.
- Guide 13 / Phase 6 remains active; continue toward Guide 23 / Phase 23 / version `1.23.1`. npm/npx remains out of scope.

## 2026-11-17 — Phase 6 typed Metamagic costs and pairing

- Added typed `MetamagicPointCost` and compatible-option IDs to selectable Metamagic content. Both W&W catalogs encode fixed costs, Twinned Spell's base-level cost with a one-point cantrip minimum, and Empowered Spell's seven compatible pairings.
- Ruleset validation rejects missing or zero fixed costs, self or duplicate pairings, and IDs outside the same Metamagic category. The field defaults when absent, so there is no save migration or schema bump.
- Open: cast-time TUI option selection, targeting restrictions, spell transformations, Flexible Casting, HP/XP advancement, and remaining source-backed feature mechanics. Core cast commands already enforce learned-option ownership, compatible pairs, typed Sorcery Point costs, and replay-checked spending. Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope.
- Verification: formatting, `cargo check --workspace --locked`, strict Clippy, all 264 workspace tests plus doc-test targets, strict Academy validation (9 scenes), standalone W&W validation (76 options), and Academy doctor pass. Content versions are standalone W&W `1.4-storyforge.11`, Academy `0.1.10`, and embedded W&W `1.4-storyforge.12`.

## 2026-11-17 — Phase 6 generic level-up feature choices

- Class progression rows can declare category and count grants for class, school, or other selectable options. The `u` screen stages those choices until Review.
- Core checks category, count, option availability, duplicates, and prerequisites. It applies each option's typed effects after advancing the class level and regenerates the result during replay.
- The new `LevelUpSelection` field defaults empty, so old level-up events still load without a save schema change. No W&W progression data was added without source review.
- Verification: `cargo fmt --all -- --check`, `cargo check --workspace --locked`, strict Clippy, all 267 workspace tests plus doc-test targets, strict Academy and standalone W&W validation, and Academy doctor pass. Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope.
- Open: source-backed W&W class/school progression grants, HP/XP gains, Metamagic spending and transformations, condition mechanics, saves, resistances, area targets, and bundled W&W spell effects.
## 2026-11-17 — Phase 6 W&W school-feature progression choices

- Both W&W catalogs now define 49 source-backed school feature options across class levels 6, 10, 14, and 18. Progression grants offer one choice for all three casting styles; school and prior-feature prerequisites gate the available options.
- These choices use the existing replay-checked level-up selection flow and are recorded on the character. Their individual mechanical effects remain open.
- Starting class spells stay at the end of character creation, after the wand and immediately before Review. School-granted spells remain automatic at the required slot level.
- Verification: cargo fmt --all -- --check, cargo check --workspace --locked, strict Clippy, all 268 workspace tests plus doc-test targets, strict Academy validation (9 scenes), standalone W&W validation (125 options), and Academy doctor pass. Save schema 10 stays unchanged. Standalone W&W is 1.4-storyforge.12, Academy is 0.1.11, and embedded W&W is 1.4-storyforge.13.
- Open: Intellect automatic level-3 school features, level-20 Signature Spells, source-backed feature mechanics, HP/XP advancement, runtime Metamagic spending and transformations, conditions, saves, resistances, area targeting, and typed effects for W&W spells. Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope.

## 2026-11-17 — Phase 6 Intellect level-three Diverse Studies

- Both W&W catalogs now grant Intellect's two level-one School features at class level 3. The level-up flow stages the pair automatically; Auror Training adds two proficiency picks and Natural Remedies adds one, only when that feature is selected.
- Core validates conditional grants in order and regenerates them during event replay. The level-up choice field has defaults for older content, so save schema 10 remains unchanged.
- Starting spell choices remain the final creation block after Wand and immediately before Review. The order regression verifies Wand precedes the spell block and Review follows it.
- Verification: `cargo fmt --all -- --check`, `cargo check --workspace --locked`, strict Clippy, 269 workspace tests plus doc tests, strict Academy validation (9 scenes, 0 warnings/errors), strict standalone W&W validation (137 options, 0 warnings/errors), and Academy doctor pass. Versions are standalone W&W 1.4-storyforge.13, Academy 0.1.12, and embedded W&W 1.4-storyforge.14.
- Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version `1.23.1`. Signature Spell selection is implemented; free casting and short/long-rest recharge, school-feature mechanics, HP/XP advancement, and runtime Metamagic work remain open. npm/npx stays out of scope.

## 2026-11-17 — Phase 6 Willpower Signature Spell selection

- At Willpower level 20, the `u` level-up flow stages two already-known third-level spells. Both W&W catalogs define the 22 third-level entries indexed on PDF page 65; the 18 unstarred spells enter general class grants, while four starred entries stay school/feature-only and are selectable only when already known.
- Typed content validation checks spell-choice category and level. The TUI offers only known third-level spells. Core rejects unknown or wrong-level Signature Spell picks, plus new and replacement spells above the next class row's highest slot level. Starting level-one spell picks remain after Wand and directly before Review; Signature Spells are a later level-up choice.
- No save schema changed. Verification: formatting, locked workspace check, strict Clippy, 273 workspace tests plus doc tests, strict Academy validation (9 scenes, 0 warnings/errors), standalone W&W validation (159 options, 0 warnings/errors), and Academy doctor pass. Versions: standalone W&W 1.4-storyforge.14, Academy 0.1.13, embedded W&W 1.4-storyforge.15.
- Remaining: Signature Spell free casting and short/long-rest recharge, individual school-feature mechanics, HP/XP advancement, and runtime Metamagic. Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version 1.23.1; npm/npx stays out of scope.

## 2026-11-17 — Phase 6 Academy Mending Tonic sample recipe

- Academy demo now loads the original Mending Tonic as content in campaigns/academy-demo/recipes.ron; a scene choice teaches it. The recipe uses one Common Herb and one Clean Water, a unique Brewing Kit, a Wisdom/Potion-making DC 11 check, a 30-minute duration, and a +5 exceptional margin.
- A failed check creates one Flawed output; a normal success creates one Standard output; an exceptional result creates two output instances. The current core contract tags outputs with the selected result quality, so the two exceptional-tier items carry Exceptional quality. Their intended standard-dose potency is not modeled yet.
- The recipe is an Academy teaching sample, not a W&W rule or a rule from the supplied PDF. Item-use healing (1d4 flawed, 1d6+1 standard) and the one-scene Nauseous effect remain unimplemented. Save schema 10 is unchanged.
- Verification: cargo fmt --all -- --check, locked workspace check, strict Clippy, all 273 workspace tests plus doc-test targets, strict Academy validation (9 scenes, 0 warnings/errors), strict standalone W&W validation (159 options, 0 warnings/errors), and Academy doctor pass. Versions: standalone W&W 1.4-storyforge.14, Academy 0.1.14, embedded W&W 1.4-storyforge.16.
- Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version 1.23.1; npm/npx stays out of scope. Signature Spell free casting/recharge, source-backed feature mechanics, HP/XP advancement, and runtime Metamagic remain open.

## 2026-11-17 — Phase 6 Signature Spell casting and Wand-gated creation spells

- Each selected Willpower Signature Spell now gets one level-three free cast. Its use is stored in the character resource map, replay rechecks and consumes it, the spellbook defaults to that use, and arrow keys cycle to an available slot.
- One-hour short rests fire schedule hooks and restore configured short-rest resources without healing or restoring slots; long rests also recharge Signature Spells. A narrow W&W patch upgrade backfills missing uses while preserving spent resources. Save schema 10 is unchanged.
- All six starting-spell steps remain at the end of character creation after Wand and immediately before Review. Each step requires an already-selected Casting Style and Wand. The regression verifies both ordering and Wand gating; later spells and replacements stay in level-up.
- Verification: cargo fmt --all -- --check, locked workspace check, strict Clippy, 277 workspace tests plus doc-test targets, strict Academy validation (9 scenes, 0 warnings/errors), strict W&W validation (159 options, 0 warnings/errors), and Academy doctor pass. Versions: standalone W&W 1.4-storyforge.15, Academy 0.1.15, embedded W&W 1.4-storyforge.17; save schema 10.
- Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. Remaining work includes source-backed feature mechanics, HP/XP advancement, runtime Metamagic, condition rules, and bundled W&W spell effects.

## 2026-11-17 — Phase 6 Flexible Casting

- W&W profiles now grant Flexible Casting only to Willpower at class level 2. Profile data supplies the source slot-creation costs for spell levels 1–5; converting a slot grants points equal to its level.
- Press `f` in the spellbook to stage creating a temporary slot or converting an available slot. Core validates the derived Sorcery Point maximum and slot state; replay checks all resource and slot snapshots. Temporary slots are spent before permanent slots and vanish on a long rest. Duel conversions consume one bonus action per round, reset at round advance, and reject after the duel ends.
- Defaulted character, rest-event, and combat fields preserve older saves; schema 10 remains unchanged. The final character-creation spell block stays after Wand and immediately before Review, and each step remains gated on the chosen Casting Style and Wand.
- Verification: `cargo fmt --all`, locked workspace check, strict Clippy, all 291 workspace tests plus doc-test targets, strict Academy validation (9 scenes, 0 warnings/errors), standalone W&W validation (159 options, 0 warnings/errors), and Academy doctor pass. Versions: standalone W&W `1.4-storyforge.16`, Academy `0.1.16`, embedded W&W `1.4-storyforge.18`.
- Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version `1.23.1`. Remaining work includes cast-time Metamagic selection, spell transformations, individual feature mechanics, HP/XP advancement, conditions, and bundled W&W spell effects. npm/npx remains out of scope.

## 2026-11-18 — Phase 6 cast-time Metamagic chooser

- The spellbook `g` chooser stages up to two options the character has learned. The cast preview displays the Sorcery Point cost; no points are spent while choosing. Esc closes the chooser and preserves the pending cast, and the final cast confirmation sends the options through the existing core commands.
- Core remains authoritative for ownership, compatibility, cost, and resource spending. The TUI supports direct, targeted, slot-based, and Signature Spell free-cast command paths. Spell transformations and typed effects for the bundled W&W spell records remain open.
- Starting spells remain the final creation block after Wand and immediately before Review. The creation choices are gated on the Casting Style and Wand.
- Verification: formatting, locked check, strict Clippy, 293 workspace tests, strict Academy/W&W validation, Academy doctor, and diff whitespace check pass. Versions remain standalone W&W 1.4-storyforge.16, Academy 0.1.16, embedded W&W 1.4-storyforge.18; save schema 10.
- Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version 1.23.1. npm/npx stays out of scope.

## 2026-11-18 — Phase 6 Willpower Fierce Spell

- The supplied W&W page 11 feature is configured for Willpower at class level 3. It spends 2 Sorcery Points per added spell level to raise a leveled cast by one or two levels, subject to the highest available spell-slot level.
- In the spellbook, `h` stages the increase and previews its point cost. Core applies upcast effects at the effective spell level and spends points atomically only when a direct or targeted cast succeeds; rejected casts leave resources and slots unchanged. Fierce Spell can combine with staged Metamagic costs. Old spell-resolution events default to no level increase, so save schema 10 is unchanged.
- Verification: `cargo fmt --all`, `cargo check --workspace --locked`, strict Clippy, all 302 workspace tests plus doc-test targets, strict Academy validation (9 scenes, 0 warnings/errors), standalone W&W validation (159 options, 0 warnings/errors), Academy doctor, and `git diff --check` pass. Versions: standalone W&W `1.4-storyforge.17`, Academy `0.1.17`, embedded W&W `1.4-storyforge.19`.
- Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version `1.23.1`. Spell transformations, remaining feature mechanics, HP/XP advancement, condition rules, and typed effects for bundled W&W spells remain open; npm/npx remains out of scope.

## 2026-11-18 Class hit point progression

- W&W pages 11, 13, and 15 specify the hit dice and fixed gains for Willpower, Technique, and Intellect. Review offers either the fixed gain or a roll. Constitution applies at each level.
- Confirming Review adds the new HP while carrying over existing damage. Core records the rolled face by class and level and checks it against the seeded dice stream during replay. Earlier levels without rolls use the fixed gain. Older Academy saves keep their current HP.
- All 306 workspace tests passed, including fixed and rolled gains, altered roll rejection, and disk resume. Formatting, locked check, strict Clippy, strict pack validation, and Academy doctor passed. Academy is `0.1.18`. Its embedded W&W pack is `1.4-storyforge.20` and the standalone pack is `1.4-storyforge.18`.
- Guide 13 remains in progress. The next open areas include XP advancement, spell effects, and class and school features.

## 2026-11-18 W&W spell exchanges and Flexible Casting

- Review can apply up to two optional exchanges across known cantrips and leveled spells. Each swap stays in its spell category. Core rechecks the class grant, slot limit, and exchange count during replay.
- The W&W rulebook gives all three Casting Styles Flexible Casting. At level 2, each can open it with `f` from the spellbook and use its own Sorcery Point pool.
- All 310 workspace tests passed with locked check, strict Clippy, both strict pack validations, and Academy doctor. Academy is `0.1.19`. Embedded W&W is `1.4-storyforge.21` and standalone W&W is `1.4-storyforge.19`.

## 2026-11-18 Academy shop and crafting route

- The Lantern Row Apothecary sells the Brewing Kit, Common Herb, Clean Water, and a Ward Pin that adds 1 Armor Class when equipped. It buys finished Mending Tonic. Academy games start with 12 minor currency units and 12 runtime inventory slots.
- The playthrough test learns the recipe, travels to the shop, buys supplies, equips the pin, brews the tonic, sells a dose, returns to the grounds, and resumes from disk. The supported Academy 0.1.19 upgrade adds stock and capacity while preserving saved items and their IDs. It gives the opening allowance when the previous wallet is empty.
- All 313 workspace tests passed. Formatting, locked check, strict Clippy, both strict pack validations, and Academy doctor passed. Academy `0.1.20` embeds W&W `1.4-storyforge.22`. The standalone W&W pack remains `1.4-storyforge.19`.

## 2026-11-18 Academy Mending Tonic use

- Select a dose in inventory and press Enter. Flawed heals 1d4 and adds Nauseous until the next scene. Standard and Exceptional heal 1d6 + 1 per dose. Healing stops at maximum HP. Full health rejects use before consuming the dose.
- Engine tests cover altered and truncated replay events, including the enemy response during a duel. The TUI test verifies the dose, healing roll, status, and scene expiry through save and resume. The supported Academy 0.1.20 upgrade keeps existing doses, shop stock, and the wallet.
- All 319 workspace tests passed with formatting, locked check, strict Clippy, both strict pack validations, and Academy doctor. Academy `0.1.21` embeds W&W `1.4-storyforge.23`. Standalone W&W remains `1.4-storyforge.19`.

## 2026-11-18 W&W Episkey

- Episkey is playable in both catalogs using the W&W PDF page 73 rules. It heals for 2d4 plus the casting ability modifier, plus one d4 per higher effective cast level. It spends the bonus action in a duel. Core enforces visibility, the 10-foot range, and the creature type restriction for opponents.
- Tests cover the dice modifier, slot and bonus-action spending, turn reset, blocked casts, replay, and Academy disk resume. The current duel only has the player and one opponent. The Academy demonstration supports self-casting Episkey.
- All 323 workspace tests, formatting, locked check, strict Clippy, strict Academy and W&W validation, and Academy doctor passed. Academy `0.1.22` embeds W&W `1.4-storyforge.24`. Standalone W&W is `1.4-storyforge.20`. Save schema 10 remains compatible with the previous Academy release.
- Guide 13 / Phase 6 stays active toward Guide 23 / Phase 23 / version `1.23.1`.

## 2026-11-25 Phase 6 experience thresholds and Academy reward

- Added ruleset-configured cumulative XP thresholds and named XP awards. Single-class level-up now checks the next threshold in core and the TUI; scene rewards emit replay-checked events, cannot be claimed twice, and appear on configured character sheets.
- The Academy brass-seal choice grants 300 XP. Academy and standalone 2014/2024 SRD profiles use the common 5e threshold curve. W&W uses that curve by inference because the supplied PDF defines no separate XP thresholds.
- Save schema 10 is unchanged. Exact supported Academy and SRD pack upgrades preserve prior XP and credit the seal award once when the older save proves it was claimed.
- All 330 workspace tests passed. Formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 pack validation, Academy doctor, and `git diff --check` passed. Academy is `0.1.23`, embedded W&W `1.4-storyforge.25`, standalone W&W `1.4-storyforge.20`, both SRD rulesets `0.1.1`, and save schema 10.
- Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version `1.23.1`. Remaining work includes condition mechanics, class/school feature mechanics, spell effects and targeting, and multiclass progression. npm/npx remains out of scope.
## 2026-11-25 — Phase 6 Stupefy, Unconscious, and Rennervate

- Both W&W catalogs now define Stupefy as a 60-foot ranged spell attack. It applies Unconscious only on a hit, for 10 minutes, 1 hour at slot level 3, or 8 hours at slot level 4. Rennervate removes Unconscious from a visible target within 10 feet. The source describes six-second combat rounds; duration-to-round conversion is an implementation inference.
- The supported one-opponent duel skips the opponent response while it is Unconscious and gives Advantage to attacks against it. A natural-20 ranged spell attack doubles only on-hit damage dice; healing and conditions are unchanged. Replay derives the critical from the recorded attack roll and rejects a forged single-die damage snapshot. Miss, hit, upcast, range rejection, turn skip, Advantage, counterspell removal, and save migration paths are covered. The PDF's optional beast target and broader condition rules remain open.
- Verified starting spell-selection order remains at the end of character creation: after Wand and other required choices, immediately before Review. Both spell-selection and target-lock regressions pass.
- Save schema 10 is unchanged. All 334 workspace tests passed. Formatting, locked check, strict Clippy, strict Academy and W&W/2014/2024 validation, Academy doctor, and `git diff --check` pass. Current versions: Academy `0.1.24`, embedded W&W `1.4-storyforge.26`, standalone W&W `1.4-storyforge.21`, both SRD packs `0.1.1`.
- Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope.


## 2026-11-25 — Phase 6 Extended Spell condition-duration transformation

- Added a typed `DoubleConditionDuration` transformation to Metamagic rules and configured Extended Spell in both W&W catalogs. Timed conditions lasting at least 10 combat rounds double to a maximum of 14,400 rounds (24 hours). Slot and Fierce Spell upcasts resolve first; the transformation also reaches ranged spell attack on-hit conditions.
- A cast without an eligible typed condition is rejected before resources are spent. Replay regenerates the transformation and rejects altered duration snapshots. The round conversion assumes six seconds per combat round; that is an implementation inference. Non-condition spell durations and Resistant Spell remain open.
- Metamagic transformation metadata defaults for older content. Save schema 10 is unchanged. The Academy release is `0.1.25`, embedded W&W `1.4-storyforge.27`, and standalone W&W `1.4-storyforge.22`. An exact Academy `1.4-storyforge.26` save upgrade preserves character state.
- All 337 workspace tests passed. Formatting, locked workspace check, strict Clippy, strict Academy and W&W/2014/2024 validation, Academy doctor, and `git diff --check` passed. Doctor reports ruleset fingerprint `9d540aa00afcba65a61b0af0ab48c7885279cf0be099716e3c45d1967f8128a7` and campaign fingerprint `75c49a3c4517719a023009c19e7b8c9285ac4446aa94f1d164ca6815fce5374c`.
- Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version `1.23.1`. npm/npx remains out of scope.

## 2026-11-25 — Phase 6 Reparifors healing

- Both W&W catalogs now implement the healing from the Reparifors spell entry: 1d8 hit points, plus 1d8 for each slot level above first. The source says touch range and does not exclude undead or constructs. Storyforge represents touch as a visible target within five feet because its current range model is numeric; that mapping is an implementation choice.
- A review caught that the first target rule used by Reparifors excluded undead and constructs. The pack now uses a visible-creature range rule that allows all creature kinds while retaining visibility and distance checks. Episkey and Rennervate keep their separate source-specific exclusions.
- The cure of one disease or one named condition is not implemented. Academy spell-choice summaries now describe only the healing supported by this release. Save schema 10 is unchanged. Academy 0.1.26 embeds W&W 1.4-storyforge.28; standalone W&W is 1.4-storyforge.23. The exact supported migration from Academy 0.1.25 with embedded W&W 1.4-storyforge.27 fingerprints preserves prior state.
- All 340 workspace tests passed. Formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and `git diff --check` passed. Doctor reports ruleset fingerprint `4903c07b3dc49bb38abc1152e094a7e99efd7f46b5dfd98ab948c4497e3b9732` and campaign fingerprint `0829fb68182d2e4f3e687b62bb61c8241c6232f92a5c331635b650ceb7f633a0`.
- Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version `1.23.1`. Most W&W spell effects, disease/condition cure mechanics, broader condition rules, saving throws, resistances, area targeting, feature mechanics, and multiclass progression remain open; npm/npx remains out of scope.

## 2026-11-26 - Phase 6 Conjunctivia attack, vulnerability, and blindness

- Both W&W catalogs implement the PDF page 69 rule: a 90-foot ranged spell attack deals 4d8 necrotic damage and blinds for up to 1 minute on a hit; a Constitution save at each target turn end against the caster's DC ends the condition; magical resistance makes the creature vulnerable; and slots above 3rd add 1d8 each. The one-opponent duel applies Disadvantage to the blinded opponent's attacks and Advantage to attacks against it.
- `storyforge-core` records the damage multiplier and condition save in replayable effect/event snapshots. Missing opponent save modifiers reject before slot or RNG use. The spellbook preview names the vulnerability and save. New serialized fields use defaults, so save schema 11 remains current; exact Academy `.39`-to-`.40` migration and resume pass.
- Academy is `0.1.38`, embedded W&W is `1.4-storyforge.40`, and standalone W&W is `1.4-storyforge.35`. Doctor fingerprints: ruleset `f9f71e16fc547656b316a8f7f5b9de57cf569f95da5c301c3596693458fc2fd3`; campaign `f34af9ecfcc97df442f662f947e5895af0b4befb7d2d90cb339cc6480f4239e6`.
- All 402 workspace tests pass, including legacy serde defaults, both-pack content checks, save replay, save rejection, the new TUI preview, and `.39` migration. Formatting, locked workspace check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and `git diff --check` pass. Manual TUI playtest remains pending.
- Phase 6 / Guide 13 remains active toward Guide 23 / Phase 23 / version `1.23.1`. General resistance and area targeting remain open; npm/npx stays out of scope.

## 2026-11-26 — Phase 6 Sagittario arrows and upcasting

- The W&W PDF page 86 defines Sagittario as a 150-foot ranged spell attack for 1d8 piercing damage plus the casting ability modifier. Each spell-slot level above 1st adds one independently rolled arrow; the source permits assigning arrows to one or multiple targets. The current one-opponent duel directs every arrow at the selected opponent, and multi-target assignment stays open.
- Both W&W catalogs use typed casting-modifier damage and per-slot additional-attack metadata. Core expands upcasts into individual ranged attack effects, records each attack and damage roll, applies the modifier to each arrow, and validates replay. The spellbook previews the extra attacks and preserves the spent slot and combat state on save/resume. Old effect payloads default the new fields; schema 11 remains current.
- Academy is 0.1.39 with embedded W&W 1.4-storyforge.41; standalone W&W is 1.4-storyforge.36. Exact Academy .40-to-.41 migration and standalone .35-to-.36 compatibility are covered. Doctor fingerprints: ruleset `0012299836291da88a318c01732d2f0303d72c92bbd6d0591024c2415aa5fdf8`; campaign `c897d4f828e051d4f442b50adf28244df8e4e73e9df0694f1c42423f6561e240`.
- All 409 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Manual TUI playtest remains pending.
- Phase 6 / Guide 13 remains active toward Guide 23 / Phase 23 / version `1.23.1`. Multi-target splitting and remaining W&W spell effects are open; npm/npx stays out of scope.

## 2026-11-26 — Phase 6 Petrificus Totalus

- The W&W PDF page 83 defines a 60-foot ranged spell attack that knocks a being prone and paralyzes it on a hit for up to one minute. A slot of level 3 or higher also permits beast targets.
- Both W&W catalogs now carry typed target and condition rules. In the one-opponent duel, paralysis blocks the target response and forces Strength and Dexterity saves to fail; event replay recomputes the forced-save result. The spellbook keeps a beast target selected at lower slots, and the core rejects those casts without spending a slot or advancing RNG.
- Concentration break handling and melee critical-hit behavior remain open. Defaulted condition and save fields preserve old payloads, so schema 11 remains current. Academy is 0.1.40 / embedded W&W 1.4-storyforge.42; standalone W&W is 1.4-storyforge.37. Exact .41-to-.42 save migration and .36-to-.37 standalone compatibility pass.
- All 417 workspace tests pass. Formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Doctor fingerprints: ruleset `0bb4ecb203e172e5e46ea3fc306b2a628c9ca92bbd49c4393315c891214610d0`; campaign `4309794f36438c7ada0b4c54612e52a7edecfa6146eb622430fce3aeec365b84`.
- Manual TUI playtest remains pending. Phase 6 / Guide 13 stays active toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope.

## 2026-11-26 - Phase 6 Reparifors condition cure

- Both W&W catalogs implement Reparifors healing and its optional cure of one active Blinded, Deafened, Paralyzed, or Poisoned condition on the selected target. The spellbook cycles eligible conditions with `[` and `]`; leaving the choice empty still heals. Core checks the selection before spending resources, records the before/after condition state, and verifies it during replay.
- The selected condition travels in a defaulted event field, so old targeted-spell events still deserialize and save schema 11 remains current. Disease cure remains open because runtime has no disease state; complete Deafened and Poisoned mechanics also remain open.
- Academy is `0.1.41`, embedded W&W is `1.4-storyforge.43`, and standalone W&W is `1.4-storyforge.38`. The exact Academy `.42`-to-`.43` migration and standalone `.37`-to-`.38` compatibility pass. Doctor fingerprints: ruleset `e0cb4cd0a832379db8e1c10fa9eb236d66a936de2f1ba5278d668cf454877e65`; campaign `4c7381b3e03979d366bf46355571ea51dd7ff9e8bad41c5cfeb43b4c0a7916c7`.
- All 420 workspace tests pass. Formatting, locked check, strict Clippy, strict Academy/embedded W&W/standalone W&W/2014/2024 validation, Academy doctor, and `git diff --check` pass. Manual TUI playtest remains pending.
- Phase 6 / Guide 13 remains active toward Guide 23 / Phase 23 / version `1.23.1`; starting spell choice stays after Wand and before Review. npm/npx remains out of scope.

## 2026-11-26 - Phase 6 Flipendo knockback

- Both W&W catalogs now implement the PDF page 74 push: failed saves push the opponent five feet per spellcasting modifier, successful saves push five feet. A nonpositive modifier produces no push. The typed effect updates the existing duel distance; event replay checks the pushed amount and before/after distance snapshots. Prone remains unsupported until a stand-up action exists, and both catalog descriptions disclose that boundary.
- Academy is `0.1.42`, embedded W&W is `1.4-storyforge.44`, and standalone W&W is `1.4-storyforge.39`. The exact Academy `.43`-to-`.44` migration and standalone `.38`-to-`.39` compatibility pass. The existing distance field means save schema 11 stays unchanged. Doctor fingerprints: ruleset `f64d89a95f90d28b78deb7781b44498672da1315d2be6cf6b19c83803c7c2593`; campaign `4b9a97e3c394441060e96c7f4ec5791db7b25171fc1c90ffeabeb00d48837940`.
- All 422 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Manual TUI playtest remains pending.
- Phase 6 / Guide 13 remains active toward Guide 23 / Phase 23 / version `1.23.1`. Starting spell choice stays after Wand and before Review. npm/npx remains out of scope.

## 2026-11-26 - Phase 6 Reparifors character-choice summaries

- The three Academy spell choices for Willpower, Technique, and Intellect now state that Reparifors restores 1d8 hit points, gains 1d8 per higher-level slot, and may remove one active Blinded, Deafened, Paralyzed, or Poisoned condition. They disclose that disease cure is not modeled. Runtime cure behavior remains unchanged and still validates, records, and replay-checks the optional condition selection.
- Academy is 0.1.43 / embedded W&W 1.4-storyforge.45; standalone W&W remains 1.4-storyforge.39 because it has no parallel character-choice options. Exact Academy .44-to-.45 migration preserves saves; schema 11 remains unchanged. Doctor fingerprints: ruleset 82bf0fca076fc4f8cd64d05de7c4278d0b15e810a2a62df01199992f0312e9e1; campaign bad2043bf88f1818a5030f925e6cced44631e2e3fb3867e2164feb295d8aba1b.
- All 423 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Manual TUI playtest remains pending.
- Phase 6 / Guide 13 remains active toward Guide 23 / Phase 23 / version 1.23.1. Starting spell choice stays after Wand and before Review. npm/npx remains out of scope.
