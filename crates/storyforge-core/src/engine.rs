use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::{
    DiceRollRequest, GameCommand, GameEvent, GameState, SceneChoiceSelection, SceneEffect,
    ability_modifier, roll_dice,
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
        GameCommand::ChooseSceneChoice { choice } => {
            return resolve_scene_choice(state, choice, rng);
        }
        GameCommand::RollDice { request } => {
            return roll_request(request, rng);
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
        GameCommand::ChooseSceneChoice { .. } => unreachable!("choice resolution handled above"),
        GameCommand::RollDice { .. } => unreachable!("dice rolling handled above"),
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

            GameEvent::DiceRolled { .. } => {
                state.rng_counter = state.rng_counter.saturating_add(1);
            }

            GameEvent::SceneEntered { to, .. } => {
                state.active_scene = to.clone();
                state.selected_choice = 0;
                state.scene_history.push(to.clone());
            }

            // These events do not currently modify state. Future implementations
            // could increment statistics or write additional diagnostics here.
            GameEvent::SceneChoiceResolved { .. } | GameEvent::CommandRejected { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        Ability, AbilityCheckDefinition, ContentId, DiceGroup, DiceRollRequest, GameCommand,
        GameEngine, GameEvent, GameState, RollMode, SceneChoiceSelection, SceneEffect,
    };

    fn engine() -> Result<GameEngine, crate::IdError> {
        let scene = ContentId::new("academy.scene.arrival")?;
        Ok(GameEngine::new(GameState::new(scene), 42))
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
        assert_eq!(engine.state().rng_counter, 1);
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
}
