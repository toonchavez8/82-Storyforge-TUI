//! Summarize recent combat events for the board.

use super::super::{App, CharacterAggregate, CombatTarget, GameEvent};

pub(in crate::ui) fn apply_boss_art(combat: &storyforge_core::CombatState, rows: &mut [String]) {
    if let Some(phase) = combat.active_boss_phase()
        && !phase.art.is_empty()
    {
        for (index, row) in rows.iter_mut().enumerate() {
            *row = phase.art.get(index).cloned().unwrap_or_default();
        }
    }
}

pub(in crate::ui) fn combat_player_role_label_for_app(
    app: &App,
    character: Option<&CharacterAggregate>,
) -> String {
    let catalog = app
        .campaign
        .as_ref()
        .map(|campaign| &campaign.ruleset.catalog);
    combat_player_role_label(character, catalog)
}

pub(in crate::ui) fn combat_player_role_label(
    character: Option<&CharacterAggregate>,
    catalog: Option<&storyforge_core::RulesetCatalog>,
) -> String {
    let Some(character) = character else {
        return "PLAYER // CASTER".to_owned();
    };
    if character.classes.len() > 1 {
        return "PLAYER // MULTICLASS".to_owned();
    }
    let Some(class) = character.classes.first() else {
        return "PLAYER".to_owned();
    };
    let Some(definition) = catalog.and_then(|catalog| {
        catalog
            .classes
            .iter()
            .find(|definition| definition.id == class.class_id)
    }) else {
        return "PLAYER".to_owned();
    };
    format!("PLAYER // {}", definition.title.to_uppercase())
}

/// Places a label at each edge of one fixed-width status line.
pub(in crate::ui) fn opposing_line(left: &str, right: &str, width: usize) -> String {
    let spacing = width.saturating_sub(left.len() + right.len());
    if spacing == 0 {
        format!("{left} | {right}")
    } else {
        format!("{left}{}{right}", " ".repeat(spacing))
    }
}

/// Formats a compact HP bar without introducing a second combat widget state.
pub(in crate::ui) fn hp_bar(current: i32, maximum: i32) -> String {
    const WIDTH: usize = 14;
    let maximum = maximum.max(1);
    let current = current.clamp(0, maximum);
    let width = i32::try_from(WIDTH).unwrap_or(i32::MAX);
    let filled = usize::try_from(current.saturating_mul(width) / maximum).unwrap_or(0);
    format!(
        "HP [{}{}] {}/{}",
        "#".repeat(filled),
        ".".repeat(WIDTH.saturating_sub(filled)),
        current,
        maximum
    )
}

/// Shows an opponent's condition without exposing its exact hit points.
pub(in crate::ui) fn opponent_hp_bar(current: i32, maximum: i32) -> String {
    let bar = hp_bar(current, maximum);
    bar.rsplit_once(' ')
        .map_or_else(|| bar.clone(), |(gauge, _)| gauge.to_owned())
}

/// Returns the last two meaningful exchanges in chronological order.
pub(in crate::ui) fn recent_combat_updates(
    state: &storyforge_core::GameState,
    enemy_name: &str,
) -> Vec<String> {
    let mut updates = state
        .event_log
        .iter()
        .rev()
        .filter_map(|event| match event {
            GameEvent::CombatSunlightDamageApplied { amount, .. } => {
                Some(format!("Direct sunlight deals {amount} damage to you."))
            }
            GameEvent::CombatDamageApplied { target, amount, .. }
                if *target == CombatTarget::Enemy =>
            {
                Some(format!("{enemy_name} takes {amount} damage."))
            }
            GameEvent::CombatDamageApplied {
                target,
                amount,
                remaining_hp,
                ..
            } => Some(format!(
                "{} takes {} damage. {} HP remains.",
                match target {
                    storyforge_core::CombatTarget::Player => "You".to_owned(),
                    storyforge_core::CombatTarget::Enemy => enemy_name.to_owned(),
                    storyforge_core::CombatTarget::AdditionalOpponent(id) => {
                        format!("Opponent {}", id.0)
                    }
                    storyforge_core::CombatTarget::Ally(id) => format!("Ally {}", id.0),
                },
                amount,
                remaining_hp
            )),
            GameEvent::CombatHitPointsSensed { hit_points } => Some(format!(
                "Hit point reading · {enemy_name}: {hit_points} HP."
            )),
            GameEvent::CombatAttackResolved {
                attacker,
                total,
                target_ac,
                hit,
                ..
            } if !hit => Some(format!(
                "{} misses with {} against AC {}.",
                match attacker {
                    storyforge_core::CombatActor::Player => "Your spell",
                    storyforge_core::CombatActor::Enemy => enemy_name,
                },
                total,
                target_ac
            )),
            GameEvent::CombatOpponentAttackResolved {
                attacker,
                total,
                target_ac,
                hit: false,
            } => Some(format!(
                "Opponent {} misses with an attack against AC {} ({}).",
                attacker.0, target_ac, total
            )),
            GameEvent::CombatPlayerHealed { hp } => Some(format!("You recover to {hp} HP.")),
            GameEvent::CombatEscapeResolved { total, dc, success } => Some(format!(
                "Escape check: {} vs DC {}. {}.",
                total,
                dc,
                if *success {
                    "You break away"
                } else {
                    "No escape"
                }
            )),
            event @ (GameEvent::CombatGrappleResolved { .. }
            | GameEvent::CombatDisarmResolved { .. }
            | GameEvent::GrappleEscapeContestResolved { .. }) => {
                grapple_combat_update(event, enemy_name)
            }
            GameEvent::CombatConditionEscapeResolved {
                check, dc, success, ..
            } => Some(format!(
                "{enemy_name} tries to break free: {} vs DC {dc}. {}.",
                check.total,
                if *success {
                    "Breaks free"
                } else {
                    "Still restrained"
                }
            )),
            GameEvent::CombatEnded { outcome, .. } => Some(
                match outcome {
                    storyforge_core::CombatOutcome::Victory => "Victory. The ring falls silent.",
                    storyforge_core::CombatOutcome::Escaped => "You escape the ring.",
                    storyforge_core::CombatOutcome::Defeat => "Defeat. The rain closes in.",
                    storyforge_core::CombatOutcome::OpponentEscaped => "The opponent escapes.",
                }
                .to_owned(),
            ),
            _ => healing_combat_update(event),
        })
        .take(2)
        .collect::<Vec<_>>();
    updates.reverse();
    updates
}

pub(in crate::ui) fn healing_combat_update(event: &GameEvent) -> Option<String> {
    let (title, previous_hp, current_hp, roll, tactical_shift_movement_feet) = match event {
        GameEvent::MagicalAdrenalineUsed {
            previous_hp,
            current_hp,
            roll,
            ..
        } => ("Magical Adrenaline", previous_hp, current_hp, roll, 0),
        GameEvent::ClassHealingUsed {
            feature_title,
            previous_hp,
            current_hp,
            roll,
            tactical_shift_movement_feet,
            ..
        } => (
            feature_title.as_str(),
            previous_hp,
            current_hp,
            roll,
            *tactical_shift_movement_feet,
        ),
        _ => return None,
    };
    let healing = format!(
        "{title} restores {} HP ({} HP total; {}).",
        current_hp.saturating_sub(*previous_hp),
        current_hp,
        roll.summary()
    );
    Some(if tactical_shift_movement_feet > 0 {
        format!(
            "{healing} Tactical Shift grants up to {tactical_shift_movement_feet} feet of extra movement."
        )
    } else {
        healing
    })
}

pub(in crate::ui) fn grapple_combat_update(event: &GameEvent, enemy_name: &str) -> Option<String> {
    match event {
        GameEvent::CombatGrappleResolved {
            player_total,
            opponent_total,
            success,
            ..
        } => Some(format!(
            "Grapple contest: you {player_total} vs. {enemy_name} {opponent_total}. {}.",
            if *success { "grappled" } else { "no hold" }
        )),
        GameEvent::CombatDisarmResolved {
            object,
            player_total,
            opponent_total,
            success,
            ..
        } => Some(format!(
            "Disarm contest: you {player_total} vs. {enemy_name} {opponent_total}. {} {}.",
            if *success { "dropped" } else { "kept" },
            object.title
        )),
        GameEvent::GrappleEscapeContestResolved {
            opponent_check,
            player_check,
            success,
            ..
        } => Some(format!(
            "{} grapple escape: {} vs. your {}. {}.",
            enemy_name,
            opponent_check.total,
            player_check.total,
            if *success {
                "broke free"
            } else {
                "remains grappled"
            }
        )),
        _ => None,
    }
}
