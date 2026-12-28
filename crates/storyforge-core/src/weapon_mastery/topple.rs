//! Build the save event for a selected Topple weapon.

use super::character_mastered_weapon;
use crate::{
    CharacterAggregate, CombatCondition, CombatTarget, ContentId, DiceRoll, EquipmentSlot,
    GameEvent, RollMode, RulesetCatalog, WeaponMasteryProperty,
};

/// Builds Topple's replayable Constitution-save event for a selected weapon.
#[expect(
    clippy::too_many_arguments,
    reason = "the event records the save result and any consumed one-use penalty"
)]
pub(crate) fn topple_application_event(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    weapon_id: &ContentId,
    slot: EquipmentSlot,
    target: CombatTarget,
    roll: DiceRoll,
    dc: u8,
    success: bool,
    penalty_condition: Option<ContentId>,
    penalty_roll: Option<DiceRoll>,
) -> Option<GameEvent> {
    let weapon = catalog.items.iter().find(|item| item.id == *weapon_id)?;
    if weapon
        .weapon_profile
        .as_ref()
        .is_none_or(|profile| profile.mastery != Some(WeaponMasteryProperty::Topple))
        || !character_mastered_weapon(character, catalog, weapon_id)
    {
        return None;
    }
    let condition = catalog.conditions.iter().find(|condition| {
        condition.tags.contains(&crate::ConditionTag::Prone)
            && condition.action_escape_ability.is_none()
            && condition.attack_rolls_by == Some(RollMode::Disadvantage)
    })?;

    let condition = (!success).then(|| CombatCondition {
        appearance_description: None,
        target,
        condition: condition.id.clone(),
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

    Some(GameEvent::CombatWeaponMasteryToppleResolved {
        slot,
        weapon: weapon_id.clone(),
        target: Some(target),
        roll: Box::new(roll),
        dc,
        success,
        condition,
        penalty_condition,
        penalty_roll: penalty_roll.map(Box::new),
    })
}
