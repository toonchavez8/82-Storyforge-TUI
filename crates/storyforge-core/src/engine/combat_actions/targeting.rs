//! Validate stable-ID targets for player combat actions.

use super::{
    CombatAction, CombatTarget, GameState, RulesetCatalog, duel_attack_cover,
    equipped_weapon_profile, within_melee_duel_range_at_target, within_weapon_duel_range_at_target,
};

/// Rejects targets that lack encounter identity, reach, or supported effects.
pub(super) fn validate_direct_strike_target(
    state: &GameState,
    combat: &crate::CombatState,
    action: CombatAction,
    target: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
) -> Result<(), String> {
    if action == CombatAction::CalmBeast {
        if target == CombatTarget::Enemy {
            return Ok(());
        }
        let CombatTarget::AdditionalOpponent(id) = target else {
            return Err("Beast Whisperer must target an encounter beast".to_owned());
        };
        let Some(opponent) = combat
            .setup
            .additional_opponents
            .iter()
            .find(|opponent| opponent.id == id)
        else {
            return Err("the selected beast is not part of this encounter".to_owned());
        };
        if opponent.targeting.kind != crate::DuelCreatureKind::Beast
            || !combat
                .additional_opponents
                .iter()
                .any(|state| state.id == id && state.hit_points > 0)
        {
            return Err("Beast Whisperer requires a living beast target".to_owned());
        }
        return Ok(());
    }
    if action == CombatAction::CleaveExtraAttack {
        let Some(combat) = state.combat.as_ref() else {
            return Err("there is no active combat for the Cleave attack".to_owned());
        };
        if !super::super::weapon_mastery_cleave::pending_cleave_targets(
            state,
            combat,
            ruleset_catalog,
        )
        .contains(&target)
        {
            return Err("the selected opponent is not a legal Cleave target".to_owned());
        }
        return Ok(());
    }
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
        return Err("this action cannot select an additional opponent".to_owned());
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
    if duel_attack_cover(combat, CombatTarget::Player, target) == crate::Cover::Full {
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

    Ok(())
}
