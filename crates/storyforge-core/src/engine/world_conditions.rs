//! Determine which spell conditions can persist outside a duel.

use super::{CombatTarget, ContentId, RulesetCatalog, SpellEffect};

pub(super) fn stabilization_only_condition(
    ruleset_catalog: &RulesetCatalog,
    condition: &crate::ContentId,
) -> bool {
    ruleset_catalog
        .conditions
        .iter()
        .find(|definition| definition.id == *condition)
        .is_some_and(|definition| {
            definition.stabilization_check.is_some()
                && !definition.prevents_actions
                && definition.attack_rolls_against.is_none()
                && definition.attack_rolls_by.is_none()
                && definition.auto_fail_saves.is_empty()
                && definition.disadvantage_on_saves.is_empty()
                && definition.saving_throw_damage_adjustment.is_none()
                && definition.tags.is_empty()
                && definition.saving_throw_advantage_against.is_empty()
                && definition.sustained_action.is_none()
                && definition.action_escape_ability.is_none()
                && definition.movement_restriction.is_none()
                && definition.armor_class_modifier.is_none()
                && definition.saving_throw_modifiers.is_empty()
                && definition.movement_trigger.is_none()
        })
}

pub(super) fn condition_can_be_untracked_outside_duel(
    effect: &SpellEffect,
    ruleset_catalog: &RulesetCatalog,
) -> bool {
    matches!(
        effect,
        SpellEffect::ApplyCondition {
            condition,
            rounds,
            ends_on_save: None,
            damage_at_target_turn_end: None,
            ..
        } if *rounds > 0 && stabilization_only_condition(ruleset_catalog, condition)
    )
}

pub(super) fn condition_can_be_persisted_outside_duel(
    effect: &SpellEffect,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
) -> bool {
    let SpellEffect::ApplyCondition {
        condition,
        rounds,
        ends_on_save,
        damage_at_target_turn_end,
        ..
    } = effect
    else {
        return false;
    };
    target == CombatTarget::Player
        && *rounds > 0
        && ends_on_save.is_none()
        && damage_at_target_turn_end.is_none()
        && condition_can_live_in_world(ruleset_catalog, condition)
}

pub(crate) fn condition_can_live_in_world(
    ruleset_catalog: &RulesetCatalog,
    condition: &ContentId,
) -> bool {
    let Some(definition) = ruleset_catalog
        .conditions
        .iter()
        .find(|definition| definition.id == *condition)
    else {
        return false;
    };
    let has_world_behavior = definition.stabilization_check.is_some()
        || !definition.saving_throw_advantage_against.is_empty()
        || ruleset_catalog
            .item_condition_antidotes
            .iter()
            .any(|rule| rule.antidote == *condition)
        || ruleset_catalog
            .condition_ability_score_floors
            .iter()
            .any(|floor| floor.condition == *condition)
        || ruleset_catalog
            .condition_skill_check_advantages
            .iter()
            .any(|advantage| advantage.condition == *condition)
        || ruleset_catalog
            .condition_skill_check_bonuses
            .iter()
            .any(|rule| rule.condition == *condition)
        || ruleset_catalog
            .condition_skill_check_disadvantages
            .iter()
            .any(|rule| rule.condition == *condition)
        || ruleset_catalog
            .condition_ability_check_advantages
            .iter()
            .any(|rule| rule.condition == *condition)
        || ruleset_catalog
            .condition_ability_check_disadvantages
            .iter()
            .any(|rule| rule.condition == *condition)
        || ruleset_catalog
            .condition_saving_throw_advantage_excepts
            .iter()
            .any(|rule| rule.condition == *condition)
        || ruleset_catalog
            .condition_damage_resistances
            .iter()
            .any(|resistance| resistance.condition == *condition)
        || ruleset_catalog
            .condition_damage_immunities
            .iter()
            .any(|immunity| immunity.condition == *condition)
        || ruleset_catalog
            .condition_damage_vulnerabilities
            .iter()
            .any(|vulnerability| vulnerability.condition == *condition)
        || definition.tags.iter().any(|tag| {
            matches!(
                tag,
                crate::ConditionTag::BreathesUnderwater
                    | crate::ConditionTag::DescribableAppearance
                    | crate::ConditionTag::BreathesInVacuum
                    | crate::ConditionTag::EmitsLight { .. }
                    | crate::ConditionTag::EmitsLightRadius { .. }
                    | crate::ConditionTag::WandUnavailable
                    | crate::ConditionTag::SomaticUnavailable
                    | crate::ConditionTag::ExposedFlame
            )
        });
    let no_duel_behavior = !definition.prevents_actions
        && !definition.prevents_hostile_actions
        && !definition.ends_when_harmed_by_player
        && definition.attack_rolls_against.is_none()
        && definition.attack_rolls_by.is_none()
        && definition.auto_fail_saves.is_empty()
        && definition.disadvantage_on_saves.is_empty()
        && definition.saving_throw_damage_adjustment.is_none()
        && definition.sustained_action.is_none()
        && definition.action_escape_ability.is_none()
        && definition.movement_restriction.is_none()
        && definition.armor_class_modifier.is_none()
        && definition.saving_throw_modifiers.is_empty()
        && definition.movement_trigger.is_none()
        && definition.tags.iter().all(|tag| {
            matches!(
                tag,
                crate::ConditionTag::ActionRemovable
                    | crate::ConditionTag::DescribableAppearance
                    | crate::ConditionTag::InspectableDisguise
                    | crate::ConditionTag::BonusActionRemovable
                    | crate::ConditionTag::UntilDispelled
                    | crate::ConditionTag::EmitsLight { .. }
                    | crate::ConditionTag::EmitsLightRadius { .. }
                    | crate::ConditionTag::BreathesUnderwater
                    | crate::ConditionTag::BreathesInVacuum
                    | crate::ConditionTag::WandUnavailable
                    | crate::ConditionTag::SomaticUnavailable
                    | crate::ConditionTag::ExposedFlame
            )
        });
    has_world_behavior && no_duel_behavior
}
