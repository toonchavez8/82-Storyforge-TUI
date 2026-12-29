//! Resolve weapon attacks and offhand strikes.

use super::super::weapon_mastery_cleave::{
    append_cleave_offer, cleave_targets_for_weapon, cleave_trigger_in_events,
};
use super::{
    AttackContext, CombatAction, CombatActor, CombatTarget, DiceRollRequest, GameEvent,
    ProficiencyDomain, ability_modifier, append_enemy_turn, append_offhand_weapon_attack,
    append_push_mastery_after_hit, append_topple_mastery_after_hit, apply_exhaustion_d20_penalty,
    attack_action_attack_count, attack_hits, condition_prevents_actions,
    configured_ability_modifier, damage_after_typed_adjustments, duel_armor_class,
    equipped_weapon_attack_bonus_in_slot, equipped_weapon_item_in_slot,
    exhaustion_effects_for_target, foresight_combat, next_attack_projection, proficiency_bonus,
    project_next_attack_condition, rejected_command, roll_weapon_damage,
    roll_weapon_damage_selected, selected_nick_offhand_weapon, throw_event,
    two_weapon_offhand_profile, typed_damage_adjustments, weapon_damage_floor,
    weapon_damage_reroll_threshold, weapon_strike_attack_mode_at_target,
    weapon_strike_damage_modifier_in_slot, weapon_throw_attack_mode, within_thrown_weapon_range,
    within_weapon_duel_range, within_weapon_duel_range_at_target,
};

/// Records the dropped instance when a thrown attack ends before the shared response path.
fn append_throw_event_if_needed(
    action: CombatAction,
    state: &crate::GameState,
    ruleset_catalog: &crate::RulesetCatalog,
    events: &mut Vec<GameEvent>,
) -> Result<(), String> {
    if action == CombatAction::WeaponThrow {
        events.push(
            throw_event(state, ruleset_catalog)
                .ok_or_else(|| "the thrown weapon could not be recorded".to_owned())?,
        );
    }
    Ok(())
}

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
        character,
        derived,
        mut events,
        player_hp,
        player_ac,
        ..
    } = context;
    let mut push_response_projection = None;
    match action {
        CombatAction::WeaponStrike
        | CombatAction::WeaponStrikeRerollLowDamage
        | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. }
        | CombatAction::WeaponStrikeVersatileTwoHanded
        | CombatAction::WeaponStrikeWithOffhand
        | CombatAction::WeaponThrow => {
            if condition_prevents_actions(combat, CombatTarget::Player, ruleset_catalog) {
                return rejected_command("the caster cannot act while incapacitated".to_owned());
            }
            if action == CombatAction::WeaponStrikeWithOffhand && combat.pending_offhand_attack {
                let mut projection = None;
                match append_offhand_weapon_attack(
                    state,
                    ruleset_catalog,
                    state,
                    combat.enemy_hp.max(0),
                    &mut events,
                    rng,
                    foresight.take(),
                ) {
                    Ok(Some(projected)) => projection = Some(projected),
                    Ok(None) => {}
                    Err(reason) => return rejected_command(reason),
                }
                let target_defeated = events.iter().any(|event| {
                    matches!(
                        event,
                        GameEvent::CombatDamageApplied {
                            target: CombatTarget::Enemy,
                            remaining_hp: 0,
                            ..
                        }
                    )
                });
                if append_cleave_offer(state, combat, ruleset_catalog, &mut events) {
                    return events;
                }
                if target_defeated {
                    return events;
                }
                let response_state = projection.as_ref().unwrap_or(state);
                let response_combat = response_state.combat.as_ref().unwrap_or(combat);
                return append_enemy_turn(
                    events,
                    response_state,
                    response_combat,
                    player_hp,
                    i16::from(player_ac),
                    ruleset_catalog,
                    rng,
                );
            }
            let strike_slot = crate::EquipmentSlot::Weapon;
            let Some(weapon_item) =
                equipped_weapon_item_in_slot(state, ruleset_catalog, strike_slot)
            else {
                return rejected_command(
                    "an equipped weapon with a valid profile is required".to_owned(),
                );
            };
            let Some(profile) = weapon_item.weapon_profile.as_ref() else {
                return rejected_command(
                    "an equipped weapon with a valid profile is required".to_owned(),
                );
            };
            let ability_modifier =
                match configured_ability_modifier(derived.as_ref(), profile.attack_ability) {
                    Ok(Some(modifier)) => modifier,
                    Ok(None) => i16::from(ability_modifier(
                        character.abilities.get(profile.attack_ability),
                    )),
                    Err(reason) => return rejected_command(reason),
                };
            let level = state
                .character
                .as_ref()
                .map_or(character.level, crate::CharacterAggregate::total_level);
            let proficient = state.character.as_ref().is_some_and(|character| {
                character
                    .proficiencies
                    .get(&ProficiencyDomain::Weapon)
                    .is_some_and(|weapons| weapons.contains(&profile.proficiency))
            });
            let attack_modifier = if proficient {
                ability_modifier.saturating_add(i16::from(proficiency_bonus(level)))
            } else {
                ability_modifier
            }
            .saturating_add(equipped_weapon_attack_bonus_in_slot(
                state,
                ruleset_catalog,
                strike_slot,
            ));
            let attack_modifier = match apply_exhaustion_d20_penalty(
                attack_modifier,
                exhaustion_effects_for_target(state, ruleset_catalog, CombatTarget::Player),
            ) {
                Ok(modifier) => modifier,
                Err(reason) => return rejected_command(reason),
            };
            let mut attack_projection = None;
            let two_handed_grip = action == CombatAction::WeaponStrikeVersatileTwoHanded;
            let mut selected_rerolls = match action {
                CombatAction::WeaponStrikeRerollSelectedLowDamage { die_mask } => Some(die_mask),
                _ => None,
            };
            let mut damage_die_offset = 0_usize;
            let defenses = typed_damage_adjustments(
                state,
                ruleset_catalog,
                target,
                &profile.damage_type,
                profile.magical,
                false,
            );
            let mut remaining_target_hp = match target {
                CombatTarget::Enemy => combat.enemy_hp,
                CombatTarget::AdditionalOpponent(id) => combat
                    .additional_opponents
                    .iter()
                    .find(|opponent| opponent.id == id)
                    .map_or(0, |opponent| opponent.hit_points),
                CombatTarget::Player | CombatTarget::Ally(_) => 0,
            }
            .max(0);
            let mut target_defeated = false;
            let attack_count = if action == CombatAction::WeaponThrow {
                1
            } else {
                attack_action_attack_count(state, ruleset_catalog)
            };
            for _ in 0..attack_count {
                let attack_state = attack_projection.as_ref().unwrap_or(state);
                if attack_state.combat.as_ref().is_none_or(|projected_combat| {
                    if action == CombatAction::WeaponThrow {
                        !within_thrown_weapon_range(projected_combat, profile)
                    } else if target != CombatTarget::Enemy {
                        !within_weapon_duel_range_at_target(projected_combat, profile, target)
                    } else {
                        !within_weapon_duel_range(projected_combat, profile)
                    }
                }) {
                    break;
                }
                let attack_mode = if action == CombatAction::WeaponThrow {
                    weapon_throw_attack_mode(attack_state, profile, ruleset_catalog)
                } else {
                    weapon_strike_attack_mode_at_target(
                        attack_state,
                        profile,
                        ruleset_catalog,
                        target,
                    )
                };
                let Some((attack, attack_event)) = foresight_combat::roll(
                    rng,
                    "Weapon strike attack",
                    attack_modifier,
                    attack_mode,
                    foresight.take(),
                ) else {
                    return rejected_command("the weapon attack could not be rolled".to_owned());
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
                let critical = attack
                    .dice
                    .iter()
                    .any(|die| die.kept && die.sides == 20 && die.value == 20);
                events.push(attack_event);
                events.push(GameEvent::CombatAttackResolved {
                    attacker: CombatActor::Player,
                    target: Some(target),
                    total: attack.total,
                    target_ac,
                    hit,
                });
                if hit {
                    let base_damage_dice = profile.damage_dice_for_grip(two_handed_grip);
                    let mut damage_dice = base_damage_dice.to_vec();
                    if critical {
                        damage_dice.extend(base_damage_dice.iter().copied());
                    }
                    let damage_request = DiceRollRequest {
                        label: "Weapon strike damage".to_owned(),
                        dice: damage_dice,
                        modifier: weapon_strike_damage_modifier_in_slot(
                            state,
                            ruleset_catalog,
                            ability_modifier,
                            strike_slot,
                        ),
                        mode: crate::RollMode::Normal,
                        drop_lowest: 0,
                        drop_highest: 0,
                        d20_floor: None,
                    };
                    let threshold = matches!(
                        action,
                        CombatAction::WeaponStrikeRerollLowDamage
                            | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. }
                    )
                    .then(|| weapon_damage_reroll_threshold(state, ruleset_catalog))
                    .flatten();
                    let minimum = weapon_damage_floor(
                        state,
                        ruleset_catalog,
                        crate::EquipmentSlot::Weapon,
                        two_handed_grip,
                    );
                    let damage_result = if let Some(selected) = &mut selected_rerolls {
                        threshold.and_then(|threshold| {
                            roll_weapon_damage_selected(
                                rng,
                                &damage_request,
                                threshold,
                                minimum,
                                selected,
                                damage_die_offset,
                            )
                        })
                    } else {
                        roll_weapon_damage(rng, &damage_request, threshold, minimum)
                    };
                    let Some((damage, rerolls, damage_total)) = damage_result else {
                        return rejected_command(
                            "the selected weapon damage dice are invalid or could not be rolled"
                                .to_owned(),
                        );
                    };
                    damage_die_offset = damage_die_offset.saturating_add(damage.dice.len());
                    let rolled_damage = i32::from(damage_total.max(0));
                    let damage_before_cap = damage_after_typed_adjustments(
                        rolled_damage,
                        defenses.multiplier,
                        false,
                        defenses.resisted,
                        defenses.immune,
                    );
                    let amount = damage_before_cap.min(remaining_target_hp);
                    remaining_target_hp = remaining_target_hp.saturating_sub(amount).max(0);
                    events.push(GameEvent::DiceRolled {
                        roll: Box::new(damage),
                    });
                    events.extend(rerolls.into_iter().map(|roll| GameEvent::DiceRolled {
                        roll: Box::new(roll),
                    }));
                    events.push(GameEvent::CombatDamageApplied {
                        target,
                        amount,
                        remaining_hp: remaining_target_hp,
                        concentration_save: None,
                        damage_adjustment: Some(Box::new(crate::CombatDamageAdjustment {
                            damage_type: profile.damage_type.clone(),
                            rolled_damage,
                            resisted: defenses.resisted,
                            vulnerable: defenses.vulnerable,
                            immune: defenses.immune,
                        })),
                    });
                    if remaining_target_hp == 0 {
                        if selected_rerolls
                            .as_ref()
                            .is_some_and(|mask| mask.iter().any(|word| *word != 0))
                        {
                            return rejected_command(
                                "a selected damage die was not rolled by this attack".to_owned(),
                            );
                        }
                        if let Err(reason) = append_throw_event_if_needed(
                            action,
                            state,
                            ruleset_catalog,
                            &mut events,
                        ) {
                            return rejected_command(reason);
                        }
                        let cleave_trigger =
                            cleave_trigger_in_events(state, ruleset_catalog, &events, events.len());
                        let cleave_available =
                            cleave_trigger.is_some_and(|(source_target, weapon, slot)| {
                                !cleave_targets_for_weapon(
                                    state,
                                    combat,
                                    source_target,
                                    &weapon,
                                    slot,
                                    ruleset_catalog,
                                )
                                .is_empty()
                            });
                        if cleave_available {
                            target_defeated = true;
                            break;
                        }
                        return events;
                    }
                    if let Some(character) = state.character.as_ref()
                        && let Some(event) = crate::weapon_mastery::sap_application_event(
                            character,
                            ruleset_catalog,
                            &weapon_item.id,
                            crate::EquipmentSlot::Weapon,
                            target,
                        )
                    {
                        events.push(event);
                    }
                    if let Some(character) = state.character.as_ref()
                        && let Some(event) = crate::weapon_mastery::slow_application_event(
                            character,
                            ruleset_catalog,
                            &weapon_item.id,
                            crate::EquipmentSlot::Weapon,
                            amount,
                            remaining_target_hp,
                            target,
                        )
                    {
                        events.push(event);
                    }
                    if let Some(character) = state.character.as_ref()
                        && let Some(event) = crate::weapon_mastery::vex_application_event(
                            character,
                            ruleset_catalog,
                            &weapon_item.id,
                            crate::EquipmentSlot::Weapon,
                            amount,
                            remaining_target_hp,
                            target,
                        )
                    {
                        if let GameEvent::CombatWeaponMasteryVexApplied { condition, .. } = &event {
                            attack_projection = Some(project_next_attack_condition(
                                state,
                                ruleset_catalog,
                                condition,
                                target,
                            ));
                        }
                        events.push(event);
                    }
                    let topple_state = attack_projection.as_ref().unwrap_or(state);
                    match append_topple_mastery_after_hit(
                        topple_state,
                        ruleset_catalog,
                        &weapon_item.id,
                        crate::EquipmentSlot::Weapon,
                        ability_modifier,
                        target,
                        &mut events,
                        rng,
                    ) {
                        Ok(Some(projected)) => attack_projection = Some(projected),
                        Ok(None) => {}
                        Err(reason) => return rejected_command(reason),
                    }
                    let push_state = attack_projection.as_ref().unwrap_or(state);
                    if let Some(projected) = append_push_mastery_after_hit(
                        push_state,
                        ruleset_catalog,
                        &weapon_item.id,
                        crate::EquipmentSlot::Weapon,
                        target,
                        &mut events,
                    ) {
                        push_response_projection = Some(projected.clone());
                        attack_projection = Some(projected);
                    }
                } else if profile.mastery == Some(crate::WeaponMasteryProperty::Graze)
                    && state.character.as_ref().is_some_and(|character| {
                        crate::weapon_mastery::character_mastered_weapon(
                            character,
                            ruleset_catalog,
                            &weapon_item.id,
                        )
                    })
                {
                    // Graze uses only the attack ability modifier, so style
                    // damage bonuses and weapon damage dice do not apply.
                    let rolled_damage = i32::from(ability_modifier.max(0));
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
                            damage_type: profile.damage_type.clone(),
                            rolled_damage,
                            resisted: defenses.resisted,
                            vulnerable: defenses.vulnerable,
                            immune: defenses.immune,
                        })),
                    });
                    if remaining_target_hp == 0 {
                        if let Err(reason) = append_throw_event_if_needed(
                            action,
                            state,
                            ruleset_catalog,
                            &mut events,
                        ) {
                            return rejected_command(reason);
                        }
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
            if !target_defeated
                && selected_rerolls
                    .as_ref()
                    .is_some_and(|mask| mask.iter().any(|word| *word != 0))
            {
                return rejected_command(
                    "a selected damage die was not rolled by this attack".to_owned(),
                );
            }
            if action == CombatAction::WeaponStrikeWithOffhand && !target_defeated {
                match append_offhand_weapon_attack(
                    state,
                    ruleset_catalog,
                    attack_projection.as_ref().unwrap_or(state),
                    remaining_target_hp,
                    &mut events,
                    rng,
                    foresight.take(),
                ) {
                    Ok(Some(projected)) => push_response_projection = Some(projected),
                    Ok(None) => {}
                    Err(reason) => return rejected_command(reason),
                }
            }
            if let Err(reason) =
                append_throw_event_if_needed(action, state, ruleset_catalog, &mut events)
            {
                return rejected_command(reason);
            }
            let response_state = push_response_projection.as_ref().unwrap_or(state);
            let response_combat = response_state.combat.as_ref().unwrap_or(combat);
            let cleave_offered = append_cleave_offer(
                response_state,
                response_combat,
                ruleset_catalog,
                &mut events,
            );
            let offhand_available = action == CombatAction::WeaponStrike
                && !combat.bonus_action_used
                && selected_nick_offhand_weapon(state, ruleset_catalog).is_none()
                && two_weapon_offhand_profile(state, ruleset_catalog)
                    .is_some_and(|offhand| within_weapon_duel_range(combat, offhand));
            if offhand_available && !target_defeated {
                // Pause before the opponent response so the player can see the Attack action's results.
                // The saved pending flag restores this exact choice after a relaunch.
                events.push(GameEvent::CombatOffhandAttackOffered);
            }
            if cleave_offered || (offhand_available && !target_defeated) {
                return events;
            }
            if target_defeated {
                return events;
            }
        }
        _ => unreachable!("action dispatched to the wrong resolver"),
    }

    let response_state = push_response_projection.as_ref().unwrap_or(state);
    let response_combat = response_state.combat.as_ref().unwrap_or(combat);
    append_enemy_turn(
        events,
        response_state,
        response_combat,
        player_hp,
        i16::from(player_ac),
        ruleset_catalog,
        rng,
    )
}
