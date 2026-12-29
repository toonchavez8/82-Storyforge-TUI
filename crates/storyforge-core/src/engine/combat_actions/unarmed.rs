//! Resolve unarmed strikes and martial takedowns.

use super::{
    Ability, AttackContext, CombatAction, CombatActor, CombatTarget, ContentId, GameEvent,
    ability_modifier, append_enemy_turn, apply_exhaustion_d20_penalty, attack_action_attack_count,
    attack_hits, combat_check_event, condition_prevents_actions, configured_ability_modifier,
    damage_after_typed_adjustments, duel_armor_class, exhaustion_effects_for_target,
    foresight_combat, grapple_contest_rolls, is_prone, martial_grapple_available,
    next_attack_projection, proficiency_bonus, prone_condition_definition,
    prone_condition_snapshot, rejected_command, roll_dice, typed_damage_adjustments,
    unarmed_strike_attack_mode_at_target, unarmed_strike_damage_bonus, unarmed_strike_damage_die,
    unarmed_strike_damage_request, unarmed_strike_fixed_damage,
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
        target,
        ruleset_catalog,
        rng,
        mut foresight,
        mut opponent_foresight,
        character,
        derived,
        mut events,
        player_hp,
        player_ac,
        ..
    } = context;
    match action {
        CombatAction::UnarmedStrike | CombatAction::MartialTakedown => {
            if condition_prevents_actions(combat, CombatTarget::Player, ruleset_catalog) {
                return rejected_command("the caster cannot act while incapacitated".to_owned());
            }
            if action == CombatAction::MartialTakedown {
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
                    previous_conditions: combat.conditions.clone(),
                    current_conditions: combat.conditions.clone(),
                });
                if !success {
                    return append_enemy_turn(
                        events,
                        state,
                        combat,
                        player_hp,
                        i16::from(player_ac),
                        ruleset_catalog,
                        rng,
                    );
                }
            }
            let strength_modifier =
                match configured_ability_modifier(derived.as_ref(), Ability::Strength) {
                    Ok(Some(modifier)) => modifier,
                    Ok(None) => i16::from(ability_modifier(character.abilities.strength)),
                    Err(reason) => return rejected_command(reason),
                };
            let proficiency_level = state
                .character
                .as_ref()
                .map_or(character.level, crate::CharacterAggregate::total_level);
            let attack_modifier = match apply_exhaustion_d20_penalty(
                strength_modifier.saturating_add(i16::from(proficiency_bonus(proficiency_level))),
                exhaustion_effects_for_target(state, ruleset_catalog, CombatTarget::Player),
            ) {
                Ok(modifier) => modifier,
                Err(reason) => return rejected_command(reason),
            };
            let mut attack_projection = None;
            let Ok(damage_type) = ContentId::new("core.damage.bludgeoning") else {
                return rejected_command("the bludgeoning damage type is invalid".to_owned());
            };
            let defenses = typed_damage_adjustments(
                state,
                ruleset_catalog,
                target,
                &damage_type,
                false,
                false,
            );
            let target_hit_points = match target {
                CombatTarget::Enemy => Some(combat.enemy_hp),
                CombatTarget::AdditionalOpponent(id) => combat
                    .additional_opponents
                    .iter()
                    .find(|opponent| opponent.id == id)
                    .map(|opponent| opponent.hit_points),
                CombatTarget::Player | CombatTarget::Ally(_) => None,
            };
            let Some(mut remaining_target_hp) =
                target_hit_points.map(|hit_points| hit_points.max(0))
            else {
                return rejected_command(
                    "the selected strike target is not an opponent".to_owned(),
                );
            };
            let attacks = if action == CombatAction::MartialTakedown {
                1
            } else {
                attack_action_attack_count(state, ruleset_catalog)
            };
            for _ in 0..attacks {
                let attack_state = attack_projection.as_ref().unwrap_or(state);
                let attack_mode =
                    unarmed_strike_attack_mode_at_target(attack_state, ruleset_catalog, target);
                let Some((attack, attack_event)) = foresight_combat::roll(
                    rng,
                    "Unarmed strike attack",
                    attack_modifier,
                    attack_mode,
                    foresight.take(),
                ) else {
                    return rejected_command(
                        "the unarmed strike attack could not be rolled".to_owned(),
                    );
                };
                let target_base_ac = match target {
                    CombatTarget::Enemy => Some(combat.setup.enemy_ac),
                    CombatTarget::AdditionalOpponent(id) => combat
                        .setup
                        .additional_opponents
                        .iter()
                        .find(|opponent| opponent.id == id)
                        .map(|opponent| opponent.armor_class),
                    CombatTarget::Player | CombatTarget::Ally(_) => None,
                };
                let Some(target_base_ac) = target_base_ac else {
                    return rejected_command(
                        "the selected strike target is not an opponent".to_owned(),
                    );
                };
                let target_ac =
                    match duel_armor_class(target_base_ac, combat, ruleset_catalog, target) {
                        Ok(armor_class) => armor_class,
                        Err(reason) => return rejected_command(reason),
                    };
                let hit = attack_hits(&attack, target_ac);
                events.push(attack_event);
                events.push(GameEvent::CombatAttackResolved {
                    attacker: CombatActor::Player,
                    target: Some(target),
                    total: attack.total,
                    target_ac,
                    hit,
                });
                if hit {
                    let rolled_damage =
                        if let Some(sides) = unarmed_strike_damage_die(state, ruleset_catalog) {
                            let request =
                                unarmed_strike_damage_request(sides, strength_modifier, &attack);
                            let Some(damage) = roll_dice(rng, &request) else {
                                return rejected_command(
                                    "the unarmed damage could not be rolled".to_owned(),
                                );
                            };
                            let amount = i32::from(damage.total.max(0)).saturating_add(i32::from(
                                unarmed_strike_damage_bonus(state, ruleset_catalog),
                            ));
                            events.push(GameEvent::DiceRolled {
                                roll: Box::new(damage),
                            });
                            amount
                        } else {
                            unarmed_strike_fixed_damage(state, ruleset_catalog, strength_modifier)
                        };
                    let damage_before_cap = damage_after_typed_adjustments(
                        rolled_damage,
                        defenses.multiplier,
                        false,
                        defenses.resisted,
                        defenses.immune,
                    );
                    let amount = damage_before_cap.min(remaining_target_hp);
                    remaining_target_hp = remaining_target_hp.saturating_sub(amount).max(0);
                    events.push(GameEvent::CombatDamageApplied {
                        target,
                        amount,
                        remaining_hp: remaining_target_hp,
                        concentration_save: None,
                        damage_adjustment: Some(Box::new(crate::CombatDamageAdjustment {
                            damage_type: damage_type.clone(),
                            rolled_damage,
                            resisted: defenses.resisted,
                            vulnerable: defenses.vulnerable,
                            immune: defenses.immune,
                        })),
                    });
                    if remaining_target_hp == 0 {
                        return events;
                    }
                }
                if attack_projection.is_none() {
                    attack_projection = next_attack_projection(
                        state,
                        ruleset_catalog,
                        CombatTarget::Player,
                        target,
                    );
                }
            }
            if action == CombatAction::MartialTakedown {
                let mut response_combat = combat.clone();
                response_combat.enemy_hp = remaining_target_hp;
                if !is_prone(&combat.conditions, ruleset_catalog, target) {
                    let Some(definition) = prone_condition_definition(ruleset_catalog) else {
                        return rejected_command("the ruleset has no Prone condition".to_owned());
                    };
                    events.push(GameEvent::CombatTakedownKnockedProne {
                        condition: definition.id.clone(),
                    });
                    response_combat.conditions =
                        prone_condition_snapshot(&response_combat.conditions, definition);
                }
                let mut response_state = state.clone();
                response_state.combat = Some(response_combat.clone());
                return append_enemy_turn(
                    events,
                    &response_state,
                    &response_combat,
                    player_hp,
                    i16::from(player_ac),
                    ruleset_catalog,
                    rng,
                );
            }
            if target == CombatTarget::Enemy
                && martial_grapple_available(state, ruleset_catalog)
                && events.iter().any(|event| {
                    matches!(
                        event,
                        GameEvent::CombatAttackResolved {
                            attacker: CombatActor::Player,
                            hit: true,
                            ..
                        }
                    )
                })
            {
                events.push(GameEvent::CombatMartialGrappleOffered);
                return events;
            }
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
