//! Resolve escape, healing, and other duel actions.

use super::{
    Ability, AttackContext, CombatAction, CombatOutcome, CombatTarget, GameEvent,
    active_dedications, append_combat_end, append_enemy_turn, apply_exhaustion_d20_penalty,
    apply_exhaustion_roll_mode, apply_save_disadvantage, armor_class_with_conditions,
    armor_impairs_ability, condition_action_removal_event, exhaustion_effects_for_target,
    foresight_combat, rejected_command,
};

#[expect(
    clippy::too_many_lines,
    reason = "the action and its event order are reviewed together"
)]
pub(super) fn resolve(context: AttackContext<'_>) -> Vec<crate::GameEvent> {
    let AttackContext {
        state,
        combat,
        ruleset_catalog,
        rng,
        mut foresight,
        mut events,
        mut player_hp,
        dexterity_modifier,
        max_hp,
        player_ac,
        base_player_ac,
        selected_action_removable_condition,
        action,
        ..
    } = context;
    match action {
        CombatAction::UseItem => {
            if !combat.item_available {
                return vec![GameEvent::CommandRejected {
                    reason: "the duel item has already been used".to_owned(),
                }];
            }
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
            let exhaustion =
                exhaustion_effects_for_target(state, ruleset_catalog, CombatTarget::Player);
            let escape_modifier = match apply_exhaustion_d20_penalty(dexterity_modifier, exhaustion)
            {
                Ok(modifier) => modifier,
                Err(reason) => return rejected_command(reason),
            };
            let escape_mode = apply_save_disadvantage(
                apply_exhaustion_roll_mode(crate::RollMode::Normal, exhaustion, true),
                armor_impairs_ability(state, ruleset_catalog, Ability::Dexterity),
            );
            let Some((roll, roll_event)) = foresight_combat::roll(
                rng,
                "Escape check",
                escape_modifier,
                escape_mode,
                foresight.take(),
            ) else {
                return vec![GameEvent::CommandRejected {
                    reason: "the escape dice could not be rolled".to_owned(),
                }];
            };
            let success = roll.total >= i16::from(combat.setup.escape_dc);
            events.push(roll_event);
            events.push(GameEvent::CombatEscapeResolved {
                total: roll.total,
                dc: combat.setup.escape_dc,
                success,
            });
            if success {
                return append_combat_end(events, combat, CombatOutcome::Escaped, state);
            }
        }
        CombatAction::MaintainDedication => {
            let spells = active_dedications(combat, ruleset_catalog);
            if !combat.dedication_upkeep_due || spells.is_empty() {
                return rejected_command("there is no dedication due for maintenance".to_owned());
            }
            events.push(GameEvent::DedicationMaintained { spells });
        }
        CombatAction::RemoveActionRemovableCondition { .. } => {
            let Some(condition) = selected_action_removable_condition.as_ref() else {
                return rejected_command(
                    "the selected condition cannot be removed by an action".to_owned(),
                );
            };
            let Some(removal_event) = condition_action_removal_event(
                combat,
                ruleset_catalog,
                CombatTarget::Player,
                Some(condition),
            ) else {
                return rejected_command(
                    "the selected condition cannot be removed by an action".to_owned(),
                );
            };
            let remaining_conditions = match &removal_event {
                GameEvent::CombatConditionRemovedByAction {
                    remaining_conditions,
                    ..
                } => remaining_conditions.clone(),
                _ => {
                    return rejected_command(
                        "the selected condition cannot be removed by an action".to_owned(),
                    );
                }
            };
            events.push(removal_event);
            let mut response_combat = combat.clone();
            response_combat.conditions = remaining_conditions;
            let mut response_state = state.clone();
            response_state.combat = Some(response_combat.clone());
            let response_player_ac = match armor_class_with_conditions(
                base_player_ac,
                &response_combat.conditions,
                ruleset_catalog,
                CombatTarget::Player,
            ) {
                Ok(armor_class) => armor_class,
                Err(reason) => return rejected_command(reason),
            };
            return append_enemy_turn(
                events,
                &response_state,
                &response_combat,
                player_hp,
                i16::from(response_player_ac),
                ruleset_catalog,
                rng,
            );
        }
        _ => unreachable!("action dispatched to the wrong resolver"),
    }

    append_enemy_turn(
        events,
        state,
        combat,
        player_hp,
        i16::from(player_ac),
        ruleset_catalog,
        rng,
    )
}
