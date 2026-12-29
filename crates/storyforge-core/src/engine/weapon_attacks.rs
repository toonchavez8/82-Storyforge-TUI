//! Resolve and validate equipped weapon attacks.

use super::{
    ChaCha8Rng, CombatAction, CombatActor, CombatTarget, DiceGroup, DiceRollRequest, GameEvent,
    GameState, ProficiencyDomain, RulesetCatalog, WeaponDamageReplayContext,
    WeaponStrikeReplayContext, ability_modifier, active_character_features,
    apply_exhaustion_d20_penalty, apply_weapon_damage_floor, attack_hits,
    condition_prevents_actions, configured_ability_modifier, damage_after_typed_adjustments,
    derive_current_character, duel_armor_class, equipped_weapon_item_in_slot,
    exhaustion_effects_for_target, foresight_combat, proficiency_bonus,
    replayed_weapon_damage_total, rng_from_state, roll_dice, selected_damage_die,
    target_hit_points, typed_damage_adjustments, unarmed_strike_damage_bonus,
    unarmed_strike_damage_request, versatile_two_handed_attack_allowed, weapon_damage_floor,
    weapon_damage_reroll_threshold, weapon_strike_attack_mode, weapon_strike_attack_mode_at_target,
    weapon_throw_attack_mode, within_thrown_weapon_range, within_weapon_duel_range,
    within_weapon_duel_range_at_target,
};

mod push;
mod topple;

pub(super) use push::append_push_mastery_after_hit;
pub(super) use topple::append_topple_mastery_after_hit;

pub(super) fn append_offhand_weapon_attack(
    state: &GameState,
    catalog: &RulesetCatalog,
    attack_state: &GameState,
    remaining_hp: i32,
    events: &mut Vec<GameEvent>,
    rng: &mut ChaCha8Rng,
    foresight: Option<(usize, u8)>,
) -> Result<Option<GameState>, String> {
    let slot = crate::EquipmentSlot::OffhandWeapon;
    let context = weapon_strike_replay_context(state, catalog, slot, false, CombatTarget::Enemy)
        .ok_or_else(|| "the offhand weapon cannot attack".to_owned())?;
    let mode = weapon_strike_attack_mode(attack_state, context.profile, catalog);
    let (attack, attack_event) = foresight_combat::roll(
        rng,
        "Weapon strike attack",
        context.attack_modifier,
        mode,
        foresight,
    )
    .ok_or_else(|| "the offhand attack could not be rolled".to_owned())?;
    let hit = attack_hits(&attack, context.enemy_ac);
    let critical = attack
        .dice
        .iter()
        .any(|die| die.kept && die.sides == 20 && die.value == 20);
    events.push(GameEvent::CombatOffhandAttackStarted);
    events.push(attack_event);
    events.push(GameEvent::CombatAttackResolved {
        attacker: CombatActor::Player,
        target: Some(CombatTarget::Enemy),
        total: attack.total,
        target_ac: context.enemy_ac,
        hit,
    });
    if hit {
        let mut dice = context.profile.damage_dice.clone();
        if critical {
            dice.extend(context.profile.damage_dice.iter().copied());
        }
        let request = DiceRollRequest {
            label: "Weapon strike damage".to_owned(),
            dice,
            modifier: weapon_strike_damage_modifier_in_slot(
                state,
                catalog,
                offhand_damage_ability_modifier(state, catalog, context.ability_modifier),
                slot,
            ),
            mode: crate::RollMode::Normal,
            drop_lowest: 0,
            drop_highest: 0,
            d20_floor: None,
        };
        let damage = roll_dice(rng, &request)
            .ok_or_else(|| "the offhand damage could not be rolled".to_owned())?;
        let rolled_damage = i32::from(
            apply_weapon_damage_floor(&damage, weapon_damage_floor(state, catalog, slot, false))
                .max(0),
        );
        let defenses = typed_damage_adjustments(
            state,
            catalog,
            CombatTarget::Enemy,
            &context.profile.damage_type,
            context.profile.magical,
            false,
        );
        let amount = damage_after_typed_adjustments(
            rolled_damage,
            defenses.multiplier,
            false,
            defenses.resisted,
            defenses.immune,
        )
        .min(remaining_hp);
        let remaining_hp_after_damage = remaining_hp.saturating_sub(amount).max(0);
        events.push(GameEvent::DiceRolled {
            roll: Box::new(damage),
        });
        events.push(GameEvent::CombatDamageApplied {
            target: CombatTarget::Enemy,
            amount,
            remaining_hp: remaining_hp_after_damage,
            concentration_save: None,
            damage_adjustment: Some(Box::new(crate::CombatDamageAdjustment {
                damage_type: context.profile.damage_type.clone(),
                rolled_damage,
                resisted: defenses.resisted,
                vulnerable: defenses.vulnerable,
                immune: defenses.immune,
            })),
        });
        let push_projection = append_mastery_events_after_weapon_damage(
            state,
            attack_state,
            catalog,
            context.weapon_item_id,
            slot,
            context.ability_modifier,
            amount,
            remaining_hp_after_damage,
            events,
            rng,
        )?;
        return Ok(push_projection);
    }
    Ok(None)
}

#[expect(
    clippy::too_many_arguments,
    reason = "mastery effects share the attack, damage, and replay projection context"
)]
fn append_mastery_events_after_weapon_damage(
    state: &GameState,
    attack_state: &GameState,
    catalog: &RulesetCatalog,
    weapon_id: &crate::ContentId,
    slot: crate::EquipmentSlot,
    ability_modifier: i16,
    damage: i32,
    remaining_enemy_hp: i32,
    events: &mut Vec<GameEvent>,
    rng: &mut ChaCha8Rng,
) -> Result<Option<GameState>, String> {
    if remaining_enemy_hp <= 0 {
        return Ok(None);
    }
    let Some(character) = state.character.as_ref() else {
        return Ok(None);
    };
    if let Some(event) = crate::weapon_mastery::sap_application_event(
        character,
        catalog,
        weapon_id,
        slot,
        CombatTarget::Enemy,
    ) {
        events.push(event);
    }
    if let Some(event) = crate::weapon_mastery::slow_application_event(
        character,
        catalog,
        weapon_id,
        slot,
        damage,
        remaining_enemy_hp,
        CombatTarget::Enemy,
    ) {
        events.push(event);
    }
    if let Some(event) = crate::weapon_mastery::vex_application_event(
        character,
        catalog,
        weapon_id,
        slot,
        damage,
        remaining_enemy_hp,
        CombatTarget::Enemy,
    ) {
        events.push(event);
    }
    let _ = append_topple_mastery_after_hit(
        attack_state,
        catalog,
        weapon_id,
        slot,
        ability_modifier,
        CombatTarget::Enemy,
        events,
        rng,
    )?;
    Ok(append_push_mastery_after_hit(
        attack_state,
        catalog,
        weapon_id,
        slot,
        CombatTarget::Enemy,
        events,
    ))
}

pub(super) fn weapon_strike_replay_context<'rules>(
    state: &GameState,
    ruleset_catalog: &'rules RulesetCatalog,
    slot: crate::EquipmentSlot,
    thrown: bool,
    target: CombatTarget,
) -> Option<WeaponStrikeReplayContext<'rules>> {
    let combat = state.combat.as_ref()?;
    let item = equipped_weapon_item_in_slot(state, ruleset_catalog, slot)?;
    let profile = item.weapon_profile.as_ref()?;
    let character = state
        .player_character
        .as_ref()
        .filter(|character| character.hp > 0)?;
    if combat.outcome.is_some()
        || !target_hit_points(state, ruleset_catalog, target)
            .is_ok_and(|(hit_points, _)| hit_points > 0)
        || combat.pending_enemy_attack.is_some()
        || combat.pending_enemy_spell.is_some()
        || if thrown {
            !within_thrown_weapon_range(combat, profile)
        } else if target != CombatTarget::Enemy {
            !within_weapon_duel_range_at_target(combat, profile, target)
        } else {
            !within_weapon_duel_range(combat, profile)
        }
        || condition_prevents_actions(combat, CombatTarget::Player, ruleset_catalog)
    {
        return None;
    }
    let derived = derive_current_character(state, ruleset_catalog).ok()?;
    let ability_modifier = configured_ability_modifier(derived.as_ref(), profile.attack_ability)
        .ok()?
        .unwrap_or_else(|| {
            i16::from(ability_modifier(
                character.abilities.get(profile.attack_ability),
            ))
        });
    let level = state.character.as_ref().map_or(
        character.level,
        crate::character_model::CharacterAggregate::total_level,
    );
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
        slot,
    ));
    let attack_modifier = apply_exhaustion_d20_penalty(
        attack_modifier,
        exhaustion_effects_for_target(state, ruleset_catalog, CombatTarget::Player),
    )
    .ok()?;
    let attack_mode = if thrown {
        weapon_throw_attack_mode(state, profile, ruleset_catalog)
    } else {
        weapon_strike_attack_mode_at_target(state, profile, ruleset_catalog, target)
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
    }?;
    let target_ac = duel_armor_class(target_base_ac, combat, ruleset_catalog, target).ok()?;
    Some(WeaponStrikeReplayContext {
        profile,
        weapon_item_id: &item.id,
        ability_modifier,
        attack_modifier,
        attack_mode,
        enemy_ac: target_ac,
    })
}

#[expect(
    clippy::too_many_lines,
    reason = "weapon damage replay validates the recorded attack and damage sequence"
)]
pub(super) fn weapon_strike_damage_is_valid(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    events: &[GameEvent],
    damage_event_index: usize,
    adjustment: &crate::CombatDamageAdjustment,
    target: CombatTarget,
) -> bool {
    let Some(mode) = weapon_strike_damage_replay_mode(state, ruleset_catalog, events) else {
        return false;
    };
    let offhand = events[..damage_event_index].contains(&GameEvent::CombatOffhandAttackStarted);
    let slot = events[..damage_event_index]
        .iter()
        .rev()
        .find_map(|event| match event {
            GameEvent::CombatCleaveAttackStarted { slot, .. } => Some(*slot),
            _ => None,
        })
        .unwrap_or(if offhand {
            crate::EquipmentSlot::OffhandWeapon
        } else {
            crate::EquipmentSlot::Weapon
        });
    let thrown = matches!(
        events.first(),
        Some(GameEvent::CombatActionDeclared {
            action: CombatAction::WeaponThrow
        })
    );
    let Some(context) = weapon_strike_replay_context(state, ruleset_catalog, slot, thrown, target)
    else {
        return false;
    };
    if adjustment.damage_type != context.profile.damage_type {
        return false;
    }
    let Some(attack) = events
        .iter()
        .take(damage_event_index)
        .enumerate()
        .rev()
        .find_map(|(index, event)| {
            let roll = foresight_combat::attack_roll(event)?;
            (roll.request.label == "Weapon strike attack")
                .then_some(WeaponStrikeAttackRoll { index, roll })
        })
    else {
        return false;
    };
    let damage_roll = weapon_strike_damage_roll(events, attack.index, damage_event_index);
    if !attack_hits(attack.roll, context.enemy_ac) {
        return graze_miss_damage_is_valid(
            state,
            ruleset_catalog,
            events,
            damage_event_index,
            adjustment,
            &attack,
            &context,
        );
    }
    let Some((damage_index, damage_roll)) = damage_roll else {
        return false;
    };
    let damage_die_offset = weapon_damage_die_offset(events, damage_index);
    if mode
        .selected_rerolls
        .is_some_and(|mask| !selected_damage_mask_is_in_bounds(events, &mask))
    {
        return false;
    }
    if attack.index >= damage_index
        || !weapon_strike_attack_roll_is_valid(
            state,
            events,
            attack.index,
            damage_index,
            damage_event_index,
            attack.roll,
            &context,
        )
    {
        return false;
    }
    let damage_request = weapon_strike_damage_request(
        state,
        ruleset_catalog,
        &context,
        attack.roll,
        matches!(
            events.first(),
            Some(GameEvent::CombatActionDeclared {
                action: CombatAction::CleaveExtraAttack
            })
        ),
        slot,
        mode.two_handed_grip,
    );
    if !replayed_dice_roll_matches(
        state,
        events,
        damage_index,
        damage_event_index,
        &damage_request,
    ) {
        return false;
    }
    replayed_weapon_damage_total(
        &WeaponDamageReplayContext {
            state,
            events,
            damage_index,
            damage_event_index,
            reroll_threshold: mode.reroll_threshold,
            minimum: weapon_damage_floor(state, ruleset_catalog, slot, mode.two_handed_grip),
            selected_rerolls: mode.selected_rerolls.as_ref(),
            damage_die_offset,
        },
        damage_roll,
    )
    .is_some_and(|total| adjustment.rolled_damage == i32::from(total.max(0)))
}

fn graze_miss_damage_is_valid(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    events: &[GameEvent],
    damage_event_index: usize,
    adjustment: &crate::CombatDamageAdjustment,
    attack: &WeaponStrikeAttackRoll<'_>,
    context: &WeaponStrikeReplayContext<'_>,
) -> bool {
    let mastered_graze = context.profile.mastery == Some(crate::WeaponMasteryProperty::Graze)
        && state.character.as_ref().is_some_and(|character| {
            crate::weapon_mastery::character_mastered_weapon(
                character,
                ruleset_catalog,
                context.weapon_item_id,
            )
        });
    let has_weapon_damage_roll =
        weapon_strike_damage_roll(events, attack.index, damage_event_index).is_some();
    mastered_graze
        && !has_weapon_damage_roll
        && weapon_strike_attack_roll_is_valid(
            state,
            events,
            attack.index,
            damage_event_index,
            damage_event_index,
            attack.roll,
            context,
        )
        && adjustment.rolled_damage == i32::from(context.ability_modifier.max(0))
}

struct WeaponStrikeAttackRoll<'events> {
    index: usize,
    roll: &'events crate::DiceRoll,
}

fn weapon_strike_damage_roll(
    events: &[GameEvent],
    attack_index: usize,
    damage_event_index: usize,
) -> Option<(usize, &crate::DiceRoll)> {
    events[attack_index + 1..damage_event_index]
        .iter()
        .enumerate()
        .find_map(|(offset, event)| match event {
            GameEvent::DiceRolled { roll } if roll.request.label == "Weapon strike damage" => {
                Some((attack_index + 1 + offset, roll.as_ref()))
            }
            _ => None,
        })
}

struct WeaponStrikeDamageReplayMode {
    reroll_threshold: Option<u8>,
    two_handed_grip: bool,
    selected_rerolls: Option<[u64; 4]>,
}

fn weapon_strike_damage_replay_mode(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    events: &[GameEvent],
) -> Option<WeaponStrikeDamageReplayMode> {
    match events.first()? {
        GameEvent::CombatActionDeclared {
            action:
                CombatAction::WeaponStrike
                | CombatAction::WeaponStrikeWithOffhand
                | CombatAction::CleaveExtraAttack
                | CombatAction::WeaponThrow,
        } => Some(WeaponStrikeDamageReplayMode {
            reroll_threshold: None,
            two_handed_grip: false,
            selected_rerolls: None,
        }),
        GameEvent::CombatActionDeclared {
            action: CombatAction::WeaponStrikeRerollLowDamage,
        } => Some(WeaponStrikeDamageReplayMode {
            reroll_threshold: Some(weapon_damage_reroll_threshold(state, ruleset_catalog)?),
            two_handed_grip: false,
            selected_rerolls: None,
        }),
        GameEvent::CombatActionDeclared {
            action: CombatAction::WeaponStrikeRerollSelectedLowDamage { die_mask },
        } => Some(WeaponStrikeDamageReplayMode {
            reroll_threshold: Some(weapon_damage_reroll_threshold(state, ruleset_catalog)?),
            two_handed_grip: false,
            selected_rerolls: Some(*die_mask),
        }),
        GameEvent::CombatActionDeclared {
            action: CombatAction::WeaponStrikeVersatileTwoHanded,
        } => {
            if versatile_two_handed_attack_allowed(state, ruleset_catalog) {
                Some(WeaponStrikeDamageReplayMode {
                    reroll_threshold: None,
                    two_handed_grip: true,
                    selected_rerolls: None,
                })
            } else {
                None
            }
        }
        _ => None,
    }
}

fn weapon_damage_die_offset(events: &[GameEvent], damage_index: usize) -> usize {
    events[..damage_index]
        .iter()
        .filter_map(|event| match event {
            GameEvent::DiceRolled { roll } if roll.request.label == "Weapon strike damage" => {
                Some(roll.dice.len())
            }
            _ => None,
        })
        .sum()
}

fn selected_damage_mask_is_in_bounds(events: &[GameEvent], mask: &[u64; 4]) -> bool {
    let total_damage_dice = events
        .iter()
        .filter_map(|event| match event {
            GameEvent::DiceRolled { roll } if roll.request.label == "Weapon strike damage" => {
                Some(roll.dice.len())
            }
            _ => None,
        })
        .sum::<usize>();
    !(total_damage_dice..256).any(|index| selected_damage_die(mask, index))
}

pub(super) fn weapon_strike_damage_request(
    state: &GameState,
    catalog: &RulesetCatalog,
    context: &WeaponStrikeReplayContext<'_>,
    attack: &crate::DiceRoll,
    cleave_extra_attack: bool,
    slot: crate::EquipmentSlot,
    two_handed_grip: bool,
) -> DiceRollRequest {
    let base_damage_dice = context.profile.damage_dice_for_grip(two_handed_grip);
    let mut dice = base_damage_dice.to_vec();
    if attack
        .dice
        .iter()
        .any(|die| die.kept && die.sides == 20 && die.value == 20)
    {
        dice.extend(base_damage_dice.iter().copied());
    }
    let ability = if cleave_extra_attack {
        context.ability_modifier.min(0)
    } else if slot == crate::EquipmentSlot::OffhandWeapon {
        offhand_damage_ability_modifier(state, catalog, context.ability_modifier)
    } else {
        context.ability_modifier
    };
    DiceRollRequest {
        label: "Weapon strike damage".to_owned(),
        dice,
        modifier: weapon_strike_damage_modifier_in_slot(state, catalog, ability, slot),
        mode: crate::RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    }
}

#[cfg(test)]
pub(super) fn weapon_strike_damage_modifier(
    state: &GameState,
    catalog: &RulesetCatalog,
    ability_modifier: i16,
) -> i16 {
    weapon_strike_damage_modifier_in_slot(
        state,
        catalog,
        ability_modifier,
        crate::EquipmentSlot::Weapon,
    )
}

pub(super) fn weapon_strike_damage_modifier_in_slot(
    state: &GameState,
    catalog: &RulesetCatalog,
    ability_modifier: i16,
    slot: crate::EquipmentSlot,
) -> i16 {
    let Some(item) = state
        .equipment
        .equipped_in(slot)
        .and_then(|id| state.inventory.unique_items().get(&id))
        .and_then(|instance| {
            catalog
                .items
                .iter()
                .find(|item| item.id == instance.definition_id)
        })
    else {
        return ability_modifier;
    };
    active_character_features(state, catalog)
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            crate::AtomicEffect::WeaponDamageBonusWhileEquipped { item_tag, bonus }
                if item.tags.contains(item_tag) =>
            {
                Some(i16::from(*bonus))
            }
            crate::AtomicEffect::WeaponDamageBonusWhileSoleWeaponEquipped { item_tag, bonus }
                if item.tags.contains(item_tag)
                    && state
                        .equipment
                        .equipped_in(crate::EquipmentSlot::OffhandWeapon)
                        .is_none() =>
            {
                Some(i16::from(*bonus))
            }
            _ => None,
        })
        .fold(ability_modifier, i16::saturating_add)
}

pub(super) fn equipped_weapon_attack_bonus_in_slot(
    state: &GameState,
    catalog: &RulesetCatalog,
    slot: crate::EquipmentSlot,
) -> i16 {
    let Some(item) = state
        .equipment
        .equipped_in(slot)
        .and_then(|id| state.inventory.unique_items().get(&id))
        .and_then(|instance| {
            catalog
                .items
                .iter()
                .find(|item| item.id == instance.definition_id)
        })
    else {
        return 0;
    };
    active_character_features(state, catalog)
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            crate::AtomicEffect::WeaponAttackBonusWhileEquipped { item_tag, bonus }
                if item.tags.contains(item_tag) =>
            {
                Some(i16::from(*bonus))
            }
            _ => None,
        })
        .fold(0, i16::saturating_add)
}

pub(super) fn offhand_damage_ability_modifier(
    state: &GameState,
    catalog: &RulesetCatalog,
    modifier: i16,
) -> i16 {
    let adds_modifier = active_character_features(state, catalog)
        .flat_map(|feature| &feature.effects)
        .any(|effect| matches!(effect, crate::AtomicEffect::OffhandWeaponAbilityModifier));
    if adds_modifier {
        modifier
    } else {
        modifier.min(0)
    }
}

pub(super) fn weapon_strike_attack_roll_is_valid(
    state: &GameState,
    events: &[GameEvent],
    attack_index: usize,
    damage_index: usize,
    damage_event_index: usize,
    attack_roll: &crate::DiceRoll,
    context: &WeaponStrikeReplayContext<'_>,
) -> bool {
    let attack_request = DiceRollRequest {
        label: "Weapon strike attack".to_owned(),
        dice: vec![DiceGroup {
            count: 1,
            sides: 20,
        }],
        modifier: context.attack_modifier,
        mode: context.attack_mode,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    replayed_dice_roll_matches(
        state,
        events,
        attack_index,
        damage_event_index,
        &attack_request,
    ) || !attack_hits(attack_roll, context.enemy_ac)
        || events[attack_index..damage_index]
            .iter()
            .rev()
            .find_map(|event| match event {
                GameEvent::CombatAttackResolved {
                    attacker: CombatActor::Player,
                    total,
                    target_ac,
                    hit,
                    ..
                } => Some((*total, *target_ac, *hit)),
                _ => None,
            })
            .is_none_or(|resolution| resolution != (attack_roll.total, context.enemy_ac, true))
}

pub(super) fn replayed_dice_roll_matches(
    state: &GameState,
    events: &[GameEvent],
    roll_index: usize,
    before_event_index: usize,
    expected_request: &DiceRollRequest,
) -> bool {
    if let Some(GameEvent::ForesightCombatRollUsed { roll, .. }) = events.get(roll_index) {
        return roll_index < before_event_index
            && foresight_combat::matches_roll(roll, expected_request);
    }
    let Some(GameEvent::DiceRolled { roll }) = events.get(roll_index) else {
        return false;
    };
    if roll.request != *expected_request || roll_index >= before_event_index {
        return false;
    }
    let consumed_before_event = events[..before_event_index]
        .iter()
        .filter_map(|event| match event {
            GameEvent::DiceRolled { roll } => u64::try_from(roll.dice.len()).ok(),
            _ => None,
        })
        .sum::<u64>();
    let consumed_before_roll = events[..roll_index]
        .iter()
        .filter_map(|event| match event {
            GameEvent::DiceRolled { roll } => u64::try_from(roll.dice.len()).ok(),
            _ => None,
        })
        .sum::<u64>();
    let Some(initial_counter) = state.rng_counter.checked_sub(consumed_before_event) else {
        return false;
    };
    let Some(counter_before_roll) = initial_counter.checked_add(consumed_before_roll) else {
        return false;
    };
    let mut before_roll = state.clone();
    before_roll.rng_counter = counter_before_roll;
    roll_dice(&mut rng_from_state(&before_roll), expected_request).as_ref() == Some(roll.as_ref())
}

pub(super) fn replayed_unarmed_strike_damage(
    state: &GameState,
    ruleset: &RulesetCatalog,
    events: &[GameEvent],
    damage_index: usize,
    strength_modifier: i16,
) -> Option<i32> {
    let Some(sides) = unarmed_strike_damage_die(state, ruleset) else {
        return Some(unarmed_strike_fixed_damage(
            state,
            ruleset,
            strength_modifier,
        ));
    };
    let (attack_index, attack) = events
        .get(..damage_index)?
        .iter()
        .enumerate()
        .rev()
        .find_map(|(index, event)| {
            let roll = foresight_combat::attack_roll(event)?;
            (roll.request.label == "Unarmed strike attack").then_some((index, roll))
        })?;
    let (roll_index, damage) = events[attack_index + 1..damage_index]
        .iter()
        .enumerate()
        .find_map(|(index, event)| match event {
            GameEvent::DiceRolled { roll } if roll.request.label == "Unarmed strike damage" => {
                Some((attack_index + 1 + index, roll))
            }
            _ => None,
        })?;
    let request = unarmed_strike_damage_request(sides, strength_modifier, attack);
    replayed_dice_roll_matches(state, events, roll_index, damage_index, &request).then(|| {
        i32::from(damage.total.max(0))
            .saturating_add(i32::from(unarmed_strike_damage_bonus(state, ruleset)))
    })
}

pub(super) fn unarmed_strike_fixed_damage(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    strength_modifier: i16,
) -> i32 {
    i32::from(strength_modifier.saturating_add(1).max(0)).saturating_add(i32::from(
        unarmed_strike_damage_bonus(state, ruleset_catalog),
    ))
}

pub(super) fn unarmed_strike_damage_die(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
) -> Option<u8> {
    active_character_features(state, ruleset_catalog)
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            crate::AtomicEffect::UnarmedStrikeDamageDie(sides) => Some(*sides),
            _ => None,
        })
        .filter(|sides| (2..=20).contains(sides))
        .max()
}
