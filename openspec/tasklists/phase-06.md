# Phase 06 tasklist: magic, inventory, economy, and crafting

- Status: Core checkpoints 1–4 pass. Checkpoint 5's current inventory,
  economy, magic, loot, recipe, and ruleset integrations are implemented;
  checkpoint 6 now has craft preview, inventory, shop, and spellbook screens.
  Phase 6 remains active for individual class and school feature mechanics,
  Resistant Spell and other Metamagic transformations, condition rules,
  multiclass progression, and broader spell support. Extended Spell now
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
  duels. Episkey, Stupefy, Rennervate, and Reparifors have source-backed
  effects in both packs. Ferula restores twice the casting ability modifier
  to a visible target within 30 feet when it has at most half its maximum HP.
  Technique's level-20 Sorcerous Restoration returns four Sorcery Points on a
  short rest, capped at maximum; long rests still restore the full resource.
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
  The PDF's speed-halving clause remains unsupported because this combat model
  has no movement-speed actions. Both W&W catalogs disclose this limit. Academy
  0.1.35 / embedded W&W 1.4-storyforge.37; standalone W&W 1.4-storyforge.32.
  The exact Academy .36-to-.37 upgrade preserves state; schema 10 is unchanged.
  Flipendo now makes a Strength save against the caster's spell DC at 60 feet;
  failure deals 1d10 bludgeoning and success halves it. Its push and prone
  clauses remain open pending movement and standing actions. Both W&W catalogs
  disclose this limit. Academy 0.1.36 / embedded W&W 1.4-storyforge.38;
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
  Bandaging and Medicine stabilization benefits remain open. The
  Natural Remedies feature also promises the Star Grass Salve recipe. The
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
  replay. Preparation requires a prepared-spell profile and a rest-safe
  location. Root exploration casts apply typed `SceneFlag` effects and replay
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
  snapshots without mutation. Preparation requires a prepared-spell profile and
  a rest-safe world location. No persistent gameplay field or save schema
  change was added; the recalculated-slot event level has a serde default.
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
  spells with their level, school, and description; allow prepared-profile
  characters to toggle leveled spells through `GameCommand::Magic`. Keep
  known-spell profiles such as W&W unprepared; core remains authoritative for
  cast legality, rest safety, and preparation capacity. `z` stages a cast with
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
  resistances, and area targeting remain unsupported.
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
  Advantage. Rennervate removes Unconscious from a visible living target within
  10 feet. The PDF's optional beast targeting and full condition rules remain
  open. Save schema 10 is unchanged.
- [x] On a natural-20 ranged spell attack, double the on-hit damage dice.
  Critical state is derived from the kept d20 in the recorded attack roll;
  replay rebuilds the same damage effect. Healing and condition effects are not
  doubled. A forged single-die critical damage snapshot is rejected.
- [x] Implement the healing part of Reparifors from its W&W spell entry in both
  catalogs: restore 1d8 hit points, with one additional d8 per slot level above
  first, to a visible target at touch range. Touch maps to five feet because the
  current targeting model uses numeric ranges. Unlike Episkey and Rennervate,
  this spell's source does not exclude undead or constructs. The disease and
  condition cures remain open.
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
  is disclosed but unsupported because movement speed is not modeled. The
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
  so save schema 11 stays current. Academy .44-to-.45 save migration passes;
  standalone W&W stays at .39 because it has no parallel creation choices.
- [ ] Add source-backed typed effects for the remaining W&W spells and the
  broader actor, saving-throw variants, resistance, and area mechanics they
  require. Conjunctivia's source-specific magical-resistance vulnerability is
  implemented; general resistance and area effects remain open. Diffindo's
  object-cutting and upcast multi-target/size clauses also remain unsupported.

Manual Episkey check: choose Episkey after the wand during character creation.
With missing HP, open `p`, highlight Episkey, and press `z`. Confirm the preview
shows the player, a bonus action, and 2d4 plus the casting ability modifier.
Press Enter, then check HP on `c` and the healing roll in `v`. In a duel, the
round stays the same until the player takes an action. Resume the save and
verify that the slot and the round's bonus action remain spent. With a higher
slot available, use Right on the cast preview to check that one d4 is added per
level above first.

Manual Reparifors check: use an Academy spellbook fixture with Reparifors known
and a visible target within five feet. With the target missing HP, cast at slot
level 1 and verify the roll contains 1d8 healing. Repeat at slot level 2 and
verify it contains 2d8. Save and resume, then confirm the healed HP and spent
slot remain. The current build does not remove diseases or conditions.

Manual Ferula check: use an Academy spellbook fixture with Ferula known, a
visible target within 30 feet, and the target at half HP or less. Confirm the
preview states twice the casting ability modifier and the half-HP limit. Cast
and verify the modifier-only healing roll in the dice tray and updated HP on
the character sheet. Repeat with the target above half HP and confirm the cast
is rejected without spending a slot or changing HP. Save and resume after a
successful cast and confirm the result and slot use persist. Bandages and
Medicine stabilization benefits are not available yet.

Manual Stupefy/Rennervate check: use a W&W duel fixture with Stupefy and
Rennervate known. Cast Stupefy against an opponent 60 feet away and confirm the
preview locks to that opponent. Force a hit, then check that the opponent skips
its response and that an attack against it has Advantage. Inspect the displayed
condition duration and verify it loses one round on each turn; upcast in
separate fixtures at slot levels 3 and 4 to confirm the configured one-hour and
eight-hour durations. Force a miss and verify no condition is applied and the
opponent responds normally. Try a target beyond 60 feet and confirm rejection
leaves spell slots and RNG unchanged. Cast Rennervate on a visible opponent
within 10 feet and verify Unconscious is removed and the opponent acts again.
The beast-target option described by the PDF is not supported yet.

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
available slot level and cantrip increases are rejected. Extended Spell should
double Stupefy's on-hit Unconscious duration after upcasting, up to 24 hours;
spells without an eligible typed condition duration should reject without
spending the slot or Sorcery Points. Other spell transformations and Resistant
Spell remain unimplemented. Conditions should appear in the duel
panel and their round count should drop after each round. In the W&W duel
fixture, Stupefy should apply Unconscious only on a hit; the opponent should
skip its response and attacks against it should gain Advantage. A missed cast
must not change the condition list. Rennervate should remove Unconscious from a
visible target within 10 feet.

Manual Densaugeo check: use an Academy duel save with Densaugeo known and a
visible opponent within 60 feet. Stage the spell in `p`, confirm the preview
shows one ranged spell attack and 2d8 psychic damage, then select a 2nd-level
slot and verify one extra d8 appears. On a hit, check the opponent takes the
damage and its next attack uses Disadvantage; the one-round condition should
expire after that response. Save and resume to check the spent slot and combat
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
describes the failure push, the fixed five-foot success push, and unsupported
prone. Confirm the preview shows a Strength save and the two damage and push
branches. With a +3 spellcasting modifier, force a failed save and verify a
15-foot push; force a successful save and verify a five-foot push. Check the
recorded rolls, result, HP, opponent distance, and spent slots. Save and resume
to confirm distance and slot counts persist. Prone remains inactive because
the duel has no standing action.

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
