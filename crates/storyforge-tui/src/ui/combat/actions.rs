//! Present legal combat actions and their labels.

use super::super::{App, CombatAction, Screen};
use super::{
    append_combat_condition_status, append_combat_exhaustion_status,
    append_combat_separation_status, effective_player_exhaustion,
    render_pending_additional_opponent_condition_foresight,
    render_pending_additional_opponent_foresight, render_pending_combat_reaction,
    render_pending_condition_resistance, render_pending_hazard_resistance,
    render_pending_hostile_spell_reaction, render_pending_protection_reaction,
};

pub(in crate::ui) fn selected_action_line(
    app: &App,
    content: &str,
    focused: bool,
) -> Option<usize> {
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
pub(in crate::ui) fn render_combat_actions(
    app: &App,
    combat: &storyforge_core::CombatState,
) -> String {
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
    if let Some(pending) = &combat.pending_additional_opponent_foresight {
        return render_pending_additional_opponent_foresight(app, combat, pending, lines);
    }
    if let Some(pending) = &combat.pending_additional_opponent_condition_foresight {
        return render_pending_additional_opponent_condition_foresight(app, combat, pending, lines);
    }
    append_combat_exhaustion_status(&mut lines, combat, effective_player_exhaustion(app));
    append_combat_condition_status(&mut lines, app, combat);
    if let Some(pending) = &combat.pending_condition_resistance {
        return render_pending_condition_resistance(app, combat, pending, lines);
    }
    if let Some(pending) = combat.pending_hazard_resistances.first() {
        return render_pending_hazard_resistance(app, pending, lines);
    }
    if let Some(pending) = &combat.pending_protection_attack {
        return render_pending_protection_reaction(app, combat, pending, lines);
    }
    if let Some(pending) = &combat.pending_enemy_attack {
        return render_pending_combat_reaction(app, combat, pending, lines);
    }
    if let Some(pending) = combat.pending_enemy_spell.as_deref() {
        return render_pending_hostile_spell_reaction(app, combat, pending, lines);
    }
    append_combat_separation_status(&mut lines, combat);
    append_support_actor_lines(app, combat, &mut lines);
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
    if !app.engine.tactical_mind_options().is_empty() {
        lines.push("[T] Tactical Mind: add 1d10 to the failed check".to_owned());
    }
    match combat.action_surge_phase {
        Some(storyforge_core::ActionSurgePhase::MainActionRequired) => {
            lines.push("Action Surge: take a normal action to ready the extra action".to_owned());
        }
        Some(storyforge_core::ActionSurgePhase::AdditionalActionReady) => {
            lines.push("Action Surge: one extra non-Magic action is ready".to_owned());
        }
        None if !app.engine.action_surge_options().is_empty() => {
            lines.push("[Q] Action Surge: gain one extra non-Magic action".to_owned());
        }
        None => {}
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

/// Adds the position and status lines for companions and authored encounter allies.
fn append_support_actor_lines(
    app: &App,
    combat: &storyforge_core::CombatState,
    lines: &mut Vec<String>,
) {
    for snapshot in app.engine.state().combatant_snapshots() {
        match snapshot.actor {
            storyforge_core::BattlefieldActor::Companion(id) => {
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
            storyforge_core::BattlefieldActor::Ally(id) => {
                let name = combat
                    .setup
                    .battlefield
                    .as_ref()
                    .and_then(|field| field.allies.iter().find(|ally| ally.id == id))
                    .map_or("Encounter ally", |ally| ally.name.as_str());
                let hit_points = snapshot.hit_points.unwrap_or_default();
                let position = snapshot.position_feet.map_or_else(
                    || "position unknown".to_owned(),
                    |feet| format!("{feet} ft"),
                );
                lines.push(format!("{name}: {hit_points} HP, {position}"));
            }
            _ => {}
        }
    }
}

pub(in crate::ui) const WEAPON_REROLL_LABEL: &str = "Weapon strike · reroll low damage dice";

pub(in crate::ui) fn render_combat_action_label(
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
        CombatAction::RespondToSurrender { response } => surrender_response_label(response),
        CombatAction::RespondToSurrenderDemand { accept: true } => "Surrender".to_owned(),
        CombatAction::RespondToSurrenderDemand { accept: false } => {
            "Refuse to surrender".to_owned()
        }
        CombatAction::UseInteractable { index } => render_interactable_action_label(combat, index),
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
        CombatAction::UseCharmAction => "Charm eligible humanoid".to_owned(),
        CombatAction::CalmBeast => "Beast Whisperer · Wisdom (Magical Creatures)".to_owned(),
        CombatAction::UseClassHealing { feature_index } => {
            class_healing_action_label(app, feature_index)
        }
        CombatAction::UseMetamorphMagic => "Use Metamorph Magic".to_owned(),
        CombatAction::SenseHitPoints => "Sense hit points".to_owned(),
        CombatAction::UnarmedStrike
        | CombatAction::WeaponStrike
        | CombatAction::WeaponStrikeRerollLowDamage
        | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. } => {
            render_weapon_action_label(app, action)
        }
        CombatAction::WeaponStrikeVersatileTwoHanded
        | CombatAction::CleaveExtraAttack
        | CombatAction::WeaponStrikeWithOffhand
        | CombatAction::WeaponThrow
        | CombatAction::RecoverThrownWeapon { .. } => render_weapon_action_label(app, action),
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

fn render_interactable_action_label(combat: &storyforge_core::CombatState, index: u16) -> String {
    combat
        .available_interactables()
        .iter()
        .find(|(candidate, _)| *candidate == index)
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
        )
}

/// Keeps weapon action labels together so the top-level action map stays small.
fn render_weapon_action_label(app: &App, action: CombatAction) -> String {
    match action {
        CombatAction::UnarmedStrike => attack_action_label(app, "Unarmed strike"),
        CombatAction::WeaponStrike => attack_action_label(app, "Weapon strike"),
        CombatAction::WeaponStrikeRerollLowDamage
        | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. } => {
            attack_action_label(app, WEAPON_REROLL_LABEL)
        }
        CombatAction::WeaponStrikeVersatileTwoHanded => versatile_weapon_strike_label(app),
        CombatAction::WeaponStrikeWithOffhand => offhand_weapon_strike_label(app),
        CombatAction::CleaveExtraAttack => "Cleave extra attack · same weapon".to_owned(),
        CombatAction::WeaponThrow => "Throw equipped weapon".to_owned(),
        CombatAction::RecoverThrownWeapon { object_index } => {
            recover_thrown_weapon_label(app, object_index)
        }
        _ => unreachable!("only weapon actions reach this label"),
    }
}

fn recover_thrown_weapon_label(app: &App, object_index: u16) -> String {
    let title = app
        .engine
        .state()
        .combat
        .as_ref()
        .and_then(|combat| combat.dropped_objects.get(usize::from(object_index)))
        .map_or("thrown weapon", |object| object.object.title.as_str());
    format!("Pick up {title}")
}

/// Make Nick's Attack-action cost visible beside the ordinary offhand option.
fn offhand_weapon_strike_label(app: &App) -> String {
    if app
        .engine
        .state()
        .combat
        .as_ref()
        .is_some_and(|combat| combat.pending_offhand_attack)
    {
        "Offhand bonus attack".to_owned()
    } else if app.engine.duel_nick_offhand_attack_available() {
        "Weapon strike · Nick extra attack (Attack action)".to_owned()
    } else {
        "Weapon strike · offhand bonus attack".to_owned()
    }
}

fn surrender_response_label(response: storyforge_core::SurrenderResponse) -> String {
    match response {
        storyforge_core::SurrenderResponse::Accept => "Accept surrender".to_owned(),
        storyforge_core::SurrenderResponse::Refuse => "Refuse surrender".to_owned(),
        storyforge_core::SurrenderResponse::DemandTerms => "Request surrender terms".to_owned(),
    }
}

fn versatile_weapon_strike_label(app: &App) -> String {
    attack_action_label(app, "Weapon strike · two-handed grip")
}

pub(in crate::ui) fn class_healing_action_label(app: &App, feature_index: u16) -> String {
    app.engine
        .duel_class_healing_options()
        .into_iter()
        .find(|(index, _)| *index == feature_index)
        .map_or_else(
            || "Use healing feature".to_owned(),
            |(_, title)| format!("{title} (bonus action)"),
        )
}

pub(in crate::ui) fn render_summon_action_label(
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

pub(in crate::ui) fn render_martial_disarm_label(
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

pub(in crate::ui) fn render_disarm_label(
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

pub(in crate::ui) fn attack_action_label(app: &App, title: &str) -> String {
    let attacks = app.engine.duel_attack_action_attack_count();
    if attacks > 1 {
        format!("{title} ({attacks} attacks)")
    } else {
        title.to_owned()
    }
}

pub(in crate::ui) fn render_action_removable_condition(app: &App, condition_index: u16) -> String {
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
