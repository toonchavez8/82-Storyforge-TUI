//! Resolve and validate equipped weapon attacks.

use super::{
    ChaCha8Rng, CombatAction, CombatActor, CombatTarget, DiceGroup, DiceRollRequest, GameEvent,
    GameState, ProficiencyDomain, RulesetCatalog, WeaponStrikeReplayContext, ability_modifier,
    active_character_features, apply_exhaustion_d20_penalty, apply_weapon_damage_floor,
    attack_hits, condition_prevents_actions, configured_ability_modifier,
    damage_after_typed_adjustments, derive_current_character, duel_armor_class,
    equipped_weapon_profile_in_slot, exhaustion_effects_for_target, foresight_combat,
    proficiency_bonus, rng_from_state, roll_dice, typed_damage_adjustments,
    unarmed_strike_damage_bonus, unarmed_strike_damage_request,
    versatile_two_handed_attack_allowed, weapon_damage_face, weapon_damage_floor,
    weapon_strike_attack_mode, within_weapon_duel_range,
};

pub(super) fn append_offhand_weapon_attack(
    state: &GameState,
    catalog: &RulesetCatalog,
    attack_state: &GameState,
    remaining_hp: i32,
    events: &mut Vec<GameEvent>,
    rng: &mut ChaCha8Rng,
    foresight: Option<(usize, u8)>,
) -> Result<(), String> {
    let slot = crate::EquipmentSlot::OffhandWeapon;
    let context = weapon_strike_replay_context(state, catalog, slot)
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
        events.push(GameEvent::DiceRolled {
            roll: Box::new(damage),
        });
        events.push(GameEvent::CombatDamageApplied {
            target: CombatTarget::Enemy,
            amount,
            remaining_hp: remaining_hp.saturating_sub(amount).max(0),
            concentration_save: None,
            damage_adjustment: Some(Box::new(crate::CombatDamageAdjustment {
                damage_type: context.profile.damage_type.clone(),
                rolled_damage,
                resisted: defenses.resisted,
                vulnerable: defenses.vulnerable,
                immune: defenses.immune,
            })),
        });
    }
    Ok(())
}

pub(super) fn weapon_strike_replay_context<'rules>(
    state: &GameState,
    ruleset_catalog: &'rules RulesetCatalog,
    slot: crate::EquipmentSlot,
) -> Option<WeaponStrikeReplayContext<'rules>> {
    let combat = state.combat.as_ref()?;
    let profile = equipped_weapon_profile_in_slot(state, ruleset_catalog, slot)?;
    let character = state
        .player_character
        .as_ref()
        .filter(|character| character.hp > 0)?;
    if combat.outcome.is_some()
        || combat.enemy_hp <= 0
        || combat.pending_enemy_attack.is_some()
        || combat.pending_enemy_spell.is_some()
        || !within_weapon_duel_range(combat, profile)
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
    let attack_mode = weapon_strike_attack_mode(state, profile, ruleset_catalog);
    let enemy_ac = duel_armor_class(
        combat.setup.enemy_ac,
        combat,
        ruleset_catalog,
        CombatTarget::Enemy,
    )
    .ok()?;
    Some(WeaponStrikeReplayContext {
        profile,
        ability_modifier,
        attack_modifier,
        attack_mode,
        enemy_ac,
    })
}

pub(super) fn weapon_strike_damage_is_valid(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    events: &[GameEvent],
    damage_event_index: usize,
    adjustment: &crate::CombatDamageAdjustment,
) -> bool {
    let (reroll_threshold, two_handed_grip) = match events.first() {
        Some(GameEvent::CombatActionDeclared {
            action: CombatAction::WeaponStrike | CombatAction::WeaponStrikeWithOffhand,
        }) => (None, false),
        Some(GameEvent::CombatActionDeclared {
            action: CombatAction::WeaponStrikeRerollLowDamage,
        }) => {
            let Some(threshold) = weapon_damage_reroll_threshold(state, ruleset_catalog) else {
                return false;
            };
            (Some(threshold), false)
        }
        Some(GameEvent::CombatActionDeclared {
            action: CombatAction::WeaponStrikeVersatileTwoHanded,
        }) => {
            if !versatile_two_handed_attack_allowed(state, ruleset_catalog) {
                return false;
            }
            (None, true)
        }
        _ => return false,
    };
    let offhand = events[..damage_event_index].contains(&GameEvent::CombatOffhandAttackStarted);
    let slot = if offhand {
        crate::EquipmentSlot::OffhandWeapon
    } else {
        crate::EquipmentSlot::Weapon
    };
    let Some(context) = weapon_strike_replay_context(state, ruleset_catalog, slot) else {
        return false;
    };
    if adjustment.damage_type != context.profile.damage_type {
        return false;
    }
    let Some((attack_index, attack_roll)) = events
        .iter()
        .take(damage_event_index)
        .enumerate()
        .rev()
        .find_map(|(index, event)| {
            let roll = foresight_combat::attack_roll(event)?;
            (roll.request.label == "Weapon strike attack").then_some((index, roll))
        })
    else {
        return false;
    };
    let Some((damage_index, damage_roll)) = events
        .iter()
        .take(damage_event_index)
        .enumerate()
        .rev()
        .find_map(|(index, event)| match event {
            GameEvent::DiceRolled { roll } if roll.request.label == "Weapon strike damage" => {
                Some((index, roll.as_ref()))
            }
            _ => None,
        })
    else {
        return false;
    };
    if attack_index >= damage_index
        || !weapon_strike_attack_roll_is_valid(
            state,
            events,
            attack_index,
            damage_index,
            damage_event_index,
            attack_roll,
            &context,
        )
    {
        return false;
    }
    let damage_request = weapon_strike_damage_request(
        state,
        ruleset_catalog,
        &context,
        attack_roll,
        slot,
        two_handed_grip,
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
        state,
        events,
        damage_index,
        damage_event_index,
        damage_roll,
        reroll_threshold,
        weapon_damage_floor(state, ruleset_catalog, slot, two_handed_grip),
    )
    .is_some_and(|total| adjustment.rolled_damage == i32::from(total.max(0)))
}

pub(super) fn weapon_strike_damage_request(
    state: &GameState,
    catalog: &RulesetCatalog,
    context: &WeaponStrikeReplayContext<'_>,
    attack: &crate::DiceRoll,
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
    let ability = if slot == crate::EquipmentSlot::OffhandWeapon {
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

pub(super) fn replayed_weapon_damage_total(
    state: &GameState,
    events: &[GameEvent],
    damage_index: usize,
    damage_event_index: usize,
    damage_roll: &crate::DiceRoll,
    reroll_threshold: Option<u8>,
    minimum: Option<u8>,
) -> Option<i16> {
    let mut expected_total = apply_weapon_damage_floor(damage_roll, minimum);
    let mut event_index = damage_index + 1;
    for die in damage_roll
        .dice
        .iter()
        .filter(|die| die.kept && reroll_threshold.is_some_and(|threshold| die.value <= threshold))
    {
        let request = weapon_damage_reroll_request(die.sides);
        if event_index >= damage_event_index
            || !replayed_dice_roll_matches(state, events, event_index, damage_event_index, &request)
        {
            return None;
        }
        let Some(GameEvent::DiceRolled { roll }) = events.get(event_index) else {
            return None;
        };
        expected_total = expected_total
            .saturating_sub(weapon_damage_face(die.value, die.sides, minimum))
            .saturating_add(weapon_damage_face(roll.dice[0].value, die.sides, minimum));
        event_index += 1;
    }
    (event_index == damage_event_index).then_some(expected_total)
}

pub(super) fn weapon_damage_reroll_request(sides: u8) -> DiceRollRequest {
    DiceRollRequest {
        label: "Weapon damage reroll".to_owned(),
        dice: vec![DiceGroup { count: 1, sides }],
        modifier: 0,
        mode: crate::RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    }
}

pub(super) fn roll_weapon_damage(
    rng: &mut ChaCha8Rng,
    request: &DiceRollRequest,
    threshold: Option<u8>,
    minimum: Option<u8>,
) -> Option<(crate::DiceRoll, Vec<crate::DiceRoll>, i16)> {
    let damage = roll_dice(rng, request)?;
    let mut total = apply_weapon_damage_floor(&damage, minimum);
    let mut rerolls = Vec::new();
    for die in damage
        .dice
        .iter()
        .filter(|die| die.kept && threshold.is_some_and(|maximum| die.value <= maximum))
    {
        let reroll = roll_dice(rng, &weapon_damage_reroll_request(die.sides))?;
        total = total
            .saturating_sub(weapon_damage_face(die.value, die.sides, minimum))
            .saturating_add(weapon_damage_face(reroll.dice[0].value, die.sides, minimum));
        rerolls.push(reroll);
    }
    Some((damage, rerolls, total))
}

pub(super) fn weapon_damage_reroll_threshold(
    state: &GameState,
    catalog: &RulesetCatalog,
) -> Option<u8> {
    let item = state
        .equipment
        .equipped_in(crate::EquipmentSlot::Weapon)
        .and_then(|id| state.inventory.unique_items().get(&id))
        .and_then(|instance| {
            catalog
                .items
                .iter()
                .find(|item| item.id == instance.definition_id)
        })?;
    active_character_features(state, catalog)
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            crate::AtomicEffect::RerollLowWeaponDamageDiceWhileEquipped { item_tag, maximum }
                if item.tags.contains(item_tag) =>
            {
                Some(*maximum)
            }
            _ => None,
        })
        .max()
}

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

pub(super) fn equipped_weapon_attack_bonus(state: &GameState, catalog: &RulesetCatalog) -> i16 {
    equipped_weapon_attack_bonus_in_slot(state, catalog, crate::EquipmentSlot::Weapon)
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
