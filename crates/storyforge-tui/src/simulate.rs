//! Runs authored encounters through the same command handler as terminal play.

use std::{collections::BTreeSet, fs, io, path::Path};

use color_eyre::{Result, eyre::eyre};
use storyforge_content::{Severity, load_campaign, validate_campaign};
use storyforge_core::{
    BattlefieldActor, CombatAction, CombatObjectiveKind, CombatOutcome, DuelSetup, GameCommand,
    GameEngine, GameEvent, MagicEvent,
};
use storyforge_sim::{Outcome, Request, Run};

use crate::{app, headless_character};

fn actions(engine: &GameEngine) -> Vec<CombatAction> {
    let Some(combat) = engine.state().combat.as_ref() else {
        return Vec::new();
    };
    let tactics = combat
        .setup
        .battlefield
        .as_ref()
        .and_then(|field| field.tactics.as_ref());
    let required: BTreeSet<_> = tactics
        .into_iter()
        .flat_map(|value| &value.objectives)
        .filter(|objective| objective.required)
        .filter_map(|objective| match &objective.kind {
            CombatObjectiveKind::CompleteRitual { steps } => steps.iter().find(|step| {
                combat
                    .battlefield
                    .as_ref()
                    .is_some_and(|field| !field.disabled_interactables.contains(*step))
            }),
            CombatObjectiveKind::DisableInteractable(id)
            | CombatObjectiveKind::RetrieveItem {
                interactable: id, ..
            } => Some(id),
            _ => None,
        })
        .collect();
    let mut choices: Vec<_> = combat
        .available_interactables()
        .into_iter()
        .filter(|(_, item)| required.contains(&item.id))
        .map(|(index, _)| CombatAction::UseInteractable { index })
        .collect();
    if choices.is_empty()
        && let Some(field) = combat.battlefield.as_ref()
        && let Some(position) = field.positions.get(&BattlefieldActor::Player)
        && let Some(tactics) = tactics
    {
        let next = tactics
            .interactables
            .iter()
            .filter(|item| {
                required.contains(&item.id) && !field.disabled_interactables.contains(&item.id)
            })
            .min_by_key(|item| item.position.abs_diff(*position));
        if let Some(item) = next {
            let movement = if item.position > *position {
                CombatAction::MoveCloser
            } else {
                CombatAction::MoveAway
            };
            if engine.duel_movement_destination(movement).is_some() {
                choices.push(movement);
            }
        }
    }
    if choices.is_empty()
        && let Some(tactics) = tactics
        && let Some(field) = combat.battlefield.as_ref()
        && let Some(zone) = tactics
            .objectives
            .iter()
            .filter(|objective| {
                objective.required && !field.completed_objectives.contains(&objective.id)
            })
            .find_map(|objective| match &objective.kind {
                CombatObjectiveKind::ReachZone(id) => {
                    tactics.zones.iter().find(|zone| zone.id == *id)
                }
                CombatObjectiveKind::EscapeZone(id)
                    if tactics.objectives.iter().all(|other| {
                        !other.required
                            || matches!(other.kind, CombatObjectiveKind::EscapeZone(_))
                            || field.completed_objectives.contains(&other.id)
                    }) =>
                {
                    tactics.zones.iter().find(|zone| zone.id == *id)
                }
                _ => None,
            })
        && let Some(movement) = movement_toward_zone(engine, zone.start, zone.end)
    {
        choices.push(movement);
    }
    choices.push(CombatAction::CastCantrip);
    choices
}

fn movement_toward_zone(engine: &GameEngine, start: i32, end: i32) -> Option<CombatAction> {
    let field = engine.state().combat.as_ref()?.battlefield.as_ref()?;
    let player = *field.positions.get(&BattlefieldActor::Player)?;
    let opponent = *field.positions.get(&BattlefieldActor::Opponent)?;
    let direction = if player > opponent { -1 } else { 1 };
    let distance = i32::try_from(player.abs_diff(opponent)).ok()?;
    let zone_distance = |position: i32| {
        if position < start {
            position.abs_diff(start)
        } else if position > end {
            position.abs_diff(end)
        } else {
            0
        }
    };
    [CombatAction::MoveCloser, CombatAction::MoveAway]
        .into_iter()
        .filter_map(|action| {
            let remaining = i32::from(engine.duel_movement_destination(action)?);
            let destination = player.saturating_add((distance - remaining) * direction);
            let remaining_distance = zone_distance(destination);
            (remaining_distance < zone_distance(player)).then_some((remaining_distance, action))
        })
        .min_by_key(|(remaining_distance, _)| *remaining_distance)
        .map(|(_, action)| action)
}

fn count_magic(events: &[MagicEvent], run: &mut Run) {
    for event in events {
        match event {
            MagicEvent::SpellSlotSpent { .. } | MagicEvent::TemporarySpellSlotSpent { .. } => {
                run.slots_spent += 1;
            }
            MagicEvent::SpellCastResolved { resolution } => {
                run.sorcery_points_spent += u64::from(resolution.sorcery_points_spent);
            }
            _ => {}
        }
    }
}

fn record(events: &[GameEvent], run: &mut Run) -> Option<CombatOutcome> {
    for event in events {
        match event {
            GameEvent::Magic(events) => count_magic(events, run),
            GameEvent::TargetedSpellCast(cast) => count_magic(&cast.magic_events, run),
            GameEvent::CombatSpellSlotSpent { .. } => run.slots_spent += 1,
            GameEvent::CombatReactionChosen { .. } => run.reactions += 1,
            GameEvent::CombatObjectiveCompleted { objective } => {
                run.objectives.push(objective.to_string());
            }
            GameEvent::CombatEnded { outcome, .. } => return Some(*outcome),
            _ => {}
        }
    }
    None
}

fn run_encounter(
    mut engine: GameEngine,
    setup: &DuelSetup,
    max_rounds: u32,
) -> Result<Run, io::Error> {
    let mut run = Run {
        outcome: Outcome::Stalled,
        rounds: 0,
        player_hp: 0,
        slots_spent: 0,
        sorcery_points_spent: 0,
        reactions: 0,
        objectives: Vec::new(),
        reason: "round-limit".into(),
    };
    engine.dispatch(GameCommand::InstallCharacter {
        character: Box::new(headless_character(24)),
    });
    let start = engine.dispatch(GameCommand::StartDuel {
        setup: Box::new(setup.clone()),
    });
    if start
        .iter()
        .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
    {
        return Err(io::Error::other("the encounter could not start"));
    }
    for _ in 0..u64::from(max_rounds).saturating_mul(6).saturating_add(6) {
        let Some(combat) = engine.state().combat.as_ref() else {
            break;
        };
        run.rounds = combat.round.min(max_rounds);
        if combat.round > max_rounds {
            break;
        }
        let events = if engine.state().combat_reaction_prompt().is_some() {
            engine.dispatch(GameCommand::DeclineCombatReaction)
        } else {
            let mut accepted = None;
            for action in actions(&engine) {
                let events = engine.dispatch(GameCommand::CombatAction { action });
                if !events
                    .iter()
                    .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
                {
                    accepted = Some(events);
                    break;
                }
            }
            let Some(events) = accepted else {
                run.reason = "no-legal-action".into();
                break;
            };
            events
        };
        if let Some(outcome) = record(&events, &mut run) {
            let threat_completed = events.iter().any(|event| match event {
                GameEvent::CombatThreatAdvanced { threat, step } => setup
                    .battlefield
                    .as_ref()
                    .and_then(|field| field.tactics.as_ref())
                    .and_then(|tactics| tactics.threat.as_ref())
                    .is_some_and(|definition| {
                        definition.id == *threat && definition.rounds == *step
                    }),
                _ => false,
            });
            (run.outcome, run.reason) = match outcome {
                CombatOutcome::Victory => (
                    Outcome::Victory,
                    if run.objectives.is_empty() {
                        "opponent-defeated"
                    } else {
                        "objectives-complete"
                    }
                    .into(),
                ),
                CombatOutcome::Defeat => (
                    Outcome::Defeat,
                    if threat_completed {
                        "ritual-completed"
                    } else {
                        "player-defeated"
                    }
                    .into(),
                ),
                CombatOutcome::Escaped => (Outcome::Other, "escaped".into()),
                CombatOutcome::OpponentEscaped => (Outcome::Other, "opponent escaped".into()),
            };
            break;
        }
    }
    run.player_hp = engine
        .state()
        .player_character
        .as_ref()
        .map_or(0, |player| player.hp);
    Ok(run)
}

fn average(total: u64, runs: u32) -> String {
    let hundredths = (u128::from(total) * 100 + u128::from(runs) / 2) / u128::from(runs);
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}

/// Runs a fixed player policy against an encounter in a validated campaign.
pub(crate) fn combat(
    pack: &Path,
    encounter: &str,
    runs: u32,
    first_seed: u64,
    max_rounds: u32,
    output: Option<&Path>,
) -> Result<()> {
    let campaign = load_campaign(pack)?;
    if validate_campaign(&campaign)
        .iter()
        .any(|item| item.severity == Severity::Error)
    {
        return Err(eyre!("campaign validation failed"));
    }
    let setup = campaign
        .scenes
        .iter()
        .flat_map(|scene| &scene.choices)
        .filter_map(|choice| choice.combat.as_ref())
        .find(|setup| setup.encounter_id.as_str() == encounter)
        .ok_or_else(|| eyre!("unknown encounter `{encounter}`"))?;
    let initial = app::initial_game_state(&campaign)?;
    let inventory = campaign.ruleset.inventory_rules()?;
    let rules = campaign.ruleset.catalog.clone();
    let loot = campaign.loot_rules()?;
    let request = Request {
        encounter: encounter.into(),
        first_seed,
        runs,
        max_rounds,
    };
    let report = storyforge_sim::simulate(&request, |seed, limit| {
        let engine = GameEngine::new_with_loot_rules(
            initial.clone(),
            seed,
            inventory.clone(),
            rules.clone(),
            loot.clone(),
        );
        run_encounter(engine, setup, limit)
    })?;
    println!(
        "Runs: {}  Victories: {}  Defeats: {}  Other: {}  Stalled: {}",
        report.runs, report.victories, report.defeats, report.other, report.stalled
    );
    println!(
        "Rounds: {}–{}, average {}",
        report.minimum_rounds,
        report.maximum_rounds,
        average(report.total_rounds, report.runs)
    );
    println!(
        "Average slots: {}  Sorcery points: {}  Reactions: {}",
        average(report.total_slots_spent, report.runs),
        average(report.total_sorcery_points_spent, report.runs),
        average(report.total_reactions, report.runs)
    );
    if let Some(path) = output {
        fs::write(path, serde_json::to_string_pretty(&report)?)?;
    }
    Ok(())
}
