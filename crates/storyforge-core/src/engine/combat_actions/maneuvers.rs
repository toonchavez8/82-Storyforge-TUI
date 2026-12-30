//! Resolve grapples, pins, and disarms in a duel.

use super::{
    AttackContext, CombatAction, CombatTarget, GameEvent, append_enemy_turn,
    apply_exhaustion_d20_penalty, apply_exhaustion_roll_mode, clear_orphaned_grapple_pins,
    clear_player_harmed_conditions, combat_check_event, exhaustion_effects_for_target,
    foresight_combat, grapple_condition_definition, grapple_contest_rolls, grapple_pin_definition,
    grapple_pin_snapshot, grappled_condition_snapshot, inventory_with_duel_object,
    opponent_strength_or_dexterity_check, owned_grapple, rejected_command,
    roll_player_strength_check,
};

#[expect(
    clippy::too_many_lines,
    reason = "the action and its event order are reviewed together"
)]
pub(super) fn resolve(context: AttackContext<'_>) -> Vec<crate::GameEvent> {
    let AttackContext {
        state,
        combat,
        action,
        ruleset_catalog,
        inventory_rules,
        rng,
        mut foresight,
        mut opponent_foresight,
        mut events,
        player_hp,
        player_ac,
        ..
    } = context;
    match action {
        CombatAction::Grapple | CombatAction::MartialGrapple | CombatAction::MartialPin => {
            let check_foresight = foresight.take();
            let opponent_check_foresight = opponent_foresight.take();
            let (player_check, opponent_check, opponent_ability) = match grapple_contest_rolls(
                state,
                combat,
                ruleset_catalog,
                rng,
                check_foresight,
                opponent_check_foresight,
            ) {
                Ok(rolls) => rolls,
                Err(reason) => return rejected_command(reason),
            };
            let success = player_check.total > opponent_check.total;
            let previous_conditions = combat.conditions.clone();
            let mut current_conditions = if success && action == CombatAction::MartialPin {
                let Some(definition) = grapple_pin_definition(ruleset_catalog) else {
                    return rejected_command("the ruleset has no Pin condition".to_owned());
                };
                grapple_pin_snapshot(&previous_conditions, definition)
            } else if success {
                let Some(definition) = grapple_condition_definition(ruleset_catalog) else {
                    return rejected_command("the ruleset has no grappled condition".to_owned());
                };
                grappled_condition_snapshot(&previous_conditions, definition)
            } else {
                previous_conditions.clone()
            };
            if success {
                clear_player_harmed_conditions(
                    &mut current_conditions,
                    ruleset_catalog,
                    &combat.setup,
                    CombatTarget::Enemy,
                    None,
                );
            }
            events.push(combat_check_event(player_check.clone(), check_foresight));
            events.push(combat_check_event(
                opponent_check.clone(),
                opponent_check_foresight,
            ));
            events.push(GameEvent::CombatGrappleResolved {
                player_total: player_check.total,
                opponent_total: opponent_check.total,
                opponent_ability,
                success,
                previous_conditions,
                current_conditions: current_conditions.clone(),
            });
            let mut response_combat = combat.clone();
            response_combat.conditions = current_conditions;
            if action == CombatAction::MartialGrapple {
                response_combat.pending_martial_grapple = false;
                response_combat.bonus_action_used = true;
            }
            let mut response_state = state.clone();
            response_state.combat = Some(response_combat.clone());
            append_enemy_turn(
                events,
                &response_state,
                &response_combat,
                player_hp,
                i16::from(player_ac),
                ruleset_catalog,
                rng,
            )
        }
        CombatAction::Disarm { object_index }
        | CombatAction::MartialDisarm { object_index, .. } => {
            let Some((opponent_ability, opponent_modifier)) =
                opponent_strength_or_dexterity_check(&combat.setup, ruleset_catalog)
            else {
                return rejected_command(
                    "the opponent has no authored disarm defense check".to_owned(),
                );
            };
            let object_index = usize::from(object_index);
            let Some(object) = combat.enemy_held_objects.get(object_index).cloned() else {
                return rejected_command(
                    "the selected object is not held by the opponent".to_owned(),
                );
            };
            let (label, tag) = if matches!(action, CombatAction::MartialDisarm { .. }) {
                (
                    "Grapple: Strength (Athletics) check",
                    crate::AbilityCheckTag::Grapple,
                )
            } else {
                (
                    "Disarm: Strength (Athletics) check",
                    crate::AbilityCheckTag::Disarm,
                )
            };
            let check_foresight = foresight.take();
            let player_check = match roll_player_strength_check(
                state,
                ruleset_catalog,
                rng,
                label,
                tag,
                check_foresight,
            ) {
                Ok(check) => check,
                Err(reason) => return rejected_command(reason),
            };
            let base_opponent_mode = if object
                .disarm_advantage_expires_after_round
                .is_some_and(|expires_after_round| combat.round < expires_after_round)
            {
                crate::RollMode::Advantage
            } else {
                crate::RollMode::Normal
            };
            let opponent_exhaustion =
                exhaustion_effects_for_target(state, ruleset_catalog, CombatTarget::Enemy);
            let opponent_mode =
                apply_exhaustion_roll_mode(base_opponent_mode, opponent_exhaustion, true);
            let opponent_modifier = match apply_exhaustion_d20_penalty(
                i16::from(opponent_modifier),
                opponent_exhaustion,
            ) {
                Ok(modifier) => modifier,
                Err(reason) => return rejected_command(reason),
            };
            let opponent_check_foresight = opponent_foresight.take();
            let Some((opponent_check, _)) = foresight_combat::roll(
                rng,
                &format!("{} disarm defense", combat.setup.enemy_name),
                opponent_modifier,
                opponent_mode,
                opponent_check_foresight,
            ) else {
                return rejected_command(
                    "the opponent's disarm defense could not be rolled".to_owned(),
                );
            };
            let success = player_check.total > opponent_check.total;
            let previous_held_objects = combat.enemy_held_objects.clone();
            let mut current_held_objects = previous_held_objects.clone();
            let previous_dropped_objects = combat.dropped_objects.clone();
            let mut current_dropped_objects = previous_dropped_objects.clone();
            if success {
                current_held_objects.remove(object_index);
                current_dropped_objects.push(crate::DroppedDuelObject {
                    object: object.clone(),
                    distance_from_enemy_feet: 0,
                    direction: crate::DuelObjectDirection::AtFeet,
                    blocked_by_opaque_covering: false,
                    player_item: None,
                });
            }
            events.push(combat_check_event(player_check.clone(), check_foresight));
            events.push(combat_check_event(
                opponent_check.clone(),
                opponent_check_foresight,
            ));
            events.push(GameEvent::CombatDisarmResolved {
                object: object.clone(),
                player_total: player_check.total,
                opponent_total: opponent_check.total,
                opponent_ability: opponent_ability.clone(),
                opponent_mode,
                success,
                previous_held_objects,
                current_held_objects: current_held_objects.clone(),
                previous_dropped_objects,
                current_dropped_objects: current_dropped_objects.clone(),
            });
            let mut response_combat = combat.clone();
            response_combat.enemy_held_objects = current_held_objects;
            response_combat.dropped_objects = current_dropped_objects;
            let mut response_state = state.clone();
            if success && matches!(action, CombatAction::MartialDisarm { take: true, .. }) {
                response_state.inventory =
                    match inventory_with_duel_object(state, &object, inventory_rules) {
                        Ok(inventory) => inventory,
                        Err(reason) => return rejected_command(reason),
                    };
                let Some(grapple) = owned_grapple(&response_combat, ruleset_catalog) else {
                    return rejected_command("the grapple has ended".to_owned());
                };
                let condition = grapple.condition.clone();
                events.push(GameEvent::CombatMartialDisarmTaken { object });
                events.push(GameEvent::CombatGrappleReleased {
                    condition: condition.clone(),
                });
                response_combat.dropped_objects.pop();
                response_combat.conditions.retain(|active| {
                    active.target != CombatTarget::Enemy || active.condition != condition
                });
                clear_orphaned_grapple_pins(&mut response_combat, ruleset_catalog);
            }
            response_state.combat = Some(response_combat.clone());
            append_enemy_turn(
                events,
                &response_state,
                &response_combat,
                player_hp,
                i16::from(player_ac),
                ruleset_catalog,
                rng,
            )
        }
        _ => unreachable!("action dispatched to the wrong resolver"),
    }
}
