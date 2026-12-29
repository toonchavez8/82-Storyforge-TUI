//! Resolve the extra attack offered by a selected Cleave mastery.

use super::super::weapon_mastery_cleave::target_is_living;
use super::{
    AttackContext, CombatAction, CombatActor, CombatTarget, GameEvent, ProficiencyDomain,
    ability_modifier, append_enemy_turn, apply_exhaustion_d20_penalty, attack_hits,
    configured_ability_modifier, damage_after_typed_adjustments, duel_armor_class,
    equipped_weapon_attack_bonus_in_slot, equipped_weapon_item_in_slot, foresight_combat,
    proficiency_bonus, rejected_command, roll_weapon_damage, set_target_hit_points,
    typed_damage_adjustments, weapon_damage_floor, weapon_strike_attack_mode_at_target,
    weapon_strike_damage_modifier_in_slot,
};

/// Resolves one extra melee strike, retaining its saved weapon slot and target identity.
pub(super) fn resolve(context: AttackContext<'_>) -> Vec<GameEvent> {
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
    if let Err(reason) = validate_action(action, combat, ruleset_catalog) {
        return rejected_command(reason);
    }
    let (pending, profile) = match pending_cleave_weapon(state, combat, ruleset_catalog, target) {
        Ok(weapon) => weapon,
        Err(reason) => return rejected_command(reason),
    };
    let source_target = pending.source_target;
    let weapon = pending.weapon.clone();
    let slot = pending.slot;
    events.push(GameEvent::CombatCleaveAttackStarted {
        source_target,
        target,
        weapon,
        slot,
    });

    let (ability_modifier, attack_modifier) = match derive_attack_modifiers(
        state,
        ruleset_catalog,
        character,
        derived.as_ref(),
        profile,
        slot,
    ) {
        Ok(modifiers) => modifiers,
        Err(reason) => return rejected_command(reason),
    };
    let Some((attack, attack_event)) = roll_attack(
        state,
        ruleset_catalog,
        rng,
        foresight.take(),
        profile,
        attack_modifier,
        target,
    ) else {
        return rejected_command("the Cleave attack could not be rolled".to_owned());
    };
    let target_ac = match target_armor_class(combat, ruleset_catalog, target) {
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

    let (damage_events, remaining_target_hp) = match damage_after_attack(
        state,
        combat,
        ruleset_catalog,
        rng,
        profile,
        slot,
        ability_modifier,
        target,
        critical,
        hit,
    ) {
        Ok(damage) => damage,
        Err(reason) => return rejected_command(reason),
    };
    events.extend(damage_events);
    append_response(
        state,
        combat,
        ruleset_catalog,
        rng,
        target,
        hit,
        remaining_target_hp,
        player_hp,
        player_ac,
        events,
    )
}

fn validate_action(
    action: CombatAction,
    combat: &crate::CombatState,
    catalog: &crate::RulesetCatalog,
) -> Result<(), String> {
    if action != CombatAction::CleaveExtraAttack || combat.outcome.is_some() {
        return Err("there is no active Cleave attack".to_owned());
    }
    if super::condition_prevents_actions(combat, CombatTarget::Player, catalog) {
        return Err("the caster cannot act while incapacitated".to_owned());
    }
    Ok(())
}

#[expect(
    clippy::too_many_arguments,
    reason = "a hit's damage depends on the selected weapon and target context"
)]
fn damage_after_attack(
    state: &crate::GameState,
    combat: &crate::CombatState,
    catalog: &crate::RulesetCatalog,
    rng: &mut rand_chacha::ChaCha8Rng,
    profile: &crate::WeaponProfile,
    slot: crate::EquipmentSlot,
    ability_modifier: i16,
    target: CombatTarget,
    critical: bool,
    hit: bool,
) -> Result<(Vec<GameEvent>, i32), String> {
    let target_hp = target_hit_points(combat, target);
    if !hit {
        return Ok((Vec::new(), target_hp));
    }
    resolve_damage(
        state,
        catalog,
        rng,
        profile,
        slot,
        ability_modifier,
        target,
        critical,
        target_hp,
    )
    .ok_or_else(|| "the Cleave weapon damage could not be rolled".to_owned())
}

fn pending_cleave_weapon<'a>(
    state: &crate::GameState,
    combat: &crate::CombatState,
    catalog: &'a crate::RulesetCatalog,
    target: CombatTarget,
) -> Result<(crate::PendingCleaveAttack, &'a crate::WeaponProfile), String> {
    let pending = combat
        .pending_cleave_attack
        .clone()
        .ok_or_else(|| "there is no pending Cleave attack".to_owned())?;
    if combat.cleave_used_round == Some(combat.round) || !target_is_living(combat, target) {
        return Err("the pending Cleave attack is no longer available".to_owned());
    }
    let weapon_item = equipped_weapon_item_in_slot(state, catalog, pending.slot)
        .ok_or_else(|| "the mastered Cleave weapon is no longer equipped".to_owned())?;
    let profile = weapon_item
        .weapon_profile
        .as_ref()
        .ok_or_else(|| "the mastered Cleave weapon has no valid profile".to_owned())?;
    Ok((pending, profile))
}

fn derive_attack_ability_modifier(
    player: &crate::PlayerCharacter,
    derived: Option<&crate::DerivedCharacter>,
    profile: &crate::WeaponProfile,
) -> Result<i16, String> {
    Ok(
        match configured_ability_modifier(derived, profile.attack_ability)? {
            Some(modifier) => modifier,
            None => i16::from(ability_modifier(
                player.abilities.get(profile.attack_ability),
            )),
        },
    )
}

fn derive_attack_modifiers(
    state: &crate::GameState,
    catalog: &crate::RulesetCatalog,
    player: &crate::PlayerCharacter,
    derived: Option<&crate::DerivedCharacter>,
    profile: &crate::WeaponProfile,
    slot: crate::EquipmentSlot,
) -> Result<(i16, i16), String> {
    let ability_modifier = derive_attack_ability_modifier(player, derived, profile)?;
    let attack_modifier =
        derive_attack_modifier(state, catalog, player, profile, slot, ability_modifier)?;
    Ok((ability_modifier, attack_modifier))
}

fn derive_attack_modifier(
    state: &crate::GameState,
    catalog: &crate::RulesetCatalog,
    player: &crate::PlayerCharacter,
    profile: &crate::WeaponProfile,
    slot: crate::EquipmentSlot,
    ability_modifier: i16,
) -> Result<i16, String> {
    let level = state
        .character
        .as_ref()
        .map_or(player.level, crate::CharacterAggregate::total_level);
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
    .saturating_add(equipped_weapon_attack_bonus_in_slot(state, catalog, slot));
    apply_exhaustion_d20_penalty(
        attack_modifier,
        super::exhaustion_effects_for_target(state, catalog, CombatTarget::Player),
    )
}

fn roll_attack(
    state: &crate::GameState,
    catalog: &crate::RulesetCatalog,
    rng: &mut rand_chacha::ChaCha8Rng,
    foresight: Option<(usize, u8)>,
    profile: &crate::WeaponProfile,
    modifier: i16,
    target: CombatTarget,
) -> Option<(crate::DiceRoll, GameEvent)> {
    foresight_combat::roll(
        rng,
        "Weapon strike attack",
        modifier,
        weapon_strike_attack_mode_at_target(state, profile, catalog, target),
        foresight,
    )
}

fn target_armor_class(
    combat: &crate::CombatState,
    catalog: &crate::RulesetCatalog,
    target: CombatTarget,
) -> Result<u8, String> {
    let base_ac = match target {
        CombatTarget::Enemy => Some(combat.setup.enemy_ac),
        CombatTarget::AdditionalOpponent(id) => combat
            .setup
            .additional_opponents
            .iter()
            .find(|opponent| opponent.id == id)
            .map(|opponent| opponent.armor_class),
        CombatTarget::Player | CombatTarget::Ally(_) => None,
    }
    .ok_or_else(|| "the selected Cleave target is not an opponent".to_owned())?;
    duel_armor_class(base_ac, combat, catalog, target)
}

#[expect(
    clippy::too_many_arguments,
    reason = "damage projection needs the complete selected-weapon and target context"
)]
fn resolve_damage(
    state: &crate::GameState,
    catalog: &crate::RulesetCatalog,
    rng: &mut rand_chacha::ChaCha8Rng,
    profile: &crate::WeaponProfile,
    slot: crate::EquipmentSlot,
    ability_modifier: i16,
    target: CombatTarget,
    critical: bool,
    target_hp: i32,
) -> Option<(Vec<GameEvent>, i32)> {
    let mut damage_dice = profile.damage_dice.clone();
    if critical {
        damage_dice.extend(profile.damage_dice.iter().copied());
    }
    let damage_request = crate::DiceRollRequest {
        label: "Weapon strike damage".to_owned(),
        dice: damage_dice,
        // Cleave removes positive ability damage while retaining penalties.
        modifier: weapon_strike_damage_modifier_in_slot(
            state,
            catalog,
            ability_modifier.min(0),
            slot,
        ),
        mode: crate::RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    let (damage, _rerolls, damage_total) = roll_weapon_damage(
        rng,
        &damage_request,
        None,
        weapon_damage_floor(state, catalog, slot, false),
    )?;
    let defenses = typed_damage_adjustments(
        state,
        catalog,
        target,
        &profile.damage_type,
        profile.magical,
        false,
    );
    let rolled_damage = i32::from(damage_total.max(0));
    let adjusted_damage = damage_after_typed_adjustments(
        rolled_damage,
        defenses.multiplier,
        false,
        defenses.resisted,
        defenses.immune,
    );
    let amount = adjusted_damage.min(target_hp);
    let remaining_hp = target_hp.saturating_sub(amount).max(0);
    Some((
        vec![
            GameEvent::DiceRolled {
                roll: Box::new(damage),
            },
            GameEvent::CombatDamageApplied {
                target,
                amount,
                remaining_hp,
                concentration_save: None,
                damage_adjustment: Some(Box::new(crate::CombatDamageAdjustment {
                    damage_type: profile.damage_type.clone(),
                    rolled_damage,
                    resisted: defenses.resisted,
                    vulnerable: defenses.vulnerable,
                    immune: defenses.immune,
                })),
            },
        ],
        remaining_hp,
    ))
}

#[expect(
    clippy::too_many_arguments,
    reason = "response projection depends on the resulting target damage and pending choices"
)]
fn append_response(
    state: &crate::GameState,
    combat: &crate::CombatState,
    catalog: &crate::RulesetCatalog,
    rng: &mut rand_chacha::ChaCha8Rng,
    target: CombatTarget,
    hit: bool,
    remaining_target_hp: i32,
    player_hp: i32,
    player_ac: u8,
    mut events: Vec<GameEvent>,
) -> Vec<GameEvent> {
    let target_defeated = hit && remaining_target_hp == 0;
    if combat.pending_offhand_attack && (!target_defeated || target != CombatTarget::Enemy) {
        return events;
    }
    let mut response_state = state.clone();
    if hit
        && let Err(reason) = set_target_hit_points(&mut response_state, target, remaining_target_hp)
    {
        return rejected_command(reason);
    }
    let Some(response_combat) = response_state.combat.as_mut() else {
        return rejected_command("the duel ended before the Cleave response".to_owned());
    };
    response_combat.pending_cleave_attack = None;
    response_combat.cleave_used_round = Some(combat.round);
    if response_combat.pending_offhand_attack && target_defeated {
        events.push(GameEvent::CombatOffhandAttackDeclined);
        response_combat.pending_offhand_attack = false;
    }
    if response_combat.enemy_hp <= 0
        && response_combat
            .additional_opponents
            .iter()
            .all(|opponent| opponent.hit_points <= 0)
    {
        return events;
    }
    let Some(response_combat) = response_state.combat.as_ref() else {
        return rejected_command("the duel ended before the enemy response".to_owned());
    };
    append_enemy_turn(
        events,
        &response_state,
        response_combat,
        player_hp,
        i16::from(player_ac),
        catalog,
        rng,
    )
}

fn target_hit_points(combat: &crate::CombatState, target: CombatTarget) -> i32 {
    match target {
        CombatTarget::Enemy => combat.enemy_hp.max(0),
        CombatTarget::AdditionalOpponent(id) => combat
            .additional_opponents
            .iter()
            .find(|opponent| opponent.id == id)
            .map_or(0, |opponent| opponent.hit_points.max(0)),
        CombatTarget::Player | CombatTarget::Ally(_) => 0,
    }
}
