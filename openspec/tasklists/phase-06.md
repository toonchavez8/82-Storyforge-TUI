# Phase 06 tasklist: magic, inventory, economy, and crafting

## Reaction blocking and hostile condition saves

- [x] Apply Devicto's reaction restriction on a hit and Impedimenta's
  restriction on a failed save in both W&W packs. Suppress reaction offers
  while the player is affected and allow them again after expiry.
- [x] Capture the hostile caster's authored DC for repeated condition saves.
  Verify the same DC on replay and reject altered condition snapshots.
- [x] Add the Academy echo practice route and verify the blocked reaction
  through a terminal save and resume. Upgrade exact `.161` Academy saves to
  `.162` without changing save schema 11.
- [x] Enforce Impedimenta's action and bonus action choice. A player who
  uses a bonus action can end the turn, move, or release concentration.
  Action spells and other actions are rejected until the next turn.
- [x] Enforce Impedimenta's limit of one attack per turn for attack actions
  and spells with multiple attack rolls such as Sagittario. Replay checks
  the same limited effect plan while preserving the original spell record.
- [x] Implement delayed player action spells. Roll a d20 when casting under
  Impedimenta, spend the cast resources once, and offer completion on the next
  turn when the roll is 11 or higher. Using another action wastes the spell.
- [x] Apply delayed casting to hostile encounter spells. Record the check,
  complete the spell on the next enemy turn, and expire it when the enemy
  cannot act. Preserve verbal saves and reaction windows through replay.

Handoff context for moving this work to another account is recorded in
[the Phase 23 continuation note](../phase23-handoff-2026-12-18.md).

- Status: Core checkpoints 1–4 pass. Checkpoint 5's current inventory,
  economy, magic, loot, recipe, and ruleset integrations are implemented;
  checkpoint 6 now has craft preview, inventory, shop, and spellbook screens.
  One-opponent duels also support replay-checked Disarm contests and Capto
  protection for authored opponent-held objects at five feet or less, plus
  Depulso's Strength-contested push/drop effect from W&W PDF page 70.
  - [x] Add campaign-authored purchase requirements for special stock.
    Core checks the selected source option on purchase and replay, and the
    shop screen hides ineligible offers. The Academy's Concentrated Mending
    Tonic is an example stock item reserved for Potioneers. A `.154` save
    gains the item without resetting existing stock or money. The optional
    saved requirement defaults to absent for older products. Schema 11 remains
    current. Exact predecessor fingerprints protect the Academy migration.
    An isolated 80x24 run resumed Mira Wren, traveled to Lantern Row, bought
    the tonic, and resumed with stock 1 and wallet 4. The 973 workspace tests,
    formatting, locked check, strict Clippy, strict pack validations, and
    Academy doctor pass. Current fingerprints are ruleset
    `5bdb01bc275bb396c77d8d1fee2d69b156d0eb79c0f30283b13f3d2d9cd14077`
    and campaign `dcc41c948f387b87be99e857ae0fac6c6e35370d513d6ca24b55d72e3f87bde7`.
  Regular Customer now offers one common and one uncommon recipe during
  Potioneer creation, using the W&W page 42 lists and typed recipe grants.
  The 80x24 isolated creation and resume check retained both selections.
  Recipe knowledge does not supply a missing brewing formula. Older completed
  Potioneers can select missing recipes with `E` in the story view.
  The 970 workspace tests, formatting, locked check, strict Clippy, strict
  Academy and all ruleset validations, and Academy doctor pass. Current
  fingerprints are ruleset `9eb3e71f2c9480b637ec1b295c133bef1ea548a4947d22b48faf2c8183d0c478`
  and campaign `e2d01ee1261f2a4412efe2da6764d07acc6b18bca8b1a1171720120b7cdfa144`.
  Current content versions are Academy 0.1.147, embedded W&W
  1.4-storyforge.159, standalone W&W 1.4-storyforge.151, and D&D 2014/2024
  SRD 0.1.4. Save schema 11 remains current. Melofors records Blinded and
  Deafened as separate typed conditions in both W&W packs; hearing-dependent
  checks and extra targets from higher slots remain unsupported. Ne Ustio
  (W&W PDF page 81) grants typed fire immunity, doubles duration at slots 6–9,
  and adds dragon-fire immunity at slots 8–9. It remains a Charm school bonus,
  not a general Casting Style spell pick. Both W&W packs now waive concentration
  at slots 8–9, as the source says. An isolated 80x24 TUI check manually verified
  slot 7 versus slots 8–9, including slot 8 preserving an active Nebulus area.
  The synthetic level-17 save bypassed level-up progression. Code review found
  that ongoing conditions reused the effective source level for later
  concentration checks. Core now preserves that level for dispel checks and
  stores a defaulted actual-slot override when Fierce Spell or Resistant Spell
  shifts the source level across the concentration cutoff. Focused tests cover
  replay application, slot-8 nonreplacement, slot-7 replacement, RON
  round-trip, and legacy fallback. A legacy snapshot does not reveal its actual
  spent slot, so the fallback does not retroactively reinterpret an already-
  active condition. Langlock reaction offers now honor range, visibility, and
  sight obstruction; isolated TUI fixtures cover the fourth-level DC 14
  success/failure branches and an uninterruptible nonverbal cast. Core now
  resolves that incoming spell against the pre-reaction state, then applies
  Langlock after the hostile cast event. The reaction snapshot remains first
  in the atomic event batch for replay compatibility; a focused regression
  steps through the deferred application and the existing test verifies replay.
  A separate live fixture verifies a failed later Intelligence save and natural
  end-of-turn expiry. Disposable 80x24 TUI checks now combine Fierce Spell +1
  with Ne Ustio at slots 7 and 8: slot 7 records effective level 8 but still
  requires concentration; slot 8 records effective level 9 and leaves an active
  Nebulus area intact.
  Fiendfyre and dragon-fire damage sources are not modeled. Novum Spirare from
  W&W PDF page 81 now applies a 24-hour self-targeted breathing condition with
  action dismissal and immunity to the explicit `ww.damage.inhaled-poison`
  type. Simple timed conditions now persist on the player outside combat,
  expire against world time, transfer into and out of duels, and appear by
  ruleset title with remaining rounds on the configured sheet. The first slice
  covers Ferula Bandaging and conditions whose only world behavior is breathing
  underwater or in a vacuum. Save-ending conditions, concentration, delayed
  damage, and sustained effects still need a duel. Intellect-only Ritual
  Casting now supports known leveled ritual spells on the player: the command
  advances one world minute, spends no slot, and disallows upcasting and cast
  adjustments. The TUI exposes `y` only for eligible rituals. Novum Spirare
  applies its finite breathing ward; Exhilaro applies its typed fear-save ward.
  The source's concentration-based laughter and incapacitation clause after
  one round is not modeled. Environmental hazards, willing-ally targets, and
  the remaining 25 ritual-tagged spells remain open. Phase 5.3 now includes
  Goblin Cunning's typed Gobbledegook, magic-save effects, Small size, and
  occupied-space movement. Giant's Blood has typed Strength, size-based
  carrying, and a once-per-long-rest reaction for conditions from modeled
  hostile spells and authored magical hazards. Other magical effect sources
  remain unsupported. Focused core tests cover use, decline, spending, and
  replay. A live 80x24 Rain Wraith encounter verified the prompt, resource
  spend, removed condition, and saved event in a disposable Academy `.137` /
  embedded W&W `.149` fixture. The first run exposed a movement-enabled replay
  gap that left the saved round at 1 after its event log advanced to 2. Core now
  replays the full resistance command batch; a regression checks round 2 and
  reaction reset. A clean TUI fixture confirmed Round 2 survived quit/relaunch.
  The TUI TestBackend verifies the choice flow. Root crafting now supports
  checkless recipes with a standard result, no dice use, and a preview that
  states no roll is made.
  Zero-minute recipes complete instantly. The source-defined W&W potion
  proficiency matrix now maps a DM-assessed Poor/Normal/Superior input grade to
  Flawed/Standard/Exceptional output, using configured skill and tool
  proficiency IDs. The crafting preview offers the grade selector, and the
  completion event records it for replay validation. Inventory still does not
  store ingredient grades; harvesting and mixed-grade rules remain open.
  Star Grass Salve still has no runtime formula because the source gives no
  ingredient list. Page 91's star-grass ingredients are for Wound-Cleaning
  Potion and are not used as a substitute.
  - [x] Add a declarative ingredient-quality profile and the W&W Appendix A
    proficiency matrix. The Crafting preview lets the DM cycle the assessed
    grade; the no-roll completion event records it, and replay verifies the
    selected grade and result. No save or content version change was needed.
  The Potioneer background now grants the source-defined potioneer's-kit
  proficiency and kit in both W&W packs. Academy `.152` saves migrate that
  grant only when the character selected Potioneer; standalone `.146` to `.147`
  is patch-compatible. The generic character sheet renders the typed Tool
  proficiency by catalog item title; a TestBackend regression covers it. A
  fresh 80x24 Academy `.141` / embedded W&W `.153` run created Mira Wren with
  Potioneer and Natural Remedies; `c` showed Herbology, Potion-making,
  Potioneer's Kit under Tool Proficiencies, and the kit and notebook in
  inventory. Strict fixture validation reported zero warnings and errors.
  Regular Customer recipe choices are implemented. Special shop stock access is covered below. All 966
  workspace tests pass (177 content, 405 core, 2
  character math, 5 creation flow, 377 TUI); formatting, locked check, strict Clippy, doc
  tests, strict Academy/W&W/D&D 2014/D&D 2024 validation, and Academy doctor
  pass. Current doctor fingerprints are ruleset
  `308d9457a93f36fb7ef7b1f42b92d0fa66b306e2416b8162692d6b1804b0076f` and
  campaign `ccd527d953bcdcdf0b79351e18c6b319a34c1ca0f795a74dede06401b4485e96`.
  Academy `.152` to `.153` migration checks exact prior fingerprints
  `413fb7b7c88852a0e62fe3ee703487ccfcc12f01a8fb413651743183bcdd93c0` /
  `0838e8730823c50c1d84dc9fa4d72d7b6edbd80132ac750baaa4a1f6554e661e`;
  standalone W&W `.146` to `.147` patch compatibility is tested. Academy
  `.149` to `.150` migration checks exact prior fingerprints
  `4a5c5271b3e788a08eed538267aa0ff67199fa959c165c1a816084af4a41a1c3` /
  `6d638ad1de8f299ee4cdc6b9ff4845e164c1cb4423791c1403a2d93656060627`;
  standalone W&W `.143` to `.144` patch compatibility is tested.
  Manual Ne Ustio review used disposable synthetic level-17 Willpower saves in an 80x24 TUI; the fixtures seeded the known spell, level-7–9 slots, and Sorcery Points without using production saves. Base-slot checks confirmed slot 7 requires concentration and slots 8–9 do not. Combined Fierce Spell +1 checks then confirmed slot 7 records effective level 8 but still loses concentration to a later Nebulus cast, while slot 8 records effective level 9 and leaves an existing Nebulus area active. The slot-8 event spent 2 Sorcery Points and one slot, with 598 area rounds remaining after the opponent response. Ordinary level-up progression and fire damage sources remain unverified; the duel has no such sources.
  A separate isolated slot-2 Nebulus run recorded a 40-foot radius and confirmed that moving the player updates the saved player-relative area center. A follow-up 80x24 fixture manually verified the Rain Wraith entering a slot-1 Nebulus area: it moved from 60 to 30 feet after Ari's cast, crossing into the area centered 15 feet away with a 20-foot radius. Round 4, the 30-foot separation, and the active 599-round area survived quit and relaunch. Full map geometry remains open.
  - [x] Add Novum Spirare from W&W PDF page 81 to both packs as a 3rd-level
    Charm with self-targeting, a 14,400-round condition, typed underwater and
    vacuum breathing facts, action removal, and `ww.damage.inhaled-poison`
    immunity. Ordinary poison damage is unaffected. Academy `.131` / embedded
    W&W `.143` to `.132` / `.144` migration accepts only the exact prior
    ruleset and campaign fingerprints above; standalone W&W `.137` to `.138`
    patch compatibility is covered. Save schema 11 remains current. Focused
    content, core damage-type, and save-migration tests pass. A disposable
    synthetic level-17 80x24 TUI run cast the spell, confirmed the 14,399-round
    condition and spent slot after relaunch, removed Bubble-Head Charm with its
    listed action, and confirmed the condition stayed absent after a second
    relaunch. The seeded spell access and -100 enemy attack bonus were confined
    to the fixture. Environmental hazards, willing allies, and ritual casting
    are not modeled. Ritual Casting is now implemented as the following
    replay-checked slice; willing allies and environmental hazards remain open.
  - [x] Add default-false ritual metadata to leveled spell definitions and the
    passive `RitualCasting` feature effect. Add the time-aware
    `CastRitualSpellAtTarget` command, restricted to a known leveled ritual
    spell and the caster. Advance exactly one world minute before applying the
    spell; spend no spell slot and allow no upcast or cast adjustments. Reject
    the action during a duel, journey, or without an installed world clock.
    Reducer replay verifies the clock event and ritual cast as one ordered
    transition. TUI key `y` stages only an eligible ritual and previews the
    one-minute/no-slot/base-level constraints. Tests cover success, schedule
    advancement, no slot spend, rejection, forged markers, spellbook flow,
    rendering, and exact Academy `.147` save migration; schema 11 remains.
    A current-version 80x24 fixture completed the manual review: a synthetic
    level-3 Intellect save migrated from Academy `.136` / embedded W&W `.148`
    to `.137` / `.149`, displayed the ritual preview before confirmation,
    cast twice with no slot spend, advanced the clock by two minutes, and
    resumed with Novum Spirare's 14,400-round breathing condition. The same
    fixture opened Conditions with `x`, dismissed Bubble-Head Charm with Enter,
    and confirmed the dismissal after another resume. The preview was moved
    above the long spell description so its no-slot and timing rules fit at
    80x24. The fixture stayed under `target`; no production save or content
    version changed. The page-indexed source contains 27 ritual-tagged spells
    on PDF pages 66–88. Novum Spirare and Exhilaro are now marked in both W&W
    catalogs; review target and effect support for the other 25 before adding
    them to the ritual flow. Environmental hazards and willing-ally targets
    remain open.
  - [x] Add Exhilaro from W&W PDF page 72 to both packs as a 1st-level Charm
    ritual. Its supported 10-minute effect grants typed Advantage on saves
    against becoming frightened and persists as a finite world condition.
    Exhilaro's concentration-based laughter and incapacitation clause after
    one round remains explicitly unsupported. Core accepts typed save-advantage
    conditions in world time; the spellbook ritual cast adds one minute and
    spends no slot. Academy `.149` to `.150` migration checks the exact prior
    ruleset/campaign fingerprints `b87c850099bd1556952f31ba0054c7e24266e34da048551a94e5a4c0e89180df`
    / `27dca8986b5a0aebf29976df9e43a626d860d97b8aa4fc5982ed02e29d4f895a`;
    standalone W&W `.143` to `.144` patch compatibility is covered. Save
    schema 11 remains current. Focused content, core, spellbook, and migration
    tests pass. A disposable 80x24 TUI fixture migrated a `.149` save to `.150`,
    displayed the complete ritual preview, advanced the clock from minute 2 to
    3, spent no 1st-level slot, and saved a 100-round Exhilaro condition. After
    relaunch, the configured sheet displayed `Exhilaro (100)`. The fixture is
    under `target`; no production save was used.
  Ruleset-profiled player and
  opponent exhaustion, Brackium Emendo's exhaustion effect, and food/drink
  gated long-rest recovery are implemented. The unstarred level-2 Expelliarmus is now included in the
  spell grants for Willpower, Technique, and Intellect in both W&W catalogs;
  it had an effect definition but was missing from every Casting Style's
  selectable spell list. Academy `.116` to `.117` checks exact prior ruleset
  fingerprint `1b5419d4e5da049facd985a4a70ea9b6ab704c4f462fd5e1546a85b08cca1a3e`
  and campaign fingerprint
  `ffd89717111da3e55e685bd718354a920c7ce6c0bf432681e177de85ca1f3698`;
  standalone `.118` to `.119` patch compatibility is covered. Current Academy
  doctor fingerprints are ruleset
  `bb3cca7580764bad3153ba5975ad69f0a3362cfbdec8693bde1d00ca8e8f9427` and
  campaign `49e46a0606eccb5c53d1c5bc0a5d6caa917f405ced245fc86006c4b1c6631f51`.
  Protego and Protego Maxima now pause a qualifying incoming
  hit when a known or prepared reaction spell has an available slot or free
  cast. The saved attack is reassessed after the spell, before damage; the TUI
  offers the reaction spellbook or lets the player take the hit. Pending attack
  state is optional in saves, so older schema-11 combat saves still load.
  Willpower receives the typed Spell Deflection feature at level 3 in both W&W
  packs. Duel content now has an optional hostile-spell action payload with
  spell, cast level/DC, direct targets, and area members; campaign validation
  checks catalog references, target membership, area facts, and opponent save
  modifiers using the actual slot/cantrip-scaled effect plan from core. Old
  encounter payloads default the action to absent. Pending
  hostile-spell state now has a serde default, replayable offer event, and
  save/resume coverage; older combat saves still load under schema 11. The
  authored action now records caster level (legacy default 1, valid range
  1–20), so the read-only options query can inspect effects after slot
  upcasting and cantrip scaling. The enemy uses the authored spell once per
  duel when its effects fit the supported subset. If Spell Deflection is
  available, the turn pauses and the TUI offers the player a choice to deflect,
  redirect, or let the spell resolve. Deflection spends twice the spell level
  in Sorcery Points; the player automatically succeeds on a save, and a spell
  without a save has no effect unless redirected. Replay checks the pending
  spell, target, point snapshots, and effect applications. Campaign validation
  requires the opponent's save modifiers when a legal redirection needs them.
  Hostile ranged spell attacks and casting-modifier effects now resolve when
  encounter data provides the required statistics. While Protego is active,
  its typed condition blocks hostile ranged spell attacks whose effective
  level is at most half the protected character's proficiency bonus, rounded
  down. Protego Maxima does not grant that ward. Other unsupported effect
  families remain open.
  - [x] Manually verify no-save Spell Deflection in an isolated 80×24 Academy
    copy. The Sagittario prompt offered `Deflect without redirection` for 2
    Sorcery Points. The saved `CombatHostileSpellDeflected` event has no effect
    applications and records the pool changing from 5/5 to 3/5; Mira stayed at
    49 HP. After quit and resume, the duel reopened at round 2 with 49 HP and
    the spent resource intact. Strict validation had zero warnings and errors,
    and `doctor` reported `ok`.
  Other hostile spell TUI checks remain open.
  Ravenclaw In-Depth Knowledge now floors a proficient
  Intelligence or Wisdom check's d20 at 6 from W&W PDF page 5. Scene checks
  may name their skill; the engine adds proficiency only when the character
  owns it, applies the typed feature floor to each d20 before mode selection,
  and stores the floor in replayable dice requests. Old content and roll
  payloads default the new fields, so save schema 11 remains current. Academy
  `.75` to `.76` checks exact prior ruleset/campaign fingerprints; standalone
  W&W `.69` to `.70` patch compatibility is covered.
  Phoenix Song uses typed `EasePain` and `MaintainComposure` tags on authored
  scene checks. The passive grants Persuasion proficiency and Advantage only
  for Charisma checks with either tag. Old checks default to no tags, and the
  passive is restricted to atomic features.
  Duel encounters can now author typed damage resistances for the single
  opponent. Matching spell damage is halved after save damage adjustments;
  repeated resistance IDs are rejected, and both older encounter saves and
  damage events default the new fields. Save schema 11 and bundled content
  versions remain unchanged. Typed spell and movement-trigger damage aimed at
  the player now uses a matching feature or active-condition resistance. Rules
  pair a named condition with a damage type; resistance applies while the
  combat condition has remaining duration. Untyped opponent basic attacks
  continue through the normal damage path when no type is authored; typed
  resistance cannot match them.
  Omnifracto removes tagged defensive effects from a chosen 90-foot target
  in both W&W packs. Protego and Protego Maxima are modeled; area wards and
  temporary-hit-point defenses still lack target-condition models. Point Me
  now uses a typed targetless effect to point the caster's wand north; the
  optional Survival advantage remains a DM ruling. Prior Incantato reads
  replay-checked wand cast history, reveals the three most recent non-detection
  spells over at most three consecutive uses, and rejects a fourth use. Reparifarge
  ends modeled opponent spell conditions from Transfiguration only, with source-
  level checks and upcasting. Tarantallegra now applies its ranged hit, attack
  modifiers, and Dexterity-save disadvantage to one opponent. The opponent
  spends its action attempting the Wisdom save and gives up its attack; saves
  do not also occur for free at turn end. With encounter movement configured,
  it also spends its movement dancing in place; the event log records the cost
  without changing separation.
  Both W&W packs now also support Stupefy's level-4 beast target and
  source durations: 10 minutes at slot 4, one hour at slot 5, and eight
  hours at slot 6+. Duration overrides refresh the prior upcast condition;
  beings retain the source's level-3 and level-4 durations. Diffindo's typed
  slot-based target limit grows from Medium at slot 1 to Gargantuan at slot 4.
  Multiple creatures and object targets remain unsupported; Diffindo also
  removes the modeled `ww.condition.incarcerous` marker. The full binding
  effect remains unmodeled. Incarcerous is now a level-2 Transfiguration spell
  available to all three Casting Styles at level-up. Its failed Strength save
  applies the restrained condition for 24 hours; the duel models stopped
  movement, Advantage on attacks against the target, and Disadvantage on its
  attacks and Dexterity saves. Diffindo removes that condition. Ritual casting,
  anchoring against external movement, and noncombat targets remain unsupported.
  Save schema 11 remains current. The spellbook preview shows Diffindo's slot-specific target
  size, and its integration test rejects an oversized target without spending
  a slot before accepting the appropriate upcast. All 803 workspace tests
  pass (154 content, 325 core, 2 character-math, 5 creation-flow, and 317 TUI).
  Manual Locomotor Wibbly cast, stand/crawl, range-sensitive attack, and
  save/resume checks; Locomotor Mortis, Omnifracto, Prior Incantato,
  Reparifarge, Slugulus Eructo, Tarantallegra, Incarcerous, and Diffindo
  counterspell TUI/save-resume checks remain pending. Stupefy slot-2 beast rejection,
  slot-4 cast, and save/resume passed an isolated 80x24 run; being tiers and
  beast slots 3/5/6 remain open. Point Me's
  isolated TUI/save-resume check is complete.
  Phase 6 remains active for individual class and school feature mechanics,
  remaining Metamagic transformations, condition rules,
  multiclass progression, and broader spell support. Resistant Spell now
  raises condition source levels for Finite Incantatem without changing normal
  cast effects. Reparifors applies an inferred equal-or-higher source-level cure
  threshold. Incendio now resolves its initial 90-foot Dexterity save, 3d6 fire
  damage, half damage on a success, and 2d6 per slot level above 2nd in both
  W&W catalogs. The one-creature initial save is modeled at a selected location;
  concentration, free-ground placement, additional creatures, repeat damage,
  ignition, and continued burning remain open. Depulso now uses its +8 Strength
  contest against the opponent's authored Strength (Athletics) check, with
  Advantage against Medium-or-smaller targets. A win pushes the opponent or
  drops a selected carried object; worn gear and targets outside the one-
  opponent duel remain unsupported. Orbis now checks that the visible opponent
  occupies a ground space
  within 60 feet and is Large or smaller, resolves the initial Dexterity save
  for 3d6 bludgeoning plus 1d6 per slot above 2nd, and applies restrained
  attack modifiers and Disadvantage on Dexterity saves for ten rounds.
  Duel concentration now handles replacement, damage, and incapacitation.
  The duel also supports the repeat crush, Strength escape check, and
  voluntary release. The supported one-opponent duel now has authored exact-
  distance movement and condition-based speed limits; other creatures, terrain,
  and reactions remain open. Optional size
  and ground facts default to
  unknown for older content, so save schema 11 stays current.
   Spell Deflection now uses the hostile spell target/save pipeline described
   below; manual TUI verification remains open. Digitus Wibbly now uses a
   ranged spell attack and a
  Dexterity save at the start of each target turn; a failed save imposes
  disadvantage on the duel opponent's attack, while a successful save ends the
  effect before its attack. Its typed timing defaults to end-of-turn for older
  content, conditions, and events, keeping save schema 11 current.
  Exhilaro now grants the supported ten-minute fear-save ward through a typed
  frightened condition tag; ritual casting and its delayed concentration
  effect remain open. Unshakable Nerves grants the player Advantage on saves
  whose failure branch applies a frightened-tagged condition. The current duel
  does not yet model hostile incoming save effects against the player.
  Locomotor Mortis resolves its initial 90-foot Wisdom save and, on failure,
  halves speed and imposes Disadvantage on Dexterity saves for ten duel rounds.
  After the cursed opponent moves, core resolves its Dexterity save without
  the curse's own Disadvantage; failure applies Prone and 2d4 bludgeoning
  damage through typed resistance. Manual TUI/save-resume verification remains
  open.
  Extended Spell now
  doubles supported timed condition effects from one minute or longer, up to
  24 hours. Ruleset-configured XP thresholds and named awards
  now work through replay-checked core events; the Academy brass-seal route
  demonstrates a 300 XP level-2 reward. W&W and standalone SRD profiles use
  the common 5e level thresholds; the supplied W&W PDF does not define a
  separate XP table. All three W&W Casting Styles
  gain Flexible Casting at level 2. Generic
  per-level feature-choice grants now stage through Review and apply through
  replay-checked core commands. W&W school-feature choices now cover levels 6,
  10, 14, and 18 in both catalogs; the level-3 Intellect Diverse Studies
  grants now stage both selected-school features and their conditional skill
  choices. Willpower's level-20 Signature Spell selection now stages two
  already-known third-level spells, with replay-checked free level-3 casts and
  short/long-rest recovery. Academy demo now loads the Mending Tonic sample
  recipe; W&W still has no invented potion recipe. Typed target-based spell
  effects now apply to effect-bearing spells in exploration and one-opponent
  duels. Confringo resolves a duel-local area at a modeled combatant or at a
  selected empty 5-foot point between the player and the single opponent. Each
  affected combatant saves against one shared damage roll, and replay checks
  the selected center. Spellbook `o` cycles between actor-centered casting and
  empty 5-foot points; legacy cast events default to no point, preserving save
  schema 11. Further creatures and object ignition remain open.
  Expulso uses the same area resolver with a shared thunder-damage roll and a
  replay-checked 10-foot push for a failed-save non-center combatant; the TUI
  can center it on an empty point between the combatants. More actors,
  unsecured objects, and the audible boom remain open. Episkey, Stupefy,
  Rennervate, and Reparifors have source-backed
  effects in both packs. Ferula restores twice the casting ability modifier
  to a visible target within 30 feet when it has at most half its maximum HP.
  Ferula bandaging adds the typed Medicine stabilization benefit in duels:
  Wisdom (Medicine) DC 10 with Advantage, restoring 1 HP on success. Outside
  a duel the heal still resolves, while a replay-checked application records
  that its duel-round timer cannot be tracked without an active duel. Save
  schema remains 11. Academy `.118` to `.119`, embedded W&W `.126` to `.127`,
  and standalone W&W `.120` to `.121` compatibility are covered.
  Technique's level-20 Sorcerous Restoration returns four Sorcery Points on a
  short rest, capped at maximum; long rests still restore the full resource.
  Heightened Spell now gives the selected target disadvantage on its first save
  against the spell. For modeled area casts, the selected center is the
  heightened target and the other area targets keep normal saves.
  Quickened Spell now changes a one-action spell to a bonus action for 2
  Sorcery Points. Replay checks the cast and turn state, and a following action
  spell must be a cantrip unless the active Charms Lightning-Fast Wand feature
  grants its source-backed exception. That feature also grants Quickened Spell
  without using a learned Metamagic choice. Both W&W catalogs configure the
  typed feature effects; Academy is 0.1.47 / embedded W&W .55 and standalone
  W&W is .49.
  Bombarda now uses one 60-foot ranged spell attack for 1d10 bludgeoning, with
  one additional die at character levels 5, 11, and 17.
  Furnunculus now makes one 60-foot ranged spell attack for 1d4 psychic damage
  and imposes Disadvantage on the opponent's next attack; its damage scales at
  character levels 5, 11, and 17. Both effects use the same rules in the
  standalone and Academy W&W catalogs. The one-round condition maps to the
  opponent's response in the supported one-opponent duel. Brackium Emendo now
  heals for 5d10 plus the casting ability modifier, adding 1d10 per slot above
  4th, in both packs and all three Casting Style spell grants. Touch maps to
  five feet; the source's exhaustion level remains unsupported.
  Devicto now makes one ranged spell attack for 1d6 force damage, scaling at
  levels 5, 11, and 17, in both packs. Reaction prevention remains unsupported
  because the current duel has no reaction action system.
  Densaugeo now makes one 60-foot ranged spell attack for 2d8 psychic damage,
  applies Disadvantage to the opponent's next attack, and adds 1d8 per slot
  level above first in both packs. The one-round condition maps to the duel
  opponent's response; embedded W&W .34 saves upgrade to .35.
  Diffindo now makes a visible creature within 30 feet roll a Dexterity save;
  failure deals 4d4 slashing damage, success deals half. Both W&W catalogs use
  the same typed save effect. Player saves use configured derived modifiers;
  campaign-authored opponents must define the relevant save modifier or the
  cast rejects before spending a slot or advancing RNG. Academy 0.1.34 / embedded
  W&W 1.4-storyforge.36; standalone W&W 1.4-storyforge.31. The exact .35-to-.36
  save upgrade backfills the Academy Rain Wraith's Dexterity +2.
  Rictusempra now makes one ranged spell attack against an opponent within
  60 feet; a hit incapacitates it through the duel opponent's next response.
  A later authored-movement slice now supports the PDF's half-speed clause
  during the opponent response. Both W&W catalogs encode the restriction.
  Academy
  0.1.35 / embedded W&W 1.4-storyforge.37; standalone W&W 1.4-storyforge.32.
  The exact Academy .36-to-.37 upgrade preserves state; schema 10 is unchanged.
  Flipendo now makes a Strength save against the caster's spell DC at 60 feet;
  failure deals 1d10 bludgeoning and success halves it. Its push is implemented
  through duel separation; prone remains open until position and standing
  actions exist. Both W&W catalogs disclose the remaining limit. Academy 0.1.36 / embedded W&W 1.4-storyforge.38;
  standalone W&W 1.4-storyforge.33. The exact .37-to-.38 migration adds the
  campaign-authored Rain Wraith Strength +1 while preserving Dexterity +2;
  schema 10 is unchanged.
  Deprimo now makes a visible creature within 120 feet roll a Strength save
  against the caster's spell DC. It deals 5d8 bludgeoning on a failure, half on
  a success, and adds 1d8 per slot above 3rd in both W&W catalogs. Upcast dice
  join the branch's base damage roll so save halving and replay use one total.
  Ritual casting, prone, and flat-surface collapse remain unsupported and are
  disclosed. Academy
  0.1.37 / embedded W&W 1.4-storyforge.39; standalone W&W 1.4-storyforge.34.
  The exact .38-to-.39 save upgrade preserves the schema-10 state.
  Conjunctivia now uses a 90-foot ranged spell attack for 4d8 necrotic damage,
  blinds the target for up to 10 rounds, and permits a Constitution save at the
  end of each target turn against the captured caster DC. A magically resistant
  opponent is vulnerable to all of this spell's damage; slot levels 4-9 add one
  d8 each. Both W&W catalogs and the spellbook preview disclose these rules.
  Academy is 0.1.38 / embedded W&W 1.4-storyforge.40; standalone W&W is
  1.4-storyforge.35. The exact .39-to-.40 save upgrade preserves state. New
  serialized fields default for old content and event payloads, so no save
  schema bump is needed; schema 11 remains current after Phase 7 integration.
  Sagittario now makes a 150-foot ranged spell attack for 1d8 piercing damage
  plus the casting ability modifier. Each slot above 1st adds a separately
  rolled arrow attack, all against the selected opponent in the current duel.
  Both W&W catalogs use typed damage and attack-upcast metadata; spellbook
  preview and save/resume cover the upcast flow. The exact Academy .40-to-.41
  upgrade preserves state, standalone W&W .35-to-.36 is compatible, and the
  defaulted fields keep schema 11 current. Academy is 0.1.39 / embedded W&W
  1.4-storyforge.41; standalone W&W is 1.4-storyforge.36.
  Petrificus Totalus now makes one 60-foot ranged spell attack. On a hit it
  applies prone and paralysis for up to 10 rounds; paralysis prevents the
  opponent's duel response and forces Strength and Dexterity saves to fail.
  Beast targets become valid at slot level 3. Both W&W catalogs use typed
  target and condition rules, replay checks the forced-save outcome, and the
  spellbook keeps a low-slot attempt aimed at the beast while the core rejects
  it without spending resources. Duration/concentration break handling and
  melee critical-hit effects remain open. Academy 0.1.40 / embedded W&W
  1.4-storyforge.42; standalone W&W 1.4-storyforge.37. The exact Academy
  .41-to-.42 migration and standalone .36-to-.37 compatibility are covered;
  defaulted fields keep save schema 11 current.
  Reparifors now also lets the caster choose one active Blinded, Deafened,
  Paralyzed, or Poisoned condition on the selected target to end. The spellbook
  cycles only conditions actually affecting that target; leaving the choice
  empty still permits its healing effect. The selected condition is recorded
  in the targeted cast event and replay-checked. Disease state and full
  Deafened/Poisoned rules remain open. All three Academy character-creation
  spell summaries now describe the optional cure and disclose that disease
  cures are unsupported. Academy is 0.1.43 / embedded W&W 1.4-storyforge.45;
  standalone W&W remains 1.4-storyforge.39. Exact .44-to-.45 Academy migration
  is covered; defaulted event data keeps save schema 11 current.
  Flipendo now adds its PDF knockback in both W&W catalogs: a failed save
  pushes the opponent 5 feet per spellcasting modifier, while a successful save
  pushes 5 feet. Nonpositive modifiers push 0 feet. Replay checks the distance
  snapshot and updates the existing duel separation, so save schema 11 remains
  unchanged. Prone remains open until standing actions exist. Academy is 0.1.42
  / embedded W&W 1.4-storyforge.44; standalone W&W is 1.4-storyforge.39. Exact
  .43-to-.44 Academy and .38-to-.39 standalone migrations are covered.
  Ferula bandaging and Medicine stabilization are implemented for the duel
  timeline. Its finite bandage condition now also persists and expires by world
  time outside a duel. The Natural Remedies
  feature also promises the Star Grass Salve recipe. The
  supplied PDF defines its 2d4+2 healing (page 47), but the recipe appendix
  (pages 91–92) does not give ingredients, a check, or a brew time. Keep this
  feature's recipe unlock open until a campaign authors those missing inputs;
  do not infer them from the salve's healing effect or unrelated recipes.
  Unconscious condition skips the opponent's duel response and grants Advantage
  to attacks against it. Natural-20 spell attacks double only on-hit damage
  dice. Broader condition, spell, and targeting systems remain
  open. Stack add/remove, unique-item
  acquisition/removal, and basic equip/unequip use root events and loaded
  inventory rules. Checkpoint 5 validates item profiles and enforces typed
  character requirements during commands and event replay. Item definitions
  carry namespaced tags; attunement limits and item requirements are optional
  pack rules and persist with equipment. Equipped formulas recalculate the
  character sheet and feed engine checks, combat, and rest recovery. Optional
  tag-based equipment incompatibilities are validated and enforced during equip
  commands and event replay. Root purchases use revision-bound quotes and
  atomically update saved money, shop stock, and inventory. Root shop sales use
  revision-bound quotes and atomically remove eligible inventory, credit money,
  and return stock. Loot tables use validated weighted entries and seeded
  selection; root claims now grant typed rewards atomically, record created
  unique instances, persist one-time claim IDs, and replay-check the selected
  entry and inventory/balance snapshots. Optional `loot.ron` campaign content is
  fingerprinted and validates table, scene, item, and reward-kind references.
  Root `MagicCommand` calls now use serializable `GameEvent::Magic` batches;
  the engine resolves class-specific magic profiles and spell grants from the
  ruleset, with an explicit `MagicRules` fallback, and regenerates events during
  replay. Spell preparation is part of a long rest at a rest-safe location.
  Root exploration casts apply typed `SceneFlag` effects and replay
  them with the spellcasting update. Targeted casts record damage, healing,
  condition changes, resource restoration, and mixed story-flag effects in one
  replay-checked event batch; the supported combat context is the existing
  player-versus-one-opponent duel. Conditions are visible and expire by round.
  Unconscious skips the opponent response and grants Advantage to attacks
  against it; Furnunculus imposes Disadvantage on its next attack. Other W&W spells
  still need source-backed effects. The `p` spellbook lists
  catalog-backed known spells with level, school, and description. `z` stages a
  target and cast mode; a ready Signature Spell defaults to its free cast, and
  arrows cycle between the free cast and available slots. Enter confirms, Tab
  switches targets in a duel, and Esc cancels. Prepared-spell profiles expose preparation
  through root magic commands; W&W uses known-spell policy and has no prepare
  step. Root `GameCommand::LevelUp` now opens a temporary learning context
  for one atomic level-up, uses adjacent configured class progression rows to
  require exact cantrip/spell gains and cap replacements, recalculates slots,
  and records a replay-checked event. Sorcery Point maxima now read the active
  class progression row, and level-up preserves spent points when the maximum
  grows. Long rests restore configured long-rest resources and spell slots;
  the event stores recovery snapshots. Ordinary magic commands still cannot
  learn or replace spells outside level-up, and multiclass progression is
  rejected. The interactive spell-progression screen selects profile-defined
  Metamagic options on the levels that grant them. Core cast commands now
  validate learned options, declared pairings, and typed Sorcery Point costs,
  and consume points through replay-checked direct and targeted casts. The
  spellbook `g` chooser stages up to two learned options for a pending cast,
  previews their Sorcery Point cost, and passes them through the existing core
  command only on final cast confirmation. Willpower's page-11 Fierce Spell is
  also profile-backed and stages a one- or two-level increase with `h`; replay
  validates its Sorcery Point cost and upcast effects. Spell transformations
  and individual class/school feature mechanics, XP
  advancement, broader save effects, resistances, and area targeting. A
  single-target saving throw with save-for-half is implemented for Diffindo.
  Optional `shops.ron`
  and `recipes.ron` catalogs now load, affect content fingerprints, validate
  their world/item/inventory references, and build core shop/crafting rules.
  New-game `GameState` now seeds persistent shop stock from `shops.ron`; resumed
  saves preserve their stored stock. Scene `LearnRecipe` effects persist
  campaign-defined recipe IDs in `GameState.known_recipes`; repeated grants do
  nothing, and campaign validation rejects missing recipe IDs. Recipe rules
  now power root `CraftRecipe` commands. The engine requires a known recipe,
  checks location, tool, character, and ingredient availability before rolling,
  derives the configured ability or skill modifier, records the d20 and result
  tier, consumes ingredients and creates the result atomically, then advances
  the world clock and schedule hooks by the recipe duration. Replay regenerates
  and compares the complete craft and clock event batch. Recipe references to
  skills, skill abilities, locations, and unique tools are validated. Academy
  demo now loads the Guide 13 Mending Tonic sample, while W&W has no invented
  potion recipe. The `b` Crafting screen now lists known recipes and previews
  requirements, check modifier/DC, ingredients,
  projected finish time, and due schedule hooks. Enter confirms an available
  craft; blocked recipes cannot be submitted. Academy demo includes Mending
  Tonic after its arrival-scene recipe choice; W&W has no authored recipe. The
  `I` inventory screen
  separates grouped character-creation grants from runtime inventory, shows
  item and ownership details, and routes eligible runtime equipment actions
  through root commands. The lowercase `i` sidebar also reads live inventory.
  Academy and W&W creation gear stays view-only when no runtime item profile
  exists. The `S` shop screen lists buy and eligible sell offers at the current
  world location; `Tab` changes modes, arrows change selection and quantity,
  and `Enter` dispatches the root quote command. The engine and replay both
  reject commerce away from the configured shop location or during travel.
  The Academy apothecary sells the Brewing Kit and ingredients, buys finished
  Mending Tonic, and stocks a Ward Pin that adds 1 Armor Class when equipped.
  The `p` spellbook lists catalog-backed known
  spells, stages effect-bearing casts, and offers preparation only for prepared
   profiles; W&W uses known-spell policy, with typed effects implemented for
   Episkey, Stupefy, Rennervate, and Reparifors. Most catalog spells still have
   no typed effects. Inventory,
  equipment, currency, shop stock, loot claims, and recipe knowledge are stored
  in `GameState`; save schema 10 migrates schema-2 through schema-9 saves while
  preserving matching content fingerprints. Schema 10 defaults duel conditions
  when reading schema-9 combat saves.
- [x] Add item stacks and unique instances with deterministic IDs, protected
  quest items, capacity limits, equipment slots, and atomic rejection tests.
- [x] Add save-envelope compatibility and wire inventory into the game
  aggregate. Schema 10 migrates schema-2 through schema-9 saves with legacy
  defaults, including an empty condition list for schema-9 duels, and preserves
  matching content fingerprints.
- [x] Add non-negative integer currency, ordered basis-point price changes,
  revision-bound purchase quotes, and atomic stock/balance purchase handling.
- [x] Wire basic equip/unequip commands through root item events with owned
  unique-instance and content-defined slot checks.
- [x] Add unique-item acquisition/removal commands through root events, with
  deterministic instance IDs and capacity, quest-item, equipped-item, and
  stale-event checks.
- [x] Add content-driven minimum-level, option, and feature requirements for
  equipment; validate referenced rules and recheck eligibility during event
  application.
- [x] Add declarative item formula modifiers and recalculate derived values
  from equipped instances when rendering the ruleset-configured character
  sheet; do not persist derived bonuses.
- [x] Add namespaced item tags and optional pack-configured attunement limits,
  attunement requirements, commands, event replay checks, and schema-5 save
  migration. Wands & Wizards keeps attunement unset because the source does not
  define a limit or process.
- [x] Apply equipped formula modifiers to ruleset character checks, spell
  attacks, defense, rest recovery, and the dynamic character sheet.
- [x] Define and validate tag-aware equipment compatibility rules. Items can
  reject tags on other equipped items; checks are symmetric and ignore the item
  replaced in the same slot. Validation rejects references with no equippable
  item tag. Wands & Wizards leaves this optional rule unset.
- [x] Add core profile-configured spell learning and level-up replacement,
  known/prepared policies, slot progression, cantrip scaling, upcasting, and
  typed spell-effect plans.
- [x] Route typed magic commands through root `GameCommand`/`GameEvent`
  handling. The engine resolves class-specific profiles and source spell grants
  from the ruleset, with explicit `MagicRules` as a fallback; replay regenerates
  successful event batches and rejects stale or altered slot/preparation
  snapshots without mutation. A prepared profile can change its list by
  confirming a long rest. The recalculated-slot event level has a serde default.
- [x] Add typed class magic profiles with validated class, spell, grant-source,
  and slot-progression references. W&W uses known spells, two first-level slots
  at level 1, and only the spell definitions currently present in each pack.
- [x] Apply typed `SceneFlag` effects from root exploration casts through the
  replay-checked magic event. Reject unsupported target effects, active combat,
  and story-flag overflow without spending a slot.
- [x] Open spell learning only inside an atomic root level-up command. Require
  known cantrip/spell totals to match the prior class progression row, accept
  exactly the gains in the next row, cap spell exchanges to that
  row, recalculate slots while preserving spent uses, and reject multiclass
  progression until class-level casting can be combined accurately. Ordinary
  `MagicCommand::LearnSpell` and `ReplaceSpell` remain closed. Replay recomputes
  and compares the level-up event before applying it. Save schema 8 introduced
  the event; schema 9 added long-rest recovery snapshots and migrated schemas
  2–8. Schema 10 adds duel-condition state and migrates schema 9 with an empty
  condition list. Older HP-only rest events deserialize with empty snapshots.
- [x] Drive class Sorcery Point maxima from typed magic progression formulas.
  Level-up preserves spent points while increasing a maximum; a long rest
  restores configured long-rest resources and spell slots through the saved
  `Rested` event. Metamagic choices are now selected through a class-profile
  category during level-up. Core direct and targeted cast commands validate
  learned-option ownership and compatible pairs, calculate typed costs, and
  spend Sorcery Points through replay-checked events.
- [x] Configure Flexible Casting through each W&W class magic profile. At
  level 2, the spellbook's `f` action stages a slot creation or conversion;
  core checks Sorcery Points, slot level, the point maximum, and the duel bonus
  action, then records replay-checked resource and slot snapshots. Created
  slots are temporary, are cast before permanent slots, and expire on long
  rest. Defaulted character, rest-event, and combat fields keep save schema 10
  compatible.
- [x] Build the ruleset-driven spellbook screen. List catalog-backed known
  spells with their level, school, and description. Prepared casters open the
  long-rest screen with `r`. Known-spell profiles such as W&W cast from their
  known lists. Core owns cast legality, rest safety, and preparation capacity.
  `z` stages a cast with
  a target/mode preview; a ready Signature Spell defaults to its free cast, and
  arrows cycle to an available slot. Enter confirms and Esc cancels.
- [x] Apply typed target-based spell effects to exploration and combat state.
  Exploration casts continue to support `SceneFlag`; targeted casts atomically
  apply damage, healing, named condition changes with round durations, resource
  restoration, and story flags to player targets or the single duel opponent.
  Replay regenerates the cast, dice, effect snapshots, and any following enemy
  turn before mutating state. Spell slots and seeded RNG remain unchanged on
  rejection. The spellbook shows target, cast mode, and effect previews before the
  player confirms. Most bundled W&W spell effects remain un-authored. Save schema 10
  defaults conditions in schema-9 duel saves.
  The Unconscious condition has the currently implemented opponent-turn skip
  and attack-Advantage behavior. Diffindo uses a typed single-target saving
  throw with a successful-save half-damage branch. Other save-effect variants,
  general resistance, free-space area centers, and more than two represented
  combatants remain unsupported.
- [x] Persist currency and shop stock, and wire revision-bound purchases
  through the root item command/event path. Replay rechecks the quote and
  previous money, shop, and inventory snapshots before applying the purchase.
- [x] Add revision-bound root shop selling for eligible stacks and unique
  instances. Buyback is opt-in per product and defaults off; reject quest,
  equipped, and attuned items; verify sale events against current inventory,
  equipment, balance, and shop snapshots; apply inventory, money, and stock
  changes atomically.
- [x] Add a deterministic core weighted-loot table with positive, unique
  entries, checked total weights, unbiased seeded selection, and recorded RNG
  consumption.
- [x] Wire one-time loot claims through root commands and serializable events.
  Stack, unique, currency, and required quest rewards apply atomically; replay
  reselects from the saved random stream and checks the event's exact reward and
  previous/current inventory and balance snapshots. Claimed container IDs
  persist in `GameState`; schema 6 defaults the field for older saves.
- [x] Load optional campaign-authored loot tables and scene containers from
  `loot.ron`, include the source in content fingerprints, and validate table
  structure, duplicate IDs, scenes, item definitions, inventory profiles, and
  stack-versus-unique reward kinds. No Wands & Wizards loot values are invented.
- [x] Add core crafting recipes, ingredient checks, result tiers, atomic event
  application, and deterministic unique-result tests.
- [x] Add optional typed inventory profiles to ruleset items and reject
  zero-capacity or zero-stack-limit profiles during ruleset validation.
- [x] Wire stack additions and removals through root `GameCommand` and
  `GameEvent` using the loaded rules, with stale-event and rejection safety.
- [x] Wire unique-item additions and removals through root commands/events
  using loaded inventory rules, deterministic IDs, and stale-event protection.
- [x] Load optional `shops.ron` and `recipes.ron` catalogs, include present
  files in campaign fingerprints, validate shop/recipe references and core
  constraints, and build the existing core shop/crafting rules. No unsupported
  Academy or Wands & Wizards prices or recipes are authored.
- [x] Initialize new-game `GameState.shops` from optional `shops.ron` records;
  resumed saves retain their persisted stock. No save schema change is needed.
- [x] Persist recipe knowledge granted by scene effects; validate recipe IDs,
  ignore duplicate grants, and migrate existing saves to schema 7.
- [x] Connect loaded `CraftingRules` to root `CraftRecipe` commands. Resolve
  content-defined checks and time costs, require learned recipes and configured
  location/tool/character context, apply ingredient and result changes
  atomically, advance the world clock, and regenerate events during replay.
- [x] Add a read-only known-recipe preview and Enter confirmation screen.
  Show check details, ingredient quantities, projected clock time, and due
  schedule hooks; only dispatch the root command when the preview is available.
- [x] Add a full inventory screen and live compact sidebar. Keep starting
  character-creation grants distinct from runtime inventory; show item details
  and route only profile-backed runtime equipment actions through root
  commands. Do not invent W&W runtime item profiles.
- [x] Add the shop screen with buy/sell modes, quantity and quote display,
  root command dispatch, and current-location enforcement in command handling
  and replay.
- [x] Complete the Academy shop and crafting route. The campaign defines its
  opening purse and runtime carrying capacity. The Lantern Row Apothecary
  sells ingredients and equipment and buys crafted tonics. A return route
  leads back to the Academy grounds. The supported Academy 0.1.19 upgrade
  installs new stock and raises capacity while preserving saved items.

- [x] Add a transient level-up screen for configured single-class spell
  progression. It collects exact cantrip and leveled-spell gains, supports
  bounded optional replacements, and dispatches `GameCommand::LevelUp` only
  from Review. It uses class grants and the next row's slot limit, persists
  only after core accepts the command, and explains unsupported progression.
- [x] Add typed Metamagic point-cost and compatibility rules to selectable
  options. W&W packs encode fixed costs and Twinned Spell's base-level cost with
  a one-point cantrip minimum; Empowered Spell declares its allowed pairings.
  Ruleset validation rejects missing/zero costs and duplicate, self, or
  non-Metamagic compatibility references. This adds no save field.
- [x] Enforce cast-time Metamagic ownership, declared pair compatibility, and
  Sorcery Point costs in core commands. Fixed costs and Twinned Spell's base
  spell-level/minimum-one cost resolve from the active class profile; points
  are consumed atomically for direct and targeted casts and rechecked during
  replay. Existing cast commands remain compatible; new variants carry options
  and defaulted resolution fields preserve older events. The spellbook `g`
  chooser exposes learned options for a staged cast. Extended Spell now uses a
  typed condition-duration transformation configured in both W&W catalogs;
  other transformations remain open.
- [x] Implement the W&W PDF's Extended Spell duration rule for typed timed
  conditions. A pack-configured threshold and cap convert one minute to 10
  combat rounds and 24 hours to 14,400 rounds. Apply it after slot/Fierce
  upcasting, recurse through ranged-attack on-hit effects, reject casts without
  eligible durations before spending resources, and verify replay rejects an
  altered result. Other timed spell effects are not represented yet.
- [x] Implement Heightened Spell from W&W PDF page 11 as a typed Metamagic
  transformation. Only spells with a saving throw accept it; the selected
  target has Disadvantage on its first save, including the selected center of
  an area spell. Other area targets and later saves remain normal. Cast
  snapshots record the roll mode, and deterministic event replay rejects a
  forged mode. Defaulted cast and roll fields keep save schema 11 readable;
  Academy W&W advances `.51` to `.52`, and standalone W&W advances `.45` to
  `.46`.
- [x] Implement Quickened Spell from W&W PDF page 11 as a typed Metamagic
  transformation. It costs 2 Sorcery Points and changes a spell with a one-
  action casting time to a bonus action for that cast. Core rejects spells
  with another casting time before spending resources; combat records the used
  bonus action and restricts the next action spell to a cantrip. The Charms
  Lightning-Fast Wand feature from PDF page 16 now grants Quickened Spell
  without a learned-option pick and allows a leveled action spell afterward.
  Both outcomes are typed feature effects, derived from the active feature, and
  checked during cast resolution and replay. Defaulted cast fields keep save
  schema 11 current. Academy `.53` to `.54` accepts the exact previous
  fingerprints `2554b2b82e669bca4bbf05fb932133e42933c8d0985c6639febab5d2c7bc0f05`
  / `22c27e0911d2f76d8551dc58e233c3135442da93f48c9d0f148de98e745dbc95`;
  standalone W&W advances `.47` to `.48`.
- [x] Implement Willpower's W&W PDF page 11 Fierce Spell feature as a separate
  cast adjustment, not a learned Metamagic option. At class level 3, `h` stages
  a one- or two-level increase at 2 Sorcery Points per level. Core applies
  upcast effects at the increased effective level while spending only the
  selected slot or Signature Spell use; it rejects cantrips, locked classes,
  increases beyond the configured limit, and results above the highest
  available slot level. Direct and targeted casts record the adjustment,
  spend points atomically, and replay the same event. Older cast resolutions
  default to no Fierce Spell increase; save schema 10 remains unchanged.
- [x] Apply class hit points during level-up. W&W uses a full hit die at
  level one. At later levels, choose the fixed gain or roll on Review.
  Core adds Constitution per level, with a minimum gain of one. Replay
  regenerates a rolled gain from the seeded stream. The character keeps
  existing damage when the maximum grows, and saves store only rolled
  faces. Earlier levels with no recorded face use the fixed gain.
- [x] Add ruleset-configured XP thresholds and named awards. Enforce the next
  level threshold in core and the TUI, grant scene awards through replay-checked
  events, prevent repeat claims, and expose XP on ruleset-configured character
  sheets. Academy's brass-seal choice grants 300 XP. Preserve supported Academy
  and SRD save upgrades without changing schema 10. The W&W PDF has no
  separate XP table, so W&W uses the common 5e threshold curve as an explicit
  implementation inference.
- [x] Match the W&W exchange rule on PDF pages 11, 13, and 15. The two
  optional level-up exchanges can include known cantrips as well as leveled
  spells. A cantrip exchanges for another cantrip. A leveled spell exchanges
  for a leveled spell at or below the next class level's highest slot. Both
  use the same limit and apply together on Review.
- [x] Add a generic per-level feature-choice grant to progression data and the
  level-up flow. Core validates category, count, availability, uniqueness, and
  option prerequisites, applies option effects atomically, and regenerates the
  result during replay. The TUI stages choices until Review. The new event field
  defaults empty for older saves, so the schema stays at 10.
- [x] Add source-backed W&W School of Magic feature choices at levels 6, 10,
  14, and 18. Both W&W catalogs define 49 school-filtered options, including
  prior-feature prerequisites where the source requires them. All three
  casting styles receive the appropriate level's category through progression.
  These choices are recorded and replay-validated; their individual mechanics
  remain open.
- [x] Add Intellect's level-3 Diverse Studies grant to both W&W catalogs. The
  level-up flow auto-stages the two level-one features from the selected School;
  Jinxes and Healing also expose their required Auror Training or Natural
  Remedies proficiency choices. Conditional grants are checked against the
  earlier feature in the same level-up and replay validates the full selection
  order. This adds no save field or schema migration.
- [x] Add level-20 Willpower Signature Spell selection. The level-20 grant
  requires two already-known third-level spells; core and the TUI reject
  unknown or wrong-level choices, content validation checks both W&W catalogs,
  and the candidate list includes School-only spells only when already known.
  Both catalogs contain the 22 third-level spells indexed on PDF page 65;
  only the 18 unstarred general spells are class-granted. The following task
  implements free casting and short/long-rest recharge for selected spells.
  Core also caps level-up gains and replacements at the next class row's
  highest available slot level.
- [x] Implement the Willpower Signature Spells feature from the W&W PDF page
  11: each selected, already-known third-level spell can be cast once at level
  3 without a slot, with that spell's use restored by a short or long rest.
  The grant stays ruleset-configured, each use is persisted in the existing
  character resource map, prior W&W patch saves backfill missing uses as ready
  while preserving already-spent uses, and replay rejects repeated casts. The
  spellbook defaults to the free use and lets players switch to a normal slot.
  Short rest advances one hour, fires schedule hooks, and restores configured
  short-rest resources without recovering HP or spell slots. Save schema 10
  remains unchanged.
- [x] Implement Technique's level-20 Sorcerous Restoration from the W&W PDF
  page 15: a short rest restores 4 expended Sorcery Points, capped at the
  resource maximum. Ruleset metadata gates the amount on Technique level 20;
  long rest continues to restore the full configured resource. Both W&W
  catalogs validate the rule. This adds only defaulted ruleset metadata, so
  save schema 10 is unchanged; exact Academy .29-to-.30 and patch-save upgrades
  preserve existing saves.

- [x] Load the Guide 13 Mending Tonic as Academy-demo-only recipe content. It
  consumes one Common Herb and one Clean Water, requires a unique Brewing Kit,
  and takes 30 minutes. A Wisdom-based Potion-making check uses DC 11 and a
  five-point exceptional margin. Failure creates one flawed tonic, success one
  standard tonic, and exceptional success two exceptional-quality output
  instances. The recipe is learnable from the arrival scene and validates
  through the campaign loader.
- [x] Drink one Mending Tonic dose from inventory. A Flawed dose heals 1d4
  and adds Nauseous until the next scene entry. Standard and Exceptional
  doses each heal 1d6 + 1. At full HP the dose stays in inventory. Core
  records the healing roll, rechecks the full duel response during replay,
  and defaults scene status to empty for older saves. Nauseous is visible
  on the sheet and has no defined modifier.
- [x] Implement Episkey from W&W PDF page 73 in both catalogs. It heals one
  visible creature within 10 feet for 2d4 plus the caster's ability modifier,
  with another d4 for each cast level above first. It excludes undead and
  constructs and uses the bonus action without ending the player's turn. The
  current duel supports self and opponents with qualifying encounter facts.
  Core checks targets, timing, dice, and slot use during replay. Old duel
  payloads default targeting facts and bonus-action spell state on load.
- [x] Implement the W&W PDF pages 85 and 87 Stupefy/Rennervate loop in both
  catalogs. Stupefy makes a ranged spell attack against an opponent within 60
  feet; only a hit applies Unconscious for 10 minutes, increased to 1 hour at
  slot level 3 and 8 hours at level 4. In the supported one-opponent duel,
  Unconscious skips the opponent response and gives attacks against it
  Advantage. At slot 4+, Stupefy can target a beast: its Unconscious duration
  is 10 minutes at slot 4, one hour at slot 5, and eight hours at slot 6 or
  higher. Typed target-duration overrides replace the earlier upcast duration
  and are checked again during event replay. Beings retain the slot-3 one-hour
  and slot-4 eight-hour progression. Rennervate removes Unconscious from a
  visible living target within 10 feet. Other full condition rules remain
  outside the current duel model. Save schema 11 is unchanged.
- [x] On a natural-20 ranged spell attack, double the on-hit damage dice.
  Critical state is derived from the kept d20 in the recorded attack roll;
  replay rebuilds the same damage effect. Healing and condition effects are not
  doubled. A forged single-die critical damage snapshot is rejected.
- [x] Implement the healing part of Reparifors from its W&W spell entry in both
  catalogs: restore 1d8 hit points, with one additional d8 per slot level above
  first, to a visible target at touch range. Touch maps to five feet because the
  current targeting model uses numeric ranges. Unlike Episkey and Rennervate,
  this spell's source does not exclude undead or constructs. Disease and
  condition curing were unimplemented at this checkpoint; the later subtask
  below adds named-condition cures, while disease state remains unsupported.
- [x] Implement Ferula's supported healing in both W&W catalogs: restore twice
  the casting ability modifier to a visible target within 30 feet only when
  the target has at most half its maximum HP. Older effect payloads default to
  one modifier and no HP threshold, so save schema 10 remains unchanged.
  Bandaging and the advantage/stabilization benefits remain open.
- [x] Implement Bombarda from the W&W PDF page 67 as one ranged attack dealing
  1d10 bludgeoning damage, with one additional damage die at character levels
  5, 11, and 17. Scale the on-hit payload without adding an area effect, and
  configure both W&W catalogs. The defaulted on-hit scaling field preserves
  older spell events; save schema 10 remains unchanged.
- [x] Implement Furnunculus from the W&W PDF page 67 as one ranged spell attack
  against an opponent within 60 feet. A hit deals 1d4 psychic damage and gives
  the target Disadvantage on its next attack roll; damage gains one d4 at
  character levels 5, 11, and 17. The defaulted condition behavior is
  ruleset-configured, and the one-round duration maps to the opponent response
  in the currently supported duel. Save schema 10 remains unchanged.
- [x] Implement Brackium Emendo's supported healing from the W&W PDF page 67 in
  both W&W catalogs and all three Casting Style spell grants: 5d10 plus the
  casting ability modifier, with one additional d10 per slot level above 4th.
  Touch maps to a visible creature within five feet because the target model
  uses numeric ranges. The source's exhaustion level remains explicitly open.
  Academy 0.1.31 / embedded W&W 1.4-storyforge.33; standalone W&W
  1.4-storyforge.28. The exact .32-to-.33 Academy save upgrade preserves prior
  state; schema 10 is unchanged.
- [x] Implement Devicto's supported damage from the W&W PDF page 70 in both
  W&W catalogs: one ranged attack against an opponent within 60 feet for 1d6
  force damage, with one additional d6 at character levels 5, 11, and 17.
  Preventing reactions is unsupported because the current duel has no reaction
  action system. Academy 0.1.32 / embedded W&W 1.4-storyforge.34; standalone
  W&W 1.4-storyforge.29. The exact .33-to-.34 save upgrade preserves prior
  state; schema 10 is unchanged.
- [x] Implement Densaugeo from the W&W PDF page 70 in both W&W catalogs as one
  ranged attack against an opponent within 60 feet. On a hit, apply 2d8
  psychic damage and Disadvantage on the opponent's next attack; add 1d8 for
  each slot level above first. The defaulted typed on-hit upcast and condition
  data keep save schema 10 unchanged. Academy 0.1.33 / embedded W&W
  1.4-storyforge.35; standalone W&W 1.4-storyforge.30. The exact .34-to-.35
  Academy save migration and save/resume pass.
- [x] Implement the W&W PDF page 70 Diffindo creature effect in both W&W
  catalogs: a visible creature within 30 feet makes a Dexterity save against
  the caster's save DC; failure deals 4d4 slashing damage and success halves
  that damage. Core records and replay-checks the d20, target modifier, DC,
  branch effects, and half-damage flag. Opponent save bonuses are campaign data;
  the Academy Rain Wraith uses an explicitly authored Dexterity +2 fixture value
  (not a value from the W&W PDF). Missing opponent modifiers reject without
  consuming slots or RNG. Academy .35-to-.36 migration backfills that modifier;
  standalone W&W advances to .31. Save schema 10 remains unchanged.
- [x] Implement Rictusempra from the W&W PDF page 86 in both W&W catalogs as
  a 60-foot ranged spell attack. A hit applies an incapacitating condition to
  the opponent; in the supported one-opponent duel it skips the opponent's
  next response and expires after that response. The source's speed reduction
  was disclosed as unsupported in that initial patch; the later authored-
  movement slice below now implements it. The
  Academy .36-to-.37 save upgrade and standalone .31-to-.32 compatibility pass;
  schema 10 remains unchanged.
- [x] Implement the W&W PDF page 74 Flipendo creature save and damage in both
  catalogs: a visible creature within 60 feet makes a Strength save, taking
  1d10 bludgeoning on failure or half on success. Opponent Strength bonuses are
  campaign data; the Academy Rain Wraith's +1 is demo-authored, not a PDF stat.
  A failed save pushes the target 5 feet per spellcasting modifier; a success
  pushes it 5 feet. Nonpositive modifiers produce no push. The typed effect
  updates the existing duel distance and replay-checks its before/after values.
  Prone remains open until standing actions are modeled. Academy .43-to-.44 and
  standalone .38-to-.39 migrations preserve saves; schema 11 remains unchanged.
- [x] Implement the W&W PDF page 70 Deprimo creature effect in both W&W packs:
  a visible creature within 120 feet makes a Strength save, taking 5d8
  bludgeoning on failure or half on success. Add 1d8 per slot above 3rd. Save
  upcast damage stays in the selected branch and is combined with its base roll
  before half damage is applied. Ritual casting, prone, and flat-surface
  collapse remain open.
  Academy .38-to-.39 and standalone .33-to-.34 upgrades preserve saves;
  schema 10 is unchanged. Focused content, core, spellbook, and migration tests
  pass.
- [x] Implement Conjunctivia from the W&W PDF page 69 in both W&W packs: one
  ranged spell attack within 90 feet; 4d8 necrotic damage and blinded for up to
  1 minute on a hit; end-of-turn Constitution saves against the caster's DC;
  vulnerability for creatures with magical resistance; and +1d8 per slot above
  3rd. Core records and replay-checks the condition save and damage multiplier.
  Missing target save modifiers reject without spending a slot or RNG. Added
  fields use serde defaults and keep save schema 11. Academy .39-to-.40
  migration and standalone W&W .34-to-.35 compatibility preserve saves.
- [x] Implement Sagittario from the W&W PDF page 86 in both W&W packs: a
  150-foot ranged spell attack for 1d8 piercing damage plus the casting
  ability modifier, with one additional independently rolled attack for each
  slot level above 1st. Current duel targeting sends all arrows at the selected
  opponent; splitting arrows across targets remains open until multi-target
  casting is available. Old effect payloads default the new metadata; schema
  11 remains current. Academy .40-to-.41 save migration and standalone W&W
  .35-to-.36 compatibility are covered.
- [x] Implement Reparifors' optional one-condition cure from PDF page 85 in
  addition to its existing healing. The spellbook lets the caster select one
  currently active Blinded, Deafened, Paralyzed, or Poisoned condition on the
  selected target; core validates, records, applies, and replay-checks that
  selection. An empty selection leaves conditions untouched and still allows
  healing. All three Academy class spell-choice summaries describe the cure
  and mark disease cure unsupported. Disease state and complete Deafened/
  Poisoned behavior remain open. The new event field defaults for old saves,
  so save schema 11 stays current. At that change, Academy .44-to-.45 save
  migration passed; standalone W&W was at .39 because it has no parallel
  creation choices.
- [x] Implement Sectumsempra from PDF page 86 in both W&W catalogs. A hit now
  makes a Constitution save, deals 10d6 slashing damage plus 5d6 at the end of
  the target's next turn, and halves both rolls on a successful save. Slots
  above 4th add 2d6 to the initial damage per level; delayed damage stays 5d6.
  Core records and replays the scheduled damage, and the one-round condition
  keeps old saves readable through a Serde default. Save schema 11 stays
  unchanged. The standalone ruleset is version 1.4-storyforge.41; the Academy
  embedded ruleset is version 1.4-storyforge.47. Compatible save migration
  accepts the exact preceding published fingerprints. Content, upcast,
  hit/miss, both save outcomes, and replay checks cover both W&W catalogs.
- [x] Implement the single-target Melofors rules from PDF page 80 in both
  W&W catalogs. One visible opponent within 60 feet makes a Wisdom save; on a
  failure, the target is blinded and deafened for up to 10 rounds and can
  repeat the Wisdom save at the end of each of its turns. The blinded combat
  effects grant Advantage against it and Disadvantage on its attacks. The direct
  save, condition expiry, replay, missing-save rejection, and exact Academy
  `.47`-to-`.48` compatibility are covered. The PDF's additional targets from
  higher slots remain unsupported until multi-target casting exists.
  Reparifors now offers the Melofors condition as a valid cure choice in both
  W&W catalogs.
- [x] Implement Confringo's source-backed area save and damage in both W&W
  catalogs from PDF page 69. A visible creature or legal empty point within 90
  feet centers a 10-foot-radius sphere. Every modeled creature in the area,
  including authored additional opponents with duel-axis positions, makes a
  Dexterity save against one shared damage roll. Failure deals 8d6 fire damage
  and success halves it. Slots above 3rd add 1d6 damage and 5 feet of radius
  per level. Vertical positioning and unattended flammable-object ignition
  remain unsupported. The 2026-12-30 pack update is Academy 0.1.229 / embedded
  W&W 1.4-storyforge.245 and standalone W&W 1.4-storyforge.230; exact Academy
  .244 and standalone .229 predecessor compatibility are covered. Existing
  area-point playtests cover damage, radius, shared rolls, replay, and
  save/resume. The Academy spellbook TUI regression casts Expulso in an
  encounter with an additional opponent and verifies its pushed position after
  save/resume. An isolated 80x24 Confringo run verified an added opponent's
  Dexterity save and damage against the same shared 8d6 roll, then resumed in
  round 2 with the slot spent. The event log retained both target applications.
- [x] Implement Expulso from PDF page 73 in both W&W catalogs. A visible
  creature or legal empty point within 90 feet centers a 10-foot-radius sphere.
  Every modeled creature in the area makes a Constitution save against one
  shared 4d8 thunder roll; success halves damage and failure deals full damage
  and pushes a non-center creature 10 feet away from the center. The push is
  replay-checked for the primary and stable-ID additional opponents, including
  a center beyond the target on the duel axis. Slots above 3rd add 1d8 damage
  per level. Vertical positioning, co-located opponent push direction,
  unattended objects, and the audible boom remain unsupported. The 2026-12-30
  Academy .244-to-.245 and standalone W&W .229-to-.230 updates preserve exact
  Academy predecessor fingerprints and standalone patch compatibility. Focused
  tests cover added-opponent damage, direction-aware push, replay, and
  save/resume. The Academy spellbook TUI regression verifies the additional
  opponent's push survives save/resume. Manual 80x24 playtest passed from an
  isolated fixture. Prepare and launch it with:
  ```powershell
  cargo test -p storyforge-tui --bin storyforge-tui --all-features --locked prepare_expulso_additional_opponent_terminal_fixture -- --ignored
  cargo run -p storyforge-tui -- play --pack target/expulso-additional-opponent-playtest
  ```
  If that copy already exists, set
  `STORYFORGE_EXPULSO_PLAYTEST_DESTINATION` to a new absolute or
  repo-relative path before running the ignored test.
  In the copy, select Expulso from `p`, press `z`, then Enter. With the primary
  opponent at 30 feet and the additional shade at 25, both failed saves; the
  center did not push itself and the shade moved to 15 feet. Its response then
  moved it to 10 feet. After quit and relaunch, the duel resumed in round 2
  with the 3rd-level slot spent. The saved event log retained the 25-to-15
  push and 15-to-10 response movement.
- [x] Implement W&W Finite Incantatem from PDF page 74 against active, modeled
  spell conditions. New conditions retain their source spell and effective
  level; selection can be explicit or randomly chosen, Transfiguration and
  legacy effects without source data are ineligible, levels at or below the
  cast slot end automatically, and higher levels use the spellcasting ability
  check against DC 10 + source level, except when the caster has the Jinxes
  level-18 Unravelling Magic feature, which guarantees success. Both packs
  configure that feature reference on the typed dispel effect and validate it;
  replay checks the active feature as well. Objects, non-condition magical
  effects, and effects outside the one-opponent duel remain unsupported.
  Academy 0.1.48 / embedded W&W 1.4-storyforge.56; standalone W&W
  1.4-storyforge.50. Exact Academy .55-to-.56 fingerprint migration and
  standalone .49-to-.50 patch compatibility are covered. Core checks automatic,
  upcast, high-level success/failure and feature-guaranteed success, random
  selection, Transfiguration rejection, event replay, and legacy condition and
  dispel serialization. The spellbook checks selection, replay, and save/resume.
  Save schema 11 remains unchanged. Manual TUI playtest remains pending.
- [x] Implement Willpower's PDF page-11 Resistant Spell for the supported
  Finite Incantatem interaction. At class level 3, `r` stages one defensive
  level per Sorcery Point, capped so the recorded level cannot exceed the
  highest available slot. The adjustment is separate from Fierce Spell and
  learned Metamagic, affects source levels recorded on conditions, and leaves
  ordinary slot-upcast effects unchanged. Direct, targeted, and replayed cast
  commands carry the new defaulted field; staging spends nothing, while a
  successful cast spends the points. Save schema 11 remains current.
   Spell Deflection now uses the hostile spell-targeting pipeline described
   below; manual TUI verification remains open. Reparifors now compares its
  effective cast level with each condition's recorded source level, using an
  equal-or-higher threshold as an implementation inference because the source
  names the interaction but does not state the comparison. Academy 0.1.50 /
  embedded W&W 1.4-storyforge.58; standalone W&W 1.4-storyforge.52. The exact
  Academy .57-to-.58 migration uses prior fingerprints
  `3f6d4d6e8fc228678f959e4c6d8d4bb0621ddf0dad3efb3393345b0771a8e17c` /
  `43e1cfd947c3621176f43fb394d992a507131681bfff9df5ac4041b60c4080c8`;
  standalone .51-to-.52 compatibility is covered. All 478 workspace tests,
  strict Academy, embedded and standalone W&W, and 2014/2024 SRD validation,
  formatting, locked check, strict Clippy, and Academy doctor pass. Current
  doctor fingerprints are `3b802ecbb7de8a44f9e7d4f1721c2cd16c183d169e8c70192a618128f0249c6a`
  / `4edd5ec580c73a4dceceb0207b1bd269eb60e67fcb7f6446a1c608d30bac7222`.
  Manual TUI playtest remains pending.
- [x] Stage changes to prepared spells in the long-rest screen. Configuration
  for a prepared caster starts with an empty prepared list. Confirm with
  `RestWithPreparation` to apply preparation, eight hours of time, schedule
  hooks, and recovery in one replay-checked batch. Esc discards all staged
  choices. Travel, duels, unsafe locations, and invalid selections reject the
  rest. Older standalone preparation events remain readable and replayable.
  Save schema 11 already stores prepared spells. In an isolated 80×24
  prepared-profile fixture, an over-capacity draft rejected and cancelled
  at 00:00. Confirming Diffindo advanced to 08:00, and the spellbook kept it
  prepared after relaunch. All 611 workspace tests and strict checks passed.
- [x] Implement Veela Charm from W&W PDF page 54 in both W&W catalogs. The
  typed action requires an encounter-authored visible, attracted Humanoid
  within 30 feet; the target saves with Wisdom against 8 + proficiency bonus +
  Charisma modifier and rolls with Advantage when hostile. A failed save adds
  a 600-round Charmed condition that skips hostile responses and ends after
  positive player damage. The one-use resource recovers on a long rest. The
  social record and actor-linked duel ending are covered in the completed
  extension below; unrelated duel opponents remain unlinked. Validation
  requires an atomic feature, its granted
  long-rest resource, and a condition with the required combat behavior.
  Serde defaults keep save schema 11. Academy `.131` saves migrate to `.132`
  only with exact predecessor fingerprints
  `95d00eadcc6c5d18040d6bb92dee8a17b9cc137223637551819449d14d57a8a9` /
  `a7918be3bdb1d2245250d4b258822a7cb3df3907da73889cd2457ea07df7c339`;
  standalone `.125` to `.126` patch compatibility is covered. All 849 workspace
  tests pass, along with formatting, locked check, strict Clippy, strict
  Academy and W&W validation, and Academy doctor. Current fixture doctor
  fingerprints are ruleset
  `8db5fe6988f45d368a262ebf20da1e9e3878781bbe9687a8b9eacbbc18741868` and
  campaign `44f0acb4e6490a90238d9fad2ae10557ee5879a7d556a681bd734c0dc602536c`.
  The isolated terminal review used a disposable Academy `.225` / W&W `.241`
  copy prepared by `scripts/prepare-veela-charm-playtest.ps1`. At 30 feet, the
  attracted hostile Humanoid rolled an Advantage Wisdom save (18 kept, 6
  discarded, modifier -20) for -2 against DC 10 and failed. The fixture's
  synthetic modifier guarantees the failure. The action spent its use and
  applied Veela Charmed; the opponent moved to 5 feet without an attack, and
  the round advanced. After quit and resume, the condition remained at 599
  rounds and the spent Charm action was absent. Strict validation and doctor
  pass; schema 11 is unchanged.
  Phase 6 / Guide 13 remains active for the other open spell, combat, and
  unsupported-source clauses.

- [x] Extend Veela Charm to present, campaign-authored actors outside a duel.
  - [x] Require explicit actor eligibility and a Wisdom-save modifier; derive
    hostility from the actor's current relationship attitude and preserve the
    source's hostile-save Advantage and once-per-long-rest use.
  - [x] Record the one-hour charm against the shared world clock. While active,
    the actor treats the player as a friendly acquaintance; after it ends, the
    actor retains knowledge that the charm was used. Defaulted save fields keep
    existing saves readable.
  - [x] End an active social charm when the linked primary duel opponent loses
    hit points to the player or a companion. Cover nested spell damage and
    replay validation as well as the direct attack path.
  - [x] Add an interactive Relationships-screen option and a fresh isolated
    terminal route for the social use and expiry.

The social extension adds campaign-authored eligibility plus a Wisdom
modifier, uses the ruleset's Veela feature/resource/DC/condition, and stores a
defaulted one-hour record against the shared world clock. Natural expiry
restores the authored attitude while retaining the actor's knowledge. A duel
can set the optional `enemy_relationship_actor` to link its primary opponent
to that actor; campaign validation requires the actor to exist and be an
eligible Veela Charm target. Positive player damage, nested targeted or
delayed spell damage, and companion Strike damage end every active charm record
for that actor at the current world minute. Replay checks the duel link, source,
positive-damage evidence, and complete before/after charm snapshots. The
optional link defaults absent in old saves; save schema 13 stays unchanged.

For a disposable terminal route, run
`./scripts/prepare-veela-charm-social-playtest.ps1 -Destination target/veela-charm-social-playtest`,
then `cargo run --locked -p storyforge-tui -- play --pack target/veela-charm-social-playtest`.
At 80x24, press `O`, Down, and Enter to charm Iren. Press Esc, Down, Enter,
then Enter to enter the practice ring. Press `p`, select Diffindo, `z`, and
Enter to deal spell damage. Press `O`; Iren should be Neutral and show
`Remembers being charmed.` Quit and relaunch the same copy, then open
Relationships again to confirm the ended record persisted. The fixture's
explicit target profile, -20 Wisdom modifier, linked duel opponent, and DC 1
route check exist only in the disposable pack.

- [ ] Model W&W potion brewing and add recipe data only where the source
  supplies it. Appendix A (PDF page 89) says brewing needs a potions laboratory,
  potioneer's kit, a known recipe, and its ingredients, with no dice roll;
  recipes without a time restriction brew instantly. The source describes Star
  Grass Salve's healing effect but does not list its ingredients. Natural
  Remedies records knowledge of `ww.recipe.star-grass-salve`. The star-grass
  ingredients listed on PDF page 91 belong to Wound-Cleaning Potion. Do not
  infer a salve recipe from that formula.
  - [x] Support deterministic recipes when `RecipeDefinition.check` is absent.
    The root command still enforces known-recipe, character, location, tool,
    and ingredient requirements, produces only the standard outcome, records
    no check result, consumes no RNG, and replays from the same event. A
    zero-minute recipe completes instantly without advancing the clock;
    positive durations advance only by their authored time. The preview states
    that no roll is made. Check-based recipes retain their existing roll and
    result tiers. Core, content, and TUI regressions pass; no persistent save
    field or content version changed.
  - [x] Apply the PDF page 89 potion-quality matrix using the HM-assessed
    ingredient grade and configured Wisdom (Potion-Making) and potioneer's-kit
    proficiency IDs. No proficiencies yield Flawed/Flawed/Standard; one yields
    Flawed/Standard/Standard; both yield Standard/Standard/Exceptional for
    Poor/Normal/Superior ingredients. The TUI exposes the assessed grade for a
    recipe with this profile, and the completion event records it for replay
    validation. This follows the source's instruction for the HM to assess
    ingredient quality after brewing. Inventory does not yet assign grades
    during harvesting or track mixed-grade stacks; those broader rules remain
    open.
  - [x] Add Murtlap Essence using the PDF page 92 formula and page 48 healing
    effect. The Academy laboratory is reachable from Lantern Row. The recipe
    requires the known recipe, a potioneer's kit, and the listed ingredients.
    Brewing is instant and uses the assessed-quality matrix without a roll.
    The campaign's apothecary supplies use its own prices and stock. All three
    qualities retain the source's 4d4 + 4 healing because it gives no separate
    healing values for quality. Starting-kit tools count toward the tool
    requirement alongside carried instances.
    Academy .191 to .192 / embedded W&W .203 to .204 save upgrades require
    exact predecessor fingerprints. Existing shop stock is preserved when
    missing ingredients are added. Standalone W&W .189 to .190 is compatible.
    Use `scripts/prepare-murtlap-essence-playtest.ps1` with a fresh destination,
    open the copy with `play --pack <destination>`, press `b`, select Superior
    with Right, and press Enter. Open `I`, select the crafted dose and press
    Enter. Quit and relaunch to verify healing and spent ingredients.
    For the campaign route, learn Murtlap Essence at creation or with `E`
    as a Potioneer. Open `m`, travel to Lantern Row with Enter and `n`,
    then use `S` to buy the ingredients. Travel to the laboratory from the
    map and brew with `b`.
  - [ ] Add Star Grass Salve recipe data only after its ingredient list and
    any recipe-specific restrictions are verified. Page 89 makes the default
    brew instant unless a potion has a time restriction; no salve formula is
    listed in Appendix A.
- [ ] Add typed effects for the other remaining W&W spells and the broader
  actor, saving-throw variants, resistance, and area mechanics they require.
  Protego targets the caster and applies a typed +5 AC condition for up to 100
  duel rounds. Protego Maxima is a granted 2nd-level Charm with a typed +3 AC
  condition. Petrificus Totalus marks its prone and paralyzed conditions as a
  typed dedication in both W&W catalogs. Dedicated spells use a typed
  marker and a replay-checked upkeep action. Choosing another main action while
  upkeep is due ends the dedication before the opponent responds. Casting
  another spell, a failed Constitution save after damage, or incapacitation
  also ends supported dedication effects; free movement does not consume the
  upkeep action. Legacy combat saves default upkeep to due, so save schema 11
  stays current. Other reaction triggers, shield facing/redirection, and the
  low-level spell-attack ward is implemented for Protego; shield direction,
  redirection, and sight-loss tracking remain unsupported. Blinded conditions now gate
  spells whose target policy explicitly requires a visible opponent; general
  darkness, cover, and line-of-sight geometry remain open.
  Protego Maxima's active typed condition now prevents damage on a successful
  Strength or Dexterity save and halves it on a failure; core resolution and
  replay both validate immediate and save-attached delayed damage outcomes.
  Confringo and Expulso's duel-local radii and shared damage rolls now resolve;
  area membership includes authored additional opponents with duel-axis
  positions, and the spellbook can select an empty 5-foot center between the
  player and the primary opponent. Vertical positions and unattended-object
  effects remain unsupported. Other spells still need their own actor, area,
  and object behavior modeled. Conjunctivia's ranged attack, necrotic damage,
  blindness condition, repeat Constitution save, and upcast damage are
  implemented. Typed resistance applies to spell damage targeting either
  combatant in one-opponent duels and to optional typed opponent basic attacks
  targeting the player. Active conditions can grant the same typed resistance
  for supported damage paths. Untyped opponent basic attacks take their full
  recorded roll when no damage type is authored. Player unarmed strikes now use
  an explicit bludgeoning type and the opponent's configured resistance.
  Equipped item-backed weapon strikes now use optional pack-authored profiles
  in the supported one-opponent duel. No W&W weapon statistics were added.
  Diffindo now implements its creature-size increase by treating each slot
  above 1st as one larger size category, capped at Gargantuan. This is an
  explicit approximation of the source's 5-foot-cube growth. Diffindo's
  Incarcerous counterspell clause and Infirma Cerebra's typed one-save penalty
  are implemented in both packs. The umbrella remains open for the remaining
  spell effects, additional-actor behavior for other spells, object targets,
  area geometry beyond the one-dimensional duel axis, general line-of-sight
  geometry beyond visible-target eligibility, and shield direction. W&W PDF
  page 15 grants Ritual Casting to
  Intellect: a known, ritual-tagged spell takes one extra minute, spends no
  slot, and cannot be upcast. Novum Spirare is tagged as a ritual on page 81.
  Both catalogs grant the feature only to Intellect. Superseded by the
  replay-checked ritual-casting task above: the current path casts eligible
  rituals on the player and advances the world clock one minute; environmental
  hazards and willing allies remain unsupported. Extra Attack is
  implemented through the bundled D&D 2014/2024 SRD Fighter progressions; W&W
  remains unchanged because its source does not define that feature.

## Protego Totalum barrier — Guide 13

Source: the user-provided W&W rules reference, PDF page 84. Keep this release
inside the existing one-opponent duel model.

- [x] Store a fixed, concentration-bound 10-foot barrier around the caster.
  From outside, it blocks attacks and base-level spells through level 5;
  slots above 6 raise the ceiling by one per slot. Upcasting a lower-level
  spell does not bypass it. Area spells omit protected creatures inside the
  barrier from their target snapshot. Old saved combat areas decode with a
  serde-default absent threshold. The one-opponent duel tracks combatants,
  not objects or complete spatial areas.
- [x] Make Omnifracto remove active Protego Totalum barriers as well as tagged
  defensive conditions. The area removal records before/after snapshots and
  checks deterministic event replay while leaving unrelated areas intact.
- [x] Verify both W&W catalogs and core attack, spell, upcast, area-target,
  dispel, replay, and save round-trip cases. The standalone W&W `.228` and
  `.229` ruleset fingerprints are
  `630fab6cbfb332e53f279247fa0aa3f0d10ca892589a6ad2773ed40fda9cf8ff` and
  `42278115e32fa2d96126da0287dfd83a47d971d09c9a68448487eba7c0b276c0`.
  Academy `.243` migration requires the exact predecessor pair
  `9bb737c86300e826a7b79edd619167f5f3da8b5602b3e52ef7ba8bf0397c5fba` /
  `96c77f1d6b9f804f990fcf27bd95367ea389aad9cc8c9c372d29828a294bbd16`.
  The spellbook integration test saves and resumes both casts; save schema 12
  remains current. The one-opponent duel has no object geometry or complete map.
- [x] Play the isolated level-17 terminal fixture. Protego Totalum blocked the
  round-two hostile Impedimenta and saved a fixed self-centered barrier. After
  resume, Tab switched Omnifracto's target to Mira; the spell removed the
  barrier, and the round-three Impedimenta resolved. A second resume returned
  to round three with the dispel saved; `doctor` reported `ok`.

Run `./scripts/prepare-protego-totalum-playtest.ps1 -Destination
target/protego-totalum-playtest`, then launch the printed isolated pack with
`cargo run -p storyforge-tui -- play --pack <path>`. The fixture starts at the
route map, gives Mira level-17 spell slots, and makes the Practice Echo cast an
upcast low-level Impedimenta at the player. Select `Step into the practice
ring`, cast Protego Totalum from the spellbook, and confirm the hostile spell
cannot affect you. Quit and resume to inspect the active barrier. Cast
Omnifracto with its target switched to yourself using Tab; it removes the
barrier, and a second resume keeps it removed. The automated spellbook test
checks self-targeting, target cycling, protected hostile spells, and both
save/resume states.

- [x] Persist finite player conditions with supported noncombat behavior in
  `WorldState`, default the field for schema-11 saves, and age it by ten
  six-second rounds per advanced world minute. Transfer supported conditions
  into a duel at combat start and back to world state at combat end. Keep
  save-ending, delayed-damage, concentration, sustained, and other duel-only
  conditions on the duel path. Emit and replay-check condition snapshots for
  application/removal, and show the ruleset title and remaining rounds on the
  generic character sheet. Focused core tests cover replay, RON save/resume,
  minute and duel-round expiry, transfer, and legacy field defaults; a TUI
  regression covers the configured condition label and duration. The Story
  actions menu opens a Conditions screen with `x`; only supported finite player
  conditions tagged `action_removable` appear, and Enter dismisses the selected
  effect through a replay-checked core event. This noncombat action does not
  advance the minute-granularity world clock; active duels continue to use
  their combat action list. Focused tests cover the condition menu, dismissal,
  and forged-snapshot rejection.
- [x] Expose action-removable finite world conditions in a selectable TUI
  menu, emit `WorldConditionDismissed` snapshots from the core command, and
  reject stale or unsupported condition IDs during command handling and replay.
  This is UI-only state and does not change save schema 11.
  Nebulus remains a partial spell implementation. The W&W PDF page 81 defines
  a 20-foot-radius heavily obscured sphere at a point within 120 feet,
  concentration for up to one hour, dispersal by wind of at least 10 mph, and
  +20 feet of radius per slot above 1st. Both catalogs now declare the typed
  area effect. The spellbook selects an in-range point; core creates a
  persistent, replay-checked area with upcast radius, concentration, duration,
  and recorded wind threshold. The duel's one-dimensional player/opponent
  model updates membership on movement and checks whether modeled sight crosses
  the fog. This does not provide full map geometry, actors beyond the duel's
  single opponent, general attack disadvantage from heavy obscurement, or live
  wind dispersal. Keep the umbrella open for those gaps and manual TUI review;
  do not claim general map coverage.
  - [x] Implement Nebulus area casting in the supported duel model. Validate
    the point against its 120-foot range, increase the 20-foot radius by 20 feet
    per slot above 1st, keep the area for up to 600 rounds, clear it when its
    concentration ends, update modeled membership as the opponent moves, and
    block visible-target spells when the line crosses fog. The area snapshot
    carries the source's 10-mph wind threshold, but no weather action currently
    disperses it. Core event replay verifies the area; tests cover rejection,
    upcasting, concentration, visibility, replay, save/resume, and spellbook
    casting. Academy `.141` to `.142` accepts only exact prior fingerprints
    `a41172ae1c881b941eedfabb6c325e7cf6c3e0a7ecaa1befef86272c1a8ee9b2` /
    `5713027c9e1d2b47f209d45418df9f5f5c813f82c102208f84013edac26a92ec`;
    embedded W&W advances `.141` to `.142`, standalone W&W `.135` to `.136`.
    Save schema 11 remains current. All 903 tests and strict pack validation
    pass.
  - [x] Manually verify a 1st-level Nebulus cast and save/resume in isolated
    80x24 Academy fixtures. A normal Rain Wraith hit dealt 3 damage; the
    Constitution concentration save rolled 8 against DC 10 and failed, which
    ended the fog. Diffindo then resolved against the visible opponent. In a
    second fixture, the saved opponent attack bonus was set to -100 so the cast
    could be checked without damage. The player selected a point 15 feet away;
    the round-2 save retained a 20-foot-radius area with 599 rounds, active
    concentration, and one 1st-level slot spent. After relaunch, the same area,
    round, HP, and slot state returned. Diffindo could not be cast through the
    fog; the round, HP, opponent HP, and slot count stayed unchanged. Both
    isolated packs passed strict validation and doctor; production content and
    saves were untouched.
    - [x] Manually verify concentration release from the Actions menu after
      reloading the active-area save. The area disappeared; Diffindo then cast
      through the cleared sight line, taking Rain Wraith from 16 to 10 HP and
      spending the remaining 1st-level slot. Combat advanced to round 3.
    - [x] Manually verify a 2nd-level cast and player-movement area tracking
      in the isolated synthetic level-17 fixture. The spell event recorded slot
      2; the saved HeavyObscurement area had a 40-foot radius and 599 rounds
      after the opponent response. With the opponent at 30 feet and the area
      center 15 feet from the player, Move Away changed separation to 60 feet
      and shifted the player-relative center to 45 feet. The opponent remained
      15 feet from that center, inside the area. The fixture and its -100 enemy
      attack bonus were disposable; production saves and content were untouched.
    - [x] Manually verify an opponent entering the area boundary. In an isolated
      Academy `.130` / embedded W&W `.142` 80x24 fixture, Ari started with two
      1st-level slots and the Rain Wraith at 60 feet. Ari cast Nebulus at a point
      15 feet from the player; the 20-foot-radius area did not contain the
      opponent at 60 feet. The encounter's automatic 30-foot enemy movement
      brought it to 30 feet after the cast, inside the area. The fixture used a
      -100 enemy attack bonus to keep the concentration test stable. After
      quitting and relaunching, the TUI restored Round 4 at 30 feet with the
      area active for 599 rounds and one of two 1st-level slots spent. Strict
      validation reported 9 scenes, zero warnings, and zero errors; doctor
      passed after resume. The fixture stayed under `target`; production saves
      and content were untouched. No code, content version, or save schema
      changed.
  - [x] Preserve Melofors' blindness and deafness as separate typed condition
    tags in both W&W catalogs. The core `Deafened` tag round-trips through the
    source definitions and the pack test checks both tags; hearing-dependent
    checks and extra upcast targets remain unsupported. Academy `.126` to
    `.127` migrates only from exact predecessor fingerprints
    `af00eb8cb3f189b6871594ed8a010144fa8fe65a99b65ce6a9c27d40f24f2b52` /
    `712e22c1a8c8fc9361a2914b4f1744901dc6c090f130935d87887cf4228606d5`;
    embedded W&W `.138` to `.139` and standalone `.132` to `.133` patch
    compatibility are covered. Save schema 11 is unchanged.
  - [x] Hostile spell actions can author the enemy's casting-ability modifier.
    Validation requires it when an active cast plan uses that value; runtime
    and replay apply it to `CastingAbilityDamage` and `Knockback`. Coverage
    checks Sagittario-shaped damage (W&W PDF p. 65) and Depulso-shaped movement
    (p. 70), and rejects a forged modifier. The optional field defaults absent
    in older actions, so this addition needs no save migration.
    - [x] Manually play the isolated hostile Sagittario route at 80×24. The
      Rain Wraith attack total was 25 against AC 16; its 1d8+4 damage roll was
      11, moving Mira from 49 to 38 HP. After quit and resume, the duel opened
      at round 3 with 38 HP. Strict pack validation had zero warnings and
      errors, and `doctor` reported `ok`.
    Other effect families and the broader duel gaps above remain open.
  - [x] Apply the feature-only `ResistDamageType` passive when typed damage
    targets the player. Spell and movement-trigger damage halves after any
    save adjustment; replay recomputes the active feature resistance and
    rejects a forged resistance marker. The single resisted flag prevents
    stacking multiple copies. Matching typed opponent basic attacks now use
    this passive; an attack with no authored type remains untyped and bypasses
    typed resistance. No save schema or pack version changed.
  - [x] Let a duel optionally assign `enemy_basic_attack_damage_type` to the
    opponent's basic attack. A matching player feature or active condition
    resistance halves the rolled damage, rounding down. The event records
    damage type, original roll, and resistance; replay validates them against
    setup and current ruleset/character state, rejecting forged facts. Missing
    types preserve old untyped behavior. Setup and event fields default absent
    in old saves, so schema 11 and pack versions remain unchanged. Focused core
    tests check typed reduction, untyped full damage, replay, and forged-event
    rejection. All 765 workspace tests, formatting, locked check, strict
    Clippy, strict Academy/W&W validation, and Academy doctor pass. Pack-authored
    weapon strikes are now supported in the one-opponent duel; an untyped enemy
    basic attack carries no typed-resistance adjustment.
  - [x] Let rulesets grant typed damage resistance from an active condition.
    The catalog maps a condition and damage type; only an active condition with
    remaining rounds grants resistance to its combatant in supported typed
    damage paths. A feature and condition granting the same resistance still
    halve damage once. Validation rejects missing condition references and
    duplicate pairs. Core replay rechecks the same condition snapshot and
    resisted amount. No player-save field or content version changed. Focused
    core and content tests, all 765 workspace tests, formatting, locked check,
    strict Clippy, strict Academy/W&W validation, and Academy doctor pass.
    Manual 80x24 play confirmed save/resume with Incarcerous active and a typed
    fire hit reduced from 2 to 1; the event records `resisted: true`. The
    condition expired after that round. A full-damage hit after expiry remains
    unverified.
  - [x] Add a baseline unarmed strike to the one-opponent duel. With exact
    encounter distance at five feet or less, the player uses Strength plus
    proficiency for the attack and deals `1 + Strength modifier` bludgeoning
    damage on a hit. Core applies the existing condition-based attack mode and
    target resistance. The replay path recomputes the d20 from the saved RNG
    position and validates the Strength damage and resistance snapshot. The
    TUI offers the action only at an authored in-reach distance. No save fields,
    content versions, or schema changed. Muggle Dueling's Strength-check
    bonuses and Extra Attack remain open.
  - [x] Manually verify the baseline unarmed-strike action in an isolated
    80x24 Academy copy. At 30 feet the action is absent; after moving to five
    feet it appears. A strike hit at 21 vs. AC 12 and dealt 1 damage. Quit and
    resume restored Round 3 at five feet with the same HP and the unarmed-strike
    event in the combat log. The production Academy save was not touched.
  - [x] Apply Charms' level-10 Muggle Dueling proficiency bonus to unarmed
    strike damage as a typed passive in both W&W catalogs. The bonus is added
    after the baseline damage minimum, and replay recomputes it from the active
    feature and total level before applying typed resistance. The separate
    grappling/disarming Strength checks remain unsupported because those
    actions are not modeled. Academy / embedded W&W / standalone W&W advance
    to `0.1.113` / `1.4-storyforge.121` / `1.4-storyforge.115`; Academy `.120`
    saves require exact predecessor fingerprints and standalone `.114` accepts
    the adjacent patch. Schema 11 remains current. Core, content, and migration
    tests cover the effect, both catalogs, fingerprint rejection, and patch
    compatibility. All 768 workspace tests pass with strict checks and pack
    validation. Extra Attack and broader Phase 6 spell and actor gaps remain
    open.
  - [x] Implement Muggle Dueling's W&W PDF page 17 proficiency bonus for
    authored Strength checks tagged Grapple or Disarm. The typed
    `AddProficiencyBonusToAbilityCheck` effect applies only when the character
    has the feature and the check matches both its ability and a situation
    tag; it does not require named-skill proficiency. Ruleset validation rejects
    empty or duplicate tag lists and passive placement outside a feature. Core
    checks cover both tags, unrelated tags and abilities, and characters
    without the feature. The actual grapple/disarm combat actions remain open.
    Academy / embedded W&W / standalone W&W advance to `0.1.114` /
    `1.4-storyforge.122` / `1.4-storyforge.116`; the `.121` Academy predecessor
    requires exact ruleset/campaign fingerprints and standalone `.115` to `.116`
    and `.114` to `.116` saves remain compatible. Schema 11 remains current.
    All 783 workspace tests, formatting, locked check, strict Clippy, strict
    Academy and standalone W&W validation, and Academy doctor pass. Doctor
    fingerprints are `01a341bb324510f13e21e186e1c119eefcd4b75e597cc3bd5629c4f0b9d2af58`
    / `222c21d1d12a182f8da2ffb683e5e4b3ff9b1147346ac568f5108389fa7042e9`.
    Extra Attack, broader Phase 6 spells/actors, and grapple/disarm combat
    actions remain open.
  - [x] Support item-backed weapon strikes through typed, pack-authored
    profiles. A unique item equipped in the Weapon slot declares its attack
    ability, damage dice and type, reach, and weapon proficiency ID. The duel
    adds proficiency only when the character has that proficiency, doubles the
    weapon dice on a critical hit, applies typed resistance, and exposes the
    action only while the equipped weapon is in reach. Replay verifies the
    attack and damage rolls against RNG, proficiency, AC, profile, and current
    resistance. Content validation requires a valid profile for Weapon-slot
    items. The new optional equipment field defaults empty in old saves; schema
    11 remains current. Focused equipment, legacy-save, content, range,
    critical, resistance, replay, and forged-damage tests pass. All 780
    workspace tests, formatting, locked check, strict Clippy, strict Academy/
    W&W validation, and Academy doctor pass. No W&W weapon statistics were
    invented or added to either catalog. Manual 80x24 testing with a
    pack-authored weapon is recorded below; Extra Attack remains open.
  - [x] Manually verify a pack-authored weapon strike at 80x24 in an isolated
    Academy copy. The temporary Practice Sword used Strength, 1d6 slashing,
    10-foot reach, and a test-only proficiency ID; it was bought and equipped
    as a runtime item. Weapon strike was absent at 30 feet and appeared after
    moving to five feet. A hit of 11 + 2 beat AC 12 and dealt 6 slashing damage
    (1d6 roll 4, plus Strength 2); the Rain Wraith's response missed. Quit and
    resume restored Round 5 at five feet, player HP 8/12, opponent HP 10/16,
    and the available Weapon strike action. The source pack and save were not
    changed. No W&W weapon statistics were added; Extra Attack remains open.
  - [x] Add the typed `Blinded` condition tag and gate spell policies that
    explicitly require a visible opponent. The same query powers spellbook
    availability, runtime casts, and replay validation. Conjunctivia,
    Melofors, and Obscuro use the tag in both W&W catalogs. The initial
    implementation used `VisibleCreatureWithin`, matching PDF page 80's
    visible-target rule. The current W&W patch uses `VisibleOpponentWithin`:
    its duel target is the visible opponent, never the caster, and extra
    targets from higher slots are not modeled. Darkness, cover, obstacles, and
    blocked lines remain outside this one-opponent slice. Save schema 12 is
    unchanged. Academy `.245` to `.246` requires exact predecessor ruleset and
    campaign fingerprints `44b12a8e0068db43368dff816b979a39c4fc7736a055822d58ab231fe80cdf35` /
    `aa8a45b3973b587e4ba8fb13bd3b973641ad82f0f2246c4063985c97c6dbf376` and
    advances campaign `.1.229` to `.1.230`; standalone W&W `.230` to `.231`
    accepts adjacent patch saves. The historical Academy `.118` to `.119`
    migration still gates on ruleset/campaign fingerprints
    `c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1` /
    `9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1`, and
    standalone W&W `.112` to `.113` remains adjacent-patch compatible.
    Automated rejection verifies slots, combat state, and RNG remain unchanged.
  - [x] Let the player spend a duel action to remove one active
    `ActionRemovable` condition that has no configured ability-check escape.
    The menu shows the condition title from the active ruleset; core emits a
    replay-checked `CombatConditionRemovedByAction` event and gives the opponent
    its response against the updated conditions. Focused core tests cover
    selection, escape-check exclusion, replay, and forged-index rejection; the
    TUI test checks Conjunctivia stays available during Obscuro, Melofors has no
    legal target while blinded, and action removal restores opponent targeting.
    No persistent field or save schema changed. Manual 80x24 playtesting is
    complete in an isolated Academy copy: Conjunctivia staged during Obscuro;
    Melofors did not enter cast mode. Removing Obscuro spent the action and
    advanced to round 2. Melofors then staged against the duel opponent. After
    quit and resume, round 2, the cleared condition, and the remaining level-3
    slot persisted, and Melofors staged again.
    `cargo fmt --all --check`, locked workspace check, strict all-target/
    all-feature Clippy, and the all-feature workspace suite pass (2,055 passed,
    six ignored; 902 core tests, 643 TUI unit tests, and 108 terminal
    transcripts). Strict Academy, standalone W&W, local D&D 2014/2024 ruleset,
    and both Wizard campaign validations report zero diagnostics. Academy doctor
    reports `ok`; ruleset fingerprint is
    `4e2136767be383a4deacd54f17899121ea43594e9ec640cc99aead529c08d82b` and
    campaign fingerprint is
    `890cf782d70ecea89ae53bf6f6618120082b371d1691be652b20526bdbaf2303`.
    This slice used local W&W source content only; no D&D source material was
    consulted.
  Anapneo now has a visible-being target within 30 feet and a replay-checked
  Stabilize effect. An enemy at 0 HP remains Downed long enough for a later
  action; Anapneo changes it to Stable and ends the duel as Victory. Optional
  serde-default life-state fields infer the older save state from HP, so schema
  11 remains current. The player's 0-HP defeat remains immediate; player death
   saves and recovery need a later party and encounter-state decision.
  - [x] Implement Immobulus from W&W PDF pages 76-77 in the standalone and
    Academy catalogs. Its typed area effect rolls one shared 7d10 HP budget,
    then checks creatures in the area in front of the caster, nearest-first.
    The caster is only the area origin. An opponent receives paralysis when
    its current HP fits the remaining pool; its HP is deducted before the next
    creature is checked.
    Upcasting adds 2d10 per slot above 2nd and one duration round per two slot
    levels above 2nd. Replay validates the roll, target order, HP snapshots,
    remaining pool, and nested condition applications. The duel approximates
    the cube with its one-dimensional 15-foot line; extra creatures, objects,
    and the remaining cube dimensions are not modeled. The W&W pack advances
    `.131` to `.132`; Academy advances campaign `.125` to `.126` and embedded
    W&W `.137` to `.138`. Standalone adjacent patch saves remain compatible;
    Academy `.137` saves migrate only from the exact predecessor ruleset and
    campaign fingerprints `621df74a…` and `1eee975e…`. No game-state field was
    added, so save schema 11 remains current. All 894 tests, formatting, locked
    check, strict Clippy, four strict pack validations, and Academy doctor pass.
    Doctor fingerprints are ruleset `af00eb8c…` and campaign `712e22c1…`.
    Manual 80x24 casting and save/resume review remains open.

- [x] Implement W&W Spell Deflection as a typed hostile-spell reaction from
  PDF page 13; keep it separate from Protego's WhenHitByAttack trigger.
  - [x] Add backward-compatible `feature_grants` to class progression, apply
    those grants on level-up, record their class provenance, and verify event
    replay. Content validation rejects missing or duplicate feature IDs.
  - [x] Declare Spell Deflection as a typed Willpower feature and grant it at
    level 3 in both W&W catalogs; the reaction now runs through the pending
    hostile-spell flow below.
  - [x] Add a content-authored hostile spell action to the existing one-opponent
    duel. Reuse the ruleset spell definition/effect DSL, record its cast level,
    save DC, and original affected combatants, and validate all catalog
    references. Area membership must distinguish the player from the opponent.
    - [x] Add an optional serde-defaulted action payload with spell ID, cast
      level/DC, direct targets, and area members; validate catalog reference,
      level/DC, unique two-combatant membership, area facts, and required enemy
      save modifiers. Legacy setups default this action to absent. The enemy
      uses the action once per duel and pauses for reaction selection when
      Spell Deflection is available.
    - [x] Record and validate the hostile caster level used for cantrip effect
      scaling. The field defaults to level 1 when absent in legacy saves and is
      constrained to levels 1–20; schema 11 remains current.
    - [x] Share cast-level effect expansion with campaign validation so area
      membership and opponent save modifiers are required only for the effects
      active at the authored slot and caster levels. Regression coverage
      checks a higher-slot area/save and a level-scaled cantrip save.
    - [x] Resolve the authored action from the ruleset's typed spell effects in
      the enemy turn and record the pending cast for reaction selection.
      - [x] Resolve the supported cast plan once per duel and record the
        resulting applications in a replayable `CombatHostileSpellCast` event.
        Runtime and replay share cast-level expansion, encounter-action
        matching, and target/area geometry validation; replay rejects altered
        cast facts without mutation. Supported plans include direct damage,
        conditions, saving throws, and the existing single shared-damage area
        save shape. Ranged spell attacks and effects needing unmodeled enemy
        ranged spell attacks resolve with an encounter-authored
        `spell_attack_bonus`; effects needing other unmodeled enemy casting
        ability values remain unsupported. When
        Spell Deflection is available, the cast pauses for the reaction;
        otherwise it resolves directly. The authored spell is used once per
        duel, then the enemy returns to its basic action. Schema 11 and content
        versions are unchanged.
      - [x] Thread an explicit, validated caster save DC through the existing
        effect resolver and replay validation; verify the authored DC is used
        and a forged DC is rejected. Player casts still derive their DC.
      - [x] Resolve `RangedSpellAttack` effects when the encounter action
        supplies `spell_attack_bonus`. Content validation requires the bonus
        only when the active cast plan contains a ranged spell attack. Runtime
        and replay use the enemy as attacker, apply condition-based roll mode,
        and verify the attack roll and target AC. Redirected attack spells use
        the same authored bonus. The optional field defaults absent in older
        actions; no save or content version change is needed. Effects needing
        an enemy casting-ability modifier remain unsupported.
  - [x] Offer the reaction only when the incoming spell is known to the
    character and the Sorcery Point pool can pay twice its cast level.
    The pending turn blocks unrelated commands. The TUI lets the player
    decline, deflect without redirection, or choose an eligible target.
  - [x] On deflection, replay-check automatic success on the player's save;
    allow optional redirection to a combatant within 10 feet only when that
    creature was not already targeted or included in the spell's area. Preserve
    the source's no-save behavior. Deflection spends the exact Sorcery Point
    cost, records the target and applications, and rejects forged resource
    snapshots without mutating state.
  - [x] Persist optional pending-spell state with a save-compatibility
    decision. The offer event replays, the pending spell survives save/resume,
    legacy combat data defaults it to absent, and schema 11 remains current.
  - [x] Test eligibility, resource spending, automatic save success, no-save
    spells, area exclusion, redirection, rejected-action immutability, and the
    TUI choice/save-resume flow. Focused core, content, and TUI coverage plus
    pending-state save/resume tests pass. Manual 80x24 review remains open.
  - [x] Version the level-3 feature grant in both W&W packs. Academy `.109` /
    embedded `.117` upgrades to `.110` / `.118` only with exact predecessor
    fingerprints `4230b27ae94a232c092e39fd592d05114fd6c7fdcf94ed63ce0c6956258f88bd` /
    `5b371b5a60499bdebafcf45a859ab271185b3e18956e571281c448b21d2ae3da`;
    the migration backfills existing level-3-or-higher Willpower saves.
    Standalone `.111` to `.112` accepts adjacent patch saves. Save schema 11
    remains current. Hostile-spell state and runtime behavior are implemented
    for the supported effect subset below.
  - Keep effects in the typed ruleset DSL and limit this slice to the current
    two-combatant duel; do not add executable content scripts.
- Reaction-casting implementation checklist for the remaining Protego source
  clauses:
  - [x] Declare the `WhenHitByAttack` trigger in both W&W catalogs and validate
    Protego and Protego Maxima reaction requirements: each must target the
    caster and apply a condition. Academy `.115` / `0.1.107` saves upgrade to
    `.116` / `0.1.108` only with exact predecessor fingerprints
    `faf42e1cb7e7fac44f02b4dcb4c3c59e0b0801d908d385be22361befff3b0bed` /
    `40bd4735b758ee3a7d9cda64bddec988beb8a8cd4bff6ea35745ea5590f49dab`;
    standalone W&W `.109` to `.110` accepts adjacent patch saves. Save schema
    11 remains current.
  - [x] Pause a qualifying hit in replayable combat state; allow a typed
    reaction spell or decline, then reassess the saved attack before rolling
    damage. Unknown or unresourced spells do not open a window. The optional
    pending field round-trips and defaults absent in older saves; save schema 11
    remains current.
  - [x] Offer and resolve the reaction in the TUI without letting unrelated
    actions skip the incoming attack. The story pane displays available
    reactions, `p` opens a filtered spellbook, and `Esc` declines; the prompt is
    restored from saved combat state.
  - [x] Cover eligibility, resource spending, attack reassessment, no-mutation
    rejection, event replay, legacy save loading, and the filtered TUI spellbook.
  - [x] Complete the 80x24 reaction playthrough. Choosing Protego in an
    isolated current-pack duel rechecked the saved 20-vs-AC-16 hit against AC
    21, missed, and caused no HP loss. In a fresh isolated character fixture,
    the TUI showed Protego as a reaction to Rain Wraith's 21-vs-AC-14 hit. Quit
    and resume restored the pending attack and reaction prompt; pressing Esc
    declined it, the hit resolved normally, and 2 damage reduced HP from 12 to
    10. The spell slot remained 2/2. The earlier Round 4 copy with 0/2 slots
    could not open a reaction window; this fresh character had Protego known
    and resources available. Production content was unchanged.
- [x] Manually check Protego dedication upkeep in an isolated 80x24 current-pack
  copy. A level-one character cast Protego, failed the first DC 10 Constitution
  concentration save (total 9) and lost the effect, then recast it successfully.
  Maintaining it kept the condition active through the opponent response; the
  event log records the upkeep action and a miss against AC 20. After quit and
  resume, the condition and upkeep action were present and another maintenance
  succeeded. Choosing Use Ember tonic instead ended Protego before the enemy
  response. The separate spell-cast break, Petrificus/Protego Maxima upkeep,
  and manual Diffindo repeat-save comparison remain pending.
- [x] Configure Petrificus Totalus's source-backed dedication in both W&W
  catalogs. Its existing typed ranged attack and prone/paralysis effects use
  the shared upkeep engine; failed Constitution saves after caster damage,
  skipped upkeep, spell casting, and incapacitation end the dedication. Target
  sight-loss remains unsupported. Academy `.71` to `.72` checks the published
  prior ruleset and campaign fingerprints; standalone W&W `.65` to `.66` is
  compatible. Save schema 11 remains current. Pack definition, Constitution
  validation, exact fingerprint migration, workspace verification, and strict
  content validation pass. Manual maintenance-menu and save/resume playtesting
  remains pending.
- [x] Add Protego Maxima from PDF page 84 as a 2nd-level Charm granted to all
  three Casting Styles. Its self-only action cast grants +3 AC for 100 duel
  rounds through the shared dedication upkeep engine. Reaction casting,
  triggering-attack timing, and shield direction/redirection remain open.
  Academy `.72` to `.73` checks prior fingerprints
  `45e561dbdeb07754c9d2bdac4b02d5ed8f88424f82d3e68f63402a4be7979e58` /
  `10e8d0761f860187b5a06d852b41cf64e8a0be09196ddf53b5cd7c3976d5dd7b`;
  standalone `.66` to `.67` is compatible. Save schema 11 remains current.
  Pack/profile tests and strict validation pass; full manual upkeep-menu and
  save/resume playtesting remains pending.
- [x] Model Protego Maxima's Strength/Dexterity save damage clause in its
  condition metadata: prevent damage on a success and halve damage on a
  failure, including save-attached delayed damage. Core resolves and
  replay-checks the result; content validation
  requires unique known abilities. Academy `.73` to `.74` checks the prior
  ruleset fingerprint `b881f19f85a84f32619c53f0d949bc9a9259b839a42c4f335dec3f407c3f435a`
  and campaign fingerprint `b7bc31f39b3f873973a9702a2e06d4c5fd797c19d72c226f3ab91bca0a041af8`;
  standalone `.67` to `.68` is compatible. Reuses existing damage events, so
  save schema 11 stays current. Manual TUI playtesting remains pending.
- [x] Complete the Resistant Spell interaction with Reparifors by comparing
  the cure's effective cast level with each matching condition instance's
  recorded source level. Require an equal-or-higher level as an implementation
  inference because the source names Reparifors but does not define a threshold.
  Source-less legacy conditions remain curable. The spellbook omits ineligible
  conditions while allowing the healing cast to proceed without a cure choice.
  Core rejects an overlevel targeted cure before resource or RNG mutation, and
  replay rebuilds the decision. A serde default preserves older effect data;
  save schema 11 remains current. Academy 0.1.50 / embedded W&W
  1.4-storyforge.58; standalone W&W 1.4-storyforge.52. All 478 workspace
  tests pass, including cure-level, replay, and save-resume coverage. Manual TUI
  playtest remains pending.
- [x] Implement Depulso's supported creature push from W&W PDF page 70 in both
  W&W catalogs. A visible duel opponent within 60 feet is pushed 5 feet plus
  five times the casting ability modifier, with another 10 feet per spell
  level above 3rd. Core computes the distance and opponent separation, and
  replay recomputes the same snapshot. The new upcast field defaults to zero
  for older knockback definitions; save schema 11 remains current. Object
  targets, the worn/carried Strength contest, other creatures, and movement
  outside the duel remain unsupported. Academy 0.1.51 / embedded W&W
  1.4-storyforge.59; standalone W&W 1.4-storyforge.53. The exact Academy
  .58-to-.59 migration checks prior fingerprints
  `3b802ecbb7de8a44f9e7d4f1721c2cd16c183d169e8c70192a618128f0249c6a` /
  `4edd5ec580c73a4dceceb0207b1bd269eb60e67fcb7f6446a1c608d30bac7222`;
  standalone .52-to-.53 compatibility is covered. All 475 workspace tests
  pass. Formatting, locked check, strict Clippy, strict Academy/embedded and
  standalone W&W, D&D 2014/2024 validation, and Academy doctor pass. Doctor
  fingerprints: `89958f1ae9f4e20785266d9d2d476e4b60a6377705746bc38b83150c371f82b5`
  / `00da0ff77eb4202e6c6f104b7f1799d06890c1e75714ccbedff5961bb97faef7`.
  Manual TUI playtest remains pending.

- [x] Implement Digitus Wibbly from W&W PDF page 71 in both W&W catalogs. On
  a ranged spell attack hit against a being within 60 feet, the condition
  imposes disadvantage on attack rolls for up to 10 duel rounds and permits a
  Dexterity save at the start of each target turn. Core records the save
  timing, rolls it before the modeled opponent's response, removes the
  condition on success, and uses its disadvantage on a failed save. Replay
  validates the timing and outcome. New fields default old effects, conditions,
  and events to end-of-turn; save schema 11 stays current. The one-opponent
  duel remains the supported target model. Academy 0.1.52 / embedded W&W
  1.4-storyforge.60; standalone W&W 1.4-storyforge.54. The exact Academy
  .59-to-.60 migration checks prior fingerprints
  `89958f1ae9f4e20785266d9d2d476e4b60a6377705746bc38b83150c371f82b5` /
  `00da0ff77eb4202e6c6f104b7f1799d06890c1e75714ccbedff5961bb97faef7`;
  standalone .53-to-.54 compatibility is covered. All 486 workspace tests
  pass. Formatting, locked check, strict Clippy, strict Academy/embedded and
  standalone W&W, D&D 2014/2024 validation, and Academy doctor pass. Current
  doctor fingerprints: `9f456986b82e65c4ee1d0161437ce12309a8eb3fd06e187a7c6a2b8924cf6fa4`
  / `9b82a196f3b1e0f9c10f658f52c394604d88265c2abec7b8b75fb36fc90f833b`.
  Manual TUI playtest remains pending.

- [x] Implement Exhilaro's supported fear-protection clause from W&W PDF
  page 72 in both W&W packs. A visible creature within 30 feet receives
  Advantage on a saving throw only when its failure branch applies a condition
  tagged `frightened`; unrelated saves are unchanged and Advantage cancels
  Disadvantage. The 100-round ward maps ten minutes to 100 six-second duel
  rounds. Typed condition tags and save-advantage metadata default for older
  content; save schema 11 remains current. Ritual casting and the
  concentration-based laughter, incapacitation, repeat-save, and low-Intelligence
  rules remain unsupported. Academy 0.1.53 / embedded W&W 1.4-storyforge.61;
  standalone W&W 1.4-storyforge.55. Academy .60-to-.61 migration checks prior
  fingerprints `9f456986b82e65c4ee1d0161437ce12309a8eb3fd06e187a7c6a2b8924cf6fa4`
  / `9b82a196f3b1e0f9c10f658f52c394604d88265c2abec7b8b75fb36fc90f833b`;
  standalone .54-to-.55 compatibility passes. All 490 workspace tests pass.
  Formatting, locked check, strict Clippy, strict Academy/embedded/standalone
  W&W and D&D 2014/2024 validation, and Academy doctor pass. Doctor
  fingerprints: `7eeae96194bb5c8c9b238d21d2322b98900f34a492f0318d1a67745806426ead`
  / `63465227a7666f441cb4b819087160a8d39da20e714fc91d2f9b14955bc2adbb`.
  Manual TUI playtest remains pending.

- [x] Implement W&W's Unshakable Nerves feature (PDF page 22) as the typed
  `GrantSaveAdvantageAgainst(frightened)` feature effect in both W&W catalogs.
  Active feature IDs grant Advantage only when the player is the save target
  and a failure branch applies a condition tagged `frightened`; unrelated saves
  and opponent saves remain unchanged. Content validation requires a matching
  condition tag and limits this passive effect to atomic features. No save
  fields changed, so schema 11 remains current. Academy 0.1.54 / embedded W&W
  1.4-storyforge.62; standalone W&W 1.4-storyforge.56. Exact Academy
  .61-to-.62 migration requires prior ruleset fingerprint
  `7eeae96194bb5c8c9b238d21d2322b98900f34a492f0318d1a67745806426ead` /
  campaign fingerprint
  `63465227a7666f441cb4b819087160a8d39da20e714fc91d2f9b14955bc2adbb`;
  standalone .55-to-.56 compatibility passes. All 492 workspace tests pass.
  Formatting, locked check, strict Clippy, strict Academy/embedded/standalone
  W&W and D&D 2014/2024 validation, and Academy doctor pass. Current doctor
  fingerprints are `025677c7c9e21ac406523a4da17cd9162567f90a18afd025f22b480ed824cdbf`
  / `0fe9fbe4af77ac2172216ee98df2a0376f6f7513616c78282271ae5537e833b5`.
  Manual feature-selection and save/resume playtests remain pending; direct UI
  testing of an incoming frightened save awaits that combat action.

The manual Depulso creature and carried-object checks are complete; see the
checked entries near the end of this tasklist for their exact rolls and
save/resume results. Worn gear and targets outside the one-opponent duel remain
unsupported.
- [x] Manually verify Digitus Wibbly in an isolated 80x24 Academy TUI fixture.
  The spellbook detail showed a 60-foot ranged spell attack, attack-roll
  Disadvantage for up to one minute, and a Dexterity save at the start of each
  target turn (ten duel rounds). A level-1 character was created through the
  UI; Digitus replaced one known spell only in the disposable save. The fixture
  set opponent AC to 1, Dexterity save modifier to 0, and movement to 0. With
  seed 42, Digitus hit and the target saved 6 against DC 13; the condition
  remained at 9 rounds in Round 2 and the Rain Wraith attack used Disadvantage.
  Quit/relaunch restored that condition, timing, and the level-1 slot at 1/2.
  A second run from the precombat save with seed 5 rolled 15 against DC 13;
  the condition ended before the attack, which used a normal roll (8 + 2 = 10
  against AC 12). Round 2 loaded with no condition and the level-1 slot at
  1/2. Only the disposable save's known spell and RNG seed plus encounter
  modifiers were changed; production campaign and save were untouched.

### Creation picker scrolling (2026-12-10)

The creation Actions panel now scrolls its selected option into view, matching
the Story choice panel. The regression test
`selected_creation_option_is_kept_visible_when_the_list_overflows` selects an
option beyond the nine visible rows and confirms that the selected line is
returned for scrolling.
In an isolated 80×24 creation draft, moving to option 26 (Episkey) scrolled the
Actions pane and kept the highlighted row visible. The run exited without
confirming the spell choice; the fixture's saved draft and production data were
left untouched.

### Manual Episkey check (partial, 2026-12-10)

In an isolated Academy fixture, character creation placed the wand before the
cantrip and known-spell pickers. The known-spell choice was Episkey, and the
character review completed after those choices. The spellbook retained Episkey
after relaunch. At 5/12 HP, the spellbook preview targeted the player with a
1st-level slot; the spell detail showed a bonus-action heal for 2d4 plus the
casting modifier. Casting restored HP to 12/12 and spent one of two 1st-level
slots. The save restored the 12/12 HP and 1/2 slot state after relaunch.

This was a partial check: the opponent was already defeated before the cast, so
live-duel bonus-action timing and round advancement were not manually exercised.
The automated TUI test `academy_spellbook_casts_episkey_and_resumes_the_bonus_action`
checks the 2d4 first-level preview, the 4d4 third-level preview and dice request,
slot-3 spending, round 1, and the bonus-action flag in the saved combat snapshot.
It rebuilds the engine from the saved game snapshot and confirms round 1, the
spent slot, and the bonus-action flag. Manual active-combat TUI relaunch and
higher-slot checks remain open. No production campaign or save was changed.

Manual Reparifors check: use an Academy spellbook fixture with Reparifors known
and a visible target within five feet. With the target missing HP, cast at slot
level 1 and verify the roll contains 1d8 healing. Repeat at slot level 2 and
verify it contains 2d8. Save and resume, then confirm the healed HP and spent
slot remain. Disease curing remains unsupported. The equal-or-higher condition
cure threshold is an implementation inference because the supplied spell text
does not define a numeric comparison. For the threshold check, include two
active conditions from different source spell levels and one legacy condition
without source-level metadata. At a slot below a source level, verify the
condition is omitted from the cure chooser while the legacy condition remains
eligible. At an equal or higher slot, select and cure the condition; confirm
healing still applies and save/resume preserves the result. A forged targeted
cure for an overlevel condition must reject without spending a slot or advancing
RNG.

Manual Ferula check: use an Academy spellbook fixture with Ferula known, a
visible target within 30 feet, and the target at half HP or less. Confirm the
preview states twice the casting ability modifier and the half-HP limit. Cast
and verify the modifier-only healing roll in the dice tray and updated HP on
the character sheet. Repeat with the target above half HP and confirm the cast
is rejected without spending a slot or changing HP. In a duel, cast Ferula on
a downed living target and confirm the bandaging condition makes the Medicine
action available, rolls Wisdom (Medicine) DC 10 with Advantage, and restores
1 HP on success; a failed check should leave the target down. Save and resume
the duel and verify the condition timer and action availability persist.
Outside a duel, confirm healing still resolves and the event records that the
timed condition is not tracked without a duel clock. In a disposable 80x24
Academy fixture, the successful duel branch is verified: a downed 0/1 living
Rain Wraith at five feet was bandaged by Ferula, then Medicine rolled 18 with
Advantage (6 discarded) against DC 10 and restored 1 HP. Quit/relaunch restored
Round 3, HP 1/8, the 1st-level slot at 1/2, and Ferula Bandaging at 98 rounds.
Manual failure, above-half rejection, and outside-duel TUI checks remain open;
automated core/TUI coverage exercises those branches, including the untracked
outside-duel condition event.

Manual Stupefy/Rennervate check: use a W&W duel fixture with Stupefy and
Rennervate known. Cast Stupefy against a being within 60 feet. Force a hit,
verify the opponent skips its response and attacks against it have Advantage,
and check the durations at slots 2, 3, and 4. In separate beast fixtures,
verify slots 2 and 3 reject without spending resources or advancing RNG, while
slots 4, 5, and 6 apply 10-minute, one-hour, and eight-hour durations. Confirm
the spellbook preview names the beast duration. Force a miss and verify no
condition is applied and the opponent responds normally. Try a target beyond
60 feet and confirm rejection leaves spell slots and RNG unchanged. Cast
Rennervate on a visible opponent within 10 feet and verify Unconscious is
removed and the opponent acts again. Save and resume after each successful
cast. Other full condition rules remain outside the duel model.

Manual Furnunculus check: use a W&W duel fixture with the spell known and an
opponent within 60 feet. Open `p`, stage the spell, and confirm the preview
shows one ranged spell attack, 1d4 psychic damage, and the next-attack
Disadvantage condition. On a hit, check that the opponent's response uses
Disadvantage and the condition expires after that response. On a miss, confirm
no damage or condition is applied. Repeat at character levels 5, 11, and 17 to
check 2d4, 3d4, and 4d4 damage on a hit; reject a target beyond 60 feet without
spending a spell slot or advancing RNG. Save and resume after a successful cast
to confirm replay preserves the resulting state.

Manual Signature Spell check: use a level-19 Willpower save with at least three
known third-level spells, including a School-only spell if available. Press
`u`; confirm the level-20 grant offers exactly those known third-level spells,
then select two and confirm at Review. Verify selection records the two IDs
without learning additional spells. In `p`, cast one Signature Spell and verify
it defaults to a free level-3 use without spending a slot; cycle to a normal slot
and back before confirming. A repeat free cast must be rejected. Press `R` for
a one-hour short rest and verify the use returns while HP and slots stay put;
press `r` for a long rest and verify it also returns. Save and resume to verify
usage persists. Unknown or lower-level spells must not be offered.

Manual Mending Tonic check: choose the recipe-copy option in the Academy
arrival scene. Open `m`, choose the Lantern Row route, press Enter, then press
`n` twice and Esc. Open `S` to buy a Brewing Kit, one Common Herb, and one Clean
Water. Return to Story and press `b`. Confirm the preview shows Potion-making
(Wisdom) DC 11 and a 30-minute brew. Enter to brew, then check the tonic in `I`.
The two stacks are spent and the Brewing Kit stays in inventory. With missing
HP, highlight a dose in `I` and press Enter. Confirm the dose disappears, the
healing roll appears in `v`, and HP rises without exceeding the maximum. A
Flawed dose shows Nauseous on `c`. Resume the save and enter another scene to
check that the status clears.

Manual TUI check: launch the Academy demo, press `b` from Story, verify the
no-known-recipes state, and press Esc to return. Use the recipe-copy choice to
open the populated preview.

Manual inventory check: create an Academy character with starting equipment,
press `I` to inspect the grouped starting kit and item details, then press Esc
to return. Lowercase `i` toggles the live compact sidebar. Bundled W&W items
without runtime inventory profiles remain visible as creation grants but do
not expose profile-dependent equipment actions.

Manual shop check: while at Lantern Row, buy the Ward Pin, equip it from `I`,
and check that AC increases by 1 on `c`. Return to `S` and press Tab to sell a
finished tonic. Check that the wallet and shop stock increase by one. Travel
back to Academy Grounds and resume the save. The equipment and sale should
persist, and the shop should be available only at Lantern Row.

Manual spellbook check: open `p` from Story, choose a known spell, and press `z`.
Review the shown target, cast mode, and effect list before pressing Enter. A
Signature Spell with a ready use defaults to its free cast; left/right cycles
between that use and an available slot. During a duel, Tab switches between the
player and opponent, and Esc cancels without spending the resource. Use a
fixture with a target-effect spell and one with a story-flag spell to check both
root command paths. While a cast is staged, press `g` to list learned Metamagic
options, use arrows and Enter to stage up to two, and verify the preview shows
their Sorcery Point cost without spending it. Esc closes the chooser while
keeping the cast staged; Enter on the cast preview dispatches the core command
and spends the points only if the cast succeeds. On a level-3-or-higher
Willpower character, press `h` to cycle Fierce Spell's valid level increases;
check the added upcast effects and Sorcery Point cost, confirm that staging
spends nothing, and verify confirmation spends points while using the originally
selected slot or free cast. Check that increases above the character's highest
available slot level and cantrip increases are rejected. With a level-5
Willpower character and a 3rd-level slot available, stage a level-1 spell with
a level-2 slot and press `r`. Confirm the preview adds one defensive level and
one Sorcery Point while the slot and points remain untouched. Cast a target
spell that applies a condition
and check its recorded source level includes the Resistant Spell increase;
ordinary slot-upcast effects must still follow the selected slot. Use
Finite Incantatem at a lower level and verify the higher recorded source level
sets the check DC. Save and resume to check the event and condition snapshot.
For Spell Deflection, use a level-3 Willpower character who knows the enemy's
spell and has twice its cast level in Sorcery Points. Confirm the reaction
appears when the spell targets the character or includes them in an area.
Deflect without redirection and check the automatic save success and exact point
cost. Then load a save with the prompt pending and redirect to an eligible
opponent within 10 feet; targets already affected by the original spell must
not appear. Also test a no-save spell with and without redirection, then decline
and confirm the ordinary spell outcome.
Reparifors source-level checks are now
implemented under the documented equal-or-higher inference. With Heightened Spell
learned, stage a save-bearing spell and verify the preview shows its 3-point
cost without spending. On an area spell, the selected center's first save
should roll two dice and keep the lower; other targets and a later save against
the center should roll normally. Confirm the cast spends three points, replay
the event, then alter the recorded roll mode and verify replay rejects the
forgery without spending points. Extended Spell should
double Stupefy's on-hit Unconscious duration after upcasting, up to 24 hours;
spells without an eligible typed condition duration should reject without
  spending the slot or Sorcery Points. The typed level-3 feature grant and
  hostile-spell reaction now work in the supported duel. Conditions should appear in the duel
panel and their round count should drop after each round. In the W&W duel
fixture, Stupefy should apply Unconscious only on a hit; the opponent should
skip its response and attacks against it should gain Advantage. A missed cast
must not change the condition list. Rennervate should remove Unconscious from a
visible target within 10 feet.

Manual Densaugeo check: use an Academy duel save with Densaugeo known and a
visible opponent within 60 feet. Stage the spell in `p`, confirm the preview
shows one ranged spell attack and 2d8 psychic damage, then select a 2nd-level
slot and verify one extra d8 appears. On a hit, check the opponent takes the
damage and its next attack uses Disadvantage. The condition should clear after
that attack, including a miss. Save and resume to check the spent slot and combat
result persist. A miss must apply neither damage nor the condition.

Manual Diffindo check: use an Academy duel fixture with Diffindo known, a
visible opponent within 30 feet, and its campaign-authored Dexterity save
modifier. Stage the spell in `p`; confirm the preview shows a Dexterity save,
4d4 slashing on failure, and half damage on success. Cast and inspect the save
roll, result, damage, and spent slot. Save and resume, then verify the combat
result persists. Also remove the opponent's configured save modifier and
confirm the cast rejects without spending a slot or advancing RNG. Object
cutting and higher-slot extra targets/object-size effects are not implemented.

Manual Rictusempra check: use an Academy duel fixture with Rictusempra known and
a visible opponent within 60 feet. Open `p`, stage the spell, and verify its
entry discloses the unimplemented speed reduction. Confirm the preview shows a
ranged spell attack and the Rictusempra condition. Cast; on a hit, the opponent
must skip its response, the one-round condition must expire, and the slot must
be spent. Save and resume to verify the round and resource state persist. The
opponent's speed reduction is not active in this build.

Manual Flipendo check: use an Academy duel fixture with Flipendo known and a
visible opponent within 60 feet. Open `p`, stage Flipendo, and verify the entry
describes the failure push and Prone, plus half damage and the fixed five-foot
success push without Prone. Confirm the preview shows a Strength save and both
damage, push, and condition branches. With a +3 spellcasting modifier, force a
failed save and verify a 15-foot push and Prone; force a successful save and
verify a five-foot push without Prone. Check the recorded rolls, result, HP,
opponent distance, and spent slots. Stand up and confirm Prone ends. Save and
resume to confirm distance, condition, and slot counts persist.

Manual Deprimo check: use an Academy duel fixture with Deprimo known, a visible
opponent within 120 feet, and a configured Strength save modifier. Confirm the
preview shows the 120-foot target and Strength save. At slot level 3, verify a
5d8 damage roll; at level 4, verify 6d8; at level 5, verify 7d8. Exercise both
save outcomes: failure applies the full single-roll total, while success halves
that same total once. Confirm the slot is spent, then save and resume to verify
the opponent HP and slot count persist. The spell entry discloses that ritual
casting, prone, and flat-surface collapse are not modeled.

Manual Conjunctivia check: use a W&W duel fixture with Conjunctivia known and a
visible opponent within 90 feet. Cast with a 3rd-level slot; confirm the preview
shows one ranged attack, 4d8 necrotic damage, doubled damage against a magically
resistant opponent, and the end-of-turn Constitution save. Force a hit and a
failed save; check that the opponent's attack uses Disadvantage and that an
attack against it uses Advantage on the next player turn. Repeat with a
successful save and confirm the blindness ends. Cast with a 4th-level slot and
confirm one d8 is added. Remove the opponent's Constitution modifier and confirm
the cast rejects without spending a slot or advancing RNG. Save and resume after
a failed save to verify the active condition and save DC persist.

Manual Sectumsempra check: use an Academy duel fixture with Sectumsempra known,
a visible opponent within 60 feet, and a configured Constitution save modifier.
Confirm the preview shows one ranged attack, a Constitution save, 10d6 slashing
on failure, and half damage on success. A 5th-level slot should add 2d6 to the
initial roll while leaving the delayed roll at 5d6. Test both save outcomes and
a miss; a hit should deal the delayed damage at the end of the opponent's next
turn, with both damage rolls halved on a successful save. Check the slot, HP,
event replay, and save/resume state. The one-round wound should expire after
that turn.

Manual Sagittario check: use an Academy duel fixture with Sagittario known and
a visible opponent exactly 150 feet away. Confirm the preview describes a
ranged attack for 1d8 piercing plus the casting ability modifier. At a 1st-level
slot, verify one separately logged attack; at a 2nd-level slot, verify two
separate attacks and damage rolls, each adding the modifier. Confirm all arrows
target the selected opponent, the slot is spent once, and save/resume preserves
the combat state and slot count. Splitting arrows among targets is unsupported.

Manual XP check: complete the Academy brass-seal scene choice and confirm the
event grants 300 XP once. At level 1, open `c` and verify the configured
progression field shows `300 / 300 XP`; retrying the award must not increase
the total. Press `u` and complete the level-up to level 2. The sheet should
then show `300 / 900 XP`; another level-up must be rejected without mutation.
Save and resume to check that both the total and claimed award persist. Load a
supported prior Academy save that records the seal choice and verify its
migrated total includes the award exactly once.

Manual level-up check: use a temporary save with one W&W class at level 1 and
known spell totals matching its progression row. Press `u`, add the required
spell, optionally complete a replacement pair, use Tab to reach Review, and
press Enter. Confirm the class row, known spells, slots, Sorcery Point maximum,
event log, and save all update together. Retry from a level-2 Willpower save;
choose one new spell and two distinct Metamagic options, then confirm Review.
Check that the options are stored on the character and that staging alone does
not change the level. For Intellect, use a level-two character with a valid
level-up row and confirm both level-three School features are staged. Jinxes
must prompt for two Auror Training proficiencies; Healing must prompt for one
Natural Remedies proficiency; other Schools must not show either follow-up.
Confirm Review and verify the class level, features, and required proficiencies
persist together. Cast-time Metamagic selection now uses the spellbook `g`
chooser; verify it offers only learned options, previews costs, and spends points
only after successful cast confirmation. On level-up Review, use Left/Right to
switch between the fixed HP gain and rolling the class hit die. Confirm that
the dice tray shows the roll only after Enter, then open `c` to check current
and maximum HP and resume the save. Spell transformations and other feature
mechanics remain open. Use a
temporary progression fixture to confirm a manual class or
school choice stays staged until Review, applies its configured option effects,
and replays from the saved event.

Manual Melofors check: use an Academy duel fixture with Melofors known and a
visible opponent within 60 feet with a Wisdom save modifier. Confirm the
spellbook preview names the Wisdom save and the blinded/deafened result. Force
a failed save and verify the condition gives Advantage to attacks against the
opponent and Disadvantage to its attack. At the end of its turn, check the
repeat Wisdom save; success should remove the condition, while failure should
leave it active with one fewer round. Force an initial successful save and
confirm no condition appears. Remove the Wisdom modifier and move the target
beyond 60 feet in separate attempts; each cast should reject without spending
the slot or advancing RNG. Save and resume while the condition is active and
verify its duration and save DC. The PDF's extra targets from higher-level
slots are unsupported; the current duel can target only its single opponent.

Manual Confringo check: use an Academy duel fixture with Confringo known, a
visible opponent within 90 feet, and an authored additional opponent whose
duel-axis position lies in the sphere. Open `p`, highlight Confringo, and
confirm its description names both supported opponent positions. Stage the
spell and check its Dexterity save, shared 8d6 fire damage, and half damage on
success. Confirm each target has its own save and both applications use the
same roll. At slot 3, force both save outcomes; repeat at slot 4 to check the
15-foot radius and extra d6. Save and resume the encounter. Vertical position
and unattended flammable-object ignition remain unsupported.

Manual Expulso check: use an Academy duel fixture with Expulso known and a
visible opponent within 90 feet. Confirm the spell description reports supported
empty 5-foot points and the current limits. Stage a cast and force a successful
Constitution save (half damage, no push) and a failed save (full shared damage
and a 10-foot push for a non-center target). Confirm the center creature does
not push itself. Repeat at slot 4 to verify the extra d8, then check the slot,
HP, combat positions, event log, replay, and save/resume state.

Partial manual area-center review (2026-12-08): in a disposable Academy copy,
the Confringo spellbook selected an empty point 5 feet from the player while
the opponent was 10 feet away. The saved event recorded
area_center_feet_from_player: Some(5), used one shared 8d6 roll (28 total),
and resolved Dexterity saves for both represented combatants. The 3rd-level
slot was spent; the resulting HP and slot state returned after quit/relaunch.
This confirms point selection, the shared roll, saves, and save/resume for that
cast. Full and half-damage branches, slot-4 radius/upcast, and Expulso push and
no-push cases remain for manual review. The run changed only a disposable
fixture and save.

Follow-up Expulso branch review (2026-12-08): two isolated 80x24 Academy
fixtures cast at the empty point 5 feet from the player with the opponent 10
feet away. On a failed Constitution save, the opponent took the shared 4d8
roll (18 damage) and the event recorded its push from 10 to 20 feet. On a
successful save, the same shared roll totaled 18, the opponent took 9 damage,
and its push field was None. Both fixtures spent the 3rd-level slot; quit and
relaunch restored HP and slot use. This verifies both save branches and
non-center push behavior for one opponent. Confringo full/half outcomes,
slot-4 scaling for both spells, and behavior when the center creature itself
fails a save remain open. Only disposable fixture saves were changed.

Follow-up area-branch and upcast review (2026-12-09): at 3rd level, Confringo
used an empty center 5 feet from the player, with the opponent 10 feet away.
Both fixture casts shared an 8d6 roll totaling 24. A failed opponent Dexterity
save took full damage; a successful opponent save took 12. At 4th level, a
disposable level-five character used a synthetic temporary slot: the same
center produced a 15-foot radius and a shared 9d6 roll totaling 27. The
temporary slot was spent and the HP/slot state returned after relaunch.

At 4th level, Expulso was also cast with the opponent as the center at 20 feet
from the player, leaving the player outside the 10-foot radius. The opponent
failed its Constitution save, took the shared 5d8 roll totaling 28, and the
event recorded no push. The 4th-level temporary slot was spent; relaunch
restored the 20-foot separation and saved HP/slot state. The level-five test
fixtures used synthetic temporary 4th-level slots solely to exercise upcast
effects. All area-center save, push, and upcast cases in this manual check are
now verified; the production pack and save were untouched.
Manual Quickened Spell check: use an Academy duel fixture with Quickened Spell
learned, Expulso and Stupefy known, a 3rd-level slot, and at least 2 Sorcery
Points. Open `p`, stage Expulso with Quickened Spell, and confirm the preview
shows a bonus action and 2 points without spending either resource. Confirm the
cast, then check that the slot and points are spent once, the turn remains in
the same round, and the bonus action is marked used. Try Quickened Spell on a
bonus-action spell and confirm it rejects without changing resources or RNG.
Then try to cast a leveled action spell in the same round; it should reject,
while an action cantrip remains allowed. Save and resume to check the combat
state. Repeat with a level-18 Charms character that has selected Lightning-Fast
Wand: Quickened Spell should appear as feature-granted without consuming a
Metamagic choice, and a leveled action spell should be accepted after the
Quickened cast. Save and resume to check the feature, cast, and turn state.

Manual Finite Incantatem check: use an Academy duel fixture with Finite
Incantatem known and two active spell conditions on the opponent, including a
cantrip and a Transfiguration effect. Open `p` and confirm the bracket chooser
offers the cantrip and other eligible source-backed spells while excluding
Transfiguration and legacy conditions. Choose a source spell no higher than
the cast slot and verify all of its conditions on the target end together.
Repeat without choosing an effect and verify the seeded random selection is
shown in the dice tray and reproduced after save resume. Use a higher-level
source spell and check the spellcasting ability roll against DC 10 + source
level; force both success and failure. Confirm rejected choices preserve the
slot, conditions, and random stream. Effects without modeled conditions,
unattended objects, and targets outside the single-opponent duel remain
unsupported. Repeat with a level-18 Jinxes character who has selected
Unravelling Magic and a higher-level source spell; confirm Finite Incantatem
ends it without a spellcasting check, and that save/resume preserves the feature
and event replay.

Manual Exhilaro check: use an Academy duel with Exhilaro known, a visible
opponent within 30 feet, and a temporary fear spell whose failed save applies a
condition tagged `frightened`. Stage Exhilaro in `p` on the player and cast it;
confirm the ward lasts 100 rounds. Cast the fear fixture and confirm the save
uses Advantage; repeat with an unrelated save and confirm it remains normal.
With Heightened Spell active, confirm Advantage and Disadvantage cancel. Save
and resume with the ward active and verify it persists. Ritual casting and the
delayed laughter/incapacitation clause remain unavailable.

Manual Unshakable Nerves check: create an Academy character with Healing as
its School of Magic and select Unshakable Nerves, then finish creation and
save/resume. Confirm the active feature is retained. A supported incoming
frightened-save encounter is not yet available in the duel UI; the core test
checks Advantage for the player, normal rolls for unrelated effects, and no
Advantage for opponent saves.

## One-opponent duel movement

- [x] Add optional, content-authored `DuelMovement` ranges to `DuelSetup`.
  Validate required ranges and the initial opponent separation; leave movement
  opt-in for legacy encounters.
- [x] Add one `MoveCloser` or `MoveAway` action per player turn using derived
  speed, without spending the player's action, spell resources, or RNG. Record
  the exact prior/current distance and movement-use flag in replay-checked
  events; reset the flag only when the duel round advances.
- [x] Let a living opponent approach within authored speed before its response,
  and skip its basic attack when it remains outside authored range. Check basic
  spell ranges against exact duel separation.
- [x] Add typed `Halved` and `Stopped` movement restrictions to conditions.
  Configure Rictusempra for half speed and Orbis, Petrificus Totalus, and
  Unconscious for stopped movement in both W&W catalogs. Preserve the
  distinction between movement and an incapacitated creature's action.
- [x] Validate invalid authored movement and reject fabricated/stale move
  snapshots during event replay. Save/resume the player's used-move state and
  separation. Academy `.67` to `.68` uses the published prior fingerprints
  `9475594ec4ef7069ef49eacea41d8d6500a357ccf83cf97c025bf07f8808fe9c` /
  `50137964d0a8bd3bdee7a019221c5b48e131bde58199a7495e90d234f9d26358`;
  standalone W&W `.61` to `.62` is accepted. Save schema 11 remains current.
- [x] Cover player move limits, repeated movement rejection, movement reset,
  enemy approach, condition speed limits, range rejection, replay, menu input,
  and save/resume with focused tests.
- [x] Complete a manual TUI playtest in an isolated 80x24 Academy copy. Finished
  character creation, entered the authored Rain Wraith duel, moved 30 to 5 feet,
  saved and resumed with separation and the used-movement flag intact, advanced
  a round, then moved 5 to 35 feet. The selected movement action stays visible
  in the small Actions pane. Maps, terrain, pathfinding, opportunity
  attacks/reactions, and additional combatants remain open.

## Orbis (W&W PDF page 82)

- [x] Add an optional `CreatureSize` to duel opponent facts and default it when
  older content or saves omit the field; save schema 11 remains current.
- [x] Add the typed visible-grounded-opponent-and-maximum-size target rule and
  reject unknown ground status, airborne, unknown-size, or larger targets
  before slot or RNG mutation.
- [x] Implement the initial Dexterity save, 3d6 bludgeoning damage on failure,
  ten-round restrained attack modifiers, and +1d6 per slot level above 2nd in
  both W&W catalogs.
- [x] Cover pack definitions, target boundaries, save outcomes, upcasting,
  replay, and old-save defaults with focused tests. Academy `.63` to `.64`
  migration checks the published prior fingerprints, backfills the demo Rain
  Wraith's authored Medium/ground facts, and preserves resume;
  standalone `.57` to `.58` is accepted.
- [x] Add `ConditionDefinition.disadvantage_on_saves` and configure Orbis for
  Dexterity in both W&W catalogs. Validate unique ability IDs. Apply the mode
  to subsequent spell saves and repeat saves while the condition is active.
  Replay validates the same roll modes, and applicable Advantage cancels
  Disadvantage. Academy `.64` to `.65` preserves active restraint through
  migration and resume. Standalone `.58` to `.59` is compatible.
- [x] Mark Orbis as a concentration spell in both packs. The duel keeps the
  caster's sustained conditions by source spell. Another concentration cast
  removes them before resolving its effects. Damage uses a Constitution save
  at DC max(10, damage / 2 rounded down). On failure, incapacitation, or duel
  end, the effects expire. Replaying a cast verifies the recorded save, and
  ordinary combat damage verifies its concentration roll against the saved
  random stream. The Academy `.65` to `.66` upgrade retains active Orbis
  conditions in schema 11 and reads earlier damage events without a save.
- [x] Add Orbis's sustained damage action, the opponent's Strength ability
  check to escape, and voluntary concentration release. The crush spends an
  action without a slot, uses the captured cast DC, and deals 3d6 bludgeoning
  plus 1d6 per effective level above 2nd. A successful Strength save halves
  the roll. The opponent spends its action on the escape check when its
  encounter defines the modifier. Replay verifies the action batch. The
  .66-to-.67 Academy upgrade backfills the Rain Wraith's Strength check and
  preserves active conditions. New casts persist DC and level. Older active
  conditions recover them from the recorded cast when available and fall back
  to base damage and the current caster DC when no matching record remains.
- [x] Complete a manual Orbis TUI playtest in isolated copies. Verified a
  successful base-slot Dexterity save leaves the target untouched, a forced
  failed save applies damage and restraint, the active condition survives
  save/resume, Crush with Orbis resolves, and voluntary release removes the
  condition without advancing the round or spending another slot. The fixture
  added Orbis and a level-2 slot and controlled Rain Wraith save/check modifiers
  and HP only inside ignored `target/`; no source fixture was changed. A
  separate 80x24 route then cast Orbis with a level-3 slot and recorded
  `slot_level: Some(3)` plus 4d6 damage. A subsequent Diffindo cast while
  restrained recorded a Dexterity save with Disadvantage and two d20 results.
  The repeat-save and upcast checks are complete; Guide 13 and Phase 6 stay
  active for other spell work and source-backed unsupported clauses. Use
  `scripts/prepare-orbis-playtest.ps1` to create a fresh isolated route.

The current duel applies and sustains the initial effect on one opponent and
supports repeat crushing, escape, and release. Orbis prevents that opponent's
voluntary movement in an authored movement encounter. Combat with additional
opponents, terrain, and reactions remains open.

- [x] Implement Gryffindor's Bravehearted feature from W&W PDF page 4. Its
  typed save-advantage effect applies to conditions tagged Frightened, except
  when that same condition is also tagged DementorFear. Both W&W catalogs
  configure the feature; the generic effect supports nested spell-effect
  branches. Core tests cover ordinary fear, Dementor fear, unrelated saves,
  and the existing broader fear ward. Academy `.74` to `.75` checks the
  published prior ruleset and campaign fingerprints; standalone W&W `.68` to
  `.69` patch compatibility is covered. Save schema 11 remains current.
  Academy is 0.1.67 / embedded W&W 1.4-storyforge.75; standalone W&W is
  1.4-storyforge.69. Source-tagged Dementor content and a manual hostile-save
  TUI path remain unavailable. All 546 workspace tests, formatting, locked
  check, strict Clippy, strict Academy/embedded/standalone W&W and D&D
  2014/2024 validation, and Academy doctor pass. Doctor fingerprints are
  ruleset `7cf574a0231ce3f7d7fed6291b936e9caa4eb9bb6a7b27e6aa737ad7db67684f`
  and campaign `f67dad3a2d678a592adb4ffe7b2bc70609ff249941d103cfa97fc71ad585554d`.

- [x] Implement Ravenclaw's In-Depth Knowledge from W&W PDF page 5. Named
  Academy skill checks now add the character's derived skill bonus only when
  proficient. Ravenclaw treats d20 results of 5 or less as 6 for proficient
  Intelligence or Wisdom checks. The floor is applied to each d20 before
  Advantage/Disadvantage selects a face, and the dice tray reports the floor.
  Old scene definitions and dice requests default the new optional fields;
  save schema 11 stays unchanged. Academy `.75` to `.76` checks the exact
  prior ruleset and campaign fingerprints; standalone W&W `.69` to `.70`
  compatibility passes. All 556 workspace tests pass, including content
  validation and deterministic proficiency/floor cases. Formatting, locked
  check, strict Clippy, strict Academy/embedded/standalone W&W and D&D
  2014/2024 validation, and Academy doctor pass. Doctor fingerprints are
  ruleset `ae36188bdbb9db13133a188f586ccfb4c5560588521030c24be62ff29566f929`
  and campaign `c2f8ed1e059981e215e1fd6b2e7a8b96fd824f6a840f5f49da6c00cde40e8889`.
- [x] Manually play the Ravenclaw low-d20 route in isolated Academy copies.
  Investigation proficiency produced `1d20 advantage (d20 floor 6): 18 + 6x +
  4 = 22`; quitting and resuming retained the same floor and roll in the dice
  tray. A separate Ravenclaw without Perception proficiency took the
  bell-following Wisdom check: the visible result was WIS 8 vs DC 12, with a
  Wisdom modifier of +2, `d20_floor: None`, and no Perception proficiency in
  the saved character. The saved Disadvantage roll kept 6 and discarded 18.
  Both runs used isolated campaign copies; the original campaign save was not
  read or changed.

- [x] Apply content-authored typed damage resistance to enemy-targeted spell
  damage in one-opponent duels. `DuelSetup.enemy_damage_resistances` is an
  optional, serde-defaulted list of damage-type IDs; duplicate entries fail
  campaign validation. Damage events record whether resistance halved the
  typed spell damage, and replay checks the same target defense. Save-based
  damage reduction is applied before resistance. Conjunctivia's one magical-
  resistance damage doubling and one matching typed resistance cancel to
  normal damage. Old setup and event payloads default cleanly, so schema 11 and
  current bundled content versions remain unchanged. Focused tests cover
  resistance, the Conjunctivia interaction, replay, and duplicate content.
  At this earlier checkpoint, player damage and basic-attack resolution were
  still open. Current support is summarized above: typed spell damage can
  target either combatant; opponent basic attacks resolve with full rolled
  damage when untyped and apply typed resistance when a type is authored.
  At this earlier checkpoint, general immunity and a general vulnerability
  list were unsupported. Typed immunity is now implemented in the completion
   entry below; general typed vulnerability is now implemented in the
   completion entry at the end of this tasklist. All
  557 workspace tests, formatting,
  locked check, strict Clippy, strict pack/profile validation, and doctor pass.
  Doctor fingerprints are ruleset
  `ae36188bdbb9db13133a188f586ccfb4c5560588521030c24be62ff29566f929` and
  campaign `c2f8ed1e059981e215e1fd6b2e7a8b96fd824f6a840f5f49da6c00cde40e8889`.
- [x] Manually compare resisted and control Diffindo casts in isolated 80x24
  copies made from the same pre-duel Ravenclaw save. The Rain Wraith failed the
  same Dexterity save in all three runs, and each 4d4 roll totaled 8. The
  unresisted and fire-resistant copies each lost 8 HP; the slashing-resistant
  copy lost 4 HP. After quit/resume, the TUI showed 92/100, 92/100, and 96/100
  HP; events retained false, false, and true resistance flags. The original
  campaign save was untouched. The spellbook success message now reports when
  target resistance halved spell damage.

- [x] Implement Locomotor Mortis's supported initial curse from W&W PDF page
  79 in both W&W packs. A visible creature within 90 feet makes a Wisdom save;
  on failure, the 10-round typed condition halves its speed and imposes
  Disadvantage on Dexterity saves. The source's movement-triggered Dexterity
  save and its prone/2d4 bludgeoning rider remain unsupported because duel
  movement does not yet resolve effects triggered by the target's movement.
  The condition uses existing defaulted save and movement fields, so schema 11
  stays current. Academy 0.1.69 / embedded W&W 1.4-storyforge.77; standalone
  W&W 1.4-storyforge.71. Academy .76-to-.77 checks prior fingerprints
  `ae36188bdbb9db13133a188f586ccfb4c5560588521030c24be62ff29566f929` /
  `c2f8ed1e059981e215e1fd6b2e7a8b96fd824f6a840f5f49da6c00cde40e8889`;
  standalone .70-to-.71 patch compatibility is covered. All 560 workspace
  tests pass. Formatting, locked check, strict Clippy, strict Academy and
  embedded/standalone W&W and D&D 2014/2024 validation, and doctor pass.
  Current doctor fingerprints are ruleset
  `9efd18c97c0963982c09730cf42bbb3272d9ed925b89ef7d56120bac757c8162` and
  campaign `7b62f2666e8444720582ec06c894ef6dc173424f3cdfdb0d40ee7712816d98c7`.
  Manual TUI playtesting remains pending.

- [x] Complete Locomotor Mortis's movement-triggered effect from W&W PDF page
  79 in both catalogs. When the cursed opponent moves, core emits a
  replay-checked Dexterity-save result using the spell's stored save DC; the
  triggering curse's own Dexterity-save Disadvantage is excluded. Failure
  applies the configured one-round Prone condition and rolls 2d4 bludgeoning
  damage through the existing typed resistance path. Older active conditions
  without a stored DC fall back to the current spell save DC. The new event is
  serializable and replay-checked; save schema 11 remains current. Academy
  0.1.71 / embedded W&W 1.4-storyforge.79; standalone W&W 1.4-storyforge.73.
  Academy .78-to-.79 checks the exact prior fingerprints
  `7ee3b4610a82dffc8c16881cac0474ac3bd43d3160d2a0a0064fd71e5763344b` /
  `14f999c3293c4c1846c9ee766486fb1584d468c5c54056c99609f232c248f5ec`;
  standalone .72-to-.73 patch compatibility is covered. Focused engine,
  content, and compatibility tests pass. Current doctor fingerprints are
  ruleset `4c35476c42965e2b8f379a3127b2fc9e3d63094a3ae4d60d66e68ad1228a8b51`
  and campaign `d4cb3de32f0d15a18e6ee8cd629d914f2df3546a17a7620ff4f23dc91e002d51`.
  Manual TUI/save-resume verification of both movement save outcomes remains
  pending.

Manual Locomotor Mortis check: create an isolated W&W duel with Locomotor
Mortis known and a visible opponent within 90 feet. Cast it and verify the
preview targets the opponent and requests a Wisdom save. Force failure and
confirm the condition shows ten rounds, halves movement, and imposes
Disadvantage on Dexterity saves; force success and confirm no condition is
applied. Save/resume with the curse active and confirm it persists. After a
failed initial save, let the opponent move and verify a Dexterity save is
rolled without this curse imposing Disadvantage. Force failure and confirm
Prone plus 2d4 bludgeoning damage, including a matching-resistance comparison;
force success and confirm no prone or rider damage. Resume after each result
and confirm the event history and HP match. The manual TUI/save-resume check
remains pending.

- [x] Implement Genu Recurvatum from W&W PDF page 79 in both W&W packs. A hit
  from its 60-foot ranged spell attack applies the typed ten-round condition
  that halves the target's movement. The existing condition and attack models
  carry this effect without a save-schema change. The content test checks both
  pack records; the Academy spellbook playthrough verifies a hit, persisted
  condition, half-speed enemy approach from 60 to 45 feet, and save state.
  Academy 0.1.70 / embedded W&W 1.4-storyforge.78; standalone W&W
  1.4-storyforge.72. The exact Academy .77-to-.78 upgrade checks prior
  fingerprints `9efd18c97c0963982c09730cf42bbb3272d9ed925b89ef7d56120bac757c8162`
  / `7b62f2666e8444720582ec06c894ef6dc173424f3cdfdb0d40ee7712816d98c7`;
  standalone .71-to-.72 patch compatibility is covered. All 564 workspace
  tests pass. Formatting, locked check, strict Clippy, strict Academy,
  embedded/standalone W&W and D&D 2014/2024 validation, and doctor pass.
  Current doctor fingerprints are ruleset
  `7ee3b4610a82dffc8c16881cac0474ac3bd43d3160d2a0a0064fd71e5763344b` and
  campaign `14f999c3293c4c1846c9ee766486fb1584d468c5c54056c99609f232c248f5ec`.

- [x] Implement Locomotor Wibbly from W&W PDF page 79 in both W&W packs. Its
  60-foot ranged spell attack applies the existing typed Prone condition on a
  hit. The content test checks both pack records, and the Academy spellbook
  integration verifies the recorded hit and on-hit condition application.
  The current one-opponent model applies its one-round Prone attack modifiers;
  standing movement and full range-specific attack modifiers remain
  unsupported. No save schema change was needed. Academy 0.1.72 / embedded
  W&W 1.4-storyforge.80; standalone W&W 1.4-storyforge.74. Academy .79-to-.80
  compatibility checks exact prior fingerprints
  `4c35476c42965e2b8f379a3127b2fc9e3d63094a3ae4d60d66e68ad1228a8b51` /
  `d4cb3de32f0d15a18e6ee8cd629d914f2df3546a17a7620ff4f23dc91e002d51`;
  standalone .73-to-.74 patch compatibility is covered. All 572 workspace
  tests pass. Formatting, locked check, strict Clippy, strict Academy and
  embedded/standalone W&W and D&D 2014/2024 validation, and doctor pass.
  Current doctor fingerprints are ruleset
  `e45bd92b1ae25d25687f5fffd66aacac66798343a0d964fd4785457d27f1f283` and
  campaign `6564ed3b6856486719ccf29f5b1ae015b8ef5fd8b87e90559a500f31977362f`.
  Manual TUI playtesting remains pending.

- [x] Implement Omnifracto from W&W PDF page 82 in both W&W packs. The
  90-foot spell removes every active effect on its target whose condition has
  the `defensive_magic` tag, then records the ordered source spell IDs and
  before/after condition snapshot for replay validation. Protego and Protego
  Maxima use the tag. Protego Totalum, Repello Inimicum, and temporary-HP
  shields are not yet modeled as target conditions. Academy 0.1.73 / embedded
  W&W 1.4-storyforge.81; standalone W&W 1.4-storyforge.75. Academy .80-to-.81
  checks exact prior fingerprints `e45bd92b1ae25d25687f5fffd66aacac66798343a0d964fd4785457d27f1f283`
  / `6564ed3b6856486719ccf29f5b1ae015b8ef5fd8b87e90559a500f31977362f`;
  standalone .74-to-.75 patch compatibility is covered. Save schema 11 stays
  current. All 577 workspace tests pass; formatting, locked check, strict
  Clippy, strict Academy, embedded/standalone W&W and D&D 2014/2024 validation,
  and doctor pass. Current doctor fingerprints are ruleset
  `7e3adfda55f41a64478539f566d5048c307ec50ce78b39fc9019ebd6643f677e` and
  campaign `6425a0c0c84c6fef968f107184f41287d956044adb3fe313c7f6ae2d51bb8b99`.
  Manual TUI playtesting remains pending.

- [x] Implement Point Me from W&W PDF page 83 in both W&W packs. The
  self-only Divination cantrip uses typed targetless `PointWandNorth`; its cast
  records the effect and confirms the wand points north without changing scene
  flags. The source says the spell often grants Advantage on Wisdom (Survival)
  checks to avoid getting lost, so that situational benefit remains a DM ruling.
  Academy 0.1.74 / embedded W&W 1.4-storyforge.82; standalone W&W
  1.4-storyforge.76. Academy .81-to-.82 checks exact prior fingerprints
  `7e3adfda55f41a64478539f566d5048c307ec50ce78b39fc9019ebd6643f677e` /
  `6425a0c0c84c6fef968f107184f41287d956044adb3fe313c7f6ae2d51bb8b99`;
  standalone .75-to-.76 patch compatibility is covered. Save schema 11 stays
  current. All 582 workspace tests, formatting, locked check, strict Clippy,
  strict Academy/embedded/standalone W&W and D&D 2014/2024 validation, and
  Academy doctor pass. Doctor fingerprints are ruleset
  `aaed7f8b5707cbc6599601483df2b1e911fab4e923255d12d316b2a751e0623f` and
  campaign `c28cd7797cd727f69b2943f45a5e0b9c2cb5ac4d9473582f777247373a251bab`.
  Manual TUI/save-resume check (2026-12-01): an isolated 80x24 run created
  Northfinder, selected Point Me after Wand and the other required choices,
  cast it from the spellbook, and displayed "Your wand points north." After
  quit/resume, Point Me remained known and the schema-11 save contained a
  SpellCastResolved event with PointWandNorth. The terminal restored on exit.

- [x] Implement Prior Incantato from W&W PDF page 84 in both W&W packs. The
  self-only Divination cantrip uses the typed targetless `PriorIncantato`
  effect. Core reads prior spell resolutions from the saved event log, ignores
  prior Prior Incantato casts while selecting the three recent spells, records
  the revealed spell ID in the replay-checked resolution, and rejects a fourth
  consecutive cast without spending resources. The spellbook shows the catalog
  title or explains when the wand has no prior spell to reveal. The new optional
  event field defaults for older schema-11 saves; no mutable field or schema
  migration was needed. The runtime assumes one tracked wand per character.
  Academy 0.1.75 / embedded W&W 1.4-storyforge.83; standalone W&W
  1.4-storyforge.77. Academy .82-to-.83 checks exact prior fingerprints
  `aaed7f8b5707cbc6599601483df2b1e911fab4e923255d12d316b2a751e0623f` /
  `c28cd7797cd727f69b2943f45a5e0b9c2cb5ac4d9473582f777247373a251bab`;
  standalone .76-to-.77 patch compatibility is covered. Save schema 11 stays
  current. All 588 workspace tests pass; formatting, locked check, strict
  Clippy, strict Academy, embedded/standalone W&W, D&D 2014/2024 validation,
  and Academy doctor pass. Current doctor fingerprints are ruleset
  `a6cf164db8b88aa5716bd14396e10c2dfa2bcec908db818f004f04534beee47d` and
  campaign `3fc0108b8bb7177c22f1d1f179e5ceb066fa20affc34cc3bf76f2c47a30f6f8e`.
  Manual TUI checks for Prior Incantato and Reparifarge remain to be played.

- [x] Implement Reparifarge from W&W PDF page 85 in both W&W packs. The typed
  dispel effect now supports an optional required school, defaults it for old
  event payloads, and rejects empty or contradictory filters. Reparifarge ends
  active Transfiguration spell conditions on the duel opponent within 90 feet;
  source-level checks and slot upcasting reuse the replay-checked dispel flow.
  Object targets and non-condition magical effects remain outside the
  one-opponent duel model. No gameplay save field or schema migration was added.
  Academy 0.1.76 / embedded W&W 1.4-storyforge.84; standalone W&W
  1.4-storyforge.78. Academy .83-to-.84 checks the exact prior ruleset and
  campaign fingerprints; standalone .77-to-.78 patch compatibility is covered.
  All 595 workspace tests, formatting, locked check, strict Clippy, strict
  Academy/embedded/standalone W&W and D&D 2014/2024 validation, and Academy
  doctor pass. Manual spellbook targeting and save/resume remain to be played.

- [x] Implement the supported Tarantallegra duel behavior from W&W PDF page 87
  in both W&W packs. Its 60-foot ranged attack applies a ten-round condition
  while concentrating. The condition grants Advantage to attacks against the
  target and imposes Disadvantage on its attacks and Dexterity saves. A target
  spends its action on a Wisdom save against the captured spell DC; this duel's
  opponent always takes that option and forfeits its attack. A successful save
  ends the condition; no free end-of-turn save is rolled. Forced dance movement
  remains unmodeled. All three Casting Styles can learn the spell. Save schema
  11 remains current; older condition payloads default the new action timing.
  Academy 0.1.78 / embedded W&W 1.4-storyforge.86; standalone W&W
  1.4-storyforge.80. Academy .85-to-.86 uses exact predecessor fingerprints;
  standalone .79-to-.80 patch compatibility passes. All 601 workspace tests,
  formatting, locked check, strict Clippy, strict Academy/embedded/standalone
  W&W and D&D 2014/2024 validation, and Academy doctor pass. Doctor fingerprints
  are ruleset `367b708b89673ff652b626b389cee6d6f40e5fc4239daffc3985824a727d5159`
  and campaign `6d006d76935af06980f55b257a059058e1709fc6c934c090e30c9ac3a3307d5c`.
  Manual spellbook cast, condition, and save/resume check remains pending.

- [x] Implement Slugulus Eructo's supported 60-foot ranged spell attack, 3d8
  psychic hit, and +1d8-per-slot upcasting from W&W PDF page 87 in both W&W
  packs. All three Casting Styles grant the spell. The exhaustion follow-up
  below adds the opponent's one-level-on-hit effect and five-level cap; the
  one-round slug-vomiting status and verbal-casting interruption save remain
  unsupported. Save schema 11 remains current.
  Academy 0.1.79 / embedded W&W 1.4-storyforge.87; standalone W&W
  1.4-storyforge.81. Academy .86-to-.87 exact migration and standalone
  .80-to-.81 patch compatibility pass. All 604 workspace tests, formatting,
  locked check, strict Clippy, strict Academy/embedded/standalone W&W and
  D&D 2014/2024 validation, and Academy doctor pass. Doctor fingerprints are
  ruleset `dcb576f7ccd6e27c499059fb9c83434bb14db0138c4635c00fb3824c8c106671`
  and campaign `cfe250a73eb3704adb59ce5cbe5e7344ff61cbabe9a088eeb4bcab9f14f288eb`.
  Manual spellbook attack, upcast, and save/resume check remains pending.

- [x] Extend Slugulus Eructo's supported effects with a replay-checked
  opponent exhaustion count. A successful hit adds one level up to five, and
  the duel panel displays the count. The counter is opponent-only and scoped
  to the duel; exhaustion penalties and carryover, slug-vomiting status, and
  the verbal-casting interruption save remain open. New combat state defaults
  to zero for older saves; schema 11 remains current. Academy .90-to-.91
  migration checks prior ruleset/campaign fingerprints
  `c3df4493474ae1ca2c32e5a2112161d41f32ec40c3db7403b78909c93f99e326` /
  `628746ad46dc81327bcc297206beeae3aefd3d9b56f28acbbbe8aa75e6879be2`;
  standalone W&W .84-to-.85 compatibility passes. Hit, miss, cap, forged
  replay, legacy combat payload, pack, and save migration checks pass. Current
  Academy is 0.1.83 / embedded W&W 1.4-storyforge.91 and standalone W&W is
  1.4-storyforge.85. All 628 workspace tests and strict verification pass;
  doctor fingerprints are ruleset
  `09a59fd043619b8f4db0e91f53f5d4a5c57abbecf75fcb678a1948e0366bf732` and
  campaign `974c46a2d7bd33326b3433619b1b1c5cb93735e42ef74f634993e31eaa2e207c`.
  Manual attack, exhaustion display, upcast, and save/resume checks remain
  pending.

- [x] Apply Slugulus Eructo's one-round slug-vomiting condition on a successful
  hit in both W&W packs. The condition is recorded in the typed hit batch and
  the duel log names it; the one-opponent duel consumes its round during the
  opponent response. The Constitution interruption save remains unsupported
  until duel opponents can cast spells. Academy .91-to-.92 migration checks
  exact predecessor ruleset/campaign fingerprints
  `09a59fd043619b8f4db0e91f53f5d4a5c57abbecf75fcb678a1948e0366bf732` /
  `974c46a2d7bd33326b3433619b1b1c5cb93735e42ef74f634993e31eaa2e207c`;
  standalone W&W .85-to-.86 compatibility passes. Save schema 11 remains
  current. Slugulus content, hit/miss condition, condition log, and exact save
  migration tests pass. Academy 0.1.84 / embedded W&W 1.4-storyforge.92;
  standalone W&W 1.4-storyforge.86. Doctor fingerprints are ruleset
  `c37dc738b39f91ba158c2314e036b94e0b42c0a5c32a65bf3105345900a3b09f` and
  campaign `bce99954a1533ed8b94d6f2553ad89bfed62f426e27ef1405551b27654dfca22`.
  Manual spell cast, hit/miss, one-round status log, upcast, and save/resume
  checks remain pending.

- [x] Implement Stupefy's optional beast target from W&W PDF page 87 in both
  W&W catalogs. A beast becomes a valid target at slot 4; its Unconscious
  duration is 100 rounds at slot 4, 600 rounds at slot 5, and 4,800 rounds at
  slot 6+. Beings retain their original 100/600/4,800-round progression at
  slots 2/3/4+. Typed target-specific condition durations replace earlier
  upcast durations for the matching creature and are revalidated during event
  replay. The spellbook preview exposes the beast duration. Old condition
  effects default to an empty override list; save schema 11 remains current.
  Academy 0.1.80 / embedded W&W 1.4-storyforge.88; standalone W&W
  1.4-storyforge.82. Academy .87-to-.88 checks the exact preceding ruleset and
  campaign fingerprints; standalone .81-to-.82 patch compatibility passes.
  All 607 workspace tests, formatting, locked check, strict Clippy, strict
  Academy/embedded/standalone W&W and D&D 2014/2024 validation, and Academy
  doctor pass. Doctor fingerprints are ruleset
  `af9336e514d14a76da0d631ecf25977174996df343b2b55f661190f506ee1b33` and
  campaign `d239ca298e80c4dac2c2e739003d0e57eae7e6bed1d88ef7604f445c6bb4060a`.
  Manual isolated 80x24 follow-up (2026-12-02): a slot-2 attempt against a Beast produced no cast event and preserved its slot; a slot-4 Stupefy cast applied the 100-round Unconscious condition. After the opponent response, 99 rounds remained; quit/relaunch restored the condition and slot use. Remaining checks: beings at slots 2/3/4, beast slots 3/5/6, and selected-target duration preview.

Phase 6 / Guide 13 remains active toward Guide 23 / Phase 23 / version
`1.23.1`; do not start npm/npx packaging.

- [x] Complete the typed Prone movement slice used by Locomotor Wibbly,
  Locomotor Mortis, and Deprimo in the W&W packs. Prone persists until standing;
  its tagged attack rules grant Advantage against it within 5 feet and
  Disadvantage farther away, while its own attacks have Disadvantage. Crawling
  costs double movement, standing spends half the creature's speed rounded up,
  and remaining movement can be split across moves. Exact movement costs and
  the new stand-up event replay; older move events retain their full-budget
  behavior. Defaulted save/event fields keep schema 11. Academy .80-to-.81
  checks prior ruleset fingerprint `d239ca298e80c4dac2c2e739003d0e57eae7e6bed1d88ef7604f445c6bb4060a`
  and campaign fingerprint `af9336e514d14a76da0d631ecf25977174996df343b2b55f661190f506ee1b33`;
  standalone W&W .82-to-.83 patch compatibility passes. All 620 workspace
  tests, formatting, locked check, strict Clippy, strict Academy/embedded/
  standalone W&W and D&D 2014/2024 validation, and Academy doctor pass.
  Doctor fingerprints are ruleset
  `708b959798ed2221645f4e764fce5db474c545b352ee1e3eebda66c631fcffc9` and
  campaign `9313bf1515733e1d10be2c523f9df05774ea05e8c10fbfa1a17bdc8e5b5eebe6`.
  Manual TUI/save-resume checks remain pending.

- [x] Reconcile both W&W pack descriptions with the implemented Prone rules.
  Locomotor Mortis no longer describes Prone as one-round or says stand-up and
  distance modifiers are absent. The Prone condition now names its supported
  one-opponent rules and discloses missing attack-type, close-range, terrain,
  and multi-combatant behavior; Deprimo's success text explicitly avoids Prone.
  Academy .81-to-.82 checks exact prior ruleset/campaign fingerprints
  `708b959798ed2221645f4e764fce5db474c545b352ee1e3eebda66c631fcffc9` /
  `9313bf1515733e1d10be2c523f9df05774ea05e8c10fbfa1a17bdc8e5b5eebe6`;
  standalone W&W .83-to-.84 compatibility passes. Save schema 11 is unchanged.
  All 623 workspace tests and strict validation pass. Current doctor fingerprints
  are ruleset `c3df4493474ae1ca2c32e5a2112161d41f32ec40c3db7403b78909c93f99e326`
  and campaign `628746ad46dc81327bcc297206beeae3aefd3d9b56f28acbbbe8aa75e6879be2`.
  Manual spell and movement playtesting remains pending.

- [x] Implement Diffindo's creature-target size growth from W&W PDF page 70 in
  both W&W catalogs. The typed target policy begins at Medium for a 1st-level
  slot, increases the maximum creature size by one category per slot level
  above 1st, and caps at Gargantuan. It requires a visible opponent with known
  size within 30 feet; a missing or oversized target is rejected before slot
  or RNG changes. The spellbook preview follows the selected slot's maximum
  size; its integration test covers rejection followed by a successful 2nd-
  level cast. Slot-upcast validation is replayed from the spell catalog.
  Treating cube growth as size-category steps is an explicit implementation
  convention. Multiple targets, objects, and ending Incarcerous remain outside
  the current duel. No save schema change was required. Academy .92-to-.93
  checks exact prior ruleset/campaign fingerprints
  `c37dc738b39f91ba158c2314e036b94e0b42c0a5c32a65bf3105345900a3b09f` /
  `bce99954a1533ed8b94d6f2553ad89bfed62f426e27ef1405551b27654dfca22`;
  standalone W&W .86-to-.87 compatibility is covered. All 635 workspace tests,
  formatting, locked check, strict Clippy, strict Academy/embedded/standalone
  W&W, D&D 2014/2024 validation, and Academy doctor pass. Current doctor
  fingerprints are ruleset
  `17ff4684fc9500ecf19d3725831e0a5415d96f9cc31b01c8195ad029fd2682d0` and
  campaign `79649f49dd89bebaddcff03799676ecbcd2a3adb55a2fc62723ed4ecc70f8874`.
  Manual TUI slot-size and save/resume playtesting remains pending.

- [x] Implement Diffindo's Incarcerous counterspell clause from W&W PDF page
  70 in both W&W catalogs. Diffindo removes the modeled
  `ww.condition.incarcerous` marker after resolving its Dexterity save and
  damage. Event replay checks the prior and current condition snapshots; a
  TUI spellbook test confirms the marker disappears during a successful cast.
  The source's Incarcerous spell entry and full binding behavior are not
  modeled, so this only clears the marker. Save schema 11 remains current.
  Academy .93-to-.94 requires exact predecessor fingerprints
  `17ff4684fc9500ecf19d3725831e0a5415d96f9cc31b01c8195ad029fd2682d0` /
  `79649f49dd89bebaddcff03799676ecbcd2a3adb55a2fc62723ed4ecc70f8874`;
  standalone W&W .87-to-.88 patch compatibility passes. All 637 workspace
  tests, formatting, locked check, strict Clippy, strict Academy/embedded/
  standalone W&W and D&D 2014/2024 validation, and Academy doctor pass.
  Current doctor fingerprints are ruleset
  `b241d607b5796c3559cc060609693754df3f2a0666ea78847e8bfdbe05c6e807` and
  campaign `357ae5ee839033ac2f69ef1239ed43347e33b0079c37d01f85f0df52ee5820da`.
  Manual TUI counterspell and save/resume checks remain pending.

- [x] Implement Incarcerous from W&W PDF page 78 in both W&W catalogs. All
  three Casting Styles can select this 2nd-level Transfiguration spell when
  their progression allows it. A visible creature within 30 feet makes a
  Strength save; failure applies the existing `ww.condition.incarcerous` for
  14,400 duel rounds (24 hours). The condition stops movement, grants Advantage
  to attacks against the target, and gives its attacks and Dexterity saves
  Disadvantage. Diffindo ends it. Ritual casting, anchoring against external
  movement, and targets outside the one-opponent duel remain unsupported.
  No save fields changed; schema 11 remains current. Academy .94-to-.95 checks
  exact prior fingerprints
  `b241d607b5796c3559cc060609693754df3f2a0666ea78847e8bfdbe05c6e807` /
  `357ae5ee839033ac2f69ef1239ed43347e33b0079c37d01f85f0df52ee5820da`;
  standalone W&W .88-to-.89 patch compatibility passes. All 641 workspace
  tests, formatting, locked check, strict Clippy, strict Academy and embedded/
  standalone W&W validation, strict D&D 2014/2024 validation, and Academy
  doctor pass. Current doctor fingerprints are ruleset
  `6d675514596cf9574cf6b3537fa26e177507f790ceb5343d1a5e3dd39e90ed94` and
  campaign `7eece12703558520a852e6d29501a93e57e9114c9c36829129aed243c7ce67cd`.
  The TUI integration test covers the failed save, restrained response, and
  save/resume. `scripts/prepare-incarcerous-playtest.ps1` now prepares an
  isolated Academy save with a configurable Strength modifier. Strict pack
  validation and doctor pass. Transcript play confirms both Strength-save
  outcomes; a failed save applies the condition, an enemy attack uses
  Disadvantage, and a resumed save retains the condition. Diffindo then rolls
  its Dexterity save with Disadvantage and removes the condition. A guaranteed
  successful save spends the slot without applying the condition. Live
  interactive 80x24 keyboard play remains pending.

- [x] Implement Tarantallegra's source-described movement cost in the supported
  one-opponent duel. The typed `dancing_in_place` condition tag makes the
  opponent spend its configured movement once through the end of the caster's
  next turn without changing separation; a separate one-round condition and
  replay-checked `CombatMoved` event record the cost, and the TUI log says the
  opponent danced in place. Encounters without authored movement still omit
  movement events. No saved field changed, so schema 11 remains current.
  Academy 0.1.88 / embedded W&W 1.4-storyforge.96 checks the exact .95
  predecessor ruleset/campaign fingerprints
  `d3f1880dac36be0f3633b089eb5acf06a24a830e20222943c1a195ba3aa923ff` /
  `bbda273cad60dc1e855accac894310a3e0d0ca15d4ca3d9c6a65b6cb50496985`;
  standalone W&W 1.4-storyforge.90 accepts the adjacent .89 patch. All 645
  workspace tests, fmt, locked check, strict Clippy, strict Academy/embedded/
  standalone W&W and D&D 2014/2024 validation, and Academy doctor pass.
  Doctor fingerprints are ruleset
  `6d675514596cf9574cf6b3537fa26e177507f790ceb5343d1a5e3dd39e90ed94` and
  campaign `7eece12703558520a852e6d29501a93e57e9114c9c36829129aed243c7ce67cd`.
  `scripts/prepare-tarantallegra-playtest.ps1` prepares a movement-configured
  Academy duel with deterministic hit and Wisdom-save outcomes. Strict pack
  validation and doctor pass. Transcript play logs 30 feet spent at unchanged
  separation, then one failed Wisdom save that spends the opponent's action
  without an attack. The one-round dance marker expires; after resume the
  longer condition remains, and later responses do not spend movement again.
  A guaranteed successful Wisdom save also ends the condition. Live
  interactive 80x24 keyboard play remains pending.

- [x] Implement Impedimenta from W&W PDF page 77 in both W&W catalogs. A
  failed Wisdom save applies the condition for up to 1 minute: half speed,
  -2 AC, and -2 Dexterity saves, with another Wisdom save at the end of each
  target turn. Typed conditions support signed AC and ability-save modifiers;
  validation rejects unknown save ability IDs. Reactions and the source's
  delayed one-action spell roll remain unsupported by the duel runtime. The
  condition uses existing active-condition save state, so save schema 11 stays
  current. Academy 0.1.89 / embedded W&W 1.4-storyforge.97 checks exact .96
  predecessor fingerprints
  `6d675514596cf9574cf6b3537fa26e177507f790ceb5343d1a5e3dd39e90ed94` /
  `7eece12703558520a852e6d29501a93e57e9114c9c36829129aed243c7ce67cd`;
  standalone W&W 1.4-storyforge.91 accepts the adjacent .90 patch. All 649
  workspace tests, formatting, locked check, strict Clippy, Academy, W&W, D&D
  2014/2024 validation, and Academy doctor pass. Doctor fingerprints are
  `a73119ba0802691eab3ad876894298adfd28850c6d6d74a5ec5ed809eb1d6c28` /
  `cfd10b95841ad34724c580fe521c8a1d07d21a3b54c0f0a0b78a0166f3c95193`.
  `scripts/prepare-impedimenta-playtest.ps1` prepares an isolated duel with a
  configurable Wisdom modifier. Strict Academy validation and doctor pass.
  Failure transcript play records the initial failed Wisdom save and a second
  end-of-turn save after the opponent response; the condition remains active
  across resume and after another failed end-of-turn save. The signed AC
  modifier is visible as target AC 10 from 12. A successful initial save
  spends the third-level slot without applying the condition. Successful
  end-of-turn removal and live interactive 80x24 keyboard play remain pending.

- [x] Implement Infirma Cerebra from W&W PDF page 78 in both W&W catalogs.
  The curse cantrip uses a ranged spell attack, 1d6 psychic damage with
  character-level scaling at 5/11/17, and a typed d4 penalty on the target's
  first modeled saving throw before the caster's next turn ends. The penalty
  condition is consumed by the first applicable save, is recorded in spell
  applications and condition-save events, and is validated during replay.
  The two-round condition duration represents that window in the current
  player-action/opponent-response duel model. No persistent save field changed;
  schema 11 remains current. Academy 0.1.90 / embedded W&W 1.4-storyforge.98
  accepts exact .97 saves with predecessor fingerprints
  `a73119ba0802691eab3ad876894298adfd28850c6d6d74a5ec5ed809eb1d6c28` /
  `cfd10b95841ad34724c580fe521c8a1d07d21a3b54c0f0a0b78a0166f3c95193`;
  standalone W&W 1.4-storyforge.92 accepts adjacent .91 saves. All 653
  workspace tests, formatting, locked check, strict Clippy, strict Academy,
  W&W, D&D 2014/2024 validation, and Academy doctor pass. Current doctor
  fingerprints are ruleset
  `6092361b331fa0857bffb36b44f411b6c5a20198643eefdea364efd5e807650d` and
  campaign
  `c694e2321ed573c888801741f415993fbe624fa467b417d54d5f86081994df4f`.
  `scripts/prepare-infirma-cerebra-playtest.ps1` prepares hit and miss cases
  while retaining Incarcerous as a follow-up saving-throw spell. Strict
  Academy validation and doctor pass. The level-five hit transcript deals two
  d6s and applies Infirma Cerebra; after resume, the Incarcerous Strength save
  records a separate d4 penalty and consumes the condition. The next save has
  no penalty. The AC-30 fixture misses without applying the condition. Level
  11/17 scaling and live interactive 80x24 keyboard play remain pending.

- [x] Implement Obscuro from W&W PDF page 82 in both W&W catalogs. A visible
  creature within 60 feet makes a Dexterity save; failure blinds it until
  dispelled. The typed condition grants Advantage to attacks against the
  target and Disadvantage to its attacks. Its next opponent response spends
  the action to remove the blindfold and skips the attack. The replay-checked
  removal event verifies the exact condition snapshots and title; the
  `until_dispelled` preserves the condition across round countdown; its
  separate `action_removable` tag allows the opponent to spend an action to
  remove it. Finite action-removable conditions still count down. Ritual
  casting and targets outside the one-opponent duel remain unsupported. No
  persistent save field changed; schema 11 remains current. Academy 0.1.91 /
  embedded W&W 1.4-storyforge.99 accepts exact .98 saves with predecessor
  fingerprints
  `6092361b331fa0857bffb36b44f411b6c5a20198643eefdea364efd5e807650d` /
  `c694e2321ed573c888801741f415993fbe624fa467b417d54d5f86081994df4f`;
  standalone W&W 1.4-storyforge.93 accepts adjacent .92 saves. All 658
  workspace tests, formatting, locked check, strict Clippy, strict Academy,
  W&W, D&D 2014/2024 validation, and Academy doctor pass. Current doctor
  fingerprints are ruleset
  `93930bf8db09cd73a75a6aa4d90eb2ed0b610ba55c70b180ebf51fe074391e8b` and
  campaign
  `d44dc6eab7d51bddf6281c34d6409be183fb0e83f37d57de7fe584253bfe6d9a`.
  Focused content, core replay, TUI log, and both save-migration tests pass.
  `scripts/prepare-obscuro-playtest.ps1` prepares an isolated duel with
  configurable Dexterity saves. Strict Academy validation and doctor pass.
  Failure transcript play logs Obscuro Blindfold, then spends the opponent's
  response removing it without an attack. A successful save applies no
  condition and the opponent attack resolves. The same action batch removes a
  failed-save blindfold before another attack can exercise its modifiers.
  Live interactive 80x24 keyboard review remains pending.

- [x] Implement Colloshoo from W&W PDF page 68 in both W&W catalogs. A visible
  creature wearing shoes within 90 feet makes a Dexterity save; failure applies
  Restrained for up to 1 minute, and failure by 5 or more also applies Prone.
  The opponent may make a configured Strength check against the original caster
  save DC to remove its shoes, or spend its action taking them off when no
  modifier is authored. Shoe status is explicit: unknown or unshod opponents
  cannot be targeted. The one-opponent duel does not target the player or
  noncombat creatures. Finite action-removable effects count down; the new
  `until_dispelled` tag separately preserves Obscuro. The optional opponent
  shoe field defaults to unknown in old saves, so schema 11 remains current.
  Academy 0.1.92 / embedded W&W 1.4-storyforge.100 accepts exact .99 saves with
  predecessor fingerprints
  `56f58aa6b1e9c62ad213b515254c39daf4901d70dfa80479bf75a77374f57301` /
  `4b1a64cc3eed6d82d4acdc552242eebcb0cd5e1ae8c8edbd69ccf53de7dd9ea7`;
  standalone W&W 1.4-storyforge.94 accepts adjacent .93 saves. Current doctor
  fingerprints are ruleset
  `e5cec6d5c416683c43f3534b8985ee68cee0835ac81e946494b467569ee88339` and
  campaign
  `f14777b7c7d57784eeaa822066965c7e8d7b1d06a99fe1690021fa331f0e0040`.
  All 665 workspace tests, formatting, locked check, strict Clippy, strict
  Academy and standalone W&W validation, D&D 2014/2024 validation, and Academy
  doctor pass. `scripts/prepare-colloshoo-playtest.ps1` now creates shoe-wearing
  duel targets and configurable Dexterity and Strength-check outcomes. Strict
  validation and doctor pass for the failed-save, successful-save, successful
  escape-check, and action-removal fixtures. Transcript play records a Dexterity
  total of -2 against DC 10; failure by 12 applies Colloshoo and Prone. The
  configured failed Strength check spends the opponent's response without an
  attack; both conditions survive quit/resume, with restraint at 9 rounds. A
  successful Strength check removes Colloshoo, while the no-check route removes
  it by action. A successful Dexterity save applies no condition and the
  opponent attack resolves. Live interactive 80x24 keyboard review remains
  pending.

- [x] Implement Healing School's Accelerated Recovery feature from W&W PDF
  page 22 in both W&W catalogs. The typed `BonusSpellHealing` feature effect
  adds `2 + effective spell level` to healing from 1st-level-or-higher spells.
  Core applies the feature to ordinary and ability-based healing and recomputes
  the modifier during event replay. Content validation restricts the passive
  to atomic features and bounds its spell level and maximum bonus. Save schema
  11 remains current. Academy `.100` to `.101` requires the exact previous
  ruleset/campaign fingerprints `e5cec6d5c416683c43f3534b8985ee68cee0835ac81e946494b467569ee88339` /
  `f14777b7c7d57784eeaa822066965c7e8d7b1d06a99fe1690021fa331f0e0040`;
  standalone W&W `.94` to `.95` accepts adjacent patch saves. All 670 workspace
  tests, formatting, locked check, strict Clippy, Academy and standalone W&W
  validation, D&D 2014/2024 validation, and Academy doctor pass. Current doctor
  fingerprints are ruleset `851362778b8c241aa12b1e00d893569cbce9e2e875ca69f3743109b2c9281e19`
  and campaign `d32edbc76df1b937d62d52b2312fa53934ea361630994bb40d7158dea0f26a0a`.
  Transcript terminal playtesting (2026-12-31) is verified with
  `scripts/prepare-accelerated-recovery-playtest.ps1`. Strict validation and
  doctor pass on the isolated fixture. The level-six Healing School choice
  records Accelerated Recovery. At 120x30, a 3rd-level Incendio wounds the
  partner from 40 to 24 HP; 1st-level Episkey records `2d4 + 3` and heals
  24 to 30, while 2nd-level Episkey records `3d4 + 4` and heals 24 to 32. A
  full-HP cast records the +3 modifier while keeping 40/40 HP. Quit and resume
  restore round 2, the 30-HP partner, and Episkey in the spellbook. The focused
  transcript diagnostic test passes. Live interactive 80x24 keyboard review
  remains open.

- [x] Implement Monster Hunting's passive tracking and recall advantages from
  W&W PDF page 25 in both W&W catalogs. Typed `TrackHuntedCreature` and
  `RecallHuntedCreature` scene-check tags grant Advantage to Wisdom tracking
  checks and Intelligence recall checks for a Hunted creature. Core applies
  the corresponding feature effect only to the matching ability and tag.
  Follow-up Phase 5.3 work added authored track study, automatic identification,
  persistent Hunted state, direction and distance sensing, and Keen Mind
  Memories recall. The isolated 80×24 route and save/resume are recorded in
  `phase-05.3.md` and the review ledger. A 2026-12-31 transcript rerun confirmed
  Advantage on the Wisdom tracking and Intelligence recall checks, the
  northeast 20-foot observation, and the ten-minute study event. No persistent
  save field changed in the original feature slice; schema 11 was current at
  that time. Academy `.104` to
  `.105` accepts exact prior ruleset/campaign fingerprints
  `088e23a36e72984c6c505fa343327281da8fa084354def13bcb4a789fc2972cc` /
  `f838b973e2d981b516bdce27aefe60e7700d548d6868db6a026f1f56980f4d44`;
  standalone W&W `.98` to `.99` accepts adjacent patch saves. All 683 workspace
  tests, formatting, locked check, strict Clippy, strict Academy/W&W, D&D
  2014/2024 validation, and Academy doctor pass. At that milestone, doctor
  fingerprints were ruleset
  `9d33849686af1e4cb42b86299c83e57e0a50ddf405211ce7d5078a29b066d11a`
  and campaign `352871df58ff16cfdc02f8d1d6454e4f8f5feb21d35d0c1951e77b0cbb05ed44`.
  Strict validation of the isolated Academy fixture reports zero warnings or
  errors, and `doctor` reports `ok`. No new D&D source material was used.

- [x] Implement Charms' level-6 Target Practice from W&W PDF page 17 in both
  W&W catalogs. The typed `BonusHalfDexterityToSpellAttack` effect adds half
  the caster's Dexterity modifier, rounded up, to spell attack rolls. Core
  recomputes the bonus during replay; spell save DCs and weapon attacks remain
  on their existing formulas. Content validation restricts the passive to
  atomic features. No persistent field changed in this feature slice; schema
  11 was current at the time. Academy `.101` to `.102` requires exact
  predecessor fingerprints
  `851362778b8c241aa12b1e00d893569cbce9e2e875ca69f3743109b2c9281e19` /
  `d32edbc76df1b937d62d52b2312fa53934ea361630994bb40d7158dea0f26a0a`;
  standalone W&W `.95` to `.96` accepts adjacent patch saves. The Academy
  migration/resume test preserves character state. All 674 workspace tests,
  formatting, locked check, strict Clippy, strict Academy and W&W, D&D
  2014/2024 validation, and Academy doctor pass. At that milestone, doctor
  fingerprints were ruleset
  `99c7c3aa0e2770fc92b11268ff99dab37841458ddce738d0045c8999d5d7c7b9`
  and campaign `5ad6dc950d2427bd2e3c584341f5c9e00e031800674f5c3131fe8d189489e5b2`.
  Transcript playtesting (2026-12-31) uses
  `scripts/prepare-target-practice-playtest.ps1`. With the feature absent, the
  level-five Devicto attack modifier is +2. In the isolated feature fixture,
  Dexterity 16 grants +2 and raises the modifier to +4; the recorded attack is
  22 vs AC 12. After quit/resume, the character sheet still shows Target
  Practice and Dexterity +3. Strict validation reports zero warnings and
  errors; `doctor` reports `ok`. The fixture seeds the feature directly, so
  level-up selection is not covered. Live interactive keyboard review remains
  open.

- [x] Implement Healing School's level-10 Phoenix Song from W&W PDF page 22
  in both W&W catalogs. It grants Persuasion proficiency and Advantage on
  Charisma checks tagged `EasePain` or `MaintainComposure`. Scene check tags
  are typed and default empty when loading older content. The engine combines
  this Advantage with existing check mode, including cancellation by
  Disadvantage. Content validation rejects empty or duplicate effect tags and
  restricts the passive to atomic features. No persistent save field changed
  in this feature slice; schema 11 was current at the time. Academy `.102` to
  `.103` requires exact prior
  fingerprints `99c7c3aa0e2770fc92b11268ff99dab37841458ddce738d0045c8999d5d7c7b9`
  / `5ad6dc950d2427bd2e3c584341f5c9e00e031800674f5c3131fe8d189489e5b2`;
  standalone W&W `.96` to `.97` accepts adjacent patch saves. The migration
  test preserves and resumes the character, and rejects mismatched fingerprints.
  All 677 workspace tests, formatting, locked check, strict Clippy, strict
  Academy, standalone W&W, D&D 2014 and 2024 validation, and Academy doctor
  pass. At that milestone, doctor fingerprints were ruleset
  `c90a9ff5bb6f78435ee41cd0e87c20c56505cce80c37e2a387f29aeb31a225df` and
  campaign `dbe7acab5fa03f90102a869b4686c04fc579d835b3e9f42ad3d7db3ef6e79dda`.
  Transcript playtesting (2026-12-31) uses
  `scripts/prepare-phoenix-song-playtest.ps1`, which offers both tagged checks,
  a tagged check with Disadvantage, and an untagged Persuasion comparison. In
  the feature fixture Persuasion is +2, both tags roll with Advantage, and the
  Disadvantage case resolves as Normal. The untagged check is Normal; the
  no-feature baseline leaves Persuasion at -1 and shows no tag Advantage. After
  quit/resume, the sheet shows Persuasion +2 and Phoenix Song. The focused core
  test passes, strict validation reports zero warnings and errors, and `doctor`
  reports `ok` for both fixtures. The fixture seeds the feature and its
  proficiency directly; level-up selection and live interactive keyboard
  review remain open. Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 /
  version `1.23.1`. npm/npx remains out of scope.

- [x] Implement Magizoology's Folio Bruti in both W&W catalogs. The typed
  `AddAbilityModifierToProficientSkillCheck` passive adds Intelligence to an
  ability check only when it names Magical Creatures and the character is
  proficient. The check retains its normal ability modifier and proficiency
  bonus. Content validation checks skill references and keeps the effect on
  atomic features. No persistent save field changed, so this feature required no
  save migration. At the implementation milestone, schema 11 was current and
  Academy `.103` to `.104` accepted only the exact previous ruleset/campaign
  fingerprints
  `c90a9ff5bb6f78435ee41cd0e87c20c56505cce80c37e2a387f29aeb31a225df`
  / `dbe7acab5fa03f90102a869b4686c04fc579d835b3e9f42ad3d7db3ef6e79dda`;
  standalone W&W `.97` to `.98` accepts adjacent patch saves. Focused core,
  content, and migration tests pass. All 680 workspace tests, formatting,
  locked check, strict Clippy, strict Academy and W&W validation, strict D&D
  2014/2024 validation, and Academy doctor passed at that milestone. The
  implementation-milestone doctor fingerprints were ruleset
  `088e23a36e72984c6c505fa343327281da8fa084354def13bcb4a789fc2972cc`
  and campaign `f838b973e2d981b516bdce27aefe60e7700d548d6868db6a026f1f56980f4d44`.
  On 2026-12-31, a deterministic transcript fixture checked proficient
  Intelligence and Wisdom (Magical Creatures) rolls, a proficient Investigation
  control, and an untrained Magical Creatures variant. With Folio Bruti the
  modifiers were +7, +4, and +5; without it they were +5, +2, and +5; without
  Magical Creatures proficiency they were +2 and -1. Quit/resume retained the
  feature and the character sheet showed Folio Bruti. The focused core test
  passed; strict validation reported zero warnings/errors and `doctor` reported
  `ok` for all three fixtures. The feature and proficiencies are seeded directly
  in disposable saves, so normal level-up selection and live interactive
  keyboard review remain open.


- [x] Implement Jinxes' Dark Traces from W&W PDF page 18 in both W&W packs.
  The typed `GrantSkillCheckAdvantage` passive covers Investigation, Insight,
  and Perception checks with the `DetectDarkMagic` or `DetectDarkWizard` tag.
  Core requires both a listed skill and a matching situation tag. Content
  validation checks skill references, rejects empty or duplicate skills/tags,
  and restricts the passive to atomic features. The tags rely on authored
  content to identify the situation. No persistent save field changed. At the
  implementation milestone, schema 11 was current and Academy `.105` to `.106`
  accepted exact previous
  ruleset/campaign fingerprints
  `9d33849686af1e4cb42b86299c83e57e0a50ddf405211ce7d5078a29b066d11a` /
  `352871df58ff16cfdc02f8d1d6454e4f8f5feb21d35d0c1951e77b0cbb05ed44`;
  standalone W&W `.99` to `.100` accepts adjacent patch saves. All 686 workspace
  tests, formatting, locked check, strict Clippy, strict Academy/W&W, D&D
  2014/2024 validation, and Academy doctor passed at that milestone. Its
  fingerprints were
  `8d054c5d6eca0a71a5c7def15a8c7c9a80dd0f352801a411c2dcacd86765b6c9` /
  `da7ac2821bf1ebb02cc33217a9e62dc05a7009f75377ef53c0f8ead1d9401896`.
  On 2026-12-31, a transcript fixture tested Investigation, Insight, and
  Perception checks tagged for Dark magic or a Dark wizard, plus wrong-skill
  and wrong-tag controls. The three matching checks used Advantage; both
  controls stayed Normal. Without Dark Traces, all five checks stayed Normal.
  Quit/resume retained the feature and showed it on the Character screen. The
  focused core test passed; strict validation reported zero warnings/errors and
  `doctor` reported `ok` for both fixtures. The feature is seeded directly in
  disposable saves, so normal level-up selection and live interactive keyboard
  review remain open.

- [x] Add Magizoology's level-10 Survivalist choices from W&W PDF page 25 to both packs. The level-up flow conditionally requires Herbology-or-Survival proficiency, then Expertise in a proficient skill; other level-10 features do not require these dependent picks. The focused TUI test `survivalist_level_up_requires_and_applies_its_skill_choices` checks the dependent choice and candidate filtering. Later Phase 5.3 work implemented and transcript-tested Survivalist travel through difficult terrain, watched-rest surprise protection, and low-face Hit Die rerolls. Shared group short-rest processing remains unsupported. The normal level-up flow for these picks still lacks a terminal transcript playcheck. Academy `.106` to `.107` and standalone W&W `.100` to `.101` compatibility passed at the implementation milestone; save schema 11 was unchanged then.

- [x] Add `VisibleBeingWithin` and the typed Caretaker effect to both W&W packs. Rennervate now targets a visible being within 10 feet; Caretaker permits a known Healing spell with that target policy to target a Beast within range. The core owns the check and the spellbook asks the core before offering an opponent target. Academy `.107` saves require their exact published fingerprints; standalone W&W `.101` accepts the adjacent `.102` patch. No save field changed; schema 11 remains current. All 695 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Doctor fingerprints are ruleset `5ca13e94cb8ca095b90c6e0b2757dca4784e4607c39a8aab8752aa43a5f43b97` / campaign `bb2bcd96aa7549116aff0e650f9d404ec3c1d669120380fac8bc09bcbf3d1041`. Manual TUI playtesting remains open.

- [x] Implement Anapneo's 30-foot stabilization for a downed living duel opponent in both W&W packs. A typed `Stabilize` application is replay-checked; new enemy damage to 0 HP leaves the encounter open, and a later Anapneo cast marks the opponent Stable before ending the duel as Victory. The spellbook offers it only for a downed living target within range and does not allow cycling to the caster. Optional serde-default life-state fields read old saves from HP; save schema 11 remains current. Academy `.112` to `.113` checks exact prior fingerprints `6722c088c3ef33fff0338737712353dbc4d5bdd4549040fab504aa682500a5cb` / `57ccd0c6128140bcfaabbd23a64eb2410c259cbe51732a589fc6d278bf153c11`; standalone `.106` to `.107` accepts adjacent patch saves. All 716 workspace tests, fmt, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, and Academy doctor pass. Current fingerprints are `ffa847a223c87c2577eda7dbac56f4808b58303ef97b4fe60ab72548d6d8c1ba` / `3aee006aa8ed55e599bf91b7db24774598f30697857de778dfded35cd121b8c2`. Manual TUI playtesting remains pending; player death saves are unsupported.

- [x] Implement Jinxes' Forceful Magic from W&W PDF page 18 in both W&W catalogs. The typed `BonusSpellDamageDice` passive adds the configured die to the first resolved damage roll in a cast; a shared area roll carries that bonus to all affected targets, while later multi-attacks do not receive a second bonus. Replay validates the bonus marker and recorded dice. Older damage snapshots default the new marker to empty, so save schema 11 remains current. Academy `.108` to `.109` checks exact prior fingerprints `5ca13e94cb8ca095b90c6e0b2757dca4784e4607c39a8aab8752aa43a5f43b97` / `bb2bcd96aa7549116aff0e650f9d404ec3c1d669120380fac8bc09bcbf3d1041`; standalone W&W `.102` to `.103` accepts only the adjacent patch. All 701 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Current doctor fingerprints are ruleset `3f53f4b0cd0e3aa64bae77bcb2a90c450a6dd6d56279043ddcbd7a88ff4fe31c` / campaign `c4bb13169234097b6d3430a0d42bdc48eb936525f22a134c774b590165acc25b`. Manual TUI playtesting remains open.

- [x] Implement Charms' Protective Enchantments from W&W PDF page 17 as typed `DoubleCharmAreaSize` in both W&W catalogs. A Charm sphere doubles its configured radius only when the character has the feature; unsupported area shapes and non-Charm spells are unchanged. Replay recomputes the radius and rejects forged geometry. No persistent field changed; save schema 11 remains current. Academy `.109` to `.110` accepts only exact predecessor fingerprints `3f53f4b0cd0e3aa64bae77bcb2a90c450a6dd6d56279043ddcbd7a88ff4fe31c` / `c4bb13169234097b6d3430a0d42bdc48eb936525f22a134c774b590165acc25b`; standalone W&W `.103` to `.104` accepts adjacent patch saves. All 704 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Current doctor fingerprints are ruleset `f1a81191d2ced9b080d0569815b383c57a3ed31965e14145a7ed8507c61417d9` / campaign `82557a49a1bbc686bee37e6d4f5645afca547b0a076f6a6d44e5320e6de27e8d`. Manual TUI playtesting remains open.

- [x] Implement Jinxes' Magical Adrenaline from readable W&W PDF page 18 in both W&W packs. Its typed feature effect grants uses equal to proficiency bonus. The duel bonus action rolls the character's class Hit Die plus Constitution modifier, spends one Hit Die and one feature use, caps healing at maximum HP, and validates every recorded snapshot on replay. The W&W Hit Dice pool has a maximum equal to total level and recovers half its maximum (minimum one) on a long rest; feature uses fully recover. The existing resource map stores spent values, so schema 11 remains compatible and old saves derive the new pools full. Both ruleset-configured character sheets expose Hit Dice. Academy `.110` to `.111` requires exact prior fingerprints `f1a81191d2ced9b080d0569815b383c57a3ed31965e14145a7ed8507c61417d9` / `82557a49a1bbc686bee37e6d4f5645afca547b0a076f6a6d44e5320e6de27e8d`; standalone W&W `.104` to `.105` accepts adjacent patch saves. Automated verification passes; manual TUI playtesting remains open.

- [x] Finish the W&W PDF page 74 Flipendo Prone rider in both W&W catalogs.
  A failed Strength save now applies `ww.condition.petrificus-prone` alongside
  the existing damage and modifier-scaled knockback; a successful save keeps
  its half-damage and five-foot push without Prone. The condition uses the
  existing stand-up action behavior in the duel. Academy `.111` to `.112`
  migration requires exact prior ruleset/campaign fingerprints
  `5c4b5b9b806f1a1240044dfc75ce79618052976ae8f3fc95e7606b66e6a29ce3` /
  `9dc19a419ebdc7f863c702603ccda7227de4c95cac57f997988dc77ddf584`;
  standalone `.105` to `.106` patch compatibility passes. Save schema 11 is
  unchanged. All 711 workspace tests pass; formatting, locked check, strict
  Clippy, strict Academy/W&W validation, and Academy doctor pass. Doctor
  fingerprints are ruleset `6722c088c3ef33fff0338737712353dbc4d5bdd4549040fab504aa682500a5cb`
  and campaign `57ccd0c6128140bcfaabbd23a64eb2410c259cbe51732a589fc6d278bf153c11`.
  Manual TUI cast, stand-up, and save/resume checks remain pending.


- [x] Refresh the Protego and Protego Maxima spell descriptions in both W&W
  packs so they match the implemented reaction window. Academy `.108` / embedded
  `.116` upgrades to `.109` / `.117` only with exact prior fingerprints
  `d9f84469354ee94b185acfaa54a7669f1b499aed016a9974dc8299515141a793` /
  `b78875aa0dbfc1d3aefbccd5266cc8d6310d35ed963aa74c67695a2a15c63066`;
  standalone `.110` to `.111` accepts the adjacent patch. Save schema 11 stays
  current. The full workspace test suite, formatting, locked check, strict
  Clippy, strict Academy/W&W validation, and doctor pass. Doctor fingerprints:
  ruleset `4230b27ae94a232c092e39fd592d05114fd6c7fdcf94ed63ce0c6956258f88bd` /
  campaign `5b371b5a60499bdebafcf45a859ab271185b3e18956e571281c448b21d2ae3da`.
  Manual selection/reassessment passed; decline and pending-save resume remain
  open.

- [x] Define and validate the content contract for an opponent hostile spell.
  The optional `DuelHostileSpellAction` records its ruleset spell, cast level,
  save DC, directly targeted combatants, and area members. Campaign validation
  checks the spell reference, level, unique two-combatant target membership,
  area facts, and enemy save modifiers required by the effect DSL. Older duel
  payloads load with no action; save schema 11 remains current. Core tests
  (289) and content tests (145) passed at the contract checkpoint. Pending-
  spell persistence and the read-only Spell Deflection eligibility query are
  now implemented, including cast-level slot/cantrip scaling. Enemy turns now
  resolve the supported authored spell plan once per duel and offer Spell
  Deflection when eligible. The TUI supports declining, deflecting without a
  redirect, and choosing a legal redirect target. Phase 6 remains active for
  unsupported hostile spell attack/caster-stat models and manual TUI review.
  Guide 13 remains active toward Phase 23 / Guide 23 / version `1.23.1`;
  npm/npx stays out of scope.

- [x] Add replayable automatic save success for Spell Deflection as an
  explicit no-roll application. Resolution selects the success branch without
  rolling a saving throw or consuming a one-use save penalty. Replay verifies
  the explicit caster DC and the internal designated target, and rejects a
  forged DC or unauthorized application without mutation. RON round-trip and
  RNG/penalty-preservation tests pass. The pending hostile spell flow now uses
  this result when the player deflects a save-based spell without redirecting.
  Spell Deflection spends the configured cost and replay checks the resource
  snapshots and applications. No persistent field or save schema changed;
  schema 11 remains current.

- [x] Expose a core Spell Deflection options query for pending hostile spells.
  It requires the active typed feature, a spell known to the character, player
  target/area membership, and enough configured Sorcery Points. It reports the
  cost, maximum range, legal redirect choices, and whether the spell has a
  saving throw by inspecting effects at the authored cast level, including
  slot upcasting and caster-level cantrip scaling. A no-save spell remains
  deflectable and has no effect on the player; automatic save success applies
  only when a save exists. Redirect choices exclude the opponent when already
  targeted/in the area or beyond range. The query is read-only: it does not
  spend points or resolve the spell. Focused coverage includes upcast and
  scaled-cantrip saves, invalid levels, and legacy caster-level defaulting.
  Save schema and content versions are unchanged.

- [x] Validate hostile spell target facts from the exact authored cast plan.
  Core exposes the documented `spell_effects_for_cast_level` API; content
  validation uses it to check area membership and opponent save modifiers
  after slot upcasting or cantrip scaling. A focused regression confirms an
  upcast-only area/save is not required at the base slot but is required when
  unlocked, and a cantrip save is required only at the configured caster
  level. No campaign content or version changed.

- [x] Resolve an authored hostile spell during the enemy turn and validate the
  replay event. Direct damage, conditions, saving throws, and the supported
  shared-damage area-save shape are applied once per duel. Runtime and replay
  use the same cast-level plan and target geometry checks; forged cast facts
  leave state unchanged. Ranged spell attacks and casting-modifier effects are
  supported when the encounter authors the required enemy statistics;
  cast-plan validation requires those values only when an active effect uses
  them.

- [x] Connect Spell Deflection to the pending hostile spell. The TUI can accept
  an automatic save success without spending save RNG, redirect the effect to
  an eligible creature within ten feet, suppress a no-save spell, or redirect
  that no-save spell. It spends twice the spell's cast level in Sorcery Points.
  Declining resolves the spell normally. Replay checks eligibility, target,
  effect applications, and exact resource snapshots; forged snapshots do not
  mutate state. Pending spell state blocks unrelated gameplay commands.

- [x] Validate saving throws for a creature that can receive a legal
  redirection. Campaign validation uses the active cast-level effect plan and
  requires opponent modifiers only when the opponent is in range and was not
  already in the spell's target set.

- [x] Implement Protego's low-level spell-attack ward from W&W PDF page 84.
  Protego's typed `LowLevelSpellAttackWard` condition tag blocks a hostile
  ranged spell attack when its effective cast level is no greater than half
  the protected character's proficiency bonus, rounded down. The ward is
  checked before attack or on-hit rolls; Protego Maxima does not carry the tag.
  A replayable application records the condition, spell level, and proficiency
  bonus; replay validates those values against the active condition and
  character. Redirected spells use their new target and are not blocked on the
  player. The combat log reports the ward result. Both W&W catalogs declare the
  typed tag, and Academy / embedded W&W / standalone W&W advance to
  `0.1.112` / `1.4-storyforge.120` / `1.4-storyforge.114`. Exact Academy
  `.119` fingerprints and adjacent standalone W&W patches remain save-compatible;
  schema 11 remains current. Focused core and TUI tests cover threshold edges,
  expired wards, redirected attacks, Protego Maxima exclusion, replay, forged
  snapshots, and the log line. Broader
  Phase 6 combat coverage and manual TUI review remain open.

- Automated TUI regression coverage renders the hostile spell reaction at
  80x24 and verifies that moving the selection to the decline choice scrolls
  that choice into view. This does not replace the manual reaction and
  save/resume review.

- [x] Cover an authored hostile spell plan that uses enemy casting statistics
  before expanding the supported effects. Sagittario-shaped on-hit damage and
  Depulso-shaped knockback use the encounter-authored casting modifier in
  resolution and replay; validation reports a missing modifier when required.
- [x] Manually play the hostile spell reaction at 80x24: confirm deflection,
  decline, redirection, Sorcery Point cost, and save/resume while the reaction
  prompt is open. In an isolated temporary campaign fixture, Incendio triggered
  automatic save success and half damage (9 rolled, 4 applied); deflecting
  Rictusempra without a redirect recorded no effect applications, while redirecting
  it at 10 feet recorded the enemy target. Both deflections spent 2 Sorcery Points.
  Declining at 30 feet resolved normally (attack roll 9 vs. AC 15; miss) and spent
  no points. Quitting and resuming with the reaction pending restored the prompt.
  The fixture temporarily made the level-3 feature available at level 1; shipped
  progression and production campaign data were unchanged.

- [x] Implement the W&W 2014 Grapple contest in the supported one-opponent
  duel. At five feet or less, a living opponent with known size no larger than
  Large can be grappled when the pack's Grappled condition opts into the
  `GrappleContest` tag. The player rolls Strength (Athletics), with proficiency
  and the typed Muggle Dueling Grapple bonus when applicable. The opponent
  contests using its authored Strength or Dexterity check. A successful
  contest applies the replay-checked, until-dispelled Grappled condition and
  stops opponent movement. On its turn, the opponent spends its action on a
  fresh escape contest against a fresh player Strength (Athletics) check; a
  tie keeps the grapple. Content validation requires Grappled,
  ActionRemovable, UntilDispelled, an escape ability, and stopped movement on
  the opt-in condition. Academy `.122` saves are accepted only with exact
  predecessor ruleset/campaign fingerprints; standalone `.116` and `.114`
  saves can upgrade to `.117`. No player-save field changed; schema 11 remains
  current. All 791 workspace tests, formatting, locked check, strict Clippy,
  strict Academy/W&W validation, doctor, and diff check pass.
  Player size is assumed Medium and free-hand availability is not modeled;
  disarm actions and broader duel geometry remain open.

- [x] Finish the manual Grapple edge checks in isolated 80x24 Academy copies.
  The initial-loss run forced the player to lose 7 vs. 139; it applied no
  Grappled condition, and the Rain Wraith's following attack missed (10 vs. AC
  12). The tied-escape run used disposable fixture seed 53, RNG counter 0, and
  opponent Strength modifier -4 at five feet: the player won 22 vs. 10, then
  the escape checks tied 10 vs. 10. The tie did not free the opponent; Grappled
  remained active in round 5 and still appeared after quit/relaunch. These
  fixture values only forced the deterministic outcomes. The earlier manual
  run also confirmed the action was hidden at 30 feet and appeared at five;
  the player won 20 vs. 7, the opponent lost its fresh escape check 6 vs. 21,
  and quit/relaunch restored the condition. After the player moved to 35 feet,
  the opponent spent its next turn escaping instead of closing the distance;
  that escape succeeded, leaving the distance at 35 feet. All runs used
  disposable Academy copies and left the source campaign and save untouched.

- [x] Cover initial Grapple loss and tied escape outcomes with deterministic
  core regressions. An initial loss leaves the target ungrappled; an escape tie
  keeps Grappled active. Both outcomes replay with the same combat state and
  RNG counter. All 799 workspace tests, formatting, locked check, strict
  Clippy, strict Academy/W&W validation, and Academy doctor pass. The tests
  change no gameplay behavior, content version, fingerprint, or save schema.

- [x] Implement the W&W Expelliarmus disarm effect from PDF page 73 in both
  W&W catalogs. A successful ranged spell attack can drop one authored held
  object 10 feet away in a recorded random direction; slots 3+ add 10 feet per
  slot above 2nd and permit a chosen direction. The spellbook selects among
  multiple authored objects and cycles the direction; a single object is
  selected automatically. The preview reports the selected object, chosen or
  random direction, and slot-specific drop distance. An opponent with no held
  objects receives no drop application. The typed effect is replay-checked,
  including the object,
  actual slot level, direction roll, held-object snapshot, and dropped-object
  snapshot. New optional setup and combat fields default empty for existing
  saves, so schema 11 remains current. Academy `.115` upgrades only with exact
  prior fingerprints; standalone `.117` and compatible `.114` saves upgrade
  to `.118`. Academy `.116` to `.117` adds the shared spell grant with exact
  predecessor fingerprints.
  All 803 workspace tests pass (154 content, 325 core, 2 character-math,
  5 creation-flow, and 317 TUI), with formatting, locked check, strict Clippy,
  strict Academy/W&W validation, and Academy doctor. Current doctor
  fingerprints are ruleset
  `adb819aa40038754809c5d390d5594f383e7228f60c477b73e166e5d607c7a52` /
  campaign `c498ef3632f0873f828d8d500ee401624e465258540a71e0fd39b4bcf81e80ac`.
- [x] Manually playtest Expelliarmus at 80x24 in an isolated Academy copy
  with two held objects. At slot 2, the caster selected Practice Wand; the hit
  dropped it 10 feet South. Quit/relaunch restored round 2, the spent slot, the
  dropped wand, and the remaining Field Guide. At slot 3, the caster selected
  North; the hit dropped the Field Guide 20 feet North. A further slot-2 hit
  while the opponent held nothing resolved and recorded
  `HeldObjectDropHadNoTargetObject`, with no new dropped object. The source
  campaign and save remained untouched.

- [x] Implement Ferula bandaging and Medicine stabilization from W&W PDF page
  74 in both W&W packs. A target at or below half HP receives twice the
  casting ability modifier in healing and, during a duel, a 100-round
  bandaging condition. While bandaged, Wisdom (Medicine) DC 10 stabilization
  checks have Advantage and a success restores 1 HP. Replay validates the
  typed check and healing result; outside a duel, the heal still resolves and
  an explicit application records that the combat-round condition cannot be
  tracked by the current campaign clock. Academy `.118` to `.119`, embedded
  W&W `.126` to `.127`, and standalone W&W `.120` to `.121` compatibility are
  covered; save schema 11 remains current. Core tests cover success, failure,
  Advantage, proficiency, replay, and forged snapshots; content tests cover
  both packs and invalid skill references; the Academy spellbook regression
  covers out-of-duel healing and save state. All 809 workspace tests pass,
  along with formatting, locked check, strict Clippy, strict Academy/W&W
  validation, Academy doctor, and `git diff --check`. Manual 80x24 duel and
  save/resume verification remains pending.

- [x] Implement Disarm for authored opponent-held objects in the one-opponent
  duel. At five feet or less, the player contests Strength (Athletics), with
  typed feature bonuses such as Muggle Dueling; the opponent uses its higher
  authored Strength or Dexterity modifier. Only a strict win succeeds. The
  selected object leaves the opponent's held list and is recorded at its feet;
  ties and losses leave both object lists unchanged. The action menu names each
  eligible object and offers no Disarm action outside melee range or when the
  opponent holds nothing. Replay regenerates and validates the whole command
  batch, and the reducer checks the selected object and held/dropped snapshots.
  Core regressions cover a win, loss, invalid attempts without RNG use, exact
  event regeneration, valid replay, and a forged dropped-object location;
  TUI coverage checks both held-object choices at five feet and their absence
  at ten feet. No content version or save field changed: Academy remains
  `.119`, embedded W&W `.127`, standalone W&W `.121`, and schema 11. All 811
  workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W
  validation, Academy doctor, and `git diff --check` pass. Doctor fingerprints:
  ruleset `925f06ba41f047db6d27214baf5066086b92e73045e7898cee55d64047229c2a`;
  campaign `c415bb60c9ef1875a07ee13da99f1dd70f11141dcbbf31ec90f6d408bd0a94c3`.
  An isolated 80x24 TUI run selected Disarm Practice Wand at five feet. The
  player's Strength (Athletics) 21 beat the opponent's 7; Practice Wand was
  dropped at the opponent's feet and Field Guide remained held. Quit/relaunch
  restored Round 2, both object states, and the Disarm Field Guide action.
  Manual tie/loss and ten-foot cases remain open. In an isolated 80x24 duel
  copy with no authored held objects, the player at five feet saw Unarmed
  strike, Grapple, and Move away, with no Disarm action. The source pack/save
  were untouched. The current encounter model does not represent grip or
  two-handed use.

- [x] Implement Capto from W&W PDF page 68 in both W&W catalogs. Within five
  feet in the one-opponent duel, the spellbook selects one authored object held
  by the opponent; the object grants its holder Advantage against nonmagical
  Disarm attempts for 100 duel rounds. The duration is stored on the held
  object, omitted from old save serialization when absent, and defaults to no
  protection when old schema-11 saves load. Disarm events record their roll
  mode, and replay validates Advantage against the object and current round.
  Arbitrary object selections on unrelated spells are rejected. Core tests
  cover selected-object application, ambiguous selections, forged expiry,
  Advantage/expiry, replay, state serialization, and legacy object decoding;
  content tests verify both catalogs and TUI coverage selects the chosen
  object. Save schema remains 11. Academy 0.1.119 / embedded W&W
  1.4-storyforge.127 upgrades only from ruleset fingerprint
  `925f06ba41f047db6d27214baf5066086b92e73045e7898cee55d64047229c2a` and
  campaign fingerprint `c415bb60c9ef1875a07ee13da99f1dd70f11141dcbbf31ec90f6d408bd0a94c3`;
  standalone W&W `.121` to `.122` patch compatibility is covered. Current
  doctor fingerprints are ruleset
  `1dcf39c34544e0c4079387ec5d71e6aa547b78db89345eeeadcc8e971ba64024` and
  campaign `dd8d25dae2b3c746e8f00bdcba47129a6044c8bfbd437797f951630a5254f368`.
  All 821 workspace tests pass; formatting, locked check, strict Clippy,
  strict Academy/W&W validation, doctor, and diff check pass. In an isolated
  80x24 pack with two authored held objects, the player selected Capto after
  Wand during creation, moved from 30 to 5 feet, and selected Practice Wand.
  The saved cast targeted `academy.object.practice-wand` and set expiry to
  round 101. Quit/relaunch restored Round 2 at five feet and displayed
  Disarm Practice Wand with opponent Advantage. The subsequent Disarm rolled
  the opponent with Advantage (19 and 13, keeping 19); its total 20 beat the
  player's 8, so the wand stayed held. The source campaign/save was untouched.
  Capto casting and save/resume are manually verified. Disarm tie/loss and
  ten-foot checks remain open; the empty-handed action list was also checked
  and offered no Disarm action. Encounter grip and two-handed use remain
  unsupported. The broader Phase 6 checklist remains active toward Phase 23.

- [x] Implement Depulso from W&W PDF page 70 in both W&W catalogs. In the
  supported one-opponent duel, its +8 Strength check contests the target's
  authored Strength (Athletics) check; targets of Medium size or smaller grant
  Advantage. A strict win pushes a creature by the computed shove distance or throws a selected carried object the same distance; a tie or loss changes no position or held-object state. Typed events record the check rolls, contest, outcome, and
  snapshots; replay regenerates and validates the application. The spellbook
  previews the contest and Advantage and continues to default to creature
  targeting, with an explicit carried-object selection where supported.
  Worn gear and targets outside the single-opponent duel are not modeled.
  Academy `.120` to `.121` migration requires prior ruleset fingerprint
  `1dcf39c34544e0c4079387ec5d71e6aa547b78db89345eeeadcc8e971ba64024` and
  campaign fingerprint
  `dd8d25dae2b3c746e8f00bdcba47129a6044c8bfbd437797f951630a5254f368`;
  standalone W&W `.122` to `.123` patch compatibility is covered. Embedded
  W&W was `.129` at that release; save schema 11 was current. Academy doctor
  fingerprints for that release were ruleset
  `b8bcf68b78557b2e9f5822d4391254cc37e78bac1f1aacca3ea0a262c03e4ace`
  and campaign `bd2f796a1a99478e3031309b333e0fea4fdcd86368fa6278f3946dc159641bee`.
  All 830 workspace tests passed at that release (158 content, 339 core, 2 character-math,
  5 creation-flow, 326 TUI); formatting, locked check, strict Clippy, strict
  Academy/W&W validation, and doctor pass. Creature-target, held-object, and
  slot-5 upcast TUI cast/save-resume reviews are recorded below. Phase 6 /
  Guide 13 remains active for the other unchecked work.

- [x] Manually verify Depulso's creature target in an isolated 80x24 TUI copy.
  The spellbook showed Level 3 Depulso at 30 feet and the cast targeted the
  opponent. The +8 Strength check rolled 18 with Advantage (6 discarded), for
  26 against the opponent's Strength (Athletics) 5 - 20 = -15. The strict win
  pushed the Medium target from 30 to 35 feet; it then spent 5 feet moving back
  to 30 before Round 2. Quit/relaunch restored Round 2, 30 feet, and the 3rd-
  level slot at 1/2. Only the disposable save's level-5 spell access/slot and
  encounter modifiers were seeded; production content/save were untouched.
  Manual held-object targeting is verified in the following checkbox; worn gear and
  broader geometry remain open.
- [x] Manually verify Depulso's carried-object target in an isolated 80x24 TUI
  fixture. A synthetic level-5 save exposed Level 3 Depulso and two held
  objects, Practice Wand and Field Guide; the holder's Strength check modifier
  was set to -20 only in the fixture. From Round 2 at 30 feet, the spellbook
  cycled from the creature default to Field Guide. The caster rolled 11 + 8
  with Advantage (9 discarded) for 19; the holder rolled 2 - 20 = -18. The test
  caster's -1 modifier computed a 0-foot throw. Field Guide dropped at the
  opponent's feet while Practice Wand stayed held.
  The 3rd-level slot changed from 2/2 to 1/2. Quit/relaunch restored Round 3,
  HP, slot use, and held/dropped snapshots. Production campaign and save were
  untouched. Worn gear and broader encounter geometry remain unsupported.

- [x] Manually verify Depulso's 5th-level creature upcast in an isolated 80x24
  TUI fixture. A synthetic level-5 character with Charisma 17 (+3) cast
  3rd-level Depulso using its only available 5th-level slot at a Medium target
  30 feet away. The caster's +8 Strength check rolled 18 with Advantage (6
  discarded) for 26; the target rolled 5 - 20 = -15. The win pushed the target
  40 feet (5 + 5×3 + 10×2), from 30 to 70 feet. The fixture set enemy movement
  to 0 to isolate the push. The level-5 slot changed from 1/1 to 0/1. Quit and
  relaunch restored Round 2 at 70 feet with the spent slot. Character access,
  slot, and encounter modifiers were seeded only in the disposable fixture; the
  production campaign and save were untouched.

- [x] Implement Intus Sunt from W&W PDF page 78 in both W&W catalogs. A failed
  initial Constitution save sets exhaustion to the spell's level for up to 10
  duel rounds; a successful end-of-turn save, concentration ending, dispel, or
  combat expiry restores the prior level while retaining exhaustion gained
  during the spell. Slot levels 6, 7, and 8+ set the temporary level to 3, 4,
  and 5. Save schema 11 remains compatible through serde-defaulted temporary
  exhaustion state and exact Academy `.129` predecessor fingerprints. Ritual
  casting, ingested poison removal, and general exhaustion penalties remain
  unsupported. Standalone W&W `.123` to `.124` patch compatibility is covered.
  All 835 workspace tests pass (158 content, 342 core, 2 character math,
  5 creation flow, 328 TUI); formatting, locked check, strict Clippy, strict
  Academy and standalone W&W validation, and Academy doctor pass. Phase 6 /
  Guide 13 stays active toward Phase 23 / Guide 23 / version `1.23.1`.

- [x] Manually verify Intus Sunt in an isolated 80x24 TUI copy. A synthetic
  level-5 character with a seeded 3rd-level slot cast it from 30 feet at a
  temporary Living opponent. The initial Constitution save was 13 - 20 = -7
  against DC 11 and failed, applying two exhaustion levels. The opponent's
  end-of-turn save was 11 - 20 = -9 against DC 11 and also failed. Quit/relaunch
  restored Round 5 with the condition active, 9 rounds remaining, and exhaustion
  at 2. Only the disposable save's character access, slot, and opponent type/
  modifiers were seeded; production content and saves were untouched. Ritual
  casting, ingested-poison removal, and general exhaustion penalties remain
  unsupported, so Phase 6 / Guide 13 remains active.

- [x] Implement the Fighter Extra Attack progression in the bundled D&D 2014
  and 2024 SRD packs. Both versions grant two attacks at Fighter 5, three at
  11, and four at 20 through typed atomic features. The duel derives the
  greatest granted count, repeats the selected weapon or unarmed strike
  against the single opponent, stops after defeat, and makes one opponent
  response after the sequence. W&W has no Extra Attack source rule and was not
  changed. SRD pack versions are 0.1.3. Exact-fingerprint save upgrades accept
  prior 0.1.0, 0.1.1, and 0.1.2 packs only when campaign files match; save
  schema 11 remains current. Class hit points now use each class's hit die and
  configured ability: a Fighter with Constitution 16 has 13/49/103/184 maximum
  HP at levels 1/5/11/20 in both SRD profiles. The combat header uses the active
  ruleset's class title instead of labeling every character a caster. Automated
  coverage checks thresholds, both strike types, replay, rejection of a
  truncated event batch, content validation, and class hit-point progression.
  All 853 workspace tests (163 content, 348 core, 2 character math, 5 creation
  flow, and 335 TUI), formatting, locked check, strict Clippy, strict
  Academy/W&W/D&D 2014/D&D 2024 validation, and Academy doctor pass.
- [x] Manually verify 80x24 Fighter 5/11/20 attack counts and opponent response
  counts in disposable fixtures. Fighter 5 showed two strikes and one response;
  quit/relaunch restored Round 2, five-foot separation, HP 49/49, and the
  490/500 dummy. Fighter 11 showed three strikes and one response (485/500
  dummy, HP 99/103); Fighter 20 showed four strikes and one response (480/500
  dummy). The level-11 combat header displayed `PLAYER // FIGHTER`; the level-5
  `.1.2` save migrated to `.1.3` with unchanged campaign files. A
  class-progression regression test verifies Fighter maximum HP at levels
  1/5/11/20. These synthetic combat
  fixtures and saves were disposable; production campaign data was untouched.
  Do not add Fighter features to W&W.
  Phase 6 / Guide 13 remains active toward Phase 23 / Guide 23 / version
  `1.23.1`; npm/npx remains out of scope.
- [x] Implement Cantis from W&W PDF page 66 in both W&W catalogs. The ranged
  spell attack applies a one-round singing condition on a hit. A typed condition
  tag requires an Intelligence save against the captured caster DC when the
  encounter-authored opponent attempts a verbal spell; failure records the
  attempted cast with no effects, and success proceeds to effects or a reaction
  window. The save carries through the pending reaction save/resume state, and
  replay rejects a forged success result. Old spell-casting and pending-spell
  saves default the added fields, so schema 11 remains current. Academy `.132`
  to `.133` requires exact predecessor fingerprints
  `6e6a6ff9b643bf841f0a6f7f0258bc37fec5e782d96647d129a78e4ffb7eb6d1` /
  `47f73028ae6700fdef1cbebf060bc371fbb1ec88d3288b1e9a90e70a3532cab7`;
  standalone `.126` to `.127` patch compatibility is covered. Player-driven
  nonverbal casting choices and multi-opponent casting remain outside the duel
  model. All 860 workspace tests pass (163 content, 352 core, 2 character
  math, 5 creation flow, and 338 TUI); formatting, locked workspace check,
  strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation, and Academy
  doctor pass. Doctor fingerprints are ruleset
  `02cbe7a0e5de111e6e9526d05089af6fca00103f999717971adb8428bd571756` and
  campaign `583664b77d0b3f8029087ee8a0a9c2ada9075fca73a421a0f5f1963d2ab1c413`.
  The TUI combat log reports the failed verbal-spell save. Manual Cantis
  cast/save-resume review remains open.
- [x] Complete Slugulus Eructo's verbal-spell interruption rule from W&W PDF
  page 87. Both W&W catalogs now tag Slug-vomiting with a typed Constitution
  save against the spell DC captured on hit; before the end of the target's
  next turn, a failed save wastes its verbal spell without resolving effects.
  Nonverbal spells bypass the check. The existing 60-foot attack, 3d8 psychic
  damage, one-level exhaustion gain (maximum five), one-round condition, and
  per-slot upcast dice remain intact. The core consumes the selected ability
  from the condition tag and uses the same replay-checked save path as Cantis.
  Save schema 11 remains current. Academy `.133` to `.134` accepts only exact
  predecessor fingerprints
  `02cbe7a0e5de111e6e9526d05089af6fca00103f999717971adb8428bd571756` /
  `583664b77d0b3f8029087ee8a0a9c2ada9075fca73a421a0f5f1963d2ab1c413`;
  standalone `.127` to `.128` patch compatibility is covered. All 863 tests
  pass (163 content, 353 core, 2 character math, 5 creation flow, and 340
  TUI), along with formatting, locked check, strict Clippy, strict Academy,
  W&W, D&D 2014/2024 validation, and Academy doctor. Doctor fingerprints are
  ruleset `b626a188e256c75f130bd909bb06dca53627a8c24ae5eb152d3ed740ab598514`
  and campaign `ac9b75210ca628249465b63ed7d83fe87545666409f6f2cdfad36b909e43a682`.
  Manual 80x24 Slugulus cast/save-resume review remains open; the encounter
  still models one opponent and has no player-facing verbal-component toggle.
- [x] Complete Mimblewimble's verbal-spell interruption rule from W&W PDF
  page 80 in both W&W catalogs. The 1st-level Jinx targets a visible being
  within 90 feet and applies a one-round condition tagged for a typed
  Dexterity save against the captured spell DC before the target's next turn
  ends. A failed save wastes the attempted verbal spell; nonverbal spells
  bypass the check. Core reuses the replay-checked spell interruption path.
  Academy `.134` to `.135` requires exact prior fingerprints
  `b626a188e256c75f130bd909bb06dca53627a8c24ae5eb152d3ed740ab598514` /
  `ac9b75210ca628249465b63ed7d83fe87545666409f6f2cdfad36b909e43a682`;
  standalone `.128` to `.129` patch compatibility is covered. Save schema 11
  remains current. All 867 workspace tests, formatting, locked check, strict
  Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation, Academy doctor, and
  `git diff --check` pass. Current doctor fingerprints are ruleset
  `77128f381d7ebf95473c0e45e509bc3963ee9501946104845f36bc3150eb64d5` and
  campaign `dc1defa7e0bff2feabca2c1b73ffb91a96b76ca2a532cda2dc118343ca125818`.
  Manual 80x24 cast/save-resume review remains open.
- [x] Implement Langlock's source-backed hostile spell reaction from W&W PDF
  page 78.
  - [x] Add its typed reaction/condition contract to both W&W catalogs and
    validate the source-level thresholds.
  - [x] Resolve slot use, interruption checks, condition timing, and replay in
    core without adding persistent state.
  - [x] Present available Langlock reactions in the TUI and cover save/replay.
  - [x] Filter reaction offers through the same range, visibility, and
    obscured-sight targeting rules as the cast resolver. A core regression
    covers a legal target and rejects an invisible target, a target at 61 feet,
    and a target obscured by fog.
  - [x] Update Guide 13, Guide 23's five-pass review, and verification records.
  - [x] Manually interrupt a verbal third-level spell with a third-level
    Langlock reaction in an isolated 80x24 Academy copy. The one-round
    condition survived save and relaunch. When the opponent retried a verbal
    spell, the character made the Langlock Intelligence save; the recorded
    total 14 beat DC 10, the condition ended, and the spell resolved.
  - [x] Manually verify the fourth-level verbal spellcasting check against
    DC 14, including success and failure outcomes, in disposable 80x24 Academy
    fixtures. A failed check rolled 9 + 1 = 10 and let Stupefy resolve; a
    successful check rolled 13 + 5 = 18, interrupted it, and applied Langlock
    for one round. The success fixture used a synthetic Charisma 20 character.
  - [x] Manually verify that an incoming nonverbal spell is not interrupted
    and that Langlock applies without a check in a disposable 80x24 Academy
    fixture. The saved run contains both the hostile-cast event and the
    one-round condition.
  - [x] Manually verify a later verbal spell's failed Intelligence save and
    natural end-of-turn Langlock expiry in a separate disposable 80x24 fixture.
    The seeded DC 19 check rolled 13 - 5 = 8; Stupefy recorded no applications.
    Langlock remained for one round, then disappeared after the Rain Wraith's
    next end-of-turn. This separate setup left the authored spell unused when
    the condition was seeded, because the live duel permits one hostile spell.
  - [x] Verify that the nonverbal cast resolves before Langlock applies. The
    planner uses the pre-reaction state for the incoming cast; the reducer
    validates the reaction first, leaves its condition unapplied, resolves
    `CombatHostileSpellCast`, then applies Langlock. The serialized event batch
    retains its reaction snapshot first for replay compatibility. A focused
    regression checks the intermediate state at each step, and the existing
    nonverbal test verifies replay. No save field or schema change was needed.

- [x] Implement typed damage immunity for supported damage paths in the
  one-opponent duel model. `DuelSetup.enemy_damage_immunities` is an optional,
  serde-defaulted list; player character features can grant the typed
  `ImmuneToDamageType` passive. Immunity prevents damage after a matching type
  is resolved and takes precedence over resistance and magical-resistance
  vulnerability. Supported paths include spell damage, movement-trigger spell
  damage, weapon and unarmed strikes, and typed opponent basic attacks. Damage
  applications record the immunity outcome and replay recomputes it. Duplicate
  encounter entries are rejected. The 13 standard damage types match across
  ruleset namespaces, so W&W `ww.damage.bludgeoning` immunity applies to an
  unarmed strike recorded as `core.damage.bludgeoning`; custom damage IDs still
  require exact matches. New fields default for older schema-11 saves; content
  versions remain unchanged. All 875 workspace tests pass (165
  content, 359 core, 2 character-math, 5 creation-flow, 344 TUI). Formatting,
  locked check, strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation,
  and Academy doctor pass. Current doctor fingerprints are ruleset
  `bb3cca7580764bad3153ba5975ad69f0a3362cfbdec8693bde1d00ca8e8f9427` and
  campaign `49e46a0606eccb5c53d1c5bc0a5d6caa917f405ced245fc86006c4b1c6631f51`.
  - [x] Manually verify typed spell immunity in an isolated 80x24 Academy
    copy. Diffindo's saved damage application recorded `damage_immune: true`
    and unchanged Rain Wraith HP (16 to 16). After quit/relaunch, the duel
    restored at round 2 with the same HP and one level-1 slot spent; a second
    Diffindo cast was also blocked. The spellbook displayed its immunity result.
  - [x] Manually verify player-feature immunity against a typed incoming attack
    in an isolated 80x24 fixture. A synthetic feature granted slashing
    vulnerability, resistance, and immunity; the 2-point Rain Wraith attack
    dealt 0 damage, left player HP at 11, and recorded immunity as the winning
    adjustment. Round 2 and 11/11 HP survived relaunch.
  - [x] Match standard damage types across namespaced content identifiers while
    keeping custom damage IDs exact. This lets the core unarmed-strike type
    match the W&W pack's standard bludgeoning type.
  - [x] Manually verify unarmed player damage against a W&W-immune opponent in
    an isolated 80x24 Academy fixture. With `ww.damage.bludgeoning` immunity,
    the strike event recorded `core.damage.bludgeoning`, a 3-point roll,
    `damage_immune: true`, and zero damage. Rain Wraith HP stayed at 16; the
    synthetic fixture's later typed response left player HP at 1/11. Quit and
    relaunch restored round 3, enemy HP 16, and player HP 1/11. Strict pack
    validation and doctor passed. The corrected workspace passes 890 tests
    (168 content, 370 core, 2 character-math, 5 creation-flow, and 345 TUI),
    formatting, locked check, strict Clippy, strict Academy/W&W/D&D 2014/D&D
    2024 validation, and Academy doctor. Save schema 11 and content versions
    remain unchanged.

- [x] Implement general typed damage vulnerability in the one-opponent duel
  model. Encounters can assign `DuelSetup.enemy_damage_vulnerabilities`;
  atomic character features can grant `VulnerableToDamageType`; and active
  conditions can grant a typed vulnerability through ruleset metadata. A
  matching vulnerability doubles its damage type once, and a matching
  resistance halves it once, after any save-based adjustment. The two combine
  to normal post-save damage; duplicate vulnerability sources do not stack.
  Immunity still reduces matching damage to zero. Supported spell,
  movement-trigger, weapon, unarmed, and typed enemy basic-attack events record
  the result and replay recomputes it. Serde defaults preserve schema-11 saves;
  the 13 standard damage types match across profile namespaces, while custom
  damage IDs still require exact matches. No content version changed. All 879
  workspace tests pass (167 content, 361
  core, 2 character-math, 5 creation-flow, 344 TUI). Formatting, locked check,
  strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation, and Academy
  doctor pass. Doctor fingerprints remain ruleset
  `bb3cca7580764bad3153ba5975ad69f0a3362cfbdec8693bde1d00ca8e8f9427` and
  campaign `49e46a0606eccb5c53d1c5bc0a5d6caa917f405ced245fc86006c4b1c6631f51`.
  - [x] Manually verify encounter and player-feature vulnerability in isolated
    80x24 Academy copies. An encounter vulnerability doubled a 6-point Diffindo
    roll to 12, taking Rain Wraith HP from 16 to 4; round 2 and 4/16 HP survived
    relaunch. With matching resistance added, the saved application marked both
    vulnerability and resistance, and HP fell by the base 6 points (16 to 10).
    With matching immunity added too, immunity took precedence, HP stayed 16,
    and round 2 survived relaunch. A temporary atomic feature on the selected
    feat made the incoming typed Rain Wraith attack vulnerable: its 2-point
    roll dealt 4 damage, dropping player HP from 11 to 7. Round 2 and 7/11 HP
    survived relaunch. Each fixture passed strict validation and doctor.
  - [x] Manually verify player-feature vulnerability with matching resistance
    and immunity in isolated 80x24 fixtures. With vulnerability and resistance,
    a 2-point typed attack dealt 2 damage and both flags were recorded; HP 9/11
    survived relaunch. Adding immunity recorded only the immunity outcome and
    dealt no damage; HP 11/11 survived relaunch.

- [x] Replace opponent-only exhaustion tracking with profile-defined character
  exhaustion, then apply Brackium Emendo's W&W PDF page 67 exhaustion effect.
  D&D 2014/W&W and D&D 2024 must get their own declarative exhaustion profiles;
  the TUI must not infer edition rules. Store a character's exhaustion level
  with a zero serde default so schema-11 saves remain readable. Apply the
  selected profile's check, attack, saving-throw, speed, hit-point, death, and
  long-rest rules, including the 2014 food/drink requirement. Reaching level six
  is death in both SRD profiles. Brackium must add one level to whichever
  supported creature it heals, and replay must recompute that result.
  References: [D&D 5.1 SRD, exhaustion](https://media.wizards.com/2023/downloads/dnd/SRD_CC_v5.1.pdf#page=358),
  [D&D 5.2.1 SRD, exhaustion](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=181),
  and [W&W source, PDF page 67](../../World/Wizarding%20World/Wands%20%26%20Wizards%20-%20Harry%20Potter%205e%20-%20readable.md#pdf-page-67).
  - [x] Add serde-defaulted persistent character exhaustion and ruleset-authored
    2014/2024 penalty, death, and long-rest recovery data; prove schema-11 saves
    load at level zero.
  - [x] Apply exhaustion penalties and death consistently to player checks,
    attacks, saves, movement, hit points, and duel opponent resolution; cover
    replay, rejection, and save/resume.
  - [x] Apply Brackium Emendo's one-level effect to player and opponent targets,
    preserving its healing and higher-slot scaling. Test both targets, existing
    exhaustion, the level-six death boundary, and replay-forged snapshots.
  - [x] In an isolated 80x24 Academy copy, verify that the configured sheet
    displays exhaustion and that it survives save/relaunch. With exhaustion
    level 1 seeded in the disposable character and game-state snapshots, the
    authored-Advantage `search_route` choice serialized one d20 in Normal mode
    (18 + 3 = 21 vs. DC 12), confirming that W&W exhaustion disadvantage
    cancels the choice's advantage. This was a seeded UI fixture, not
    gameplay-generated exhaustion.
  - [x] Manually verify W&W Brackium Emendo on player and opponent, then save
    and resume in a disposable 80x24 Academy fixture. The player cast used a
    4th-level slot; 5d10 rolled 27, plus 1 Charisma healed HP 11 to 39 and added
    exhaustion level 1. After relaunch, the sheet and combat status showed
    39/123 HP and exhaustion 1. At five feet, the opponent cast rolled 36 + 1,
    healed Rain Wraith from 10 to 16/16 HP, and added exhaustion level 1. After
    relaunch, the TUI showed 16/16 HP and opponent exhaustion 1. The synthetic
    level-17 save and -100 enemy attack bonus stayed in `target`; production
    content and saves were untouched.
  - [x] Manually verify the W&W long-rest no-provisions branch in a disposable
    80x24 Academy copy. With exhaustion 1 seeded in the replay-checked save and
    no food or drink in the character's inventory, a long rest recorded no
    consumed provisions and kept exhaustion at 1. After quit and relaunch, the
    sheet still showed Exhaustion 1. The fixture was based on Academy `.130` /
    embedded W&W `.142` and stayed under `target`; production data was untouched.
  - [x] Manually verify successful W&W long-rest recovery with both tagged
    provisions in a disposable Academy copy. At Lantern Row, Ari bought one
    Clean Water and one Packed Lunch, then returned to rest-enabled Academy
    Grounds. The `Rested` event consumed one of each and changed exhaustion 1→0.
    After quit and relaunch, the character sheet no longer showed Exhaustion;
    the saved inventory had neither provision. The copy stayed under `target`;
    production data was untouched.
  - [x] Manually verify D&D 2024 exhaustion d20 penalty, speed reduction, and
    no-provision rest recovery in isolated Academy copies using the D&D 2024
    exhaustion profile data. At exhaustion 1, the Wisdom check rolled 18 and 6
    at Disadvantage, kept 6, and applied a net +1 modifier (the character's +3
    modifier minus 2), totaling 7 against DC 12. A long rest recorded exhaustion
    1 to 0 with no provisions; after quit and relaunch, the sheet no longer
    showed Exhaustion. In a synthetic level-17 duel at 30 feet, Move Away offered
    55 feet, and the event recorded 25 feet spent; after relaunch, the TUI showed
    separation 55 feet and 25 feet spent. These copies kept W&W campaign content
    and verify profile-driven rules, not standalone D&D 2024 character creation.
    All fixture changes stayed under `target`; production files were untouched.
  - [x] Manually verify the W&W level-six death boundary in a disposable
    synthetic level-17 duel. With player exhaustion seeded at 5, a 4th-level
    Brackium Emendo cast rolled 5d10 for 25; +1 Charisma healed HP 11 to 37.
    The recorded exhaustion change 5→6 then set HP to 0 and ended combat as Defeat.
    After quit and relaunch, the defeat scene showed HP 0/123 and the character
    sheet showed Exhaustion 6. The fixture, including the seeded spell access,
    stayed under `target`; production data was untouched.
  - [x] Manually verify the D&D 2024 level-six death boundary and save/resume in
    an isolated Academy `.131` / embedded W&W `.143` copy using D&D 2024
    exhaustion profile values. With exhaustion 5 and Brackium known, a 4th-level
    cast rolled 5d10 for 27; +1 Charisma healed HP 11→39. The event recorded
    exhaustion 5→6, set HP to 0, and ended combat as Defeat. After quit/relaunch,
    the defeat scene showed HP 0/123 and the character sheet showed Exhaustion 6.
    Strict fixture validation and doctor passed; all changes stayed under
    `target` and production files were untouched. This verifies profile-driven
    death behavior with W&W campaign content, not standalone D&D 2024 creation.
  - [x] Verify the D&D 2014 profile's level-one through level-five penalties
    and provision-rest behavior. Its exhaustion block matches both bundled
    W&W catalogs exactly. Core threshold checks cover levels 1–5, including
    halved speed at level 2 and zero speed at level 5. Existing disposable
    W&W 80x24 checks cover level-1 disadvantage and both food/drink rest
    branches with save/relaunch. New disposable checks showed 11/61 HP at
    level 4 on both the sheet and footer after relaunch; a fresh-turn level-5
    fixture showed 5/5 HP and offered no movement action at 30 feet, both
    before and after relaunch. The fixtures used Academy `.130`/W&W `.142`
    and `.131`/W&W `.143`, stayed under `target`, and did not touch production
    saves. The level-4 display check exposed a TUI omission: core already
    enforced the reduced cap for gameplay, but the TUI showed the stored base
    maximum. Core now exposes the profile-calculated maximum and all TUI HP
    displays use it. Schema 11 and content versions remain unchanged.

- [x] Implement Giant's Blood's page-53, once-per-long-rest reaction to resist
  one condition from a hostile spell in the current one-opponent duel. Both W&W
  packs grant a typed long-rest resource and resistance effect. The replayed
  hostile-spell cast records eligible conditions, and the selected resistance
  snapshots the resource and combat conditions before spending the use. Decline
  preserves both. The reaction shares the per-round reaction limit with modeled
  spell reactions. Old combat saves default the new prompt and reaction-use
  fields, so schema 11 remains current. Academy `.148` to `.149` accepts only
  the exact preceding ruleset/campaign fingerprints; standalone `.142` to
  `.143` accepts the adjacent patch. Focused core/TUI tests pass. The feat's
  size-based carrying benefit and resistance against other magical effects
  remain open. A live 80x24 duel playtest on 2026-12-17 confirmed the resist
  choice, resource transition 1 to 0, empty condition list, and serialized
  `CombatConditionResisted` event. Full-batch replay now advances movement-
  enabled combat to round 2 and resets the reaction; quit/relaunch restored
  Round 2, an empty condition list, and the spent resource. The disposable
  fixture remained under `target`; production campaign saves were not touched.

- [x] Implement Carpe Retractum from W&W PDF page 66 in both W&W packs as a
  visible-creature Strength-save spell. On a failed save it pulls each mobile
  combatant 10 feet toward the other, doubling the mobile actor's movement when
  the other cannot move; on success the caster moves 20 feet. Each higher slot
  adds 5 feet to range and each actor's pull distance. A default-false casting
  flag opts this cantrip into slot use; the spellbook retains its no-slot cast
  and exposes available higher slots. Core records and revalidates the typed
  duel-distance event. Tests cover both save branches, upcast slot spending,
  range boundaries, movement restrictions, both pack definitions, and replay.
  The one-round light tether and non-creature targets remain unsupported.
  Academy campaign `0.1.138` / embedded W&W `1.4-storyforge.150` to campaign
  `0.1.139` / embedded W&W `1.4-storyforge.151` accepts only predecessor fingerprints
  `39db422caa056fdeadd15431212c18dd9a089d51f5fa3edf35e3c45e3c5555e8` /
  `8a82ecec3d60b53d21d9877997929fc7375f7f57f1823cb6bb1fec3a0abb062b`;
  standalone W&W `1.4-storyforge.144` to `1.4-storyforge.145` patch
  compatibility is recorded. Save schema
  11 remains current. This advances one source-backed spell slice only; the
  wider Phase 6 spell/effect and manual-review work stays open.

## Deferred Potioneer choices

The `E` story action opens missing recipe choices for completed characters when
the ruleset opts in. Only fixed-count categories with one recipe grant per option
are supported. Core rechecks the choice and its recipe during replay. The
isolated 80x24 check used a synthetic `.153` completed Potioneer with the
choices removed. After migration, the player chose both recipes and the save
contained both selection events and known recipe IDs. Save schema 11 remains
current. Brewing still requires an authored formula.


## Parseltongue scene interaction

Scene choices can require a language granted by the active character. The
Academy arrival scene offers a conversation with a snake to characters who
speak Parseltongue. Core checks the condition on selection and content validation
rejects unknown language grants. A fresh 80x24 run selected the feat, spoke to
the snake, and resumed after the service stair with the flag saved. Other snake
encounters require campaign-authored scenes.


## Metamorph Magic and water movement — 2026-12-19

The W&W page 54 feature supports descriptive appearance changes and aquatic
adaptation. Press A in the story or an eligible duel, choose a change, and
confirm. During a duel each change spends an action. An adapted swimmer
moves at walking speed in the authored flooded lane. Other duel movement
retains its existing behavior. Appearance and adaptation persist through
save/resume, with defaults for older saves.

The isolated 80x24 run changed appearance, entered the flooded lane,
removed and restored adaptation during the duel, moved from 30 feet to 5,
and resumed with the appearance, adaptation, and distance saved. The
existing practice-ring choice remains first in the route menu.

Academy 0.1.145 / embedded W&W 1.4-storyforge.157 accepts the exact .156
fingerprints. Standalone W&W is 1.4-storyforge.149. Save schema 11 remains
current. Other terrain and transformation interactions require further
design and authored encounters.


## Size and carrying limits — 2026-12-19

Core derives physical size from active features and calculates carrying
limits when the ruleset supplies a carrying profile. The W&W profiles use
15 lb per Strength point for Medium and twice that for pushing, dragging,
or lifting. Size scales the limits using the fifth-edition rules. Giant's
Blood increases the size used for these limits by one category. Goblin
Cunning remains Small for grappling and other size comparisons.

The sheet displays size and limits. The inventory uses slots and enforces
weight when the ruleset supplies item weights. Crossing occupied
spaces needs a spatial movement model.

## Inventory weight enforcement

- [x] Add optional ruleset-authored weights in half pounds. Require a weight
  for every inventory profile when the map is enabled. Preserve slot limits
  and protected quest rewards.
- [x] Apply the active character's carrying limit to purchases, crafting,
  collection, and other acquisitions. Recheck item events during replay.
  Show carried weight in the terminal and verify a rejected purchase and resume
  with an isolated Academy fixture. Existing packs keep their slot behavior
  until they provide weights. Save schema 11 remains current.
The isolated 80x24 check created a Giant's Blood character with Strength
16, displayed 480 lb and 960 lb, and resumed the saved character.

Academy 0.1.146 / embedded W&W 1.4-storyforge.158 accepts exact .157
fingerprints. Standalone W&W is 1.4-storyforge.150. Derived size and limits
add no saved fields. Save schema 11 remains current.


## Lumos and Nox — 2026-12-19

Both W&W catalogs give Lumos a persistent, self-targeted light with a
15-foot bright cone and 15 additional feet of dim light. Nox removes it as a
bonus action in a duel. The story condition menu also removes it outside a
duel. Round and world-clock advancement preserve the light until dismissal.

The Academy gate offers an inscription choice while the light is active.
Core checks the condition when the choice is selected. Content validation
rejects unknown conditions and invalid light profiles. The 80x24 terminal
check cast Lumos, selected the inscription, resumed with light active, and
dismissed it through the condition menu. See the README for the manual steps.

Academy 0.1.147 and embedded W&W 1.4-storyforge.159 accept the exact .158
fingerprints. Standalone W&W is 1.4-storyforge.151. Save schema 11 remains
current. Directional visibility and opaque coverings remain open.

All 1,015 workspace tests, formatting, locked checks, strict Clippy, strict
Academy and three standalone ruleset validations, and Academy doctor pass.
The current ruleset fingerprint is
`c40f773622d52b33e3c2a4798cd152e2cb1dfa2a25df73fc8d5422cef693442c`
and the campaign fingerprint is
`e5c4de4828553d5cf92826d085cad89f1925ad0a50162cb3ba6a9ece5c44b884`.


## Laboratory permission — 2026-12-19

Recipes can require an authored permission flag. The core checks the flag,
location, tool, and ingredients before brewing and rechecks them during replay.
The preview explains the required permission. Existing recipes omit the field
and retain their behavior.

The isolated Academy fixture uses an instructor's permission and a laboratory
on the grounds. An 80x24 run learned the recipe, obtained permission, bought
supplies, returned, brewed, and resumed with the permission and tonic saved.
The README contains the playtest steps. The fixture is fictional and leaves
source-specific potion formulas for user-owned packs.

## Potion analysis — 2026-12-19

Appendix A, PDF page 89 describes learning a recipe by destroying a potion,
casting Specialis Revelio, and making a Wisdom (Potion-Making) check. The source
does not provide a DC. A recipe may opt in with an authored spell, skill,
ability, and DC. Its location, tool, and permission requirements also apply.
The single standard output identifies the potion that can teach the recipe.

Core validates the item, access, spell, and slot before rolling. Both outcomes
destroy the potion and spend the slot. A success records the known recipe.
Replay checks the complete analysis and spell event batch. Existing recipes
omit the profile, and save schema 11 remains current.

The isolated 80x24 run failed at DC 12 and confirmed the potion was destroyed.
A second isolated run used DC 1, learned the recipe, and resumed with the slot
spent. Content tests cover missing spells, mismatched skills, and duplicate
analysis targets. The README contains the playtest steps.

All 1,021 workspace tests pass, along with formatting, locked checks, strict
Clippy, strict Academy and ruleset validations, and Academy doctor.

### Potion analysis with Foresight — 2026-12-21

The active Wisdom (Potion-Making) analysis check accepts a stored Foresight
result. The potion and spell slot are spent on either outcome. Replay verifies
the selected result before applying the complete analysis and spell events.

Prepare `./scripts/prepare-potion-foresight-playtest.ps1` with a fresh
destination and run
`cargo run -p storyforge-tui -- play --pack target/potion-foresight-playtest`.
Press `r` for a long rest, `b` for Crafting, and `x` to analyze potions.
Press a stored roll number. Quit and reopen the pack to verify the learned
recipe, remaining roll, and spell slots. The isolated pack uses the fictional
Academy analysis fixture.

## Magic consumable identification — 2026-12-19

- [x] Add opt-in, validated identification profiles for unique consumables.
- [x] Spend the configured spell slot and record identified instances through
  replay-checked events. Preserve older saves with an empty default.
- [x] Add an inventory preview, slot selection, confirmation, and revealed details.
- [x] Cover invalid references, unavailable slots, forged and partial replay,
  save round trips, and terminal resume with the Academy fixture.

Specialis Revelio area scanning and dynamic spell provenance remain open. The
fixture supplies authored properties and provenance for a single consumable.

## Magical hazard resistance — 2026-12-20

Phase 6 now supports the Giant's Blood reaction when an authored battlefield
hazard imposes a magical condition. The hazard may deal damage, apply a
condition, or do both. A failed save applies the condition before the reaction
opens. The character can spend the long-rest use to remove one condition or
leave it in place. The enemy turn then continues.

The optional hazard profile and pending reaction default to absent in older
content and saves. The ruleset validates the condition reference and duration.
The terminal shows the hazard, condition, resource, and choices. Core tests
cover acceptance, decline, replay, resume, and characters without the feature.

To prepare a disposable Academy playtest, run
`./scripts/prepare-magical-hazard-playtest.ps1`. Then run
`cargo run -p storyforge-tui -- play --pack target/magical-hazard-playtest`.
Choose Giant's Blood during creation, follow the Academy route to A Narrow
Route, and enter the practice ring. Take an action while on the ward to open
its reaction. Resist or let Incarcerous remain. Quit and relaunch the same copy
at the prompt to check that the choice survives a save. The script preserves
existing destinations and leaves the bundled Academy pack unchanged.

An 80×24 terminal run entered the practice ring, saved at the reaction, and
resumed. Resisting removed Incarcerous and spent the use. Remaining on the
ward applied the condition again on the next round. The isolated pack passed
strict validation and doctor. All 1,241 workspace tests, formatting, locked
checks, strict Clippy, and the Academy and Wands & Wizards validations pass.

## Incendio Glacia and Pereo — 2026-12-20

- [x] Add the source's one-hour blue flame to both W&W catalogs. The caster
  holds the flame, which sheds 10 feet of bright light and 10 more feet of
  dim light. It can be dismissed as a bonus action.
- [x] Add Pereo for extinguishing the modeled blue flame on a visible
  creature within 30 feet. Verify casting with Wandless Magic, dismissal,
  expiration, and replay.

Object and container placement, other flames, and environmental fire spread
remain open. The [Wandless Magic playtest](../phase-05.3-wands-wizards-level-one.md)
covers both spells in the terminal.

## Short-rest Hit Dice — 2026-12-20

- [x] Allow a ruleset to identify its Hit Dice resource and healing ability.
  Spend selected dice during a safe short rest and record each roll, resource
  change, and hit point change for replay.
- [x] Stage Hit Dice alongside short-rest spell-slot recovery in the terminal.
  Apply Durable's per-die healing minimum to rest and Magical Adrenaline rolls.
- [x] Verify rejected selections, replay, save and resume, and both W&W catalogs.

## Individual short-rest Hit Dice — 2026-12-21

- [x] Roll and commit one Hit Die at a time. Display the healing before the
  player chooses another die. Finish the rest once to advance time and recover
  other resources.
- [x] Save the unfinished rest after each roll. Resume at the rest screen and
  require completion before other gameplay. Test replay, rejected commands,
  and terminal resume. Older saves default to no unfinished rest.

Multiclass Hit Dice pools remain open. The bulk command remains available to
existing callers.

Run `./scripts/prepare-durable-playtest.ps1` to prepare an isolated Academy
copy. Start it with `cargo run -p storyforge-tui -- play --pack target/durable-playtest`.
Choose Durable as the House Feat. Enter the practice ring, cast a cantrip to
take damage, then attempt escape. At the grounds, press `R` for a short rest.
Select a Hit Die with Enter and press `R` to finish. Check the healing and
remaining Hit Dice, then quit and relaunch to verify resume. The script
preserves existing destinations.
## SRD Hit Dice — 2026-12-20

- [x] Configure Hit Dice, sheet fields, and edition-specific healing and recovery
  in the 2014 and 2024 SRD Wizard profiles.
- [x] Check exact prior ruleset and campaign fingerprints when upgrading saves.
  Existing characters derive their new Hit Dice pool at its maximum.

Use the Wizard campaign playtest instructions in
`campaigns/srd-2014-wizard/README.md` or
`campaigns/srd-2024-wizard/README.md`. After taking damage in the practice
circle and returning to the library, press `R`, add a Hit Die with Enter,
and press `R` to finish the short rest. Check `c` for the remaining pool.
Long rests recover half the 2014 pool or all of the 2024 pool.

## Multiclass Hit Dice

- [x] Offer each available class Hit Die size during a short rest. Commit each
  choice immediately and retain it across save and resume.
- [x] Reconcile older pooled saves in class order. Track spent dice by size
  after the first choice and update the tracking on long-rest recovery.
- [x] Verify mixed dice, invalid choices, replay, and half-pool recovery with
  focused tests. Use `scripts/prepare-multiclass-playtest.ps1 -Destination
  target/multiclass-dice-playtest -HitPoints 2` for a terminal playtest.

Open the prepared campaign with `play --pack target/multiclass-dice-playtest`.
Press `S` for a short rest, select the d10 or d6, and press Enter to roll.
Press `R` to finish. Relaunch and check the remaining dice on the sheet.

## Wallet on configured sheets - 2026-12-21

- [x] Show the runtime wallet in the sheet, dashboard, and inventory view.
- [x] Verify purchase and sale balances in the transcript and after resume.

## Heroic Inspiration on checked crafting - 2026-12-21

- [x] Recalculate the recipe output after a selected die is rerolled. Consume
  ingredients and time once, and validate the complete replay.
- [x] Verify the isolated Mending Tonic terminal route and save resume.
  Unchecked recipes and ingredient-quality matrices keep their existing flows.

## Heroic Inspiration on potion analysis - 2026-12-21

- [x] Reroll an active analysis before deciding whether to learn the recipe.
  Spend the potion, spell slot, and Inspiration once on either outcome.
- [x] Validate the complete replay and verify both outcomes and save resume.

Run scripts/prepare-heroic-inspiration-potion-playtest.ps1, then play
target/inspiration-potion-playtest. Press B, then X to analyze potions.
Press Enter to preview, then accept or press 1 to reroll. Quit and resume to
check the saved result.

## Scene light and sight - 2026-12-22

- [x] Apply active light cones and radii to authored scene observations and
  sight checks. Preserve bright sunlight, dim-light checks, and range limits.
- [x] Verify light expiration, player targeting, replay validation, and the
  Academy markers after casting and resuming.
- [ ] Model persistent facing, opaque coverings, and lighting between combatants
  when shared spatial lighting is available.

Run `./scripts/prepare-scene-light-playtest.ps1` with a fresh destination.
Play the copy, cast Lumos, and search for another route. Look at the markers
10, 25, and 35 feet away. The first is bright, the second is dim, and the
third remains unseen. Dismiss the light and repeat the first observation.

## Describable spell appearance - 2026-12-22

- [x] Store optional appearance text on an active, source-tagged spell
  condition. Validate the command and replay, and remove the text when the
  condition expires or is refreshed.
- [x] Expose descriptions through the configured character sheet and terminal
  controls. Preserve old saves with an optional field.
- [x] Resolve an authored observer's Investigation action against the caster's
  spell DC for a described, drastic change. Replay the observer's roll.
- [x] Keep the latest validated authored inspection per disguise and observer
  in Keen Mind Memories, with the saved DC, roll, outcome, and time. The event
  log supplies the memory without new save fields; Phase 5.3 records its tests.
- [ ] Extend recognition to autonomous combatants and persistent observer memory.

In the Academy, use the Crinus Muto playtest, describe a drastic change with
`L`, and visit Iren's disguise study from the service stair. Ask Iren to inspect
the change. The result shows the Investigation total and spell DC. The player
decides whether the description represents a drastic change.

## Densaugeo and the next attack - 2026-12-22

- [x] Consume the disadvantage condition when the affected creature makes its
  next attack, including a miss. Later attacks in the same action use their
  normal roll mode.
- [x] Preserve the condition through the player's next turn when an enemy
  applies it. Validate spell and combat replay and the exact preceding save.
- [x] Update both Wands & Wizards catalogs and their versioned fingerprints.

Run `./scripts/prepare-densaugeo-playtest.ps1` with a fresh destination.
Play the copy, take the service stair to the practice ring, and open `p`.
Select Densaugeo and cast with `z` and Enter. On a hit, inspect the opponent's
attack roll for Disadvantage. The condition clears after that attack.

## Wands & Wizards ritual tags - 2026-12-22

- [x] Mark the 16 existing spells that the source identifies as rituals in
  both catalogs. Retain the existing Exhilaro and Novum Spirare tags.
- [x] Prevent ritual casting when effects are unimplemented or require a duel.
  Supported rituals use the player's target outside a duel, advance the world
  clock by one minute, and spend no slot.
- [x] Verify both catalogs, rejection without resource changes, the exact
  preceding save upgrade, and an Intellect spellbook cast.

For an isolated terminal check, copy `campaigns/academy-demo` to a fresh
directory and play the copy. Create an Intellect character who knows Incendio.
Outside a duel, open `p`, select Incendio, and press `y` and Enter.
The current runtime targets the player and models the initial save and damage.
This can reduce the character's hit points. Check that the slot remains and
the clock advances one minute.

## Riddikulus and boggart form - 2026-12-22

- [x] Restrict Riddikulus to visible boggarts within 30 feet in both Wands & Wizards catalogs.
- [x] Apply the comic form without a save. The instantaneous change persists
  through duel rounds and is excluded from spell dispelling.
- [x] Verify invalid targets leave resources unchanged and the Academy encounter
  can be cast, replayed, saved, and resumed.

Run `./scripts/prepare-riddikulus-playtest.ps1` with a fresh destination.
Play the copy, take the service stair, and choose the boggart practice.
Open `p`, select Riddikulus, and cast with `z` and Enter. The duel shows
Comical form until restored. The source describes the transformation and
provides no separate combat outcome or saving throw.

The isolated terminal route cast Riddikulus, displayed Comical form, and
resumed in round 2 with the form intact. All 1,666 workspace tests, strict
Clippy, locked checks, formatting, both strict validations, and Academy doctor
passed.

## Wound-Cleaning Potion - 2026-12-22

- [x] Add the source's ten-dose potion and its four ingredients to both Wands & Wizards catalogs. Add the Academy formula, laboratory and kit requirements, and shop stock.
- [x] Apply one dose to a downed living opponent within five feet. Preserve the bottle identity and remaining charges, and validate the event on replay.
- [x] Upgrade exact Academy .228 saves without resetting existing stock. Keep older save fields compatible.
- [x] Verify brewing, application, and resume through the terminal. Cover invalid targets and altered replay events.

Run `./scripts/prepare-wound-cleaning-playtest.ps1` with a fresh destination.
Play the copy and open crafting with `b` to brew the potion. The recipe takes no
world time. For a direct application check, prepare a second fresh destination
with `-DownedTarget`. Open inventory with `I`, select the potion, and press
Enter. The action spends one dose and stabilizes the prepared opponent. Resume
and inspect the bottle to confirm nine doses remain.

The current duel models one opponent. The Star Grass Salve formula remains
open because the source does not list its ingredients.

## Wiggenweld Potion - 2026-12-22

- [x] Add the source's three ingredients, potion, and instant Academy recipe.
  Use the existing quality matrix and add ingredient stock to Lantern Row.
- [x] Remove spell-induced unconsciousness from the nearby duel opponent.
  Preserve conditions without a spell source and reject invalid targets
  without spending the dose. Validate the result on replay.
- [x] Add a humanoid recovery practice route and verify a Stupefy cast,
  potion use, and resume in the terminal.
- [x] Upgrade exact Academy .229 saves and preserve sold-out stock.

Run `./scripts/prepare-wiggenweld-playtest.ps1 -SleepingTarget` with a fresh
destination. The script brews the potion and casts Stupefy on the recovery
partner. Play the copy, open inventory with `I`, select Wiggenweld, and press
Enter. Resume to confirm the potion was spent.

For the regular route, learn the recipe and Stupefy, carry the kit and
ingredients, and brew at the Potions Laboratory. Take the service stair to the
practice ring and choose the recovery partner. The current duel supports
one nearby opponent. Other allies and spell-free causes of sleep remain open.


## Fire Protection Potion - 2026-12-22

- [x] Add the three source ingredients, a timed potion effect, and the Academy
  formula and shop stock. Keep the source's one-hour duration for every quality.
- [x] Track the dose's fire resistance on the world or duel clock. Refresh an
  existing item effect without shortening it and preserve spell provenance.
- [x] Validate condition references and duration. Check replay, expiry, and
  exact Academy .230 save upgrades with stock preserved.
- [x] Exercise brewing, drinking, and resume in the terminal.

Run `./scripts/prepare-fire-protection-playtest.ps1` with a fresh destination.
Play the copy, press `b` to brew, then open inventory with `I` and use Fire
Protection Potion. Open the character sheet with `c` to inspect the remaining
duration. Wait an hour to confirm that the effect expires.


## Memory Potion - 2026-12-22

- [x] Add the three source ingredients and potion to both catalogs. Add the
  instant Academy formula and shop stock.
- [x] Model ten minutes of advantage on Intelligence checks for Herbology,
  History of Magic, and Muggle Studies. Validate condition and skill references.
- [x] Verify timed expiry, replay, exact Academy .231 save upgrades, and a
  terminal route from brewing to a History of Magic exam.
- [ ] Restore lost memories when the game supports a reversible memory-loss
  state. The current rules do not model that state.

Run `./scripts/prepare-memory-potion-playtest.ps1` with a fresh destination.
Play the copy and brew with `b`. Travel via Lantern Row to Academy Grounds
before using the potion from `I`. Open exams with `X`, choose a preparation,
and take the Charms Assessment. The Intelligence (History of Magic) check
has advantage while the potion lasts. Wait ten minutes to expire the effect.


## Draught of Peace - 2026-12-22

- [x] Add the three source ingredients, potion, Academy formula, and shop stock.
- [x] Remove the user's tagged charm and fear conditions when drinking. Preserve
  other conditions and validate the recorded removal during replay.
- [x] Grant one hour of advantage on saves against charm and fear. Cover
  matching and unrelated saves, expiry, and exact Academy .232 save upgrades.
- [x] Verify brewing, removal, and resume with an isolated terminal playtest.
- [x] Remove Elixir to Induce Euphoria when the Draught is taken and prevent
  another Elixir from taking effect for the Draught's duration. Consume the
  blocked dose and verify replay, expiry, and the exact Academy .236 upgrade.
- [x] Restore the exact charm and fear conditions removed by the Draught when
  its one-hour effect expires. Preserve their original remaining durations and
  provenance, serialize the pending restoration, and verify replay and resume.
  Save schema 11 uses a serde-default empty suppression list. Academy `.225` /
  embedded W&W `.241` saves migrate to `.226` / `.242`; standalone W&W `.226`
  advances to `.227`.
- [x] Model temporary indifference as a separate timed condition from the
  Draught's one-hour ward. End it after an incoming attack, including a miss;
  positive spell damage to the drinker; or positive damage to a modeled
  encounter ally, including spell damage. Replay validates the recorded trigger
  and cause. Ending indifference leaves the one-hour ward and its pending
  condition restoration active. Condition expiry and the existing timed-state
  serialization cover save/resume without adding a save field. Arbitrary
  social attitudes, ally visibility, and harm effects that do not deal hit
  point damage are outside the current actor/effect model.
- [x] Exercise brewing, use, ending indifference on an opponent miss, retaining
  the one-hour ward, and save/resume in the isolated transcript playthrough.

Run `./scripts/prepare-draught-of-peace-playtest.ps1` with a fresh destination.
The isolated save starts with a fear condition. Play the copy, brew with `b`,
then open `I` and use the potion. Open `c` to confirm fear is suppressed and
the one-hour ward remains. At the Rain Gate, choose “Take the service stair
toward the practice ring,” then choose “Step into the practice ring” at the
Narrow Route. End a combat action and let the Rain Wraith respond (a miss
still ends indifference); inspect `c` to confirm only the indifference overlay
ended. Use `m`, choose `W`, and confirm the one-hour wait;
the original fear returns with its saved duration. Quit and reopen the same
fixture to confirm the restored condition survives resume. The automated
regressions also cover both charm and fear, exact condition provenance,
round-duration restoration, trigger replay for attacks and spell damage,
old-save defaults, content validation, and exact `.242` / `.243` migrations.

Run `./scripts/prepare-draught-antidote-playtest.ps1` with a fresh destination
to exercise the antidote. Brew both potions with `b`, use the Draught from
`I`, then try the Elixir. Open `c` to confirm the Draught remains active.

## Strengthening Solution - 2026-12-22

- [x] Add the source ingredients and potion to both Wands & Wizards catalogs.
  Add the Academy formula and ingredient stock.
- [x] Project a ruleset-defined ability minimum while its condition is active
  on the world or duel clock. Keep source scores unchanged.
- [x] Consume a dose without applying or refreshing the condition when the
  effective score already meets the minimum. Check replay and expiry.
- [x] Verify the exact Academy .233 save upgrade and terminal brewing, use,
  character sheet, and resume.

Run `./scripts/prepare-strengthening-solution-playtest.ps1` with a fresh
destination. Play the copy, brew with `b`, and use the dose from `I`.
Open `c` to see Strength 21. Wait an hour to see the original score.

## Befuddlement Draught - 2026-12-22

- [x] Add the source ingredients, potion, Academy formula, and shop stock.
- [x] Apply one hour of disadvantage to Intelligence and Wisdom scene,
  crafting, cipher, and stabilization checks. Preserve normal cancellation
  when advantage also applies.
- [x] Grant advantage on saves against frightened conditions except those
  tagged as Dementor fear. Validate the ruleset references and test both clocks.
- [x] Verify the exact Academy .234 save upgrade and terminal brewing, use,
  resume, and the Charms Assessment disadvantage.
- [x] Extend the condition check modifier to specialized casting checks that
  bypass the shared ability-check paths.
  - [x] Apply the configured casting ability, condition disadvantage, armor
    impairment, and exhaustion to higher-level dispel checks. Validate the
    roll during replay and consume a stored Foresight roll only once across
    multiple dispel checks.
  - [x] Apply the same casting checks to Langlock's verbal interruption.
    Preserve the historical unmodified roll for older saved interruptions.
    Verify Foresight replacement and show the pending reaction in transcript
    mode as well as the interactive terminal.

The audit of current specialized casting paths is complete. The Wands &
Wizards profiles define Intelligence advantage for Baruffio's Brain Elixir and
Intelligence/Wisdom disadvantage for Befuddlement Draught. Higher-level dispels
and Langlock interruptions use the shared casting-check parameters and replay
validation. The other modeled spell contest, Depulso's Strength (Athletics)
check, has no matching Strength check modifier in these profiles. Revisit the
audit when a new source-backed specialized check or condition modifier is added.

Run `./scripts/prepare-befuddlement-draught-playtest.ps1` with a fresh
destination. Brew with `b`, travel to Academy Grounds, and use the dose from
`I`. Open `c` to see the condition, then open `X` for the assessment.

## Elixir to Induce Euphoria - 2026-12-22

- [x] Add peppermint, shrivelfigs, wormwood infusion, and the elixir to both
  Wands & Wizards catalogs. Add the Academy formula and shop stock.
- [x] Apply one hour of psychic resistance and disadvantage on Dexterity
  (Stealth), Charisma (Intimidation), and Charisma (Deception) checks.
- [x] Validate the skill rules and test matching abilities, unrelated checks,
  resistance, and expiry. Verify the exact Academy .235 save upgrade.
- [x] Verify brewing, use, resume, and a Deception check in the terminal.

Run `./scripts/prepare-elixir-to-induce-euphoria-playtest.ps1` with a fresh
destination. Brew with `b`, use the elixir from `I`, and open `c` to see the
condition. Return to the scene and choose the first option to see the
Deception check with disadvantage.

## Befuddlement and dispel checks - 2026-12-22

- [x] Cover higher-level Finite Incantatem, Reparifarge, and Dispel Magic
  checks through the shared dispel resolver. Validate the recorded dice,
  casting modifier, and roll mode during replay.
- [x] Test matching and unrelated abilities, exhaustion, forged rolls, and
  Foresight across multiple checks. Verify the isolated terminal route and
  resume.

Run `./scripts/prepare-befuddlement-dispel-playtest.ps1` with a fresh
destination. Play the copy, press `p`, select Finite Incantatem, press `z`,
and confirm. The seeded Intellect caster rolls with disadvantage against the
higher-level effect. Resume to check the saved condition and duel state.

## Wit-Sharpening Potion - 2026-12-23

- [x] Add the source ingredients and potion to both Wands & Wizards catalogs.
  Add the Academy formula and apothecary stock.
- [x] Apply one-hour Intelligence and Wisdom minimums of 20 independently.
  Preserve higher source scores and consume a dose without effect when both
  scores already meet the minimum and no matching antidote target is active.
- [x] Remove and prevent Befuddlement Draught while the potion lasts, including
  when both scores already meet the minimum. Other antidote targets await
  their own modeled effects.
- [x] Cover replay, expiry, exact Academy .237 save migration, and brewing and
  resume in the terminal.

Run `./scripts/prepare-wit-sharpening-playtest.ps1` with a fresh destination.
Play the copy, brew with `b`, then use the potion from `I`. Open `c` to see
the effective scores and confirm Befuddlement is absent.

## Baruffio's Brain Elixir - 2026-12-23

- [x] Add the elixir and a one-hour Intelligence check advantage to both
  Wands & Wizards catalogs. Apply it to scene, crafting, cipher, stabilization,
  and casting checks, with normal cancellation of disadvantage.
- [x] Remove and prevent Befuddlement Draught while the elixir lasts. Preserve
  unrelated effects. Other listed antidote targets await their modeled effects.
- [x] Offer a finished dose at the Academy apothecary and preserve existing
  stock during the exact .238 save upgrade. The source does not list a recipe.
- [x] Cover condition scope, expiry, cancellation, invalid references, and the
  terminal purchase, use, investigation, and resume route.

Run `./scripts/prepare-baruffios-brain-elixir-playtest.ps1` with a fresh
destination. Play the copy, open `S` and buy the elixir. Use it from `I`,
then investigate the gate's concealed hinges. The check has advantage.
Open `c` after resuming to inspect the elixir's remaining duration.

## Infirma Cerebra antidotes - 2026-12-23

- [x] Link Baruffio's Brain Elixir and Wit-Sharpening Potion to the
  Infirma Cerebra condition listed on Wands & Wizards PDF pages 43 and 48.
- [x] Remove the drinker's matching active spell condition and preserve its
  recorded provenance. Apply Wit-Sharpening even when both ability scores
  already meet its minimums.
- [x] Verify replay, both catalogs, the exact Academy .239 save upgrade, and
  both isolated terminal routes. Preserve unrelated conditions and stock.

Run `./scripts/prepare-infirma-antidote-playtest.ps1 -Destination target/infirma-baruffio -Potion Baruffio`
or use `-Potion Wit` with a fresh destination. Play the copy, open inventory
with `I`, select the potion, and confirm. Infirma Cerebra disappears while
the opponent's Impedimenta remains. Quit and resume to inspect the potion.
The source names an antidote and gives no lasting immunity to the spell.
Other listed antidote targets remain open until their effects are modeled.

## Beautification Potion - 2026-12-23

- [x] Add the source's ten-minute potion to both Wands & Wizards catalogs.
  Apply a d4 to matching Charisma checks for Deception, Performance, and
  Persuasion while the player condition is active.
- [x] Preserve advantage, disadvantage, Foresight, and Heroic Inspiration
  handling with the additional die. Validate the configured skill bonuses.
- [x] Offer a finished dose at the Academy apothecary and preserve existing
  stock in the exact .240 save upgrade. The source supplies no brewing formula.
- [x] Verify the isolated inventory, Deception, and resume route. The full
  workspace gate passed with 1,786 tests.

Run `./scripts/prepare-beautification-potion-playtest.ps1` with a fresh
`-Destination`. Play the copy, open `I`, select the potion, and confirm.
Return to the scene and choose the impersonation. The check includes a d4.
Quit and resume, then open `c` to see the remaining duration.

## Shield versus Magic Missile — 2026-12-29

- [x] Model Shield's reaction to a hit or to Magic Missile targeting the
  player in the D&D 2014 and 2024 SRD rulesets. A typed incoming-spell ID
  keeps the trigger specific to Magic Missile; the Shield condition grants
  +5 AC and force immunity only to that spell.
- [x] Require an active validated hostile spell, direct player targeting, an
  available reaction, a known and prepared Shield, and an available slot.
  Resolve the incoming spell after Shield applies; replay verifies the same
  spell-scoped immunity. Reject mismatched incoming spells without gameplay
  mutation.
- [x] Add the reaction choice to the interactive and transcript menus. Save
  migration keeps schema 11 and accepts the exact 2014 `.40` and 2024 `.43`
  Wizard predecessors while preserving older published fingerprint mappings.
  Current content is standalone/embedded 2014 `.41`, standalone 2024 `.48`,
  2014 Wizard `.1.2`, and 2024 Wizard `.1.14`.
- [x] Verify core eligibility, damage immunity, replay, pending save/resume,
  rejection, content references, and the 80x24 terminal selection path.
- [x] Play the isolated terminal route with
  `./scripts/prepare-2014-shield-magic-missile-playtest.ps1`, then run
  `storyforge-tui play --pack target/2014-shield-magic-missile-playtest`.
  Enter the practice circle, take a turn, then choose Shield when the Practice
  Echo casts Magic Missile. Confirm no HP loss, one slot spent, and the saved
  encounter resumes in round two.


## Aguamenti flame-dousing cone — 2026-12-31

- [x] Model Aguamenti as the local Wands & Wizards page 66 describes it:
  a self-originating, forward 30-foot cone lasting ten combat rounds.
  It removes tagged exposed flames from tracked combatants inside the cone.
- [x] Keep area upkeep deterministic through replay. A maintained cone removes
  exposed flames that enter its duel-axis coverage and suppresses later flame
  conditions applied there. Skipping upkeep ends the dedicated area.
- [x] Cover spell resolution, caster movement, coverage, skipped upkeep,
  entering flames, catalog references, spellbook preview, and save/resume.
  Academy advances 1.4-storyforge.246 to .247 and campaign .1.230 to .1.231;
  standalone W&W advances .231 to .232. Exact Academy predecessor
  fingerprints and standalone adjacent-patch compatibility pass. Save schema
  12 remains current.
- [x] Split area resolution into focused effect, condition, push, and targeting
  modules. Preserve engine entry points and behavior.
- [x] Verify the interactive 80x24 spellbook route and resume. The cone clears
  both seeded Incendio Glacia conditions and resumes in round 2 with nine
  rounds remaining.

Scenery and unattended fires are not represented. Coverage uses the current
one-dimensional duel axis and applies to conditions on tracked combatants.

For a fresh isolated terminal copy, set a new destination before preparing it:

    $env:STORYFORGE_AGUAMENTI_PLAYTEST_DESTINATION = 'target/aguamenti-playtest'
    cargo test -p storyforge-tui --bin storyforge-tui --all-features --locked prepare_aguamenti_terminal_fixture -- --ignored
    cargo run -p storyforge-tui --locked -- play --pack target/aguamenti-playtest

At 80x24, press p, select Aguamenti, press z, and confirm with Enter. Quit
and relaunch the same copy; round 2 and the remaining cone duration should be
saved.
