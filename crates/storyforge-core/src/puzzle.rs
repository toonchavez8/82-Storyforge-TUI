use std::collections::BTreeSet;

use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::{ContentId, GameState, InventoryRules, ProficiencyDomain, QuestRules};

/// A rune available in a sequence puzzle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleRune {
    /// Stable rune identifier within this puzzle.
    pub id: ContentId,
    /// Player-facing rune name.
    pub title: String,
}

/// A stack of items spent on a puzzle action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleItemCost {
    /// Stackable item to spend.
    pub item: ContentId,
    /// Number of items to spend.
    pub quantity: u32,
}

/// An authored hint with optional proficiency, story, and item requirements.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleHint {
    /// Stable hint identifier within the puzzle.
    pub id: ContentId,
    /// Name shown before requesting the hint.
    pub title: String,
    /// Text shown when the hint is revealed.
    pub text: String,
    /// Optional zero-based solution position to reveal.
    #[serde(default)]
    pub position: Option<usize>,
    /// Optional required skill proficiency.
    #[serde(default)]
    pub required_skill: Option<ContentId>,
    /// Optional story flag that must be set to one.
    #[serde(default)]
    pub required_flag: Option<String>,
    /// Optional item cost paid on first reveal.
    #[serde(default)]
    pub cost: Option<PuzzleItemCost>,
}

/// A location-bound puzzle with ordered answer options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleDefinition {
    /// Stable campaign identifier.
    pub id: ContentId,
    /// Player-facing title.
    pub title: String,
    /// Player-facing description.
    pub description: String,
    /// Location where the puzzle can be operated.
    pub location: ContentId,
    /// Available runes, in authored order.
    pub runes: Vec<PuzzleRune>,
    /// Number of answer positions.
    pub length: usize,
    /// Reasoning required by the puzzle. Older catalogs use a seeded sequence.
    #[serde(default)]
    pub kind: crate::PuzzleKind,
    /// Available hints.
    #[serde(default)]
    pub hints: Vec<PuzzleHint>,
    /// Cost to resolve one position.
    #[serde(default)]
    pub bypass_cost: Option<PuzzleItemCost>,
    /// Cost to clear an unsuccessful submission.
    #[serde(default)]
    pub reset_cost: Option<PuzzleItemCost>,
    /// Flag set to one when the puzzle is solved.
    pub success_flag: String,
    /// Counter increased on an incorrect submission.
    pub pressure_flag: String,
}

impl PuzzleDefinition {
    /// Checks the puzzle's internal structure and hint positions.
    ///
    /// # Errors
    /// Returns a description of an invalid definition.
    pub fn validate(&self) -> Result<(), String> {
        let mut runes = BTreeSet::new();
        let mut hints = BTreeSet::new();
        if self.title.trim().is_empty()
            || self.description.trim().is_empty()
            || self.length == 0
            || self.length > 32
            || self.runes.len() > 16
            || self.success_flag.trim().is_empty()
            || self.pressure_flag.trim().is_empty()
            || self.success_flag == self.pressure_flag
            || self
                .runes
                .iter()
                .any(|rune| rune.title.trim().is_empty() || !runes.insert(&rune.id))
            || !self.kind.validate(self)
            || self.hints.iter().any(|hint| {
                hint.title.trim().is_empty()
                    || hint.text.trim().is_empty()
                    || !hints.insert(&hint.id)
                    || hint
                        .position
                        .is_some_and(|position| position >= self.length)
                    || hint
                        .required_flag
                        .as_ref()
                        .is_some_and(|flag| flag.trim().is_empty())
            })
            || self
                .hints
                .iter()
                .filter_map(|hint| hint.cost.as_ref())
                .chain(self.bypass_cost.iter())
                .chain(self.reset_cost.iter())
                .any(|cost| cost.quantity == 0)
        {
            return Err(format!(
                "puzzle `{}` has invalid runes, hints, flags, or costs",
                self.id
            ));
        }
        Ok(())
    }
}

/// Saved state for a single generated sequence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleProgress {
    /// Stable seed used to generate the solution.
    pub seed: u64,
    /// Generated solution, retained across resets and saves.
    pub solution: Vec<ContentId>,
    /// Positions resolved by spending a bypass item.
    pub bypassed: BTreeSet<usize>,
    /// Hints already paid for and revealed.
    pub revealed_hints: BTreeSet<ContentId>,
    /// Most recent submitted answers for unresolved positions.
    pub last_answer: Vec<ContentId>,
    /// Number of valid submissions.
    pub attempts: u32,
    /// Whether the solution has been completed.
    pub solved: bool,
}

/// Actions available for a sequence puzzle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PuzzleCommand {
    /// Create the seeded instance at its location.
    Start {
        /// Puzzle to start.
        puzzle: ContentId,
    },
    /// Submit runes for the remaining positions in order.
    Submit {
        /// Active puzzle.
        puzzle: ContentId,
        /// Answers for positions not yet bypassed.
        answer: Vec<ContentId>,
    },
    /// Reveal an available hint.
    Hint {
        /// Active puzzle.
        puzzle: ContentId,
        /// Hint to reveal.
        hint: ContentId,
    },
    /// Spend the configured item to resolve one position.
    Bypass {
        /// Active puzzle.
        puzzle: ContentId,
        /// Zero-based position to resolve.
        position: usize,
    },
    /// Clear the last submission while retaining the instance and hints.
    Reset {
        /// Active puzzle.
        puzzle: ContentId,
    },
}

impl PuzzleCommand {
    /// Returns the puzzle addressed by this action.
    #[must_use]
    pub const fn puzzle(&self) -> &ContentId {
        match self {
            Self::Start { puzzle }
            | Self::Submit { puzzle, .. }
            | Self::Hint { puzzle, .. }
            | Self::Bypass { puzzle, .. }
            | Self::Reset { puzzle } => puzzle,
        }
    }
}

/// A checked change to a story flag or pressure counter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleFlagChange {
    /// Flag affected by the transition.
    pub key: String,
    /// Previous value, if set.
    pub previous: Option<i32>,
    /// New value.
    pub current: i32,
}

/// Replayable puzzle transition and its associated costs and effects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleTransition {
    /// Action that produced this transition.
    pub command: PuzzleCommand,
    /// Previous instance, absent on start.
    pub previous: Option<PuzzleProgress>,
    /// Updated instance.
    pub current: PuzzleProgress,
    /// Item cost paid by this action.
    pub spent: Option<PuzzleItemCost>,
    /// Success or pressure change caused by this action.
    pub flag: Option<PuzzleFlagChange>,
}

fn solution(seed: u64, definition: &PuzzleDefinition) -> Vec<ContentId> {
    if !matches!(definition.kind, crate::PuzzleKind::Sequence) {
        return definition
            .kind
            .authored_solution(definition)
            .unwrap_or_default();
    }
    let mut runes = definition
        .runes
        .iter()
        .map(|rune| rune.id.clone())
        .collect::<Vec<_>>();
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    for index in (1..runes.len()).rev() {
        let bound = u64::try_from(index + 1).unwrap_or(1);
        let selected = usize::try_from(rng.next_u64() % bound).unwrap_or(0);
        runes.swap(index, selected);
    }
    runes.truncate(definition.length);
    runes
}

fn instance_seed(game_seed: u64, id: &ContentId) -> u64 {
    id.as_str()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64 ^ game_seed, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
        })
}

fn flag_change(state: &GameState, key: &str, value: i32) -> PuzzleFlagChange {
    PuzzleFlagChange {
        key: key.to_owned(),
        previous: state.flags.get(key).copied(),
        current: value,
    }
}

/// Plans a puzzle action without changing state or spending items.
pub(crate) fn plan(
    state: &GameState,
    rules: &QuestRules,
    inventory: &InventoryRules,
    command: &PuzzleCommand,
) -> Result<PuzzleTransition, String> {
    let definition = rules
        .puzzle(command.puzzle())
        .ok_or_else(|| "unknown puzzle".to_owned())?;
    let world = state
        .world
        .as_ref()
        .ok_or_else(|| "puzzles require a world location".to_owned())?;
    if state.character.is_none()
        || state.combat.is_some()
        || world.journey.is_some()
        || world.current_location != definition.location
    {
        return Err(
            "the puzzle is available only at its location outside a duel or journey".to_owned(),
        );
    }
    let previous = state.puzzles.get(&definition.id).cloned();
    if matches!(command, PuzzleCommand::Start { .. }) {
        if previous.is_some() {
            return Err("the puzzle has already been started".to_owned());
        }
        let seed = instance_seed(state.rng_seed, &definition.id);
        return Ok(PuzzleTransition {
            command: command.clone(),
            previous,
            spent: None,
            flag: None,
            current: PuzzleProgress {
                seed,
                solution: solution(seed, definition),
                bypassed: BTreeSet::new(),
                revealed_hints: BTreeSet::new(),
                last_answer: Vec::new(),
                attempts: 0,
                solved: false,
            },
        });
    }
    let mut current = previous
        .clone()
        .ok_or_else(|| "start the puzzle first".to_owned())?;
    let valid_solution = match definition.kind {
        crate::PuzzleKind::Sequence => current.solution == solution(current.seed, definition),
        _ => definition
            .kind
            .matches_authored_solution(definition, &current.solution),
    };
    if current.seed != instance_seed(state.rng_seed, &definition.id)
        || !valid_solution
        || current
            .bypassed
            .iter()
            .any(|position| *position >= definition.length)
        || current
            .revealed_hints
            .iter()
            .any(|id| !definition.hints.iter().any(|hint| &hint.id == id))
    {
        return Err("the saved puzzle does not match its definition".to_owned());
    }
    if current.solved {
        return Err("the puzzle is already solved".to_owned());
    }
    let (spent, flag) = advance(state, definition, command, &mut current)?;
    if let Some(cost) = &spent {
        state
            .inventory
            .clone()
            .remove_stack(&cost.item, cost.quantity, inventory)
            .map_err(|error| error.to_string())?;
    }
    Ok(PuzzleTransition {
        command: command.clone(),
        previous,
        current,
        spent,
        flag,
    })
}

fn advance(
    state: &GameState,
    definition: &PuzzleDefinition,
    command: &PuzzleCommand,
    current: &mut PuzzleProgress,
) -> Result<(Option<PuzzleItemCost>, Option<PuzzleFlagChange>), String> {
    let mut spent = None;
    let mut flag = None;
    match command {
        PuzzleCommand::Start { .. } => unreachable!(),
        PuzzleCommand::Submit { answer, .. } => {
            if answer.len() != definition.length - current.bypassed.len()
                || answer
                    .iter()
                    .any(|id| !definition.runes.iter().any(|rune| &rune.id == id))
            {
                return Err("submit one available rune for each unresolved position".to_owned());
            }
            let expected = current
                .solution
                .iter()
                .enumerate()
                .filter(|(index, _)| !current.bypassed.contains(index))
                .map(|(_, rune)| rune);
            current.solved = expected.eq(answer.iter());
            current.last_answer.clone_from(answer);
            current.attempts = current
                .attempts
                .checked_add(1)
                .ok_or_else(|| "too many attempts".to_owned())?;
            if !current.solved {
                let pressure = state
                    .flags
                    .get(&definition.pressure_flag)
                    .copied()
                    .unwrap_or(0)
                    .checked_add(1)
                    .ok_or_else(|| "puzzle pressure has reached its limit".to_owned())?;
                flag = Some(flag_change(state, &definition.pressure_flag, pressure));
            }
        }
        PuzzleCommand::Hint { hint, .. } => {
            let hint = definition
                .hints
                .iter()
                .find(|entry| &entry.id == hint)
                .ok_or_else(|| "unknown puzzle hint".to_owned())?;
            if current.revealed_hints.contains(&hint.id) {
                return Err("this hint has already been revealed".to_owned());
            }
            if hint.required_skill.as_ref().is_some_and(|skill| {
                !state
                    .character
                    .as_ref()
                    .and_then(|character| character.proficiencies.get(&ProficiencyDomain::Skill))
                    .is_some_and(|skills| skills.contains(skill))
            }) || hint
                .required_flag
                .as_ref()
                .is_some_and(|key| state.flags.get(key) != Some(&1))
            {
                return Err("the hint requirements are not met".to_owned());
            }
            current.revealed_hints.insert(hint.id.clone());
            spent.clone_from(&hint.cost);
        }
        PuzzleCommand::Bypass { position, .. } => {
            if *position >= definition.length || !current.bypassed.insert(*position) {
                return Err("that puzzle position is unavailable".to_owned());
            }
            spent = Some(
                definition
                    .bypass_cost
                    .clone()
                    .ok_or_else(|| "bypassing is unavailable".to_owned())?,
            );
            current.last_answer.clear();
            current.solved = current.bypassed.len() == definition.length;
        }
        PuzzleCommand::Reset { .. } => {
            if current.last_answer.is_empty() {
                return Err("there is no submission to reset".to_owned());
            }
            current.last_answer.clear();
            spent.clone_from(&definition.reset_cost);
        }
    }
    if current.solved {
        flag = Some(flag_change(state, &definition.success_flag, 1));
    }
    Ok((spent, flag))
}

/// Applies only a transition regenerated from the current state and definitions.
pub(crate) fn apply(
    state: &mut GameState,
    event: &PuzzleTransition,
    rules: &QuestRules,
    inventory: &InventoryRules,
) -> bool {
    if plan(state, rules, inventory, &event.command).as_ref() != Ok(event) {
        return false;
    }
    if let Some(cost) = &event.spent
        && state
            .inventory
            .remove_stack(&cost.item, cost.quantity, inventory)
            .is_err()
    {
        return false;
    }
    if let Some(flag) = &event.flag {
        state.flags.insert(flag.key.clone(), flag.current);
    }
    state
        .puzzles
        .insert(event.command.puzzle().clone(), event.current.clone());
    true
}

#[cfg(test)]
mod tests {
    use crate::{
        CharacterAggregate, ContentId, GameCommand, GameEngine, GameEvent, GameState, Inventory,
        InventoryItemRules, InventoryRules, ProficiencyDomain, PuzzleCommand, PuzzleDefinition,
        PuzzleHint, PuzzleItemCost, PuzzleRune, QuestRules, WorldState,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn fixture() -> (GameEngine, QuestRules, InventoryRules, ContentId) {
        let puzzle = id("test.puzzle.runes");
        let chalk = id("test.item.chalk");
        let cost = PuzzleItemCost {
            item: chalk.clone(),
            quantity: 1,
        };
        let definition = PuzzleDefinition {
            id: puzzle.clone(),
            title: "Runes".to_owned(),
            description: "Open the passage".to_owned(),
            location: id("test.location.hall"),
            runes: ["dawn", "rain", "leaf", "stone"]
                .map(|name| PuzzleRune {
                    id: id(&format!("test.rune.{name}")),
                    title: name.to_owned(),
                })
                .into(),
            length: 3,
            kind: crate::PuzzleKind::Sequence,
            hints: vec![PuzzleHint {
                id: id("test.hint.first"),
                title: "Inspect".to_owned(),
                text: "First mark".to_owned(),
                position: Some(0),
                required_skill: Some(id("test.skill.investigation")),
                required_flag: None,
                cost: None,
            }],
            bypass_cost: Some(cost.clone()),
            reset_cost: Some(cost),
            success_flag: "passage".to_owned(),
            pressure_flag: "alarm".to_owned(),
        };
        let rules = QuestRules::default().with_puzzles([definition]).unwrap();
        let mut inventory_rules = InventoryRules::default();
        inventory_rules
            .insert(
                chalk.clone(),
                InventoryItemRules {
                    slot_cost: 1,
                    stack_limit: Some(10),
                    quest_item: false,
                    equipment_slot: None,
                    equipment_requirements: Vec::new(),
                    requires_attunement: false,
                    attunement_requirements: Vec::new(),
                    incompatible_equipment_tags: std::collections::BTreeSet::default(),
                },
            )
            .unwrap();
        let mut state = GameState::new(id("test.scene.hall"));
        state.world = Some(WorldState::new(id("test.location.hall"), true, Vec::new()));
        let mut character = CharacterAggregate::new(id("test.ruleset"), "test".to_owned());
        character
            .proficiencies
            .entry(ProficiencyDomain::Skill)
            .or_default()
            .insert(id("test.skill.investigation"));
        state.character = Some(character);
        state.inventory = Inventory::new(10);
        state
            .inventory
            .add_stack(chalk, 4, &inventory_rules)
            .unwrap();
        let engine = GameEngine::new_with_inventory_rules(state, 42, inventory_rules.clone())
            .with_quest_rules(rules.clone());
        (engine, rules, inventory_rules, puzzle)
    }

    #[test]
    fn sequence_costs_hints_reset_and_solution_replay_after_resume() {
        let (mut engine, rules, inventory, puzzle) = fixture();
        let initial = engine.state().clone();
        let mut history = Vec::new();
        let mut dispatch = |engine: &mut GameEngine, command| {
            let events = engine.dispatch(GameCommand::Puzzle(Box::new(command)));
            history.extend(events.iter().cloned());
            events
        };
        dispatch(
            &mut engine,
            PuzzleCommand::Start {
                puzzle: puzzle.clone(),
            },
        );
        let original = engine.state().puzzles[&puzzle].clone();
        let wrong = vec![original.solution[0].clone(); 3];
        dispatch(
            &mut engine,
            PuzzleCommand::Submit {
                puzzle: puzzle.clone(),
                answer: wrong,
            },
        );
        assert_eq!(engine.state().flags["alarm"], 1);
        dispatch(
            &mut engine,
            PuzzleCommand::Reset {
                puzzle: puzzle.clone(),
            },
        );
        assert_eq!(engine.state().puzzles[&puzzle].seed, original.seed);
        assert_eq!(engine.state().puzzles[&puzzle].solution, original.solution);
        dispatch(
            &mut engine,
            PuzzleCommand::Hint {
                puzzle: puzzle.clone(),
                hint: id("test.hint.first"),
            },
        );
        dispatch(
            &mut engine,
            PuzzleCommand::Bypass {
                puzzle: puzzle.clone(),
                position: 1,
            },
        );
        let chalk = id("test.item.chalk");
        assert_eq!(engine.state().inventory.stacks()[&chalk], 2);
        let saved: GameState = ron::from_str(&ron::to_string(engine.state()).unwrap()).unwrap();
        let mut resumed = GameEngine::new_with_inventory_rules(saved, 99, inventory.clone())
            .with_quest_rules(rules.clone());
        let answer = [original.solution[0].clone(), original.solution[2].clone()].to_vec();
        dispatch(
            &mut resumed,
            PuzzleCommand::Submit {
                puzzle: puzzle.clone(),
                answer,
            },
        );
        assert!(resumed.state().puzzles[&puzzle].solved);
        assert_eq!(resumed.state().flags["passage"], 1);

        let mut replay = initial.clone();
        crate::apply_events_with_crafting_and_quest_rules(
            &mut replay,
            &history,
            &inventory,
            &crate::LootRules::default(),
            &crate::RulesetCatalog::default(),
            &crate::MagicRules::default(),
            &crate::CraftingRules::default(),
            &rules,
        );
        assert_eq!(replay.puzzles, resumed.state().puzzles);
        assert_eq!(replay.flags, resumed.state().flags);
        assert_eq!(replay.inventory, resumed.state().inventory);
        let mut forged = history[0].clone();
        if let GameEvent::PuzzleChanged(transition) = &mut forged {
            transition.current.solution.reverse();
        }
        let mut rejected = initial.clone();
        crate::apply_events_with_crafting_and_quest_rules(
            &mut rejected,
            &[forged],
            &inventory,
            &crate::LootRules::default(),
            &crate::RulesetCatalog::default(),
            &crate::MagicRules::default(),
            &crate::CraftingRules::default(),
            &rules,
        );
        assert_eq!(rejected, initial);
    }

    #[test]
    fn invalid_actions_do_not_spend_items_or_change_progress() {
        let (mut engine, _, _, puzzle) = fixture();
        let send = |engine: &mut GameEngine, command| {
            engine.dispatch(GameCommand::Puzzle(Box::new(command)))
        };
        send(
            &mut engine,
            PuzzleCommand::Start {
                puzzle: puzzle.clone(),
            },
        );
        let before = engine.state().clone();
        for command in [
            PuzzleCommand::Start {
                puzzle: puzzle.clone(),
            },
            PuzzleCommand::Submit {
                puzzle: puzzle.clone(),
                answer: vec![id("test.rune.missing")],
            },
            PuzzleCommand::Bypass {
                puzzle: puzzle.clone(),
                position: 3,
            },
            PuzzleCommand::Reset {
                puzzle: puzzle.clone(),
            },
            PuzzleCommand::Hint {
                puzzle,
                hint: id("test.hint.missing"),
            },
        ] {
            assert!(matches!(
                send(&mut engine, command).as_slice(),
                [GameEvent::CommandRejected { .. }]
            ));
            assert_eq!(engine.state().puzzles, before.puzzles);
            assert_eq!(engine.state().inventory, before.inventory);
            assert_eq!(engine.state().flags, before.flags);
            assert_eq!(engine.state().rng_counter, before.rng_counter);
        }
    }

    #[test]
    fn missing_requirements_and_costs_leave_the_instance_unchanged() {
        let (mut engine, rules, inventory, puzzle) = fixture();
        engine.dispatch(GameCommand::Puzzle(Box::new(PuzzleCommand::Start {
            puzzle: puzzle.clone(),
        })));
        let mut state = engine.state().clone();
        state.character.as_mut().unwrap().proficiencies.clear();
        state
            .inventory
            .remove_stack(&id("test.item.chalk"), 4, &inventory)
            .unwrap();
        let mut resumed =
            GameEngine::new_with_inventory_rules(state, 42, inventory).with_quest_rules(rules);
        let before = resumed.state().clone();
        for command in [
            PuzzleCommand::Hint {
                puzzle: puzzle.clone(),
                hint: id("test.hint.first"),
            },
            PuzzleCommand::Bypass {
                puzzle: puzzle.clone(),
                position: 0,
            },
        ] {
            assert!(matches!(
                resumed
                    .dispatch(GameCommand::Puzzle(Box::new(command)))
                    .as_slice(),
                [GameEvent::CommandRejected { .. }]
            ));
            let mut after = resumed.state().clone();
            after.event_log.clone_from(&before.event_log);
            assert_eq!(after, before);
        }

        let mut forged = before;
        let progress = forged.puzzles.get_mut(&puzzle).unwrap();
        progress.seed = progress.seed.wrapping_add(1);
        progress.solution =
            super::solution(progress.seed, engine.puzzle_definitions().next().unwrap());
        let mut resumed = GameEngine::new(forged, 42).with_quest_rules(
            QuestRules::default()
                .with_puzzles(engine.puzzle_definitions().cloned())
                .unwrap(),
        );
        let before = resumed.state().clone();
        assert!(matches!(
            resumed
                .dispatch(GameCommand::Puzzle(Box::new(PuzzleCommand::Reset {
                    puzzle
                })))
                .as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        let mut after = resumed.state().clone();
        after.event_log.clone_from(&before.event_log);
        assert_eq!(after, before);
    }
}
