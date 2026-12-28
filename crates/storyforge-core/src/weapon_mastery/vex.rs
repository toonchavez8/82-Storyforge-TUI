//! Build the next-attack Advantage event for a selected Vex weapon.

use super::character_mastered_weapon;
use crate::{
    CharacterAggregate, CombatCondition, CombatTarget, ConditionTag, ContentId, EquipmentSlot,
    GameEvent, RollMode, RulesetCatalog, WeaponMasteryProperty,
};

/// Builds Vex's replayable next-attack condition after positive damage.
///
/// Two rounds let the condition survive the opponent's response and the
/// transition into the player's next turn. The attack tag removes it as soon
/// as that next attack is resolved.
pub(crate) fn vex_application_event(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    weapon_id: &ContentId,
    slot: EquipmentSlot,
    damage: i32,
    remaining_enemy_hp: i32,
    attack_target: CombatTarget,
) -> Option<GameEvent> {
    if damage <= 0 || remaining_enemy_hp <= 0 {
        return None;
    }
    let weapon = catalog.items.iter().find(|item| item.id == *weapon_id)?;
    if weapon
        .weapon_profile
        .as_ref()
        .is_none_or(|profile| profile.mastery != Some(WeaponMasteryProperty::Vex))
        || !character_mastered_weapon(character, catalog, weapon_id)
    {
        return None;
    }
    let definition = catalog.conditions.iter().find(|condition| {
        condition
            .tags
            .contains(&ConditionTag::AdvantageOnNextAttack)
            && condition.attack_rolls_by == Some(RollMode::Advantage)
            && condition.attack_rolls_against.is_none()
    })?;

    Some(GameEvent::CombatWeaponMasteryVexApplied {
        slot,
        weapon: weapon_id.clone(),
        attack_target: Some(attack_target),
        condition: CombatCondition {
            appearance_description: None,
            target: CombatTarget::Player,
            condition: definition.id.clone(),
            source_spell: None,
            source_spell_level: None,
            concentration_slot_level: None,
            rounds_remaining: 2,
            ends_on_save: None,
            save_timing: crate::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        },
    })
}
