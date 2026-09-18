use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::{
    CombatAction, CombatActor, CombatOutcome, CombatState, CombatTarget, DiceGroup, DiceRoll,
    DiceRollRequest, DuelSetup, GameCommand, GameEvent, GameState, JourneySetup,
    SceneChoiceSelection, SceneEffect, ability_modifier, proficiency_bonus, roll_dice,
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
    pub fn new(mut state: GameState, seed: u64) -> Self {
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
        Self { state, rng }
    }

    /// Returns an immutable reference to the current game state.
    ///
    /// Callers can inspect the state without being able to modify it directly.
    #[must_use]
    pub fn state(&self) -> &GameState {
        &self.state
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
        let events = handle_command_with_rng(&self.state, &command, &mut self.rng);

        // Apply the resulting events to the game state.
        apply_events(&mut self.state, &events);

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
    let mut rng = ChaCha8Rng::seed_from_u64(state.rng_seed);
    for _ in 0..state.rng_counter {
        let _ = rng.next_u32();
    }
    handle_command_with_rng(state, command, &mut rng)
}

/// Converts a command into events using the engine-owned random stream.
#[must_use]
fn handle_command_with_rng(
    state: &GameState,
    command: &GameCommand,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let choice_count = match command {
        GameCommand::SelectNextChoice { choice_count }
        | GameCommand::SelectPreviousChoice { choice_count } => *choice_count,
        GameCommand::InstallCharacter { character } => {
            return if state.player_character.is_some() {
                vec![GameEvent::CommandRejected {
                    reason: "a player character is already installed".to_owned(),
                }]
            } else {
                vec![GameEvent::CharacterInstalled {
                    character: character.clone(),
                }]
            };
        }
        GameCommand::InstallCharacterAggregate { character } => {
            return if state.character.is_some() {
                vec![GameEvent::CommandRejected {
                    reason: "a generic character aggregate is already installed".to_owned(),
                }]
            } else {
                vec![GameEvent::CharacterAggregateInstalled {
                    character: character.clone(),
                }]
            };
        }
        GameCommand::InstallWorld { world } => {
            return if state.world.is_some() {
                vec![GameEvent::CommandRejected {
                    reason: "campaign world data is already installed".to_owned(),
                }]
            } else {
                vec![GameEvent::WorldInstalled {
                    world: world.clone(),
                }]
            };
        }
        GameCommand::ChooseSceneChoice { choice } => {
            return resolve_scene_choice(state, choice, rng);
        }
        GameCommand::RollDice { request } => {
            return roll_request(request, rng);
        }
        GameCommand::StartDuel { setup } => {
            return start_duel(state, setup);
        }
        GameCommand::CombatAction { action } => {
            return resolve_combat_action(state, *action, rng);
        }
        GameCommand::StartTravel { journey } => {
            return start_travel(state, journey, rng);
        }
        GameCommand::AdvanceJourney => {
            return advance_journey(state);
        }
        GameCommand::Rest => {
            return rest(state);
        }
    };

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
        GameCommand::InstallCharacter { .. } => unreachable!("installation handled above"),
        GameCommand::InstallCharacterAggregate { .. } => {
            unreachable!("aggregate installation handled above")
        }
        GameCommand::InstallWorld { .. } => unreachable!("world installation handled above"),
        GameCommand::ChooseSceneChoice { .. } => unreachable!("choice resolution handled above"),
        GameCommand::RollDice { .. } => unreachable!("dice rolling handled above"),
        GameCommand::StartDuel { .. } => unreachable!("duel start handled above"),
        GameCommand::CombatAction { .. } => unreachable!("combat action handled above"),
        GameCommand::StartTravel { .. } | GameCommand::AdvanceJourney | GameCommand::Rest => {
            unreachable!("world command handled above")
        }
    };
    let next_turn = state.turn.saturating_add(1);
    vec![
        GameEvent::ChoiceSelectionChanged { previous, current },
        GameEvent::TurnAdvanced { turn: next_turn },
    ]
}

/// Resolves a visible scene choice, including effects and an optional check.
fn resolve_scene_choice(
    state: &GameState,
    choice: &SceneChoiceSelection,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    if choice.disabled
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
    let mut flags = state.flags.clone();
    for effect in &choice.effects {
        let (key, value) = match effect {
            SceneEffect::SetFlag { key, value } => (key.clone(), *value),
            SceneEffect::AddFlag { key, amount } => (
                key.clone(),
                flags.get(key).copied().unwrap_or_default() + amount,
            ),
        };
        flags.insert(key.clone(), value);
        events.push(GameEvent::FlagChanged { key, value });
    }

    let target = if let Some(check) = &choice.check {
        let modifier = state.player_character.as_ref().map_or(0, |character| {
            i16::from(ability_modifier(character.abilities.get(check.ability)))
        }) + check.modifier;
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
fn rest(state: &GameState) -> Vec<GameEvent> {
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
    let Some(character) = &state.player_character else {
        return vec![GameEvent::CommandRejected {
            reason: "a player character is required before resting".to_owned(),
        }];
    };
    let max_hp = i32::from(8 + ability_modifier(character.abilities.constitution));
    let mut events = advance_clock_events(state, 480);
    events.push(GameEvent::Rested { hp: max_hp });
    events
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
    let Some(character) = &state.player_character else {
        return vec![GameEvent::CommandRejected {
            reason: "a player character is required for combat".to_owned(),
        }];
    };

    let mut events = vec![GameEvent::CombatActionDeclared { action }];
    let mut player_hp = character.hp;
    let casting_ability = character.spellcasting.casting_ability;
    let casting_modifier = i16::from(ability_modifier(character.abilities.get(casting_ability)));
    let attack_modifier = casting_modifier + i16::from(proficiency_bonus(character.level));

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
            let attack = roll_attack(
                rng,
                &format!("{} attack", combat.setup.enemy_name),
                attack_modifier,
            );
            let Some(attack) = attack else {
                return vec![GameEvent::CommandRejected {
                    reason: "the attack dice could not be rolled".to_owned(),
                }];
            };
            let hit = attack.total >= i16::from(combat.setup.enemy_ac);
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
            let max_hp = i32::from(8 + ability_modifier(character.abilities.constitution));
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
            let escape_modifier = i16::from(ability_modifier(character.abilities.dexterity));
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

    append_enemy_turn(events, state, combat, player_hp, rng)
}

/// Rolls one d20 attack-style request with a supplied modifier.
fn roll_attack(rng: &mut ChaCha8Rng, label: &str, modifier: i16) -> Option<DiceRoll> {
    roll_dice(
        rng,
        &DiceRollRequest {
            label: label.to_owned(),
            dice: vec![DiceGroup {
                count: 1,
                sides: 20,
            }],
            modifier,
            mode: crate::RollMode::Normal,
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
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let Some(character) = &state.player_character else {
        return events;
    };
    let player_ac = i16::from(10 + ability_modifier(character.abilities.dexterity));
    let Some(attack) = roll_attack(
        rng,
        &format!("{} attack", combat.setup.enemy_name),
        i16::from(combat.setup.enemy_attack_bonus),
    ) else {
        return vec![GameEvent::CommandRejected {
            reason: "the enemy attack dice could not be rolled".to_owned(),
        }];
    };
    let hit = attack.total >= player_ac;
    events.push(GameEvent::DiceRolled {
        roll: Box::new(attack.clone()),
    });
    events.push(GameEvent::CombatAttackResolved {
        attacker: CombatActor::Enemy,
        total: attack.total,
        target_ac: u8::try_from(player_ac.max(0)).unwrap_or_default(),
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
    events.push(GameEvent::CombatRoundAdvanced {
        round: combat.round.saturating_add(1),
    });
    events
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
/// # Parameters
///
/// * `state` - Game state to update.
/// * `events` - Events to apply in chronological order.
#[expect(
    clippy::too_many_lines,
    reason = "the event applier keeps the complete state transition table auditable"
)]
pub fn apply_events(state: &mut GameState, events: &[GameEvent]) {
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

            GameEvent::WorldInstalled { world } => {
                state.world = Some((**world).clone());
            }

            GameEvent::FlagChanged { key, value } => {
                state.flags.insert(key.clone(), *value);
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
                    if let Some(character) = state.player_character.as_mut() {
                        character.hp = *remaining_hp;
                    }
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
            GameEvent::CombatPlayerHealed { hp } | GameEvent::Rested { hp } => {
                if let Some(character) = state.player_character.as_mut() {
                    character.hp = *hp;
                }
            }
            GameEvent::CombatRoundAdvanced { round } => {
                if let Some(combat) = state.combat.as_mut() {
                    combat.round = *round;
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
            GameEvent::CombatActionDeclared { .. }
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
        Ability, AbilityCheckDefinition, AbilityScores, CastingStyle, CombatAction, CombatActor,
        CombatOutcome, ContentId, DiceGroup, DiceRollRequest, DuelSetup, GameCommand, GameEngine,
        GameEvent, GameState, PlayerCharacter, RollMode, SceneChoiceSelection, SceneEffect,
        ScheduleHookSetup, SpellSlotState, SpellcastingState, TravelEventSetup, WorldState,
    };

    fn engine() -> Result<GameEngine, crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        Ok(GameEngine::new(GameState::new(scene), 42))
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
            item_heal: 4,
        }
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
    fn unavailable_scene_choice_is_rejected_without_side_effects() -> Result<(), crate::IdError> {
        let mut engine = engine()?;
        let before = engine.state().clone();

        let events = engine.dispatch(GameCommand::ChooseSceneChoice {
            choice: Box::new(SceneChoiceSelection {
                choice_id: "locked-route".to_owned(),
                disabled: true,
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
}
