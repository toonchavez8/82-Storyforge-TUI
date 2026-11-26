use std::collections::BTreeMap;

use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::{
    Ability, CharacterResource, CombatAction, CombatActor, CombatCondition, CombatOutcome,
    CombatState, CombatTarget, CraftOutcome, CraftingCheckResult, CraftingCommand, CraftingError,
    CraftingEvent, CraftingIngredientPreview, CraftingPreview, CraftingRules, DiceGroup, DiceRoll,
    DiceRollRequest, DuelSetup, GameCommand, GameEvent, GameState, InventoryRules, JourneySetup,
    LootRules, MagicCommand, MagicRules, QuestFacts, QuestRules, QuestSchoolCommand,
    QuestSchoolEvent, RulesetCatalog, SceneChoiceSelection, SceneEffect, SpellCastResolution,
    SpellEffect, SpellEffectApplication, TargetedSpellCast, ability_modifier,
    derive_character_with_equipment, handle_item_command_with_character, proficiency_bonus,
    roll_dice,
};

/// Owns the authoritative game state and processes player commands.
///
/// The engine follows a simple command → event → state flow:
///
/// 1. Receive a `GameCommand`.
/// 2. Produce one or more `GameEvent`s.
/// 3. Apply those events to the game state.
/// 4. Record the events in the event log.
///
#[derive(Debug)]
pub struct GameEngine {
    /// Current state of the game.
    state: GameState,

    /// Random number generator used for deterministic gameplay.
    ///
    /// Because the RNG is seeded, the same sequence of commands with the same
    /// seed will always produce the same results.
    rng: ChaCha8Rng,

    /// Inventory rules supplied by the active content pack.
    inventory_rules: InventoryRules,

    /// Typed ruleset definitions used to derive equipment-aware gameplay values.
    ruleset_catalog: RulesetCatalog,

    /// Campaign-authored loot tables and one-time loot containers.
    loot_rules: LootRules,

    /// Profile-specific rules for learning, preparing, and casting spells.
    magic_rules: MagicRules,

    /// Validated campaign recipes and their checks, tools, locations, and time costs.
    crafting_rules: CraftingRules,

    /// Validated campaign quest definitions used by root commands.
    quest_rules: QuestRules,

    /// Validated runtime shop locations, when the campaign supplied them.
    shop_locations: Option<BTreeMap<crate::ContentId, crate::ContentId>>,
}

/// Borrowed rule catalogs used during one command dispatch.
struct RuntimeRules<'a> {
    inventory: &'a InventoryRules,
    ruleset: &'a RulesetCatalog,
    loot: &'a LootRules,
    magic: &'a MagicRules,
    crafting: &'a CraftingRules,
    quests: &'a QuestRules,
    shop_locations: Option<&'a BTreeMap<crate::ContentId, crate::ContentId>>,
}

impl GameEngine {
    /// Creates a new game engine.
    ///
    /// # Parameters
    ///
    /// * `seed` - Seed used to initialize the random number generator.
    ///
    /// # Returns
    ///
    /// A new engine with a default game state and a deterministic RNG.
    #[must_use]
    pub fn new(state: GameState, seed: u64) -> Self {
        Self::new_with_inventory_rules(state, seed, InventoryRules::default())
    }

    /// Creates a game engine with inventory rules from a validated content pack.
    #[must_use]
    pub fn new_with_inventory_rules(
        state: GameState,
        seed: u64,
        inventory_rules: InventoryRules,
    ) -> Self {
        Self::new_with_ruleset(state, seed, inventory_rules, RulesetCatalog::default())
    }

    /// Creates an engine using the inventory rules and catalog from a validated ruleset.
    #[must_use]
    pub fn new_with_ruleset(
        state: GameState,
        seed: u64,
        inventory_rules: InventoryRules,
        ruleset_catalog: RulesetCatalog,
    ) -> Self {
        Self::new_with_loot_rules(
            state,
            seed,
            inventory_rules,
            ruleset_catalog,
            LootRules::default(),
        )
    }

    /// Creates an engine with all validated campaign gameplay rules.
    #[must_use]
    pub fn new_with_loot_rules(
        state: GameState,
        seed: u64,
        inventory_rules: InventoryRules,
        ruleset_catalog: RulesetCatalog,
        loot_rules: LootRules,
    ) -> Self {
        Self::new_with_magic_rules(
            state,
            seed,
            inventory_rules,
            ruleset_catalog,
            loot_rules,
            MagicRules::default(),
        )
    }

    /// Creates an engine with explicit fallback spellcasting rules.
    ///
    /// A class-specific policy from `ruleset_catalog` takes precedence when
    /// the installed character has one. Preparation availability comes from
    /// the current world location. Ordinary magic commands keep learning
    /// closed; the root level-up command opens a temporary learning context
    /// while it validates and applies the class progression step.
    #[must_use]
    pub fn new_with_magic_rules(
        state: GameState,
        seed: u64,
        inventory_rules: InventoryRules,
        ruleset_catalog: RulesetCatalog,
        loot_rules: LootRules,
        magic_rules: MagicRules,
    ) -> Self {
        Self::new_with_crafting_rules(
            state,
            seed,
            inventory_rules,
            ruleset_catalog,
            loot_rules,
            magic_rules,
            CraftingRules::default(),
        )
    }

    /// Creates an engine with validated campaign crafting rules.
    #[must_use]
    pub fn new_with_crafting_rules(
        mut state: GameState,
        seed: u64,
        inventory_rules: InventoryRules,
        ruleset_catalog: RulesetCatalog,
        loot_rules: LootRules,
        magic_rules: MagicRules,
        crafting_rules: CraftingRules,
    ) -> Self {
        if state.scene_history.is_empty() {
            state.scene_history.push(state.active_scene.clone());
        }
        let seed = if state.rng_seed == 0 {
            state.rng_seed = seed;
            seed
        } else {
            state.rng_seed
        };
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        for _ in 0..state.rng_counter {
            let _ = rng.next_u32();
        }
        Self {
            state,
            rng,
            inventory_rules,
            ruleset_catalog,
            loot_rules,
            magic_rules,
            crafting_rules,
            quest_rules: QuestRules::default(),
            shop_locations: None,
        }
    }

    /// Installs quest definitions used by root quest commands.
    #[must_use]
    pub fn with_quest_rules(mut self, quest_rules: QuestRules) -> Self {
        self.quest_rules = quest_rules;
        self
    }

    /// Restricts root shop transactions to the campaign-authored world locations.
    ///
    /// The location map is runtime content configuration, not saved gameplay
    /// state. Event replay must receive the same map through
    /// [`apply_events_with_crafting_rules_and_shop_locations`].
    #[must_use]
    pub fn with_shop_locations(
        mut self,
        locations: BTreeMap<crate::ContentId, crate::ContentId>,
    ) -> Self {
        self.shop_locations = Some(locations);
        self
    }

    /// Returns an immutable reference to the current game state.
    ///
    /// Callers can inspect the state without being able to modify it directly.
    #[must_use]
    pub fn state(&self) -> &GameState {
        &self.state
    }

    /// Previews a learned recipe without rolling or changing game state.
    ///
    /// The result includes the current check modifier, ingredient quantities,
    /// projected clock time, and schedule hooks that the craft will reach.
    ///
    /// # Returns
    ///
    /// `None` when the recipe is not registered or is structurally invalid.
    #[must_use]
    pub fn crafting_preview(&self, recipe_id: &crate::ContentId) -> Option<CraftingPreview> {
        let recipe = self.crafting_rules.recipe(recipe_id)?;
        let check = recipe.check.clone()?;
        let modifier_result = crafting_check_modifier(&self.state, &self.ruleset_catalog, &check);
        let mut blocked_reason = validate_crafting_context(&self.state, recipe_id, recipe).err();
        if blocked_reason.is_none()
            && let Err(reason) = &modifier_result
        {
            blocked_reason = Some(reason.clone());
        }

        let ingredients = recipe
            .ingredients
            .iter()
            .map(|ingredient| CraftingIngredientPreview {
                item: ingredient.item.clone(),
                required: ingredient.quantity,
                available: self
                    .state
                    .inventory
                    .stacks()
                    .get(&ingredient.item)
                    .copied()
                    .unwrap_or_default(),
            })
            .collect::<Vec<_>>();
        if blocked_reason.is_none()
            && let Some(ingredient) = ingredients
                .iter()
                .find(|ingredient| ingredient.available < ingredient.required)
        {
            blocked_reason = Some(format!(
                "{} requires {} but only {} are available",
                ingredient.item, ingredient.required, ingredient.available
            ));
        }

        let (current_minute, completion_minute, due_schedules) =
            self.state
                .world
                .as_ref()
                .map_or((None, None, Vec::new()), |world| {
                    let completion = world
                        .clock
                        .total_minutes
                        .saturating_add(u64::from(recipe.duration_minutes));
                    let due = world
                        .schedules
                        .iter()
                        .filter(|hook| {
                            hook.at_minute <= completion
                                && !world.triggered_schedules.contains(&hook.id)
                        })
                        .map(|hook| hook.id.clone())
                        .collect();
                    (Some(world.clock.total_minutes), Some(completion), due)
                });

        Some(CraftingPreview {
            recipe: recipe.id.clone(),
            check,
            check_modifier: modifier_result.ok(),
            ingredients,
            duration_minutes: recipe.duration_minutes,
            current_minute,
            completion_minute,
            due_schedules,
            blocked_reason,
        })
    }

    /// Executes a player command.
    ///
    /// The command itself never modifies the game state directly. Instead it is
    /// converted into one or more events, those events are applied to the
    /// state, and finally they are appended to the event log.
    ///
    /// # Parameters
    ///
    /// * `command` - The player action to execute.
    ///
    /// # Returns
    ///
    /// The list of events produced while handling the command.
    #[allow(clippy::needless_pass_by_value)]
    pub fn dispatch(&mut self, command: GameCommand) -> Vec<GameEvent> {
        // Determine what should happen.
        let events = handle_command_with_rng(
            &self.state,
            &command,
            &RuntimeRules {
                inventory: &self.inventory_rules,
                ruleset: &self.ruleset_catalog,
                loot: &self.loot_rules,
                magic: &self.magic_rules,
                crafting: &self.crafting_rules,
                quests: &self.quest_rules,
                shop_locations: self.shop_locations.as_ref(),
            },
            &mut self.rng,
        );

        // Apply the resulting events to the game state.
        apply_events_with_crafting_and_shop_locations(
            &mut self.state,
            &events,
            &self.inventory_rules,
            &self.loot_rules,
            &self.ruleset_catalog,
            &self.magic_rules,
            &self.crafting_rules,
            self.shop_locations.as_ref(),
            &self.quest_rules,
        );

        // Preserve a history of everything that happened.
        self.state.event_log.extend(events.iter().cloned());

        events
    }

    /// Returns the next deterministic random `u32`.
    ///
    /// The sequence is entirely determined by the seed supplied when the
    /// `GameEngine` was created, making gameplay reproducible in tests.
    #[must_use]
    pub fn next_random_u32(&mut self) -> u32 {
        self.state.rng_counter = self.state.rng_counter.saturating_add(1);
        self.rng.next_u32()
    }
}

/// Converts a command into a list of game events.
///
/// This function contains the game's rules. It examines the current state
/// and decides which events should occur, but it does **not** mutate the
/// state itself.
///
/// Keeping event generation separate from event application makes the logic
/// easier to test and replay.
#[must_use]
pub fn handle_command(state: &GameState, command: &GameCommand) -> Vec<GameEvent> {
    handle_command_with_inventory_rules(state, command, &InventoryRules::default())
}

/// Converts a command into events using the active pack's inventory rules.
#[must_use]
pub fn handle_command_with_inventory_rules(
    state: &GameState,
    command: &GameCommand,
    inventory_rules: &InventoryRules,
) -> Vec<GameEvent> {
    let mut rng = ChaCha8Rng::seed_from_u64(state.rng_seed);
    for _ in 0..state.rng_counter {
        let _ = rng.next_u32();
    }
    handle_command_with_rng(
        state,
        command,
        &RuntimeRules {
            inventory: inventory_rules,
            ruleset: &RulesetCatalog::default(),
            loot: &LootRules::default(),
            magic: &MagicRules::default(),
            crafting: &CraftingRules::default(),
            quests: &QuestRules::default(),
            shop_locations: None,
        },
        &mut rng,
    )
}

/// Converts a command into events using the engine-owned random stream.
#[must_use]
fn handle_command_with_rng(
    state: &GameState,
    command: &GameCommand,
    runtime_rules: &RuntimeRules<'_>,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    match command {
        GameCommand::SelectNextChoice { choice_count }
        | GameCommand::SelectPreviousChoice { choice_count } => {
            handle_choice_navigation(state, command, *choice_count)
        }
        GameCommand::InstallCharacter { character } => {
            if state.player_character.is_some() {
                vec![GameEvent::CommandRejected {
                    reason: "a player character is already installed".to_owned(),
                }]
            } else {
                vec![GameEvent::CharacterInstalled {
                    character: character.clone(),
                }]
            }
        }
        GameCommand::InstallCharacterAggregate { character } => {
            if state.character.is_some() {
                vec![GameEvent::CommandRejected {
                    reason: "a generic character aggregate is already installed".to_owned(),
                }]
            } else {
                vec![GameEvent::CharacterAggregateInstalled {
                    character: character.clone(),
                }]
            }
        }
        GameCommand::InstallWorld { world } => {
            if state.world.is_some() {
                vec![GameEvent::CommandRejected {
                    reason: "campaign world data is already installed".to_owned(),
                }]
            } else {
                vec![GameEvent::WorldInstalled {
                    world: world.clone(),
                }]
            }
        }
        GameCommand::ChooseSceneChoice { choice } => {
            resolve_scene_choice(state, choice, runtime_rules.ruleset, rng)
        }
        GameCommand::RollDice { request } => roll_request(request, rng),
        GameCommand::StartDuel { setup } => start_duel(state, setup),
        GameCommand::CombatAction { action } => {
            resolve_combat_action(state, *action, runtime_rules.ruleset, rng)
        }
        GameCommand::StartTravel { journey } => start_travel(state, journey, rng),
        GameCommand::AdvanceJourney => advance_journey(state),
        GameCommand::Rest => rest(state, runtime_rules.ruleset),
        GameCommand::ShortRest => short_rest(state, runtime_rules.ruleset),
        GameCommand::Item(item_command) => {
            handle_game_item_command(state, runtime_rules, rng, item_command)
        }
        GameCommand::Magic(magic_command) => handle_game_magic_command(
            state,
            runtime_rules.ruleset,
            runtime_rules.magic,
            magic_command,
        ),
        GameCommand::FlexibleCasting { action } => {
            handle_flexible_casting(state, runtime_rules.ruleset, *action)
        }
        GameCommand::CastSpellAtTarget { .. }
        | GameCommand::CastFreeSpellAtTarget { .. }
        | GameCommand::CastSpellAtTargetWithMetamagic { .. }
        | GameCommand::CastFreeSpellAtTargetWithMetamagic { .. }
        | GameCommand::CastSpellAtTargetWithAdjustments { .. } => {
            handle_game_targeted_spell_command(
                state,
                runtime_rules.ruleset,
                runtime_rules.magic,
                command,
                rng,
            )
        }
        GameCommand::LevelUp(selection) => {
            crate::level_up::handle_level_up(state, runtime_rules.ruleset, selection, rng)
        }
        GameCommand::CraftRecipe { recipe } => handle_game_crafting_command(
            state,
            runtime_rules.inventory,
            runtime_rules.ruleset,
            runtime_rules.crafting,
            recipe,
            rng,
        ),
        GameCommand::QuestSchool(command) => {
            handle_game_quest_command(state, runtime_rules.ruleset, runtime_rules.quests, command)
        }
    }
}

fn handle_game_targeted_spell_command(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    command: &GameCommand,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let request = match command {
        GameCommand::CastSpellAtTarget {
            spell,
            slot_level,
            character_level,
            target,
        } => TargetedSpellCastRequest {
            spell: spell.clone(),
            slot_level: *slot_level,
            free_cast_resource: None,
            character_level: *character_level,
            target: *target,
            metamagic_options: Vec::new(),
            fierce_spell_level_increase: 0,
            condition_to_remove: None,
        },
        GameCommand::CastFreeSpellAtTarget {
            spell,
            resource,
            cast_level,
            character_level,
            target,
        } => TargetedSpellCastRequest {
            spell: spell.clone(),
            slot_level: Some(*cast_level),
            free_cast_resource: Some(resource.clone()),
            character_level: *character_level,
            target: *target,
            metamagic_options: Vec::new(),
            fierce_spell_level_increase: 0,
            condition_to_remove: None,
        },
        GameCommand::CastSpellAtTargetWithMetamagic {
            spell,
            slot_level,
            character_level,
            target,
            metamagic_options,
        } => TargetedSpellCastRequest {
            spell: spell.clone(),
            slot_level: *slot_level,
            free_cast_resource: None,
            character_level: *character_level,
            target: *target,
            metamagic_options: metamagic_options.clone(),
            fierce_spell_level_increase: 0,
            condition_to_remove: None,
        },
        GameCommand::CastFreeSpellAtTargetWithMetamagic {
            spell,
            resource,
            cast_level,
            character_level,
            target,
            metamagic_options,
        } => TargetedSpellCastRequest {
            spell: spell.clone(),
            slot_level: Some(*cast_level),
            free_cast_resource: Some(resource.clone()),
            character_level: *character_level,
            target: *target,
            metamagic_options: metamagic_options.clone(),
            fierce_spell_level_increase: 0,
            condition_to_remove: None,
        },
        GameCommand::CastSpellAtTargetWithAdjustments {
            spell,
            slot_level,
            free_cast_resource,
            character_level,
            target,
            metamagic_options,
            fierce_spell_level_increase,
            condition_to_remove,
        } => TargetedSpellCastRequest {
            spell: spell.clone(),
            slot_level: *slot_level,
            free_cast_resource: free_cast_resource.clone(),
            character_level: *character_level,
            target: *target,
            metamagic_options: metamagic_options.clone(),
            fierce_spell_level_increase: *fierce_spell_level_increase,
            condition_to_remove: condition_to_remove.clone(),
        },
        _ => return rejected_command("the command is not a targeted spell cast".to_owned()),
    };
    handle_game_targeted_spell_cast(state, ruleset_catalog, magic_rules, &request, rng)
}

fn handle_choice_navigation(
    state: &GameState,
    command: &GameCommand,
    choice_count: usize,
) -> Vec<GameEvent> {
    if choice_count == 0 {
        return vec![GameEvent::CommandRejected {
            reason: "the active scene has no choices".to_owned(),
        }];
    }

    let previous = state.selected_choice;

    let current = match command {
        GameCommand::SelectNextChoice { .. } => (previous + 1) % choice_count,
        GameCommand::SelectPreviousChoice { .. } => {
            previous.checked_sub(1).unwrap_or(choice_count - 1)
        }
        _ => unreachable!("only navigation commands are passed to this helper"),
    };
    let next_turn = state.turn.saturating_add(1);
    vec![
        GameEvent::ChoiceSelectionChanged { previous, current },
        GameEvent::TurnAdvanced { turn: next_turn },
    ]
}

fn handle_game_item_command(
    state: &GameState,
    runtime_rules: &RuntimeRules<'_>,
    rng: &mut ChaCha8Rng,
    command: &crate::ItemCommand,
) -> Vec<GameEvent> {
    if let crate::ItemCommand::UseItem { instance } = command {
        let mut candidate_rng = rng.clone();
        return match plan_item_use(state, runtime_rules, *instance, &mut candidate_rng) {
            Ok((events, _)) => {
                *rng = candidate_rng;
                events
            }
            Err(reason) => vec![GameEvent::Item(Box::new(
                crate::ItemEvent::ItemCommandRejected { reason },
            ))],
        };
    }
    let inventory_rules = runtime_rules.inventory;
    let loot_rules = runtime_rules.loot;
    let shop_id = match command {
        crate::ItemCommand::BuyItem { quote } => Some(quote.shop()),
        crate::ItemCommand::SellStack { quote }
        | crate::ItemCommand::SellUniqueItem { quote, .. } => Some(quote.shop()),
        _ => None,
    };
    if let Some(shop_id) = shop_id
        && let Some(reason) = shop_location_rejection(state, shop_id, runtime_rules.shop_locations)
    {
        return vec![GameEvent::Item(Box::new(
            crate::ItemEvent::ItemCommandRejected { reason },
        ))];
    }

    let item_events = match command {
        crate::ItemCommand::TakeLoot { container } => vec![crate::loot::handle_loot_claim(
            state,
            inventory_rules,
            loot_rules,
            rng,
            container,
        )],
        crate::ItemCommand::BuyItem { quote } => vec![crate::commerce::handle_buy_item(
            &state.inventory,
            state.money,
            &state.shops,
            inventory_rules,
            quote,
        )],
        crate::ItemCommand::SellStack { quote } => vec![crate::commerce::handle_sell_item(
            &state.inventory,
            &state.equipment,
            state.money,
            &state.shops,
            inventory_rules,
            quote,
            None,
        )],
        crate::ItemCommand::SellUniqueItem { quote, instance } => {
            vec![crate::commerce::handle_sell_item(
                &state.inventory,
                &state.equipment,
                state.money,
                &state.shops,
                inventory_rules,
                quote,
                Some(*instance),
            )]
        }
        _ => handle_item_command_with_character(
            &state.inventory,
            &state.equipment,
            inventory_rules,
            state.character.as_ref(),
            command,
        ),
    };
    item_events
        .into_iter()
        .map(|event| GameEvent::Item(Box::new(event)))
        .collect()
}

fn shop_location_rejection(
    state: &GameState,
    shop_id: &crate::ContentId,
    locations: Option<&BTreeMap<crate::ContentId, crate::ContentId>>,
) -> Option<String> {
    let locations = locations?;
    let Some(required_location) = locations.get(shop_id) else {
        return Some(format!(
            "shop `{shop_id}` is not defined by the active campaign"
        ));
    };
    let Some(world) = state.world.as_ref() else {
        return Some("shop transactions require an initialized world".to_owned());
    };
    if world.journey.is_some() {
        return Some("shop transactions are unavailable during travel".to_owned());
    }
    if &world.current_location != required_location {
        return Some(format!(
            "shop `{shop_id}` is only available at location `{required_location}`"
        ));
    }
    None
}

fn handle_game_magic_command(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    command: &MagicCommand,
) -> Vec<GameEvent> {
    let Some(character) = state.character.as_ref() else {
        return vec![GameEvent::CommandRejected {
            reason: "spellcasting requires an installed ruleset-aware character".to_owned(),
        }];
    };

    let active_rules = match magic_rules_for_state(magic_rules, ruleset_catalog, state) {
        Ok(rules) => rules,
        Err(error) => {
            return vec![GameEvent::Magic(Box::new(vec![
                crate::MagicEvent::MagicCommandRejected {
                    reason: error.to_string(),
                },
            ]))];
        }
    };
    if let Err(reason) = validate_magic_command_free_cast(character, ruleset_catalog, command) {
        return rejected_command(reason);
    }
    let events = active_rules.handle(&character.spellcasting, command, &ruleset_catalog.spells);
    if matches!(
        events.as_slice(),
        [crate::MagicEvent::MagicCommandRejected { .. }]
    ) {
        return vec![GameEvent::Magic(Box::new(events))];
    }

    if let Some(resolution) = events.iter().find_map(|event| match event {
        crate::MagicEvent::SpellCastResolved { resolution } => Some(resolution),
        _ => None,
    }) {
        if let Err(reason) = validate_metamagic_resources(character, ruleset_catalog, resolution) {
            return rejected_command(reason);
        }
        if state.combat.is_some() {
            return vec![magic_rejection(&crate::MagicError::CombatEncounterActive)];
        }
        if let Err(error) = scene_flag_spell_updates(&state.flags, resolution) {
            return vec![magic_rejection(&error)];
        }
    }

    vec![GameEvent::Magic(Box::new(events))]
}

fn handle_flexible_casting(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    action: crate::FlexibleCastingAction,
) -> Vec<GameEvent> {
    match resolve_flexible_casting(state, ruleset_catalog, action) {
        Ok(resolution) => vec![GameEvent::FlexibleCastingResolved {
            resolution: Box::new(resolution),
        }],
        Err(reason) => rejected_command(reason),
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "one replayable conversion validates and snapshots both spell-slot pools atomically"
)]
fn resolve_flexible_casting(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    action: crate::FlexibleCastingAction,
) -> Result<crate::FlexibleCastingResolution, String> {
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "Flexible Casting requires an installed character".to_owned())?;
    let [class] = character.classes.as_slice() else {
        return Err("Flexible Casting requires exactly one casting class".to_owned());
    };
    let profile = ruleset_catalog
        .magic_profiles
        .iter()
        .find(|profile| profile.class_id == class.class_id)
        .ok_or_else(|| "the active class has no spellcasting profile".to_owned())?;
    let flexible = profile
        .flexible_casting
        .as_ref()
        .ok_or_else(|| "Flexible Casting is not granted by the active class".to_owned())?;
    if class.level < flexible.minimum_class_level {
        return Err(format!(
            "Flexible Casting requires class level {}",
            flexible.minimum_class_level
        ));
    }
    if let Some(combat) = state.combat.as_ref() {
        if combat.outcome.is_some() {
            return Err("Flexible Casting is unavailable after a duel has ended".to_owned());
        }
        if combat.bonus_action_used {
            return Err("the bonus action has already been used this round".to_owned());
        }
    }

    let magic_rules = ruleset_catalog
        .magic_rules_for_character(character)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "the active class has no spellcasting profile".to_owned())?;
    let resource_id = magic_rules
        .sorcery_point_resource()
        .cloned()
        .ok_or_else(|| "the active class has no Sorcery Point resource".to_owned())?;
    let resource = character
        .resources
        .get(&resource_id)
        .copied()
        .ok_or_else(|| "the character's Sorcery Point pool is unavailable".to_owned())?;
    let derived = derive_current_character(state, ruleset_catalog)?
        .ok_or_else(|| "the character's Sorcery Point maximum is unavailable".to_owned())?;
    let maximum = derived
        .resources
        .get(&resource_id)
        .map(|value| value.maximum)
        .ok_or_else(|| "the active class does not grant Sorcery Points".to_owned())?;
    if resource.current < 0 || resource.current > maximum {
        return Err("the Sorcery Point pool does not match the active class profile".to_owned());
    }

    let mut current_resource = CharacterResource {
        current: resource.current,
        maximum,
    };
    let previous_spell_slots = character.spellcasting.slots.clone();
    let mut current_spell_slots = previous_spell_slots.clone();
    let previous_temporary_slots = character.spellcasting.temporary_slots.clone();
    let mut current_temporary_slots = previous_temporary_slots.clone();
    let mut converted_slot_source = None;
    let maximum_spell_level = profile.maximum_spell_level;

    match action {
        crate::FlexibleCastingAction::CreateSlot { slot_level } => {
            let cost = flexible
                .create_slot_costs
                .get(&slot_level)
                .copied()
                .ok_or_else(|| {
                    format!("Flexible Casting cannot create a level {slot_level} slot")
                })?;
            if slot_level == 0 || slot_level > maximum_spell_level {
                return Err(format!(
                    "slot level {slot_level} is outside this class's magic profile"
                ));
            }
            if current_resource.current < i32::from(cost) {
                return Err(format!(
                    "creating a level {slot_level} slot requires {cost} Sorcery Points"
                ));
            }
            current_resource.current -= i32::from(cost);
            let count = current_temporary_slots.entry(slot_level).or_default();
            *count = count
                .checked_add(1)
                .ok_or_else(|| "temporary spell-slot count is full".to_owned())?;
        }
        crate::FlexibleCastingAction::ConvertSlot { slot_level } => {
            if slot_level == 0 || slot_level > maximum_spell_level {
                return Err(format!(
                    "slot level {slot_level} is outside this class's magic profile"
                ));
            }
            let next_points = current_resource
                .current
                .checked_add(i32::from(slot_level))
                .ok_or_else(|| "Sorcery Point total exceeds the supported range".to_owned())?;
            if next_points > current_resource.maximum {
                return Err(
                    "converting this slot would exceed the Sorcery Point maximum".to_owned(),
                );
            }
            if let Some(count) = current_temporary_slots.get_mut(&slot_level)
                && *count > 0
            {
                *count -= 1;
                if *count == 0 {
                    current_temporary_slots.remove(&slot_level);
                }
                converted_slot_source = Some(crate::FlexibleCastingSlotSource::Temporary);
            } else {
                let slot = current_spell_slots
                    .get_mut(&slot_level)
                    .ok_or_else(|| format!("no level {slot_level} spell slot is available"))?;
                if slot.current <= 0 || slot.current > slot.maximum || slot.maximum <= 0 {
                    return Err(format!("no level {slot_level} spell slot is available"));
                }
                slot.current -= 1;
                converted_slot_source = Some(crate::FlexibleCastingSlotSource::Permanent);
            }
            current_resource.current = next_points;
        }
    }

    Ok(crate::FlexibleCastingResolution {
        action,
        sorcery_point_resource: resource_id,
        previous_sorcery_points: resource,
        current_sorcery_points: current_resource,
        previous_spell_slots,
        current_spell_slots,
        previous_temporary_slots,
        current_temporary_slots,
        converted_slot_source,
    })
}

struct TargetedSpellCastRequest {
    spell: crate::ContentId,
    slot_level: Option<u8>,
    free_cast_resource: Option<crate::ContentId>,
    character_level: u8,
    target: CombatTarget,
    metamagic_options: Vec<crate::ContentId>,
    fierce_spell_level_increase: u8,
    condition_to_remove: Option<crate::ContentId>,
}

struct SpellEffectResolutionContext<'a> {
    ruleset_catalog: &'a RulesetCatalog,
    resolution: &'a SpellCastResolution,
    target: CombatTarget,
    condition_to_remove: Option<&'a crate::ContentId>,
}

#[derive(Clone, Copy)]
struct SpellDamageParameters<'a> {
    dice: &'a [crate::DiceGroup],
    damage_type: &'a crate::ContentId,
    double_damage_to_magic_resistance: bool,
    modifier: i16,
    half_damage: bool,
}

struct TargetedSpellEffectsContext<'a> {
    ruleset_catalog: &'a RulesetCatalog,
    magic_rules: &'a MagicRules,
    magic_events: &'a [crate::MagicEvent],
    resolution: &'a SpellCastResolution,
    target: CombatTarget,
    condition_to_remove: Option<&'a crate::ContentId>,
}

fn targeted_magic_command(request: &TargetedSpellCastRequest) -> MagicCommand {
    if request.fierce_spell_level_increase > 0 {
        return MagicCommand::CastSpellWithAdjustments {
            spell: request.spell.clone(),
            slot_level: request.slot_level,
            free_cast_resource: request.free_cast_resource.clone(),
            character_level: request.character_level,
            metamagic_options: request.metamagic_options.clone(),
            fierce_spell_level_increase: request.fierce_spell_level_increase,
        };
    }
    match (
        request.free_cast_resource.as_ref(),
        request.metamagic_options.is_empty(),
    ) {
        (None, true) => MagicCommand::CastSpell {
            spell: request.spell.clone(),
            slot_level: request.slot_level,
            character_level: request.character_level,
        },
        (None, false) => MagicCommand::CastSpellWithMetamagic {
            spell: request.spell.clone(),
            slot_level: request.slot_level,
            character_level: request.character_level,
            metamagic_options: request.metamagic_options.clone(),
        },
        (Some(resource), true) => MagicCommand::CastFreeSpell {
            spell: request.spell.clone(),
            resource: resource.clone(),
            cast_level: request.slot_level.unwrap_or_default(),
            character_level: request.character_level,
        },
        (Some(resource), false) => MagicCommand::CastFreeSpellWithMetamagic {
            spell: request.spell.clone(),
            resource: resource.clone(),
            cast_level: request.slot_level.unwrap_or_default(),
            character_level: request.character_level,
            metamagic_options: request.metamagic_options.clone(),
        },
    }
}

fn validate_condition_cure_selection(
    state: &GameState,
    target: CombatTarget,
    effects: &[SpellEffect],
    selected_condition: Option<&crate::ContentId>,
) -> Result<(), String> {
    let Some(condition) = selected_condition else {
        return Ok(());
    };
    if !effects.iter().any(|effect| {
        matches!(effect, SpellEffect::RemoveOneCondition { conditions } if conditions.contains(condition))
    }) {
        return Err("the selected condition is not available to this spell".to_owned());
    }
    if !state.combat.as_ref().is_some_and(|combat| {
        combat
            .conditions
            .iter()
            .any(|active| active.target == target && active.condition == *condition)
    }) {
        return Err("the selected condition is not active on the chosen target".to_owned());
    }
    Ok(())
}

fn handle_game_targeted_spell_cast(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    request: &TargetedSpellCastRequest,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    if let Err(reason) = validate_targeted_spell_cast(state, request) {
        return rejected_command(reason);
    }

    let active_rules = match magic_rules_for_state(magic_rules, ruleset_catalog, state) {
        Ok(rules) => rules,
        Err(error) => return vec![magic_rejection(&error)],
    };
    let Some(character) = state.character.as_ref() else {
        return rejected_command(
            "targeted spellcasting requires an installed ruleset-aware character".to_owned(),
        );
    };
    let command = targeted_magic_command(request);
    if let Err(reason) = validate_magic_command_free_cast(character, ruleset_catalog, &command) {
        return rejected_command(reason);
    }
    let magic_events =
        active_rules.handle(&character.spellcasting, &command, &ruleset_catalog.spells);
    if matches!(
        magic_events.as_slice(),
        [crate::MagicEvent::MagicCommandRejected { .. }]
    ) {
        return vec![GameEvent::Magic(Box::new(magic_events))];
    }
    let Some(resolution) = magic_events.iter().find_map(|event| match event {
        crate::MagicEvent::SpellCastResolved { resolution } => Some(resolution),
        _ => None,
    }) else {
        return rejected_command("the spell did not produce a cast resolution".to_owned());
    };
    if let Err(reason) = validate_condition_cure_selection(
        state,
        request.target,
        &resolution.effects,
        request.condition_to_remove.as_ref(),
    ) {
        return rejected_command(reason);
    }
    if let Err(reason) = validate_metamagic_resources(character, ruleset_catalog, resolution) {
        return rejected_command(reason);
    }
    let casting_time = match targeted_spell_casting_time(
        state,
        ruleset_catalog,
        &resolution.spell,
        request.target,
        resolution.effective_spell_level(),
    ) {
        Ok(time) => time,
        Err(reason) => return rejected_command(reason),
    };
    if let Err(reason) = validate_targeted_spell_effects(state, &resolution.effects) {
        return rejected_command(reason);
    }

    let mut candidate_rng = rng.clone();
    let context = TargetedSpellEffectsContext {
        ruleset_catalog,
        magic_rules: &active_rules,
        magic_events: &magic_events,
        resolution,
        target: request.target,
        condition_to_remove: request.condition_to_remove.as_ref(),
    };
    let (projected_state, applications, dice_rolls) =
        match apply_targeted_spell_effects(state, &context, &mut candidate_rng) {
            Ok(result) => result,
            Err(reason) => return rejected_command(reason),
        };

    let cast = TargetedSpellCast {
        target: request.target,
        condition_to_remove: request.condition_to_remove.clone(),
        magic_events,
        applications,
    };
    let mut events = vec![GameEvent::TargetedSpellCast(Box::new(cast))];
    events.extend(dice_rolls.into_iter().map(|roll| GameEvent::DiceRolled {
        roll: Box::new(roll),
    }));

    events = match append_combat_response(
        events,
        &projected_state,
        ruleset_catalog,
        &mut candidate_rng,
        casting_time == crate::SpellCastingTime::Action,
    ) {
        Ok(events) => events,
        Err(reason) => return rejected_command(reason),
    };
    if matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
        return events;
    }

    *rng = candidate_rng;
    events
}

fn targeted_spell_casting_time(
    state: &GameState,
    ruleset: &RulesetCatalog,
    spell_id: &crate::ContentId,
    target: CombatTarget,
    effective_spell_level: u8,
) -> Result<crate::SpellCastingTime, String> {
    let spell = ruleset
        .spells
        .iter()
        .find(|spell| &spell.id == spell_id)
        .ok_or_else(|| format!("unknown spell `{spell_id}`"))?;
    let time = spell.casting.time;
    let combat = state
        .combat
        .as_ref()
        .filter(|combat| combat.outcome.is_none());
    if target == CombatTarget::Enemy {
        let Some(combat) = combat else {
            return Err("an opponent can only be targeted during an active duel".to_owned());
        };
        if !spell
            .casting
            .targets
            .allows_opponent_at_level(combat.setup.opponent, effective_spell_level)
        {
            if let (
                crate::SpellTargets::BeingOrBeastWithin {
                    beasts_from_slot, ..
                },
                Some(opponent),
            ) = (spell.casting.targets, combat.setup.opponent)
                && opponent.kind == crate::DuelCreatureKind::Beast
                && effective_spell_level < beasts_from_slot
            {
                return Err(format!(
                    "a beast can only be targeted by this spell at slot level {beasts_from_slot} or higher"
                ));
            }
            return Err(
                "the opponent does not meet this spell's targeting requirements".to_owned(),
            );
        }
    }
    if target == CombatTarget::Player && !spell.casting.targets.allows_player() {
        return Err("this spell can target only the duel opponent".to_owned());
    }
    if let Some(combat) = combat {
        match time {
            crate::SpellCastingTime::BonusAction { .. } if combat.bonus_action_used => {
                return Err("the bonus action has already been used this round".to_owned());
            }
            crate::SpellCastingTime::Action
                if spell.level > 0 && combat.bonus_spell_limits_action =>
            {
                return Err(
                    "only a cantrip can be cast with an action after a bonus-action spell"
                        .to_owned(),
                );
            }
            _ => {}
        }
    }
    Ok(time)
}

fn validate_targeted_spell_cast(
    state: &GameState,
    request: &TargetedSpellCastRequest,
) -> Result<(), String> {
    if state.character.is_none() {
        return Err(
            "targeted spellcasting requires an installed ruleset-aware character".to_owned(),
        );
    }
    if state
        .combat
        .as_ref()
        .is_some_and(|combat| combat.outcome.is_some())
    {
        return Err("the duel has already ended".to_owned());
    }
    if request.target == CombatTarget::Enemy && state.combat.is_none() {
        return Err("an opponent can only be targeted during an active duel".to_owned());
    }
    Ok(())
}

fn validate_targeted_spell_effects(
    state: &GameState,
    effects: &[SpellEffect],
) -> Result<(), String> {
    if !effects.iter().any(SpellEffect::requires_target) {
        return Err("the spell has no target-based effects to apply".to_owned());
    }
    if state.combat.is_none() && spell_effects_require_duel(effects) {
        return Err("this spell effect requires an active duel".to_owned());
    }
    Ok(())
}

fn spell_effects_require_duel(effects: &[SpellEffect]) -> bool {
    effects.iter().any(|effect| match effect {
        SpellEffect::RangedSpellAttack { .. }
        | SpellEffect::ApplyCondition { .. }
        | SpellEffect::RemoveCondition { .. }
        | SpellEffect::Knockback { .. } => true,
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            upcast,
            ..
        } => {
            spell_effects_require_duel(on_success)
                || spell_effects_require_duel(on_failure)
                || upcast
                    .iter()
                    .any(|step| spell_effects_require_duel(&step.additional_effects))
        }
        SpellEffect::Damage { .. }
        | SpellEffect::CastingAbilityDamage { .. }
        | SpellEffect::Healing { .. }
        | SpellEffect::CastingAbilityHealing { .. }
        | SpellEffect::RemoveOneCondition { .. }
        | SpellEffect::RestoreResource { .. }
        | SpellEffect::SceneFlag { .. } => false,
    })
}

fn apply_targeted_spell_effects(
    state: &GameState,
    context: &TargetedSpellEffectsContext<'_>,
    rng: &mut ChaCha8Rng,
) -> Result<(GameState, Vec<SpellEffectApplication>, Vec<DiceRoll>), String> {
    let Some(character) = state.character.as_ref() else {
        return Err(
            "targeted spellcasting requires an installed ruleset-aware character".to_owned(),
        );
    };
    let mut projected_state = state.clone();
    let mut spellcasting = character.spellcasting.clone();
    context
        .magic_rules
        .apply_events(
            &mut spellcasting,
            context.magic_events,
            &context.ruleset_catalog.spells,
        )
        .map_err(|error| error.to_string())?;
    let Some(projected_character) = projected_state.character.as_mut() else {
        return Err("the character state disappeared during casting".to_owned());
    };
    projected_character.spellcasting = spellcasting;

    let resolution_context = SpellEffectResolutionContext {
        ruleset_catalog: context.ruleset_catalog,
        resolution: context.resolution,
        target: context.target,
        condition_to_remove: context.condition_to_remove,
    };
    let mut applications = Vec::with_capacity(context.resolution.effects.len());
    let mut dice_rolls = Vec::new();
    for effect in &context.resolution.effects {
        let (application, mut rolls) = match effect {
            SpellEffect::RangedSpellAttack { on_hit, .. } => {
                resolve_ranged_spell_attack(&projected_state, &resolution_context, on_hit, rng)?
            }
            SpellEffect::SavingThrow {
                ability,
                on_success,
                on_failure,
                half_damage_on_success,
                ..
            } => resolve_saving_throw(
                &projected_state,
                &resolution_context,
                ability,
                on_success,
                on_failure,
                *half_damage_on_success,
                rng,
            )?,
            _ => {
                let (application, roll) = resolve_spell_effect_application(
                    &projected_state,
                    &resolution_context,
                    effect,
                    false,
                    rng,
                )?;
                (application, roll.into_iter().collect())
            }
        };
        dice_rolls.append(&mut rolls);
        apply_spell_effect_application(
            &mut projected_state,
            context.ruleset_catalog,
            context.target,
            effect,
            &application,
            false,
        )?;
        applications.push(application);
    }
    Ok((projected_state, applications, dice_rolls))
}

fn resolve_ranged_spell_attack(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    on_hit: &[SpellEffect],
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Vec<DiceRoll>), String> {
    let modifier = spell_attack_modifier(state, context.ruleset_catalog)?;
    let mode = condition_attack_roll_mode(
        state.combat.as_ref(),
        CombatTarget::Player,
        context.target,
        context.ruleset_catalog,
    );
    let spell_name = context
        .ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == context.resolution.spell)
        .map_or_else(
            || context.resolution.spell.to_string(),
            |spell| spell.title.clone(),
        );
    let roll = roll_attack_with_mode(rng, &format!("{spell_name} attack"), modifier, mode)
        .ok_or_else(|| "the spell attack dice could not be rolled".to_owned())?;
    let target_ac = spell_target_armor_class(state, context.ruleset_catalog, context.target)?;
    let hit = attack_hits(&roll, target_ac);
    let mut dice_rolls = vec![roll.clone()];
    let mut applications = Vec::new();
    if hit {
        let mut projected_state = state.clone();
        let on_hit_effects = spell_attack_on_hit_effects(on_hit, &roll);
        applications.reserve(on_hit_effects.len());
        for effect in &on_hit_effects {
            let (application, roll) =
                resolve_spell_effect_application(&projected_state, context, effect, false, rng)?;
            if let Some(roll) = roll {
                dice_rolls.push(roll);
            }
            apply_spell_effect_application(
                &mut projected_state,
                context.ruleset_catalog,
                context.target,
                effect,
                &application,
                false,
            )?;
            applications.push(application);
        }
    }
    Ok((
        SpellEffectApplication::RangedSpellAttack {
            roll,
            target_ac,
            hit,
            on_hit: applications,
        },
        dice_rolls,
    ))
}

fn resolve_saving_throw(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    ability: &crate::ContentId,
    on_success: &[SpellEffect],
    on_failure: &[SpellEffect],
    half_damage_on_success: bool,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Vec<DiceRoll>), String> {
    let (modifier, auto_failed) =
        target_saving_throw_state(state, context.ruleset_catalog, context.target, ability)?;
    let dc = spell_save_dc(state, context.ruleset_catalog)?;
    let spell_name = context
        .ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == context.resolution.spell)
        .map_or_else(
            || context.resolution.spell.to_string(),
            |spell| spell.title.clone(),
        );
    let ability_name = context
        .ruleset_catalog
        .abilities
        .iter()
        .find(|definition| definition.id == *ability)
        .map_or_else(
            || ability.to_string(),
            |definition| definition.title.clone(),
        );
    let label = format!("{spell_name}: {ability_name} save");
    let roll = roll_attack_with_mode(rng, &label, modifier, crate::RollMode::Normal)
        .ok_or_else(|| "the saving throw dice could not be rolled".to_owned())?;
    let success = !auto_failed && roll.total >= i16::from(dc);
    let branch = if success { on_success } else { on_failure };
    let half_damage = success && half_damage_on_success;
    let mut projected_state = state.clone();
    let mut applications = Vec::with_capacity(branch.len());
    let mut rolls = vec![roll.clone()];
    for effect in branch {
        let halves_damage = half_damage
            && matches!(
                effect,
                SpellEffect::Damage { .. } | SpellEffect::CastingAbilityDamage { .. }
            );
        let (application, roll) = resolve_spell_effect_application(
            &projected_state,
            context,
            effect,
            halves_damage,
            rng,
        )?;
        if let Some(roll) = roll {
            rolls.push(roll);
        }
        apply_spell_effect_application(
            &mut projected_state,
            context.ruleset_catalog,
            context.target,
            effect,
            &application,
            half_damage,
        )?;
        applications.push(application);
    }
    Ok((
        SpellEffectApplication::SavingThrow {
            roll,
            dc,
            auto_failed,
            success,
            effects: applications,
        },
        rolls,
    ))
}

fn target_saving_throw_modifier(
    state: &GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    ability: &crate::ContentId,
) -> Result<i16, String> {
    let value = match target {
        CombatTarget::Enemy => state
            .combat
            .as_ref()
            .and_then(|combat| combat.setup.enemy_saving_throw_modifiers.get(ability))
            .copied()
            .map(i16::from)
            .ok_or_else(|| {
                format!("the duel opponent has no configured save modifier for `{ability}`")
            })?,
        CombatTarget::Player => derive_current_character(state, ruleset)?
            .and_then(|derived| derived.saving_throw_modifiers.get(ability).copied())
            .ok_or_else(|| {
                format!("the character has no configured save modifier for `{ability}`")
            })?
            .try_into()
            .map_err(|_| format!("save modifier for `{ability}` exceeds the supported range"))?,
    };
    Ok(value)
}

fn target_saving_throw_state(
    state: &GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    ability: &crate::ContentId,
) -> Result<(i16, bool), String> {
    let auto_failed = state.combat.as_ref().is_some_and(|combat| {
        combat.conditions.iter().any(|active| {
            active.target == target
                && active.rounds_remaining > 0
                && ruleset.conditions.iter().any(|condition| {
                    condition.id == active.condition && condition.auto_fail_saves.contains(ability)
                })
        })
    });
    if auto_failed {
        Ok((0, true))
    } else {
        target_saving_throw_modifier(state, ruleset, target, ability)
            .map(|modifier| (modifier, false))
    }
}

fn spell_save_dc(state: &GameState, ruleset: &RulesetCatalog) -> Result<u8, String> {
    let derived = derive_current_character(state, ruleset)?;
    if let Some(value) = configured_derived_value(derived.as_ref(), "core.derived.spell_save_dc") {
        return u8::try_from(value)
            .map_err(|_| "derived spell save DC exceeds the supported range".to_owned());
    }
    let value = spell_attack_modifier(state, ruleset)?
        .checked_add(8)
        .ok_or_else(|| "spell save DC exceeds the supported range".to_owned())?;
    u8::try_from(value).map_err(|_| "spell save DC exceeds the supported range".to_owned())
}

fn spell_attack_modifier(state: &GameState, ruleset: &RulesetCatalog) -> Result<i16, String> {
    let player = state
        .player_character
        .as_ref()
        .ok_or_else(|| "a player character is required for a spell attack".to_owned())?;
    let derived = derive_current_character(state, ruleset)?;
    if let Some(value) =
        configured_derived_value(derived.as_ref(), "core.derived.spell_attack_bonus")
    {
        return i16::try_from(value)
            .map_err(|_| "derived spell attack bonus exceeds the supported range".to_owned());
    }
    let casting_ability =
        configured_ability_modifier(derived.as_ref(), player.spellcasting.casting_ability)?
            .unwrap_or_else(|| {
                i16::from(ability_modifier(
                    player.abilities.get(player.spellcasting.casting_ability),
                ))
            });
    Ok(casting_ability.saturating_add(i16::from(proficiency_bonus(player.level))))
}

fn spell_target_armor_class(
    state: &GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
) -> Result<u8, String> {
    match target {
        CombatTarget::Enemy => state
            .combat
            .as_ref()
            .map(|combat| combat.setup.enemy_ac)
            .ok_or_else(|| "a spell attack requires an active duel opponent".to_owned()),
        CombatTarget::Player => {
            let player = state
                .player_character
                .as_ref()
                .ok_or_else(|| "a player character is required for a spell attack".to_owned())?;
            let derived = derive_current_character(state, ruleset)?;
            let dexterity_modifier =
                configured_ability_modifier(derived.as_ref(), Ability::Dexterity)?
                    .unwrap_or_else(|| i16::from(ability_modifier(player.abilities.dexterity)));
            configured_derived_value(derived.as_ref(), "core.derived.armor_class")
                .unwrap_or_else(|| 10 + i32::from(dexterity_modifier))
                .try_into()
                .map_err(|_| "derived armor class exceeds the supported range".to_owned())
        }
    }
}

fn attack_hits(roll: &DiceRoll, target_ac: u8) -> bool {
    match roll.dice.iter().find(|die| die.kept).map(|die| die.value) {
        Some(1) => false,
        Some(20) => true,
        _ => roll.total >= i16::from(target_ac),
    }
}

fn spell_attack_on_hit_effects(
    effects: &[SpellEffect],
    attack_roll: &DiceRoll,
) -> Vec<SpellEffect> {
    let critical_hit = attack_roll
        .dice
        .iter()
        .any(|die| die.kept && die.sides == 20 && die.value == 20);
    if !critical_hit {
        return effects.to_vec();
    }

    effects
        .iter()
        .map(|effect| match effect {
            SpellEffect::Damage {
                dice,
                damage_type,
                double_damage_to_magic_resistance,
            } => {
                let mut critical_dice = dice.clone();
                critical_dice.extend_from_slice(dice);
                SpellEffect::Damage {
                    dice: critical_dice,
                    damage_type: damage_type.clone(),
                    double_damage_to_magic_resistance: *double_damage_to_magic_resistance,
                }
            }
            SpellEffect::CastingAbilityDamage {
                dice,
                damage_type,
                ability_modifier_multiplier,
                double_damage_to_magic_resistance,
            } => {
                let mut critical_dice = dice.clone();
                critical_dice.extend_from_slice(dice);
                SpellEffect::CastingAbilityDamage {
                    dice: critical_dice,
                    damage_type: damage_type.clone(),
                    ability_modifier_multiplier: *ability_modifier_multiplier,
                    double_damage_to_magic_resistance: *double_damage_to_magic_resistance,
                }
            }
            _ => effect.clone(),
        })
        .collect()
}

fn append_combat_response(
    mut events: Vec<GameEvent>,
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    end_player_turn: bool,
) -> Result<Vec<GameEvent>, String> {
    let Some(combat) = state.combat.as_ref() else {
        return Ok(events);
    };
    if combat.enemy_hp <= 0 {
        return Ok(append_combat_end(
            events,
            combat,
            CombatOutcome::Victory,
            state,
        ));
    }
    if state
        .player_character
        .as_ref()
        .is_some_and(|character| character.hp <= 0)
    {
        return Ok(append_combat_end(
            events,
            combat,
            CombatOutcome::Defeat,
            state,
        ));
    }
    if !end_player_turn {
        return Ok(events);
    }
    let Some(player) = state.player_character.as_ref() else {
        return Err("a player character is required for combat".to_owned());
    };
    let derived = derive_current_character(state, ruleset_catalog)?;
    let dexterity_modifier = match configured_ability_modifier(derived.as_ref(), Ability::Dexterity)
    {
        Ok(Some(modifier)) => modifier,
        Ok(None) => i16::from(ability_modifier(player.abilities.dexterity)),
        Err(reason) => return Err(reason),
    };
    let player_ac = configured_derived_value(derived.as_ref(), "core.derived.armor_class")
        .unwrap_or_else(|| 10 + i32::from(dexterity_modifier))
        .try_into()
        .map_err(|_| "derived armor class exceeds the supported range".to_owned())?;
    let Some(combat) = state.combat.as_ref() else {
        return Err("the duel ended during action resolution".to_owned());
    };
    events = append_enemy_turn(
        events,
        state,
        combat,
        player.hp,
        player_ac,
        ruleset_catalog,
        rng,
    );
    Ok(events)
}

fn resolve_spell_effect_application(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    effect: &SpellEffect,
    half_damage: bool,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    match effect {
        SpellEffect::RangedSpellAttack { .. } | SpellEffect::SavingThrow { .. } => {
            Err("attack and saving-throw effects require their targeted resolver".to_owned())
        }
        SpellEffect::Damage {
            dice,
            damage_type,
            double_damage_to_magic_resistance,
        } => resolve_spell_damage(
            state,
            context,
            SpellDamageParameters {
                dice,
                damage_type,
                double_damage_to_magic_resistance: *double_damage_to_magic_resistance,
                modifier: 0,
                half_damage,
            },
            rng,
        ),
        SpellEffect::CastingAbilityDamage {
            dice,
            damage_type,
            ability_modifier_multiplier,
            double_damage_to_magic_resistance,
        } => {
            let modifier = spellcasting_ability_modifier(state, context.ruleset_catalog)?
                .checked_mul(i16::from(*ability_modifier_multiplier))
                .ok_or_else(|| "spell damage modifier exceeds the supported range".to_owned())?;
            resolve_spell_damage(
                state,
                context,
                SpellDamageParameters {
                    dice,
                    damage_type,
                    double_damage_to_magic_resistance: *double_damage_to_magic_resistance,
                    modifier,
                    half_damage,
                },
                rng,
            )
        }
        SpellEffect::Healing { dice } => resolve_spell_healing(state, context, dice, 0, rng),
        SpellEffect::CastingAbilityHealing {
            dice,
            ability_modifier_multiplier,
            target_hp_at_most_percent,
            ..
        } => resolve_casting_ability_healing(
            state,
            context,
            dice,
            *ability_modifier_multiplier,
            *target_hp_at_most_percent,
            rng,
        ),
        SpellEffect::ApplyCondition {
            condition,
            rounds,
            ends_on_save,
        } => resolve_condition_spell_effect(
            state,
            context,
            condition,
            Some(*rounds),
            ends_on_save.as_ref(),
        ),
        SpellEffect::RemoveCondition { condition } => {
            resolve_condition_spell_effect(state, context, condition, None, None)
        }
        SpellEffect::RemoveOneCondition { conditions } => {
            resolve_condition_cure_spell_effect(state, context, conditions)
        }
        SpellEffect::Knockback {
            base_feet,
            casting_modifier_multiplier,
        } => {
            resolve_knockback_spell_effect(state, context, *base_feet, *casting_modifier_multiplier)
        }
        SpellEffect::RestoreResource { resource, amount } => {
            resolve_resource_spell_effect(state, context.target, resource, *amount)
        }
        SpellEffect::SceneFlag { key, value, add } => {
            resolve_scene_flag_spell_effect(state, key, *value, *add)
        }
    }
}

fn resolve_spell_damage(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    parameters: SpellDamageParameters<'_>,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let roll = roll_spell_effect(context, "damage", parameters.dice, parameters.modifier, rng)?;
    let (previous_hit_points, _) =
        target_hit_points(state, context.ruleset_catalog, context.target)?;
    let damage_multiplier = spell_damage_multiplier(
        state,
        context.target,
        parameters.double_damage_to_magic_resistance,
    );
    let damage = if parameters.half_damage {
        i32::from(roll.total.max(0)) * i32::from(damage_multiplier) / 2
    } else {
        i32::from(roll.total.max(0)) * i32::from(damage_multiplier)
    };
    let current_hit_points = previous_hit_points.saturating_sub(damage).max(0);
    Ok((
        SpellEffectApplication::Damage {
            target: context.target,
            damage_type: parameters.damage_type.clone(),
            roll: roll.clone(),
            damage_multiplier,
            half_damage: parameters.half_damage,
            previous_hit_points,
            current_hit_points,
        },
        Some(roll),
    ))
}

fn spell_damage_multiplier(
    state: &GameState,
    target: CombatTarget,
    double_damage_to_magic_resistance: bool,
) -> u8 {
    if double_damage_to_magic_resistance
        && target == CombatTarget::Enemy
        && state
            .combat
            .as_ref()
            .and_then(|combat| combat.setup.opponent)
            .is_some_and(|opponent| opponent.magical_resistance)
    {
        2
    } else {
        1
    }
}

fn resolve_spell_healing(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    dice: &[crate::DiceGroup],
    modifier: i16,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let roll = roll_spell_effect(context, "healing", dice, modifier, rng)?;
    let (previous_hit_points, maximum_hit_points) =
        target_hit_points(state, context.ruleset_catalog, context.target)?;
    let current_hit_points = previous_hit_points
        .saturating_add(i32::from(roll.total.max(0)))
        .min(maximum_hit_points);
    Ok((
        SpellEffectApplication::Healing {
            target: context.target,
            roll: roll.clone(),
            previous_hit_points,
            current_hit_points,
        },
        Some(roll),
    ))
}

fn resolve_casting_ability_healing(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    dice: &[crate::DiceGroup],
    modifier_multiplier: u8,
    target_hp_at_most_percent: Option<u8>,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let (current, maximum) = target_hit_points(state, context.ruleset_catalog, context.target)?;
    validate_target_hp_threshold(current, maximum, target_hp_at_most_percent)?;
    let modifier = healing_ability_modifier(state, context.ruleset_catalog)?
        .checked_mul(i16::from(modifier_multiplier))
        .ok_or_else(|| "spell healing modifier exceeds the supported range".to_owned())?;
    resolve_spell_healing(state, context, dice, modifier, rng)
}

fn validate_target_hp_threshold(
    current: i32,
    maximum: i32,
    at_most_percent: Option<u8>,
) -> Result<(), String> {
    if let Some(percent) = at_most_percent
        && i64::from(current) * 100 > i64::from(maximum) * i64::from(percent)
    {
        return Err(format!(
            "this healing spell can target only a creature at or below {percent}% of its hit point maximum"
        ));
    }
    Ok(())
}

fn spellcasting_ability_modifier(
    state: &GameState,
    ruleset: &RulesetCatalog,
) -> Result<i16, String> {
    let player = state
        .player_character
        .as_ref()
        .ok_or_else(|| "spellcasting ability modifier requires a player character".to_owned())?;
    let ability = player.spellcasting.casting_ability;
    let derived = derive_current_character(state, ruleset)?;
    Ok(configured_ability_modifier(derived.as_ref(), ability)?
        .unwrap_or_else(|| i16::from(ability_modifier(player.abilities.get(ability)))))
}

fn healing_ability_modifier(state: &GameState, ruleset: &RulesetCatalog) -> Result<i16, String> {
    spellcasting_ability_modifier(state, ruleset)
}

fn roll_spell_effect(
    context: &SpellEffectResolutionContext<'_>,
    label: &str,
    dice: &[crate::DiceGroup],
    modifier: i16,
    rng: &mut ChaCha8Rng,
) -> Result<DiceRoll, String> {
    let maximum = dice.iter().try_fold(0i16, |total, group| {
        let group_maximum = i16::from(group.count).checked_mul(i16::from(group.sides))?;
        total.checked_add(group_maximum)
    });
    if maximum
        .and_then(|maximum| maximum.checked_add(modifier))
        .is_none()
    {
        return Err("spell effect roll exceeds the supported range".to_owned());
    }
    let spell_title = context
        .ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == context.resolution.spell)
        .map_or_else(
            || context.resolution.spell.to_string(),
            |spell| spell.title.clone(),
        );
    let request = DiceRollRequest {
        label: format!("{spell_title} {label}"),
        dice: dice.to_vec(),
        modifier,
        mode: crate::RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
    };
    if dice.is_empty() {
        return Ok(DiceRoll {
            request,
            dice: Vec::new(),
            total: modifier,
        });
    }
    roll_dice(rng, &request).ok_or_else(|| {
        format!(
            "the {label} for spell `{}` could not be rolled",
            context.resolution.spell
        )
    })
}

fn resolve_condition_spell_effect(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    condition: &crate::ContentId,
    rounds: Option<u16>,
    ends_on_save: Option<&crate::ContentId>,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let Some(combat) = state.combat.as_ref() else {
        return Err("condition effects require an active duel".to_owned());
    };
    let previous = combat.conditions.clone();
    let save_dc = ends_on_save
        .map(|ability| {
            target_saving_throw_state(state, context.ruleset_catalog, context.target, ability)?;
            spell_save_dc(state, context.ruleset_catalog)
        })
        .transpose()?;
    let current = project_condition_change(
        &previous,
        context.target,
        condition,
        rounds,
        ends_on_save,
        save_dc,
    );
    Ok((
        SpellEffectApplication::ConditionsChanged {
            target: context.target,
            condition: condition.clone(),
            previous,
            current,
        },
        None,
    ))
}

fn resolve_condition_cure_spell_effect(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    allowed_conditions: &[crate::ContentId],
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let previous = state
        .combat
        .as_ref()
        .map(|combat| combat.conditions.clone());
    let selected = context.condition_to_remove.cloned();
    if let Some(condition) = selected.as_ref() {
        if !allowed_conditions.contains(condition) {
            return Err("the selected condition is not available to this spell".to_owned());
        }
        if !previous.as_ref().is_some_and(|conditions| {
            conditions
                .iter()
                .any(|active| active.target == context.target && active.condition == *condition)
        }) {
            return Err("the selected condition is not active on the chosen target".to_owned());
        }
    }
    let current = previous.as_ref().map(|conditions| {
        selected.as_ref().map_or_else(
            || conditions.clone(),
            |condition| {
                project_condition_change(conditions, context.target, condition, None, None, None)
            },
        )
    });
    Ok((
        SpellEffectApplication::ConditionCureResolved {
            target: context.target,
            condition: selected,
            previous,
            current,
        },
        None,
    ))
}

fn resolve_knockback_spell_effect(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    base_feet: u16,
    casting_modifier_multiplier: u8,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    if context.target != CombatTarget::Enemy {
        return Err("knockback can only target the duel opponent".to_owned());
    }
    let (pushed_feet, previous_distance_feet, current_distance_feet) = knockback_distances(
        state,
        context.ruleset_catalog,
        base_feet,
        casting_modifier_multiplier,
    )?;
    Ok((
        SpellEffectApplication::KnockbackResolved {
            target: context.target,
            pushed_feet,
            previous_distance_feet,
            current_distance_feet,
        },
        None,
    ))
}

fn knockback_distances(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    base_feet: u16,
    casting_modifier_multiplier: u8,
) -> Result<(u16, u16, u16), String> {
    let modifier = spellcasting_ability_modifier(state, ruleset_catalog)?;
    let total_feet =
        i64::from(base_feet) + i64::from(modifier) * i64::from(casting_modifier_multiplier);
    let pushed_feet = u16::try_from(total_feet.max(0))
        .map_err(|_| "knockback distance exceeds the supported range".to_owned())?;
    let previous_distance_feet = state
        .combat
        .as_ref()
        .and_then(|combat| combat.setup.opponent.as_ref())
        .map(|opponent| opponent.distance_feet)
        .ok_or_else(|| "knockback requires an active duel with opponent distance".to_owned())?;
    let current_distance_feet = previous_distance_feet
        .checked_add(pushed_feet)
        .ok_or_else(|| "knockback exceeds the supported duel distance".to_owned())?;
    Ok((pushed_feet, previous_distance_feet, current_distance_feet))
}

fn resolve_resource_spell_effect(
    state: &GameState,
    target: CombatTarget,
    resource: &crate::ContentId,
    amount: u16,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    if target != CombatTarget::Player {
        return Err("resource effects can only target the player character".to_owned());
    }
    let Some(current) = state
        .character
        .as_ref()
        .and_then(|character| character.resources.get(resource))
        .copied()
    else {
        return Err(format!(
            "resource `{resource}` is not available to the character"
        ));
    };
    validate_character_resource(current)?;
    let next = current
        .current
        .saturating_add(i32::from(amount))
        .min(current.maximum);
    Ok((
        SpellEffectApplication::ResourceRestored {
            resource: resource.clone(),
            previous: current,
            current: crate::CharacterResource {
                current: next,
                maximum: current.maximum,
            },
        },
        None,
    ))
}

fn resolve_scene_flag_spell_effect(
    state: &GameState,
    key: &str,
    value: i32,
    add: bool,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let previous = state.flags.get(key).copied();
    let current = if add {
        previous
            .unwrap_or_default()
            .checked_add(value)
            .ok_or_else(|| format!("spell effect overflows story flag `{key}`"))?
    } else {
        value
    };
    Ok((
        SpellEffectApplication::SceneFlagChanged {
            key: key.to_owned(),
            previous,
            current,
        },
        None,
    ))
}

#[expect(
    clippy::too_many_lines,
    reason = "replay exhaustively matches typed spell effects to their application snapshots"
)]
fn apply_spell_effect_application(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    effect: &SpellEffect,
    application: &SpellEffectApplication,
    half_damage: bool,
) -> Result<(), String> {
    match (effect, application) {
        (
            SpellEffect::RangedSpellAttack { on_hit, .. },
            SpellEffectApplication::RangedSpellAttack {
                roll,
                target_ac,
                hit,
                on_hit: applications,
            },
        ) => {
            let modifier = spell_attack_modifier(state, ruleset_catalog)?;
            let mode = condition_attack_roll_mode(
                state.combat.as_ref(),
                CombatTarget::Player,
                target,
                ruleset_catalog,
            );
            validate_attack_roll(roll, modifier, mode)?;
            let expected_ac = spell_target_armor_class(state, ruleset_catalog, target)?;
            let expected_hit = attack_hits(roll, expected_ac);
            if *target_ac != expected_ac || *hit != expected_hit {
                return Err("spell attack snapshot does not match the current target".to_owned());
            }
            if expected_hit {
                let on_hit_effects = spell_attack_on_hit_effects(on_hit, roll);
                if on_hit_effects.len() != applications.len() {
                    return Err("spell attack is missing its on-hit effect snapshots".to_owned());
                }
                for (effect, application) in on_hit_effects.iter().zip(applications) {
                    apply_spell_effect_application(
                        state,
                        ruleset_catalog,
                        target,
                        effect,
                        application,
                        false,
                    )?;
                }
            } else if !applications.is_empty() {
                return Err("a missed spell attack cannot apply on-hit effects".to_owned());
            }
        }
        (
            SpellEffect::Damage { .. } | SpellEffect::CastingAbilityDamage { .. },
            SpellEffectApplication::Damage {
                half_damage: actual_half_damage,
                ..
            },
        ) if half_damage == *actual_half_damage => {
            apply_damage_spell_effect(
                state,
                ruleset_catalog,
                target,
                effect,
                application,
                half_damage,
            )?;
        }
        (
            SpellEffect::SavingThrow {
                ability,
                on_success,
                on_failure,
                half_damage_on_success,
                ..
            },
            SpellEffectApplication::SavingThrow {
                roll,
                dc,
                auto_failed,
                success,
                effects,
            },
        ) => {
            let (modifier, expected_auto_failed) =
                target_saving_throw_state(state, ruleset_catalog, target, ability)?;
            validate_attack_roll(roll, modifier, crate::RollMode::Normal)?;
            let expected_dc = spell_save_dc(state, ruleset_catalog)?;
            let expected_success = !expected_auto_failed && roll.total >= i16::from(expected_dc);
            if *dc != expected_dc
                || *auto_failed != expected_auto_failed
                || *success != expected_success
            {
                return Err("saving throw snapshot does not match the current target".to_owned());
            }
            let branch = if expected_success {
                on_success
            } else {
                on_failure
            };
            if branch.len() != effects.len() {
                return Err("saving throw is missing its outcome effect snapshots".to_owned());
            }
            let halves_damage = expected_success && *half_damage_on_success;
            for (effect, application) in branch.iter().zip(effects) {
                apply_spell_effect_application(
                    state,
                    ruleset_catalog,
                    target,
                    effect,
                    application,
                    halves_damage,
                )?;
            }
        }
        (
            SpellEffect::Healing { .. } | SpellEffect::CastingAbilityHealing { .. },
            SpellEffectApplication::Healing { .. },
        ) => {
            apply_healing_spell_effect(state, ruleset_catalog, target, effect, application)?;
        }
        (
            SpellEffect::ApplyCondition {
                condition,
                rounds,
                ends_on_save,
            },
            SpellEffectApplication::ConditionsChanged {
                target: actual_target,
                condition: actual_condition,
                previous,
                current,
            },
        ) if target == *actual_target && condition == actual_condition => {
            apply_condition_spell_effect(
                state,
                ruleset_catalog,
                target,
                condition,
                Some(*rounds),
                ends_on_save.as_ref(),
                previous,
                current,
            )?;
        }
        (
            SpellEffect::RemoveCondition { condition },
            SpellEffectApplication::ConditionsChanged {
                target: actual_target,
                condition: actual_condition,
                previous,
                current,
            },
        ) if target == *actual_target && condition == actual_condition => {
            apply_condition_spell_effect(
                state,
                ruleset_catalog,
                target,
                condition,
                None,
                None,
                previous,
                current,
            )?;
        }
        (
            SpellEffect::RemoveOneCondition { conditions },
            SpellEffectApplication::ConditionCureResolved {
                target: actual_target,
                condition,
                previous,
                current,
            },
        ) if target == *actual_target
            && condition
                .as_ref()
                .is_none_or(|condition| conditions.contains(condition)) =>
        {
            apply_condition_cure_spell_effect(
                state,
                target,
                condition.as_ref(),
                previous.as_deref(),
                current.as_deref(),
            )?;
        }
        (
            SpellEffect::Knockback {
                base_feet,
                casting_modifier_multiplier,
            },
            SpellEffectApplication::KnockbackResolved {
                target: actual_target,
                pushed_feet,
                previous_distance_feet,
                current_distance_feet,
            },
        ) if target == *actual_target => {
            apply_knockback_spell_effect(
                state,
                ruleset_catalog,
                target,
                *base_feet,
                *casting_modifier_multiplier,
                (
                    *pushed_feet,
                    *previous_distance_feet,
                    *current_distance_feet,
                ),
            )?;
        }
        (
            SpellEffect::RestoreResource { resource, amount },
            SpellEffectApplication::ResourceRestored {
                resource: actual_resource,
                previous,
                current,
            },
        ) if target == CombatTarget::Player && resource == actual_resource => {
            apply_resource_spell_effect(state, resource, *amount, *previous, *current)?;
        }
        (
            SpellEffect::SceneFlag { key, value, add },
            SpellEffectApplication::SceneFlagChanged {
                key: actual_key,
                previous,
                current,
            },
        ) if key == actual_key => {
            apply_scene_flag_spell_effect(state, key, *value, *add, *previous, *current)?;
        }
        _ => return Err("spell effect application does not match its typed effect".to_owned()),
    }
    Ok(())
}

fn validate_attack_roll(
    roll: &DiceRoll,
    modifier: i16,
    mode: crate::RollMode,
) -> Result<(), String> {
    let expected_dice = [crate::DiceGroup {
        count: 1,
        sides: 20,
    }];
    let expected_count = if mode == crate::RollMode::Normal {
        1
    } else {
        2
    };
    let kept_count = roll.dice.iter().filter(|die| die.kept).count();
    let faces_are_valid = roll.dice.len() == expected_count
        && roll
            .dice
            .iter()
            .all(|die| die.sides == 20 && (1..=20).contains(&die.value))
        && match mode {
            crate::RollMode::Normal => kept_count == 1 && roll.dice[0].kept,
            crate::RollMode::Advantage => {
                kept_count == 1
                    && roll
                        .dice
                        .iter()
                        .find(|die| die.kept)
                        .zip(roll.dice.iter().find(|die| !die.kept))
                        .is_some_and(|(kept, dropped)| kept.value >= dropped.value)
            }
            crate::RollMode::Disadvantage => {
                kept_count == 1
                    && roll
                        .dice
                        .iter()
                        .find(|die| die.kept)
                        .zip(roll.dice.iter().find(|die| !die.kept))
                        .is_some_and(|(kept, dropped)| kept.value <= dropped.value)
            }
        };
    if !faces_are_valid
        || roll.request.dice != expected_dice
        || roll.request.modifier != modifier
        || roll.request.mode != mode
        || roll.request.drop_lowest != 0
        || roll.request.drop_highest != 0
    {
        return Err("spell attack roll does not match its rules and dice".to_owned());
    }
    let total = roll
        .dice
        .iter()
        .filter(|die| die.kept)
        .try_fold(i32::from(modifier), |sum, die| {
            sum.checked_add(i32::from(die.value))
        })
        .ok_or_else(|| "spell attack total exceeds the supported range".to_owned())?;
    if i32::from(roll.total) != total {
        return Err("spell attack total does not match its dice".to_owned());
    }
    Ok(())
}

fn apply_damage_spell_effect(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    effect: &SpellEffect,
    application: &SpellEffectApplication,
    half_damage: bool,
) -> Result<(), String> {
    let (dice, damage_type, double_damage_to_magic_resistance, modifier) = match effect {
        SpellEffect::Damage {
            dice,
            damage_type,
            double_damage_to_magic_resistance,
        } => (
            dice.as_slice(),
            damage_type,
            *double_damage_to_magic_resistance,
            0,
        ),
        SpellEffect::CastingAbilityDamage {
            dice,
            damage_type,
            ability_modifier_multiplier,
            double_damage_to_magic_resistance,
        } => {
            let modifier = spellcasting_ability_modifier(state, ruleset_catalog)?
                .checked_mul(i16::from(*ability_modifier_multiplier))
                .ok_or_else(|| "spell damage modifier exceeds the supported range".to_owned())?;
            (
                dice.as_slice(),
                damage_type,
                *double_damage_to_magic_resistance,
                modifier,
            )
        }
        _ => return Err("spell damage application does not match its typed effect".to_owned()),
    };
    let SpellEffectApplication::Damage {
        target: actual_target,
        damage_type: actual_type,
        roll,
        damage_multiplier: actual_multiplier,
        half_damage: actual_half_damage,
        previous_hit_points,
        current_hit_points,
    } = application
    else {
        return Err("spell damage application does not match its typed effect".to_owned());
    };
    if target != *actual_target || damage_type != actual_type || half_damage != *actual_half_damage
    {
        return Err("spell damage application targets a different combatant or type".to_owned());
    }
    validate_effect_roll(roll, dice, modifier)?;
    let expected_multiplier =
        spell_damage_multiplier(state, target, double_damage_to_magic_resistance);
    if *actual_multiplier != expected_multiplier {
        return Err("spell damage multiplier does not match the target's traits".to_owned());
    }
    let (current, _) = target_hit_points(state, ruleset_catalog, target)?;
    let damage = if half_damage {
        i32::from(roll.total.max(0)) * i32::from(expected_multiplier) / 2
    } else {
        i32::from(roll.total.max(0)) * i32::from(expected_multiplier)
    };
    let expected = current.saturating_sub(damage).max(0);
    if current != *previous_hit_points || expected != *current_hit_points {
        return Err("spell damage snapshot does not match the current target".to_owned());
    }
    set_target_hit_points(state, target, *current_hit_points)
}

fn apply_healing_spell_effect(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    effect: &SpellEffect,
    application: &SpellEffectApplication,
) -> Result<(), String> {
    let SpellEffectApplication::Healing {
        target: actual_target,
        roll,
        previous_hit_points,
        current_hit_points,
    } = application
    else {
        return Err("spell healing application does not match its typed effect".to_owned());
    };
    if target != *actual_target {
        return Err("spell healing application targets a different combatant".to_owned());
    }
    let (dice, modifier, target_hp_at_most_percent) = match effect {
        SpellEffect::Healing { dice } => (dice, 0, None),
        SpellEffect::CastingAbilityHealing {
            dice,
            ability_modifier_multiplier,
            target_hp_at_most_percent,
            ..
        } => {
            let modifier = healing_ability_modifier(state, ruleset_catalog)?
                .checked_mul(i16::from(*ability_modifier_multiplier))
                .ok_or_else(|| "spell healing modifier exceeds the supported range".to_owned())?;
            (dice, modifier, *target_hp_at_most_percent)
        }
        _ => return Err("spell healing application does not match its typed effect".to_owned()),
    };
    validate_effect_roll(roll, dice, modifier)?;
    let (current, maximum) = target_hit_points(state, ruleset_catalog, target)?;
    validate_target_hp_threshold(current, maximum, target_hp_at_most_percent)?;
    let expected = current
        .saturating_add(i32::from(roll.total.max(0)))
        .min(maximum);
    if current != *previous_hit_points || expected != *current_hit_points {
        return Err("spell healing snapshot does not match the current target".to_owned());
    }
    set_target_hit_points(state, target, *current_hit_points)
}

#[expect(
    clippy::too_many_arguments,
    reason = "condition replay validates the target, save rule, duration, and before/after snapshot together"
)]
fn apply_condition_spell_effect(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    condition: &crate::ContentId,
    rounds: Option<u16>,
    ends_on_save: Option<&crate::ContentId>,
    previous: &[CombatCondition],
    current: &[CombatCondition],
) -> Result<(), String> {
    let save_dc = ends_on_save
        .map(|ability| {
            target_saving_throw_state(state, ruleset_catalog, target, ability)?;
            spell_save_dc(state, ruleset_catalog)
        })
        .transpose()?;
    let Some(combat) = state.combat.as_mut() else {
        return Err("condition effects require an active duel".to_owned());
    };
    let expected =
        project_condition_change(previous, target, condition, rounds, ends_on_save, save_dc);
    if combat.conditions != previous || expected != current {
        return Err("condition snapshot does not match combat state".to_owned());
    }
    combat.conditions = current.to_vec();
    Ok(())
}

fn apply_condition_cure_spell_effect(
    state: &mut GameState,
    target: CombatTarget,
    condition: Option<&crate::ContentId>,
    previous: Option<&[CombatCondition]>,
    current: Option<&[CombatCondition]>,
) -> Result<(), String> {
    match (state.combat.as_mut(), previous, current) {
        (None, None, None) if condition.is_none() => Ok(()),
        (Some(combat), Some(previous), Some(current)) => {
            let expected = condition.map_or_else(
                || previous.to_vec(),
                |condition| project_condition_change(previous, target, condition, None, None, None),
            );
            if combat.conditions != previous || expected != current {
                return Err("condition cure snapshot does not match combat state".to_owned());
            }
            if let Some(condition) = condition
                && !previous
                    .iter()
                    .any(|active| active.target == target && active.condition == *condition)
            {
                return Err("condition cure did not match an active target condition".to_owned());
            }
            combat.conditions = current.to_vec();
            Ok(())
        }
        _ => Err("condition cure snapshot does not match combat state".to_owned()),
    }
}

fn apply_knockback_spell_effect(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    base_feet: u16,
    casting_modifier_multiplier: u8,
    snapshot: (u16, u16, u16),
) -> Result<(), String> {
    if target != CombatTarget::Enemy {
        return Err("knockback can only target the duel opponent".to_owned());
    }
    let (expected_pushed_feet, expected_previous_distance_feet, expected_current_distance_feet) =
        knockback_distances(
            state,
            ruleset_catalog,
            base_feet,
            casting_modifier_multiplier,
        )?;
    let (pushed_feet, previous_distance_feet, current_distance_feet) = snapshot;
    if pushed_feet != expected_pushed_feet
        || previous_distance_feet != expected_previous_distance_feet
        || current_distance_feet != expected_current_distance_feet
    {
        return Err("knockback snapshot does not match the current duel state".to_owned());
    }
    let opponent = state
        .combat
        .as_mut()
        .and_then(|combat| combat.setup.opponent.as_mut())
        .ok_or_else(|| "knockback requires an active duel with opponent distance".to_owned())?;
    if opponent.distance_feet != previous_distance_feet {
        return Err("knockback snapshot does not match the current duel state".to_owned());
    }
    opponent.distance_feet = current_distance_feet;
    Ok(())
}

fn project_condition_change(
    previous: &[CombatCondition],
    target: CombatTarget,
    condition: &crate::ContentId,
    rounds: Option<u16>,
    ends_on_save: Option<&crate::ContentId>,
    save_dc: Option<u8>,
) -> Vec<CombatCondition> {
    let mut projected = previous.to_vec();
    match rounds {
        Some(rounds) => {
            if let Some(active) = projected
                .iter_mut()
                .find(|active| active.target == target && active.condition == *condition)
            {
                active.rounds_remaining = active.rounds_remaining.max(rounds);
                active.ends_on_save = ends_on_save.cloned();
                active.save_dc = save_dc;
            } else {
                projected.push(CombatCondition {
                    target,
                    condition: condition.clone(),
                    rounds_remaining: rounds,
                    ends_on_save: ends_on_save.cloned(),
                    save_dc,
                });
            }
        }
        None => {
            projected.retain(|active| active.target != target || active.condition != *condition);
        }
    }
    projected
}

fn apply_resource_spell_effect(
    state: &mut GameState,
    resource: &crate::ContentId,
    amount: u16,
    previous: crate::CharacterResource,
    current: crate::CharacterResource,
) -> Result<(), String> {
    validate_character_resource(previous)?;
    validate_character_resource(current)?;
    let Some(character) = state.character.as_mut() else {
        return Err("resource effects require a ruleset-aware character".to_owned());
    };
    let Some(actual_previous) = character.resources.get(resource).copied() else {
        return Err(format!(
            "resource `{resource}` is not available to the character"
        ));
    };
    let expected = crate::CharacterResource {
        current: actual_previous
            .current
            .saturating_add(i32::from(amount))
            .min(actual_previous.maximum),
        maximum: actual_previous.maximum,
    };
    if actual_previous != previous || expected != current {
        return Err("resource restoration snapshot does not match character state".to_owned());
    }
    character.resources.insert(resource.clone(), current);
    Ok(())
}

fn apply_scene_flag_spell_effect(
    state: &mut GameState,
    key: &str,
    value: i32,
    add: bool,
    previous: Option<i32>,
    current: i32,
) -> Result<(), String> {
    let actual_previous = state.flags.get(key).copied();
    let expected = if add {
        actual_previous
            .unwrap_or_default()
            .checked_add(value)
            .ok_or_else(|| format!("spell effect overflows story flag `{key}`"))?
    } else {
        value
    };
    if actual_previous != previous || expected != current {
        return Err("story-flag snapshot does not match the current value".to_owned());
    }
    state.flags.insert(key.to_owned(), current);
    Ok(())
}

fn validate_effect_roll(
    roll: &DiceRoll,
    expected_dice: &[crate::DiceGroup],
    modifier: i16,
) -> Result<(), String> {
    let expected_count = expected_dice
        .iter()
        .try_fold(0usize, |total, group| {
            total.checked_add(usize::from(group.count))
        })
        .ok_or_else(|| "spell effect dice count exceeds the supported range".to_owned())?;
    let valid_faces = roll.dice.len() == expected_count
        && roll.request.dice == *expected_dice
        && roll.request.modifier == modifier
        && roll.request.mode == crate::RollMode::Normal
        && roll.request.drop_lowest == 0
        && roll.request.drop_highest == 0
        && roll
            .dice
            .iter()
            .zip(
                expected_dice
                    .iter()
                    .flat_map(|group| std::iter::repeat_n(group, usize::from(group.count))),
            )
            .all(|(die, group)| {
                die.sides == group.sides && (1..=group.sides).contains(&die.value) && die.kept
            });
    if !valid_faces {
        return Err("spell effect roll does not match its dice definition".to_owned());
    }
    let total = roll
        .dice
        .iter()
        .filter(|die| die.kept)
        .try_fold(i32::from(modifier), |sum, die| {
            sum.checked_add(i32::from(die.value))
        })
        .ok_or_else(|| "spell effect roll total exceeds the supported range".to_owned())?;
    if i32::from(roll.total) != total {
        return Err("spell effect roll total does not match its dice".to_owned());
    }
    Ok(())
}

pub(crate) fn target_hit_points(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
) -> Result<(i32, i32), String> {
    match target {
        CombatTarget::Player => {
            let Some(player) = state.player_character.as_ref() else {
                return Err("a player character is required for hit-point effects".to_owned());
            };
            let fallback_maximum =
                (8 + i32::from(ability_modifier(player.abilities.constitution))).max(0);
            let maximum = state
                .character
                .as_ref()
                .map(|character| {
                    crate::derive_character_with_equipment(
                        character,
                        ruleset_catalog,
                        &state.inventory,
                        &state.equipment,
                    )
                    .map(|derived| {
                        derived
                            .values
                            .iter()
                            .find_map(|(id, value)| {
                                (id.as_str() == "core.derived.max_hit_points").then_some(*value)
                            })
                            .filter(|value| *value > 0)
                            .unwrap_or(fallback_maximum)
                            .max(0)
                    })
                    .map_err(|error| error.to_string())
                })
                .transpose()?
                .unwrap_or(fallback_maximum);
            Ok((player.hp, maximum))
        }
        CombatTarget::Enemy => {
            let Some(combat) = state.combat.as_ref() else {
                return Err("an opponent can only be targeted during an active duel".to_owned());
            };
            Ok((combat.enemy_hp, combat.setup.enemy_hp.max(0)))
        }
    }
}

pub(crate) fn set_target_hit_points(
    state: &mut GameState,
    target: CombatTarget,
    hit_points: i32,
) -> Result<(), String> {
    match target {
        CombatTarget::Player => {
            if state.player_character.is_none() {
                return Err("a player character is required for hit-point effects".to_owned());
            }
            set_player_hit_points(state, hit_points);
        }
        CombatTarget::Enemy => {
            let Some(combat) = state.combat.as_mut() else {
                return Err("an opponent can only be targeted during an active duel".to_owned());
            };
            combat.enemy_hp = hit_points;
        }
    }
    Ok(())
}

fn set_player_hit_points(state: &mut GameState, hp: i32) {
    if let Some(player) = state.player_character.as_mut() {
        player.hp = hp;
    }
    if let Some(character) = state.character.as_mut()
        && let Ok(id) = crate::ContentId::new("core.resource.hit_points")
        && let Some(resource) = character.resources.get_mut(&id)
    {
        resource.current = hp.max(0);
    }
}

fn validate_character_resource(resource: crate::CharacterResource) -> Result<(), String> {
    if resource.current < 0 || resource.maximum < 0 || resource.current > resource.maximum {
        return Err("spell effect encountered an invalid character resource".to_owned());
    }
    Ok(())
}

fn handle_game_crafting_command(
    state: &GameState,
    inventory_rules: &InventoryRules,
    ruleset_catalog: &RulesetCatalog,
    crafting_rules: &CraftingRules,
    recipe_id: &crate::ContentId,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let Some(recipe) = crafting_rules.recipe(recipe_id) else {
        return rejected_crafting(CraftingError::RecipeNotFound(recipe_id.clone()).to_string());
    };
    if let Err(reason) = validate_crafting_context(state, recipe_id, recipe) {
        return rejected_crafting(reason);
    }
    let Some(check) = recipe.check.as_ref() else {
        return rejected_crafting(CraftingError::MissingCheck(recipe_id.clone()).to_string());
    };
    let modifier = match crafting_check_modifier(state, ruleset_catalog, check) {
        Ok(modifier) => modifier,
        Err(reason) => return rejected_crafting(reason),
    };
    let request = DiceRollRequest {
        label: format!("Crafting check for {recipe_id}"),
        dice: vec![DiceGroup {
            count: 1,
            sides: 20,
        }],
        modifier,
        mode: check.mode,
        drop_lowest: 0,
        drop_highest: 0,
    };
    let mut candidate_rng = rng.clone();
    let Some(dice) = roll_dice(&mut candidate_rng, &request) else {
        return rejected_crafting("the crafting check could not be rolled".to_owned());
    };
    let total = dice.total;
    let exceptional_total = i16::from(check.dc) + i16::from(check.exceptional_margin);
    let outcome = if total >= exceptional_total {
        CraftOutcome::Exceptional
    } else if total >= i16::from(check.dc) {
        CraftOutcome::Standard
    } else {
        CraftOutcome::Flawed
    };
    let mut events = crafting_rules.handle(
        &state.inventory,
        inventory_rules,
        &CraftingCommand::CompleteCraft {
            recipe: recipe_id.clone(),
            outcome,
        },
    );
    let Some(mut event) = events.pop() else {
        return rejected_crafting("the crafting rules returned no result".to_owned());
    };
    match &mut event {
        CraftingEvent::CraftCompleted {
            check: result,
            duration_minutes,
            ..
        } => {
            *result = Some(CraftingCheckResult {
                ability: check.ability,
                skill: check.skill.clone(),
                dc: check.dc,
                dice,
                modifier,
                total,
            });
            *duration_minutes = recipe.duration_minutes;
        }
        CraftingEvent::CraftCommandRejected { reason } => {
            return rejected_crafting(reason.clone());
        }
    }

    *rng = candidate_rng;
    let mut game_events = vec![GameEvent::Crafting(Box::new(event))];
    game_events.extend(advance_clock_events(state, recipe.duration_minutes));
    game_events
}

fn validate_crafting_context(
    state: &GameState,
    recipe_id: &crate::ContentId,
    recipe: &crate::RecipeDefinition,
) -> Result<(), String> {
    if !state.known_recipes.contains(recipe_id) {
        return Err(format!("recipe `{recipe_id}` is not known"));
    }
    let Some(world) = &state.world else {
        return Err("the world has not been initialized".to_owned());
    };
    if world.journey.is_some() {
        return Err("crafting is unavailable during travel".to_owned());
    }
    if state.combat.is_some() {
        return Err("crafting is unavailable during combat".to_owned());
    }
    if recipe
        .required_location
        .as_ref()
        .is_some_and(|location| location != &world.current_location)
    {
        return Err("the character is not at the required crafting location".to_owned());
    }
    if recipe.required_tool.as_ref().is_some_and(|tool| {
        !state
            .inventory
            .unique_items()
            .values()
            .any(|instance| &instance.definition_id == tool)
    }) {
        return Err("the required crafting tool is not in the inventory".to_owned());
    }
    if state.character.is_none() && state.player_character.is_none() {
        return Err("a player character is required to craft".to_owned());
    }
    Ok(())
}

fn crafting_check_modifier(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    check: &crate::CraftingCheckDefinition,
) -> Result<i16, String> {
    let derived = derive_current_character(state, ruleset_catalog)?;
    let base = if let Some(skill) = &check.skill {
        let Some(value) = derived
            .as_ref()
            .and_then(|character| character.skill_modifiers.get(skill))
        else {
            return Err(format!("crafting skill `{skill}` is unavailable"));
        };
        i16::try_from(*value)
            .map_err(|_| format!("crafting skill modifier for `{skill}` is out of range"))?
    } else {
        match configured_ability_modifier(derived.as_ref(), check.ability)? {
            Some(value) => value,
            None => state.player_character.as_ref().map_or_else(
                || Err("a character ability score is required to craft".to_owned()),
                |character| {
                    Ok(i16::from(ability_modifier(
                        character.abilities.get(check.ability),
                    )))
                },
            )?,
        }
    };
    base.checked_add(check.modifier)
        .ok_or_else(|| "the crafting check modifier is out of range".to_owned())
}

fn rejected_crafting(reason: String) -> Vec<GameEvent> {
    vec![GameEvent::Crafting(Box::new(
        CraftingEvent::CraftCommandRejected { reason },
    ))]
}

fn magic_rejection(error: &crate::MagicError) -> GameEvent {
    GameEvent::Magic(Box::new(vec![crate::MagicEvent::MagicCommandRejected {
        reason: error.to_string(),
    }]))
}

fn scene_flag_spell_updates(
    flags: &std::collections::BTreeMap<String, i32>,
    resolution: &SpellCastResolution,
) -> Result<Vec<(String, i32)>, crate::MagicError> {
    let mut projected = flags.clone();
    let mut updates = Vec::new();

    for effect in &resolution.effects {
        let SpellEffect::SceneFlag { key, value, add } = effect else {
            return Err(crate::MagicError::UnsupportedEffectContext);
        };
        let next = if *add {
            projected
                .get(key)
                .copied()
                .unwrap_or_default()
                .checked_add(*value)
                .ok_or_else(|| crate::MagicError::SceneFlagOverflow(key.clone()))?
        } else {
            *value
        };
        projected.insert(key.clone(), next);
        updates.push((key.clone(), next));
    }

    Ok(updates)
}

fn magic_rules_for_state(
    fallback: &MagicRules,
    ruleset_catalog: &RulesetCatalog,
    state: &GameState,
) -> Result<MagicRules, crate::MagicError> {
    let mut rules = state
        .character
        .as_ref()
        .map(|character| ruleset_catalog.magic_rules_for_character(character))
        .transpose()?
        .flatten()
        .unwrap_or_else(|| fallback.clone());
    let preparation_allowed = state
        .world
        .as_ref()
        .is_some_and(|world| world.can_rest && world.journey.is_none());
    rules.set_preparation_window_open(preparation_allowed);
    rules.set_learning_window_open(false);
    Ok(rules)
}

/// Resolves a visible scene choice, including effects and an optional check.
fn derive_current_character(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
) -> Result<Option<crate::DerivedCharacter>, String> {
    state
        .character
        .as_ref()
        .map(|character| {
            derive_character_with_equipment(
                character,
                ruleset_catalog,
                &state.inventory,
                &state.equipment,
            )
            .map_err(|error| error.to_string())
        })
        .transpose()
}

fn configured_ability_modifier(
    derived: Option<&crate::DerivedCharacter>,
    ability: Ability,
) -> Result<Option<i16>, String> {
    let id = match ability {
        Ability::Strength => "core.ability.strength",
        Ability::Dexterity => "core.ability.dexterity",
        Ability::Constitution => "core.ability.constitution",
        Ability::Intelligence => "core.ability.intelligence",
        Ability::Wisdom => "core.ability.wisdom",
        Ability::Charisma => "core.ability.charisma",
    };
    let Some(value) = derived.and_then(|derived| {
        derived
            .ability_modifiers
            .iter()
            .find_map(|(ability_id, value)| (ability_id.as_str() == id).then_some(*value))
    }) else {
        return Ok(None);
    };
    i16::try_from(value)
        .map(Some)
        .map_err(|_| format!("derived modifier for `{id}` exceeds the supported range"))
}

fn configured_derived_value(derived: Option<&crate::DerivedCharacter>, id: &str) -> Option<i32> {
    derived.and_then(|derived| {
        derived
            .values
            .iter()
            .find_map(|(value_id, value)| (value_id.as_str() == id).then_some(*value))
    })
}

fn rejected_command(reason: String) -> Vec<GameEvent> {
    vec![GameEvent::CommandRejected { reason }]
}

fn resolve_scene_choice(
    state: &GameState,
    choice: &SceneChoiceSelection,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    if choice.hidden
        || choice.disabled
        || choice
            .condition
            .as_ref()
            .is_some_and(|condition| !scene_condition_matches(state, condition))
    {
        return vec![GameEvent::CommandRejected {
            reason: "that choice is not currently available".to_owned(),
        }];
    }
    let mut events = vec![GameEvent::SceneChoiceResolved {
        choice_id: choice.choice_id.clone(),
    }];
    match scene_effect_events(state, &choice.effects, &ruleset_catalog.experience) {
        Ok(effects) => events.extend(effects),
        Err(reason) => return rejected_command(reason),
    }

    let target = if let Some(check) = &choice.check {
        let derived = match derive_current_character(state, ruleset_catalog) {
            Ok(derived) => derived,
            Err(reason) => return rejected_command(reason),
        };
        let base_modifier = match configured_ability_modifier(derived.as_ref(), check.ability) {
            Ok(Some(modifier)) => modifier,
            Ok(None) => state.player_character.as_ref().map_or(0, |character| {
                i16::from(ability_modifier(character.abilities.get(check.ability)))
            }),
            Err(reason) => return rejected_command(reason),
        };
        let modifier = base_modifier.saturating_add(check.modifier);
        let request = DiceRollRequest {
            label: format!("{} check", choice.choice_id),
            dice: vec![crate::DiceGroup {
                count: 1,
                sides: 20,
            }],
            modifier,
            mode: check.mode,
            drop_lowest: 0,
            drop_highest: 0,
        };
        let Some(roll) = roll_dice(rng, &request) else {
            return vec![GameEvent::CommandRejected {
                reason: "that ability check could not be rolled".to_owned(),
            }];
        };
        let total = roll.total;
        let success = total >= i16::from(check.dc);
        let check_roll = roll.clone();
        let selected_roll = roll
            .dice
            .iter()
            .find(|die| die.kept)
            .map_or(0, |die| die.value);
        events.push(GameEvent::DiceRolled {
            roll: Box::new(roll),
        });
        events.push(GameEvent::AbilityCheckRolled {
            ability: check.ability,
            dc: check.dc,
            roll: selected_roll,
            modifier: i8::try_from(modifier).unwrap_or_default(),
            total,
            success,
            dice: Some(Box::new(check_roll)),
        });
        if success {
            check
                .success_target
                .clone()
                .or_else(|| choice.target.clone())
        } else {
            check
                .failure_target
                .clone()
                .or_else(|| choice.target.clone())
        }
    } else {
        choice.target.clone()
    };

    if let Some(to) = target {
        events.push(GameEvent::SceneEntered {
            from: state.active_scene.clone(),
            to,
        });
    }
    if let Some(setup) = choice.combat.clone() {
        events.push(GameEvent::CombatStarted {
            combat: Box::new(CombatState::from_setup(setup)),
        });
    }
    events
}

/// Resolves declarative scene effects against projected state without mutating it.
fn scene_effect_events(
    state: &GameState,
    effects: &[SceneEffect],
    experience_rules: &crate::ExperienceRules,
) -> Result<Vec<GameEvent>, String> {
    let mut flags = state.flags.clone();
    let mut known_recipes = state.known_recipes.clone();
    let mut claimed_experience = state.claimed_experience_awards.clone();
    let mut experience = state.total_experience();
    let mut events = Vec::new();
    for effect in effects {
        match effect {
            SceneEffect::SetFlag { key, value } => {
                flags.insert(key.clone(), *value);
                events.push(GameEvent::FlagChanged {
                    key: key.clone(),
                    value: *value,
                });
            }
            SceneEffect::AddFlag { key, amount } => {
                let value = flags.get(key).copied().unwrap_or_default() + amount;
                flags.insert(key.clone(), value);
                events.push(GameEvent::FlagChanged {
                    key: key.clone(),
                    value,
                });
            }
            SceneEffect::LearnRecipe { recipe } => {
                if known_recipes.insert(recipe.clone()) {
                    events.push(GameEvent::RecipeLearned {
                        recipe: recipe.clone(),
                    });
                }
            }
            SceneEffect::AwardExperience { reward } => {
                if claimed_experience.insert(reward.clone()) {
                    let previous = experience
                        .ok_or_else(|| "XP awards require an installed character.".to_owned())?;
                    let award = experience_rules.plan_award(reward, previous)?;
                    experience = Some(award.current);
                    events.push(GameEvent::ExperienceAwarded(award));
                }
            }
        }
    }
    Ok(events)
}

fn handle_game_quest_command(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    quest_rules: &QuestRules,
    command: &QuestSchoolCommand,
) -> Vec<GameEvent> {
    let mut projected = state.clone();
    let definitions = match command {
        QuestSchoolCommand::StartQuest { quest } => {
            let Some(definition) = quest_rules.definition(quest) else {
                return rejected_command(format!(
                    "quest `{quest}` is not defined by this campaign"
                ));
            };
            if projected
                .quests
                .get(quest)
                .is_some_and(|progress| progress.state != crate::QuestState::Hidden)
            {
                return rejected_command(format!("quest `{quest}` is already active or terminal"));
            }
            vec![definition]
        }
        QuestSchoolCommand::ReevaluateQuests => quest_rules.iter().collect(),
    };

    let mut events = Vec::new();
    for definition in definitions {
        let previous = projected.quests.get(&definition.id).cloned();
        let progress = previous.clone().unwrap_or_default();
        let facts = QuestFacts {
            flags: projected.flags.clone(),
            scene_history: projected.scene_history.clone(),
        };
        let evaluation = match crate::evaluate_quest(definition, &progress, &facts) {
            Ok(evaluation) => evaluation,
            Err(error) => return rejected_command(format!("quest evaluation failed: {error:?}")),
        };
        if evaluation.events.is_empty() {
            if matches!(command, QuestSchoolCommand::StartQuest { .. }) {
                return rejected_command("quest start conditions are not met".to_owned());
            }
            continue;
        }
        let event = QuestSchoolEvent::ProgressChanged {
            quest: definition.id.clone(),
            previous,
            current: evaluation.progress,
            transitions: evaluation.events,
        };
        if !apply_quest_school_event(&mut projected, &event, ruleset_catalog, quest_rules) {
            return rejected_command(
                "quest progress or reward effects could not be applied".to_owned(),
            );
        }
        events.push(GameEvent::QuestSchool(Box::new(event)));
    }
    events
}

fn apply_quest_school_event(
    state: &mut GameState,
    event: &QuestSchoolEvent,
    ruleset_catalog: &RulesetCatalog,
    quest_rules: &QuestRules,
) -> bool {
    let QuestSchoolEvent::ProgressChanged {
        quest,
        previous,
        current,
        transitions,
    } = event;
    if state.quests.get(quest) != previous.as_ref() || transitions.is_empty() {
        return false;
    }

    let Some(definition) = quest_rules.definition(quest) else {
        return false;
    };
    let prior_progress = previous.clone().unwrap_or_default();
    let facts = QuestFacts {
        flags: state.flags.clone(),
        scene_history: state.scene_history.clone(),
    };
    let Ok(expected) = crate::evaluate_quest(definition, &prior_progress, &facts) else {
        return false;
    };
    if expected.progress != *current || expected.events != *transitions {
        return false;
    }

    let mut projected = state.clone();
    for transition in transitions {
        if let crate::QuestEvent::QuestRewardApplied { effect, .. } = transition {
            let Ok(reward_events) = scene_effect_events(
                &projected,
                std::slice::from_ref(effect),
                &ruleset_catalog.experience,
            ) else {
                return false;
            };
            if !apply_quest_reward_events(&mut projected, &reward_events, ruleset_catalog) {
                return false;
            }
        }
    }
    projected.quests.insert(quest.clone(), current.clone());
    *state = projected;
    true
}

fn apply_quest_reward_events(
    state: &mut GameState,
    events: &[GameEvent],
    ruleset_catalog: &RulesetCatalog,
) -> bool {
    for event in events {
        match event {
            GameEvent::FlagChanged { key, value } => {
                state.flags.insert(key.clone(), *value);
            }
            GameEvent::RecipeLearned { recipe } => {
                state.known_recipes.insert(recipe.clone());
            }
            GameEvent::ExperienceAwarded(award) => {
                let Some(previous) = state.total_experience() else {
                    return false;
                };
                let Ok(expected) = ruleset_catalog
                    .experience
                    .plan_award(&award.reward, previous)
                else {
                    return false;
                };
                if expected != *award
                    || !state.claimed_experience_awards.insert(award.reward.clone())
                {
                    return false;
                }
                if let Some(character) = state.character.as_mut() {
                    character.experience = award.current;
                }
                if let Some(character) = state.player_character.as_mut() {
                    character.experience = award.current;
                }
            }
            _ => return false,
        }
    }
    true
}

/// Rolls a generic request and turns it into the common dice event.
fn roll_request(request: &DiceRollRequest, rng: &mut ChaCha8Rng) -> Vec<GameEvent> {
    roll_dice(rng, request).map_or_else(
        || {
            vec![GameEvent::CommandRejected {
                reason: "that dice request is invalid".to_owned(),
            }]
        },
        |roll| {
            vec![GameEvent::DiceRolled {
                roll: Box::new(roll),
            }]
        },
    )
}

/// Validates and starts a content-authored duel.
fn start_duel(state: &GameState, setup: &DuelSetup) -> Vec<GameEvent> {
    if state
        .player_character
        .as_ref()
        .is_none_or(|character| character.hp <= 0)
    {
        return vec![GameEvent::CommandRejected {
            reason: "a player character is required before entering a duel".to_owned(),
        }];
    }
    if state.combat.is_some() {
        return vec![GameEvent::CommandRejected {
            reason: "a duel is already active".to_owned(),
        }];
    }
    if setup.enemy_hp <= 0
        || setup.enemy_ac == 0
        || setup.item_heal <= 0
        || setup.item_name.trim().is_empty()
        || !setup.enemy_damage.is_valid()
    {
        return vec![GameEvent::CommandRejected {
            reason: "the duel setup is invalid".to_owned(),
        }];
    }
    vec![GameEvent::CombatStarted {
        combat: Box::new(CombatState::from_setup(setup.clone())),
    }]
}

/// Installs a journey and rolls each populated event slot exactly once.
fn start_travel(state: &GameState, setup: &JourneySetup, rng: &mut ChaCha8Rng) -> Vec<GameEvent> {
    let Some(world) = &state.world else {
        return vec![GameEvent::CommandRejected {
            reason: "the world has not been initialized".to_owned(),
        }];
    };
    if world.journey.is_some() {
        return vec![GameEvent::CommandRejected {
            reason: "a journey is already active".to_owned(),
        }];
    }
    if world.current_location != setup.from {
        return vec![GameEvent::CommandRejected {
            reason: "the journey does not start at the current location".to_owned(),
        }];
    }
    if setup.distance == 0 || setup.event_slots.len() > setup.distance as usize {
        return vec![GameEvent::CommandRejected {
            reason: "the journey distance and event slots are invalid".to_owned(),
        }];
    }

    let mut planned_events = vec![None; setup.distance as usize];
    let mut random_values = 0_u64;
    for (segment, candidates) in setup.event_slots.iter().enumerate() {
        if !candidates.is_empty() {
            let index = (rng.next_u32() as usize) % candidates.len();
            planned_events[segment] = Some(candidates[index].clone());
            random_values = random_values.saturating_add(1);
        }
    }
    let journey = crate::JourneyState {
        setup: setup.clone(),
        progress: 0,
        planned_events,
        triggered_events: std::collections::BTreeSet::new(),
    };
    let mut events = Vec::new();
    if random_values > 0 {
        events.push(GameEvent::RandomValuesConsumed {
            count: random_values,
        });
    }
    events.push(GameEvent::JourneyStarted {
        journey: Box::new(journey),
    });
    events
}

/// Advances one segment, resolves its planned event, and completes arrival.
fn advance_journey(state: &GameState) -> Vec<GameEvent> {
    let Some(world) = &state.world else {
        return vec![GameEvent::CommandRejected {
            reason: "the world has not been initialized".to_owned(),
        }];
    };
    let Some(journey) = &world.journey else {
        return vec![GameEvent::CommandRejected {
            reason: "there is no active journey".to_owned(),
        }];
    };
    if journey.progress >= journey.setup.distance {
        return vec![GameEvent::CommandRejected {
            reason: "the journey has already reached its destination".to_owned(),
        }];
    }

    let segment = journey.progress;
    let progress = segment.saturating_add(1);
    let mut events = advance_clock_events(state, 60);
    events.push(GameEvent::JourneyAdvanced {
        progress,
        distance: journey.setup.distance,
    });
    if let Some(Some(event)) = journey.planned_events.get(segment as usize) {
        events.push(GameEvent::TravelEventTriggered {
            segment,
            event: event.clone(),
        });
        if let Some(key) = &event.flag_key {
            events.push(GameEvent::FlagChanged {
                key: key.clone(),
                value: event.flag_value.unwrap_or_default(),
            });
        }
        if let Some(to) = &event.target_scene {
            events.push(GameEvent::SceneEntered {
                from: state.active_scene.clone(),
                to: to.clone(),
            });
        }
    }
    if progress == journey.setup.distance {
        events.push(GameEvent::TravelCompleted {
            location: journey.setup.to.clone(),
            can_rest: journey.setup.destination_can_rest,
        });
    }
    events
}

/// Resolves a rest action and all schedule hooks crossed by the rest period.
fn rest(state: &GameState, ruleset_catalog: &RulesetCatalog) -> Vec<GameEvent> {
    let Some(world) = &state.world else {
        return vec![GameEvent::CommandRejected {
            reason: "the world has not been initialized".to_owned(),
        }];
    };
    if world.journey.is_some() {
        return vec![GameEvent::CommandRejected {
            reason: "travel must be completed before resting".to_owned(),
        }];
    }
    if !world.can_rest {
        return vec![GameEvent::CommandRejected {
            reason: "this location does not permit rest".to_owned(),
        }];
    }
    if state.player_character.is_none() && state.character.is_none() {
        return vec![GameEvent::CommandRejected {
            reason: "a player character is required before resting".to_owned(),
        }];
    }
    let derived = match derive_current_character(state, ruleset_catalog) {
        Ok(derived) => derived,
        Err(reason) => return rejected_command(reason),
    };
    let constitution_modifier =
        match configured_ability_modifier(derived.as_ref(), Ability::Constitution) {
            Ok(Some(modifier)) => modifier,
            Ok(None) => state.player_character.as_ref().map_or(0, |character| {
                i16::from(ability_modifier(character.abilities.constitution))
            }),
            Err(reason) => return rejected_command(reason),
        };
    let max_hp = configured_derived_value(derived.as_ref(), "core.derived.max_hit_points")
        .unwrap_or_else(|| 8 + i32::from(constitution_modifier))
        .max(0);
    let mut events = advance_clock_events(state, 480);
    let (resources, spell_slots) =
        long_rest_recovery_snapshots(state, ruleset_catalog, derived.as_ref());
    events.push(GameEvent::Rested {
        hp: max_hp,
        resources,
        spell_slots,
        temporary_spell_slots: BTreeMap::new(),
    });
    events
}

/// Resolves one hour of short rest without recovering hit points or spell slots.
fn short_rest(state: &GameState, ruleset_catalog: &RulesetCatalog) -> Vec<GameEvent> {
    let Some(world) = &state.world else {
        return rejected_command("the world has not been initialized".to_owned());
    };
    if world.journey.is_some() {
        return rejected_command("travel must be completed before resting".to_owned());
    }
    if state.combat.is_some() {
        return rejected_command("a short rest is unavailable during a duel".to_owned());
    }
    if !world.can_rest {
        return rejected_command("this location does not permit rest".to_owned());
    }
    if state.player_character.is_none() && state.character.is_none() {
        return rejected_command("a player character is required before resting".to_owned());
    }
    let derived = match derive_current_character(state, ruleset_catalog) {
        Ok(derived) => derived,
        Err(reason) => return rejected_command(reason),
    };
    let resources = short_rest_recovery_snapshots(state, ruleset_catalog, derived.as_ref());
    let mut events = advance_clock_events(state, 60);
    events.push(GameEvent::ShortRested { resources });
    events
}

fn short_rest_recovery_snapshots(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    derived: Option<&crate::DerivedCharacter>,
) -> BTreeMap<crate::ContentId, crate::CharacterResource> {
    state
        .character
        .as_ref()
        .zip(derived)
        .map(|(character, derived)| {
            ruleset_catalog
                .resources
                .iter()
                .filter(|resource| {
                    resource.short_rest_recovery.is_some()
                        || matches!(
                            resource.recovery.as_deref(),
                            Some("short-rest" | "short-or-long-rest")
                        )
                })
                .filter_map(|resource| {
                    let value = derived.resources.get(&resource.id)?;
                    let current = character.resources.get(&resource.id)?;
                    let restored = if matches!(
                        resource.recovery.as_deref(),
                        Some("short-rest" | "short-or-long-rest")
                    ) {
                        Some(value.maximum)
                    } else {
                        let recovery = resource.short_rest_recovery.as_ref()?;
                        let class_level = character
                            .classes
                            .iter()
                            .find(|class| class.class_id == recovery.class_id)?
                            .level;
                        (class_level >= recovery.minimum_class_level).then(|| {
                            current
                                .current
                                .saturating_add(i32::from(recovery.amount))
                                .min(value.maximum)
                        })
                    }?;
                    Some((
                        resource.id.clone(),
                        crate::CharacterResource {
                            current: restored,
                            maximum: value.maximum,
                        },
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn long_rest_recovery_snapshots(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    derived: Option<&crate::DerivedCharacter>,
) -> (
    BTreeMap<crate::ContentId, crate::CharacterResource>,
    BTreeMap<u8, crate::CharacterResource>,
) {
    let resources = state
        .character
        .as_ref()
        .zip(derived)
        .map(|(character, derived)| {
            ruleset_catalog
                .resources
                .iter()
                .filter(|resource| {
                    matches!(
                        resource.recovery.as_deref(),
                        Some("long-rest" | "short-or-long-rest")
                    )
                })
                .filter_map(|resource| {
                    derived.resources.get(&resource.id).map(|value| {
                        (
                            resource.id.clone(),
                            crate::CharacterResource {
                                current: value.maximum,
                                maximum: value.maximum,
                            },
                        )
                    })
                })
                .filter(|(id, _)| character.resources.contains_key(id))
                .collect::<BTreeMap<_, _>>()
        })
        .unwrap_or_default();
    let spell_slots = state
        .character
        .as_ref()
        .map(|character| {
            character
                .spellcasting
                .slots
                .iter()
                .map(|(level, slot)| {
                    (
                        *level,
                        crate::CharacterResource {
                            current: slot.maximum,
                            maximum: slot.maximum,
                        },
                    )
                })
                .collect::<BTreeMap<_, _>>()
        })
        .filter(|slots| !slots.is_empty())
        .or_else(|| {
            state.player_character.as_ref().map(|character| {
                character
                    .spellcasting
                    .slots
                    .iter()
                    .enumerate()
                    .filter(|(_, slot)| slot.maximum > 0)
                    .filter_map(|(index, slot)| {
                        u8::try_from(index + 1).ok().map(|level| {
                            (
                                level,
                                crate::CharacterResource {
                                    current: i32::from(slot.maximum),
                                    maximum: i32::from(slot.maximum),
                                },
                            )
                        })
                    })
                    .collect::<BTreeMap<_, _>>()
            })
        })
        .unwrap_or_default();
    (resources, spell_slots)
}

/// Builds clock and schedule events without mutating state.
fn advance_clock_events(state: &GameState, minutes: u32) -> Vec<GameEvent> {
    let Some(world) = &state.world else {
        return Vec::new();
    };
    let next_minute = world.clock.total_minutes.saturating_add(u64::from(minutes));
    let mut events = vec![GameEvent::ClockAdvanced { minutes }];
    for hook in &world.schedules {
        if hook.at_minute <= next_minute && !world.triggered_schedules.contains(&hook.id) {
            events.push(GameEvent::ScheduleHookTriggered { hook: hook.clone() });
            if let Some(key) = &hook.flag_key {
                events.push(GameEvent::FlagChanged {
                    key: key.clone(),
                    value: hook.flag_value.unwrap_or_default(),
                });
            }
            if let Some(to) = &hook.target_scene {
                events.push(GameEvent::SceneEntered {
                    from: state.active_scene.clone(),
                    to: to.clone(),
                });
            }
        }
    }
    events
}

/// Resolves one player combat action and, when needed, the enemy response.
#[expect(
    clippy::too_many_lines,
    reason = "the four-action combat reducer is kept together so its event order is auditable"
)]
fn resolve_combat_action(
    state: &GameState,
    action: CombatAction,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let Some(combat) = &state.combat else {
        return vec![GameEvent::CommandRejected {
            reason: "there is no active duel".to_owned(),
        }];
    };
    if combat.outcome.is_some() {
        return vec![GameEvent::CommandRejected {
            reason: "the duel has already ended".to_owned(),
        }];
    }
    if action == CombatAction::CastLeveledSpell && combat.bonus_spell_limits_action {
        return rejected_command(
            "only a cantrip can be cast with an action after a bonus-action spell".to_owned(),
        );
    }
    let Some(character) = &state.player_character else {
        return vec![GameEvent::CommandRejected {
            reason: "a player character is required for combat".to_owned(),
        }];
    };

    let derived = match derive_current_character(state, ruleset_catalog) {
        Ok(derived) => derived,
        Err(reason) => return rejected_command(reason),
    };
    let mut events = vec![GameEvent::CombatActionDeclared { action }];
    let mut player_hp = character.hp;
    let casting_ability = character.spellcasting.casting_ability;
    let casting_modifier = match configured_ability_modifier(derived.as_ref(), casting_ability) {
        Ok(Some(modifier)) => modifier,
        Ok(None) => i16::from(ability_modifier(character.abilities.get(casting_ability))),
        Err(reason) => return rejected_command(reason),
    };
    let attack_fallback =
        casting_modifier.saturating_add(i16::from(proficiency_bonus(character.level)));
    let attack_modifier =
        match configured_derived_value(derived.as_ref(), "core.derived.spell_attack_bonus") {
            Some(value) => match i16::try_from(value) {
                Ok(value) => value,
                Err(_) => {
                    return rejected_command(
                        "derived spell attack bonus exceeds the supported range".to_owned(),
                    );
                }
            },
            None => attack_fallback,
        };
    let constitution_modifier =
        match configured_ability_modifier(derived.as_ref(), Ability::Constitution) {
            Ok(Some(modifier)) => modifier,
            Ok(None) => i16::from(ability_modifier(character.abilities.constitution)),
            Err(reason) => return rejected_command(reason),
        };
    let dexterity_modifier = match configured_ability_modifier(derived.as_ref(), Ability::Dexterity)
    {
        Ok(Some(modifier)) => modifier,
        Ok(None) => i16::from(ability_modifier(character.abilities.dexterity)),
        Err(reason) => return rejected_command(reason),
    };
    let max_hp = configured_derived_value(derived.as_ref(), "core.derived.max_hit_points")
        .unwrap_or_else(|| 8 + i32::from(constitution_modifier))
        .max(0);
    let Ok(player_ac) = configured_derived_value(derived.as_ref(), "core.derived.armor_class")
        .unwrap_or_else(|| 10 + i32::from(dexterity_modifier))
        .try_into()
    else {
        return rejected_command("derived armor class exceeds the supported range".to_owned());
    };

    match action {
        CombatAction::CastCantrip | CombatAction::CastLeveledSpell => {
            let (damage_dice, slot_level) = match action {
                CombatAction::CastCantrip => (
                    DiceRollRequest {
                        label: "Cantrip damage".to_owned(),
                        dice: vec![DiceGroup { count: 1, sides: 8 }],
                        modifier: casting_modifier,
                        mode: crate::RollMode::Normal,
                        drop_lowest: 0,
                        drop_highest: 0,
                    },
                    None,
                ),
                CombatAction::CastLeveledSpell => {
                    if character
                        .spellcasting
                        .slots
                        .first()
                        .is_none_or(|slot| slot.remaining == 0)
                    {
                        return vec![GameEvent::CommandRejected {
                            reason: "no first-level spell slot remains".to_owned(),
                        }];
                    }
                    (
                        DiceRollRequest {
                            label: "Leveled spell damage".to_owned(),
                            dice: vec![DiceGroup {
                                count: 2,
                                sides: 10,
                            }],
                            modifier: casting_modifier,
                            mode: crate::RollMode::Normal,
                            drop_lowest: 0,
                            drop_highest: 0,
                        },
                        Some(1),
                    )
                }
                CombatAction::UseItem | CombatAction::AttemptEscape => unreachable!(),
            };
            if let Some(level) = slot_level {
                events.push(GameEvent::CombatSpellSlotSpent { level });
            }
            let attack_mode = condition_attack_roll_mode(
                Some(combat),
                CombatTarget::Player,
                CombatTarget::Enemy,
                ruleset_catalog,
            );
            let attack = roll_attack_with_mode(
                rng,
                &format!("{} attack", combat.setup.enemy_name),
                attack_modifier,
                attack_mode,
            );
            let Some(attack) = attack else {
                return vec![GameEvent::CommandRejected {
                    reason: "the attack dice could not be rolled".to_owned(),
                }];
            };
            let hit = attack_hits(&attack, combat.setup.enemy_ac);
            events.push(GameEvent::DiceRolled {
                roll: Box::new(attack.clone()),
            });
            events.push(GameEvent::CombatAttackResolved {
                attacker: CombatActor::Player,
                total: attack.total,
                target_ac: combat.setup.enemy_ac,
                hit,
            });
            if hit {
                let Some(damage) = roll_dice(rng, &damage_dice) else {
                    return vec![GameEvent::CommandRejected {
                        reason: "the damage dice could not be rolled".to_owned(),
                    }];
                };
                let amount = i32::from(damage.total.max(0)).min(combat.enemy_hp);
                let remaining_hp = combat.enemy_hp - amount;
                events.push(GameEvent::DiceRolled {
                    roll: Box::new(damage),
                });
                events.push(GameEvent::CombatDamageApplied {
                    target: CombatTarget::Enemy,
                    amount,
                    remaining_hp,
                });
                if remaining_hp <= 0 {
                    return append_combat_end(events, combat, CombatOutcome::Victory, state);
                }
            }
        }
        CombatAction::UseItem => {
            if !combat.item_available {
                return vec![GameEvent::CommandRejected {
                    reason: "the duel item has already been used".to_owned(),
                }];
            }
            if player_hp >= max_hp {
                return vec![GameEvent::CommandRejected {
                    reason: "the healing item is not needed yet".to_owned(),
                }];
            }
            player_hp = (player_hp + combat.setup.item_heal).min(max_hp);
            events.push(GameEvent::CombatItemConsumed);
            events.push(GameEvent::CombatPlayerHealed { hp: player_hp });
        }
        CombatAction::AttemptEscape => {
            let escape_modifier = dexterity_modifier;
            let Some(roll) = roll_attack(rng, "Escape check", escape_modifier) else {
                return vec![GameEvent::CommandRejected {
                    reason: "the escape dice could not be rolled".to_owned(),
                }];
            };
            let success = roll.total >= i16::from(combat.setup.escape_dc);
            events.push(GameEvent::DiceRolled {
                roll: Box::new(roll.clone()),
            });
            events.push(GameEvent::CombatEscapeResolved {
                total: roll.total,
                dc: combat.setup.escape_dc,
                success,
            });
            if success {
                return append_combat_end(events, combat, CombatOutcome::Escaped, state);
            }
        }
    }

    append_enemy_turn(
        events,
        state,
        combat,
        player_hp,
        player_ac,
        ruleset_catalog,
        rng,
    )
}

/// Rolls one d20 attack-style request with a supplied modifier.
fn roll_attack(rng: &mut ChaCha8Rng, label: &str, modifier: i16) -> Option<DiceRoll> {
    roll_attack_with_mode(rng, label, modifier, crate::RollMode::Normal)
}

fn roll_attack_with_mode(
    rng: &mut ChaCha8Rng,
    label: &str,
    modifier: i16,
    mode: crate::RollMode,
) -> Option<DiceRoll> {
    roll_dice(
        rng,
        &DiceRollRequest {
            label: label.to_owned(),
            dice: vec![DiceGroup {
                count: 1,
                sides: 20,
            }],
            modifier,
            mode,
            drop_lowest: 0,
            drop_highest: 0,
        },
    )
}

/// Resolves the opponent's response and advances the duel round when alive.
fn append_enemy_turn(
    mut events: Vec<GameEvent>,
    state: &GameState,
    combat: &CombatState,
    player_hp: i32,
    player_ac: i16,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    if state.player_character.is_none() {
        return events;
    }
    if condition_prevents_actions(combat, CombatTarget::Enemy, ruleset_catalog) {
        events = match append_condition_end_saves(
            events,
            state,
            combat,
            CombatTarget::Enemy,
            ruleset_catalog,
            rng,
        ) {
            Ok(events) => events,
            Err(reason) => return rejected_command(reason),
        };
        events.push(GameEvent::CombatRoundAdvanced {
            round: combat.round.saturating_add(1),
        });
        return events;
    }
    let mode = condition_attack_roll_mode(
        Some(combat),
        CombatTarget::Enemy,
        CombatTarget::Player,
        ruleset_catalog,
    );
    let Some(attack) = roll_attack_with_mode(
        rng,
        &format!("{} attack", combat.setup.enemy_name),
        i16::from(combat.setup.enemy_attack_bonus),
        mode,
    ) else {
        return vec![GameEvent::CommandRejected {
            reason: "the enemy attack dice could not be rolled".to_owned(),
        }];
    };
    let target_ac = u8::try_from(player_ac.max(0)).unwrap_or_default();
    let hit = attack_hits(&attack, target_ac);
    events.push(GameEvent::DiceRolled {
        roll: Box::new(attack.clone()),
    });
    events.push(GameEvent::CombatAttackResolved {
        attacker: CombatActor::Enemy,
        total: attack.total,
        target_ac,
        hit,
    });
    if hit {
        let Some(damage) = roll_dice(rng, &combat.setup.enemy_damage) else {
            return vec![GameEvent::CommandRejected {
                reason: "the enemy damage dice could not be rolled".to_owned(),
            }];
        };
        let amount = i32::from(damage.total.max(0)).min(player_hp);
        let remaining_hp = player_hp - amount;
        events.push(GameEvent::DiceRolled {
            roll: Box::new(damage),
        });
        events.push(GameEvent::CombatDamageApplied {
            target: CombatTarget::Player,
            amount,
            remaining_hp,
        });
        if remaining_hp <= 0 {
            return append_combat_end(events, combat, CombatOutcome::Defeat, state);
        }
    }
    events = match append_condition_end_saves(
        events,
        state,
        combat,
        CombatTarget::Enemy,
        ruleset_catalog,
        rng,
    ) {
        Ok(events) => events,
        Err(reason) => return rejected_command(reason),
    };
    events.push(GameEvent::CombatRoundAdvanced {
        round: combat.round.saturating_add(1),
    });
    events
}

fn append_condition_end_saves(
    mut events: Vec<GameEvent>,
    state: &GameState,
    combat: &CombatState,
    target: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<Vec<GameEvent>, String> {
    for active in combat.conditions.iter().filter(|condition| {
        condition.target == target
            && condition.rounds_remaining > 0
            && condition.ends_on_save.is_some()
    }) {
        let ability = active
            .ends_on_save
            .as_ref()
            .expect("filtered conditions have a save ability");
        let dc = active
            .save_dc
            .ok_or_else(|| "a save-ended condition is missing its save DC".to_owned())?;
        let (modifier, auto_failed) =
            target_saving_throw_state(state, ruleset_catalog, target, ability)?;
        let condition_name = ruleset_catalog
            .conditions
            .iter()
            .find(|definition| definition.id == active.condition)
            .map_or_else(
                || active.condition.to_string(),
                |definition| definition.title.clone(),
            );
        let ability_name = ruleset_catalog
            .abilities
            .iter()
            .find(|definition| definition.id == *ability)
            .map_or_else(
                || ability.to_string(),
                |definition| definition.title.clone(),
            );
        let roll = roll_attack_with_mode(
            rng,
            &format!("{condition_name}: end-of-turn {ability_name} save"),
            modifier,
            crate::RollMode::Normal,
        )
        .ok_or_else(|| "the condition ending save could not be rolled".to_owned())?;
        let success = !auto_failed && roll.total >= i16::from(dc);
        events.push(GameEvent::DiceRolled {
            roll: Box::new(roll.clone()),
        });
        events.push(GameEvent::CombatConditionSaveResolved {
            target,
            condition: active.condition.clone(),
            roll: Box::new(roll),
            dc,
            success,
        });
    }
    Ok(events)
}

fn condition_prevents_actions(
    combat: &CombatState,
    target: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
) -> bool {
    combat.conditions.iter().any(|active| {
        active.target == target
            && active.rounds_remaining > 0
            && ruleset_catalog
                .conditions
                .iter()
                .any(|definition| definition.id == active.condition && definition.prevents_actions)
    })
}

fn condition_attack_roll_mode(
    combat: Option<&CombatState>,
    attacker: CombatTarget,
    target: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
) -> crate::RollMode {
    let Some(combat) = combat else {
        return crate::RollMode::Normal;
    };
    let mut advantage = false;
    let mut disadvantage = false;
    for active in combat.conditions.iter().filter(|active| {
        (active.target == attacker || active.target == target) && active.rounds_remaining > 0
    }) {
        let Some(definition) = ruleset_catalog
            .conditions
            .iter()
            .find(|definition| definition.id == active.condition)
        else {
            continue;
        };
        let roll_modes = [
            (active.target == attacker, definition.attack_rolls_by),
            (active.target == target, definition.attack_rolls_against),
        ];
        for (_, mode) in roll_modes.into_iter().filter(|(applies, _)| *applies) {
            match mode {
                Some(crate::RollMode::Advantage) => advantage = true,
                Some(crate::RollMode::Disadvantage) => disadvantage = true,
                Some(crate::RollMode::Normal) | None => {}
            }
        }
    }
    match (advantage, disadvantage) {
        (true, false) => crate::RollMode::Advantage,
        (false, true) => crate::RollMode::Disadvantage,
        (true, true) | (false, false) => crate::RollMode::Normal,
    }
}

/// Emits the terminal event and its authored scene route.
fn append_combat_end(
    mut events: Vec<GameEvent>,
    combat: &CombatState,
    outcome: CombatOutcome,
    state: &GameState,
) -> Vec<GameEvent> {
    events.push(GameEvent::CombatEnded {
        outcome,
        setup: combat.setup.clone(),
    });
    let target = match outcome {
        CombatOutcome::Victory => combat.setup.victory_target.clone(),
        CombatOutcome::Escaped => combat.setup.escape_target.clone(),
        CombatOutcome::Defeat => combat.setup.defeat_target.clone(),
    };
    if let Some(to) = target {
        events.push(GameEvent::SceneEntered {
            from: state.active_scene.clone(),
            to,
        });
    }
    events
}

/// Evaluates a scene condition against authoritative game state.
#[must_use]
pub fn scene_condition_matches(state: &GameState, condition: &crate::SceneCondition) -> bool {
    match condition {
        crate::SceneCondition::FlagEquals { key, value } => {
            state.flags.get(key).copied().unwrap_or_default() == *value
        }
    }
}

/// Applies previously generated events to the game state.
///
/// This function is intentionally "dumb." It does not make gameplay decisions;
/// it simply updates the state to reflect the supplied events.
///
/// This compatibility helper uses empty inventory rules. Use
/// [`apply_events_with_inventory_rules`] when applying pack-defined item events.
///
/// # Parameters
///
/// * `state` - Game state to update.
/// * `events` - Events to apply in chronological order.
pub fn apply_events(state: &mut GameState, events: &[GameEvent]) {
    apply_events_with_inventory_rules(state, events, &InventoryRules::default());
}

/// Applies game events using the active content pack's inventory rules.
///
/// # Parameters
///
/// * `state` - Game state to update.
/// * `events` - Events to apply in chronological order.
/// * `inventory_rules` - Validated rules used to check item event replays.
pub fn apply_events_with_inventory_rules(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
) {
    apply_events_with_game_rules(state, events, inventory_rules, &LootRules::default());
}

/// Applies events using the active pack's inventory and loot rules.
///
/// This is the replay counterpart to [`GameEngine::new_with_loot_rules`].
pub fn apply_events_with_game_rules(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
) {
    apply_events_with_magic_rules(
        state,
        events,
        inventory_rules,
        loot_rules,
        &RulesetCatalog::default(),
        &MagicRules::default(),
    );
}

/// Applies events and regenerates crafting completions from the saved random stream.
pub fn apply_events_with_crafting_rules(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    crafting_rules: &CraftingRules,
) {
    apply_events_with_crafting_and_shop_locations(
        state,
        events,
        inventory_rules,
        loot_rules,
        ruleset_catalog,
        magic_rules,
        crafting_rules,
        None,
        &QuestRules::default(),
    );
}

/// Applies a full event batch using the active campaign's crafting and quest rules.
#[expect(
    clippy::too_many_arguments,
    reason = "replay must receive the same validated catalogs as the producing engine"
)]
pub fn apply_events_with_crafting_and_quest_rules(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    crafting_rules: &CraftingRules,
    quest_rules: &QuestRules,
) {
    apply_events_with_crafting_and_shop_locations(
        state,
        events,
        inventory_rules,
        loot_rules,
        ruleset_catalog,
        magic_rules,
        crafting_rules,
        None,
        quest_rules,
    );
}

/// Applies a full event batch using crafting, quest, and campaign shop rules.
#[expect(
    clippy::too_many_arguments,
    reason = "replay must receive the same validated catalogs as the producing engine"
)]
pub fn apply_events_with_crafting_quest_rules_and_shop_locations(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    crafting_rules: &CraftingRules,
    quest_rules: &QuestRules,
    shop_locations: &BTreeMap<crate::ContentId, crate::ContentId>,
) {
    apply_events_with_crafting_and_shop_locations(
        state,
        events,
        inventory_rules,
        loot_rules,
        ruleset_catalog,
        magic_rules,
        crafting_rules,
        Some(shop_locations),
        quest_rules,
    );
}

/// Applies events using campaign shop locations as part of commerce replay.
///
/// Events for purchases or sales are ignored if the shop is not defined by
/// `shop_locations`, the world is unavailable, travel is active, or the player
/// is no longer at the shop's location. Pass the same map used to configure the
/// [`GameEngine`] that produced the event batch.
#[expect(
    clippy::too_many_arguments,
    reason = "shop-aware replay takes the same validated rule catalogs as the producing engine"
)]
pub fn apply_events_with_crafting_rules_and_shop_locations(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    crafting_rules: &CraftingRules,
    shop_locations: &BTreeMap<crate::ContentId, crate::ContentId>,
) {
    apply_events_with_crafting_and_shop_locations(
        state,
        events,
        inventory_rules,
        loot_rules,
        ruleset_catalog,
        magic_rules,
        crafting_rules,
        Some(shop_locations),
        &QuestRules::default(),
    );
}

#[expect(
    clippy::too_many_arguments,
    reason = "replay must receive every catalog needed to regenerate and validate event batches"
)]
fn apply_events_with_crafting_and_shop_locations(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    crafting_rules: &CraftingRules,
    shop_locations: Option<&BTreeMap<crate::ContentId, crate::ContentId>>,
    quest_rules: &QuestRules,
) {
    let mut index = 0;
    let runtime_rules = RuntimeRules {
        inventory: inventory_rules,
        ruleset: ruleset_catalog,
        loot: loot_rules,
        magic: magic_rules,
        crafting: crafting_rules,
        quests: quest_rules,
        shop_locations,
    };
    while index < events.len() {
        if matches!(events.get(index), Some(GameEvent::TargetedSpellCast(_))) {
            let Some(applied_count) =
                replay_targeted_spell_cast(state, events, index, &runtime_rules)
            else {
                return;
            };
            index += applied_count;
            continue;
        }
        if let Some(GameEvent::Item(item)) = events.get(index)
            && let crate::ItemEvent::ItemUsed(resolution) = item.as_ref()
        {
            let Some(applied_count) = replay_item_use(
                state,
                events,
                index,
                &runtime_rules,
                resolution.item.instance_id,
            ) else {
                return;
            };
            index += applied_count;
            continue;
        }

        if let Some(GameEvent::Crafting(crafting_event)) = events.get(index)
            && let CraftingEvent::CraftCompleted { recipe, .. } = crafting_event.as_ref()
        {
            let Some(applied_count) =
                replay_craft_completion(state, events, index, &runtime_rules, recipe)
            else {
                return;
            };
            index += applied_count;
            continue;
        }
        apply_events_with_magic_rules_and_shop_locations(
            state,
            &events[index..=index],
            inventory_rules,
            loot_rules,
            ruleset_catalog,
            magic_rules,
            shop_locations,
            quest_rules,
        );
        index += 1;
    }
}

fn replay_craft_completion(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    runtime_rules: &RuntimeRules<'_>,
    recipe: &crate::ContentId,
) -> Option<usize> {
    let mut replay_rng = rng_from_state(state);
    let expected = handle_game_crafting_command(
        state,
        runtime_rules.inventory,
        runtime_rules.ruleset,
        runtime_rules.crafting,
        recipe,
        &mut replay_rng,
    );
    let end = index.checked_add(expected.len())?;
    if events.get(index..end) != Some(expected.as_slice()) {
        return None;
    }
    let Some(GameEvent::Crafting(validated_event)) = expected.first() else {
        return None;
    };
    crate::apply_crafting_events(
        &mut state.inventory,
        runtime_rules.inventory,
        std::slice::from_ref(validated_event.as_ref()),
    )
    .ok()?;
    if let CraftingEvent::CraftCompleted {
        check: Some(check), ..
    } = validated_event.as_ref()
    {
        state.rng_counter = state
            .rng_counter
            .saturating_add(u64::try_from(check.dice.dice.len()).unwrap_or(u64::MAX));
    }
    apply_events_with_magic_rules_and_shop_locations(
        state,
        &expected[1..],
        runtime_rules.inventory,
        runtime_rules.loot,
        runtime_rules.ruleset,
        runtime_rules.magic,
        runtime_rules.shop_locations,
        runtime_rules.quests,
    );
    Some(expected.len())
}

fn plan_item_use(
    state: &GameState,
    runtime_rules: &RuntimeRules<'_>,
    instance: crate::ItemInstanceId,
    rng: &mut ChaCha8Rng,
) -> Result<(Vec<GameEvent>, GameState), String> {
    let mut projected = state.clone();
    let resolution = crate::consumable::consume(
        &mut projected,
        runtime_rules.ruleset,
        runtime_rules.inventory,
        instance,
        rng,
    )?;
    let events = vec![GameEvent::Item(Box::new(crate::ItemEvent::ItemUsed(
        Box::new(resolution),
    )))];
    let events = append_combat_response(events, &projected, runtime_rules.ruleset, rng, true)?;
    Ok((events, projected))
}

fn replay_item_use(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    runtime_rules: &RuntimeRules<'_>,
    instance: crate::ItemInstanceId,
) -> Option<usize> {
    let mut rng = rng_from_state(state);
    let (expected, mut projected) = plan_item_use(state, runtime_rules, instance, &mut rng).ok()?;
    let end = index.checked_add(expected.len())?;
    if events.get(index..end) != Some(expected.as_slice()) {
        return None;
    }
    apply_events_with_magic_rules_and_shop_locations(
        &mut projected,
        &expected[1..],
        runtime_rules.inventory,
        runtime_rules.loot,
        runtime_rules.ruleset,
        runtime_rules.magic,
        runtime_rules.shop_locations,
        runtime_rules.quests,
    );
    *state = projected;
    Some(expected.len())
}

fn replay_targeted_spell_cast(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    runtime_rules: &RuntimeRules<'_>,
) -> Option<usize> {
    let Some(GameEvent::TargetedSpellCast(cast)) = events.get(index) else {
        return None;
    };
    let resolution = cast.magic_events.iter().find_map(|event| match event {
        crate::MagicEvent::SpellCastResolved { resolution } => Some(resolution),
        _ => None,
    })?;
    if resolution.fierce_spell_level_increase > 0 || cast.condition_to_remove.is_some() {
        let command = GameCommand::CastSpellAtTargetWithAdjustments {
            spell: resolution.spell.clone(),
            slot_level: resolution.slot_level,
            free_cast_resource: resolution.free_cast_resource.clone(),
            character_level: resolution.character_level,
            target: cast.target,
            metamagic_options: resolution.metamagic_options.clone(),
            fierce_spell_level_increase: resolution.fierce_spell_level_increase,
            condition_to_remove: cast.condition_to_remove.clone(),
        };
        return replay_targeted_spell_command(state, events, index, runtime_rules, &command);
    }
    let command = match (
        resolution.free_cast_resource.as_ref(),
        resolution.metamagic_options.is_empty(),
    ) {
        (None, true) => GameCommand::CastSpellAtTarget {
            spell: resolution.spell.clone(),
            slot_level: resolution.slot_level,
            character_level: resolution.character_level,
            target: cast.target,
        },
        (None, false) => GameCommand::CastSpellAtTargetWithMetamagic {
            spell: resolution.spell.clone(),
            slot_level: resolution.slot_level,
            character_level: resolution.character_level,
            target: cast.target,
            metamagic_options: resolution.metamagic_options.clone(),
        },
        (Some(resource), true) => GameCommand::CastFreeSpellAtTarget {
            spell: resolution.spell.clone(),
            resource: resource.clone(),
            cast_level: resolution.slot_level.unwrap_or_default(),
            character_level: resolution.character_level,
            target: cast.target,
        },
        (Some(resource), false) => GameCommand::CastFreeSpellAtTargetWithMetamagic {
            spell: resolution.spell.clone(),
            resource: resource.clone(),
            cast_level: resolution.slot_level.unwrap_or_default(),
            character_level: resolution.character_level,
            target: cast.target,
            metamagic_options: resolution.metamagic_options.clone(),
        },
    };
    replay_targeted_spell_command(state, events, index, runtime_rules, &command)
}

fn replay_targeted_spell_command(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    runtime_rules: &RuntimeRules<'_>,
    command: &GameCommand,
) -> Option<usize> {
    let mut replay_rng = rng_from_state(state);
    let expected = handle_command_with_rng(state, command, runtime_rules, &mut replay_rng);
    let end = index.checked_add(expected.len())?;
    if expected.is_empty() || events.get(index..end) != Some(expected.as_slice()) {
        return None;
    }
    apply_events_with_magic_rules_and_shop_locations(
        state,
        &expected,
        runtime_rules.inventory,
        runtime_rules.loot,
        runtime_rules.ruleset,
        runtime_rules.magic,
        runtime_rules.shop_locations,
        runtime_rules.quests,
    );
    Some(expected.len())
}

fn validate_free_spell_cast_resource(
    character: &crate::CharacterAggregate,
    ruleset_catalog: &RulesetCatalog,
    spell: &crate::ContentId,
    resource: &crate::ContentId,
    cast_level: u8,
) -> Result<(), String> {
    let Some((expected_resource, expected_level)) =
        ruleset_catalog.available_free_spell_cast(character, spell)
    else {
        return Err("the spell has no available feature-granted free cast".to_owned());
    };
    if expected_resource != *resource || expected_level != cast_level {
        return Err("the free cast does not match the selected spell feature".to_owned());
    }
    Ok(())
}

fn validate_magic_command_free_cast(
    character: &crate::CharacterAggregate,
    ruleset_catalog: &RulesetCatalog,
    command: &MagicCommand,
) -> Result<(), String> {
    let (spell, resource, cast_level) = match command {
        MagicCommand::CastFreeSpell {
            spell,
            resource,
            cast_level,
            ..
        }
        | MagicCommand::CastFreeSpellWithMetamagic {
            spell,
            resource,
            cast_level,
            ..
        } => (spell, resource, Some(*cast_level)),
        MagicCommand::CastSpellWithAdjustments {
            spell,
            slot_level,
            free_cast_resource: Some(resource),
            ..
        } => (spell, resource, *slot_level),
        _ => return Ok(()),
    };
    let cast_level = cast_level
        .ok_or_else(|| "a feature-granted free cast requires a spell level".to_owned())?;
    validate_free_spell_cast_resource(character, ruleset_catalog, spell, resource, cast_level)
}

fn validate_free_spell_cast_resource_for_resolution(
    character: &crate::CharacterAggregate,
    ruleset_catalog: &RulesetCatalog,
    resolution: &SpellCastResolution,
) -> Result<(), String> {
    let Some(resource) = &resolution.free_cast_resource else {
        return Ok(());
    };
    let cast_level = resolution
        .slot_level
        .ok_or_else(|| "the free cast is missing its spell level".to_owned())?;
    validate_free_spell_cast_resource(
        character,
        ruleset_catalog,
        &resolution.spell,
        resource,
        cast_level,
    )
}

fn consume_free_spell_cast(
    character: &mut crate::CharacterAggregate,
    resolution: &SpellCastResolution,
) -> Result<(), String> {
    let Some(resource_id) = &resolution.free_cast_resource else {
        return Ok(());
    };
    let Some(resource) = character.resources.get_mut(resource_id) else {
        return Err("the free-cast resource is missing from the character".to_owned());
    };
    if resource.current <= 0 || resource.maximum <= 0 {
        return Err("the free-cast resource has no uses remaining".to_owned());
    }
    resource.current -= 1;
    Ok(())
}

fn validate_metamagic_resources(
    character: &crate::CharacterAggregate,
    ruleset_catalog: &RulesetCatalog,
    resolution: &SpellCastResolution,
) -> Result<(), String> {
    if resolution.sorcery_points_spent == 0 {
        return if resolution.sorcery_point_resource.is_none() {
            Ok(())
        } else {
            Err("a zero-cost cast cannot name a Sorcery Point resource".to_owned())
        };
    }
    let resource_id = resolution
        .sorcery_point_resource
        .as_ref()
        .ok_or_else(|| "cast is missing its Sorcery Point resource".to_owned())?;
    if !ruleset_catalog
        .resources
        .iter()
        .any(|resource| &resource.id == resource_id)
    {
        return Err(format!(
            "Sorcery Point resource `{resource_id}` is not defined by the ruleset"
        ));
    }
    let resource = character
        .resources
        .get(resource_id)
        .ok_or_else(|| format!("Sorcery Point resource `{resource_id}` is unavailable"))?;
    if resource.current < i32::from(resolution.sorcery_points_spent)
        || resource.current < 0
        || resource.maximum < resource.current
    {
        return Err("not enough Sorcery Points are available for this cast".to_owned());
    }
    Ok(())
}

fn consume_metamagic_resources(
    character: &mut crate::CharacterAggregate,
    resolution: &SpellCastResolution,
) -> Result<(), String> {
    if resolution.sorcery_points_spent == 0 {
        return Ok(());
    }
    let resource_id = resolution
        .sorcery_point_resource
        .as_ref()
        .ok_or_else(|| "cast is missing its Sorcery Point resource".to_owned())?;
    let resource = character
        .resources
        .get_mut(resource_id)
        .ok_or_else(|| format!("Sorcery Point resource `{resource_id}` is unavailable"))?;
    let spent = i32::from(resolution.sorcery_points_spent);
    if resource.current < spent || resource.current < 0 || resource.maximum < resource.current {
        return Err("not enough Sorcery Points are available for this cast".to_owned());
    }
    resource.current -= spent;
    Ok(())
}

pub(crate) fn rng_from_state(state: &GameState) -> ChaCha8Rng {
    let mut rng = ChaCha8Rng::seed_from_u64(state.rng_seed);
    for _ in 0..state.rng_counter {
        let _ = rng.next_u32();
    }
    rng
}

/// Applies events and rechecks magic events against the active ruleset and profile.
///
/// This is the replay counterpart to [`GameEngine::new_with_magic_rules`].
pub fn apply_events_with_magic_rules(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
) {
    apply_events_with_crafting_and_shop_locations(
        state,
        events,
        inventory_rules,
        loot_rules,
        ruleset_catalog,
        magic_rules,
        &CraftingRules::default(),
        None,
        &QuestRules::default(),
    );
}

#[expect(
    clippy::too_many_lines,
    reason = "the event applier keeps the complete state transition table auditable"
)]
#[expect(
    clippy::too_many_arguments,
    reason = "event replay needs every active rules catalog to recheck its transitions"
)]
fn apply_events_with_magic_rules_and_shop_locations(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    shop_locations: Option<&BTreeMap<crate::ContentId, crate::ContentId>>,
    quest_rules: &QuestRules,
) {
    // Events must be applied in the order they were generated.
    for event in events {
        match event {
            // Update the selected choice.
            GameEvent::ChoiceSelectionChanged { current, .. } => {
                state.selected_choice = *current;
            }

            // Advance the game's turn counter.
            GameEvent::TurnAdvanced { turn } => {
                state.turn = *turn;
            }

            GameEvent::CharacterInstalled { character } => {
                state.player_character = Some((**character).clone());
            }

            GameEvent::CharacterAggregateInstalled { character } => {
                state.character = Some((**character).clone());
            }

            GameEvent::CharacterLeveledUp { .. } => {
                crate::level_up::apply_level_up_event(state, event, ruleset_catalog);
            }

            GameEvent::WorldInstalled { world } => {
                state.world = Some((**world).clone());
            }

            GameEvent::FlagChanged { key, value } => {
                state.flags.insert(key.clone(), *value);
            }

            GameEvent::RecipeLearned { recipe } => {
                state.known_recipes.insert(recipe.clone());
            }

            GameEvent::ExperienceAwarded(award) => {
                let Some(previous) = state.total_experience() else {
                    continue;
                };
                if ruleset_catalog
                    .experience
                    .plan_award(&award.reward, previous)
                    .as_ref()
                    .ok()
                    == Some(award)
                    && state.claimed_experience_awards.insert(award.reward.clone())
                {
                    if let Some(character) = state.character.as_mut() {
                        character.experience = award.current;
                    }
                    if let Some(character) = state.player_character.as_mut() {
                        character.experience = award.current;
                    }
                }
            }

            GameEvent::AbilityCheckRolled {
                ability,
                dc,
                roll,
                modifier,
                total,
                success,
                dice,
            } => {
                state.last_check = Some(crate::CheckResult {
                    ability: *ability,
                    dc: *dc,
                    dice: dice.as_deref().cloned(),
                    roll: *roll,
                    modifier: *modifier,
                    total: *total,
                    success: *success,
                });
            }

            GameEvent::DiceRolled { roll } => {
                state.rng_counter = state
                    .rng_counter
                    .saturating_add(u64::try_from(roll.dice.len()).unwrap_or(u64::MAX));
            }

            GameEvent::SceneEntered { to, .. } => {
                state.active_scene = to.clone();
                state.selected_choice = 0;
                state.scene_history.push(to.clone());
                state.scene_conditions.clear();
                // A scene transition ends the prior encounter before a choice
                // can optionally install a new one in the same event batch.
                state.combat = None;
            }

            // These events do not currently modify state. Future implementations
            // could increment statistics or write additional diagnostics here.
            GameEvent::CombatStarted { combat } => state.combat = Some((**combat).clone()),
            GameEvent::CombatDamageApplied {
                target,
                remaining_hp,
                ..
            } => match target {
                CombatTarget::Player => {
                    set_player_hit_points(state, *remaining_hp);
                }
                CombatTarget::Enemy => {
                    if let Some(combat) = state.combat.as_mut() {
                        combat.enemy_hp = *remaining_hp;
                    }
                }
            },
            GameEvent::CombatItemConsumed => {
                if let Some(combat) = state.combat.as_mut() {
                    combat.item_available = false;
                }
            }
            GameEvent::CombatSpellSlotSpent { level } => {
                if let Some(character) = state.player_character.as_mut()
                    && let Some(slot) = character
                        .spellcasting
                        .slots
                        .get_mut(usize::from(level.saturating_sub(1)))
                {
                    slot.remaining = slot.remaining.saturating_sub(1);
                }
            }
            GameEvent::CombatPlayerHealed { hp } => {
                set_player_hit_points(state, *hp);
            }
            GameEvent::Rested {
                hp,
                resources,
                spell_slots,
                temporary_spell_slots,
            } => {
                set_player_hit_points(state, *hp);
                if !spell_slots.is_empty()
                    && let Some(character) = state.player_character.as_mut()
                {
                    for (index, slot) in character.spellcasting.slots.iter_mut().enumerate() {
                        if spell_slots.contains_key(&u8::try_from(index + 1).unwrap_or(u8::MAX)) {
                            slot.remaining = slot.maximum;
                        }
                    }
                }
                if let Some(character) = state.character.as_mut() {
                    character.resources.extend(resources.clone());
                    if !spell_slots.is_empty() {
                        character.spellcasting.slots.clone_from(spell_slots);
                    }
                    character
                        .spellcasting
                        .temporary_slots
                        .clone_from(temporary_spell_slots);
                }
            }
            GameEvent::ShortRested { resources } => {
                if let Some(character) = state.character.as_mut() {
                    character.resources.extend(resources.clone());
                }
            }
            GameEvent::CombatConditionSaveResolved {
                target,
                condition,
                roll,
                dc,
                success,
            } => {
                let save = state.combat.as_ref().and_then(|combat| {
                    combat
                        .conditions
                        .iter()
                        .find(|active| active.target == *target && active.condition == *condition)
                        .and_then(|active| {
                            (active.save_dc == Some(*dc))
                                .then(|| active.ends_on_save.clone())
                                .flatten()
                        })
                });
                let Some(ability) = save else {
                    continue;
                };
                let Ok((modifier, auto_failed)) =
                    target_saving_throw_state(state, ruleset_catalog, *target, &ability)
                else {
                    continue;
                };
                if validate_attack_roll(roll, modifier, crate::RollMode::Normal).is_err()
                    || ((!auto_failed && roll.total >= i16::from(*dc)) != *success)
                {
                    continue;
                }
                if *success && let Some(combat) = state.combat.as_mut() {
                    combat.conditions.retain(|active| {
                        active.target != *target || active.condition != *condition
                    });
                }
            }
            GameEvent::CombatRoundAdvanced { round } => {
                if let Some(combat) = state.combat.as_mut() {
                    let elapsed = round.saturating_sub(combat.round);
                    let elapsed = u16::try_from(elapsed).unwrap_or(u16::MAX);
                    for condition in &mut combat.conditions {
                        condition.rounds_remaining =
                            condition.rounds_remaining.saturating_sub(elapsed);
                    }
                    combat
                        .conditions
                        .retain(|condition| condition.rounds_remaining > 0);
                    combat.round = *round;
                    combat.bonus_action_used = false;
                    combat.bonus_spell_limits_action = false;
                }
            }
            GameEvent::CombatEnded { outcome, .. } => {
                if let Some(combat) = state.combat.as_mut() {
                    combat.outcome = Some(*outcome);
                }
            }
            GameEvent::RandomValuesConsumed { count } => {
                state.rng_counter = state.rng_counter.saturating_add(*count);
            }
            GameEvent::ClockAdvanced { minutes } => {
                if let Some(world) = state.world.as_mut() {
                    world.clock.total_minutes = world
                        .clock
                        .total_minutes
                        .saturating_add(u64::from(*minutes));
                }
            }
            GameEvent::JourneyStarted { journey } => {
                if let Some(world) = state.world.as_mut() {
                    world.journey = Some((**journey).clone());
                    world.last_travel_event = None;
                }
            }
            GameEvent::JourneyAdvanced { progress, .. } => {
                if let Some(world) = state.world.as_mut()
                    && let Some(journey) = world.journey.as_mut()
                {
                    journey.progress = *progress;
                }
            }
            GameEvent::TravelEventTriggered { segment, event } => {
                if let Some(world) = state.world.as_mut() {
                    world.last_travel_event = Some(event.clone());
                    if let Some(journey) = world.journey.as_mut() {
                        journey.triggered_events.insert(*segment);
                    }
                }
            }
            GameEvent::ScheduleHookTriggered { hook } => {
                if let Some(world) = state.world.as_mut() {
                    world.triggered_schedules.insert(hook.id.clone());
                }
            }
            GameEvent::TravelCompleted { location, can_rest } => {
                if let Some(world) = state.world.as_mut() {
                    world.current_location = location.clone();
                    world.can_rest = *can_rest;
                    world.journey = None;
                }
            }
            GameEvent::Item(item_event) => match item_event.as_ref() {
                crate::ItemEvent::ItemPurchased { quote, .. } => {
                    if shop_location_rejection(state, quote.shop(), shop_locations).is_none() {
                        crate::commerce::apply_purchase_event(state, inventory_rules, item_event);
                    }
                }
                crate::ItemEvent::ItemSold { quote, .. } => {
                    if shop_location_rejection(state, quote.shop(), shop_locations).is_none() {
                        crate::commerce::apply_sale_event(state, inventory_rules, item_event);
                    }
                }
                crate::ItemEvent::LootClaimed { .. } => {
                    crate::loot::apply_loot_claim_event(
                        state,
                        inventory_rules,
                        loot_rules,
                        item_event,
                    );
                }
                _ => crate::apply_item_events_with_character(
                    &mut state.inventory,
                    &mut state.equipment,
                    inventory_rules,
                    state.character.as_ref(),
                    std::slice::from_ref(item_event.as_ref()),
                ),
            },
            GameEvent::Magic(magic_events) => {
                let active_rules = magic_rules_for_state(magic_rules, ruleset_catalog, state);
                if let (Some(character), Ok(active_rules)) =
                    (state.character.as_ref(), active_rules)
                {
                    let mut spellcasting = character.spellcasting.clone();
                    if active_rules
                        .apply_events(&mut spellcasting, magic_events, &ruleset_catalog.spells)
                        .is_err()
                    {
                        continue;
                    }

                    let flag_updates = magic_events
                        .iter()
                        .find_map(|event| match event {
                            crate::MagicEvent::SpellCastResolved { resolution } => Some(resolution),
                            _ => None,
                        })
                        .map_or_else(
                            || Ok(Vec::new()),
                            |resolution| {
                                if state.combat.is_some() {
                                    Err(crate::MagicError::CombatEncounterActive)
                                } else {
                                    scene_flag_spell_updates(&state.flags, resolution)
                                }
                            },
                        );

                    let Ok(flag_updates) = flag_updates else {
                        continue;
                    };
                    let Some(resolution) = magic_events.iter().find_map(|event| match event {
                        crate::MagicEvent::SpellCastResolved { resolution } => Some(resolution),
                        _ => None,
                    }) else {
                        if let Some(character) = state.character.as_mut() {
                            character.spellcasting = spellcasting;
                        }
                        for (key, value) in flag_updates {
                            state.flags.insert(key, value);
                        }
                        continue;
                    };
                    let mut updated_character = character.clone();
                    updated_character.spellcasting = spellcasting;
                    if validate_free_spell_cast_resource_for_resolution(
                        character,
                        ruleset_catalog,
                        resolution,
                    )
                    .is_err()
                        || consume_free_spell_cast(&mut updated_character, resolution).is_err()
                        || validate_metamagic_resources(character, ruleset_catalog, resolution)
                            .is_err()
                        || consume_metamagic_resources(&mut updated_character, resolution).is_err()
                    {
                        continue;
                    }
                    state.character = Some(updated_character);
                    for (key, value) in flag_updates {
                        state.flags.insert(key, value);
                    }
                }
            }
            GameEvent::FlexibleCastingResolved { resolution } => {
                let Ok(expected) =
                    resolve_flexible_casting(state, ruleset_catalog, resolution.action)
                else {
                    continue;
                };
                if expected != **resolution {
                    continue;
                }
                let Some(character) = state.character.as_mut() else {
                    continue;
                };
                character.resources.insert(
                    resolution.sorcery_point_resource.clone(),
                    resolution.current_sorcery_points,
                );
                character
                    .spellcasting
                    .slots
                    .clone_from(&resolution.current_spell_slots);
                character
                    .spellcasting
                    .temporary_slots
                    .clone_from(&resolution.current_temporary_slots);
                if let Some(combat) = state.combat.as_mut() {
                    combat.bonus_action_used = true;
                }
            }
            GameEvent::TargetedSpellCast(cast) => {
                let Some(character) = state.character.as_ref() else {
                    continue;
                };
                let Ok(active_rules) = magic_rules_for_state(magic_rules, ruleset_catalog, state)
                else {
                    continue;
                };
                let mut spellcasting = character.spellcasting.clone();
                if active_rules
                    .apply_events(
                        &mut spellcasting,
                        &cast.magic_events,
                        &ruleset_catalog.spells,
                    )
                    .is_err()
                {
                    continue;
                }
                let Some(resolution) = cast.magic_events.iter().find_map(|event| match event {
                    crate::MagicEvent::SpellCastResolved { resolution } => Some(resolution),
                    _ => None,
                }) else {
                    continue;
                };
                let Ok(casting_time) = targeted_spell_casting_time(
                    state,
                    ruleset_catalog,
                    &resolution.spell,
                    cast.target,
                    resolution.effective_spell_level(),
                ) else {
                    continue;
                };
                if validate_free_spell_cast_resource_for_resolution(
                    character,
                    ruleset_catalog,
                    resolution,
                )
                .is_err()
                    || validate_metamagic_resources(character, ruleset_catalog, resolution).is_err()
                {
                    continue;
                }
                if resolution.effects.len() != cast.applications.len() {
                    continue;
                }
                let mut projected = state.clone();
                let Some(projected_character) = projected.character.as_mut() else {
                    continue;
                };
                projected_character.spellcasting = spellcasting;
                let mut valid = consume_free_spell_cast(projected_character, resolution).is_ok()
                    && consume_metamagic_resources(projected_character, resolution).is_ok();
                for (effect, application) in resolution.effects.iter().zip(&cast.applications) {
                    if apply_spell_effect_application(
                        &mut projected,
                        ruleset_catalog,
                        cast.target,
                        effect,
                        application,
                        false,
                    )
                    .is_err()
                    {
                        valid = false;
                        break;
                    }
                }
                if valid {
                    if let crate::SpellCastingTime::BonusAction {
                        action_cantrip_only,
                    } = casting_time
                        && let Some(combat) = projected.combat.as_mut()
                    {
                        combat.bonus_action_used = true;
                        combat.bonus_spell_limits_action = action_cantrip_only;
                    }
                    *state = projected;
                }
            }
            GameEvent::QuestSchool(quest_event) => {
                let _ = apply_quest_school_event(state, quest_event, ruleset_catalog, quest_rules);
            }
            GameEvent::Crafting(_)
            | GameEvent::CombatActionDeclared { .. }
            | GameEvent::CombatAttackResolved { .. }
            | GameEvent::CombatEscapeResolved { .. }
            | GameEvent::SceneChoiceResolved { .. }
            | GameEvent::CommandRejected { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        Ability, AbilityCheckDefinition, AbilityDefinition, AbilityScores, AtomicEffect,
        BonusSpellGrant, BonusSpellSourceKind, CastingStyle, CharacterAggregate,
        CharacterChoiceKind, CharacterOptionDefinition, CharacterResource, ClassLevel,
        ClassMagicProfile, ClassMagicProgression, ClassMagicValue, CombatAction, CombatActor,
        CombatCondition, CombatOutcome, CombatState, CombatTarget, ContentId,
        CraftedItemDefinition, CraftingCheckDefinition, CraftingEvent, CraftingRules,
        CreationCategoryDefinition, DiceGroup, DiceRollRequest, DuelSetup, EquipmentSlot,
        FeatureDefinition, FlexibleCastingAction, FlexibleCastingProfile,
        FlexibleCastingSlotSource, GameCommand, GameEngine, GameEvent, GameState,
        IngredientRequirement, Inventory, InventoryItemRules, InventoryRules, ItemCommand,
        ItemDefinition, ItemEvent, ItemInstanceId, ItemKind, ItemQuality, LevelUpChoiceGrant,
        LevelUpSelection, LevelUpSpellReplacement, LootContainer, LootEntry, LootReward, LootRules,
        LootTable, MagicCommand, MagicEvent, MagicRules, Money, PlayerCharacter, RecipeDefinition,
        ResourceDefinition, RollMode, RuleFormula, RulePredicate, RulesetCatalog,
        SceneChoiceSelection, SceneEffect, ScheduleHookSetup, SpellDefinition, SpellEffect,
        SpellEffectApplication, SpellGrant, SpellPreparation, SpellSlotProgression, SpellSlotState,
        SpellcastingState, TravelEventSetup, WorldState, apply_events_with_magic_rules,
    };

    fn engine() -> Result<GameEngine, crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        Ok(GameEngine::new(GameState::new(scene), 42))
    }

    #[test]
    fn quest_commands_replay_authored_rewards_and_reject_forged_transitions()
    -> Result<(), crate::IdError> {
        let scene = ContentId::new("test.scene.quest-start")?;
        let quest_id = ContentId::new("test.quest.first-lesson")?;
        let definition = crate::QuestDefinition {
            id: quest_id.clone(),
            category: crate::QuestCategory::Class,
            title: "Attend the first lesson".to_owned(),
            summary: "Meet the instructor and stay for class.".to_owned(),
            arc: ContentId::new("test.arc.school-year")?,
            start_when: Vec::new(),
            objectives: vec![crate::ObjectiveDefinition {
                id: "attend-lesson".to_owned(),
                text: "Attend the first lesson.".to_owned(),
                optional: false,
                activate_when: Vec::new(),
                complete_when: vec![crate::QuestCondition::SceneVisited {
                    scene: scene.clone(),
                }],
                fail_when: Vec::new(),
            }],
            fail_when: Vec::new(),
            rewards: vec![SceneEffect::SetFlag {
                key: "first_lesson_complete".to_owned(),
                value: 1,
            }],
        };
        let quest_rules =
            crate::QuestRules::new([definition]).expect("quest definition should validate");
        let initial = GameState::new(scene);
        let shop_locations = std::collections::BTreeMap::new();
        let mut engine = GameEngine::new(initial.clone(), 42)
            .with_quest_rules(quest_rules.clone())
            .with_shop_locations(shop_locations.clone());
        let events = engine.dispatch(GameCommand::QuestSchool(Box::new(
            crate::QuestSchoolCommand::StartQuest {
                quest: quest_id.clone(),
            },
        )));

        assert!(matches!(events.as_slice(), [GameEvent::QuestSchool(_)]));
        let progress = engine
            .state()
            .quests
            .get(&quest_id)
            .expect("quest progress should be saved");
        assert_eq!(progress.state, crate::QuestState::Completed);
        assert_eq!(engine.state().flags.get("first_lesson_complete"), Some(&1));

        let mut replayed = initial.clone();
        crate::apply_events_with_crafting_quest_rules_and_shop_locations(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &RulesetCatalog::default(),
            &MagicRules::default(),
            &CraftingRules::default(),
            &quest_rules,
            &shop_locations,
        );
        assert_eq!(replayed.quests, engine.state().quests);
        assert_eq!(replayed.flags, engine.state().flags);

        let mut forged = events;
        let GameEvent::QuestSchool(event) = &mut forged[0] else {
            panic!("quest dispatch should return a quest event");
        };
        let crate::QuestSchoolEvent::ProgressChanged { transitions, .. } = event.as_mut();
        let reward = transitions
            .iter_mut()
            .find_map(|transition| match transition {
                crate::QuestEvent::QuestRewardApplied { effect, .. } => Some(effect),
                _ => None,
            });
        let Some(reward) = reward else {
            panic!("completion should emit its authored reward");
        };
        *reward = SceneEffect::SetFlag {
            key: "forged_reward".to_owned(),
            value: 1,
        };

        let mut unchanged = initial;
        let before_forgery = unchanged.clone();
        crate::apply_events_with_crafting_and_quest_rules(
            &mut unchanged,
            &forged,
            &InventoryRules::default(),
            &LootRules::default(),
            &RulesetCatalog::default(),
            &MagicRules::default(),
            &CraftingRules::default(),
            &quest_rules,
        );
        assert_eq!(unchanged, before_forgery);
        Ok(())
    }

    #[test]
    fn quest_start_rejection_preserves_progress_and_random_state() -> Result<(), crate::IdError> {
        let scene = ContentId::new("test.scene.locked-quest")?;
        let quest_id = ContentId::new("test.quest.locked-lesson")?;
        let definition = crate::QuestDefinition {
            id: quest_id.clone(),
            category: crate::QuestCategory::Class,
            title: "Enter the lesson".to_owned(),
            summary: "Wait for permission to enter.".to_owned(),
            arc: ContentId::new("test.arc.school-year")?,
            start_when: vec![crate::QuestCondition::FlagEquals {
                key: "entry_permitted".to_owned(),
                value: 1,
            }],
            objectives: vec![crate::ObjectiveDefinition {
                id: "enter-room".to_owned(),
                text: "Enter the classroom.".to_owned(),
                optional: false,
                activate_when: Vec::new(),
                complete_when: vec![crate::QuestCondition::SceneVisited {
                    scene: scene.clone(),
                }],
                fail_when: Vec::new(),
            }],
            fail_when: Vec::new(),
            rewards: Vec::new(),
        };
        let quest_rules =
            crate::QuestRules::new([definition]).expect("quest definition should validate");
        let initial = GameState::new(scene);
        let mut engine = GameEngine::new(initial.clone(), 42).with_quest_rules(quest_rules);
        let events = engine.dispatch(GameCommand::QuestSchool(Box::new(
            crate::QuestSchoolCommand::StartQuest { quest: quest_id },
        )));

        assert!(matches!(
            events.as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert!(engine.state().quests.is_empty());
        assert_eq!(engine.state().flags, initial.flags);
        assert_eq!(engine.state().rng_counter, initial.rng_counter);
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the fixture assembles the complete character, progression, and resource data needed by conversion tests"
    )]
    fn flexible_casting_fixture() -> Result<(GameState, RulesetCatalog), crate::IdError> {
        let scene = ContentId::new("test.scene.flexible-casting")?;
        let class_id = ContentId::new("ww.casting.willpower")?;
        let spell_id = ContentId::new("test.spell.protego")?;
        let resource_id = ContentId::new("ww.resource.sorcery-points")?;
        let progression = |class_level, sorcery_points, slot_maxima| ClassMagicProgression {
            class_level,
            proficiency_bonus: 2,
            cantrips_known: 1,
            spells_known: 1,
            slot_maxima,
            sorcery_points,
            metamagic_options: 0,
            spell_replacements_on_level_up: 0,
            feature_choices: Vec::new(),
        };
        let profile = ClassMagicProfile {
            class_id: class_id.clone(),
            maximum_spell_level: 9,
            preparation: SpellPreparation::KnownSpells,
            allow_cantrip_replacements: false,
            metamagic_category: None,
            flexible_casting: Some(FlexibleCastingProfile {
                minimum_class_level: 2,
                create_slot_costs: std::collections::BTreeMap::from([
                    (1, 2),
                    (2, 3),
                    (3, 5),
                    (4, 6),
                    (5, 7),
                ]),
            }),
            fierce_spell: None,
            spell_grants: Vec::new(),
            class_progression: vec![
                progression(1, 0, [2, 0, 0, 0, 0, 0, 0, 0, 0]),
                progression(2, 2, [3, 0, 0, 0, 0, 0, 0, 0, 0]),
                progression(3, 3, [4, 2, 0, 0, 0, 0, 0, 0, 0]),
            ],
            slot_progression: Vec::new(),
        };
        let ruleset = RulesetCatalog {
            spells: vec![SpellDefinition {
                id: spell_id.clone(),
                title: "Protego".to_owned(),
                level: 1,
                school: "Charms".to_owned(),
                description: "A test spell.".to_owned(),
                effects: Vec::new(),
                casting: crate::SpellCasting::default(),
                cantrip_scaling: Vec::new(),
                upcast: Vec::new(),
            }],
            resources: vec![ResourceDefinition {
                id: resource_id.clone(),
                title: "Sorcery Points".to_owned(),
                maximum: RuleFormula::ClassMagicProgression(
                    class_id.clone(),
                    ClassMagicValue::SorceryPoints,
                ),
                recovery: Some("long-rest".to_owned()),
                short_rest_recovery: None,
            }],
            magic_profiles: vec![profile],
            ..RulesetCatalog::default()
        };
        let mut character = CharacterAggregate::new(
            ContentId::new("storyforge.wands-wizards")?,
            "test-ruleset-fingerprint".to_owned(),
        );
        character.classes.push(ClassLevel {
            class_id,
            level: 3,
            hit_die: 10,
        });
        character.resources.insert(
            resource_id,
            CharacterResource {
                current: 3,
                maximum: 3,
            },
        );
        character.spellcasting.known_spells.push(spell_id);
        character.spellcasting.slots = std::collections::BTreeMap::from([
            (
                1,
                CharacterResource {
                    current: 4,
                    maximum: 4,
                },
            ),
            (
                2,
                CharacterResource {
                    current: 2,
                    maximum: 2,
                },
            ),
        ]);
        let mut state = GameState::new(scene);
        state.character = Some(character);
        state.world = Some(WorldState::new(
            ContentId::new("test.location.academy")?,
            true,
            Vec::new(),
        ));
        Ok((state, ruleset))
    }

    #[test]
    fn flexible_casting_temporary_slot_is_cast_and_replay_checked() -> Result<(), crate::IdError> {
        let (state, ruleset) = flexible_casting_fixture()?;
        let before = state.clone();
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset.clone(),
            LootRules::default(),
            MagicRules::default(),
        );
        let events = engine.dispatch(GameCommand::FlexibleCasting {
            action: FlexibleCastingAction::CreateSlot { slot_level: 1 },
        });
        assert!(matches!(
            events.as_slice(),
            [GameEvent::FlexibleCastingResolved { .. }]
        ));
        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(
            character.resources[&ContentId::new("ww.resource.sorcery-points")?].current,
            1
        );
        assert_eq!(character.spellcasting.temporary_slots, [(1, 1)].into());

        let mut forged = events.clone();
        let [GameEvent::FlexibleCastingResolved { resolution }] = forged.as_mut_slice() else {
            unreachable!();
        };
        resolution.current_sorcery_points.current = 99;
        let mut replayed = before.clone();
        apply_events_with_magic_rules(
            &mut replayed,
            &forged,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &MagicRules::default(),
        );
        assert_eq!(replayed.character, before.character);

        let mut replayed = before;
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &MagicRules::default(),
        );
        assert_eq!(replayed.character, engine.state().character);

        let cast_events = engine.dispatch(GameCommand::Magic(Box::new(MagicCommand::CastSpell {
            spell: ContentId::new("test.spell.protego")?,
            slot_level: Some(1),
            character_level: 3,
        })));
        assert!(matches!(
            cast_events.as_slice(),
            [GameEvent::Magic(events)]
                if matches!(events.as_slice(), [
                    MagicEvent::TemporarySpellSlotSpent { level: 1, previous: 1, current: 0 },
                    MagicEvent::SpellCastResolved { .. },
                ])
        ));
        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(character.spellcasting.slots[&1].current, 4);
        assert!(character.spellcasting.temporary_slots.is_empty());
        Ok(())
    }

    #[test]
    fn flexible_casting_converts_slots_and_enforces_sorcery_point_cap() -> Result<(), crate::IdError>
    {
        let (mut state, ruleset) = flexible_casting_fixture()?;
        state.character.as_mut().unwrap().resources.insert(
            ContentId::new("ww.resource.sorcery-points")?,
            CharacterResource {
                current: 0,
                maximum: 3,
            },
        );
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset,
            LootRules::default(),
            MagicRules::default(),
        );
        let events = engine.dispatch(GameCommand::FlexibleCasting {
            action: FlexibleCastingAction::ConvertSlot { slot_level: 1 },
        });
        assert!(matches!(
            events.as_slice(),
            [GameEvent::FlexibleCastingResolved { resolution }]
                if resolution.converted_slot_source == Some(FlexibleCastingSlotSource::Permanent)
                    && resolution.current_sorcery_points.current == 1
        ));
        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(character.spellcasting.slots[&1].current, 3);

        let (state, ruleset) = flexible_casting_fixture()?;
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset,
            LootRules::default(),
            MagicRules::default(),
        );
        let rejected = engine.dispatch(GameCommand::FlexibleCasting {
            action: FlexibleCastingAction::ConvertSlot { slot_level: 1 },
        });
        assert!(matches!(
            rejected.as_slice(),
            [GameEvent::CommandRejected { reason }]
                if reason.contains("exceed the Sorcery Point maximum")
        ));
        assert_eq!(
            engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&1]
                .current,
            4
        );
        Ok(())
    }

    #[test]
    fn long_rest_expires_temporary_slots_and_restores_the_point_pool() -> Result<(), crate::IdError>
    {
        let (state, ruleset) = flexible_casting_fixture()?;
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset,
            LootRules::default(),
            MagicRules::default(),
        );
        let _ = engine.dispatch(GameCommand::FlexibleCasting {
            action: FlexibleCastingAction::CreateSlot { slot_level: 1 },
        });
        assert_eq!(
            engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .temporary_slots,
            [(1, 1)].into()
        );

        let rested = engine.dispatch(GameCommand::Rest);
        assert!(matches!(
            rested.iter().find(|event| matches!(event, GameEvent::Rested { .. })),
            Some(GameEvent::Rested { temporary_spell_slots, .. }) if temporary_spell_slots.is_empty()
        ));
        let character = engine.state().character.as_ref().unwrap();
        assert!(character.spellcasting.temporary_slots.is_empty());
        assert_eq!(
            character.resources[&ContentId::new("ww.resource.sorcery-points")?].current,
            3
        );
        assert_eq!(character.spellcasting.slots[&1].current, 4);
        Ok(())
    }

    #[test]
    fn flexible_casting_uses_one_bonus_action_per_duel_round() -> Result<(), crate::IdError> {
        let (mut state, ruleset) = flexible_casting_fixture()?;
        let mut setup = duel_setup();
        setup.escape_dc = u8::MAX;
        setup.enemy_attack_bonus = i8::MIN;
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(combat_character(10, 0));
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset,
            LootRules::default(),
            MagicRules::default(),
        );
        let first = engine.dispatch(GameCommand::FlexibleCasting {
            action: FlexibleCastingAction::CreateSlot { slot_level: 1 },
        });
        assert!(matches!(
            first.as_slice(),
            [GameEvent::FlexibleCastingResolved { .. }]
        ));
        assert!(engine.state().combat.as_ref().unwrap().bonus_action_used);
        let repeated = engine.dispatch(GameCommand::FlexibleCasting {
            action: FlexibleCastingAction::ConvertSlot { slot_level: 1 },
        });
        assert!(matches!(
            repeated.as_slice(),
            [GameEvent::CommandRejected { reason }]
                if reason.contains("bonus action has already been used")
        ));

        let _ = engine.dispatch(GameCommand::CombatAction {
            action: CombatAction::AttemptEscape,
        });
        let combat = engine.state().combat.as_ref().unwrap();
        assert_eq!(combat.round, 2);
        assert!(!combat.bonus_action_used);
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the fixture assembles a complete content-driven crafting scenario"
    )]
    fn crafting_engine(learned: bool) -> (GameEngine, InventoryRules, CraftingRules, ContentId) {
        let active_scene = ContentId::new("test.scene.workshop").expect("scene ID is valid");
        let location = ContentId::new("test.location.workshop").expect("location ID is valid");
        let recipe_id = ContentId::new("test.recipe.tonic").expect("recipe ID is valid");
        let ingredient = ContentId::new("test.item.moonmint").expect("item ID is valid");
        let tool = ContentId::new("test.item.cauldron").expect("tool ID is valid");
        let flawed = ContentId::new("test.item.tonic-flawed").expect("item ID is valid");
        let standard = ContentId::new("test.item.tonic").expect("item ID is valid");
        let exceptional = ContentId::new("test.item.tonic-exceptional").expect("item ID is valid");
        let inventory_profile = |stack_limit| InventoryItemRules {
            slot_cost: 1,
            stack_limit,
            quest_item: false,
            equipment_slot: None,
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: std::collections::BTreeSet::new(),
        };
        let mut inventory_rules = InventoryRules::new();
        inventory_rules
            .insert(ingredient.clone(), inventory_profile(Some(10)))
            .expect("ingredient profile is valid");
        for item in [&tool, &flawed, &standard, &exceptional] {
            inventory_rules
                .insert(item.clone(), inventory_profile(None))
                .expect("unique item profile is valid");
        }
        let mut inventory = Inventory::new(10);
        inventory
            .add_stack(ingredient.clone(), 2, &inventory_rules)
            .expect("ingredient stack fits");
        inventory
            .add_unique_item(
                tool.clone(),
                None,
                ItemQuality::Standard,
                None,
                &inventory_rules,
            )
            .expect("crafting tool fits");

        let mut state = GameState::new(active_scene);
        state.inventory = inventory;
        state.player_character = Some(combat_character(10, 0));
        state.world = Some(WorldState::new(
            location.clone(),
            true,
            vec![ScheduleHookSetup {
                id: ContentId::new("test.schedule.after-craft").expect("hook ID is valid"),
                at_minute: 20,
                flag_key: Some("crafting_ready".to_owned()),
                flag_value: Some(1),
                target_scene: None,
            }],
        ));
        if learned {
            state.known_recipes.insert(recipe_id.clone());
        }
        let recipe = RecipeDefinition {
            id: recipe_id.clone(),
            ingredients: vec![IngredientRequirement {
                item: ingredient,
                quantity: 1,
            }],
            flawed: vec![CraftedItemDefinition {
                definition: flawed,
                charges: None,
                quality: ItemQuality::Flawed,
                custom_name: None,
            }],
            standard: vec![CraftedItemDefinition {
                definition: standard,
                charges: None,
                quality: ItemQuality::Standard,
                custom_name: None,
            }],
            exceptional: vec![CraftedItemDefinition {
                definition: exceptional,
                charges: None,
                quality: ItemQuality::Exceptional,
                custom_name: None,
            }],
            check: Some(CraftingCheckDefinition {
                ability: Ability::Wisdom,
                skill: None,
                dc: 11,
                exceptional_margin: 5,
                mode: RollMode::Normal,
                modifier: 0,
            }),
            duration_minutes: 30,
            required_location: Some(location),
            required_tool: Some(tool),
        };
        let mut crafting_rules = CraftingRules::new();
        crafting_rules
            .add_recipe(recipe)
            .expect("test recipe is valid");
        let engine = GameEngine::new_with_crafting_rules(
            state,
            42,
            inventory_rules.clone(),
            RulesetCatalog::default(),
            LootRules::default(),
            MagicRules::default(),
            crafting_rules.clone(),
        );
        (engine, inventory_rules, crafting_rules, recipe_id)
    }

    fn loot_item_rules(item: ContentId, stack_limit: Option<u32>) -> InventoryRules {
        let mut rules = InventoryRules::new();
        rules
            .insert(
                item,
                InventoryItemRules {
                    slot_cost: 1,
                    stack_limit,
                    quest_item: false,
                    equipment_slot: None,
                    equipment_requirements: Vec::new(),
                    requires_attunement: false,
                    attunement_requirements: Vec::new(),
                    incompatible_equipment_tags: std::collections::BTreeSet::new(),
                },
            )
            .expect("loot item profile is valid");
        rules
    }

    fn one_entry_loot_rules(scene: ContentId, rewards: Vec<LootReward>) -> LootRules {
        let table_id = ContentId::new("test.loot.table").expect("table ID is valid");
        LootRules::new(
            [LootTable::new(
                table_id.clone(),
                vec![LootEntry {
                    id: ContentId::new("test.loot.entry").expect("entry ID is valid"),
                    weight: 1,
                    rewards,
                }],
            )
            .expect("loot table is valid")],
            [LootContainer {
                id: ContentId::new("test.loot.container").expect("container ID is valid"),
                scene,
                table: table_id,
            }],
        )
        .expect("loot rules are valid")
    }

    fn take_loot_command() -> GameCommand {
        GameCommand::Item(Box::new(ItemCommand::TakeLoot {
            container: ContentId::new("test.loot.container").expect("container ID is valid"),
        }))
    }

    fn spell_catalog(spell_id: ContentId) -> RulesetCatalog {
        RulesetCatalog {
            spells: vec![SpellDefinition {
                id: spell_id,
                title: "Protego".to_owned(),
                level: 1,
                school: "Charms".to_owned(),
                description: "Raises a defensive charm.".to_owned(),
                effects: Vec::new(),
                casting: crate::SpellCasting::default(),
                cantrip_scaling: Vec::new(),
                upcast: Vec::new(),
            }],
            ..RulesetCatalog::default()
        }
    }

    fn character_with_known_spell(spell: ContentId) -> Result<CharacterAggregate, crate::IdError> {
        let mut character =
            CharacterAggregate::new(ContentId::new("test.ruleset")?, "test-fingerprint".into());
        character.spellcasting.known_spells.push(spell);
        Ok(character)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the fixture assembles both condition rules and the targetable duel state"
    )]
    fn petrificus_engine(seed: u64, opponent_kind: crate::DuelCreatureKind) -> GameEngine {
        let petrificus_id = ContentId::new("test.spell.petrificus-totalus").unwrap();
        let save_id = ContentId::new("test.spell.paralysis-save").unwrap();
        let paralyzed_id = ContentId::new("test.condition.paralyzed").unwrap();
        let prone_id = ContentId::new("test.condition.prone").unwrap();
        let strength = ContentId::new("core.ability.strength").unwrap();
        let dexterity = ContentId::new("core.ability.dexterity").unwrap();
        let mut ruleset = spell_catalog(petrificus_id.clone());
        ruleset.conditions.extend([
            crate::ConditionDefinition {
                id: paralyzed_id.clone(),
                title: "Paralyzed".to_owned(),
                description: "Cannot act and automatically fails Strength and Dexterity saves."
                    .to_owned(),
                prevents_actions: true,
                attack_rolls_against: Some(RollMode::Advantage),
                attack_rolls_by: None,
                auto_fail_saves: vec![strength, dexterity.clone()],
            },
            crate::ConditionDefinition {
                id: prone_id.clone(),
                title: "Prone".to_owned(),
                description:
                    "The target's attacks and ranged attacks against it have disadvantage."
                        .to_owned(),
                prevents_actions: false,
                attack_rolls_against: Some(RollMode::Disadvantage),
                attack_rolls_by: Some(RollMode::Disadvantage),
                auto_fail_saves: Vec::new(),
            },
        ]);
        let petrificus = ruleset.spells.first_mut().unwrap();
        petrificus.title = "Petrificus Totalus".to_owned();
        petrificus.casting.targets = crate::SpellTargets::BeingOrBeastWithin {
            feet: 60,
            beasts_from_slot: 3,
        };
        petrificus.effects = vec![SpellEffect::RangedSpellAttack {
            on_hit: vec![
                SpellEffect::ApplyCondition {
                    condition: prone_id,
                    rounds: 10,
                    ends_on_save: None,
                },
                SpellEffect::ApplyCondition {
                    condition: paralyzed_id,
                    rounds: 10,
                    ends_on_save: None,
                },
            ],
            on_hit_cantrip_scaling: Vec::new(),
            on_hit_upcast: Vec::new(),
            additional_attacks_upcast: Vec::new(),
        }];
        ruleset.spells.push(crate::SpellDefinition {
            id: save_id.clone(),
            title: "Paralysis Save".to_owned(),
            level: 0,
            school: "Charms".to_owned(),
            description: "Test a save against an active paralysis condition.".to_owned(),
            casting: crate::SpellCasting {
                targets: crate::SpellTargets::OpponentWithin { feet: 60 },
                ..crate::SpellCasting::default()
            },
            effects: vec![SpellEffect::SavingThrow {
                ability: dexterity,
                on_success: Vec::new(),
                on_failure: vec![SpellEffect::Damage {
                    dice: vec![DiceGroup { count: 1, sides: 4 }],
                    damage_type: ContentId::new("test.damage.force").unwrap(),
                    double_damage_to_magic_resistance: false,
                }],
                half_damage_on_success: false,
                upcast: Vec::new(),
            }],
            cantrip_scaling: Vec::new(),
            upcast: Vec::new(),
        });

        let mut character = character_with_known_spell(petrificus_id).unwrap();
        character.spellcasting.known_spells.push(save_id);
        character.spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        character.spellcasting.slots.insert(
            3,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );

        let mut state = GameState::new(ContentId::new("test.scene.duel").unwrap());
        state.character = Some(character);
        state.player_character = Some(combat_character(30, 1));
        let mut setup = duel_setup();
        setup.enemy_hp = 100;
        setup.enemy_ac = 1;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(crate::DuelOpponent {
            visible: true,
            kind: opponent_kind,
            distance_feet: 60,
            magical_resistance: false,
        });
        state.combat = Some(CombatState::from_setup(setup));
        GameEngine::new_with_magic_rules(
            state,
            seed,
            InventoryRules::default(),
            ruleset,
            LootRules::default(),
            MagicRules::new(9, SpellPreparation::KnownSpells)
                .expect("fallback magic rules are valid"),
        )
    }

    #[expect(
        clippy::too_many_lines,
        reason = "fixture assembles a complete spell and resource progression scenario"
    )]
    fn level_up_fixture() -> Result<(GameState, RulesetCatalog, LevelUpSelection), crate::IdError> {
        let class_id = ContentId::new("test.class.caster")?;
        let spells = [
            ("test.spell.known-cantrip", "Known Cantrip", 0),
            ("test.spell.new-cantrip", "New Cantrip", 0),
            ("test.spell.protego", "Protego", 1),
            ("test.spell.new-spell", "New Spell", 1),
            ("test.spell.replacement", "Replacement", 1),
            ("test.spell.second-level", "Second Level Spell", 2),
            ("test.spell.swap-cantrip", "Replacement Cantrip", 0),
        ]
        .into_iter()
        .map(|(id, title, level)| {
            Ok(SpellDefinition {
                id: ContentId::new(id)?,
                title: title.to_owned(),
                level,
                school: "Charms".to_owned(),
                description: "A fixture spell.".to_owned(),
                effects: Vec::new(),
                casting: crate::SpellCasting::default(),
                cantrip_scaling: Vec::new(),
                upcast: Vec::new(),
            })
        })
        .collect::<Result<Vec<_>, crate::IdError>>()?;
        let spell_ids = spells.iter().map(|spell| spell.id.clone()).collect();
        let magic_profile = ClassMagicProfile {
            class_id: class_id.clone(),
            maximum_spell_level: 9,
            preparation: SpellPreparation::KnownSpells,
            allow_cantrip_replacements: false,
            metamagic_category: None,
            flexible_casting: None,
            fierce_spell: None,
            spell_grants: vec![SpellGrant {
                source: class_id.clone(),
                spells: spell_ids,
            }],
            class_progression: vec![
                ClassMagicProgression {
                    class_level: 1,
                    proficiency_bonus: 2,
                    cantrips_known: 1,
                    spells_known: 1,
                    slot_maxima: [2, 0, 0, 0, 0, 0, 0, 0, 0],
                    sorcery_points: 2,
                    metamagic_options: 0,
                    spell_replacements_on_level_up: 0,
                    feature_choices: Vec::new(),
                },
                ClassMagicProgression {
                    class_level: 2,
                    proficiency_bonus: 2,
                    cantrips_known: 2,
                    spells_known: 2,
                    slot_maxima: [3, 0, 0, 0, 0, 0, 0, 0, 0],
                    sorcery_points: 3,
                    metamagic_options: 0,
                    spell_replacements_on_level_up: 1,
                    feature_choices: Vec::new(),
                },
            ],
            slot_progression: Vec::new(),
        };
        let mut character = CharacterAggregate::new(
            ContentId::new("test.ruleset")?,
            "test-fingerprint".to_owned(),
        );
        character.classes.push(ClassLevel {
            class_id: class_id.clone(),
            level: 1,
            hit_die: 8,
        });
        character.spellcasting.known_spells = vec![
            ContentId::new("test.spell.known-cantrip")?,
            ContentId::new("test.spell.protego")?,
        ];
        character.spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 2,
            },
        );
        let sorcery_points = ContentId::new("test.resource.sorcery-points")?;
        character.resources.insert(
            sorcery_points.clone(),
            CharacterResource {
                current: 1,
                maximum: 2,
            },
        );
        let mut state = GameState::new(ContentId::new("test.scene.start")?);
        state.character = Some(character);
        let ruleset = RulesetCatalog {
            spells,
            magic_profiles: vec![magic_profile],
            resources: vec![ResourceDefinition {
                id: sorcery_points,
                title: "Sorcery Points".to_owned(),
                maximum: RuleFormula::ClassMagicProgression(
                    class_id.clone(),
                    ClassMagicValue::SorceryPoints,
                ),
                recovery: Some("long-rest".to_owned()),
                short_rest_recovery: None,
            }],
            ..RulesetCatalog::default()
        };
        let selection = LevelUpSelection {
            class_id,
            roll_hit_points: false,
            new_cantrips: vec![ContentId::new("test.spell.new-cantrip")?],
            new_spells: vec![ContentId::new("test.spell.new-spell")?],
            replacements: vec![LevelUpSpellReplacement {
                previous: ContentId::new("test.spell.protego")?,
                replacement: ContentId::new("test.spell.replacement")?,
            }],
            new_metamagic: Vec::new(),
            new_feature_choices: std::collections::BTreeMap::new(),
        };
        Ok((state, ruleset, selection))
    }

    fn enable_fierce_spell(state: &mut GameState, ruleset: &mut RulesetCatalog) {
        let character = state.character.as_mut().expect("fixture has a character");
        let class = character
            .classes
            .first_mut()
            .expect("fixture has a casting class");
        class.level = 3;
        let class_id = class.class_id.clone();
        let profile = ruleset
            .magic_profiles
            .iter_mut()
            .find(|profile| profile.class_id == class_id)
            .expect("fixture class has a magic profile");
        profile.fierce_spell = Some(crate::FierceSpellProfile {
            minimum_class_level: 3,
            maximum_level_increase: 2,
            sorcery_points_per_level: 2,
        });
        let mut third_level = profile
            .class_progression
            .last()
            .expect("fixture has progression rows")
            .clone();
        third_level.class_level = 3;
        third_level.slot_maxima = [4, 2, 0, 0, 0, 0, 0, 0, 0];
        third_level.sorcery_points = 3;
        profile.class_progression.push(third_level);

        let resource = character
            .resources
            .get_mut(&ContentId::new("test.resource.sorcery-points").unwrap())
            .expect("fixture has Sorcery Points");
        resource.current = 3;
        resource.maximum = 3;
        let first_slot = character
            .spellcasting
            .slots
            .get_mut(&1)
            .expect("fixture has first-level slots");
        first_slot.maximum = 4;
    }

    #[expect(
        clippy::too_many_lines,
        reason = "fixture assembles a complete level-20 spell-choice progression"
    )]
    fn signature_spell_level_up_fixture()
    -> Result<(GameState, RulesetCatalog, LevelUpSelection), crate::IdError> {
        let class_id = ContentId::new("test.class.willpower")?;
        let category_id = ContentId::new("test.category.signature-spells")?;
        let spell_rows = [
            ("test.spell.signature-one", "Signature One", 3),
            ("test.spell.signature-two", "Signature Two", 3),
            ("test.spell.unlearned", "Unlearned Spell", 3),
            ("test.spell.wrong-level", "Wrong Level", 1),
        ];
        let spells = spell_rows
            .into_iter()
            .map(|(id, title, level)| {
                Ok(SpellDefinition {
                    id: ContentId::new(id)?,
                    title: title.to_owned(),
                    level,
                    school: "Charms".to_owned(),
                    description: "A signature spell test fixture.".to_owned(),
                    effects: if id == "test.spell.signature-one" {
                        vec![SpellEffect::SceneFlag {
                            key: "signature-spell-cast".to_owned(),
                            value: 1,
                            add: false,
                        }]
                    } else if id == "test.spell.signature-two" {
                        vec![SpellEffect::Healing {
                            dice: vec![DiceGroup { count: 1, sides: 4 }],
                        }]
                    } else {
                        Vec::new()
                    },
                    casting: crate::SpellCasting::default(),
                    cantrip_scaling: Vec::new(),
                    upcast: Vec::new(),
                })
            })
            .collect::<Result<Vec<_>, crate::IdError>>()?;
        let option_ids = spells
            .iter()
            .map(|spell| spell.id.clone())
            .collect::<Vec<_>>();
        let category = CreationCategoryDefinition {
            id: category_id.clone(),
            title: "Signature Spells".to_owned(),
            kind: CharacterChoiceKind::Spell,
            minimum: 0,
            maximum: 2,
            options: option_ids.clone(),
        };
        let options = option_ids
            .iter()
            .map(|id| {
                let slug = id.as_str().rsplit('.').next().unwrap_or_default();
                Ok(CharacterOptionDefinition {
                    id: id.clone(),
                    category: category_id.clone(),
                    title: id.to_string(),
                    description: "A selectable signature spell.".to_owned(),
                    details: Vec::new(),
                    prerequisites: Vec::new(),
                    effects: vec![AtomicEffect::GrantFreeSpellCast {
                        resource: ContentId::new(format!("test.resource.signature-{slug}"))?,
                        cast_level: 3,
                    }],
                    features: Vec::new(),
                    values: std::collections::BTreeMap::new(),
                    metamagic: None,
                })
            })
            .collect::<Result<Vec<_>, crate::IdError>>()?;
        let resources = option_ids
            .iter()
            .map(|id| {
                let slug = id.as_str().rsplit('.').next().unwrap_or_default();
                Ok(ResourceDefinition {
                    id: ContentId::new(format!("test.resource.signature-{slug}"))?,
                    title: format!("Signature Spell: {slug}"),
                    maximum: RuleFormula::Constant(1),
                    recovery: Some("short-or-long-rest".to_owned()),
                    short_rest_recovery: None,
                })
            })
            .collect::<Result<Vec<_>, crate::IdError>>()?;
        let grant = LevelUpChoiceGrant {
            category: category_id.clone(),
            prerequisites: Vec::new(),
            minimum: 2,
            maximum: 2,
            spell_level: Some(3),
        };
        let progression_row = |class_level, feature_choices| ClassMagicProgression {
            class_level,
            proficiency_bonus: 6,
            cantrips_known: 0,
            spells_known: 3,
            slot_maxima: [0, 0, 2, 0, 0, 0, 0, 0, 0],
            sorcery_points: 0,
            metamagic_options: 0,
            spell_replacements_on_level_up: 0,
            feature_choices,
        };
        let profile = ClassMagicProfile {
            class_id: class_id.clone(),
            maximum_spell_level: 9,
            preparation: SpellPreparation::KnownSpells,
            allow_cantrip_replacements: false,
            metamagic_category: None,
            flexible_casting: None,
            fierce_spell: None,
            spell_grants: vec![SpellGrant {
                source: class_id.clone(),
                spells: option_ids,
            }],
            class_progression: vec![
                progression_row(19, Vec::new()),
                progression_row(20, vec![grant]),
            ],
            slot_progression: Vec::new(),
        };
        let mut character = CharacterAggregate::new(
            ContentId::new("test.ruleset")?,
            "test-fingerprint".to_owned(),
        );
        character.classes.push(ClassLevel {
            class_id: class_id.clone(),
            level: 19,
            hit_die: 10,
        });
        character.spellcasting.known_spells = vec![
            ContentId::new("test.spell.signature-one")?,
            ContentId::new("test.spell.signature-two")?,
            ContentId::new("test.spell.wrong-level")?,
        ];
        let mut state = GameState::new(ContentId::new("test.scene.start")?);
        state.character = Some(character);
        let ruleset = RulesetCatalog {
            spells,
            magic_profiles: vec![profile],
            creation_categories: vec![category],
            options,
            resources,
            ..RulesetCatalog::default()
        };
        let selection = LevelUpSelection {
            class_id,
            roll_hit_points: false,
            new_cantrips: Vec::new(),
            new_spells: Vec::new(),
            replacements: Vec::new(),
            new_metamagic: Vec::new(),
            new_feature_choices: std::collections::BTreeMap::from([(
                category_id,
                vec![
                    ContentId::new("test.spell.signature-one")?,
                    ContentId::new("test.spell.signature-two")?,
                ],
            )]),
        };
        Ok((state, ruleset, selection))
    }

    #[test]
    fn root_level_up_selects_only_known_third_level_signature_spells() -> Result<(), crate::IdError>
    {
        let (state, ruleset, selection) = signature_spell_level_up_fixture()?;
        let before = state.clone();
        let expected_known_spells = before
            .character
            .as_ref()
            .unwrap()
            .spellcasting
            .known_spells
            .clone();
        let magic_rules = MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fixture magic rules should be valid");
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset.clone(),
            LootRules::default(),
            magic_rules.clone(),
        );

        let events = engine.dispatch(GameCommand::LevelUp(Box::new(selection.clone())));
        assert!(matches!(
            events.as_slice(),
            [GameEvent::CharacterLeveledUp {
                previous_level: 19,
                current_level: 20,
                ..
            }]
        ));
        let character = engine.state().character.as_ref().unwrap();
        let category_id = ContentId::new("test.category.signature-spells")?;
        assert_eq!(character.classes[0].level, 20);
        assert_eq!(
            character.selections[&category_id],
            selection.new_feature_choices[&category_id]
        );
        assert_eq!(character.spellcasting.known_spells, expected_known_spells);

        let mut replayed = before.clone();
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &magic_rules,
        );
        assert_eq!(replayed.character, engine.state().character);

        for invalid_choice in [
            ContentId::new("test.spell.unlearned")?,
            ContentId::new("test.spell.wrong-level")?,
        ] {
            let mut invalid = selection.clone();
            invalid.new_feature_choices.insert(
                category_id.clone(),
                vec![ContentId::new("test.spell.signature-one")?, invalid_choice],
            );
            let mut rejected = GameEngine::new_with_magic_rules(
                before.clone(),
                42,
                InventoryRules::default(),
                ruleset.clone(),
                LootRules::default(),
                magic_rules.clone(),
            );
            let rejected_events = rejected.dispatch(GameCommand::LevelUp(Box::new(invalid)));
            assert!(matches!(
                rejected_events.as_slice(),
                [GameEvent::CommandRejected { .. }]
            ));
            assert_eq!(rejected.state().character, before.character);
        }
        Ok(())
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one regression checks Signature Spell casting, replay, and both recovery paths"
    )]
    fn signature_spells_cast_once_for_free_and_recharge_on_short_or_long_rest()
    -> Result<(), crate::IdError> {
        let (mut state, ruleset, selection) = signature_spell_level_up_fixture()?;
        let mut legacy = combat_character(1, 0);
        legacy.level = 19;
        legacy.hp = 1;
        state.player_character = Some(legacy);
        state.world = Some(WorldState::new(
            ContentId::new("test.location.rest")?,
            true,
            Vec::new(),
        ));
        let magic_rules = MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fixture magic rules should be valid");
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset.clone(),
            LootRules::default(),
            magic_rules.clone(),
        );
        let level_up = engine.dispatch(GameCommand::LevelUp(Box::new(selection)));
        assert!(
            matches!(level_up.as_slice(), [GameEvent::CharacterLeveledUp { .. }]),
            "level-up failed: {level_up:?}"
        );

        let spell = ContentId::new("test.spell.signature-one")?;
        let resource = ContentId::new("test.resource.signature-signature-one")?;
        let original_slots = engine
            .state()
            .character
            .as_ref()
            .unwrap()
            .spellcasting
            .slots
            .clone();
        let before_cast = engine.state().clone();
        let cast_events =
            engine.dispatch(GameCommand::Magic(Box::new(MagicCommand::CastFreeSpell {
                spell: spell.clone(),
                resource: resource.clone(),
                cast_level: 3,
                character_level: 20,
            })));
        assert!(matches!(
            cast_events.as_slice(),
            [GameEvent::Magic(events)]
                if matches!(events.as_slice(), [MagicEvent::SpellCastResolved { resolution }]
                    if resolution.free_cast_resource.as_ref() == Some(&resource)
                        && resolution.slot_level == Some(3))
        ));
        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(character.resources[&resource].current, 0);
        assert_eq!(character.spellcasting.slots, original_slots);
        assert_eq!(engine.state().flags.get("signature-spell-cast"), Some(&1));

        let mut replayed = before_cast;
        apply_events_with_magic_rules(
            &mut replayed,
            &cast_events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &magic_rules,
        );
        assert_eq!(replayed.character, engine.state().character);
        assert_eq!(replayed.flags, engine.state().flags);

        let repeated = engine.dispatch(GameCommand::Magic(Box::new(MagicCommand::CastFreeSpell {
            spell: spell.clone(),
            resource: resource.clone(),
            cast_level: 3,
            character_level: 20,
        })));
        assert!(matches!(
            repeated.as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_eq!(
            engine.state().character.as_ref().unwrap().resources[&resource].current,
            0
        );

        let short_rest_events = engine.dispatch(GameCommand::ShortRest);
        assert!(matches!(
            short_rest_events.last(),
            Some(GameEvent::ShortRested { resources }) if resources.len() == 2
        ));
        assert_eq!(
            engine.state().world.as_ref().unwrap().clock.total_minutes,
            60
        );
        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(character.resources[&resource].current, 1);
        assert_eq!(character.spellcasting.slots, original_slots);

        let _ = engine.dispatch(GameCommand::Magic(Box::new(MagicCommand::CastFreeSpell {
            spell,
            resource: resource.clone(),
            cast_level: 3,
            character_level: 20,
        })));
        let long_rest_events = engine.dispatch(GameCommand::Rest);
        assert!(matches!(
            long_rest_events.last(),
            Some(GameEvent::Rested { resources, .. }) if resources.len() == 2
        ));
        assert_eq!(
            engine.state().character.as_ref().unwrap().resources[&resource].current,
            1
        );

        let targeted_spell = ContentId::new("test.spell.signature-two")?;
        let targeted_resource = ContentId::new("test.resource.signature-signature-two")?;
        let before_targeted_cast = engine.state().clone();
        let targeted_events = engine.dispatch(GameCommand::CastFreeSpellAtTarget {
            spell: targeted_spell,
            resource: targeted_resource.clone(),
            cast_level: 3,
            character_level: 20,
            target: CombatTarget::Player,
        });
        assert!(matches!(
            targeted_events.first(),
            Some(GameEvent::TargetedSpellCast(_))
        ));
        assert_eq!(
            engine.state().character.as_ref().unwrap().resources[&targeted_resource].current,
            0
        );
        let mut replayed = before_targeted_cast;
        apply_events_with_magic_rules(
            &mut replayed,
            &targeted_events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &magic_rules,
        );
        assert_eq!(replayed.character, engine.state().character);
        assert_eq!(replayed.player_character, engine.state().player_character);
        Ok(())
    }

    #[test]
    fn technique_level_twenty_short_rest_restores_four_resource_points()
    -> Result<(), crate::IdError> {
        let class_id = ContentId::new("ww.casting.technique")?;
        let resource_id = ContentId::new("ww.resource.sorcery_points")?;
        let ruleset = RulesetCatalog {
            classes: vec![crate::ClassDefinition {
                id: class_id.clone(),
                title: "Technique".to_owned(),
                hit_die: 8,
                hit_point_ability: None,
                prerequisites: Vec::new(),
                multiclass_prerequisites: Vec::new(),
            }],
            resources: vec![ResourceDefinition {
                id: resource_id.clone(),
                title: "Sorcery Points".to_owned(),
                maximum: RuleFormula::Constant(10),
                recovery: Some("long-rest".to_owned()),
                short_rest_recovery: Some(crate::ShortRestResourceRecovery {
                    class_id: class_id.clone(),
                    minimum_class_level: 20,
                    amount: 4,
                }),
            }],
            ..RulesetCatalog::default()
        };
        let make_engine =
            |class_level, current| -> Result<(GameState, GameEngine), crate::IdError> {
                let mut character = CharacterAggregate::new(
                    ContentId::new("storyforge.wands-wizards")?,
                    "test-ruleset-fingerprint".to_owned(),
                );
                character.classes.push(ClassLevel {
                    class_id: class_id.clone(),
                    level: class_level,
                    hit_die: 8,
                });
                character.resources.insert(
                    resource_id.clone(),
                    CharacterResource {
                        current,
                        maximum: 10,
                    },
                );
                let mut state = GameState::new(ContentId::new("test.scene.rest")?);
                state.character = Some(character);
                state.world = Some(WorldState::new(
                    ContentId::new("test.location.rest")?,
                    true,
                    Vec::new(),
                ));
                let engine = GameEngine::new_with_ruleset(
                    state.clone(),
                    42,
                    InventoryRules::default(),
                    ruleset.clone(),
                );
                Ok((state, engine))
            };

        let (before, mut engine) = make_engine(20, 2)?;
        let events = engine.dispatch(GameCommand::ShortRest);
        assert!(matches!(
            events.last(),
            Some(GameEvent::ShortRested { resources })
                if resources[&resource_id].current == 6
        ));
        assert_eq!(
            engine.state().character.as_ref().unwrap().resources[&resource_id].current,
            6
        );
        let mut replayed = before;
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &MagicRules::default(),
        );
        assert_eq!(replayed.character, engine.state().character);
        assert_eq!(replayed.world, engine.state().world);

        let (_, mut capped) = make_engine(20, 9)?;
        capped.dispatch(GameCommand::ShortRest);
        assert_eq!(
            capped.state().character.as_ref().unwrap().resources[&resource_id].current,
            10
        );

        let (_, mut too_early) = make_engine(19, 2)?;
        let events = too_early.dispatch(GameCommand::ShortRest);
        assert!(matches!(
            events.last(),
            Some(GameEvent::ShortRested { resources }) if !resources.contains_key(&resource_id)
        ));
        assert_eq!(
            too_early.state().character.as_ref().unwrap().resources[&resource_id].current,
            2
        );
        Ok(())
    }

    #[test]
    fn xp_award_unlocks_level_up_and_replays_once() -> Result<(), crate::IdError> {
        let (mut state, mut ruleset, selection) = level_up_fixture()?;
        let reward = ContentId::new("test.xp.trial")?;
        ruleset.experience.thresholds = vec![0, 300];
        ruleset.experience.awards.insert(reward.clone(), 300);
        state.player_character = Some(combat_character(8, 1));
        let mut engine = GameEngine::new_with_magic_rules(
            state.clone(),
            42,
            InventoryRules::default(),
            ruleset.clone(),
            LootRules::default(),
            MagicRules::default(),
        );
        let level_up = GameCommand::LevelUp(Box::new(selection));
        assert!(matches!(
            engine.dispatch(level_up.clone()).as_slice(),
            [GameEvent::CommandRejected { reason }] if reason.contains("requires 300 XP")
        ));
        assert_eq!(engine.state().character, state.character);
        assert_eq!(engine.state().rng_counter, state.rng_counter);

        let claim = GameCommand::ChooseSceneChoice {
            choice: Box::new(SceneChoiceSelection {
                choice_id: "finish-trial".to_owned(),
                hidden: false,
                disabled: false,
                condition: None,
                target: None,
                check: None,
                combat: None,
                effects: vec![
                    SceneEffect::AwardExperience {
                        reward: reward.clone()
                    };
                    2
                ],
            }),
        };
        let events = engine.dispatch(claim.clone());
        let [
            GameEvent::SceneChoiceResolved { .. },
            GameEvent::ExperienceAwarded(award),
        ] = events.as_slice()
        else {
            panic!("expected one XP award, got {events:?}")
        };
        assert_eq!((award.previous, award.current), (0, 300));
        assert_eq!(
            engine.state().player_character.as_ref().unwrap().experience,
            300
        );
        assert_eq!(engine.state().total_experience(), Some(300));
        assert_eq!(engine.state().claimed_experience_awards.len(), 1);
        assert!(matches!(
            engine.dispatch(claim).as_slice(),
            [GameEvent::SceneChoiceResolved { .. }]
        ));

        let mut tampered_award = award.clone();
        tampered_award.current = 600;
        let mut replay = state;
        let replay_events = |replay: &mut GameState, events: &[GameEvent]| {
            apply_events_with_magic_rules(
                replay,
                events,
                &InventoryRules::default(),
                &LootRules::default(),
                &ruleset,
                &MagicRules::default(),
            );
        };
        replay_events(&mut replay, &[GameEvent::ExperienceAwarded(tampered_award)]);
        assert_eq!(replay.total_experience(), Some(0));
        replay_events(&mut replay, &events);
        replay_events(&mut replay, &events);
        assert_eq!(replay.total_experience(), Some(300));
        assert!(replay.claimed_experience_awards.contains(&reward));

        let level_events = engine.dispatch(level_up);
        assert!(matches!(
            level_events.as_slice(),
            [GameEvent::CharacterLeveledUp {
                current_level: 2,
                ..
            }]
        ));
        replay_events(&mut replay, &level_events);
        assert_eq!(replay.character, engine.state().character);
        assert_eq!(replay.player_character, engine.state().player_character);
        assert_eq!(replay.total_experience(), Some(300));
        Ok(())
    }

    #[test]
    fn root_level_up_uses_progression_rows_and_replays_spell_choices() -> Result<(), crate::IdError>
    {
        let (state, ruleset, selection) = level_up_fixture()?;
        let before = state.clone();
        let magic_rules = MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fallback magic rules are valid");
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset.clone(),
            LootRules::default(),
            magic_rules.clone(),
        );

        let events = engine.dispatch(GameCommand::LevelUp(Box::new(selection)));

        assert!(matches!(
            events.as_slice(),
            [GameEvent::CharacterLeveledUp {
                previous_level: 1,
                current_level: 2,
                magic_events,
                ..
            }] if magic_events.len() == 4
        ));
        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(character.classes[0].level, 2);
        assert_eq!(character.spellcasting.known_spells.len(), 4);
        assert!(
            character
                .spellcasting
                .known_spells
                .contains(&ContentId::new("test.spell.new-cantrip")?)
        );
        assert!(
            character
                .spellcasting
                .known_spells
                .contains(&ContentId::new("test.spell.new-spell")?)
        );
        assert!(
            character
                .spellcasting
                .known_spells
                .contains(&ContentId::new("test.spell.replacement")?)
        );
        assert!(
            !character
                .spellcasting
                .known_spells
                .contains(&ContentId::new("test.spell.protego")?)
        );
        assert_eq!(character.spellcasting.slots[&1].maximum, 3);
        assert_eq!(character.spellcasting.slots[&1].current, 2);
        assert_eq!(
            character.resources[&ContentId::new("test.resource.sorcery-points")?],
            CharacterResource {
                current: 2,
                maximum: 3,
            }
        );

        let mut replayed = before.clone();
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &magic_rules,
        );
        assert_eq!(replayed.character, engine.state().character);

        let mut forged_replay = before.clone();
        let mut forged_events = events;
        if let GameEvent::CharacterLeveledUp { current_level, .. } = &mut forged_events[0] {
            *current_level += 1;
        }
        apply_events_with_magic_rules(
            &mut forged_replay,
            &forged_events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &magic_rules,
        );
        assert_eq!(forged_replay, before);
        Ok(())
    }

    #[test]
    fn level_up_learns_eligible_bonus_spells_and_replays_their_provenance()
    -> Result<(), crate::IdError> {
        let (mut state, mut ruleset, selection) = level_up_fixture()?;
        let school = ContentId::new("test.school.charms")?;
        let bonus_spell = ContentId::new("test.spell.bonus-school-spell")?;
        state
            .character
            .as_mut()
            .expect("level-up fixture has a character")
            .selections
            .insert(
                ContentId::new("test.category.school")?,
                vec![school.clone()],
            );
        ruleset.spells.push(SpellDefinition {
            id: bonus_spell.clone(),
            title: "Bonus School Spell".to_owned(),
            level: 1,
            school: "Charms".to_owned(),
            description: "A fixture bonus spell.".to_owned(),
            casting: crate::SpellCasting::default(),
            effects: Vec::new(),
            cantrip_scaling: Vec::new(),
            upcast: Vec::new(),
        });
        ruleset.bonus_spell_grants.push(BonusSpellGrant {
            source: school,
            source_kind: BonusSpellSourceKind::Selection,
            slot_level: Some(1),
            spells: vec![bonus_spell.clone()],
        });
        let before = state.clone();
        let magic_rules = MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fallback magic rules are valid");
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset.clone(),
            LootRules::default(),
            magic_rules.clone(),
        );

        let events = engine.dispatch(GameCommand::LevelUp(Box::new(selection)));

        assert!(matches!(
            events.as_slice(),
            [GameEvent::CharacterLeveledUp { magic_events, .. }]
                if matches!(magic_events.last(), Some(MagicEvent::SpellLearned {
                    spell,
                    bonus: true,
                    ..
                }) if spell == &bonus_spell)
        ));
        let character = engine.state().character.as_ref().unwrap();
        assert!(character.spellcasting.known_spells.contains(&bonus_spell));
        assert_eq!(character.spellcasting.bonus_spells, [bonus_spell]);

        let mut replayed = before;
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &magic_rules,
        );
        assert_eq!(replayed.character, engine.state().character);
        Ok(())
    }

    #[test]
    fn root_level_up_rejects_spells_above_available_slot_level() -> Result<(), crate::IdError> {
        let (state, ruleset, selection) = level_up_fixture()?;
        let before = state.clone();
        for replacement in [false, true] {
            let mut invalid = selection.clone();
            let second_level_spell = ContentId::new("test.spell.second-level")?;
            if replacement {
                invalid.replacements[0].replacement = second_level_spell;
            } else {
                invalid.new_spells = vec![second_level_spell];
            }
            let magic_rules = MagicRules::new(9, SpellPreparation::KnownSpells)
                .expect("fixture magic rules should be valid");
            let mut engine = GameEngine::new_with_magic_rules(
                state.clone(),
                42,
                InventoryRules::default(),
                ruleset.clone(),
                LootRules::default(),
                magic_rules,
            );

            let events = engine.dispatch(GameCommand::LevelUp(Box::new(invalid)));

            assert!(matches!(
                events.as_slice(),
                [GameEvent::CommandRejected { .. }]
            ));
            assert_eq!(engine.state().character, before.character);
            assert_eq!(engine.state().active_scene, before.active_scene);
            assert_eq!(engine.state().turn, before.turn);
            assert_eq!(engine.state().rng_counter, before.rng_counter);
        }
        Ok(())
    }

    #[test]
    fn level_up_exchanges_a_cantrip_and_leveled_spell_under_one_limit() -> Result<(), crate::IdError>
    {
        let (state, mut ruleset, mut selection) = level_up_fixture()?;
        let previous = ContentId::new("test.spell.known-cantrip")?;
        let replacement = ContentId::new("test.spell.swap-cantrip")?;
        selection.replacements.push(LevelUpSpellReplacement {
            previous: previous.clone(),
            replacement: replacement.clone(),
        });
        let profile = &mut ruleset.magic_profiles[0];
        profile.allow_cantrip_replacements = true;
        profile.class_progression[1].spell_replacements_on_level_up = 2;
        let mut engine = GameEngine::new_with_magic_rules(
            state.clone(),
            42,
            InventoryRules::default(),
            ruleset.clone(),
            LootRules::default(),
            MagicRules::default(),
        );
        // Try a third exchange before applying the otherwise valid selections.
        let mut over_limit = selection.clone();
        over_limit
            .replacements
            .push(over_limit.replacements[0].clone());
        assert!(matches!(
            engine.dispatch(GameCommand::LevelUp(Box::new(over_limit))).as_slice(),
            [GameEvent::CommandRejected { reason }] if reason.contains("at most 2")
        ));
        assert_eq!(engine.state().character, state.character);

        let events = engine.dispatch(GameCommand::LevelUp(Box::new(selection)));
        assert!(matches!(
            events.as_slice(),
            [GameEvent::CharacterLeveledUp { magic_events, .. }] if magic_events.iter().any(|event| {
                matches!(event, MagicEvent::SpellReplaced { previous: old, replacement: new, .. }
                    if old == &previous && new == &replacement)
            })
        ));
        let character = engine.state().character.as_ref().unwrap();
        assert!(!character.spellcasting.known_spells.contains(&previous));
        assert!(character.spellcasting.known_spells.contains(&replacement));
        assert_eq!(character.spellcasting.known_spells.len(), 4);
        let mut replayed = state;
        assert!(crate::level_up::apply_level_up_event(
            &mut replayed,
            &events[0],
            &ruleset
        ));
        assert_eq!(replayed.character, engine.state().character);
        Ok(())
    }

    #[test]
    fn level_up_rejects_opted_out_and_cross_category_cantrip_exchanges()
    -> Result<(), crate::IdError> {
        let (state, mut ruleset, mut selection) = level_up_fixture()?;
        selection.replacements[0] = LevelUpSpellReplacement {
            previous: ContentId::new("test.spell.known-cantrip")?,
            replacement: ContentId::new("test.spell.swap-cantrip")?,
        };
        for (allow, expected_message) in [
            (false, "does not allow cantrip exchanges"),
            (true, "exchange a cantrip for a cantrip"),
        ] {
            ruleset.magic_profiles[0].allow_cantrip_replacements = allow;
            if allow {
                selection.replacements[0].replacement = ContentId::new("test.spell.replacement")?;
            }
            let mut engine = GameEngine::new_with_magic_rules(
                state.clone(),
                42,
                InventoryRules::default(),
                ruleset.clone(),
                LootRules::default(),
                MagicRules::default(),
            );
            let events = engine.dispatch(GameCommand::LevelUp(Box::new(selection.clone())));
            assert!(matches!(
                events.as_slice(),
                [GameEvent::CommandRejected { reason }] if reason.contains(expected_message)
            ));
            assert_eq!(engine.state().character, state.character);
            assert_eq!(engine.state().rng_counter, state.rng_counter);
        }
        Ok(())
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one integration regression covers fixed and rolled hit-point level-ups with replay"
    )]
    fn level_up_hit_points_keep_damage_and_replay_fixed_or_rolled_gains()
    -> Result<(), crate::IdError> {
        let (mut state, mut ruleset, selection) = level_up_fixture()?;
        let hp = ContentId::new("core.resource.hit_points")?;
        let constitution = ContentId::new("core.ability.constitution")?;
        ruleset.classes.push(crate::ClassDefinition {
            id: selection.class_id.clone(),
            title: "Caster".to_owned(),
            hit_die: 8,
            hit_point_ability: Some(constitution.clone()),
            prerequisites: Vec::new(),
            multiclass_prerequisites: Vec::new(),
        });
        ruleset.resources.push(ResourceDefinition {
            id: hp.clone(),
            title: "Hit Points".to_owned(),
            maximum: RuleFormula::ClassHitPoints(selection.class_id.clone()),
            recovery: None,
            short_rest_recovery: None,
        });
        state
            .character
            .as_mut()
            .unwrap()
            .abilities
            .insert(constitution, 14);
        state.player_character = Some(combat_character(7, 1));
        state.rng_seed = 42;
        for roll_hit_points in [false, true] {
            let selection = LevelUpSelection {
                roll_hit_points,
                ..selection.clone()
            };
            let mut engine = GameEngine::new_with_magic_rules(
                state.clone(),
                42,
                InventoryRules::default(),
                ruleset.clone(),
                LootRules::default(),
                MagicRules::default(),
            );
            let events = engine.dispatch(GameCommand::LevelUp(Box::new(selection.clone())));
            let [GameEvent::CharacterLeveledUp { hit_point_roll, .. }] = events.as_slice() else {
                panic!("level-up failed: {events:?}");
            };
            assert_eq!(hit_point_roll.is_some(), roll_hit_points);
            let base_gain = hit_point_roll
                .as_ref()
                .map_or(5, |roll| i32::from(roll.total));
            let next = engine.state();
            assert_eq!(next.rng_counter, u64::from(roll_hit_points));
            assert_eq!(
                next.player_character.as_ref().unwrap().hp,
                7 + base_gain + 2
            );
            let next_character = next.character.as_ref().unwrap();
            assert_eq!(
                next_character.resources[&hp],
                CharacterResource {
                    current: 7 + base_gain + 2,
                    maximum: 10 + base_gain + 2,
                }
            );
            if roll_hit_points {
                assert_eq!(
                    i32::from(next_character.hit_point_rolls[&selection.class_id][&2]),
                    base_gain
                );
            }
            let mut replay = state.clone();
            assert!(crate::level_up::apply_level_up_event(
                &mut replay,
                &events[0],
                &ruleset
            ));
            assert_eq!(replay.character, next.character);
            assert_eq!(replay.player_character, next.player_character);
            assert_eq!(replay.rng_counter, next.rng_counter);
            let mut forged = events[0].clone();
            if let GameEvent::CharacterLeveledUp {
                hit_point_roll: Some(roll),
                ..
            } = &mut forged
            {
                roll.total += 1;
                let mut replay = state.clone();
                assert!(!crate::level_up::apply_level_up_event(
                    &mut replay,
                    &forged,
                    &ruleset
                ));
                assert_eq!(replay, state);
            }
            let mut incomplete = selection;
            incomplete.new_spells.clear();
            let events = engine.dispatch(GameCommand::LevelUp(Box::new(incomplete)));
            assert!(matches!(
                events.as_slice(),
                [GameEvent::CommandRejected { .. }]
            ));
            assert_eq!(engine.state().rng_counter, u64::from(roll_hit_points));
        }
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the fixture verifies ordered feature grants, replay, and atomic rejection"
    )]
    #[test]
    fn root_level_up_applies_feature_choices_atomically_and_checks_replay()
    -> Result<(), crate::IdError> {
        let (state, mut ruleset, mut selection) = level_up_fixture()?;
        let category_id = ContentId::new("test.category.school")?;
        let option_id = ContentId::new("test.school.charms")?;
        let dependent_category_id = ContentId::new("test.category.school-skills")?;
        let dependent_option_id = ContentId::new("test.school-charms.precision")?;
        let feature_id = ContentId::new("test.feature.school-charms")?;
        let ability_id = ContentId::new("test.ability.intelligence")?;
        ruleset.magic_profiles[0].class_progression[1]
            .feature_choices
            .push(LevelUpChoiceGrant {
                category: category_id.clone(),
                prerequisites: Vec::new(),
                minimum: 1,
                maximum: 1,
                spell_level: None,
            });
        ruleset.magic_profiles[0].class_progression[1]
            .feature_choices
            .push(LevelUpChoiceGrant {
                category: dependent_category_id.clone(),
                prerequisites: vec![RulePredicate::HasFeature(feature_id.clone())],
                minimum: 1,
                maximum: 1,
                spell_level: None,
            });
        ruleset
            .creation_categories
            .push(CreationCategoryDefinition {
                id: category_id.clone(),
                title: "School of Magic".to_owned(),
                kind: CharacterChoiceKind::Subclass,
                minimum: 0,
                maximum: 1,
                options: vec![option_id.clone()],
            });
        ruleset
            .creation_categories
            .push(CreationCategoryDefinition {
                id: dependent_category_id.clone(),
                title: "School Feature Skills".to_owned(),
                kind: CharacterChoiceKind::Skill,
                minimum: 0,
                maximum: 1,
                options: vec![dependent_option_id.clone()],
            });
        ruleset.features.push(FeatureDefinition {
            id: feature_id.clone(),
            title: "School Charms Feature".to_owned(),
            description: "Unlocks a dependent level-up choice.".to_owned(),
            prerequisites: Vec::new(),
            effects: Vec::new(),
        });
        ruleset.options.push(CharacterOptionDefinition {
            id: option_id.clone(),
            category: category_id.clone(),
            title: "Charms".to_owned(),
            description: "A school feature choice.".to_owned(),
            details: Vec::new(),
            prerequisites: vec![RulePredicate::MinimumLevel(2)],
            effects: vec![AtomicEffect::AdjustAbility {
                ability: ability_id.clone(),
                amount: 1,
                maximum: None,
            }],
            features: vec![feature_id.clone()],
            values: std::collections::BTreeMap::new(),
            metamagic: None,
        });
        ruleset.options.push(CharacterOptionDefinition {
            id: dependent_option_id.clone(),
            category: dependent_category_id.clone(),
            title: "Precision".to_owned(),
            description: "A feature choice unlocked by the school feature.".to_owned(),
            details: Vec::new(),
            prerequisites: vec![RulePredicate::HasFeature(feature_id.clone())],
            effects: Vec::new(),
            features: Vec::new(),
            values: std::collections::BTreeMap::new(),
            metamagic: None,
        });
        selection
            .new_feature_choices
            .insert(category_id.clone(), vec![option_id.clone()]);
        selection.new_feature_choices.insert(
            dependent_category_id.clone(),
            vec![dependent_option_id.clone()],
        );

        let before = state.clone();
        let magic_rules = MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fallback magic rules are valid");
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset.clone(),
            LootRules::default(),
            magic_rules.clone(),
        );
        let events = engine.dispatch(GameCommand::LevelUp(Box::new(selection.clone())));

        assert!(matches!(
            events.as_slice(),
            [GameEvent::CharacterLeveledUp { .. }]
        ));
        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(character.selections[&category_id], vec![option_id]);
        assert_eq!(
            character.selections[&dependent_category_id],
            vec![dependent_option_id]
        );
        assert!(character.features.contains(&feature_id));
        assert_eq!(character.abilities[&ability_id], 1);

        let mut replayed = before.clone();
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &magic_rules,
        );
        assert_eq!(replayed.character, engine.state().character);

        let mut missing = selection;
        missing.new_feature_choices.clear();
        let mut rejected_engine = GameEngine::new_with_magic_rules(
            before.clone(),
            42,
            InventoryRules::default(),
            ruleset,
            LootRules::default(),
            magic_rules,
        );
        let rejected = rejected_engine.dispatch(GameCommand::LevelUp(Box::new(missing)));
        assert!(matches!(
            rejected.as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_eq!(rejected_engine.state().character, before.character);
        assert_eq!(rejected_engine.state().rng_counter, before.rng_counter);
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the fixture checks option selection, replay, and atomic rejection"
    )]
    #[test]
    fn root_level_up_learns_ruleset_metamagic_atomically_and_checks_replay()
    -> Result<(), crate::IdError> {
        let (state, mut ruleset, mut selection) = level_up_fixture()?;
        let category_id = ContentId::new("test.category.metamagic")?;
        let option_ids = vec![
            ContentId::new("test.metamagic.careful")?,
            ContentId::new("test.metamagic.distant")?,
        ];
        let profile = &mut ruleset.magic_profiles[0];
        profile.metamagic_category = Some(category_id.clone());
        profile.class_progression[1].metamagic_options = 2;
        ruleset
            .creation_categories
            .push(CreationCategoryDefinition {
                id: category_id.clone(),
                title: "Metamagic".to_owned(),
                kind: CharacterChoiceKind::Metamagic,
                minimum: 0,
                maximum: 8,
                options: option_ids.clone(),
            });
        ruleset
            .options
            .extend(option_ids.iter().map(|id| CharacterOptionDefinition {
                id: id.clone(),
                category: category_id.clone(),
                title: id.to_string(),
                description: "Metamagic test option.".to_owned(),
                details: Vec::new(),
                prerequisites: Vec::new(),
                effects: Vec::new(),
                features: Vec::new(),
                values: std::collections::BTreeMap::new(),
                metamagic: None,
            }));
        selection.new_metamagic.clone_from(&option_ids);

        let before = state.clone();
        let magic_rules = MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fallback magic rules are valid");
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset.clone(),
            LootRules::default(),
            magic_rules.clone(),
        );
        let events = engine.dispatch(GameCommand::LevelUp(Box::new(selection.clone())));

        assert!(matches!(
            events.as_slice(),
            [GameEvent::CharacterLeveledUp {
                previous_level: 1,
                current_level: 2,
                ..
            }]
        ));
        assert_eq!(
            engine.state().character.as_ref().unwrap().selections[&category_id],
            option_ids
        );

        let mut replayed = before.clone();
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &magic_rules,
        );
        assert_eq!(replayed.character, engine.state().character);

        let mut duplicate = selection.clone();
        duplicate.new_metamagic[1] = duplicate.new_metamagic[0].clone();
        let mut rejected_engine = GameEngine::new_with_magic_rules(
            before.clone(),
            42,
            InventoryRules::default(),
            ruleset.clone(),
            LootRules::default(),
            magic_rules.clone(),
        );
        let rejected = rejected_engine.dispatch(GameCommand::LevelUp(Box::new(duplicate)));
        assert!(matches!(
            rejected.as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_eq!(rejected_engine.state().character, before.character);
        assert_eq!(rejected_engine.state().rng_counter, before.rng_counter);

        let mut foreign = selection;
        foreign.new_metamagic = vec![
            ContentId::new("test.metamagic.foreign-one")?,
            ContentId::new("test.metamagic.foreign-two")?,
        ];
        let mut rejected_engine = GameEngine::new_with_magic_rules(
            before.clone(),
            42,
            InventoryRules::default(),
            ruleset,
            LootRules::default(),
            magic_rules,
        );
        let rejected = rejected_engine.dispatch(GameCommand::LevelUp(Box::new(foreign)));
        assert!(matches!(
            rejected.as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_eq!(rejected_engine.state().character, before.character);
        assert_eq!(rejected_engine.state().rng_counter, before.rng_counter);
        Ok(())
    }

    #[test]
    fn root_level_up_rejects_learning_without_a_level_up_context() -> Result<(), crate::IdError> {
        let (state, ruleset, selection) = level_up_fixture()?;
        let before = state.clone();
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset,
            LootRules::default(),
            MagicRules::new(9, SpellPreparation::KnownSpells)
                .expect("fallback magic rules are valid"),
        );

        let learn_events =
            engine.dispatch(GameCommand::Magic(Box::new(MagicCommand::LearnSpell {
                spell: ContentId::new("test.spell.new-spell")?,
                source: selection.class_id,
            })));

        assert!(matches!(
            learn_events.as_slice(),
            [GameEvent::Magic(events)]
                if matches!(events.as_slice(), [MagicEvent::MagicCommandRejected { .. }])
        ));
        assert_eq!(engine.state().character, before.character);
        Ok(())
    }

    #[test]
    fn metamagic_cast_spends_sorcery_points_and_replays_atomically() -> Result<(), crate::IdError> {
        let (mut state, mut ruleset, _) = level_up_fixture()?;
        let category_id = ContentId::new("test.category.metamagic")?;
        let option_id = ContentId::new("test.metamagic.careful")?;
        ruleset.magic_profiles[0].metamagic_category = Some(category_id.clone());
        ruleset.magic_profiles[0].class_progression[0].metamagic_options = 1;
        ruleset
            .creation_categories
            .push(CreationCategoryDefinition {
                id: category_id.clone(),
                title: "Metamagic".to_owned(),
                kind: CharacterChoiceKind::Metamagic,
                minimum: 0,
                maximum: 8,
                options: vec![option_id.clone()],
            });
        ruleset.options.push(CharacterOptionDefinition {
            id: option_id.clone(),
            category: category_id.clone(),
            title: "Careful Spell".to_owned(),
            description: "Fixture option.".to_owned(),
            details: Vec::new(),
            prerequisites: Vec::new(),
            effects: Vec::new(),
            features: Vec::new(),
            values: std::collections::BTreeMap::new(),
            metamagic: Some(crate::MetamagicOptionRules {
                cost: crate::MetamagicPointCost::Fixed(1),
                compatible_with: Vec::new(),
                transformations: Vec::new(),
            }),
        });
        state
            .character
            .as_mut()
            .expect("fixture has a ruleset character")
            .selections
            .insert(category_id, vec![option_id.clone()]);

        let before = state.clone();
        let fallback = MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fallback magic rules are valid");
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset.clone(),
            LootRules::default(),
            fallback.clone(),
        );
        let cast = GameCommand::Magic(Box::new(MagicCommand::CastSpellWithMetamagic {
            spell: ContentId::new("test.spell.protego")?,
            slot_level: Some(1),
            character_level: 1,
            metamagic_options: vec![option_id],
        }));
        let events = engine.dispatch(cast);
        assert!(matches!(
            events.as_slice(),
            [GameEvent::Magic(magic_events)]
                if matches!(magic_events.last(), Some(MagicEvent::SpellCastResolved { resolution })
                    if resolution.sorcery_points_spent == 1
                        && resolution.metamagic_options.len() == 1)
        ));
        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(
            character.resources[&ContentId::new("test.resource.sorcery-points")?].current,
            0
        );
        assert_eq!(character.spellcasting.slots[&1].current, 0);

        let mut replayed = before;
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &fallback,
        );
        assert_eq!(replayed.character, engine.state().character);

        let before_rejected = engine.state().clone();
        let rejected = engine.dispatch(GameCommand::Magic(Box::new(
            MagicCommand::CastSpellWithMetamagic {
                spell: ContentId::new("test.spell.known-cantrip")?,
                slot_level: None,
                character_level: 1,
                metamagic_options: vec![ContentId::new("test.metamagic.careful")?],
            },
        )));
        assert!(matches!(
            rejected.as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_eq!(engine.state().character, before_rejected.character);
        assert_eq!(engine.state().rng_counter, before_rejected.rng_counter);
        Ok(())
    }

    #[test]
    fn fierce_spell_spends_points_applies_the_upcast_and_replays() -> Result<(), crate::IdError> {
        let (mut state, mut ruleset, _) = level_up_fixture()?;
        enable_fierce_spell(&mut state, &mut ruleset);
        let spell_id = ContentId::new("test.spell.protego")?;
        let spell = ruleset
            .spells
            .iter_mut()
            .find(|spell| spell.id == spell_id)
            .expect("fixture has Protego");
        spell.upcast.push(crate::SpellUpcastStep {
            slot_level: 2,
            additional_effects: vec![SpellEffect::SceneFlag {
                key: "fierce.upcast".to_owned(),
                value: 1,
                add: false,
            }],
        });
        let before = state.clone();
        let fallback = MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fallback magic rules are valid");
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset.clone(),
            LootRules::default(),
            fallback.clone(),
        );
        let command = GameCommand::Magic(Box::new(MagicCommand::CastSpellWithAdjustments {
            spell: spell_id,
            slot_level: Some(1),
            free_cast_resource: None,
            character_level: 3,
            metamagic_options: Vec::new(),
            fierce_spell_level_increase: 1,
        }));

        let events = engine.dispatch(command.clone());

        assert!(matches!(events.as_slice(), [GameEvent::Magic(magic_events)]
            if matches!(magic_events.last(), Some(MagicEvent::SpellCastResolved { resolution })
                if resolution.effective_spell_level() == 2
                    && resolution.sorcery_points_spent == 2
                    && resolution.effects.len() == 1)));
        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(
            character.resources[&ContentId::new("test.resource.sorcery-points")?].current,
            1
        );
        assert_eq!(character.spellcasting.slots[&1].current, 0);
        assert_eq!(engine.state().flags.get("fierce.upcast"), Some(&1));

        let mut replayed = before.clone();
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &fallback,
        );
        assert_eq!(replayed.character, engine.state().character);
        assert_eq!(replayed.flags, engine.state().flags);

        let mut low_points = before;
        low_points
            .character
            .as_mut()
            .unwrap()
            .resources
            .get_mut(&ContentId::new("test.resource.sorcery-points")?)
            .unwrap()
            .current = 1;
        let rejected_before = low_points.clone();
        let mut rejected_engine = GameEngine::new_with_magic_rules(
            low_points,
            42,
            InventoryRules::default(),
            ruleset,
            LootRules::default(),
            fallback,
        );
        let rejected = rejected_engine.dispatch(command);
        assert!(matches!(
            rejected.as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_eq!(rejected_engine.state().character, rejected_before.character);
        assert_eq!(rejected_engine.state().flags, rejected_before.flags);
        assert_eq!(
            rejected_engine.state().rng_counter,
            rejected_before.rng_counter
        );
        Ok(())
    }

    #[test]
    fn targeted_metamagic_cast_spends_points_and_replays_effects() -> Result<(), crate::IdError> {
        let (mut state, mut ruleset, _) = level_up_fixture()?;
        let spell_id = ContentId::new("test.spell.protego")?;
        let category_id = ContentId::new("test.category.metamagic")?;
        let option_id = ContentId::new("test.metamagic.careful")?;
        ruleset.spells[2].effects = vec![SpellEffect::Healing {
            dice: vec![DiceGroup { count: 1, sides: 4 }],
        }];
        ruleset.magic_profiles[0].metamagic_category = Some(category_id.clone());
        ruleset.magic_profiles[0].class_progression[0].metamagic_options = 1;
        ruleset
            .creation_categories
            .push(CreationCategoryDefinition {
                id: category_id.clone(),
                title: "Metamagic".to_owned(),
                kind: CharacterChoiceKind::Metamagic,
                minimum: 0,
                maximum: 8,
                options: vec![option_id.clone()],
            });
        ruleset.options.push(CharacterOptionDefinition {
            id: option_id.clone(),
            category: category_id.clone(),
            title: "Careful Spell".to_owned(),
            description: "Fixture option.".to_owned(),
            details: Vec::new(),
            prerequisites: Vec::new(),
            effects: Vec::new(),
            features: Vec::new(),
            values: std::collections::BTreeMap::new(),
            metamagic: Some(crate::MetamagicOptionRules {
                cost: crate::MetamagicPointCost::Fixed(1),
                compatible_with: Vec::new(),
                transformations: Vec::new(),
            }),
        });
        state
            .character
            .as_mut()
            .expect("fixture has a ruleset character")
            .selections
            .insert(category_id, vec![option_id.clone()]);
        state.player_character = Some(combat_character(3, 1));

        let magic_rules = MagicRules::default();
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            87,
            InventoryRules::default(),
            ruleset.clone(),
            LootRules::default(),
            magic_rules.clone(),
        );
        let before = engine.state().clone();
        let events = engine.dispatch(GameCommand::CastSpellAtTargetWithMetamagic {
            spell: spell_id,
            slot_level: Some(1),
            character_level: 1,
            target: CombatTarget::Player,
            metamagic_options: vec![option_id],
        });

        assert!(matches!(
            events.first(),
            Some(GameEvent::TargetedSpellCast(_))
        ));
        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(
            character.resources[&ContentId::new("test.resource.sorcery-points")?].current,
            0
        );
        let expected_hp = engine.state().player_character.as_ref().unwrap().hp;
        assert!((4..=7).contains(&expected_hp));

        let mut replayed = before;
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &magic_rules,
        );
        assert_eq!(replayed.character, engine.state().character);
        assert_eq!(replayed.player_character.as_ref().unwrap().hp, expected_hp);
        Ok(())
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the integration test follows a cast, rejected actions, and turn reset in one duel"
    )]
    fn casting_ability_healing_upcasts_and_replays_as_one_bonus_action()
    -> Result<(), crate::IdError> {
        let (mut state, mut ruleset, _) = level_up_fixture()?;
        enable_fierce_spell(&mut state, &mut ruleset);
        state.player_character = Some(combat_character(1, 2));
        let mut setup = duel_setup();
        setup.enemy_hp = 16;
        state.combat = Some(CombatState::from_setup(setup));
        let spell_id = ruleset.spells[2].id.clone();
        ruleset.spells[2].casting.time = crate::SpellCastingTime::BonusAction {
            action_cantrip_only: true,
        };
        ruleset.spells[2].effects = vec![SpellEffect::CastingAbilityHealing {
            dice: vec![DiceGroup { count: 2, sides: 4 }],
            extra_die_per_slot: Some(4),
            ability_modifier_multiplier: 1,
            target_hp_at_most_percent: None,
        }];
        let cantrip_id = ruleset.spells[0].id.clone();
        ruleset.spells[0].effects = vec![SpellEffect::Damage {
            double_damage_to_magic_resistance: false,
            dice: vec![DiceGroup { count: 1, sides: 2 }],
            damage_type: ContentId::new("test.damage.force")?,
        }];
        let action_spell_id = ruleset.spells[5].id.clone();
        ruleset.spells[5].effects = ruleset.spells[0].effects.clone();
        let spellcasting = &mut state.character.as_mut().unwrap().spellcasting;
        spellcasting.known_spells.push(action_spell_id.clone());
        spellcasting.slots.insert(
            2,
            CharacterResource {
                current: 2,
                maximum: 2,
            },
        );
        let magic = MagicRules::default();
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            87,
            InventoryRules::default(),
            ruleset.clone(),
            LootRules::default(),
            magic.clone(),
        );
        let before = engine.state().clone();
        let cast = GameCommand::CastSpellAtTargetWithAdjustments {
            spell: spell_id.clone(),
            slot_level: Some(1),
            free_cast_resource: None,
            character_level: 3,
            target: CombatTarget::Player,
            metamagic_options: Vec::new(),
            fierce_spell_level_increase: 1,
            condition_to_remove: None,
        };
        let events = engine.dispatch(cast);

        let [
            GameEvent::TargetedSpellCast(_),
            GameEvent::DiceRolled { roll },
        ] = events.as_slice()
        else {
            panic!("expected one healing roll without an opponent turn: {events:?}");
        };
        assert_eq!(roll.request.dice, [DiceGroup { count: 3, sides: 4 }]);
        assert_eq!(roll.request.modifier, 3);
        assert_eq!(
            engine.state().player_character.as_ref().unwrap().hp,
            (1 + i32::from(roll.total)).min(8)
        );
        let combat = engine.state().combat.as_ref().unwrap();
        assert!(combat.bonus_action_used);
        assert!(combat.bonus_spell_limits_action);
        assert_eq!(combat.round, 1);

        assert_healing_cast_replay(&before, engine.state(), &events, &ruleset, &magic);

        let committed = engine.state().clone();
        for command in [
            GameCommand::CastSpellAtTarget {
                spell: spell_id,
                slot_level: Some(2),
                character_level: 3,
                target: CombatTarget::Player,
            },
            GameCommand::CastSpellAtTarget {
                spell: action_spell_id,
                slot_level: Some(2),
                character_level: 3,
                target: CombatTarget::Enemy,
            },
            GameCommand::CombatAction {
                action: CombatAction::CastLeveledSpell,
            },
        ] {
            let rejected = engine.dispatch(command);
            assert!(
                matches!(rejected.as_slice(), [GameEvent::CommandRejected { .. }]),
                "{rejected:?}"
            );
            assert_eq!(engine.state().character, committed.character);
            assert_eq!(engine.state().rng_counter, committed.rng_counter);
        }
        let cantrip = engine.dispatch(GameCommand::CastSpellAtTarget {
            spell: cantrip_id,
            slot_level: None,
            character_level: 3,
            target: CombatTarget::Enemy,
        });
        assert!(matches!(
            cantrip.first(),
            Some(GameEvent::TargetedSpellCast(_))
        ));
        let combat = engine.state().combat.as_ref().unwrap();
        assert_eq!(combat.round, 2);
        assert!(!combat.bonus_action_used);
        assert!(!combat.bonus_spell_limits_action);
        Ok(())
    }

    fn assert_healing_cast_replay(
        before: &GameState,
        after: &GameState,
        events: &[GameEvent],
        ruleset: &RulesetCatalog,
        magic: &MagicRules,
    ) {
        let mut replayed = before.clone();
        apply_events_with_magic_rules(
            &mut replayed,
            events,
            &InventoryRules::default(),
            &LootRules::default(),
            ruleset,
            magic,
        );
        assert_eq!(replayed.combat, after.combat);
        assert_eq!(replayed.character, after.character);
        assert_eq!(replayed.player_character, after.player_character);
        let mut altered = events.to_vec();
        if let GameEvent::DiceRolled { roll } = &mut altered[1] {
            roll.request.modifier += 1;
        }
        let mut diverged = before.clone();
        apply_events_with_magic_rules(
            &mut diverged,
            &altered,
            &InventoryRules::default(),
            &LootRules::default(),
            ruleset,
            magic,
        );
        assert_eq!(diverged.character, before.character);
        assert_eq!(diverged.combat, before.combat);
        assert_eq!(diverged.rng_counter, before.rng_counter);
    }

    #[test]
    fn spell_targeting_checks_visibility_kind_and_range() -> Result<(), crate::IdError> {
        let (mut state, mut ruleset, _) = level_up_fixture()?;
        state.player_character = Some(combat_character(3, 1));
        let spell = &mut ruleset.spells[2];
        spell.casting.targets = crate::SpellTargets::VisibleLivingWithin { feet: 10 };
        spell.effects = vec![SpellEffect::Healing {
            dice: vec![DiceGroup { count: 1, sides: 4 }],
        }];
        let command = GameCommand::CastSpellAtTarget {
            spell: spell.id.clone(),
            slot_level: Some(1),
            character_level: 1,
            target: CombatTarget::Enemy,
        };
        let nearby = crate::DuelOpponent {
            visible: true,
            kind: crate::DuelCreatureKind::Living,
            distance_feet: 10,
            magical_resistance: false,
        };
        for (opponent, allowed) in [
            (None, false),
            (
                Some(crate::DuelOpponent {
                    visible: false,
                    ..nearby
                }),
                false,
            ),
            (
                Some(crate::DuelOpponent {
                    distance_feet: 11,
                    ..nearby
                }),
                false,
            ),
            (
                Some(crate::DuelOpponent {
                    magical_resistance: false,
                    kind: crate::DuelCreatureKind::Undead,
                    ..nearby
                }),
                false,
            ),
            (
                Some(crate::DuelOpponent {
                    magical_resistance: false,
                    kind: crate::DuelCreatureKind::Construct,
                    ..nearby
                }),
                false,
            ),
            (Some(nearby), true),
        ] {
            let mut setup = duel_setup();
            setup.enemy_hp = 16;
            setup.opponent = opponent;
            let mut combat = CombatState::from_setup(setup);
            combat.enemy_hp -= 2;
            state.combat = Some(combat);
            let mut engine = GameEngine::new_with_magic_rules(
                state.clone(),
                87,
                InventoryRules::default(),
                ruleset.clone(),
                LootRules::default(),
                MagicRules::default(),
            );
            let events = engine.dispatch(command.clone());
            if allowed {
                assert!(matches!(
                    events.first(),
                    Some(GameEvent::TargetedSpellCast(_))
                ));
                assert!(
                    engine.state().combat.as_ref().unwrap().enemy_hp
                        > state.combat.as_ref().unwrap().enemy_hp
                );
            } else {
                assert!(matches!(
                    events.as_slice(),
                    [GameEvent::CommandRejected { .. }]
                ));
                assert_eq!(engine.state().character, state.character);
                assert_eq!(engine.state().combat, state.combat);
                assert_eq!(engine.state().rng_counter, state.rng_counter);
            }
        }

        Ok(())
    }

    #[test]
    fn targeted_fierce_spell_uses_the_increased_level_and_replays() -> Result<(), crate::IdError> {
        let (mut state, mut ruleset, _) = level_up_fixture()?;
        enable_fierce_spell(&mut state, &mut ruleset);
        state.player_character = Some(combat_character(1, 1));
        let spell_id = ContentId::new("test.spell.protego")?;
        let spell = ruleset
            .spells
            .iter_mut()
            .find(|spell| spell.id == spell_id)
            .expect("fixture has Protego");
        spell.effects = vec![SpellEffect::Healing {
            dice: vec![DiceGroup { count: 1, sides: 4 }],
        }];
        spell.upcast.push(crate::SpellUpcastStep {
            slot_level: 2,
            additional_effects: vec![SpellEffect::Healing {
                dice: vec![DiceGroup { count: 1, sides: 4 }],
            }],
        });
        let magic_rules = MagicRules::default();
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            87,
            InventoryRules::default(),
            ruleset.clone(),
            LootRules::default(),
            magic_rules.clone(),
        );
        let before = engine.state().clone();

        let events = engine.dispatch(GameCommand::CastSpellAtTargetWithAdjustments {
            spell: spell_id,
            slot_level: Some(1),
            free_cast_resource: None,
            character_level: 3,
            target: CombatTarget::Player,
            metamagic_options: Vec::new(),
            fierce_spell_level_increase: 1,
            condition_to_remove: None,
        });

        assert!(
            matches!(events.first(), Some(GameEvent::TargetedSpellCast(cast))
            if cast.magic_events.iter().any(|event| matches!(event,
                MagicEvent::SpellCastResolved { resolution }
                    if resolution.effective_spell_level() == 2
                        && resolution.sorcery_points_spent == 2
                        && resolution.effects.len() == 2)))
        );
        assert_eq!(
            engine.state().character.as_ref().unwrap().resources
                [&ContentId::new("test.resource.sorcery-points")?]
                .current,
            1
        );

        let mut replayed = before;
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &magic_rules,
        );
        assert_eq!(replayed.character, engine.state().character);
        assert_eq!(replayed.player_character, engine.state().player_character);
        Ok(())
    }

    #[test]
    fn root_level_up_rejects_multiclass_and_invalid_choice_counts_atomically()
    -> Result<(), crate::IdError> {
        let (mut state, ruleset, selection) = level_up_fixture()?;
        state.character.as_mut().unwrap().classes.push(ClassLevel {
            class_id: ContentId::new("test.class.second")?,
            level: 1,
            hit_die: 6,
        });
        let before = state.clone();
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset,
            LootRules::default(),
            MagicRules::default(),
        );

        let events = engine.dispatch(GameCommand::LevelUp(Box::new(selection)));

        assert!(matches!(
            events.as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_eq!(engine.state().character, before.character);
        Ok(())
    }

    #[test]
    fn root_magic_command_spends_slots_and_replay_rejects_forged_snapshots()
    -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let spell_id = ContentId::new("test.spell.protego")?;
        let mut character = character_with_known_spell(spell_id.clone())?;
        character.spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 2,
                maximum: 2,
            },
        );
        let mut initial_state = GameState::new(scene);
        initial_state.character = Some(character);
        let before = initial_state.clone();
        let ruleset_catalog = spell_catalog(spell_id.clone());
        let magic_rules =
            MagicRules::new(9, SpellPreparation::KnownSpells).expect("spell profile is valid");
        let mut engine = GameEngine::new_with_magic_rules(
            initial_state,
            42,
            InventoryRules::default(),
            ruleset_catalog.clone(),
            LootRules::default(),
            magic_rules.clone(),
        );

        let events = engine.dispatch(GameCommand::Magic(Box::new(MagicCommand::CastSpell {
            spell: spell_id,
            slot_level: Some(1),
            character_level: 1,
        })));

        assert!(matches!(
            events.as_slice(),
            [GameEvent::Magic(events)] if matches!(
                events.as_slice(),
                [
                    MagicEvent::SpellSlotSpent {
                        level: 1,
                        previous: 2,
                        current: 1,
                    },
                    MagicEvent::SpellCastResolved { .. },
                ]
            )
        ));
        assert_eq!(
            engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&1]
                .current,
            1
        );
        let checkpoint = ron::ser::to_string(engine.state()).expect("game state serializes");
        let resumed: GameState = ron::from_str(&checkpoint).expect("game state resumes");
        assert_eq!(&resumed, engine.state());

        let mut replayed = before.clone();
        crate::apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset_catalog,
            &magic_rules,
        );
        assert_eq!(
            replayed.character.as_ref().unwrap().spellcasting,
            engine.state().character.as_ref().unwrap().spellcasting
        );

        let mut forged_events = events;
        if let [GameEvent::Magic(magic_events)] = forged_events.as_mut_slice()
            && let [MagicEvent::SpellSlotSpent { current, .. }, ..] = magic_events.as_mut_slice()
        {
            *current = 0;
        }
        let mut forged_replay = before;
        crate::apply_events_with_magic_rules(
            &mut forged_replay,
            &forged_events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset_catalog,
            &magic_rules,
        );
        assert_eq!(
            forged_replay.character.as_ref().unwrap().spellcasting.slots[&1].current,
            2,
            "replay should reject a slot snapshot that differs from the regenerated event"
        );
        Ok(())
    }

    #[test]
    fn root_exploration_cast_applies_scene_flag_effects_and_replays_them()
    -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let spell_id = ContentId::new("test.spell.open-door")?;
        let mut character = character_with_known_spell(spell_id.clone())?;
        character.spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        let mut initial_state = GameState::new(scene);
        initial_state.character = Some(character);
        initial_state.flags.insert("door.open".to_owned(), 2);
        let before = initial_state.clone();
        let mut ruleset_catalog = spell_catalog(spell_id.clone());
        ruleset_catalog.spells[0]
            .effects
            .push(SpellEffect::SceneFlag {
                key: "door.open".to_owned(),
                value: 3,
                add: true,
            });
        let magic_rules =
            MagicRules::new(9, SpellPreparation::KnownSpells).expect("spell profile is valid");
        let mut engine = GameEngine::new_with_magic_rules(
            initial_state,
            42,
            InventoryRules::default(),
            ruleset_catalog.clone(),
            LootRules::default(),
            magic_rules.clone(),
        );

        let events = engine.dispatch(GameCommand::Magic(Box::new(MagicCommand::CastSpell {
            spell: spell_id,
            slot_level: Some(1),
            character_level: 1,
        })));

        assert!(matches!(
            events.as_slice(),
            [GameEvent::Magic(events)] if matches!(
                events.as_slice(),
                [
                    MagicEvent::SpellSlotSpent { current: 0, .. },
                    MagicEvent::SpellCastResolved { .. },
                ]
            )
        ));
        assert_eq!(engine.state().flags.get("door.open"), Some(&5));
        assert_eq!(
            engine
                .state()
                .character
                .as_ref()
                .expect("character remains installed")
                .spellcasting
                .slots[&1]
                .current,
            0
        );

        let mut replayed = before;
        crate::apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset_catalog,
            &magic_rules,
        );
        assert_eq!(replayed.flags, engine.state().flags);
        assert_eq!(
            replayed.character.as_ref().unwrap().spellcasting,
            engine.state().character.as_ref().unwrap().spellcasting
        );
        Ok(())
    }

    #[test]
    fn root_exploration_cast_rejects_unsupported_spell_effects_without_spending_slot()
    -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let spell_id = ContentId::new("test.spell.damage")?;
        let mut character = character_with_known_spell(spell_id.clone())?;
        character.spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        let mut state = GameState::new(scene);
        state.character = Some(character);
        let before = state.clone();
        let mut ruleset_catalog = spell_catalog(spell_id.clone());
        ruleset_catalog.spells[0].effects.push(SpellEffect::Damage {
            double_damage_to_magic_resistance: false,
            dice: vec![DiceGroup { count: 1, sides: 6 }],
            damage_type: ContentId::new("damage.force")?,
        });
        let magic_rules =
            MagicRules::new(9, SpellPreparation::KnownSpells).expect("spell profile is valid");
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset_catalog.clone(),
            LootRules::default(),
            magic_rules.clone(),
        );

        let events = engine.dispatch(GameCommand::Magic(Box::new(MagicCommand::CastSpell {
            spell: spell_id,
            slot_level: Some(1),
            character_level: 1,
        })));

        assert!(matches!(
            events.as_slice(),
            [GameEvent::Magic(events)] if matches!(
                events.as_slice(),
                [MagicEvent::MagicCommandRejected { reason }]
                    if reason == &crate::MagicError::UnsupportedEffectContext.to_string()
            )
        ));
        assert_eq!(
            engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&1]
                .current,
            1
        );

        let raw_events = magic_rules.handle(
            &before.character.as_ref().unwrap().spellcasting,
            &MagicCommand::CastSpell {
                spell: ContentId::new("test.spell.damage")?,
                slot_level: Some(1),
                character_level: 1,
            },
            &ruleset_catalog.spells,
        );
        assert!(matches!(
            raw_events.as_slice(),
            [
                MagicEvent::SpellSlotSpent { .. },
                MagicEvent::SpellCastResolved { .. }
            ]
        ));
        let mut replayed = before;
        crate::apply_events_with_magic_rules(
            &mut replayed,
            &[GameEvent::Magic(Box::new(raw_events))],
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset_catalog,
            &magic_rules,
        );
        assert_eq!(
            replayed.character.as_ref().unwrap().spellcasting.slots[&1].current,
            1,
            "replay must reject an otherwise-valid cast whose effects have no exploration target"
        );
        Ok(())
    }

    #[test]
    fn root_cast_rejects_while_a_combat_encounter_is_active() -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let spell_id = ContentId::new("test.spell.protego")?;
        let mut character = character_with_known_spell(spell_id.clone())?;
        character.spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        let mut state = GameState::new(scene);
        state.character = Some(character);
        state.combat = Some(CombatState::from_setup(duel_setup()));
        let ruleset_catalog = spell_catalog(spell_id.clone());
        let magic_rules =
            MagicRules::new(9, SpellPreparation::KnownSpells).expect("spell profile is valid");
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset_catalog,
            LootRules::default(),
            magic_rules,
        );

        let events = engine.dispatch(GameCommand::Magic(Box::new(MagicCommand::CastSpell {
            spell: spell_id,
            slot_level: Some(1),
            character_level: 1,
        })));

        assert!(matches!(
            events.as_slice(),
            [GameEvent::Magic(events)] if matches!(
                events.as_slice(),
                [MagicEvent::MagicCommandRejected { reason }]
                    if reason == &crate::MagicError::CombatEncounterActive.to_string()
            )
        ));
        assert_eq!(
            engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&1]
                .current,
            1
        );
        Ok(())
    }

    #[test]
    fn root_exploration_cast_rejects_story_flag_overflow_atomically() -> Result<(), crate::IdError>
    {
        let scene = ContentId::new("academy.scene.arrival")?;
        let spell_id = ContentId::new("test.spell.overflow")?;
        let mut character = character_with_known_spell(spell_id.clone())?;
        character.spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        let mut state = GameState::new(scene);
        state.character = Some(character);
        state.flags.insert("counter".to_owned(), i32::MAX);
        let mut ruleset_catalog = spell_catalog(spell_id.clone());
        ruleset_catalog.spells[0]
            .effects
            .push(SpellEffect::SceneFlag {
                key: "counter".to_owned(),
                value: 1,
                add: true,
            });
        let magic_rules =
            MagicRules::new(9, SpellPreparation::KnownSpells).expect("spell profile is valid");
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset_catalog,
            LootRules::default(),
            magic_rules,
        );

        let events = engine.dispatch(GameCommand::Magic(Box::new(MagicCommand::CastSpell {
            spell: spell_id,
            slot_level: Some(1),
            character_level: 1,
        })));

        assert!(matches!(
            events.as_slice(),
            [GameEvent::Magic(events)] if matches!(
                events.as_slice(),
                [MagicEvent::MagicCommandRejected { reason }]
                    if reason == &crate::MagicError::SceneFlagOverflow("counter".to_owned()).to_string()
            )
        ));
        assert_eq!(engine.state().flags.get("counter"), Some(&i32::MAX));
        assert_eq!(
            engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&1]
                .current,
            1
        );
        Ok(())
    }

    #[test]
    fn root_preparation_command_requires_a_safe_location() -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let location = ContentId::new("academy.location.common-room")?;
        let spell_id = ContentId::new("test.spell.protego")?;
        let character = character_with_known_spell(spell_id.clone())?;
        let ruleset_catalog = spell_catalog(spell_id.clone());
        let mut magic_rules = MagicRules::new(9, SpellPreparation::Prepared { capacity: 1 })
            .expect("spell profile is valid");
        magic_rules.set_preparation_window_open(true);

        let mut unsafe_state = GameState::new(scene.clone());
        unsafe_state.character = Some(character.clone());
        unsafe_state.world = Some(WorldState::new(location.clone(), false, Vec::new()));
        let mut unsafe_engine = GameEngine::new_with_magic_rules(
            unsafe_state,
            42,
            InventoryRules::default(),
            ruleset_catalog.clone(),
            LootRules::default(),
            magic_rules.clone(),
        );
        let command = GameCommand::Magic(Box::new(MagicCommand::PrepareSpells {
            spells: vec![spell_id.clone()],
        }));
        let rejected = unsafe_engine.dispatch(command.clone());
        assert!(matches!(
            rejected.as_slice(),
            [GameEvent::Magic(events)] if matches!(
                events.as_slice(),
                [MagicEvent::MagicCommandRejected { .. }]
            )
        ));
        assert_eq!(
            unsafe_engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .prepared_spells,
            Vec::<ContentId>::new()
        );

        let mut safe_state = GameState::new(scene);
        safe_state.character = Some(character);
        safe_state.world = Some(WorldState::new(location, true, Vec::new()));
        let safe_before = safe_state.clone();
        let mut safe_engine = GameEngine::new_with_magic_rules(
            safe_state,
            42,
            InventoryRules::default(),
            ruleset_catalog.clone(),
            LootRules::default(),
            magic_rules.clone(),
        );
        let prepared = safe_engine.dispatch(command);
        assert!(matches!(
            prepared.as_slice(),
            [GameEvent::Magic(events)] if matches!(
                events.as_slice(),
                [MagicEvent::PreparedSpellsChanged { previous, current }]
                    if previous.is_empty() && current == &vec![spell_id.clone()]
            )
        ));
        assert_eq!(
            safe_engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .prepared_spells,
            vec![spell_id]
        );

        let mut replayed = safe_before;
        crate::apply_events_with_magic_rules(
            &mut replayed,
            &prepared,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset_catalog,
            &magic_rules,
        );
        assert_eq!(
            replayed.character.as_ref().unwrap().spellcasting,
            safe_engine.state().character.as_ref().unwrap().spellcasting
        );
        Ok(())
    }

    #[test]
    fn root_magic_uses_the_character_class_profile_from_ruleset_content()
    -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let location = ContentId::new("academy.location.common-room")?;
        let class = ContentId::new("ww.casting.willpower")?;
        let spell_id = ContentId::new("test.spell.protego")?;
        let mut character = character_with_known_spell(spell_id.clone())?;
        character.classes.push(ClassLevel {
            class_id: class.clone(),
            level: 1,
            hit_die: 10,
        });
        let mut ruleset_catalog = spell_catalog(spell_id.clone());
        ruleset_catalog.magic_profiles.push(ClassMagicProfile {
            class_id: class.clone(),
            maximum_spell_level: 9,
            preparation: SpellPreparation::KnownSpells,
            allow_cantrip_replacements: false,
            metamagic_category: None,
            flexible_casting: None,
            fierce_spell: None,
            spell_grants: vec![SpellGrant {
                source: class,
                spells: vec![spell_id.clone()],
            }],
            class_progression: Vec::new(),
            slot_progression: vec![SpellSlotProgression {
                class_level: 1,
                maxima: [2, 0, 0, 0, 0, 0, 0, 0, 0],
            }],
        });
        let mut state = GameState::new(scene);
        state.character = Some(character);
        state.world = Some(WorldState::new(location, true, Vec::new()));
        let mut fallback = MagicRules::new(9, SpellPreparation::Prepared { capacity: 1 })
            .expect("fallback profile is valid");
        fallback.set_preparation_window_open(true);
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset_catalog,
            LootRules::default(),
            fallback,
        );

        let events = engine.dispatch(GameCommand::Magic(Box::new(MagicCommand::PrepareSpells {
            spells: vec![spell_id],
        })));

        assert!(matches!(
            events.as_slice(),
            [GameEvent::Magic(events)] if matches!(
                events.as_slice(),
                [MagicEvent::MagicCommandRejected { reason }]
                    if reason == &crate::MagicError::PreparationNotSupported.to_string()
            )
        ));
        assert_eq!(
            engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .prepared_spells,
            Vec::<ContentId>::new()
        );
        Ok(())
    }

    #[test]
    fn root_item_command_should_apply_stack_changes_through_events() -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let item = ContentId::new("academy.item.parchment")?;
        let mut inventory_rules = InventoryRules::new();
        inventory_rules
            .insert(
                item.clone(),
                InventoryItemRules {
                    slot_cost: 1,
                    stack_limit: Some(5),
                    quest_item: false,
                    equipment_slot: None,
                    equipment_requirements: Vec::new(),
                    requires_attunement: false,
                    attunement_requirements: Vec::new(),
                    incompatible_equipment_tags: std::collections::BTreeSet::new(),
                },
            )
            .expect("item profile is valid");
        let mut state = GameState::new(scene);
        state.inventory = Inventory::new(8);
        let mut engine = GameEngine::new_with_inventory_rules(state, 42, inventory_rules);

        let events = engine.dispatch(GameCommand::Item(Box::new(ItemCommand::AddStack {
            item: item.clone(),
            quantity: 3,
        })));

        assert!(matches!(
            events.as_slice(),
            [GameEvent::Item(event)] if matches!(
                event.as_ref(),
                ItemEvent::StackAdded {
                    previous_quantity: 0,
                    current_quantity: 3,
                    ..
                }
            )
        ));
        assert_eq!(engine.state().inventory.stacks().get(&item), Some(&3));
        assert_eq!(engine.state().event_log.len(), 1);
        Ok(())
    }

    #[test]
    fn rejected_root_item_command_should_leave_inventory_unchanged() -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let item = ContentId::new("academy.item.parchment")?;
        let mut inventory_rules = InventoryRules::new();
        inventory_rules
            .insert(
                item.clone(),
                InventoryItemRules {
                    slot_cost: 1,
                    stack_limit: Some(2),
                    quest_item: false,
                    equipment_slot: None,
                    equipment_requirements: Vec::new(),
                    requires_attunement: false,
                    attunement_requirements: Vec::new(),
                    incompatible_equipment_tags: std::collections::BTreeSet::new(),
                },
            )
            .expect("item profile is valid");
        let mut state = GameState::new(scene);
        state.inventory = Inventory::new(8);
        state
            .inventory
            .add_stack(item.clone(), 2, &inventory_rules)
            .expect("initial stack fits");
        let mut engine = GameEngine::new_with_inventory_rules(state, 42, inventory_rules);

        let events = engine.dispatch(GameCommand::Item(Box::new(ItemCommand::AddStack {
            item: item.clone(),
            quantity: 1,
        })));

        assert!(matches!(
            events.as_slice(),
            [GameEvent::Item(event)] if matches!(event.as_ref(), ItemEvent::ItemCommandRejected { .. })
        ));
        assert_eq!(engine.state().inventory.stacks().get(&item), Some(&2));
        Ok(())
    }

    #[test]
    fn root_loot_claim_should_grant_rewards_and_persist_the_claim() -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let item = ContentId::new("academy.item.parchment")?;
        let inventory_rules = loot_item_rules(item.clone(), Some(10));
        let loot_rules = one_entry_loot_rules(
            scene.clone(),
            vec![
                LootReward::Stack {
                    item: item.clone(),
                    quantity: 2,
                    required_quest_reward: false,
                },
                LootReward::Currency {
                    amount: Money::new(5).expect("test money is nonnegative"),
                },
            ],
        );
        let container = ContentId::new("test.loot.container")?;
        let mut state = GameState::new(scene);
        state.inventory = Inventory::new(4);
        state.money = Money::new(2).expect("test money is nonnegative");
        let mut engine = GameEngine::new_with_loot_rules(
            state,
            42,
            inventory_rules.clone(),
            RulesetCatalog::default(),
            loot_rules.clone(),
        );

        let events = engine.dispatch(take_loot_command());

        assert!(matches!(
            events.as_slice(),
            [GameEvent::Item(event)] if matches!(
                event.as_ref(),
                ItemEvent::LootClaimed {
                    selection,
                    created_instances,
                    ..
                } if selection.entry.as_str() == "test.loot.entry" && created_instances.is_empty()
            )
        ));
        assert_eq!(engine.state().inventory.stacks().get(&item), Some(&2));
        assert_eq!(
            engine.state().money,
            Money::new(7).expect("test money is valid")
        );
        assert!(engine.state().claimed_loot_containers.contains(&container));
        assert_eq!(engine.state().rng_counter, 2);

        let mut replayed = GameState::new(ContentId::new("academy.scene.arrival")?);
        replayed.inventory = Inventory::new(4);
        replayed.money = Money::new(2).expect("test money is nonnegative");
        crate::apply_events_with_game_rules(&mut replayed, &events, &inventory_rules, &loot_rules);
        assert_eq!(replayed.inventory.stacks().get(&item), Some(&2));
        assert_eq!(replayed.money, Money::new(7).expect("test money is valid"));
        assert!(replayed.claimed_loot_containers.contains(&container));
        assert_eq!(replayed.rng_counter, 2);
        Ok(())
    }

    #[test]
    fn required_loot_reward_bypasses_capacity_and_is_protected() -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let wand = ContentId::new("academy.item.quest-wand")?;
        let inventory_rules = loot_item_rules(wand.clone(), None);
        let loot_rules = one_entry_loot_rules(
            scene.clone(),
            vec![LootReward::Unique {
                item: wand.clone(),
                quantity: 1,
                charges: Some(3),
                quality: ItemQuality::Exceptional,
                required_quest_reward: true,
            }],
        );
        let mut state = GameState::new(scene);
        state.inventory = Inventory::new(0);
        let mut engine = GameEngine::new_with_loot_rules(
            state,
            42,
            inventory_rules,
            RulesetCatalog::default(),
            loot_rules,
        );

        let events = engine.dispatch(take_loot_command());

        let instance_id = ItemInstanceId(1);
        let instance = engine
            .state()
            .inventory
            .unique_items()
            .get(&instance_id)
            .expect("required unique reward should be granted despite zero capacity");
        assert_eq!(instance.definition_id, wand);
        assert_eq!(instance.charges, Some(3));
        assert_eq!(instance.quality, ItemQuality::Exceptional);
        assert!(engine.state().inventory.quest_items().contains(&wand));
        assert!(matches!(
            events.as_slice(),
            [GameEvent::Item(event)] if matches!(
                event.as_ref(),
                ItemEvent::LootClaimed { created_instances, .. }
                    if created_instances == &[instance_id]
            )
        ));
        Ok(())
    }

    #[test]
    fn rejected_loot_claim_does_not_mutate_state_or_consume_random_values()
    -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let item = ContentId::new("academy.item.parchment")?;
        let inventory_rules = loot_item_rules(item.clone(), Some(10));
        let loot_rules = one_entry_loot_rules(
            scene.clone(),
            vec![LootReward::Stack {
                item,
                quantity: 1,
                required_quest_reward: false,
            }],
        );
        let mut state = GameState::new(scene);
        state.inventory = Inventory::new(0);
        let original = state.clone();
        let mut engine = GameEngine::new_with_loot_rules(
            state,
            42,
            inventory_rules,
            RulesetCatalog::default(),
            loot_rules,
        );
        let mut baseline = GameEngine::new(original.clone(), 42);

        let events = engine.dispatch(take_loot_command());

        assert!(matches!(
            events.as_slice(),
            [GameEvent::Item(event)] if matches!(event.as_ref(), ItemEvent::ItemCommandRejected { .. })
        ));
        assert_eq!(engine.state().inventory, original.inventory);
        assert_eq!(engine.state().money, original.money);
        assert_eq!(
            engine.state().claimed_loot_containers,
            original.claimed_loot_containers
        );
        assert_eq!(engine.state().rng_counter, original.rng_counter);
        assert_eq!(engine.next_random_u32(), baseline.next_random_u32());
        Ok(())
    }

    #[test]
    fn loot_claim_replay_rejects_a_forged_reward_snapshot() -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let item = ContentId::new("academy.item.parchment")?;
        let inventory_rules = loot_item_rules(item.clone(), Some(10));
        let loot_rules = one_entry_loot_rules(
            scene.clone(),
            vec![LootReward::Stack {
                item,
                quantity: 1,
                required_quest_reward: false,
            }],
        );
        let mut state = GameState::new(scene.clone());
        state.inventory = Inventory::new(2);
        let mut engine = GameEngine::new_with_loot_rules(
            state,
            42,
            inventory_rules.clone(),
            RulesetCatalog::default(),
            loot_rules.clone(),
        );
        let events = engine.dispatch(take_loot_command());
        let mut forged = events;
        if let [GameEvent::Item(event)] = forged.as_mut_slice()
            && let ItemEvent::LootClaimed {
                current_balance, ..
            } = event.as_mut()
        {
            *current_balance = Money::new(99).expect("test money is valid");
        } else {
            panic!("successful loot command should emit a claim event");
        }

        let mut replayed = GameState::new(scene);
        replayed.inventory = Inventory::new(2);
        crate::apply_events_with_game_rules(&mut replayed, &forged, &inventory_rules, &loot_rules);

        assert!(replayed.inventory.stacks().is_empty());
        assert!(replayed.claimed_loot_containers.is_empty());
        assert_eq!(replayed.rng_counter, 0);
        Ok(())
    }

    #[test]
    fn root_equip_command_should_replace_the_current_slot_item() -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let first_wand = ContentId::new("academy.item.first-wand")?;
        let second_wand = ContentId::new("academy.item.second-wand")?;
        let mut inventory_rules = InventoryRules::new();
        for item in [&first_wand, &second_wand] {
            inventory_rules
                .insert(
                    item.clone(),
                    InventoryItemRules {
                        slot_cost: 1,
                        stack_limit: None,
                        quest_item: false,
                        equipment_slot: Some(EquipmentSlot::Wand),
                        equipment_requirements: Vec::new(),
                        requires_attunement: false,
                        attunement_requirements: Vec::new(),
                        incompatible_equipment_tags: std::collections::BTreeSet::new(),
                    },
                )
                .expect("wand profiles are valid");
        }
        let mut state = GameState::new(scene);
        state.inventory = Inventory::new(4);
        let first_instance = state
            .inventory
            .add_unique_item(
                first_wand,
                None,
                ItemQuality::Standard,
                None,
                &inventory_rules,
            )
            .expect("first wand fits");
        let second_instance = state
            .inventory
            .add_unique_item(
                second_wand,
                None,
                ItemQuality::Standard,
                None,
                &inventory_rules,
            )
            .expect("second wand fits");
        let mut engine = GameEngine::new_with_inventory_rules(state, 42, inventory_rules);

        engine.dispatch(GameCommand::Item(Box::new(ItemCommand::EquipItem {
            instance: first_instance,
        })));
        let events = engine.dispatch(GameCommand::Item(Box::new(ItemCommand::EquipItem {
            instance: second_instance,
        })));

        assert!(matches!(
            events.as_slice(),
            [GameEvent::Item(event)] if matches!(
                event.as_ref(),
                ItemEvent::ItemEquipped { replaced: Some(instance), .. } if *instance == first_instance
            )
        ));
        assert_eq!(
            engine.state().equipment.equipped_in(EquipmentSlot::Wand),
            Some(second_instance)
        );
        Ok(())
    }

    #[test]
    fn root_unique_item_commands_should_add_and_remove_serializable_instances()
    -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let wand = ContentId::new("academy.item.wand")?;
        let mut inventory_rules = InventoryRules::new();
        inventory_rules
            .insert(
                wand.clone(),
                InventoryItemRules {
                    slot_cost: 1,
                    stack_limit: None,
                    quest_item: false,
                    equipment_slot: Some(EquipmentSlot::Wand),
                    equipment_requirements: Vec::new(),
                    requires_attunement: false,
                    attunement_requirements: Vec::new(),
                    incompatible_equipment_tags: std::collections::BTreeSet::new(),
                },
            )
            .expect("wand profile is valid");
        let mut state = GameState::new(scene);
        state.inventory = Inventory::new(2);
        let mut engine = GameEngine::new_with_inventory_rules(state, 42, inventory_rules);

        let add_events = engine.dispatch(GameCommand::Item(Box::new(ItemCommand::AddUniqueItem {
            definition: wand,
            charges: None,
            quality: ItemQuality::Standard,
            custom_name: None,
        })));
        assert!(matches!(
            add_events.as_slice(),
            [GameEvent::Item(event)] if matches!(
                event.as_ref(),
                ItemEvent::UniqueItemAdded {
                    instance,
                    previous_next_instance_id: 1,
                    current_next_instance_id: 2,
                    ..
                } if instance.instance_id.0 == 1
            )
        ));
        let instance = *engine
            .state()
            .inventory
            .unique_items()
            .keys()
            .next()
            .expect("root command installed the unique wand");

        let remove_events =
            engine.dispatch(GameCommand::Item(Box::new(ItemCommand::RemoveUniqueItem {
                instance,
            })));
        assert!(matches!(
            remove_events.as_slice(),
            [GameEvent::Item(event)] if matches!(
                event.as_ref(),
                ItemEvent::UniqueItemRemoved { instance: removed }
                    if removed.instance_id == instance
            )
        ));
        assert!(engine.state().inventory.unique_items().is_empty());
        assert_eq!(engine.state().inventory.next_instance_id(), 2);
        assert_eq!(engine.state().event_log.len(), 2);
        Ok(())
    }

    #[test]
    fn root_equip_command_should_enforce_level_and_feature_requirements()
    -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let wand = ContentId::new("academy.item.restricted-wand")?;
        let feature = ContentId::new("test.feature.duelist")?;
        let mut inventory_rules = InventoryRules::new();
        inventory_rules
            .insert(
                wand.clone(),
                InventoryItemRules {
                    slot_cost: 1,
                    stack_limit: None,
                    quest_item: false,
                    equipment_slot: Some(EquipmentSlot::Wand),
                    equipment_requirements: vec![
                        RulePredicate::MinimumLevel(2),
                        RulePredicate::HasFeature(feature.clone()),
                    ],
                    requires_attunement: false,
                    attunement_requirements: Vec::new(),
                    incompatible_equipment_tags: std::collections::BTreeSet::new(),
                },
            )
            .expect("wand profile is valid");
        for (level, has_feature, can_equip) in
            [(1, true, false), (2, false, false), (2, true, true)]
        {
            let mut character = CharacterAggregate::new(
                ContentId::new("test.ruleset")?,
                "test-fingerprint".to_owned(),
            );
            character.classes.push(ClassLevel {
                class_id: ContentId::new("test.class.student")?,
                level,
                hit_die: 8,
            });
            if has_feature {
                character.features.insert(feature.clone());
            }
            let mut state = GameState::new(scene.clone());
            state.character = Some(character);
            state.inventory = Inventory::new(2);
            let instance = state
                .inventory
                .add_unique_item(
                    wand.clone(),
                    None,
                    ItemQuality::Standard,
                    None,
                    &inventory_rules,
                )
                .expect("the wand fits");
            let mut engine =
                GameEngine::new_with_inventory_rules(state, 42, inventory_rules.clone());

            let events = engine.dispatch(GameCommand::Item(Box::new(ItemCommand::EquipItem {
                instance,
            })));

            if can_equip {
                assert!(matches!(
                    events.as_slice(),
                    [GameEvent::Item(event)] if matches!(
                        event.as_ref(),
                        ItemEvent::ItemEquipped { .. }
                    )
                ));
                assert_eq!(
                    engine.state().equipment.equipped_in(EquipmentSlot::Wand),
                    Some(instance)
                );
            } else {
                assert!(matches!(
                    events.as_slice(),
                    [GameEvent::Item(event)] if matches!(
                        event.as_ref(),
                        ItemEvent::ItemCommandRejected { .. }
                    )
                ));
                assert_eq!(
                    engine.state().equipment.equipped_in(EquipmentSlot::Wand),
                    None
                );
            }
        }
        Ok(())
    }

    #[test]
    fn equip_event_replay_should_recheck_character_requirements() -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let wand = ContentId::new("academy.item.restricted-wand")?;
        let mut inventory_rules = InventoryRules::new();
        inventory_rules
            .insert(
                wand.clone(),
                InventoryItemRules {
                    slot_cost: 1,
                    stack_limit: None,
                    quest_item: false,
                    equipment_slot: Some(EquipmentSlot::Wand),
                    equipment_requirements: vec![RulePredicate::MinimumLevel(2)],

                    requires_attunement: false,
                    attunement_requirements: Vec::new(),
                    incompatible_equipment_tags: std::collections::BTreeSet::new(),
                },
            )
            .expect("wand profile is valid");
        let mut character = CharacterAggregate::new(
            ContentId::new("test.ruleset")?,
            "test-fingerprint".to_owned(),
        );
        character.classes.push(ClassLevel {
            class_id: ContentId::new("test.class.student")?,
            level: 2,
            hit_die: 8,
        });
        let mut state = GameState::new(scene);
        state.character = Some(character);
        state.inventory = Inventory::new(2);
        let instance = state
            .inventory
            .add_unique_item(wand, None, ItemQuality::Standard, None, &inventory_rules)
            .expect("the wand fits");
        let events = crate::handle_command_with_inventory_rules(
            &state,
            &GameCommand::Item(Box::new(ItemCommand::EquipItem { instance })),
            &inventory_rules,
        );
        assert!(matches!(
            events.as_slice(),
            [GameEvent::Item(event)] if matches!(
                event.as_ref(),
                ItemEvent::ItemEquipped { instance: equipped, .. } if *equipped == instance
            )
        ));

        state
            .character
            .as_mut()
            .expect("character is installed")
            .classes[0]
            .level = 1;
        crate::apply_events_with_inventory_rules(&mut state, &events, &inventory_rules);

        assert_eq!(state.equipment.equipped_in(EquipmentSlot::Wand), None);
        Ok(())
    }

    fn combat_character(hp: i32, first_level_slots: u8) -> PlayerCharacter {
        let mut slots = [SpellSlotState {
            remaining: 0,
            maximum: 0,
        }; 9];
        slots[0] = SpellSlotState {
            remaining: first_level_slots,
            maximum: first_level_slots,
        };
        PlayerCharacter {
            name: "Test Caster".to_owned(),
            pronouns: "they/them".to_owned(),
            level: 1,
            experience: 0,
            abilities: AbilityScores {
                strength: 10,
                dexterity: 10,
                constitution: 10,
                intelligence: 16,
                wisdom: 10,
                charisma: 10,
            },
            background: ContentId::new("test.background").unwrap(),
            casting_style: CastingStyle::Intellect,
            study_interest: ContentId::new("test.study").unwrap(),
            affiliation: ContentId::new("test.affiliation").unwrap(),
            equipment_package: ContentId::new("test.equipment").unwrap(),
            wand: ContentId::new("test.wand").unwrap(),
            companion: ContentId::new("test.companion").unwrap(),
            traits: vec![
                ContentId::new("test.trait.one").unwrap(),
                ContentId::new("test.trait.two").unwrap(),
            ],
            skill_proficiencies: Vec::new(),
            hp,
            spellcasting: SpellcastingState {
                casting_ability: Ability::Intelligence,
                known_cantrips: Vec::new(),
                known_spells: Vec::new(),
                prepared_spells: Vec::new(),
                slots,
            },
        }
    }

    fn duel_setup() -> DuelSetup {
        DuelSetup {
            encounter_id: ContentId::new("test.encounter").unwrap(),
            enemy_name: "Training Shade".to_owned(),
            enemy_hp: 1,
            enemy_ac: 1,
            enemy_attack_bonus: 20,
            enemy_saving_throw_modifiers: std::collections::BTreeMap::new(),
            enemy_damage: DiceRollRequest {
                label: "shade damage".to_owned(),
                dice: vec![DiceGroup { count: 1, sides: 1 }],
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
            },
            escape_dc: 1,
            victory_target: Some(ContentId::new("test.victory").unwrap()),
            escape_target: Some(ContentId::new("test.escape").unwrap()),
            defeat_target: Some(ContentId::new("test.defeat").unwrap()),
            item_name: "Test tonic".to_owned(),
            opponent: None,
            item_heal: 4,
        }
    }

    fn healing_dose_fixture(
        hp: i32,
    ) -> Result<
        (
            GameState,
            InventoryRules,
            RulesetCatalog,
            crate::ItemInstanceId,
        ),
        crate::IdError,
    > {
        let id = ContentId::new("test.item.healing-dose")?;
        let profile = crate::InventoryItemRules {
            slot_cost: 1,
            stack_limit: None,
            quest_item: false,
            equipment_slot: None,
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: std::collections::BTreeSet::new(),
        };
        let mut rules = InventoryRules::default();
        rules.insert(id.clone(), profile.clone()).unwrap();
        let mut state = GameState::new(ContentId::new("test.scene.apothecary")?);
        state.rng_seed = 42;
        state.player_character = Some(combat_character(hp, 1));
        state.inventory = crate::Inventory::new(8);
        let instance = state
            .inventory
            .add_unique_item(id.clone(), None, crate::ItemQuality::Flawed, None, &rules)
            .unwrap();
        let catalog = RulesetCatalog {
            items: vec![crate::ItemDefinition {
                id,
                title: "Healing dose".to_owned(),
                kind: crate::ItemKind::Consumable,
                description: String::new(),
                tags: std::collections::BTreeSet::new(),
                modifiers: std::collections::BTreeMap::new(),
                inventory: Some(profile),
                use_effects: [(
                    crate::ItemQuality::Flawed,
                    crate::ItemUseEffect {
                        healing: vec![DiceGroup { count: 1, sides: 4 }],
                        modifier: 0,
                        scene_status: Some(crate::SceneStatus {
                            id: ContentId::new("test.condition.nauseous")?,
                            title: "Nauseous".to_owned(),
                        }),
                    },
                )]
                .into(),
            }],
            ..RulesetCatalog::default()
        };
        Ok((state, rules, catalog, instance))
    }

    #[test]
    fn healing_dose_caps_hp_replays_and_rejects_an_altered_event() -> Result<(), crate::IdError> {
        let (before, inventory, catalog, instance) = healing_dose_fixture(7)?;
        let loot = LootRules::default();
        let magic = MagicRules::default();
        let mut engine = GameEngine::new_with_magic_rules(
            before.clone(),
            42,
            inventory.clone(),
            catalog.clone(),
            loot.clone(),
            magic.clone(),
        );
        let events = engine.dispatch(GameCommand::Item(Box::new(ItemCommand::UseItem {
            instance,
        })));
        let [GameEvent::Item(item)] = events.as_slice() else {
            panic!("expected a single dose event");
        };
        let ItemEvent::ItemUsed(used) = item.as_ref() else {
            panic!("expected a consumed dose");
        };
        assert_eq!((used.previous_hp, used.current_hp), (7, 8));
        assert_eq!(engine.state().rng_counter, 1);
        assert!(engine.state().inventory.unique_items().is_empty());
        assert_eq!(
            engine
                .state()
                .scene_conditions
                .values()
                .next()
                .map(String::as_str),
            Some("Nauseous")
        );

        let mut replayed = before.clone();
        apply_events_with_magic_rules(&mut replayed, &events, &inventory, &loot, &catalog, &magic);
        assert_eq!(replayed.player_character, engine.state().player_character);
        assert_eq!(replayed.inventory, engine.state().inventory);
        assert_eq!(replayed.scene_conditions, engine.state().scene_conditions);
        assert_eq!(replayed.rng_counter, 1);

        let mut forged = used.clone();
        forged.healing.total += 1;
        let bad_event = GameEvent::Item(Box::new(ItemEvent::ItemUsed(forged)));
        let mut rejected = before.clone();
        apply_events_with_magic_rules(
            &mut rejected,
            &[bad_event],
            &inventory,
            &loot,
            &catalog,
            &magic,
        );
        assert_eq!(rejected, before);
        Ok(())
    }

    #[test]
    fn full_health_dose_rejection_keeps_inventory_and_rng() -> Result<(), crate::IdError> {
        let (state, inventory, catalog, instance) = healing_dose_fixture(8)?;
        let mut engine = GameEngine::new_with_magic_rules(
            state.clone(),
            42,
            inventory,
            catalog,
            LootRules::default(),
            MagicRules::default(),
        );
        let events = engine.dispatch(GameCommand::Item(Box::new(ItemCommand::UseItem {
            instance,
        })));
        assert!(matches!(
            events.as_slice(),
            [GameEvent::Item(event)] if matches!(event.as_ref(), ItemEvent::ItemCommandRejected { reason } if reason.contains("already full"))
        ));
        assert_eq!(engine.state().inventory, state.inventory);
        assert_eq!(engine.state().rng_counter, 0);
        assert!(engine.state().scene_conditions.is_empty());
        Ok(())
    }

    #[test]
    fn duel_dose_replay_requires_the_complete_enemy_turn() -> Result<(), crate::IdError> {
        let (mut state, inventory, catalog, instance) = healing_dose_fixture(2)?;
        state.combat = Some(CombatState::from_setup(duel_setup()));
        let loot = LootRules::default();
        let magic = MagicRules::default();
        let mut engine = GameEngine::new_with_magic_rules(
            state.clone(),
            42,
            inventory.clone(),
            catalog.clone(),
            loot.clone(),
            magic.clone(),
        );
        let events = engine.dispatch(GameCommand::Item(Box::new(ItemCommand::UseItem {
            instance,
        })));
        assert!(
            events
                .iter()
                .any(|event| matches!(event, GameEvent::CombatRoundAdvanced { round: 2 }))
        );
        assert_eq!(engine.state().combat.as_ref().unwrap().round, 2);

        let mut truncated = state.clone();
        apply_events_with_magic_rules(
            &mut truncated,
            &events[..1],
            &inventory,
            &loot,
            &catalog,
            &magic,
        );
        assert_eq!(truncated, state);
        let mut replayed = state;
        apply_events_with_magic_rules(&mut replayed, &events, &inventory, &loot, &catalog, &magic);
        assert_eq!(replayed.player_character, engine.state().player_character);
        assert_eq!(replayed.rng_counter, engine.state().rng_counter);
        assert_eq!(replayed.inventory, engine.state().inventory);
        Ok(())
    }

    #[test]
    fn targeted_exploration_healing_applies_and_replays_atomically() -> Result<(), crate::IdError> {
        let spell_id = ContentId::new("test.spell.mending")?;
        let mut ruleset = spell_catalog(spell_id.clone());
        ruleset.spells[0].level = 0;
        ruleset.spells[0].effects = vec![SpellEffect::Healing {
            dice: vec![DiceGroup { count: 1, sides: 4 }],
        }];
        let mut character = character_with_known_spell(spell_id.clone())?;
        character.spellcasting.slots.clear();
        let mut state = GameState::new(ContentId::new("test.scene.start")?);
        state.character = Some(character);
        state.player_character = Some(combat_character(3, 0));
        let magic_rules = MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fallback magic rules are valid");
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            87,
            InventoryRules::default(),
            ruleset,
            LootRules::default(),
            magic_rules.clone(),
        );
        let before = engine.state().clone();

        let events = engine.dispatch(GameCommand::CastSpellAtTarget {
            spell: spell_id,
            slot_level: None,
            character_level: 1,
            target: CombatTarget::Player,
        });

        assert!(matches!(
            events.first(),
            Some(GameEvent::TargetedSpellCast(_))
        ));
        let hp_after_cast = engine.state().player_character.as_ref().unwrap().hp;
        assert!(
            (4..=7).contains(&hp_after_cast),
            "hp after cast was {hp_after_cast}; events: {events:?}"
        );
        assert_eq!(engine.state().rng_counter, 1);

        let mut replayed = before.clone();
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &engine.ruleset_catalog,
            &magic_rules,
        );
        assert_eq!(
            replayed.player_character.as_ref().unwrap().hp,
            hp_after_cast
        );
        assert_eq!(replayed.rng_counter, engine.state().rng_counter);

        let mut forged = events.clone();
        let Some(GameEvent::TargetedSpellCast(cast)) = forged.first_mut() else {
            unreachable!("successful target cast starts with its cast event");
        };
        let SpellEffectApplication::Healing {
            current_hit_points, ..
        } = &mut cast.applications[0]
        else {
            unreachable!("healing spell records a healing application");
        };
        *current_hit_points = i32::MAX;
        let mut rejected_replay = before;
        apply_events_with_magic_rules(
            &mut rejected_replay,
            &forged,
            &InventoryRules::default(),
            &LootRules::default(),
            &engine.ruleset_catalog,
            &magic_rules,
        );
        assert_eq!(rejected_replay.player_character.as_ref().unwrap().hp, 3);
        assert_eq!(rejected_replay.rng_counter, 0);
        Ok(())
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the test covers successful and rejected Ferula casts plus replay"
    )]
    fn ferula_heals_twice_the_casting_modifier_only_below_half_hp_and_replays()
    -> Result<(), crate::IdError> {
        let spell_id = ContentId::new("test.spell.ferula")?;
        let mut ruleset = spell_catalog(spell_id.clone());
        ruleset.spells[0].title = "Ferula".to_owned();
        ruleset.spells[0].casting.targets = crate::SpellTargets::VisibleCreatureWithin { feet: 30 };
        ruleset.spells[0].effects = vec![SpellEffect::CastingAbilityHealing {
            dice: Vec::new(),
            extra_die_per_slot: None,
            ability_modifier_multiplier: 2,
            target_hp_at_most_percent: Some(50),
        }];
        let mut character = character_with_known_spell(spell_id.clone())?;
        character.spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        let mut state = GameState::new(ContentId::new("test.scene.start")?);
        state.character = Some(character);
        state.player_character = Some(combat_character(2, 1));
        let magic_rules = MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fallback magic rules are valid");
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            87,
            InventoryRules::default(),
            ruleset,
            LootRules::default(),
            magic_rules.clone(),
        );
        let before = engine.state().clone();

        let events = engine.dispatch(GameCommand::CastSpellAtTarget {
            spell: spell_id,
            slot_level: Some(1),
            character_level: 1,
            target: CombatTarget::Player,
        });

        let [
            GameEvent::TargetedSpellCast(cast),
            GameEvent::DiceRolled { roll: tray_roll },
        ] = events.as_slice()
        else {
            panic!("Ferula should resolve with its replayable healing roll: {events:?}");
        };
        assert!(matches!(
            cast.applications.as_slice(),
            [SpellEffectApplication::Healing {
                roll,
                previous_hit_points: 2,
                current_hit_points: 8,
                ..
            }] if roll.request.dice.is_empty()
                && roll.request.modifier == 6
                && roll.total == 6
        ));
        assert!(tray_roll.request.dice.is_empty());
        assert_eq!(tray_roll.total, 6);
        assert_eq!(engine.state().player_character.as_ref().unwrap().hp, 8);
        assert_eq!(
            engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&1]
                .current,
            0
        );
        assert_eq!(engine.state().rng_counter, 0);

        let mut replayed = before.clone();
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &engine.ruleset_catalog,
            &magic_rules,
        );
        assert_eq!(replayed.player_character, engine.state().player_character);
        assert_eq!(replayed.character, engine.state().character);
        assert_eq!(replayed.rng_counter, engine.state().rng_counter);

        let mut too_healthy = before;
        too_healthy.player_character.as_mut().unwrap().hp = 5;
        let mut rejected_engine = GameEngine::new_with_magic_rules(
            too_healthy.clone(),
            87,
            InventoryRules::default(),
            engine.ruleset_catalog.clone(),
            LootRules::default(),
            magic_rules,
        );
        let rejected = rejected_engine.dispatch(GameCommand::CastSpellAtTarget {
            spell: ContentId::new("test.spell.ferula")?,
            slot_level: Some(1),
            character_level: 1,
            target: CombatTarget::Player,
        });

        assert!(matches!(
            rejected.as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_eq!(
            rejected_engine.state().player_character,
            too_healthy.player_character
        );
        assert_eq!(rejected_engine.state().character, too_healthy.character);
        assert_eq!(rejected_engine.state().rng_counter, too_healthy.rng_counter);
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the test checks the jinx attack, response disadvantage, expiry, and replay"
    )]
    #[test]
    fn targeted_duel_cast_applies_damage_conditions_and_spell_slot() -> Result<(), crate::IdError> {
        let spell_id = ContentId::new("test.spell.stupefy")?;
        let condition = ContentId::new("test.condition.stunned")?;
        let mut ruleset = spell_catalog(spell_id.clone());
        ruleset.conditions.push(crate::ConditionDefinition {
            id: condition.clone(),
            title: "Furnunculus".to_owned(),
            description: "The target has disadvantage on its next attack.".to_owned(),
            prevents_actions: false,
            attack_rolls_against: None,
            attack_rolls_by: Some(RollMode::Disadvantage),
            auto_fail_saves: Vec::new(),
        });
        ruleset.spells[0].title = "Furnunculus".to_owned();
        ruleset.spells[0].casting.targets = crate::SpellTargets::OpponentWithin { feet: 60 };
        ruleset.spells[0].effects = vec![SpellEffect::RangedSpellAttack {
            on_hit: vec![
                SpellEffect::Damage {
                    double_damage_to_magic_resistance: false,
                    dice: vec![DiceGroup { count: 1, sides: 4 }],
                    damage_type: ContentId::new("test.damage.psychic")?,
                },
                SpellEffect::ApplyCondition {
                    condition,
                    rounds: 1,
                    ends_on_save: None,
                },
            ],
            on_hit_cantrip_scaling: Vec::new(),
            on_hit_upcast: Vec::new(),
            additional_attacks_upcast: Vec::new(),
        }];
        let mut character = character_with_known_spell(spell_id.clone())?;
        character.spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        let mut setup = duel_setup();
        setup.enemy_hp = 100;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(crate::DuelOpponent {
            visible: true,
            kind: crate::DuelCreatureKind::Living,
            distance_feet: 60,
            magical_resistance: false,
        });
        let mut state = GameState::new(ContentId::new("test.scene.start")?);
        state.character = Some(character);
        state.player_character = Some(combat_character(8, 1));
        state.combat = Some(CombatState::from_setup(setup));
        let magic_rules = MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fallback magic rules are valid");
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset,
            LootRules::default(),
            magic_rules.clone(),
        );
        let before = engine.state().clone();

        let events = engine.dispatch(GameCommand::CastSpellAtTarget {
            spell: spell_id,
            slot_level: Some(1),
            character_level: 1,
            target: CombatTarget::Enemy,
        });

        assert!(matches!(
            events.first(),
            Some(GameEvent::TargetedSpellCast(_))
        ));
        let combat = engine.state().combat.as_ref().unwrap();
        assert!((96..=99).contains(&combat.enemy_hp));
        assert!(
            combat.conditions.is_empty(),
            "the one-round jinx expires after the opponent's response"
        );
        assert!(events.iter().any(|event| matches!(
            event,
            GameEvent::DiceRolled { roll }
                if roll.request.label == "Training Shade attack"
                    && roll.request.mode == RollMode::Disadvantage
        )));
        assert_eq!(
            engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&1]
                .current,
            0
        );
        assert_eq!(engine.state().rng_counter, 4);

        let mut replayed = before;
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &engine.ruleset_catalog,
            &magic_rules,
        );
        assert_eq!(replayed.combat, engine.state().combat);
        assert_eq!(replayed.rng_counter, engine.state().rng_counter);
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the test covers Conjunctivia damage, upcasting, saves, resistance, and replay"
    )]
    #[test]
    fn conjunctivia_doubles_damage_blinds_and_resolves_its_end_turn_save()
    -> Result<(), crate::IdError> {
        fn conjunctivia_engine(
            seed: u64,
            magical_resistance: bool,
            constitution_save_modifier: Option<i8>,
        ) -> GameEngine {
            let spell_id = ContentId::new("test.spell.conjunctivia").unwrap();
            let condition_id = ContentId::new("test.condition.conjunctivia").unwrap();
            let constitution = ContentId::new("test.ability.constitution").unwrap();
            let mut ruleset = spell_catalog(spell_id.clone());
            ruleset.conditions.push(crate::ConditionDefinition {
                id: condition_id.clone(),
                title: "Blinded (Conjunctivia)".to_owned(),
                description: "The target has disadvantage on its attacks.".to_owned(),
                prevents_actions: false,
                attack_rolls_against: Some(RollMode::Advantage),
                attack_rolls_by: Some(RollMode::Disadvantage),
                auto_fail_saves: Vec::new(),
            });
            let spell = ruleset.spells.first_mut().unwrap();
            spell.title = "Conjunctivia".to_owned();
            spell.level = 3;
            spell.casting.targets = crate::SpellTargets::OpponentWithin { feet: 90 };
            spell.effects = vec![SpellEffect::RangedSpellAttack {
                on_hit: vec![
                    SpellEffect::Damage {
                        dice: vec![DiceGroup { count: 4, sides: 8 }],
                        damage_type: ContentId::new("test.damage.necrotic").unwrap(),
                        double_damage_to_magic_resistance: true,
                    },
                    SpellEffect::ApplyCondition {
                        condition: condition_id,
                        rounds: 10,
                        ends_on_save: Some(constitution.clone()),
                    },
                ],
                on_hit_cantrip_scaling: Vec::new(),
                on_hit_upcast: (4..=9)
                    .map(|slot_level| crate::SpellUpcastStep {
                        slot_level,
                        additional_effects: vec![SpellEffect::Damage {
                            dice: vec![DiceGroup { count: 1, sides: 8 }],
                            damage_type: ContentId::new("test.damage.necrotic").unwrap(),
                            double_damage_to_magic_resistance: true,
                        }],
                    })
                    .collect(),
                additional_attacks_upcast: Vec::new(),
            }];

            let mut character = character_with_known_spell(spell_id).unwrap();
            for level in [3, 4] {
                character.spellcasting.slots.insert(
                    level,
                    CharacterResource {
                        current: 1,
                        maximum: 1,
                    },
                );
            }
            let mut setup = duel_setup();
            setup.enemy_hp = 1_000;
            setup.enemy_ac = 1;
            setup.enemy_attack_bonus = -20;
            setup.victory_target = None;
            if let Some(modifier) = constitution_save_modifier {
                setup
                    .enemy_saving_throw_modifiers
                    .insert(constitution, modifier);
            }
            setup.opponent = Some(crate::DuelOpponent {
                visible: true,
                kind: crate::DuelCreatureKind::Living,
                distance_feet: 90,
                magical_resistance,
            });
            let mut state = GameState::new(ContentId::new("test.scene.duel").unwrap());
            state.character = Some(character);
            state.player_character = Some(combat_character(30, 1));
            state.combat = Some(CombatState::from_setup(setup));
            GameEngine::new_with_magic_rules(
                state,
                seed,
                InventoryRules::default(),
                ruleset,
                LootRules::default(),
                MagicRules::new(9, SpellPreparation::KnownSpells)
                    .expect("fallback magic rules are valid"),
            )
        }

        fn cast(engine: &mut GameEngine, slot_level: u8) -> Vec<GameEvent> {
            engine.dispatch(GameCommand::CastSpellAtTarget {
                spell: ContentId::new("test.spell.conjunctivia").unwrap(),
                slot_level: Some(slot_level),
                character_level: 4,
                target: CombatTarget::Enemy,
            })
        }

        fn hit_application(events: &[GameEvent]) -> Option<&crate::TargetedSpellCast> {
            let cast = events.iter().find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast.as_ref()),
                _ => None,
            })?;
            matches!(
                cast.applications.first(),
                Some(SpellEffectApplication::RangedSpellAttack { hit: true, .. })
            )
            .then_some(cast)
        }

        let seed = (0..256)
            .find(|seed| {
                let mut engine = conjunctivia_engine(*seed, false, Some(-20));
                hit_application(&cast(&mut engine, 4)).is_some()
            })
            .expect("a seed should produce a Conjunctivia hit");
        let mut plain = conjunctivia_engine(seed, false, Some(-20));
        let before = plain.state().clone();
        let plain_events = cast(&mut plain, 4);
        let plain_cast = hit_application(&plain_events).expect("the chosen seed hits");
        let Some(SpellEffectApplication::RangedSpellAttack { on_hit, .. }) =
            plain_cast.applications.first()
        else {
            unreachable!("the targeted spell has a ranged attack application")
        };
        assert!(matches!(
            &on_hit[0],
            SpellEffectApplication::Damage { roll, damage_multiplier: 1, .. }
                if roll.request.dice == [DiceGroup { count: 4, sides: 8 }]
        ));
        assert!(matches!(
            &on_hit[1],
            SpellEffectApplication::ConditionsChanged { current, .. }
                if current.iter().any(|active| {
                    active.condition == ContentId::new("test.condition.conjunctivia").unwrap()
                        && active.rounds_remaining == 10
                        && active.save_dc.is_some()
                        && active.ends_on_save.as_ref()
                            == Some(&ContentId::new("test.ability.constitution").unwrap())
                })
        ));
        assert!(plain_events.iter().any(|event| matches!(
            event,
            GameEvent::DiceRolled { roll }
                if roll.request.label == "Training Shade attack"
                    && roll.request.mode == RollMode::Disadvantage
        )));
        assert!(plain_events.iter().any(|event| matches!(
            event,
            GameEvent::CombatConditionSaveResolved { success: false, .. }
        )));
        let condition_id = ContentId::new("test.condition.conjunctivia")?;
        let active = plain
            .state()
            .combat
            .as_ref()
            .unwrap()
            .conditions
            .iter()
            .find(|active| active.condition == condition_id)
            .expect("the failed save leaves blindness active");
        assert_eq!(active.rounds_remaining, 9);
        assert_eq!(active.save_dc, Some(13));
        let ordinary_damage = 1_000 - plain.state().combat.as_ref().unwrap().enemy_hp;
        assert_eq!(
            plain.state().character.as_ref().unwrap().spellcasting.slots[&4].current,
            0
        );

        let failed_save_roll = plain_events
            .iter()
            .find_map(|event| match event {
                GameEvent::CombatConditionSaveResolved { roll, .. } => Some(roll.clone()),
                _ => None,
            })
            .expect("the opponent's turn records an end-of-turn save");
        let mut forged_replay = plain.state().clone();
        apply_events_with_magic_rules(
            &mut forged_replay,
            &[GameEvent::CombatConditionSaveResolved {
                target: CombatTarget::Enemy,
                condition: condition_id.clone(),
                roll: failed_save_roll,
                dc: 13,
                success: true,
            }],
            &InventoryRules::default(),
            &LootRules::default(),
            &plain.ruleset_catalog,
            &plain.magic_rules,
        );
        assert!(
            forged_replay
                .combat
                .as_ref()
                .unwrap()
                .conditions
                .iter()
                .any(|active| active.condition == condition_id)
        );

        let mut replayed = before;
        apply_events_with_magic_rules(
            &mut replayed,
            &plain_events,
            &InventoryRules::default(),
            &LootRules::default(),
            &plain.ruleset_catalog,
            &plain.magic_rules,
        );
        assert_eq!(replayed.combat, plain.state().combat);
        assert_eq!(replayed.character, plain.state().character);
        assert_eq!(replayed.rng_counter, plain.state().rng_counter);

        let follow_up = plain.dispatch(GameCommand::CombatAction {
            action: crate::CombatAction::CastCantrip,
        });
        assert!(follow_up.iter().any(|event| matches!(
            event,
            GameEvent::DiceRolled { roll }
                if roll.request.label == "Training Shade attack"
                    && roll.request.mode == RollMode::Advantage
        )));
        assert!(follow_up.iter().any(|event| matches!(
            event,
            GameEvent::DiceRolled { roll }
                if roll.request.label == "Training Shade attack"
                    && roll.request.mode == RollMode::Disadvantage
        )));

        let mut resistant = conjunctivia_engine(seed, true, Some(-20));
        let resistant_events = cast(&mut resistant, 4);
        let resistant_cast = hit_application(&resistant_events).expect("the same seed hits");
        let Some(SpellEffectApplication::RangedSpellAttack { on_hit, .. }) =
            resistant_cast.applications.first()
        else {
            unreachable!("the targeted spell has a ranged attack application")
        };
        assert!(matches!(
            &on_hit[0],
            SpellEffectApplication::Damage {
                damage_multiplier: 2,
                ..
            }
        ));
        let vulnerable_damage = 1_000 - resistant.state().combat.as_ref().unwrap().enemy_hp;
        assert_eq!(vulnerable_damage, ordinary_damage * 2);

        let mut saved = conjunctivia_engine(seed, false, Some(20));
        let saved_events = cast(&mut saved, 3);
        assert!(saved_events.iter().any(|event| matches!(
            event,
            GameEvent::CombatConditionSaveResolved { success: true, .. }
        )));
        assert!(
            saved
                .state()
                .combat
                .as_ref()
                .unwrap()
                .conditions
                .iter()
                .all(|active| active.condition != condition_id)
        );

        let mut missing_save = conjunctivia_engine(seed, false, None);
        let unchanged = missing_save.state().clone();
        let rejected = cast(&mut missing_save, 3);
        assert!(matches!(
            rejected.as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_eq!(missing_save.state().character, unchanged.character);
        assert_eq!(
            missing_save.state().player_character,
            unchanged.player_character
        );
        assert_eq!(missing_save.state().combat, unchanged.combat);
        assert_eq!(missing_save.state().rng_counter, unchanged.rng_counter);
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the test checks independent arrows, modifier damage, slot use, and replay"
    )]
    #[test]
    fn sagittario_upcast_resolves_independent_arrows_and_replays() -> Result<(), crate::IdError> {
        let spell_id = ContentId::new("test.spell.sagittario")?;
        let mut ruleset = spell_catalog(spell_id.clone());
        let spell = ruleset.spells.first_mut().unwrap();
        spell.title = "Sagittario".to_owned();
        spell.casting.targets = crate::SpellTargets::OpponentWithin { feet: 150 };
        spell.effects = vec![SpellEffect::RangedSpellAttack {
            on_hit: vec![SpellEffect::CastingAbilityDamage {
                dice: vec![DiceGroup { count: 1, sides: 8 }],
                damage_type: ContentId::new("test.damage.piercing")?,
                ability_modifier_multiplier: 1,
                double_damage_to_magic_resistance: false,
            }],
            on_hit_cantrip_scaling: Vec::new(),
            on_hit_upcast: Vec::new(),
            additional_attacks_upcast: (2..=9)
                .map(|slot_level| crate::SpellAttackUpcastStep {
                    slot_level,
                    additional_attacks: 1,
                })
                .collect(),
        }];

        let mut character = character_with_known_spell(spell_id.clone())?;
        for slot_level in [1, 2] {
            character.spellcasting.slots.insert(
                slot_level,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            );
        }
        let mut setup = duel_setup();
        setup.enemy_hp = 1_000;
        setup.enemy_ac = 0;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(crate::DuelOpponent {
            visible: true,
            kind: crate::DuelCreatureKind::Living,
            distance_feet: 150,
            magical_resistance: false,
        });
        let mut state = GameState::new(ContentId::new("test.scene.duel")?);
        state.character = Some(character);
        state.player_character = Some(combat_character(100, 1));
        state.combat = Some(CombatState::from_setup(setup));
        let magic_rules = MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fallback magic rules are valid");
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset,
            LootRules::default(),
            magic_rules.clone(),
        );
        let before = engine.state().clone();

        let events = engine.dispatch(GameCommand::CastSpellAtTarget {
            spell: spell_id,
            slot_level: Some(2),
            character_level: 1,
            target: CombatTarget::Enemy,
        });
        let cast = events
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("Sagittario should emit a targeted cast event");
        let resolution = cast
            .magic_events
            .iter()
            .find_map(|event| match event {
                MagicEvent::SpellCastResolved { resolution } => Some(resolution),
                _ => None,
            })
            .expect("the cast should record its resolved effects");
        assert_eq!(resolution.slot_level, Some(2));
        assert_eq!(resolution.effects.len(), 2);
        for effect in &resolution.effects {
            let SpellEffect::RangedSpellAttack {
                on_hit,
                additional_attacks_upcast,
                ..
            } = effect
            else {
                panic!("each arrow should be its own ranged spell attack")
            };
            assert!(additional_attacks_upcast.is_empty());
            assert!(matches!(
                on_hit.as_slice(),
                [SpellEffect::CastingAbilityDamage {
                    dice,
                    ability_modifier_multiplier: 1,
                    ..
                }] if dice == &[DiceGroup { count: 1, sides: 8 }]
            ));
        }
        assert_eq!(cast.applications.len(), 2);
        let mut total_damage = 0;
        for application in &cast.applications {
            let SpellEffectApplication::RangedSpellAttack {
                hit: true, on_hit, ..
            } = application
            else {
                panic!("both independent arrows should hit the low-AC opponent")
            };
            let [SpellEffectApplication::Damage { roll, .. }] = on_hit.as_slice() else {
                panic!("each successful arrow should record its own damage roll")
            };
            assert_eq!(roll.request.modifier, 3);
            assert!(roll.request.dice.iter().all(|group| group.sides == 8));
            assert!(
                (1..=2).contains(
                    &roll
                        .request
                        .dice
                        .iter()
                        .map(|group| group.count)
                        .sum::<u8>()
                )
            );
            total_damage += i32::from(roll.total);
        }
        assert_eq!(
            engine.state().combat.as_ref().unwrap().enemy_hp,
            1_000 - total_damage
        );
        assert_eq!(
            engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&2]
                .current,
            0
        );

        let mut replayed = before;
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &engine.ruleset_catalog,
            &magic_rules,
        );
        assert_eq!(replayed.combat, engine.state().combat);
        assert_eq!(replayed.character, engine.state().character);
        assert_eq!(replayed.rng_counter, engine.state().rng_counter);
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the test checks save outcomes, half damage, rejection, and replay together"
    )]
    #[test]
    fn targeted_saving_throw_upcast_damage_is_halved_as_one_roll_and_replays()
    -> Result<(), crate::IdError> {
        fn deprimo_engine(seed: u64) -> GameEngine {
            let spell_id = ContentId::new("test.spell.deprimo").unwrap();
            let mut ruleset = spell_catalog(spell_id.clone());
            let spell = ruleset.spells.first_mut().unwrap();
            spell.title = "Deprimo".to_owned();
            spell.level = 3;
            spell.casting.targets = crate::SpellTargets::VisibleCreatureWithin { feet: 120 };
            let strength = ContentId::new("test.ability.strength").unwrap();
            let damage = SpellEffect::Damage {
                double_damage_to_magic_resistance: false,
                dice: vec![DiceGroup { count: 5, sides: 8 }],
                damage_type: ContentId::new("test.damage.bludgeoning").unwrap(),
            };
            spell.effects = vec![SpellEffect::SavingThrow {
                ability: strength.clone(),
                on_success: vec![damage.clone()],
                on_failure: vec![damage],
                half_damage_on_success: true,
                upcast: vec![crate::SpellUpcastStep {
                    slot_level: 4,
                    additional_effects: vec![SpellEffect::Damage {
                        double_damage_to_magic_resistance: false,
                        dice: vec![DiceGroup { count: 1, sides: 8 }],
                        damage_type: ContentId::new("test.damage.bludgeoning").unwrap(),
                    }],
                }],
            }];

            let mut character = character_with_known_spell(spell_id).unwrap();
            character.spellcasting.slots.insert(
                4,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            );
            let mut setup = duel_setup();
            setup.enemy_hp = 100;
            setup.enemy_attack_bonus = -20;
            setup.victory_target = None;
            setup.enemy_saving_throw_modifiers.insert(strength, 0);
            setup.opponent = Some(crate::DuelOpponent {
                visible: true,
                kind: crate::DuelCreatureKind::Living,
                distance_feet: 120,
                magical_resistance: false,
            });
            let mut state = GameState::new(ContentId::new("test.scene.duel").unwrap());
            state.character = Some(character);
            state.player_character = Some(combat_character(30, 1));
            state.combat = Some(CombatState::from_setup(setup));
            GameEngine::new_with_magic_rules(
                state,
                seed,
                InventoryRules::default(),
                ruleset,
                LootRules::default(),
                MagicRules::new(9, SpellPreparation::KnownSpells).unwrap(),
            )
        }

        let spell_id = ContentId::new("test.spell.deprimo")?;
        for desired_success in [false, true] {
            let resolved = (0..256).find_map(|seed| {
                let mut engine = deprimo_engine(seed);
                let before = engine.state().clone();
                let events = engine.dispatch(GameCommand::CastSpellAtTarget {
                    spell: spell_id.clone(),
                    slot_level: Some(4),
                    character_level: 4,
                    target: CombatTarget::Enemy,
                });
                let success = events.iter().find_map(|event| match event {
                    GameEvent::TargetedSpellCast(cast) => match cast.applications.first() {
                        Some(SpellEffectApplication::SavingThrow { success, .. }) => Some(*success),
                        _ => None,
                    },
                    _ => None,
                });
                (success == Some(desired_success)).then(|| {
                    (
                        before,
                        events,
                        engine.state().clone(),
                        engine.ruleset_catalog.clone(),
                    )
                })
            });
            let (before, events, after, ruleset) =
                resolved.expect("a seeded d20 roll should produce each save outcome");
            let cast = events
                .iter()
                .find_map(|event| match event {
                    GameEvent::TargetedSpellCast(cast) => Some(cast),
                    _ => None,
                })
                .expect("the targeted cast event should be recorded");
            let [
                SpellEffectApplication::SavingThrow {
                    success, effects, ..
                },
            ] = cast.applications.as_slice()
            else {
                panic!("Deprimo should record one saving throw")
            };
            let [
                SpellEffectApplication::Damage {
                    roll,
                    current_hit_points,
                    half_damage,
                    ..
                },
            ] = effects.as_slice()
            else {
                panic!("Deprimo should roll its base and upcast damage together")
            };
            assert_eq!(*success, desired_success);
            assert_eq!(*half_damage, desired_success);
            let damage = if desired_success {
                i32::from(roll.total) / 2
            } else {
                i32::from(roll.total)
            };
            assert_eq!(*current_hit_points, 100 - damage);

            let mut replayed = before;
            apply_events_with_magic_rules(
                &mut replayed,
                &events,
                &InventoryRules::default(),
                &LootRules::default(),
                &ruleset,
                &MagicRules::new(9, SpellPreparation::KnownSpells).unwrap(),
            );
            assert_eq!(replayed.combat, after.combat);
            assert_eq!(replayed.rng_counter, after.rng_counter);
        }
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the test checks save outcomes, half damage, rejection, and replay together"
    )]
    #[test]
    fn targeted_saving_throw_halves_damage_on_success_and_replays() -> Result<(), crate::IdError> {
        fn diffindo_engine(seed: u64, configure_save: bool) -> GameEngine {
            let spell_id = ContentId::new("test.spell.diffindo").unwrap();
            let mut ruleset = spell_catalog(spell_id.clone());
            let spell = ruleset.spells.first_mut().unwrap();
            spell.title = "Diffindo".to_owned();
            spell.casting.targets = crate::SpellTargets::VisibleCreatureWithin { feet: 30 };
            let dexterity = ContentId::new("test.ability.dexterity").unwrap();
            let damage = SpellEffect::Damage {
                double_damage_to_magic_resistance: false,
                dice: vec![DiceGroup { count: 4, sides: 4 }],
                damage_type: ContentId::new("test.damage.slashing").unwrap(),
            };
            spell.effects = vec![SpellEffect::SavingThrow {
                ability: dexterity.clone(),
                on_success: vec![damage.clone()],
                on_failure: vec![damage],
                half_damage_on_success: true,
                upcast: Vec::new(),
            }];

            let mut character = character_with_known_spell(spell_id).unwrap();
            character.spellcasting.slots.insert(
                1,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            );
            let mut setup = duel_setup();
            setup.enemy_hp = 100;
            setup.enemy_attack_bonus = -20;
            setup.victory_target = None;
            setup.opponent = Some(crate::DuelOpponent {
                visible: true,
                kind: crate::DuelCreatureKind::Living,
                distance_feet: 30,
                magical_resistance: false,
            });
            if configure_save {
                setup.enemy_saving_throw_modifiers.insert(dexterity, 0);
            }
            let mut state = GameState::new(ContentId::new("test.scene.duel").unwrap());
            state.character = Some(character);
            state.player_character = Some(combat_character(30, 1));
            state.combat = Some(CombatState::from_setup(setup));
            GameEngine::new_with_magic_rules(
                state,
                seed,
                InventoryRules::default(),
                ruleset,
                LootRules::default(),
                MagicRules::new(9, SpellPreparation::KnownSpells).unwrap(),
            )
        }

        let spell_id = ContentId::new("test.spell.diffindo")?;
        let mut resolved_outcomes = Vec::new();
        for desired_success in [false, true] {
            let resolved = (0..256).find_map(|seed| {
                let mut engine = diffindo_engine(seed, true);
                let before = engine.state().clone();
                let events = engine.dispatch(GameCommand::CastSpellAtTarget {
                    spell: spell_id.clone(),
                    slot_level: Some(1),
                    character_level: 1,
                    target: CombatTarget::Enemy,
                });
                let save_result = events.iter().find_map(|event| match event {
                    GameEvent::TargetedSpellCast(cast) => match cast.applications.first() {
                        Some(SpellEffectApplication::SavingThrow { success, .. }) => Some(*success),
                        _ => None,
                    },
                    _ => None,
                });
                (save_result == Some(desired_success)).then(|| {
                    (
                        before,
                        events,
                        engine.state().clone(),
                        engine.ruleset_catalog.clone(),
                    )
                })
            });
            let (before, events, after, ruleset) =
                resolved.expect("a seeded d20 roll should produce each save outcome");
            let cast = events
                .iter()
                .find_map(|event| match event {
                    GameEvent::TargetedSpellCast(cast) => Some(cast),
                    _ => None,
                })
                .expect("the targeted cast event should be recorded");
            let [
                SpellEffectApplication::SavingThrow {
                    roll: save_roll,
                    dc,
                    success,
                    effects,
                    ..
                },
            ] = cast.applications.as_slice()
            else {
                panic!("Diffindo should record its save outcome: {cast:?}");
            };
            let [
                SpellEffectApplication::Damage {
                    roll: damage_roll,
                    previous_hit_points,
                    current_hit_points,
                    half_damage,
                    ..
                },
            ] = effects.as_slice()
            else {
                panic!("Diffindo should record one damage effect: {effects:?}");
            };
            assert_eq!(*dc, 13);
            assert_eq!(*success, desired_success);
            assert_eq!(*half_damage, desired_success);
            assert_eq!(*previous_hit_points, 100);
            let damage = if desired_success {
                i32::from(damage_roll.total) / 2
            } else {
                i32::from(damage_roll.total)
            };
            assert_eq!(*current_hit_points, 100 - damage);
            assert!(events.iter().any(|event| matches!(
                event,
                GameEvent::DiceRolled { roll }
                    if roll.as_ref() == save_roll
            )));

            let mut replayed = before.clone();
            apply_events_with_magic_rules(
                &mut replayed,
                &events,
                &InventoryRules::default(),
                &LootRules::default(),
                &ruleset,
                &MagicRules::new(9, SpellPreparation::KnownSpells).unwrap(),
            );
            assert_eq!(replayed.combat, after.combat);
            assert_eq!(replayed.character, after.character);
            assert_eq!(replayed.rng_counter, after.rng_counter);

            if desired_success {
                let mut forged = events.clone();
                if let GameEvent::TargetedSpellCast(cast) = &mut forged[0]
                    && let SpellEffectApplication::SavingThrow { dc, .. } =
                        &mut cast.applications[0]
                {
                    *dc = dc.saturating_add(1);
                }
                let mut rejected = before;
                apply_events_with_magic_rules(
                    &mut rejected,
                    &forged,
                    &InventoryRules::default(),
                    &LootRules::default(),
                    &ruleset,
                    &MagicRules::new(9, SpellPreparation::KnownSpells).unwrap(),
                );
                assert_eq!(rejected.combat.unwrap().enemy_hp, 100);
                assert_eq!(rejected.rng_counter, 0);
            }
            resolved_outcomes.push(after);
        }

        let mut missing_save = diffindo_engine(42, false);
        let events = missing_save.dispatch(GameCommand::CastSpellAtTarget {
            spell: spell_id,
            slot_level: Some(1),
            character_level: 1,
            target: CombatTarget::Enemy,
        });
        assert!(matches!(
            events.as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_eq!(missing_save.state().rng_counter, 0);
        assert_eq!(
            missing_save
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&1]
                .current,
            1
        );
        assert_eq!(missing_save.state().combat.as_ref().unwrap().enemy_hp, 100);
        assert_eq!(resolved_outcomes.len(), 2);
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the test checks scaled ranged damage, dice, and deterministic replay together"
    )]
    #[test]
    fn ranged_cantrip_scaling_adds_damage_to_one_attack_and_replays() -> Result<(), crate::IdError>
    {
        fn bombarda_engine(seed: u64) -> GameEngine {
            let spell_id = ContentId::new("test.spell.bombarda").unwrap();
            let mut ruleset = spell_catalog(spell_id.clone());
            let spell = ruleset.spells.first_mut().unwrap();
            spell.level = 0;
            spell.title = "Bombarda".to_owned();
            spell.casting = crate::SpellCasting {
                targets: crate::SpellTargets::OpponentWithin { feet: 60 },
                ..crate::SpellCasting::default()
            };
            let damage = SpellEffect::Damage {
                double_damage_to_magic_resistance: false,
                dice: vec![DiceGroup {
                    count: 1,
                    sides: 10,
                }],
                damage_type: ContentId::new("ww.damage.bludgeoning").unwrap(),
            };
            spell.effects = vec![SpellEffect::RangedSpellAttack {
                on_hit: vec![damage.clone()],
                on_hit_cantrip_scaling: [5, 11, 17]
                    .into_iter()
                    .map(|character_level| crate::CantripScale {
                        character_level,
                        additional_effects: vec![damage.clone()],
                    })
                    .collect(),
                on_hit_upcast: Vec::new(),
                additional_attacks_upcast: Vec::new(),
            }];

            let character = character_with_known_spell(spell_id).unwrap();
            let mut setup = duel_setup();
            setup.enemy_hp = 1_000;
            setup.enemy_ac = 1;
            setup.enemy_attack_bonus = -20;
            setup.victory_target = None;
            setup.opponent = Some(crate::DuelOpponent {
                visible: true,
                kind: crate::DuelCreatureKind::Living,
                distance_feet: 60,
                magical_resistance: false,
            });
            let mut state = GameState::new(ContentId::new("test.scene.duel").unwrap());
            state.character = Some(character);
            state.player_character = Some(combat_character(30, 1));
            state.combat = Some(CombatState::from_setup(setup));
            GameEngine::new_with_magic_rules(
                state,
                seed,
                InventoryRules::default(),
                ruleset,
                LootRules::default(),
                MagicRules::new(9, SpellPreparation::KnownSpells).unwrap(),
            )
        }

        let mut hit_case = None;
        for seed in 0..128 {
            let mut engine = bombarda_engine(seed);
            let before = engine.state().clone();
            let events = engine.dispatch(GameCommand::CastSpellAtTarget {
                spell: ContentId::new("test.spell.bombarda")?,
                slot_level: None,
                character_level: 17,
                target: CombatTarget::Enemy,
            });
            if events.iter().any(|event| {
                matches!(
                    event,
                    GameEvent::TargetedSpellCast(cast)
                        if matches!(cast.applications.first(),
                            Some(SpellEffectApplication::RangedSpellAttack { hit: true, .. }))
                )
            }) {
                hit_case = Some((
                    before,
                    events,
                    engine.state().clone(),
                    engine.ruleset_catalog.clone(),
                ));
                break;
            }
        }
        let (before, events, after, ruleset) = hit_case.expect("a seeded attack should hit");
        let cast = events
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("the cast event should be recorded");
        assert!(matches!(
            cast.magic_events.as_slice(),
            [MagicEvent::SpellCastResolved { resolution }]
                if matches!(resolution.effects.as_slice(),
                    [SpellEffect::RangedSpellAttack { on_hit, .. }] if on_hit.len() == 4)
        ));
        let [
            SpellEffectApplication::RangedSpellAttack {
                hit: true, on_hit, ..
            },
        ] = cast.applications.as_slice()
        else {
            panic!("Bombarda should resolve one successful ranged attack")
        };
        assert_eq!(on_hit.len(), 4, "Bombarda should deal four cantrip dice");
        let critical = match &cast.applications[0] {
            SpellEffectApplication::RangedSpellAttack { roll, .. } => roll
                .dice
                .iter()
                .any(|die| die.kept && die.sides == 20 && die.value == 20),
            _ => false,
        };
        let expected_dice = if critical { 8 } else { 4 };
        let damage_rolls = on_hit
            .iter()
            .map(|application| match application {
                SpellEffectApplication::Damage { roll, .. } => roll,
                _ => panic!("Bombarda on-hit effects should only deal damage"),
            })
            .collect::<Vec<_>>();
        assert_eq!(damage_rolls.len(), 4);
        assert_eq!(
            damage_rolls
                .iter()
                .flat_map(|roll| &roll.request.dice)
                .map(|group| group.count)
                .sum::<u8>(),
            expected_dice
        );
        let total_damage = damage_rolls
            .iter()
            .map(|roll| i32::from(roll.total))
            .sum::<i32>();
        let SpellEffectApplication::Damage {
            previous_hit_points,
            ..
        } = on_hit.first().expect("the first hit deals damage")
        else {
            unreachable!("the first effect is damage")
        };
        let SpellEffectApplication::Damage {
            current_hit_points, ..
        } = on_hit.last().expect("the last hit deals damage")
        else {
            unreachable!("the last effect is damage")
        };
        assert_eq!(*previous_hit_points - total_damage, *current_hit_points);
        assert_eq!(after.combat.as_ref().unwrap().enemy_hp, *current_hit_points);
        assert!(
            after
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots
                .is_empty()
        );

        let mut replayed = before;
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &MagicRules::new(9, SpellPreparation::KnownSpells).unwrap(),
        );
        assert_eq!(replayed.combat, after.combat);
        assert_eq!(replayed.rng_counter, after.rng_counter);
        Ok(())
    }

    #[test]
    fn petrificus_totalus_applies_conditions_and_forces_strength_and_dexterity_saves_to_fail() {
        let mut hit_case = None;
        for seed in 0..512 {
            let mut engine = petrificus_engine(seed, crate::DuelCreatureKind::Living);
            let before = engine.state().clone();
            let events = engine.dispatch(GameCommand::CastSpellAtTarget {
                spell: ContentId::new("test.spell.petrificus-totalus").unwrap(),
                slot_level: Some(1),
                character_level: 1,
                target: CombatTarget::Enemy,
            });
            let hit = events.iter().find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => match cast.applications.first() {
                    Some(SpellEffectApplication::RangedSpellAttack { hit, .. }) => Some(*hit),
                    _ => None,
                },
                _ => None,
            });
            if hit == Some(true) {
                hit_case = Some((engine, before, events));
                break;
            }
        }
        let (mut engine, before, petrificus_events) =
            hit_case.expect("a seeded ranged spell attack should hit the low-AC target");
        let conditions = &engine.state().combat.as_ref().unwrap().conditions;
        assert_eq!(conditions.len(), 2);
        assert!(conditions.iter().all(|condition| {
            condition.target == CombatTarget::Enemy && condition.rounds_remaining == 9
        }));
        assert!(conditions.iter().any(|condition| {
            condition.condition == ContentId::new("test.condition.prone").unwrap()
        }));
        assert!(conditions.iter().any(|condition| {
            condition.condition == ContentId::new("test.condition.paralyzed").unwrap()
        }));
        assert!(!petrificus_events.iter().any(|event| matches!(
            event,
            GameEvent::CombatAttackResolved {
                attacker: CombatActor::Enemy,
                ..
            }
        )));

        let save_events = engine.dispatch(GameCommand::CastSpellAtTarget {
            spell: ContentId::new("test.spell.paralysis-save").unwrap(),
            slot_level: None,
            character_level: 1,
            target: CombatTarget::Enemy,
        });
        assert!(matches!(
            save_events.iter().find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => cast.applications.first(),
                _ => None,
            }),
            Some(SpellEffectApplication::SavingThrow {
                auto_failed: true,
                success: false,
                effects,
                ..
            }) if matches!(effects.as_slice(), [SpellEffectApplication::Damage { .. }])
        ));
        assert!(engine.state().combat.as_ref().unwrap().enemy_hp < 100);
        assert_eq!(
            engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&1]
                .current,
            0
        );

        let mut replay_events = petrificus_events;
        replay_events.extend(save_events);
        let ruleset = engine.ruleset_catalog.clone();
        let mut replayed = before;
        apply_events_with_magic_rules(
            &mut replayed,
            &replay_events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &MagicRules::new(9, SpellPreparation::KnownSpells).unwrap(),
        );
        assert_eq!(replayed.combat, engine.state().combat);
        assert_eq!(replayed.character, engine.state().character);
        assert_eq!(replayed.rng_counter, engine.state().rng_counter);
    }

    #[test]
    fn petrificus_totalus_unlocks_beast_targets_at_slot_three_without_spending_on_rejection() {
        let mut accepted_case = None;
        for seed in 0..512 {
            let mut engine = petrificus_engine(seed, crate::DuelCreatureKind::Beast);
            let rejected_before = engine.state().clone();
            let rejected = engine.dispatch(GameCommand::CastSpellAtTarget {
                spell: ContentId::new("test.spell.petrificus-totalus").unwrap(),
                slot_level: Some(1),
                character_level: 1,
                target: CombatTarget::Enemy,
            });
            assert!(matches!(
                rejected.as_slice(),
                [GameEvent::CommandRejected { reason }]
                    if reason.contains("slot level 3 or higher")
            ));
            assert_eq!(engine.state().combat, rejected_before.combat);
            assert_eq!(engine.state().character, rejected_before.character);
            assert_eq!(engine.state().rng_counter, rejected_before.rng_counter);

            let accepted = engine.dispatch(GameCommand::CastSpellAtTarget {
                spell: ContentId::new("test.spell.petrificus-totalus").unwrap(),
                slot_level: Some(3),
                character_level: 1,
                target: CombatTarget::Enemy,
            });
            let hit = accepted.iter().find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => match cast.applications.first() {
                    Some(SpellEffectApplication::RangedSpellAttack { hit, .. }) => Some(*hit),
                    _ => None,
                },
                _ => None,
            });
            if hit == Some(true) {
                accepted_case = Some(engine);
                break;
            }
        }
        let engine = accepted_case.expect("a slot-3 cast should target a beast and hit");
        assert_eq!(engine.state().combat.as_ref().unwrap().conditions.len(), 2);
        assert_eq!(
            engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&3]
                .current,
            0
        );
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the test covers attack resolution, condition rules, replay, and the counterspell in one duel"
    )]
    #[test]
    fn ranged_spell_attack_applies_unconscious_only_on_hit_and_rennervate_removes_it()
    -> Result<(), crate::IdError> {
        fn stupefy_engine(seed: u64, enemy_ac: u8) -> GameEngine {
            let stupefy_id = ContentId::new("test.spell.stupefy").unwrap();
            let rennervate_id = ContentId::new("test.spell.rennervate").unwrap();
            let condition_id = ContentId::new("test.condition.unconscious").unwrap();
            let mut ruleset = spell_catalog(stupefy_id.clone());
            ruleset.conditions.push(crate::ConditionDefinition {
                id: condition_id.clone(),
                title: "Unconscious".to_owned(),
                description: "Cannot act; attacks against the target have advantage.".to_owned(),
                prevents_actions: true,
                attack_rolls_against: Some(RollMode::Advantage),
                attack_rolls_by: None,
                auto_fail_saves: Vec::new(),
            });
            let stupefy = ruleset.spells.first_mut().unwrap();
            stupefy.title = "Stupefy".to_owned();
            stupefy.effects = vec![SpellEffect::RangedSpellAttack {
                on_hit: vec![SpellEffect::ApplyCondition {
                    ends_on_save: None,
                    condition: condition_id,
                    rounds: 100,
                }],
                on_hit_cantrip_scaling: Vec::new(),
                on_hit_upcast: vec![
                    crate::SpellUpcastStep {
                        slot_level: 3,
                        additional_effects: vec![SpellEffect::ApplyCondition {
                            ends_on_save: None,
                            condition: ContentId::new("test.condition.unconscious").unwrap(),
                            rounds: 600,
                        }],
                    },
                    crate::SpellUpcastStep {
                        slot_level: 4,
                        additional_effects: vec![SpellEffect::ApplyCondition {
                            ends_on_save: None,
                            condition: ContentId::new("test.condition.unconscious").unwrap(),
                            rounds: 4800,
                        }],
                    },
                ],
                additional_attacks_upcast: Vec::new(),
            }];
            stupefy.casting = crate::SpellCasting {
                targets: crate::SpellTargets::OpponentWithin { feet: 60 },
                ..crate::SpellCasting::default()
            };
            ruleset.spells.push(crate::SpellDefinition {
                id: rennervate_id,
                title: "Rennervate".to_owned(),
                level: 0,
                school: "Healing".to_owned(),
                description: "End magically induced unconsciousness.".to_owned(),
                casting: crate::SpellCasting {
                    targets: crate::SpellTargets::VisibleLivingWithin { feet: 10 },
                    ..crate::SpellCasting::default()
                },
                effects: vec![SpellEffect::RemoveCondition {
                    condition: ContentId::new("test.condition.unconscious").unwrap(),
                }],
                cantrip_scaling: Vec::new(),
                upcast: Vec::new(),
            });

            let mut character = character_with_known_spell(stupefy_id).unwrap();
            character
                .spellcasting
                .known_spells
                .push(ContentId::new("test.spell.rennervate").unwrap());
            character.spellcasting.slots.insert(
                1,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            );
            character.spellcasting.slots.insert(
                3,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            );
            character.spellcasting.slots.insert(
                4,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            );
            let mut state = GameState::new(ContentId::new("test.scene.duel").unwrap());
            state.character = Some(character);
            state.player_character = Some(combat_character(30, 1));
            let mut setup = duel_setup();
            setup.enemy_hp = 100;
            setup.enemy_ac = enemy_ac;
            setup.enemy_attack_bonus = -20;
            setup.victory_target = None;
            setup.opponent = Some(crate::DuelOpponent {
                visible: true,
                kind: crate::DuelCreatureKind::Living,
                distance_feet: 10,
                magical_resistance: false,
            });
            state.combat = Some(CombatState::from_setup(setup));
            GameEngine::new_with_magic_rules(
                state,
                seed,
                InventoryRules::default(),
                ruleset,
                LootRules::default(),
                MagicRules::new(9, SpellPreparation::KnownSpells)
                    .expect("fallback magic rules are valid"),
            )
        }

        fn cast_stupefy(engine: &mut GameEngine, slot_level: u8) -> Vec<GameEvent> {
            engine.dispatch(GameCommand::CastSpellAtTarget {
                spell: ContentId::new("test.spell.stupefy").unwrap(),
                slot_level: Some(slot_level),
                character_level: 1,
                target: CombatTarget::Enemy,
            })
        }

        let mut hit_case = None;
        let mut miss_case = None;
        for seed in 0..512 {
            let mut engine = stupefy_engine(seed, if hit_case.is_none() { 1 } else { u8::MAX });
            let before = engine.state().clone();
            let events = cast_stupefy(&mut engine, 1);
            let hit = events.iter().find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => match cast.applications.first() {
                    Some(SpellEffectApplication::RangedSpellAttack { hit, .. }) => Some(*hit),
                    _ => None,
                },
                _ => None,
            });
            let Some(hit) = hit else {
                continue;
            };
            let case = (
                before,
                events,
                engine.state().clone(),
                engine.ruleset_catalog.clone(),
            );
            if hit && hit_case.is_none() {
                hit_case = Some(case);
            } else if !hit && miss_case.is_none() {
                miss_case = Some(case);
            }
            if hit_case.is_some() && miss_case.is_some() {
                break;
            }
        }

        let (hit_before, hit_events, hit_after, hit_ruleset) =
            hit_case.expect("a seeded attack should hit the low-AC opponent");
        let hit_combat = hit_after.combat.as_ref().unwrap();
        assert_eq!(
            hit_combat.conditions,
            vec![CombatCondition {
                ends_on_save: None,
                save_dc: None,
                target: CombatTarget::Enemy,
                condition: ContentId::new("test.condition.unconscious")?,
                rounds_remaining: 99,
            }]
        );
        assert!(!hit_events.iter().any(|event| matches!(
            event,
            GameEvent::CombatAttackResolved {
                attacker: CombatActor::Enemy,
                ..
            }
        )));

        let magic_rules = MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fallback magic rules are valid");
        let mut replayed = hit_before.clone();
        apply_events_with_magic_rules(
            &mut replayed,
            &hit_events,
            &InventoryRules::default(),
            &LootRules::default(),
            &hit_ruleset,
            &magic_rules,
        );
        assert_eq!(replayed.combat, hit_after.combat);
        assert_eq!(replayed.character, hit_after.character);
        assert_eq!(replayed.rng_counter, hit_after.rng_counter);

        let mut forged = hit_events.clone();
        let GameEvent::TargetedSpellCast(cast) = &mut forged[0] else {
            unreachable!("a successful spell cast starts with its typed cast event");
        };
        let SpellEffectApplication::RangedSpellAttack { on_hit, .. } = &mut cast.applications[0]
        else {
            unreachable!("Stupefy records a ranged spell attack");
        };
        on_hit.clear();
        let mut rejected_replay = hit_before.clone();
        apply_events_with_magic_rules(
            &mut rejected_replay,
            &forged,
            &InventoryRules::default(),
            &LootRules::default(),
            &hit_ruleset,
            &magic_rules,
        );
        assert_eq!(rejected_replay, hit_before);

        let mut engine = stupefy_engine(0, 1);
        engine
            .state
            .combat
            .as_mut()
            .unwrap()
            .setup
            .opponent
            .as_mut()
            .unwrap()
            .distance_feet = 61;
        let before_out_of_range = engine.state().clone();
        let rejected = cast_stupefy(&mut engine, 1);
        assert!(matches!(
            rejected.as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_eq!(engine.state().combat, before_out_of_range.combat);
        assert_eq!(engine.state().character, before_out_of_range.character);
        assert_eq!(engine.state().rng_counter, before_out_of_range.rng_counter);

        let (miss_before, miss_events, miss_after, miss_ruleset) =
            miss_case.expect("a seeded attack should miss the high-AC opponent");
        assert!(miss_after.combat.as_ref().unwrap().conditions.is_empty());
        assert!(miss_events.iter().any(|event| matches!(
            event,
            GameEvent::CombatAttackResolved {
                attacker: CombatActor::Enemy,
                ..
            }
        )));
        let mut miss_replay = miss_before;
        apply_events_with_magic_rules(
            &mut miss_replay,
            &miss_events,
            &InventoryRules::default(),
            &LootRules::default(),
            &miss_ruleset,
            &magic_rules,
        );
        assert_eq!(miss_replay.combat, miss_after.combat);
        assert_eq!(miss_replay.rng_counter, miss_after.rng_counter);

        let mut upcast_hit = None;
        let mut upcast_miss = None;
        for seed in 0..512 {
            let mut engine = stupefy_engine(seed, if upcast_hit.is_none() { 1 } else { u8::MAX });
            let events = cast_stupefy(&mut engine, 3);
            let hit = events.iter().find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => match cast.applications.first() {
                    Some(SpellEffectApplication::RangedSpellAttack { hit, .. }) => Some(*hit),
                    _ => None,
                },
                _ => None,
            });
            let Some(hit) = hit else {
                continue;
            };
            if hit && upcast_hit.is_none() {
                upcast_hit = Some(engine.state().clone());
            } else if !hit && upcast_miss.is_none() {
                upcast_miss = Some(engine.state().clone());
            }
            if upcast_hit.is_some() && upcast_miss.is_some() {
                break;
            }
        }
        assert_eq!(
            upcast_hit
                .expect("a seeded upcast should hit")
                .combat
                .unwrap()
                .conditions[0]
                .rounds_remaining,
            599
        );
        assert!(
            upcast_miss
                .expect("a seeded upcast should miss")
                .combat
                .unwrap()
                .conditions
                .is_empty()
        );

        let mut fourth_level_hit = None;
        let mut fourth_level_miss = None;
        for seed in 0..512 {
            let mut engine = stupefy_engine(
                seed,
                if fourth_level_hit.is_none() {
                    1
                } else {
                    u8::MAX
                },
            );
            let events = cast_stupefy(&mut engine, 4);
            let hit = events.iter().find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => match cast.applications.first() {
                    Some(SpellEffectApplication::RangedSpellAttack { hit, .. }) => Some(*hit),
                    _ => None,
                },
                _ => None,
            });
            let Some(hit) = hit else {
                continue;
            };
            if hit && fourth_level_hit.is_none() {
                fourth_level_hit = Some(engine.state().clone());
            } else if !hit && fourth_level_miss.is_none() {
                fourth_level_miss = Some(engine.state().clone());
            }
            if fourth_level_hit.is_some() && fourth_level_miss.is_some() {
                break;
            }
        }
        assert_eq!(
            fourth_level_hit
                .expect("a seeded fourth-level Stupefy should hit")
                .combat
                .unwrap()
                .conditions[0]
                .rounds_remaining,
            4799
        );
        assert!(
            fourth_level_miss
                .expect("a seeded fourth-level Stupefy should miss")
                .combat
                .unwrap()
                .conditions
                .is_empty()
        );

        let mut engine = GameEngine::new_with_magic_rules(
            hit_after.clone(),
            hit_after.rng_seed,
            InventoryRules::default(),
            hit_ruleset.clone(),
            LootRules::default(),
            magic_rules.clone(),
        );
        let follow_up = engine.dispatch(GameCommand::CombatAction {
            action: CombatAction::CastCantrip,
        });
        let attack_roll = follow_up
            .iter()
            .find_map(|event| match event {
                GameEvent::DiceRolled { roll } => Some(roll),
                _ => None,
            })
            .expect("the follow-up attack should be recorded");
        assert_eq!(attack_roll.request.mode, RollMode::Advantage);
        assert_eq!(attack_roll.dice.len(), 2);
        assert!(!follow_up.iter().any(|event| matches!(
            event,
            GameEvent::CombatAttackResolved {
                attacker: CombatActor::Enemy,
                ..
            }
        )));

        let rennervate = engine.dispatch(GameCommand::CastSpellAtTarget {
            spell: ContentId::new("test.spell.rennervate")?,
            slot_level: None,
            character_level: 1,
            target: CombatTarget::Enemy,
        });
        assert!(matches!(
            rennervate.first(),
            Some(GameEvent::TargetedSpellCast(_))
        ));
        assert!(
            engine
                .state()
                .combat
                .as_ref()
                .unwrap()
                .conditions
                .is_empty()
        );
        assert!(rennervate.iter().any(|event| matches!(
            event,
            GameEvent::CombatAttackResolved {
                attacker: CombatActor::Enemy,
                ..
            }
        )));

        let damage_dice = DiceGroup { count: 1, sides: 6 };
        let damage_type = ContentId::new("test.damage.force")?;
        let mut critical_case = None;
        for seed in 0..512 {
            let mut critical_engine = stupefy_engine(seed, u8::MAX);
            critical_engine.ruleset_catalog.spells[0].effects =
                vec![SpellEffect::RangedSpellAttack {
                    on_hit: vec![
                        SpellEffect::Damage {
                            double_damage_to_magic_resistance: false,
                            dice: vec![damage_dice],
                            damage_type: damage_type.clone(),
                        },
                        SpellEffect::ApplyCondition {
                            ends_on_save: None,
                            condition: ContentId::new("test.condition.unconscious").unwrap(),
                            rounds: 100,
                        },
                    ],
                    on_hit_cantrip_scaling: Vec::new(),
                    on_hit_upcast: Vec::new(),
                    additional_attacks_upcast: Vec::new(),
                }];
            let before = critical_engine.state().clone();
            let events = cast_stupefy(&mut critical_engine, 1);
            let is_critical = events.iter().any(|event| {
                matches!(
                    event,
                    GameEvent::TargetedSpellCast(cast)
                        if matches!(
                            cast.applications.first(),
                            Some(SpellEffectApplication::RangedSpellAttack { roll, hit: true, .. })
                                if roll.dice.iter().any(|die| die.kept && die.value == 20)
                        )
                )
            });
            if is_critical {
                critical_case = Some((
                    before,
                    events,
                    critical_engine.state().clone(),
                    critical_engine.ruleset_catalog.clone(),
                ));
                break;
            }
        }
        let (critical_before, critical_events, critical_after, critical_ruleset) =
            critical_case.expect("a seeded spell attack should roll a natural 20");
        let GameEvent::TargetedSpellCast(spell_cast) = &critical_events[0] else {
            unreachable!("a successful spell cast starts with its typed cast event");
        };
        let SpellEffectApplication::RangedSpellAttack {
            roll,
            on_hit: critical_effects,
            ..
        } = &spell_cast.applications[0]
        else {
            unreachable!("the test spell records a ranged attack");
        };
        assert!(roll.dice.iter().any(|die| die.kept && die.value == 20));
        let SpellEffectApplication::Damage {
            roll: critical_damage,
            ..
        } = &critical_effects[0]
        else {
            unreachable!("the first critical effect deals damage");
        };
        assert_eq!(critical_damage.request.dice, vec![damage_dice, damage_dice]);
        assert!(matches!(
            critical_effects.get(1),
            Some(SpellEffectApplication::ConditionsChanged { current, .. })
                if current.iter().any(|condition| condition.rounds_remaining == 100)
        ));

        let mut critical_replay = critical_before.clone();
        apply_events_with_magic_rules(
            &mut critical_replay,
            &critical_events,
            &InventoryRules::default(),
            &LootRules::default(),
            &critical_ruleset,
            &magic_rules,
        );
        assert_eq!(critical_replay.combat, critical_after.combat);
        assert_eq!(critical_replay.character, critical_after.character);
        assert_eq!(critical_replay.rng_counter, critical_after.rng_counter);

        let mut forged_critical = critical_events.clone();
        let GameEvent::TargetedSpellCast(cast) = &mut forged_critical[0] else {
            unreachable!("the critical event starts with its spell cast");
        };
        let SpellEffectApplication::RangedSpellAttack { on_hit, .. } = &mut cast.applications[0]
        else {
            unreachable!("the critical event records a ranged spell attack");
        };
        let SpellEffectApplication::Damage { roll, .. } = &mut on_hit[0] else {
            unreachable!("the first on-hit effect is damage");
        };
        roll.request.dice.pop();
        let mut rejected_critical_replay = critical_before.clone();
        apply_events_with_magic_rules(
            &mut rejected_critical_replay,
            &forged_critical,
            &InventoryRules::default(),
            &LootRules::default(),
            &critical_ruleset,
            &magic_rules,
        );
        assert_eq!(rejected_critical_replay, critical_before);
        Ok(())
    }

    #[test]
    fn next_choice_should_advance_selection() -> Result<(), crate::IdError> {
        let mut engine = engine()?;

        let events = engine.dispatch(GameCommand::SelectNextChoice { choice_count: 3 });

        assert!(matches!(
            events.as_slice(),
            [
                GameEvent::ChoiceSelectionChanged {
                    previous: 0,
                    current: 1
                },
                GameEvent::TurnAdvanced { turn: 1 }
            ]
        ));
        assert_eq!(engine.state().selected_choice, 1);
        Ok(())
    }

    #[test]
    fn previous_choice_should_wrap_at_start() -> Result<(), crate::IdError> {
        let mut engine = engine()?;

        engine.dispatch(GameCommand::SelectPreviousChoice { choice_count: 3 });

        assert_eq!(engine.state().selected_choice, 2);
        Ok(())
    }

    #[test]
    fn empty_choice_list_should_emit_rejection() -> Result<(), crate::IdError> {
        let mut engine = engine()?;

        let events = engine.dispatch(GameCommand::SelectNextChoice { choice_count: 0 });

        assert!(matches!(
            events.as_slice(),
            [GameEvent::CommandRejected { reason }]
                if reason == "the active scene has no choices"
        ));
        assert_eq!(engine.state().selected_choice, 0);
        Ok(())
    }

    #[test]
    fn loading_state_resumes_the_random_stream() -> Result<(), crate::IdError> {
        let mut original = engine()?;
        let first = original.next_random_u32();
        let saved_state = original.state().clone();
        let expected_next = original.next_random_u32();

        let mut resumed = GameEngine::new(saved_state, 999);

        assert_ne!(first, expected_next);
        assert_eq!(resumed.next_random_u32(), expected_next);
        Ok(())
    }

    #[test]
    fn loading_state_resumes_after_a_multi_die_roll() -> Result<(), crate::IdError> {
        let mut original = engine()?;
        original.dispatch(GameCommand::RollDice {
            request: Box::new(DiceRollRequest {
                label: "resume fixture".to_owned(),
                dice: vec![DiceGroup { count: 3, sides: 6 }],
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
            }),
        });
        let saved_state = original.state().clone();
        let expected_next = original.next_random_u32();

        let mut resumed = GameEngine::new(saved_state, 999);

        assert_eq!(resumed.next_random_u32(), expected_next);
        Ok(())
    }

    #[test]
    fn scene_choice_applies_effect_and_enters_target() -> Result<(), crate::IdError> {
        let mut engine = engine()?;
        let target = ContentId::new("academy.scene.orientation")?;

        let events = engine.dispatch(GameCommand::ChooseSceneChoice {
            choice: Box::new(SceneChoiceSelection {
                choice_id: "attend-orientation".to_owned(),
                hidden: false,
                disabled: false,
                condition: None,
                target: Some(target.clone()),
                effects: vec![SceneEffect::SetFlag {
                    key: "orientation_attended".to_owned(),
                    value: 1,
                }],
                check: None,
                combat: None,
            }),
        });

        assert!(matches!(
            events.as_slice(),
            [
                GameEvent::SceneChoiceResolved { .. },
                GameEvent::FlagChanged { value: 1, .. },
                GameEvent::SceneEntered { to, .. }
            ] if to == &target
        ));
        assert_eq!(engine.state().flags["orientation_attended"], 1);
        assert_eq!(engine.state().active_scene, target);
        assert_eq!(engine.state().scene_history.len(), 2);
        Ok(())
    }

    #[test]
    fn scene_choice_teaches_each_recipe_once() -> Result<(), crate::IdError> {
        let mut engine = engine()?;
        let recipe = ContentId::new("academy.recipe.mending-salve")?;
        let choice = || GameCommand::ChooseSceneChoice {
            choice: Box::new(SceneChoiceSelection {
                choice_id: "study-recipe".to_owned(),
                hidden: false,
                disabled: false,
                condition: None,
                combat: None,
                target: None,
                effects: vec![SceneEffect::LearnRecipe {
                    recipe: recipe.clone(),
                }],
                check: None,
            }),
        };

        let events = engine.dispatch(choice());
        assert!(matches!(
            events.as_slice(),
            [
                GameEvent::SceneChoiceResolved { .. },
                GameEvent::RecipeLearned { recipe: learned }
            ] if learned == &recipe
        ));
        assert!(engine.state().known_recipes.contains(&recipe));

        let repeated_events = engine.dispatch(choice());
        assert!(matches!(
            repeated_events.as_slice(),
            [GameEvent::SceneChoiceResolved { .. }]
        ));
        assert_eq!(engine.state().known_recipes.len(), 1);
        Ok(())
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the scenario verifies preview, execution, clock effects, and replay together"
    )]
    fn root_crafting_rolls_the_check_consumes_items_advances_time_and_replays() {
        let (mut engine, inventory_rules, crafting_rules, recipe) = crafting_engine(true);
        let before = engine.state().clone();
        let preview = engine
            .crafting_preview(&recipe)
            .expect("registered recipe should have a preview");
        assert_eq!(preview.blocked_reason, None);
        assert_eq!(preview.check_modifier, Some(0));
        assert_eq!(preview.duration_minutes, 30);
        assert_eq!(preview.current_minute, Some(0));
        assert_eq!(preview.completion_minute, Some(30));
        assert_eq!(preview.ingredients[0].required, 1);
        assert_eq!(preview.ingredients[0].available, 2);
        assert_eq!(
            preview.due_schedules,
            vec![ContentId::new("test.schedule.after-craft").unwrap()]
        );
        assert_eq!(engine.state(), &before, "preview must not mutate state");

        let events = engine.dispatch(GameCommand::CraftRecipe { recipe });
        let Some(GameEvent::Crafting(event)) = events.first() else {
            panic!("craft should emit a completion event");
        };
        let CraftingEvent::CraftCompleted {
            outcome,
            created_items,
            check: Some(check),
            duration_minutes,
            ..
        } = event.as_ref()
        else {
            panic!("craft should include its check result");
        };
        let expected_outcome = if check.total >= i16::from(check.dc) + 5 {
            crate::CraftOutcome::Exceptional
        } else if check.total >= i16::from(check.dc) {
            crate::CraftOutcome::Standard
        } else {
            crate::CraftOutcome::Flawed
        };
        assert_eq!(*outcome, expected_outcome);
        assert_eq!(*duration_minutes, 30);
        assert_eq!(created_items.len(), 1);
        assert!(matches!(
            events.get(1),
            Some(GameEvent::ClockAdvanced { minutes: 30 })
        ));
        assert_eq!(
            engine
                .state()
                .inventory
                .stacks()
                .get(&ContentId::new("test.item.moonmint").unwrap()),
            Some(&1)
        );
        assert_eq!(engine.state().inventory.unique_items().len(), 2);
        assert_eq!(
            engine.state().world.as_ref().unwrap().clock.total_minutes,
            30
        );
        assert_eq!(engine.state().flags["crafting_ready"], 1);
        assert_eq!(engine.state().rng_counter, 1);

        let mut unchecked_replay = before.clone();
        crate::apply_events_with_magic_rules(
            &mut unchecked_replay,
            &events[..1],
            &inventory_rules,
            &LootRules::default(),
            &RulesetCatalog::default(),
            &MagicRules::default(),
        );
        assert_eq!(unchecked_replay.inventory, before.inventory);
        assert_eq!(unchecked_replay.rng_counter, before.rng_counter);

        let mut replayed = before.clone();
        crate::apply_events_with_crafting_rules(
            &mut replayed,
            &events,
            &inventory_rules,
            &LootRules::default(),
            &RulesetCatalog::default(),
            &MagicRules::default(),
            &crafting_rules,
        );
        assert_eq!(replayed.inventory, engine.state().inventory);
        assert_eq!(replayed.world, engine.state().world);
        assert_eq!(replayed.flags, engine.state().flags);
        assert_eq!(replayed.rng_counter, engine.state().rng_counter);

        let mut forged = events.clone();
        if let GameEvent::Crafting(event) = &mut forged[0]
            && let CraftingEvent::CraftCompleted {
                duration_minutes, ..
            } = event.as_mut()
        {
            *duration_minutes += 1;
        }
        let mut rejected_replay = before.clone();
        crate::apply_events_with_crafting_rules(
            &mut rejected_replay,
            &forged,
            &inventory_rules,
            &LootRules::default(),
            &RulesetCatalog::default(),
            &MagicRules::default(),
            &crafting_rules,
        );
        assert_eq!(rejected_replay.inventory, before.inventory);
        assert_eq!(rejected_replay.world, before.world);
        assert_eq!(rejected_replay.rng_counter, before.rng_counter);
    }

    #[test]
    fn root_crafting_rejects_unknown_recipes_without_consuming_time_or_randomness() {
        let (mut engine, _, _, recipe) = crafting_engine(false);
        let before = engine.state().clone();
        let preview = engine
            .crafting_preview(&recipe)
            .expect("registered recipe should have a preview");
        assert!(
            preview
                .blocked_reason
                .as_deref()
                .is_some_and(|reason| reason.contains("not known"))
        );
        assert_eq!(engine.state(), &before, "preview must not mutate state");

        let events = engine.dispatch(GameCommand::CraftRecipe { recipe });

        assert!(matches!(
            events.as_slice(),
            [GameEvent::Crafting(event)]
                if matches!(event.as_ref(), CraftingEvent::CraftCommandRejected { reason }
                    if reason.contains("not known"))
        ));
        assert_eq!(engine.state().inventory, before.inventory);
        assert_eq!(engine.state().world, before.world);
        assert_eq!(engine.state().rng_counter, before.rng_counter);
    }

    #[test]
    fn unavailable_scene_choice_is_rejected_without_side_effects() -> Result<(), crate::IdError> {
        let mut engine = engine()?;
        let before = engine.state().clone();

        for (attempt_index, (hidden, disabled)) in
            [(false, true), (true, false)].into_iter().enumerate()
        {
            let events = engine.dispatch(GameCommand::ChooseSceneChoice {
                choice: Box::new(SceneChoiceSelection {
                    choice_id: "locked-route".to_owned(),
                    hidden,
                    disabled,
                    condition: None,
                    target: None,
                    effects: vec![SceneEffect::SetFlag {
                        key: "should_not_change".to_owned(),
                        value: 1,
                    }],
                    check: None,
                    combat: None,
                }),
            });

            assert!(matches!(
                events.as_slice(),
                [GameEvent::CommandRejected { reason }]
                    if reason == "that choice is not currently available"
            ));
            assert_eq!(engine.state().flags, before.flags);
            assert_eq!(engine.state().active_scene, before.active_scene);
            assert_eq!(engine.state().combat, before.combat);
            assert_eq!(engine.state().rng_counter, before.rng_counter);
            assert_eq!(
                &engine.state().event_log[..before.event_log.len()],
                before.event_log.as_slice()
            );
            assert_eq!(
                engine.state().event_log.len(),
                before.event_log.len() + attempt_index + 1
            );
        }
        Ok(())
    }

    #[test]
    fn generic_dice_command_emits_a_replayable_roll() -> Result<(), crate::IdError> {
        let mut engine = engine()?;
        let events = engine.dispatch(GameCommand::RollDice {
            request: Box::new(DiceRollRequest {
                label: "test damage".to_owned(),
                dice: vec![DiceGroup { count: 3, sides: 6 }],
                modifier: 2,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
            }),
        });

        assert!(
            matches!(events.as_slice(), [GameEvent::DiceRolled { roll }] if
            roll.request.label == "test damage" && roll.dice.len() == 3)
        );
        assert_eq!(engine.state().rng_counter, 3);
        Ok(())
    }

    #[test]
    fn ability_check_is_seeded_and_fail_forward_is_recorded() -> Result<(), crate::IdError> {
        let choice = || GameCommand::ChooseSceneChoice {
            choice: Box::new(SceneChoiceSelection {
                choice_id: "try-the-door".to_owned(),
                hidden: false,
                disabled: false,
                condition: None,
                target: None,
                effects: Vec::new(),
                check: Some(AbilityCheckDefinition {
                    ability: Ability::Intelligence,
                    dc: 21,
                    mode: RollMode::Normal,
                    modifier: 0,
                    success_target: Some(ContentId::new("academy.scene.inside").unwrap()),
                    failure_target: Some(ContentId::new("academy.scene.detour").unwrap()),
                }),
                combat: None,
            }),
        };
        let mut first = engine()?;
        let mut second = engine()?;

        let first_events = first.dispatch(choice());
        let second_events = second.dispatch(choice());

        assert_eq!(first_events, second_events);
        assert!(matches!(
            first_events.as_slice(),
            [
                GameEvent::SceneChoiceResolved { .. },
                GameEvent::DiceRolled { .. },
                GameEvent::AbilityCheckRolled { success: false, .. },
                GameEvent::SceneEntered { .. }
            ]
        ));
        assert_eq!(first.state().rng_counter, 1);
        assert_eq!(
            first.state().last_check.as_ref().map(|check| check.dc),
            Some(21)
        );
        Ok(())
    }

    #[test]
    fn equipped_item_modifier_should_affect_ruleset_ability_checks() -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let ability_id = ContentId::new("core.ability.strength")?;
        let item_id = ContentId::new("test.item.strength-charm")?;
        let mut inventory_rules = InventoryRules::new();
        let item_profile = InventoryItemRules {
            slot_cost: 1,
            stack_limit: None,
            quest_item: false,
            equipment_slot: Some(EquipmentSlot::AccessoryOne),
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: std::collections::BTreeSet::new(),
        };
        inventory_rules
            .insert(item_id.clone(), item_profile.clone())
            .expect("equipment rules are valid");
        let catalog = RulesetCatalog {
            abilities: vec![AbilityDefinition {
                id: ability_id.clone(),
                title: "Strength".to_owned(),
                abbreviation: "STR".to_owned(),
                minimum: 3,
                maximum: 20,
            }],
            items: vec![ItemDefinition {
                id: item_id.clone(),
                title: "Strength Charm".to_owned(),
                kind: ItemKind::Equipment,
                description: String::new(),
                tags: std::collections::BTreeSet::new(),
                modifiers: std::collections::BTreeMap::from([(
                    ability_id.clone(),
                    vec![RuleFormula::Constant(2)],
                )]),
                use_effects: std::collections::BTreeMap::new(),
                inventory: Some(item_profile),
            }],
            ..RulesetCatalog::default()
        };
        let mut state = GameState::new(scene);
        let mut character = CharacterAggregate::new(
            ContentId::new("ruleset.test")?,
            "ruleset-fingerprint".to_owned(),
        );
        character.abilities.insert(ability_id, 10);
        state.character = Some(character);
        state.inventory = Inventory::new(2);
        let instance = state
            .inventory
            .add_unique_item(item_id, None, ItemQuality::Standard, None, &inventory_rules)
            .expect("charm fits");
        state
            .equipment
            .equip(&state.inventory, instance, &inventory_rules)
            .expect("charm equips");
        let mut engine = GameEngine::new_with_ruleset(state, 42, inventory_rules, catalog);

        let events = engine.dispatch(GameCommand::ChooseSceneChoice {
            choice: Box::new(SceneChoiceSelection {
                choice_id: "lift-the-gate".to_owned(),
                hidden: false,
                disabled: false,
                condition: None,
                combat: None,
                target: None,
                effects: Vec::new(),
                check: Some(AbilityCheckDefinition {
                    ability: Ability::Strength,
                    dc: 15,
                    mode: RollMode::Normal,
                    modifier: 0,
                    success_target: None,
                    failure_target: None,
                }),
            }),
        });

        assert!(matches!(
            events
                .iter()
                .find(|event| matches!(event, GameEvent::AbilityCheckRolled { .. })),
            Some(GameEvent::AbilityCheckRolled { modifier: 2, .. })
        ));
        Ok(())
    }

    #[test]
    fn equipped_combat_modifiers_should_change_attack_and_defense() -> Result<(), crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        let item_id = ContentId::new("test.item.battle-charm")?;
        let item_profile = InventoryItemRules {
            slot_cost: 1,
            stack_limit: None,
            quest_item: false,
            equipment_slot: Some(EquipmentSlot::AccessoryOne),
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: std::collections::BTreeSet::new(),
        };
        let inventory_rules = {
            let mut rules = InventoryRules::new();
            rules
                .insert(item_id.clone(), item_profile.clone())
                .expect("equipment rules are valid");
            rules
        };
        let catalog = RulesetCatalog {
            items: vec![ItemDefinition {
                id: item_id.clone(),
                title: "Battle Charm".to_owned(),
                kind: ItemKind::Equipment,
                description: String::new(),
                tags: std::collections::BTreeSet::new(),
                modifiers: std::collections::BTreeMap::from([
                    (
                        ContentId::new("core.derived.armor_class")?,
                        vec![RuleFormula::Constant(50)],
                    ),
                    (
                        ContentId::new("core.derived.spell_attack_bonus")?,
                        vec![RuleFormula::Constant(10)],
                    ),
                ]),
                use_effects: std::collections::BTreeMap::new(),
                inventory: Some(item_profile),
            }],
            ..RulesetCatalog::default()
        };
        let mut state = GameState::new(scene);
        state.player_character = Some(combat_character(8, 0));
        let mut character = CharacterAggregate::new(
            ContentId::new("ruleset.test")?,
            "ruleset-fingerprint".to_owned(),
        );
        character
            .abilities
            .insert(ContentId::new("core.ability.dexterity")?, 10);
        character
            .abilities
            .insert(ContentId::new("core.ability.constitution")?, 10);
        character
            .abilities
            .insert(ContentId::new("core.ability.intelligence")?, 16);
        character.classes.push(ClassLevel {
            class_id: ContentId::new("test.class.student")?,
            level: 1,
            hit_die: 8,
        });
        character.spellcasting.casting_ability = Some(ContentId::new("core.ability.intelligence")?);
        state.character = Some(character);
        state.inventory = Inventory::new(2);
        let instance = state
            .inventory
            .add_unique_item(item_id, None, ItemQuality::Standard, None, &inventory_rules)
            .expect("charm fits");
        state
            .equipment
            .equip(&state.inventory, instance, &inventory_rules)
            .expect("charm equips");
        let mut engine = GameEngine::new_with_ruleset(state, 42, inventory_rules, catalog);
        let mut setup = duel_setup();
        setup.enemy_hp = 100;
        setup.enemy_attack_bonus = 20;
        engine.dispatch(GameCommand::StartDuel {
            setup: Box::new(setup),
        });

        let events = engine.dispatch(GameCommand::CombatAction {
            action: CombatAction::CastCantrip,
        });

        assert!(events.iter().any(|event| matches!(
            event,
            GameEvent::CombatAttackResolved {
                attacker: crate::CombatActor::Player,
                total,
                hit: true,
                ..
            } if *total >= 16
        )));
        assert!(events.iter().any(|event| matches!(
            event,
            GameEvent::CombatAttackResolved {
                attacker: crate::CombatActor::Enemy,
                hit: false,
                ..
            }
        )));
        Ok(())
    }

    #[test]
    fn cantrip_victory_routes_and_records_damage_rolls() -> Result<(), crate::IdError> {
        let mut engine = engine()?;
        engine.dispatch(GameCommand::InstallCharacter {
            character: Box::new(combat_character(8, 1)),
        });
        engine.dispatch(GameCommand::StartDuel {
            setup: Box::new(duel_setup()),
        });

        let events = engine.dispatch(GameCommand::CombatAction {
            action: CombatAction::CastCantrip,
        });

        assert!(events.iter().any(|event| {
            matches!(
                event,
                GameEvent::CombatEnded {
                    outcome: CombatOutcome::Victory,
                    ..
                }
            )
        }));
        assert_eq!(engine.state().active_scene, ContentId::new("test.victory")?);
        assert!(
            events
                .iter()
                .filter(|event| matches!(event, GameEvent::DiceRolled { .. }))
                .count()
                >= 2
        );
        Ok(())
    }

    #[test]
    fn leveled_spell_spends_one_first_level_slot() -> Result<(), crate::IdError> {
        let mut engine = engine()?;
        engine.dispatch(GameCommand::InstallCharacter {
            character: Box::new(combat_character(8, 1)),
        });
        let mut setup = duel_setup();
        setup.enemy_hp = 100;
        setup.enemy_ac = 20;
        engine.dispatch(GameCommand::StartDuel {
            setup: Box::new(setup),
        });

        let events = engine.dispatch(GameCommand::CombatAction {
            action: CombatAction::CastLeveledSpell,
        });

        assert!(
            events
                .iter()
                .any(|event| matches!(event, GameEvent::CombatSpellSlotSpent { level: 1 }))
        );
        assert_eq!(
            engine
                .state()
                .player_character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[0]
                .remaining,
            0
        );
        Ok(())
    }

    #[test]
    fn item_is_consumed_once_and_escape_routes_without_enemy_turn() -> Result<(), crate::IdError> {
        let mut item_engine = engine()?;
        item_engine.dispatch(GameCommand::InstallCharacter {
            character: Box::new(combat_character(4, 0)),
        });
        item_engine.dispatch(GameCommand::StartDuel {
            setup: Box::new(duel_setup()),
        });

        let item_events = item_engine.dispatch(GameCommand::CombatAction {
            action: CombatAction::UseItem,
        });
        assert!(
            item_events
                .iter()
                .any(|event| matches!(event, GameEvent::CombatItemConsumed))
        );
        assert_eq!(item_engine.state().player_character.as_ref().unwrap().hp, 7);

        let mut escape_engine = engine()?;
        escape_engine.dispatch(GameCommand::InstallCharacter {
            character: Box::new(combat_character(8, 0)),
        });
        escape_engine.dispatch(GameCommand::StartDuel {
            setup: Box::new(duel_setup()),
        });
        let escape_events = escape_engine.dispatch(GameCommand::CombatAction {
            action: CombatAction::AttemptEscape,
        });
        assert!(escape_events.iter().any(|event| {
            matches!(
                event,
                GameEvent::CombatEnded {
                    outcome: CombatOutcome::Escaped,
                    ..
                }
            )
        }));
        assert_eq!(
            escape_engine.state().active_scene,
            ContentId::new("test.escape")?
        );
        assert!(!escape_events.iter().any(|event| {
            matches!(
                event,
                GameEvent::CombatAttackResolved {
                    attacker: CombatActor::Enemy,
                    ..
                }
            )
        }));
        Ok(())
    }

    #[test]
    fn enemy_damage_routes_to_defeat() -> Result<(), crate::IdError> {
        let mut engine = engine()?;
        engine.dispatch(GameCommand::InstallCharacter {
            character: Box::new(combat_character(1, 0)),
        });
        let mut setup = duel_setup();
        setup.enemy_hp = 100;
        setup.enemy_ac = 20;
        engine.dispatch(GameCommand::StartDuel {
            setup: Box::new(setup),
        });

        let events = engine.dispatch(GameCommand::CombatAction {
            action: CombatAction::CastCantrip,
        });

        assert!(events.iter().any(|event| {
            matches!(
                event,
                GameEvent::CombatEnded {
                    outcome: CombatOutcome::Defeat,
                    ..
                }
            )
        }));
        assert_eq!(engine.state().active_scene, ContentId::new("test.defeat")?);
        assert_eq!(engine.state().player_character.as_ref().unwrap().hp, 0);
        Ok(())
    }

    #[test]
    fn combat_save_and_resume_preserves_the_next_route() -> Result<(), crate::IdError> {
        let mut original = engine()?;
        original.dispatch(GameCommand::InstallCharacter {
            character: Box::new(combat_character(8, 1)),
        });
        original.dispatch(GameCommand::StartDuel {
            setup: Box::new(duel_setup()),
        });
        let saved_state = original.state().clone();
        let expected = original.dispatch(GameCommand::CombatAction {
            action: CombatAction::CastCantrip,
        });

        let mut resumed = GameEngine::new(saved_state, 999);
        let actual = resumed.dispatch(GameCommand::CombatAction {
            action: CombatAction::CastCantrip,
        });

        assert_eq!(actual, expected);
        assert_eq!(resumed.state().active_scene, original.state().active_scene);
        assert_eq!(resumed.state().rng_counter, original.state().rng_counter);
        Ok(())
    }

    #[test]
    fn interrupted_journey_resume_preserves_selected_event_and_arrival()
    -> Result<(), crate::IdError> {
        let grounds = ContentId::new("world.grounds")?;
        let row = ContentId::new("world.row")?;
        let event = TravelEventSetup {
            id: ContentId::new("event.letter")?,
            title: "Lost letter".to_owned(),
            description: "A sealed letter waits beneath a bench.".to_owned(),
            flag_key: Some("found-letter".to_owned()),
            flag_value: Some(1),
            target_scene: None,
        };
        let mut state = GameState::new(ContentId::new("test.scene")?);
        state.world = Some(WorldState::new(grounds.clone(), true, Vec::new()));
        let mut original = GameEngine::new(state, 7);
        original.dispatch(GameCommand::StartTravel {
            journey: Box::new(crate::JourneySetup {
                route_id: ContentId::new("route.grounds-row")?,
                from: grounds,
                to: row.clone(),
                distance: 2,
                event_slots: vec![vec![event], Vec::new()],
                destination_can_rest: false,
            }),
        });
        original.dispatch(GameCommand::AdvanceJourney);
        let saved_state = original.state().clone();
        let planned = saved_state
            .world
            .as_ref()
            .and_then(|world| world.journey.as_ref())
            .and_then(|journey| journey.planned_events.first())
            .and_then(Option::as_ref)
            .map(|event| event.id.clone());
        let expected = original.dispatch(GameCommand::AdvanceJourney);

        let mut resumed = GameEngine::new(saved_state, 999);
        let actual = resumed.dispatch(GameCommand::AdvanceJourney);

        assert_eq!(actual, expected);
        assert_eq!(planned, Some(ContentId::new("event.letter")?));
        assert_eq!(
            resumed.state().world.as_ref().unwrap().current_location,
            row
        );
        assert!(resumed.state().world.as_ref().unwrap().journey.is_none());
        assert_eq!(resumed.state().flags.get("found-letter"), Some(&1));
        Ok(())
    }

    #[test]
    fn rest_advances_clock_fires_schedule_and_recovers_hp() -> Result<(), crate::IdError> {
        let mut state = GameState::new(ContentId::new("test.scene")?);
        state.player_character = Some(combat_character(1, 0));
        state.world = Some(WorldState::new(
            ContentId::new("world.grounds")?,
            true,
            vec![ScheduleHookSetup {
                id: ContentId::new("schedule.bell")?,
                at_minute: 480,
                flag_key: Some("bell-rang".to_owned()),
                flag_value: Some(1),
                target_scene: None,
            }],
        ));
        let mut engine = GameEngine::new(state, 7);

        let events = engine.dispatch(GameCommand::Rest);

        assert!(
            events
                .iter()
                .any(|event| matches!(event, GameEvent::ScheduleHookTriggered { .. }))
        );
        assert_eq!(
            engine.state().world.as_ref().unwrap().clock.total_minutes,
            480
        );
        assert_eq!(engine.state().flags.get("bell-rang"), Some(&1));
        assert_eq!(engine.state().player_character.as_ref().unwrap().hp, 8);
        Ok(())
    }

    #[test]
    fn root_rest_recovers_long_rest_resources_and_spell_slots() -> Result<(), crate::IdError> {
        let (mut state, ruleset, _) = level_up_fixture()?;
        let mut legacy = combat_character(1, 0);
        legacy.spellcasting.slots[0] = SpellSlotState {
            remaining: 1,
            maximum: 2,
        };
        state.player_character = Some(legacy);
        state.world = Some(WorldState::new(
            ContentId::new("test.location.rest")?,
            true,
            Vec::new(),
        ));
        let before = state.clone();
        let magic_rules = MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fallback magic rules are valid");
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            ruleset.clone(),
            LootRules::default(),
            magic_rules.clone(),
        );

        let events = engine.dispatch(GameCommand::Rest);

        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(
            character.resources[&ContentId::new("test.resource.sorcery-points")?],
            CharacterResource {
                current: 2,
                maximum: 2,
            }
        );
        assert_eq!(character.spellcasting.slots[&1].current, 2);
        assert_eq!(
            engine
                .state()
                .player_character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[0]
                .remaining,
            2
        );
        let sorcery_points = ContentId::new("test.resource.sorcery-points")?;
        let Some(GameEvent::Rested {
            resources,
            spell_slots,
            ..
        }) = events.last()
        else {
            panic!("rest should emit its recovery snapshot");
        };
        assert_eq!(
            resources.get(&sorcery_points),
            Some(&CharacterResource {
                current: 2,
                maximum: 2,
            })
        );
        assert_eq!(spell_slots.get(&1).map(|slot| slot.current), Some(2));

        let mut replayed = before;
        apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &ruleset,
            &magic_rules,
        );
        assert_eq!(replayed.character, engine.state().character);
        assert_eq!(replayed.player_character, engine.state().player_character);
        Ok(())
    }
}
