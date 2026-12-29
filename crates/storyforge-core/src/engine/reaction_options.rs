//! Find available reactions and spell options.

use super::{
    CombatState, CombatTarget, GameState, RulesetCatalog, active_character_features,
    player_can_react, player_has_condition_tag,
};

pub(super) fn available_reaction_spells(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
) -> Vec<crate::ContentId> {
    let Some(character) = state.character.as_ref() else {
        return Vec::new();
    };
    if state
        .combat
        .as_ref()
        .is_some_and(|combat| !player_can_react(combat, ruleset_catalog))
    {
        return Vec::new();
    }
    ruleset_catalog
        .spells
        .iter()
        .filter(|spell| {
            let free_cast = ruleset_catalog.available_free_spell_cast(character, &spell.id);
            let known_or_prepared = character.spellcasting.known_spells.contains(&spell.id)
                || character.spellcasting.bonus_spells.contains(&spell.id)
                || character.spellcasting.prepared_spells.contains(&spell.id)
                || free_cast.is_some();
            let reaction = spell.casting.reaction_trigger
                == Some(crate::SpellReactionTrigger::WhenHitByAttack);
            let slot_available = spell.level == 0
                || character
                    .spellcasting
                    .slots
                    .iter()
                    .any(|(level, resource)| *level >= spell.level && resource.current > 0)
                || character
                    .spellcasting
                    .temporary_slots
                    .iter()
                    .any(|(level, count)| *level >= spell.level && *count > 0)
                || free_cast.is_some_and(|(_, cast_level)| cast_level >= spell.level);
            known_or_prepared && reaction && slot_available
        })
        .map(|spell| spell.id.clone())
        .collect()
}

pub(super) fn protection_reaction_available(
    state: &GameState,
    combat: &CombatState,
    target: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
) -> bool {
    let CombatTarget::Ally(ally_id) = target else {
        return false;
    };
    let Some(_) = state
        .player_character
        .as_ref()
        .filter(|player| player.hp > 0)
    else {
        return false;
    };
    let Some(ally) = combat
        .allies
        .iter()
        .find(|ally| ally.id == ally_id && ally.hit_points > 0)
    else {
        return false;
    };
    if combat.enemy_hp <= 0
        || !player_can_react(combat, ruleset_catalog)
        || state
            .equipment
            .equipped_in(crate::EquipmentSlot::Shield)
            .is_none()
        || !active_character_features(state, ruleset_catalog).any(|feature| {
            feature
                .effects
                .contains(&crate::AtomicEffect::ProtectionReaction)
        })
        || !combat
            .setup
            .opponent
            .is_some_and(|opponent| opponent.visible)
        || player_has_condition_tag(combat, ruleset_catalog, crate::ConditionTag::Blinded)
        || combat.area_blocks_sight_between(CombatTarget::Player, CombatTarget::Enemy)
    {
        return false;
    }

    let Some(player_position) = combat.combatant_position_feet(CombatTarget::Player) else {
        return false;
    };
    let Some(ally_position) = combat.combatant_position_feet(CombatTarget::Ally(ally.id)) else {
        return false;
    };
    (i64::from(player_position) - i64::from(ally_position)).abs() <= 5
}

pub(super) fn protection_roll_mode(base_mode: crate::RollMode) -> crate::RollMode {
    match base_mode {
        crate::RollMode::Advantage => crate::RollMode::Normal,
        crate::RollMode::Normal | crate::RollMode::Disadvantage => crate::RollMode::Disadvantage,
    }
}
