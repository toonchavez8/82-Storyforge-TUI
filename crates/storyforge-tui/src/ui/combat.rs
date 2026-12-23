//! Combat rendering and presentation.

use super::layout::derived_player;

use super::{
    App, CharacterAggregate, CombatAction, CombatTarget, GameEvent, Screen, derived_value,
    foresight_story_hint,
};
use std::fmt::Write as _;

/// Builds the static ASCII battle board used while combat is active.
pub(super) fn render_combat_with_foresight(
    app: &App,
    combat: &storyforge_core::CombatState,
    width: u16,
) -> String {
    let mut text = render_combat_battle(app, combat, width);
    if combat.foresight_used_round != Some(combat.round) {
        let actions = app.combat_actions();
        let action = actions.get(app.engine.state().selected_choice);
        if action.is_some_and(|action| {
            action.supports_foresight_attack() || action.supports_foresight_check()
        }) && let Some(hint) = foresight_story_hint(app.engine.state(), "this action")
        {
            text.push_str(&hint);
        }
        if app.engine.can_use_spell_foresight()
            && action.is_some_and(|action| action.supports_opponent_foresight())
        {
            let rolls = app
                .engine
                .state()
                .foresight_rolls
                .iter()
                .enumerate()
                .map(|(index, value)| format!("{}={value}", index + 4))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = write!(
                text,
                "\nForesight {rolls}. Press a number for the opponent's check or save."
            );
        }
    }
    text
}

pub(super) fn render_combat_battle(
    app: &App,
    combat: &storyforge_core::CombatState,
    width: u16,
) -> String {
    let state = app.engine.state();
    let derived_maximum = derived_player(app)
        .map(|derived| derived_value(&derived, "core.derived.max_hit_points"))
        .filter(|maximum| *maximum > 0);
    let (player_name, player_hp, player_max_hp) =
        state
            .player_character
            .as_ref()
            .map_or(("You".to_owned(), 0, 1), |character| {
                let max_hp = derived_maximum.unwrap_or_else(|| {
                    i32::from(
                        8 + storyforge_core::ability_modifier(character.abilities.constitution),
                    )
                    .max(1)
                });
                (character.name.clone(), character.hp, max_hp)
            });
    let player_life_label =
        match combat.life_state(storyforge_core::CombatTarget::Player, player_hp) {
            storyforge_core::CombatLifeState::Conscious => String::new(),
            storyforge_core::CombatLifeState::Downed => "DOWNED".to_owned(),
            storyforge_core::CombatLifeState::Stable => "STABLE".to_owned(),
        };
    let enemy_life_label = match combat.life_state(storyforge_core::CombatTarget::Enemy, player_hp)
    {
        storyforge_core::CombatLifeState::Conscious => String::new(),
        storyforge_core::CombatLifeState::Downed => "DOWNED".to_owned(),
        storyforge_core::CombatLifeState::Stable => "STABLE".to_owned(),
    };
    let player = [
        combat_player_role_label_for_app(app, state.character.as_ref()),
        player_name,
        hp_bar(player_hp, player_max_hp),
        player_life_label,
        "          /\\".to_owned(),
        "         /  \\".to_owned(),
        "        /_/\\_\\".to_owned(),
        "          ||".to_owned(),
        "      .---||---.".to_owned(),
        "     /    ||    \\".to_owned(),
        "          /\\".to_owned(),
        "         /__\\".to_owned(),
    ];
    let mut enemy = [
        "ENEMY 01 / 01 // WRAITH".to_owned(),
        combat.setup.enemy_name.clone(),
        opponent_hp_bar(combat.enemy_hp, combat.setup.enemy_hp),
        enemy_life_label,
        "       .-~~~~-.".to_owned(),
        "     .'  .--.  '.".to_owned(),
        "    /   (o  o)   \\".to_owned(),
        "   |      /\\      |".to_owned(),
        "   |   .-____-.   |".to_owned(),
        "    \\  \\_||||_/  /".to_owned(),
        "     '._/||||\\_.'".to_owned(),
        "        /_||_\\".to_owned(),
    ];
    apply_boss_art(combat, &mut enemy[4..]);
    let inner_width = usize::from(width);
    let gap = 4;
    let column_width = inner_width.saturating_sub(gap) / 2;
    let mut lines = vec![
        opposing_line(
            "COMBAT / PRACTICE RING",
            &format!("ROUND {:02}", combat.round),
            inner_width,
        ),
        "=".repeat(inner_width),
        String::new(),
    ];
    lines.extend(
        player
            .iter()
            .zip(enemy.iter())
            .map(|(left, right)| format!("{left:<column_width$}    {right:>column_width$}")),
    );
    if let Some(aura) = app.engine.visible_duel_aura() {
        lines.push(format!("Aura · {} · {aura:?}", combat.setup.enemy_name));
    }
    if let Some((elapsed, required)) = app.engine.duel_observation_progress() {
        lines.push(format!("Observation · {elapsed}/{required}s"));
    }
    lines.extend([
        String::new(),
        "-".repeat(inner_width),
        "LAST EXCHANGE".to_owned(),
    ]);
    let updates = recent_combat_updates(state, &combat.setup.enemy_name);
    if updates.is_empty() {
        lines.push("> The rain stills. Choose your opening move.".to_owned());
    } else {
        lines.extend(updates.into_iter().map(|update| format!("> {update}")));
    }
    lines.join("\n")
}

pub(super) fn apply_boss_art(combat: &storyforge_core::CombatState, rows: &mut [String]) {
    if let Some(phase) = combat.active_boss_phase()
        && !phase.art.is_empty()
    {
        for (index, row) in rows.iter_mut().enumerate() {
            *row = phase.art.get(index).cloned().unwrap_or_default();
        }
    }
}

pub(super) fn combat_player_role_label_for_app(
    app: &App,
    character: Option<&CharacterAggregate>,
) -> String {
    let catalog = app
        .campaign
        .as_ref()
        .map(|campaign| &campaign.ruleset.catalog);
    combat_player_role_label(character, catalog)
}

pub(super) fn combat_player_role_label(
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
pub(super) fn opposing_line(left: &str, right: &str, width: usize) -> String {
    let spacing = width.saturating_sub(left.len() + right.len());
    if spacing == 0 {
        format!("{left} | {right}")
    } else {
        format!("{left}{}{right}", " ".repeat(spacing))
    }
}

/// Formats a compact HP bar without introducing a second combat widget state.
pub(super) fn hp_bar(current: i32, maximum: i32) -> String {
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
pub(super) fn opponent_hp_bar(current: i32, maximum: i32) -> String {
    let bar = hp_bar(current, maximum);
    bar.rsplit_once(' ')
        .map_or_else(|| bar.clone(), |(gauge, _)| gauge.to_owned())
}

/// Returns the last two meaningful exchanges in chronological order.
pub(super) fn recent_combat_updates(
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
                    storyforge_core::CombatTarget::Player => "You",
                    storyforge_core::CombatTarget::Enemy => enemy_name,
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
            } if !hit => Some(format!(
                "{} misses with {} against AC {}.",
                match attacker {
                    storyforge_core::CombatActor::Player => "Your spell",
                    storyforge_core::CombatActor::Enemy => enemy_name,
                },
                total,
                target_ac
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

pub(super) fn healing_combat_update(event: &GameEvent) -> Option<String> {
    let (title, previous_hp, current_hp, roll) = match event {
        GameEvent::MagicalAdrenalineUsed {
            previous_hp,
            current_hp,
            roll,
            ..
        } => ("Magical Adrenaline", previous_hp, current_hp, roll),
        GameEvent::ClassHealingUsed {
            feature_title,
            previous_hp,
            current_hp,
            roll,
            ..
        } => (feature_title.as_str(), previous_hp, current_hp, roll),
        _ => return None,
    };
    Some(format!(
        "{title} restores {} HP ({} HP total; {}).",
        current_hp.saturating_sub(*previous_hp),
        current_hp,
        roll.summary()
    ))
}

pub(super) fn grapple_combat_update(event: &GameEvent, enemy_name: &str) -> Option<String> {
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

pub(super) fn selected_action_line(app: &App, content: &str, focused: bool) -> Option<usize> {
    if !matches!(
        app.screen,
        Screen::Creation
            | Screen::Story
            | Screen::WorldConditions
            | Screen::RecipeChoices
            | Screen::Ciphers
            | Screen::School
            | Screen::Resources
            | Screen::Puzzles
            | Screen::Exams
            | Screen::Wait
    ) || !focused
    {
        return None;
    }
    content.lines().position(|line| line.starts_with("> "))
}

/// Renders the actions currently available during a one-versus-one duel.
pub(super) fn render_combat_actions(app: &App, combat: &storyforge_core::CombatState) -> String {
    let actions = app.combat_actions();
    let selected = app.engine.state().selected_choice % actions.len();
    let mut lines = vec![
        String::new(),
        format!("DUEL: {}", combat.setup.enemy_name),
        format!("Round {}", combat.round),
        String::new(),
    ];
    if let Some(message) = &app.creation_message
        && app.pending_combat_action.is_some()
    {
        lines.push(message.clone());
    }
    append_combat_exhaustion_status(&mut lines, combat, effective_player_exhaustion(app));
    append_combat_condition_status(&mut lines, app, combat);
    if let Some(pending) = &combat.pending_condition_resistance {
        return render_pending_condition_resistance(app, combat, pending, lines);
    }
    if let Some(pending) = combat.pending_hazard_resistances.first() {
        return render_pending_hazard_resistance(app, pending, lines);
    }
    if let Some(pending) = &combat.pending_enemy_attack {
        return render_pending_combat_reaction(app, combat, pending, lines);
    }
    if let Some(pending) = combat.pending_enemy_spell.as_deref() {
        return render_pending_hostile_spell_reaction(app, combat, pending, lines);
    }
    append_combat_separation_status(&mut lines, combat);
    for snapshot in app.engine.state().combatant_snapshots() {
        if let storyforge_core::BattlefieldActor::Companion(id) = snapshot.actor {
            let name = app
                .engine
                .relationship_rules()
                .actor(&id)
                .map_or(id.as_str(), |actor| actor.name.as_str());
            let position = snapshot.position_feet.map_or_else(
                || "position unknown".to_owned(),
                |feet| format!("{feet} ft"),
            );
            lines.push(format!(
                "{name}: {position}, {}",
                if snapshot.acted == Some(true) {
                    "acted"
                } else {
                    "ready"
                }
            ));
        }
    }
    for (index, action) in actions.iter().enumerate() {
        let marker = if index == selected { ">" } else { " " };
        let label = render_combat_action_label(app, combat, *action);
        let status = match action {
            CombatAction::CastLeveledSpell => {
                if app
                    .character
                    .as_ref()
                    .and_then(|character| character.spellcasting.slots.first())
                    .is_some_and(|slot| slot.remaining > 0)
                {
                    ""
                } else {
                    " (no slot)"
                }
            }
            CombatAction::UseItem if !combat.item_available => " (used)",
            _ => "",
        };
        lines.push(format!("{marker} {label}{status}"));
    }
    if app
        .engine
        .state()
        .character
        .as_ref()
        .is_some_and(|character| {
            character
                .features
                .iter()
                .any(|id| id.as_str() == "ww.feature.school.jinxes.magical-adrenaline")
        })
    {
        lines.push("[M] Use Magical Adrenaline bonus action".to_owned());
    }
    if app.engine.metamorph_magic_available() {
        lines.push("[A] Metamorph Magic".to_owned());
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Resolve".to_owned(),
    ]);
    lines.join("\n")
}

pub(super) const WEAPON_REROLL_LABEL: &str = "Weapon strike · reroll low damage dice";

pub(super) fn render_combat_action_label(
    app: &App,
    combat: &storyforge_core::CombatState,
    action: CombatAction,
) -> String {
    match action {
        CombatAction::CallSummon { .. }
        | CombatAction::DismissSummon { .. }
        | CombatAction::UseSummon { .. } => render_summon_action_label(combat, action),
        CombatAction::PrepareCounter { index } => {
            combat.counters().get(usize::from(index)).map_or_else(
                || "Prepare counter".to_owned(),
                |counter| format!("Prepare {}", counter.title),
            )
        }
        CombatAction::RespondToSurrender { response } => match response {
            storyforge_core::SurrenderResponse::Accept => "Accept surrender".to_owned(),
            storyforge_core::SurrenderResponse::Refuse => "Refuse surrender".to_owned(),
            storyforge_core::SurrenderResponse::DemandTerms => "Request surrender terms".to_owned(),
        },
        CombatAction::RespondToSurrenderDemand { accept: true } => "Surrender".to_owned(),
        CombatAction::RespondToSurrenderDemand { accept: false } => {
            "Refuse to surrender".to_owned()
        }
        CombatAction::UseInteractable { index } => combat
            .available_interactables()
            .iter()
            .find(|(i, _)| *i == index)
            .map_or_else(
                || "Use interaction".to_owned(),
                |(_, item)| {
                    let verb = if combat.retrieval_item(&item.id).is_some() {
                        "Retrieve"
                    } else {
                        "Use"
                    };
                    format!("{verb} {}", item.title)
                },
            ),
        CombatAction::Grapple => "Grapple (contest)".to_owned(),
        CombatAction::Intimidate => "Intimidate opponent".to_owned(),
        CombatAction::MartialGrapple => "Grapple (bonus action)".to_owned(),
        CombatAction::MartialPin => "Martial Artist: Pin (grapple contest)".to_owned(),
        CombatAction::MartialTakedown => "Martial Artist: Takedown (grapple contest)".to_owned(),
        CombatAction::ReleaseGrapple => "Release grapple".to_owned(),
        CombatAction::Disarm { object_index } => render_disarm_label(app, combat, object_index),
        CombatAction::MartialDisarm { object_index, take } => {
            render_martial_disarm_label(app, combat, object_index, take)
        }
        CombatAction::UnarmedStrike => attack_action_label(app, "Unarmed strike"),
        CombatAction::UseCharmAction => "Charm eligible humanoid".to_owned(),
        CombatAction::CalmBeast => "Beast Whisperer · Wisdom (Magical Creatures)".to_owned(),
        CombatAction::UseClassHealing { feature_index } => {
            class_healing_action_label(app, feature_index)
        }
        CombatAction::UseMetamorphMagic => "Use Metamorph Magic".to_owned(),
        CombatAction::SenseHitPoints => "Sense hit points".to_owned(),
        CombatAction::WeaponStrike => attack_action_label(app, "Weapon strike"),
        CombatAction::WeaponStrikeRerollLowDamage => attack_action_label(app, WEAPON_REROLL_LABEL),
        CombatAction::WeaponStrikeWithOffhand => "Weapon strike · offhand bonus attack".to_owned(),
        CombatAction::CastCantrip => "Cast cantrip".to_owned(),
        CombatAction::CastLeveledSpell => "Cast leveled spell".to_owned(),
        CombatAction::EndTurn => "End turn".to_owned(),
        CombatAction::CompleteDelayedSpell => "Complete delayed spell".to_owned(),
        CombatAction::UseItem => format!("Use {}", combat.setup.item_name),
        CombatAction::AttemptEscape => "Attempt escape".to_owned(),
        CombatAction::AttemptStabilization => "Medicine check to stabilize".to_owned(),
        CombatAction::UseSustainedSpell => app
            .engine
            .sustained_spell_action_title()
            .unwrap_or("Use sustained spell")
            .to_owned(),
        CombatAction::MaintainDedication => format!(
            "Maintain {} dedication",
            app.engine.dedication_upkeep_title().unwrap_or("spell")
        ),
        CombatAction::ReleaseConcentration => "Release concentration/dedication".to_owned(),
        CombatAction::MoveCloser | CombatAction::MoveAway | CombatAction::MoveThroughOpponent => {
            let label = match action {
                CombatAction::MoveCloser => "Move closer",
                CombatAction::MoveAway => "Move away",
                _ => "Move through the opponent's space",
            };
            app.engine.duel_movement_destination(action).map_or_else(
                || label.to_owned(),
                |feet| format!("{label} (to {feet} ft)"),
            )
        }
        CombatAction::StandUp => app.engine.duel_stand_cost().map_or_else(
            || "Stand up".to_owned(),
            |feet| format!("Stand up ({feet} ft)"),
        ),
        CombatAction::RemoveActionRemovableCondition { condition_index } => {
            render_action_removable_condition(app, condition_index)
        }
        CombatAction::DismissBonusCondition { condition_index } => app
            .engine
            .player_bonus_removable_conditions()
            .get(usize::from(condition_index))
            .map_or_else(
                || "Dismiss condition (bonus action)".to_owned(),
                |id| format!("Dismiss {id} (bonus action)"),
            ),
    }
}

pub(super) fn class_healing_action_label(app: &App, feature_index: u16) -> String {
    app.engine
        .duel_class_healing_options()
        .into_iter()
        .find(|(index, _)| *index == feature_index)
        .map_or_else(
            || "Use healing feature".to_owned(),
            |(_, title)| format!("{title} (bonus action)"),
        )
}

pub(super) fn render_summon_action_label(
    combat: &storyforge_core::CombatState,
    action: CombatAction,
) -> String {
    match action {
        CombatAction::CallSummon { index } => combat
            .available_summon_calls()
            .into_iter()
            .find(|(i, _)| *i == index)
            .map_or_else(
                || "Call helper".into(),
                |(_, summon)| format!("Call {}", summon.title),
            ),
        CombatAction::DismissSummon { index } => combat
            .available_summon_dismissals()
            .into_iter()
            .find(|(i, _)| *i == index)
            .map_or_else(
                || "Dismiss helper".into(),
                |(_, summon)| format!("Dismiss {}", summon.title),
            ),
        CombatAction::UseSummon {
            summon_index,
            interaction_index,
        } => combat
            .available_summon_interactions()
            .into_iter()
            .find(|(s, i, _)| *s == summon_index && *i == interaction_index)
            .map_or_else(
                || "Direct helper".into(),
                |(_, _, item)| format!("Direct helper: {}", item.title),
            ),
        _ => unreachable!("only summon actions are rendered here"),
    }
}

pub(super) fn render_martial_disarm_label(
    app: &App,
    combat: &storyforge_core::CombatState,
    object_index: u16,
    take: bool,
) -> String {
    let outcome = if take { "take" } else { "drop" };
    format!(
        "Martial Artist: {} ({outcome} on success)",
        render_disarm_label(app, combat, object_index)
    )
}

pub(super) fn render_disarm_label(
    app: &App,
    combat: &storyforge_core::CombatState,
    object_index: u16,
) -> String {
    app.engine
        .state()
        .combat
        .as_ref()
        .and_then(|combat| combat.enemy_held_objects.get(usize::from(object_index)))
        .map_or_else(
            || "Disarm held object".to_owned(),
            |object| {
                if object
                    .disarm_advantage_expires_after_round
                    .is_some_and(|expires_after_round| combat.round < expires_after_round)
                {
                    format!("Disarm {} (opponent Advantage)", object.title)
                } else {
                    format!("Disarm {}", object.title)
                }
            },
        )
}

pub(super) fn attack_action_label(app: &App, title: &str) -> String {
    let attacks = app.engine.duel_attack_action_attack_count();
    if attacks > 1 {
        format!("{title} ({attacks} attacks)")
    } else {
        title.to_owned()
    }
}

pub(super) fn render_action_removable_condition(app: &App, condition_index: u16) -> String {
    let title = app
        .engine
        .player_action_removable_conditions()
        .get(usize::from(condition_index))
        .and_then(|condition| {
            app.campaign.as_ref().and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .conditions
                    .iter()
                    .find(|definition| definition.id == *condition)
            })
        })
        .map_or("condition", |definition| definition.title.as_str());
    format!("Remove {title}")
}

pub(super) fn append_duel_movement_status(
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

pub(super) fn append_combat_separation_status(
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

pub(super) fn append_tactical_objective_status(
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

pub(super) fn render_pending_hostile_spell_reaction(
    app: &App,
    combat: &storyforge_core::CombatState,
    pending: &storyforge_core::PendingEnemySpell,
    mut lines: Vec<String>,
) -> String {
    let options = app.pending_hostile_spell_options();
    lines.push(String::new());
    lines.push(hostile_spell_reaction_title(app, combat, pending));
    if let Some(options) = options.as_ref() {
        lines.push(format!(
            "Spell Deflection costs {} Sorcery Points.",
            options.cost
        ));
        if options.has_saving_throw {
            lines.push("You automatically succeed on your saving throw.".to_owned());
        } else {
            lines.push("Without redirection, the spell has no effect on you.".to_owned());
        }
    }
    let choices = hostile_spell_reaction_choices(app, combat);
    let selected = app.engine.state().selected_choice % choices.len();
    for (index, choice) in choices.iter().enumerate() {
        lines.push(format!(
            "{} {choice}",
            if index == selected { ">" } else { " " }
        ));
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Confirm  [Esc] Allow spell".to_owned(),
    ]);
    lines.join("\n")
}

pub(super) fn hostile_spell_reaction_title(
    app: &App,
    combat: &storyforge_core::CombatState,
    pending: &storyforge_core::PendingEnemySpell,
) -> String {
    let spell_title = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id == pending.action.spell)
        })
        .map_or_else(
            || pending.action.spell.to_string(),
            |spell| spell.title.clone(),
        );
    format!("REACTION: {} casts {spell_title}.", combat.setup.enemy_name)
}

/// Keeps the numbered transcript choices in the same order as the reaction menu.
pub(super) fn hostile_spell_reaction_choices(
    app: &App,
    combat: &storyforge_core::CombatState,
) -> Vec<String> {
    let mut choices = Vec::new();
    if let Some(options) = app.pending_hostile_spell_options() {
        choices.push("Deflect without redirection".to_owned());
        choices.extend(options.redirect_targets.iter().map(|target| match target {
            CombatTarget::Player => "Redirect to you".to_owned(),
            CombatTarget::Enemy => format!("Redirect to {}", combat.setup.enemy_name),
        }));
    }
    if let Some(options) = app.pending_hostile_spell_interruption_options() {
        let title = app
            .campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| spell.id == options.spell)
            })
            .map_or_else(|| options.spell.to_string(), |spell| spell.title.clone());
        for slot_level in &options.slot_levels {
            choices.push(format!("Cast {title} at level {slot_level}"));
        }
    }
    if let Some(counter) = app.pending_prepared_counter() {
        choices.push(format!("Use {} (DC {})", counter.title, counter.difficulty));
    }
    choices.push("Allow the spell to resolve".to_owned());
    choices
}

pub(super) fn render_pending_hazard_resistance(
    app: &App,
    pending: &storyforge_core::PendingHazardResistance,
    mut lines: Vec<String>,
) -> String {
    let condition = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .conditions
                .iter()
                .find(|definition| definition.id == pending.condition)
        })
        .map_or_else(
            || pending.condition.to_string(),
            |definition| definition.title.clone(),
        );
    let resource = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .resources
                .iter()
                .find(|definition| definition.id == pending.resource)
        })
        .map_or_else(
            || pending.resource.to_string(),
            |definition| definition.title.clone(),
        );
    lines.extend([
        String::new(),
        format!("REACTION: {} applied {condition}.", pending.hazard),
        format!("Use {resource} to resist the condition?"),
    ]);
    for (index, choice) in ["Resist the condition", "Let the condition remain"]
        .iter()
        .enumerate()
    {
        lines.push(format!(
            "{} {choice}",
            if index == app.engine.state().selected_choice % 2 {
                ">"
            } else {
                " "
            }
        ));
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Confirm  [Esc] Let condition remain".to_owned(),
    ]);
    lines.join("\n")
}

pub(super) fn render_pending_condition_resistance(
    app: &App,
    combat: &storyforge_core::CombatState,
    pending: &storyforge_core::PendingConditionResistance,
    mut lines: Vec<String>,
) -> String {
    let spell_title = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id == pending.source_spell)
        })
        .map_or_else(
            || pending.source_spell.to_string(),
            |spell| spell.title.clone(),
        );
    let (resource_title, uses) = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            let title = campaign
                .ruleset
                .catalog
                .resources
                .iter()
                .find(|resource| resource.id == pending.resource)
                .map_or_else(
                    || pending.resource.to_string(),
                    |resource| resource.title.clone(),
                );
            let uses = app
                .engine
                .state()
                .character
                .as_ref()?
                .resources
                .get(&pending.resource)?
                .current;
            Some((title, uses))
        })
        .unwrap_or_else(|| (pending.resource.to_string(), 0));
    lines.extend([
        String::new(),
        format!(
            "REACTION: {}'s {spell_title} applied a condition.",
            combat.setup.enemy_name
        ),
        format!("{resource_title}: {uses} use(s) available."),
        "Choose one condition to resist:".to_owned(),
    ]);
    let choices = pending
        .conditions
        .iter()
        .map(|condition| {
            app.campaign
                .as_ref()
                .and_then(|campaign| {
                    campaign
                        .ruleset
                        .catalog
                        .conditions
                        .iter()
                        .find(|definition| definition.id == *condition)
                })
                .map_or_else(
                    || condition.to_string(),
                    |definition| definition.title.clone(),
                )
        })
        .chain(std::iter::once("Let the condition remain".to_owned()))
        .collect::<Vec<_>>();
    let selected = app.engine.state().selected_choice % choices.len();
    for (index, choice) in choices.iter().enumerate() {
        lines.push(format!(
            "{} {choice}",
            if index == selected { ">" } else { " " }
        ));
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Confirm  [Esc] Let condition remain".to_owned(),
    ]);
    lines.join("\n")
}

pub(super) fn render_pending_combat_reaction(
    app: &App,
    combat: &storyforge_core::CombatState,
    pending: &storyforge_core::PendingEnemyAttack,
    mut lines: Vec<String>,
) -> String {
    lines.push(String::new());
    lines.push(format!(
        "REACTION: {} hit ({} vs AC {}).",
        combat.setup.enemy_name, pending.roll.total, pending.target_ac
    ));
    lines.push("Available reactions:".to_owned());
    lines.extend(
        app.spellbook_entries()
            .into_iter()
            .map(|spell| format!("  {}", spell.title)),
    );
    lines.extend([
        String::new(),
        "[p] Choose a reaction spell  [Esc] Take the hit".to_owned(),
    ]);
    lines.join("\n")
}

pub(super) fn is_persistent_form(
    definition: Option<&storyforge_core::ConditionDefinition>,
) -> bool {
    definition.is_some_and(|definition| {
        definition
            .tags
            .contains(&storyforge_core::ConditionTag::PersistentForm)
    })
}

pub(super) fn append_combat_condition_status(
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

pub(super) fn append_combat_exhaustion_status(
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

pub(super) fn effective_player_exhaustion(app: &App) -> u8 {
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
