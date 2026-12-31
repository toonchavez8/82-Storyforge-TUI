//! Deterministic player and companion choices for one simulated combat turn.

use std::{collections::BTreeSet, io};

use storyforge_core::{
    BattlefieldActor, CombatAction, CombatObjectiveKind, CompanionAction, CompanionCommand,
    CompanionTactic, ContentId, GameCommand, GameEngine, GameEvent, SurrenderDemandStatus,
    SurrenderResponse, SurrenderStatus,
};

fn actions(engine: &GameEngine) -> Vec<CombatAction> {
    let Some(combat) = engine.state().combat.as_ref() else {
        return Vec::new();
    };
    if combat.surrender_status() == Some(SurrenderStatus::Pending) {
        return vec![CombatAction::RespondToSurrender {
            response: SurrenderResponse::Refuse,
        }];
    }
    if combat.surrender_demand_status() == Some(SurrenderDemandStatus::Pending) {
        return vec![CombatAction::RespondToSurrenderDemand { accept: false }];
    }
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

fn limited_resource_actions(engine: &GameEngine, choices: &mut Vec<CombatAction>) {
    let has_slot = engine
        .state()
        .player_character
        .as_ref()
        .and_then(|player| player.spellcasting.slots.first())
        .is_some_and(|slot| slot.remaining > 0);
    if has_slot
        && let Some(cantrip) = choices
            .iter()
            .position(|choice| *choice == CombatAction::CastCantrip)
    {
        choices.insert(cantrip, CombatAction::CastLeveledSpell);
    }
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

pub(super) fn configure_support_companion(
    engine: &mut GameEngine,
    actor: &ContentId,
) -> Result<(), io::Error> {
    for command in [
        CompanionCommand::Recruit {
            actor: actor.clone(),
        },
        CompanionCommand::SetTactic {
            actor: actor.clone(),
            tactic: CompanionTactic::Support,
        },
    ] {
        let events = engine.dispatch(GameCommand::Companion(Box::new(command)));
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason),
            _ => None,
        }) {
            return Err(io::Error::other(format!(
                "the support companion `{actor}` could not be configured: {reason}"
            )));
        }
    }
    Ok(())
}

pub(super) fn next_events(
    engine: &mut GameEngine,
    limited_resources: bool,
) -> Option<Vec<GameEvent>> {
    if engine.state().combat_reaction_prompt().is_some() {
        return Some(engine.dispatch(GameCommand::DeclineCombatReaction));
    }
    let mut choices = actions(engine);
    if limited_resources {
        limited_resource_actions(engine, &mut choices);
    }
    choices.into_iter().find_map(|action| {
        let events = engine.dispatch(GameCommand::CombatAction { action });
        (!events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. })))
        .then_some(events)
    })
}

pub(super) fn support_aid_events(
    engine: &mut GameEngine,
    actor: &ContentId,
) -> Option<Vec<GameEvent>> {
    if engine.state().combat_reaction_prompt().is_some()
        || engine.state().companions.acted.contains(actor)
        || !engine
            .companion_actions(actor)
            .is_ok_and(|actions| actions.contains(&CompanionAction::Aid))
    {
        return None;
    }
    let events = engine.dispatch(GameCommand::Companion(Box::new(
        CompanionCommand::ActDirect {
            actor: actor.clone(),
            action: CompanionAction::Aid,
        },
    )));
    (!events
        .iter()
        .any(|event| matches!(event, GameEvent::CommandRejected { .. })))
    .then_some(events)
}
