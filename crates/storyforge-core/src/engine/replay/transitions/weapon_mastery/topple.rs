//! Replay validation for a Topple Constitution save.

use super::super::super::super::{
    CombatAction, CombatActor, CombatCondition, CombatTarget, ContentId, DiceRoll, GameEvent,
    GameState, RulesetCatalog, combat_save_roll_mode, consume_saving_throw_penalty,
    pending_saving_throw_penalty, proficiency_bonus, prone_condition_definition, rng_from_state,
    roll_attack_with_mode, roll_saving_throw_penalty, target_saving_throw_state,
    weapon_strike_replay_context,
};
use super::super::{ReplayContext, ReplayStep};
use crate::EquipmentSlot;

struct ToppleEventContract<'event> {
    slot: EquipmentSlot,
    weapon_id: &'event ContentId,
    roll: &'event DiceRoll,
    dc: u8,
    success: bool,
    condition: Option<&'event CombatCondition>,
    penalty_condition: Option<&'event ContentId>,
    penalty_roll: Option<&'event DiceRoll>,
}

pub(super) fn apply(
    context: &mut ReplayContext<'_>,
    event_index: usize,
    event: &GameEvent,
) -> ReplayStep {
    let GameEvent::CombatWeaponMasteryToppleResolved {
        slot,
        weapon,
        roll,
        dc,
        success,
        condition,
        penalty_condition,
        penalty_roll,
    } = event
    else {
        unreachable!("Topple replay received a different event")
    };
    let contract = ToppleEventContract {
        slot: *slot,
        weapon_id: weapon,
        roll,
        dc: *dc,
        success: *success,
        condition: condition.as_ref(),
        penalty_condition: penalty_condition.as_ref(),
        penalty_roll: penalty_roll.as_deref(),
    };
    if !topple_event_is_valid(
        context.state,
        context.events,
        event_index,
        context.ruleset_catalog,
        &contract,
    ) {
        return ReplayStep::SkipCleanup;
    }

    if let Some(penalty_condition) = contract.penalty_condition {
        consume_saving_throw_penalty(context.state, CombatTarget::Enemy, penalty_condition);
    }
    if let Some(condition) = contract.condition
        && let Some(combat) = context.state.combat.as_mut()
    {
        combat.conditions.retain(|active| {
            active.target != CombatTarget::Enemy || active.condition != condition.condition
        });
        combat.conditions.push(condition.clone());
    }
    ReplayStep::Applied
}

fn topple_event_is_valid(
    state: &GameState,
    events: &[GameEvent],
    event_index: usize,
    catalog: &RulesetCatalog,
    contract: &ToppleEventContract<'_>,
) -> bool {
    attack_context_is_valid(state, events, event_index, catalog, contract)
        && save_result_is_valid(state, events, event_index, catalog, contract)
}

fn attack_context_is_valid(
    state: &GameState,
    events: &[GameEvent],
    event_index: usize,
    catalog: &RulesetCatalog,
    contract: &ToppleEventContract<'_>,
) -> bool {
    let weapon_action = matches!(
        events.first(),
        Some(GameEvent::CombatActionDeclared {
            action: CombatAction::WeaponStrike
                | CombatAction::WeaponStrikeRerollLowDamage
                | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. }
                | CombatAction::WeaponStrikeVersatileTwoHanded
                | CombatAction::WeaponStrikeWithOffhand
                | CombatAction::WeaponThrow,
        })
    );
    let Some(attack_index) = events[..event_index]
        .iter()
        .rposition(|event| matches!(event, GameEvent::CombatAttackResolved { .. }))
    else {
        return false;
    };
    let player_hit = matches!(
        events.get(attack_index),
        Some(GameEvent::CombatAttackResolved {
            attacker: CombatActor::Player,
            hit: true,
            ..
        })
    );
    let previous_attack_index = events[..attack_index]
        .iter()
        .rposition(|event| matches!(event, GameEvent::CombatAttackResolved { .. }));
    let offhand_started_after_previous_attack = events[..attack_index]
        .iter()
        .rposition(|event| matches!(event, GameEvent::CombatOffhandAttackStarted))
        .is_some_and(|offhand_index| {
            previous_attack_index.is_none_or(|previous_index| offhand_index > previous_index)
        });
    let expected_slot = if offhand_started_after_previous_attack {
        EquipmentSlot::OffhandWeapon
    } else {
        EquipmentSlot::Weapon
    };
    let no_duplicate_topple = !events[attack_index + 1..event_index]
        .iter()
        .any(|event| matches!(event, GameEvent::CombatWeaponMasteryToppleResolved { .. }));
    let selected_weapon = state.character.as_ref().is_some_and(|character| {
        crate::weapon_mastery::character_mastered_weapon(character, catalog, contract.weapon_id)
    });
    let thrown = matches!(
        events.first(),
        Some(GameEvent::CombatActionDeclared {
            action: CombatAction::WeaponThrow
        })
    );
    let Some(weapon_context) =
        weapon_strike_replay_context(state, catalog, contract.slot, thrown, CombatTarget::Enemy)
    else {
        return false;
    };
    let weapon_matches = weapon_context.weapon_item_id == contract.weapon_id
        && weapon_context.profile.mastery == Some(crate::WeaponMasteryProperty::Topple);
    let active_combat = state
        .combat
        .as_ref()
        .is_some_and(|combat| combat.outcome.is_none() && combat.enemy_hp > 0);

    weapon_action
        && player_hit
        && expected_slot == contract.slot
        && no_duplicate_topple
        && selected_weapon
        && weapon_matches
        && active_combat
}

fn save_result_is_valid(
    state: &GameState,
    events: &[GameEvent],
    event_index: usize,
    catalog: &RulesetCatalog,
    contract: &ToppleEventContract<'_>,
) -> bool {
    let Some(character) = state.character.as_ref() else {
        return false;
    };
    let thrown = matches!(
        events.first(),
        Some(GameEvent::CombatActionDeclared {
            action: CombatAction::WeaponThrow
        })
    );
    let Some(weapon_context) =
        weapon_strike_replay_context(state, catalog, contract.slot, thrown, CombatTarget::Enemy)
    else {
        return false;
    };
    let expected_dc = weapon_context
        .ability_modifier
        .checked_add(i16::from(proficiency_bonus(character.total_level())))
        .and_then(|modifier| 8_i16.checked_add(modifier))
        .and_then(|dc| u8::try_from(dc).ok())
        .filter(|dc| (1..=30).contains(dc));
    let Ok(constitution) = ContentId::new("core.ability.constitution") else {
        return false;
    };
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    let Ok((base_modifier, auto_failed)) =
        target_saving_throw_state(state, catalog, CombatTarget::Enemy, &constitution)
    else {
        return false;
    };
    let pending_penalty =
        pending_saving_throw_penalty(&combat.conditions, catalog, CombatTarget::Enemy);
    let pending_id = pending_penalty
        .as_ref()
        .map(|(condition, _)| condition.clone());
    let expected_penalty_roll = pending_penalty.as_ref().map(|(condition, sides)| {
        let title = catalog
            .conditions
            .iter()
            .find(|definition| definition.id == *condition)
            .map_or(condition.as_str(), |definition| definition.title.as_str());
        (title, *sides)
    });
    let mut rng = rng_from_state(state);
    let expected_penalty_roll = expected_penalty_roll
        .map(|(title, sides)| {
            roll_saving_throw_penalty(&mut rng, &format!("{title}: saving throw penalty"), sides)
        })
        .transpose();
    let Ok(expected_penalty_roll) = expected_penalty_roll else {
        return false;
    };
    let penalty_total = expected_penalty_roll.as_ref().map_or(0, |roll| roll.total);
    let Some(modifier) = base_modifier.checked_sub(penalty_total) else {
        return false;
    };
    let Some(expected_roll) = roll_attack_with_mode(
        &mut rng,
        "Weapon Topple: Constitution save",
        modifier,
        combat_save_roll_mode(
            state,
            &combat.conditions,
            catalog,
            CombatTarget::Enemy,
            &constitution,
        ),
    ) else {
        return false;
    };
    let expected_success = !auto_failed && expected_roll.total >= i16::from(contract.dc);
    let expected_condition = expected_prone_condition(catalog, expected_success);
    let (penalty_log_matches, save_log_matches) = expected_roll_logs_match(
        events,
        event_index,
        expected_penalty_roll.as_ref(),
        &expected_roll,
    );

    expected_dc == Some(contract.dc)
        && expected_roll == *contract.roll
        && expected_success == contract.success
        && expected_condition.as_ref() == contract.condition
        && pending_id.as_ref() == contract.penalty_condition
        && expected_penalty_roll.as_ref() == contract.penalty_roll
        && penalty_log_matches
        && save_log_matches
}

fn expected_prone_condition(
    catalog: &RulesetCatalog,
    save_succeeded: bool,
) -> Option<CombatCondition> {
    if save_succeeded {
        return None;
    }
    Some(CombatCondition {
        appearance_description: None,
        target: CombatTarget::Enemy,
        condition: prone_condition_definition(catalog)?.id.clone(),
        source_spell: None,
        source_spell_level: None,
        concentration_slot_level: None,
        rounds_remaining: u16::MAX,
        ends_on_save: None,
        save_timing: crate::ConditionSaveTiming::default(),
        save_dc: None,
        pending_damage: None,
        sustained_cast: None,
    })
}

fn expected_roll_logs_match(
    events: &[GameEvent],
    event_index: usize,
    expected_penalty_roll: Option<&DiceRoll>,
    expected_save_roll: &DiceRoll,
) -> (bool, bool) {
    let mut next_log_index = event_index + 1;
    let penalty_log_matches = if let Some(expected) = expected_penalty_roll {
        let matches = matches!(
            events.get(next_log_index),
            Some(GameEvent::DiceRolled { roll: actual }) if actual.as_ref() == expected
        );
        next_log_index += 1;
        matches
    } else {
        true
    };
    let save_log_matches = matches!(
        events.get(next_log_index),
        Some(GameEvent::DiceRolled { roll: actual }) if actual.as_ref() == expected_save_roll
    );
    (penalty_log_matches, save_log_matches)
}
