//! Validate stable-ID targets for player weapon and unarmed strikes.

use super::{
    CombatAction, CombatTarget, GameState, RulesetCatalog, duel_cover,
    equipped_weapon_item_in_slot, equipped_weapon_profile, within_melee_duel_range_at_target,
    within_weapon_duel_range_at_target,
};

/// Rejects targets that lack encounter identity, reach, or supported effects.
pub(super) fn validate_direct_strike_target(
    state: &GameState,
    combat: &crate::CombatState,
    action: CombatAction,
    target: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
) -> Result<(), String> {
    if target == CombatTarget::Enemy {
        return Ok(());
    }
    let direct_weapon_strike = matches!(
        action,
        CombatAction::WeaponStrike
            | CombatAction::WeaponStrikeRerollLowDamage
            | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. }
            | CombatAction::WeaponStrikeVersatileTwoHanded
    );
    if action != CombatAction::UnarmedStrike && !direct_weapon_strike {
        return Err(
            "only a direct weapon or unarmed strike can select an additional opponent".to_owned(),
        );
    }
    let CombatTarget::AdditionalOpponent(id) = target else {
        return Err("a direct strike must target an opponent".to_owned());
    };
    let exists_in_setup = combat
        .setup
        .additional_opponents
        .iter()
        .any(|opponent| opponent.id == id);
    let runtime_target = combat
        .additional_opponents
        .iter()
        .find(|opponent| opponent.id == id);
    if !exists_in_setup || runtime_target.is_none_or(|opponent| opponent.hit_points <= 0) {
        return Err("the selected opponent is not a living encounter member".to_owned());
    }
    if duel_cover(combat, target) == crate::Cover::Full {
        return Err("the selected opponent has full cover from the player".to_owned());
    }
    let in_range = if action == CombatAction::UnarmedStrike {
        within_melee_duel_range_at_target(combat, target)
    } else {
        equipped_weapon_profile(state, ruleset_catalog)
            .is_some_and(|profile| within_weapon_duel_range_at_target(combat, profile, target))
    };
    if !in_range {
        return Err("the selected opponent is outside the selected strike's reach".to_owned());
    }

    // Existing mastery snapshots identify the primary opponent. Preserve that
    // contract until mastery events carry stable IDs themselves.
    if direct_weapon_strike
        && let Some(weapon) =
            equipped_weapon_item_in_slot(state, ruleset_catalog, crate::EquipmentSlot::Weapon)
        && weapon
            .weapon_profile
            .as_ref()
            .is_some_and(|profile| profile.mastery.is_some())
        && state.character.as_ref().is_some_and(|character| {
            crate::weapon_mastery::character_mastered_weapon(character, ruleset_catalog, &weapon.id)
        })
    {
        return Err(
            "a mastered weapon must target the primary opponent until its mastery events support stable targets"
                .to_owned(),
        );
    }
    Ok(())
}
