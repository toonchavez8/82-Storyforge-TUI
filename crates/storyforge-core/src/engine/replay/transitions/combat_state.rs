//! Replays combat state events.

use super::super::super::{
    CombatAction, CombatActor, CombatTarget, GameEvent, apply_combat_damage,
    apply_magical_adrenaline_event, apply_recovery_event, apply_sunlight_damage_event,
    apply_throw_event, class_healing, damage_after_typed_adjustments,
    equipped_weapon_profile_in_slot, rest_exhaustion_event_matches, roll_concentration_save,
    selected_nick_offhand_weapon, set_player_hit_points, short_rest_hit_dice,
    short_rest_slot_recovery, spend_next_attack_conditions_at_target, target_hit_points,
    two_weapon_offhand_profile, typed_damage_adjustments, unarmed_strike_damage_is_valid,
    weapon_strike_damage_is_valid,
};
use super::super::rng_from_state;
use super::{ReplayContext, ReplayStep};

#[expect(
    clippy::too_many_lines,
    reason = "keeps related event validation and state updates together"
)]
pub(super) fn apply(
    context: &mut ReplayContext<'_>,
    event_index: usize,
    event: &GameEvent,
) -> ReplayStep {
    let state = &mut *context.state;
    let events = context.events;
    let inventory_rules = context.inventory_rules;
    let ruleset_catalog = context.ruleset_catalog;
    let pending_attack_condition_spend = &mut context.pending_attack_condition_spend;
    match event {
        GameEvent::CombatStarted { combat } => {
            state.magic_sense = None;
            state.visual_observation = None;
            state.hunted_tracking = None;
            state.companions.acted.clear();
            let mut started = (**combat).clone();
            if let Some(field) = started.battlefield.as_mut()
                && let Some(position) = field
                    .positions
                    .get(&crate::BattlefieldActor::Player)
                    .copied()
            {
                for (actor, _) in state
                    .companions
                    .records
                    .iter()
                    .filter(|(_, record)| record.status == crate::CompanionStatus::Active)
                {
                    field
                        .positions
                        .insert(crate::BattlefieldActor::Companion(actor.clone()), position);
                }
            }
            if let Some(world) = state.world.as_mut() {
                for condition in std::mem::take(&mut world.timed_conditions) {
                    if condition.rounds_remaining > 0 && !started.conditions.contains(&condition) {
                        started.conditions.push(condition);
                    }
                }
            }
            state.combat = Some(started);
        }
        GameEvent::CombatOffhandAttackStarted => {
            let offhand_action = matches!(
                events.first(),
                Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::WeaponStrikeWithOffhand
                })
            ) && two_weapon_offhand_profile(state, ruleset_catalog).is_some();
            let selected_nick = selected_nick_offhand_weapon(state, ruleset_catalog).is_some();
            if offhand_action && let Some(combat) = state.combat.as_mut() {
                combat.pending_offhand_attack = false;
                if !selected_nick && !combat.bonus_action_used {
                    combat.bonus_action_used = true;
                }
            }
        }
        GameEvent::CombatWeaponThrown { object } => {
            apply_throw_event(state, ruleset_catalog, inventory_rules, events, object);
        }
        GameEvent::CombatThrownWeaponRecovered {
            object_index,
            object,
        } => {
            apply_recovery_event(
                state,
                ruleset_catalog,
                inventory_rules,
                events,
                *object_index,
                object,
            );
        }
        GameEvent::CombatSunlightDamageApplied { .. } => {
            apply_sunlight_damage_event(state, events, event_index, ruleset_catalog);
        }
        GameEvent::CombatDamageApplied {
            target,
            amount,
            remaining_hp,
            concentration_save,
            damage_adjustment,
        } => {
            let unarmed_strike = matches!(
                events.first(),
                Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::UnarmedStrike | CombatAction::MartialTakedown
                })
            );
            let weapon_strike = matches!(
                events.first(),
                Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::WeaponStrike
                        | CombatAction::WeaponStrikeRerollLowDamage
                        | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. }
                        | CombatAction::WeaponStrikeVersatileTwoHanded
                        | CombatAction::WeaponStrikeWithOffhand
                        | CombatAction::CleaveExtraAttack
                        | CombatAction::WeaponThrow
                })
            );
            let weapon_slot = events[..event_index]
                .iter()
                .rev()
                .find_map(|prior| match prior {
                    GameEvent::CombatCleaveAttackStarted { slot, .. } => Some(*slot),
                    _ => None,
                })
                .unwrap_or_else(|| {
                    if events[..event_index].contains(&GameEvent::CombatOffhandAttackStarted) {
                        crate::EquipmentSlot::OffhandWeapon
                    } else {
                        crate::EquipmentSlot::Weapon
                    }
                });
            let strike_profile =
                equipped_weapon_profile_in_slot(state, ruleset_catalog, weapon_slot);
            let movement_damage_type = events[..event_index].iter().rev().find_map(|prior| {
                let GameEvent::CombatConditionMovementSaveResolved {
                    target: saved_target,
                    condition,
                    success: false,
                    ..
                } = prior
                else {
                    return None;
                };
                (*saved_target == *target).then(|| {
                    ruleset_catalog
                        .conditions
                        .iter()
                        .find(|definition| definition.id == *condition)
                        .and_then(|definition| definition.movement_trigger.as_ref())
                        .map(|trigger| trigger.damage_on_failure.damage_type.clone())
                })?
            });
            let enemy_basic_attack_damage = state.combat.as_ref().and_then(|combat| {
                (matches!(target, CombatTarget::Player | CombatTarget::Ally(_))
                    && events[..event_index].iter().any(|prior| {
                        matches!(
                            prior,
                            GameEvent::CombatAttackResolved {
                                attacker: CombatActor::Enemy,
                                target: Some(attack_target),
                                ..
                            } if attack_target == target
                        )
                    }))
                .then(|| {
                    combat
                        .setup
                        .enemy_basic_attack_damage_type
                        .as_deref()
                        .cloned()
                })?
            });
            let expected_basic_attack_type = enemy_basic_attack_damage;
            let recorded_attack_target = events[..event_index]
                .iter()
                .rev()
                .find_map(GameEvent::combat_attack_target);
            let attack_target_matches =
                !(unarmed_strike || weapon_strike) || recorded_attack_target == Some(*target);
            let strike_damage_adjustment_required =
                *target != CombatTarget::Player && (unarmed_strike || weapon_strike);
            let damage_adjustment_required = strike_damage_adjustment_required
                || movement_damage_type.is_some()
                || expected_basic_attack_type.is_some();
            let damage_adjustment_valid = match damage_adjustment.as_deref() {
                None => !damage_adjustment_required,
                Some(adjustment) => {
                    if state.combat.is_none() {
                        return ReplayStep::SkipCleanup;
                    }
                    let expected_damage_type_matches = match target {
                        _ if let Some(damage_type) = &movement_damage_type => {
                            damage_type == &adjustment.damage_type
                        }
                        CombatTarget::Player => expected_basic_attack_type
                            .as_ref()
                            .is_some_and(|damage_type| damage_type == &adjustment.damage_type),
                        CombatTarget::Ally(_) => expected_basic_attack_type
                            .as_ref()
                            .is_some_and(|damage_type| damage_type == &adjustment.damage_type),
                        CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_)
                            if unarmed_strike =>
                        {
                            adjustment.damage_type.as_str() == "core.damage.bludgeoning"
                        }
                        CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_)
                            if weapon_strike =>
                        {
                            strike_profile.is_some_and(|profile| {
                                profile.damage_type == adjustment.damage_type
                            })
                        }
                        CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_) => false,
                    };
                    let magical = if expected_basic_attack_type.is_some() {
                        state
                            .combat
                            .as_ref()
                            .is_some_and(|combat| combat.setup.enemy_basic_attack_magical)
                    } else if *target == CombatTarget::Enemy && unarmed_strike {
                        false
                    } else if *target == CombatTarget::Enemy && weapon_strike {
                        strike_profile.is_some_and(|profile| profile.magical)
                    } else if matches!(target, CombatTarget::AdditionalOpponent(_))
                        && unarmed_strike
                    {
                        false
                    } else if matches!(target, CombatTarget::AdditionalOpponent(_)) && weapon_strike
                    {
                        strike_profile.is_some_and(|profile| profile.magical)
                    } else {
                        true
                    };
                    let defenses = typed_damage_adjustments(
                        state,
                        ruleset_catalog,
                        *target,
                        &adjustment.damage_type,
                        magical,
                        false,
                    );
                    let strike_damage_valid = if unarmed_strike {
                        !strike_damage_adjustment_required
                            || unarmed_strike_damage_is_valid(
                                state,
                                ruleset_catalog,
                                events,
                                event_index,
                                adjustment,
                                *target,
                            )
                    } else if weapon_strike {
                        !strike_damage_adjustment_required
                            || weapon_strike_damage_is_valid(
                                state,
                                ruleset_catalog,
                                events,
                                event_index,
                                adjustment,
                                *target,
                            )
                    } else {
                        true
                    };
                    let damage_before_cap = damage_after_typed_adjustments(
                        adjustment.rolled_damage,
                        defenses.multiplier,
                        false,
                        defenses.resisted,
                        defenses.immune,
                    );
                    let hp = target_hit_points(state, ruleset_catalog, *target)
                        .map_or(0, |(hp, _)| hp.max(0));
                    expected_damage_type_matches
                        && defenses.resisted == adjustment.resisted
                        && defenses.vulnerable == adjustment.vulnerable
                        && defenses.immune == adjustment.immune
                        && strike_damage_valid
                        && *amount == damage_before_cap.min(hp)
                }
            };
            let target_hp_matches =
                target_hit_points(state, ruleset_catalog, *target).is_ok_and(|(hp, _)| {
                    *amount >= 0 && *amount <= hp && hp - *amount == *remaining_hp
                });
            if attack_target_matches && damage_adjustment_valid && target_hp_matches {
                let mut rng = rng_from_state(state);
                if roll_concentration_save(
                    state,
                    ruleset_catalog,
                    *target,
                    *amount,
                    *remaining_hp,
                    &mut rng,
                )
                .is_ok_and(|expected| expected == *concentration_save)
                    && apply_combat_damage(
                        state,
                        ruleset_catalog,
                        *target,
                        *amount,
                        *remaining_hp,
                        concentration_save.as_deref(),
                    )
                    .is_ok()
                    && let Some(attacker) = pending_attack_condition_spend.take()
                {
                    spend_next_attack_conditions_at_target(
                        state,
                        ruleset_catalog,
                        attacker,
                        *target,
                    );
                }
            }
        }
        GameEvent::CombatItemConsumed => {
            if let Some(combat) = state.combat.as_mut() {
                combat.item_available = false;
            }
        }
        GameEvent::CombatSpellSlotSpent { level } => {
            if let Some(character) = state.player_character.as_mut()
                && let Some(slot) = character
                    .spellcasting
                    .slots
                    .get_mut(usize::from(level.saturating_sub(1)))
            {
                slot.remaining = slot.remaining.saturating_sub(1);
            }
        }
        GameEvent::CombatPlayerHealed { hp } => {
            set_player_hit_points(state, *hp);
        }
        GameEvent::MagicalAdrenalineUsed { .. } => {
            apply_magical_adrenaline_event(state, ruleset_catalog, event);
        }
        GameEvent::ClassHealingUsed { feature, .. } => {
            if matches!(events.first(), Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::UseClassHealing { feature_index }
                }) if ruleset_catalog.features.get(usize::from(*feature_index)).is_some_and(|entry| &entry.id == feature))
            {
                class_healing::apply(state, ruleset_catalog, event);
            }
        }
        GameEvent::Rested {
            hp,
            previous_exhaustion_levels,
            exhaustion_levels,
            provisions,
            resources,
            spell_slots,
            temporary_spell_slots,
        } => {
            state.magic_sense = None;
            state.visual_observation = None;
            state.hunted_tracking = None;
            set_player_hit_points(state, *hp);
            for companion in state
                .companions
                .records
                .values_mut()
                .filter(|record| record.status == crate::CompanionStatus::Active)
            {
                for slot in companion.spellcasting.slots.values_mut() {
                    slot.current = slot.maximum;
                }
                companion.spellcasting.temporary_slots.clear();
            }
            if rest_exhaustion_event_matches(
                state,
                ruleset_catalog,
                inventory_rules,
                *previous_exhaustion_levels,
                *exhaustion_levels,
                provisions,
            ) && let (Some(character), Some(levels)) =
                (state.character.as_mut(), *exhaustion_levels)
            {
                character.exhaustion_levels = levels;
            }
            if !spell_slots.is_empty()
                && let Some(character) = state.player_character.as_mut()
            {
                for (index, slot) in character.spellcasting.slots.iter_mut().enumerate() {
                    if spell_slots.contains_key(&u8::try_from(index + 1).unwrap_or(u8::MAX)) {
                        slot.remaining = slot.maximum;
                    }
                }
            }
            if let Some(character) = state.character.as_mut() {
                if let Some(profile) = ruleset_catalog.hit_dice.as_ref()
                    && let (Some(previous), Some(current)) = (
                        character.resources.get(&profile.resource).copied(),
                        resources.get(&profile.resource).copied(),
                    )
                {
                    short_rest_hit_dice::recover_dice(character, previous, current);
                }
                character.resources.extend(resources.clone());
                if !spell_slots.is_empty() {
                    character.spellcasting.slots.clone_from(spell_slots);
                }
                character
                    .spellcasting
                    .temporary_slots
                    .clone_from(temporary_spell_slots);
            }
        }
        GameEvent::ShortRested { resources } => {
            state.magic_sense = None;
            state.visual_observation = None;
            state.hunted_tracking = None;
            state.short_rest_hit_dice_spent = None;
            if let Some(character) = state.character.as_mut() {
                character.resources.extend(resources.clone());
            }
        }
        GameEvent::ShortRestHitDice { .. } => {
            let _ = short_rest_hit_dice::apply(state, ruleset_catalog, event);
        }
        GameEvent::ShortRestHitDieSpent { .. } => {
            state.magic_sense = None;
            state.visual_observation = None;
            short_rest_hit_dice::apply_spent(state, ruleset_catalog, event);
        }
        GameEvent::ShortRestSlotRecovery { slots, .. } => {
            short_rest_slot_recovery::apply(state, ruleset_catalog, slots, event);
        }

        _ => unreachable!("event routed to the wrong replay handler"),
    }
    ReplayStep::Applied
}
