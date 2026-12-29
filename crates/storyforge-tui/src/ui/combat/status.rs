//! Show positions, objectives, and active conditions.

use super::super::{App, CombatTarget};

pub(in crate::ui) fn append_duel_movement_status(
    lines: &mut Vec<String>,
    combat: &storyforge_core::CombatState,
) {
    if combat.setup.movement.is_some()
        && let Some(opponent) = combat.setup.opponent
    {
        let flight = combat.setup.movement.is_some_and(|movement| {
            movement.environment == storyforge_core::DuelMovementEnvironment::BroomstickFlight
        });
        lines.push(format!(
            "Separation: {} ft{}",
            opponent.distance_feet,
            if flight { " | Broomstick flight" } else { "" }
        ));
        if combat.player_movement_spent_feet > 0 {
            lines.push(format!(
                "Movement spent this turn: {} ft",
                combat.player_movement_spent_feet
            ));
        } else if combat.player_movement_used {
            lines.push("Movement used this turn".to_owned());
        }
    }
}

pub(in crate::ui) fn append_combat_separation_status(
    lines: &mut Vec<String>,
    combat: &storyforge_core::CombatState,
) {
    if combat.surrender_demand_status() == Some(storyforge_core::SurrenderDemandStatus::Pending) {
        lines.push("The opponent demands your surrender.".to_owned());
    }
    if let Some(morale) = combat
        .battlefield
        .as_ref()
        .and_then(|field| field.morale.as_ref())
    {
        lines.push(format!("Opponent morale: {}", morale.current));
        if matches!(
            morale.surrender,
            storyforge_core::SurrenderStatus::Pending
                | storyforge_core::SurrenderStatus::TermsRequested
        ) {
            lines.push("The opponent offers to surrender.".to_owned());
            if morale.surrender == storyforge_core::SurrenderStatus::TermsRequested
                && let Some(terms) = combat
                    .setup
                    .battlefield
                    .as_ref()
                    .and_then(|field| field.tactics.as_ref())
                    .and_then(|tactics| tactics.morale.as_ref())
                    .map(|definition| &definition.terms)
            {
                lines.push(format!("Terms: {terms}"));
            }
        }
    }
    append_duel_movement_status(lines, combat);
    if let Some(field) = &combat.battlefield {
        for (name, target) in [
            ("You", storyforge_core::CombatTarget::Player),
            ("Opponent", storyforge_core::CombatTarget::Enemy),
        ] {
            let cover = combat.cover_against(target);
            if cover != storyforge_core::Cover::None {
                let label = match cover {
                    storyforge_core::Cover::None => "no",
                    storyforge_core::Cover::Partial => "half",
                    storyforge_core::Cover::ThreeQuarters => "three-quarters",
                    storyforge_core::Cover::Full => "full",
                };
                lines.push(format!("{name}: {label} cover"));
            }
        }
        if let Some(tactics) = combat
            .setup
            .battlefield
            .as_ref()
            .and_then(|field| field.tactics.as_ref())
        {
            for (label, actor) in [
                ("You", storyforge_core::BattlefieldActor::Player),
                ("Opponent", storyforge_core::BattlefieldActor::Opponent),
            ] {
                if let Some(zone) = combat.zone_for(&actor) {
                    let sunlight = if combat.in_direct_sunlight(&actor) {
                        " (direct sunlight)"
                    } else {
                        ""
                    };
                    lines.push(format!("{label} zone: {}{sunlight}", zone.title));
                }
            }
            if let Some(threat) = &tactics.threat {
                lines.push(format!(
                    "{}: {}/{}",
                    threat.title, field.threat_progress, threat.rounds
                ));
            }
            if let Some(phase) = combat.active_boss_phase() {
                lines.push(format!("Opponent phase: {}", phase.title));
                if let Some(intent) = &phase.intent {
                    lines.push(format!("Opponent intent: {intent}"));
                }
            }
            for hazard in &tactics.hazards {
                if !field.disabled_interactables.contains(&hazard.disabled_by)
                    && combat.round <= u32::from(hazard.duration_rounds)
                {
                    lines.push(format!(
                        "Warning: {} ({} to {} ft)",
                        hazard.warning, hazard.start, hazard.end
                    ));
                }
            }
            append_tactical_objective_status(lines, tactics, field);
        }
    }
}

pub(in crate::ui) fn append_tactical_objective_status(
    lines: &mut Vec<String>,
    tactics: &storyforge_core::TacticalDefinition,
    field: &storyforge_core::BattlefieldState,
) {
    for objective in &tactics.objectives {
        let status = if field.completed_objectives.contains(&objective.id) {
            "complete"
        } else if matches!(&objective.kind,
            storyforge_core::CombatObjectiveKind::ProtectInteractable { interactable, .. }
                if field.opponent_disabled_targets.contains(interactable))
        {
            "failed"
        } else {
            "active"
        };
        lines.push(format!("Objective: {} ({status})", objective.title));
        if let storyforge_core::CombatObjectiveKind::CompleteRitual { steps } = &objective.kind {
            let completed = steps
                .iter()
                .filter(|step| field.disabled_interactables.contains(*step))
                .count();
            lines.push(format!("Ritual steps: {completed}/{}", steps.len()));
        }
        if let storyforge_core::CombatObjectiveKind::ProtectInteractable {
            interactable,
            rounds,
        } = &objective.kind
            && let Some(item) = tactics
                .interactables
                .iter()
                .find(|item| item.id == *interactable)
        {
            lines.push(format!(
                "Protect {} at {} ft for {} rounds",
                item.title, item.position, rounds
            ));
        }
    }
}

pub(in crate::ui) fn is_persistent_form(
    definition: Option<&storyforge_core::ConditionDefinition>,
) -> bool {
    definition.is_some_and(|definition| {
        definition
            .tags
            .contains(&storyforge_core::ConditionTag::PersistentForm)
    })
}

pub(in crate::ui) fn append_combat_condition_status(
    lines: &mut Vec<String>,
    app: &App,
    combat: &storyforge_core::CombatState,
) {
    if !combat.conditions.is_empty() {
        lines.push("Conditions:".to_owned());
        for condition in &combat.conditions {
            let target = match condition.target {
                CombatTarget::Player => "You",
                CombatTarget::Enemy => &combat.setup.enemy_name,
                CombatTarget::AdditionalOpponent(id) => combat
                    .setup
                    .additional_opponents
                    .iter()
                    .find(|opponent| opponent.id == id)
                    .map_or("Unknown opponent", |opponent| opponent.name.as_str()),
                CombatTarget::Ally(id) => combat
                    .setup
                    .battlefield
                    .as_ref()
                    .and_then(|field| field.allies.iter().find(|ally| ally.id == id))
                    .map_or("Unknown ally", |ally| ally.name.as_str()),
            };
            let definition = app.campaign.as_ref().and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .conditions
                    .iter()
                    .find(|definition| definition.id == condition.condition)
            });
            let duration = if is_persistent_form(definition) {
                "until restored".to_owned()
            } else if app.engine.condition_is_prone(&condition.condition) {
                "until standing".to_owned()
            } else {
                format!("{} rounds", condition.rounds_remaining)
            };
            let condition_title = definition.map_or(condition.condition.as_str(), |definition| {
                definition.title.as_str()
            });
            lines.push(format!("  {target}: {condition_title} ({duration})"));
        }
        lines.push(String::new());
    }
    for title in app.engine.state().scene_conditions.values() {
        lines.push(format!("You: {title} (until the scene changes)"));
    }
}

pub(in crate::ui) fn append_combat_exhaustion_status(
    lines: &mut Vec<String>,
    combat: &storyforge_core::CombatState,
    player_exhaustion_levels: u8,
) {
    if player_exhaustion_levels > 0 {
        lines.push(format!(
            "You: exhaustion {player_exhaustion_levels} level(s)"
        ));
    }
    if combat.enemy_exhaustion_levels > 0 {
        lines.push(format!(
            "{} exhaustion: {} level(s)",
            combat.setup.enemy_name, combat.enemy_exhaustion_levels
        ));
        lines.push(String::new());
    }
}

pub(in crate::ui) fn effective_player_exhaustion(app: &App) -> u8 {
    let state = app.engine.state();
    state.character.as_ref().map_or(0, |character| {
        app.campaign
            .as_ref()
            .map_or(character.exhaustion_levels, |campaign| {
                storyforge_core::effective_exhaustion_levels(
                    character,
                    &campaign.ruleset.catalog,
                    state.world.as_ref(),
                )
            })
    })
}
