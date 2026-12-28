//! Resolve Topple saves after a mastered weapon hits.

use super::super::{
    ChaCha8Rng, CombatTarget, ContentId, GameEvent, GameState, RulesetCatalog,
    combat_save_roll_mode, consume_saving_throw_penalty, is_prone, pending_saving_throw_penalty,
    proficiency_bonus, prone_condition_definition, roll_attack_with_mode,
    roll_saving_throw_penalty, target_saving_throw_state,
};

/// Records Topple's save and projects its result for later attacks in the action.
#[expect(
    clippy::too_many_arguments,
    reason = "Topple records the target together with the strike, event buffer, and deterministic RNG"
)]
pub(in crate::engine) fn append_topple_mastery_after_hit(
    state: &GameState,
    catalog: &RulesetCatalog,
    weapon_id: &ContentId,
    slot: crate::EquipmentSlot,
    attack_ability_modifier: i16,
    target: CombatTarget,
    events: &mut Vec<GameEvent>,
    rng: &mut ChaCha8Rng,
) -> Result<Option<GameState>, String> {
    let Some(character) = state.character.as_ref() else {
        return Ok(None);
    };
    let Some(weapon) = catalog.items.iter().find(|item| item.id == *weapon_id) else {
        return Ok(None);
    };
    if weapon
        .weapon_profile
        .as_ref()
        .is_none_or(|profile| profile.mastery != Some(crate::WeaponMasteryProperty::Topple))
        || !crate::weapon_mastery::character_mastered_weapon(character, catalog, weapon_id)
    {
        return Ok(None);
    }
    let condition = prone_condition_definition(catalog)
        .ok_or_else(|| "the ruleset has no typed Prone condition for Topple".to_owned())?;
    let constitution = ContentId::new("core.ability.constitution")
        .map_err(|_| "the Constitution ability ID is invalid".to_owned())?;
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "Topple requires an active duel".to_owned())?;
    let (base_modifier, auto_failed) =
        target_saving_throw_state(state, catalog, target, &constitution)?;
    let pending_penalty = pending_saving_throw_penalty(&combat.conditions, catalog, target);
    let penalty_roll = pending_penalty
        .as_ref()
        .map(|(penalty_condition, sides)| {
            let title = catalog
                .conditions
                .iter()
                .find(|definition| definition.id == *penalty_condition)
                .map_or(penalty_condition.as_str(), |definition| {
                    definition.title.as_str()
                });
            roll_saving_throw_penalty(rng, &format!("{title}: saving throw penalty"), *sides)
        })
        .transpose()?;
    let penalty_total = penalty_roll.as_ref().map_or(0, |roll| roll.total);
    let modifier = base_modifier
        .checked_sub(penalty_total)
        .ok_or_else(|| "Topple save penalty exceeds the supported modifier".to_owned())?;
    let save_label = "Weapon Topple: Constitution save";
    let roll = roll_attack_with_mode(
        rng,
        save_label,
        modifier,
        combat_save_roll_mode(state, &combat.conditions, catalog, target, &constitution),
    )
    .ok_or_else(|| "the Topple Constitution save could not be rolled".to_owned())?;
    let dc = attack_ability_modifier
        .checked_add(i16::from(proficiency_bonus(character.total_level())))
        .and_then(|modifier| 8_i16.checked_add(modifier))
        .and_then(|dc| u8::try_from(dc).ok())
        .filter(|dc| (1..=30).contains(dc))
        .ok_or_else(|| "the Topple save DC is outside the supported range".to_owned())?;
    let success = !auto_failed && roll.total >= i16::from(dc);
    let event = crate::weapon_mastery::topple_application_event(
        character,
        catalog,
        weapon_id,
        slot,
        target,
        roll.clone(),
        dc,
        success,
        pending_penalty
            .as_ref()
            .map(|(condition, _)| condition.clone()),
        penalty_roll.clone(),
    )
    .ok_or_else(|| "the ruleset has no replayable Topple condition".to_owned())?;
    events.push(event);
    if let Some(penalty_roll) = penalty_roll {
        events.push(GameEvent::DiceRolled {
            roll: Box::new(penalty_roll),
        });
    }
    events.push(GameEvent::DiceRolled {
        roll: Box::new(roll),
    });

    let mut projected = state.clone();
    if let Some((penalty_condition, _)) = pending_penalty {
        consume_saving_throw_penalty(&mut projected, target, &penalty_condition);
    }
    if !success && !is_prone(&combat.conditions, catalog, target) {
        let Some(projected_combat) = projected.combat.as_mut() else {
            return Err("Topple lost its active duel while projecting Prone".to_owned());
        };
        projected_combat.conditions =
            prone_condition_snapshot_at_target(&projected_combat.conditions, condition, target);
    }
    Ok(Some(projected))
}

fn prone_condition_snapshot_at_target(
    previous: &[crate::CombatCondition],
    definition: &crate::ConditionDefinition,
    target: CombatTarget,
) -> Vec<crate::CombatCondition> {
    let mut current = previous.to_vec();
    current.retain(|active| active.target != target || active.condition != definition.id);
    current.push(crate::CombatCondition {
        appearance_description: None,
        target,
        condition: definition.id.clone(),
        source_spell: None,
        source_spell_level: None,
        concentration_slot_level: None,
        rounds_remaining: u16::MAX,
        ends_on_save: None,
        save_timing: crate::ConditionSaveTiming::default(),
        save_dc: None,
        pending_damage: None,
        sustained_cast: None,
    });
    current
}
