//! Checks whether spell effects require combat targets or particular held objects.

use super::{
    CombatTarget, RulesetCatalog, SpellEffect, condition_can_be_persisted_outside_duel,
    condition_can_be_untracked_outside_duel, condition_can_live_in_world,
};

pub(super) fn spell_effects_require_duel(
    effects: &[SpellEffect],
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    allow_stabilization_without_duel: bool,
    has_world_clock: bool,
) -> bool {
    effects.iter().any(|effect| match effect {
        SpellEffect::RangedSpellAttack { .. }
        | SpellEffect::ApplyConditionOnSaveFailureBy { .. }
        | SpellEffect::ApplyTemporaryExhaustionCondition { .. }
        | SpellEffect::DispelSpell { .. }
        | SpellEffect::DispelAllSpells
        | SpellEffect::DispelSpellsByConditionTag { .. }
        | SpellEffect::DispelCombatAreasBySpellTag { .. }
        | SpellEffect::Knockback { .. }
        | SpellEffect::PullTogether { .. }
        | SpellEffect::DropHeldObject { .. }
        | SpellEffect::ProtectHeldObjectAgainstDisarm { .. }
        | SpellEffect::Stabilize
        | SpellEffect::Area { .. }
        | SpellEffect::CreateCombatArea { .. }
        | SpellEffect::HitPointBudgetAreaCondition { .. }
        | SpellEffect::ConditionalConditionByTargetHitPoints { .. }
        | SpellEffect::ConditionalByTargetHitPoints { .. }
        | SpellEffect::KillTarget
        | SpellEffect::InterruptHostileSpell { .. } => true,
        SpellEffect::AddExhaustion { .. } => {
            target == CombatTarget::Enemy || ruleset_catalog.exhaustion.is_none()
        }
        SpellEffect::ApplyCondition { .. } => {
            let may_be_untracked = allow_stabilization_without_duel
                && condition_can_be_untracked_outside_duel(effect, ruleset_catalog);
            let may_persist = has_world_clock
                && condition_can_be_persisted_outside_duel(effect, ruleset_catalog, target);
            !may_be_untracked && !may_persist
        }
        SpellEffect::RemoveCondition { condition } => {
            target != CombatTarget::Player
                || !has_world_clock
                || !condition_can_live_in_world(ruleset_catalog, condition)
        }
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            upcast,
            ..
        } => {
            spell_effects_require_duel(on_success, ruleset_catalog, target, false, false)
                || spell_effects_require_duel(on_failure, ruleset_catalog, target, false, false)
                || upcast.iter().any(|step| {
                    spell_effects_require_duel(
                        &step.additional_effects,
                        ruleset_catalog,
                        target,
                        false,
                        false,
                    )
                })
        }
        SpellEffect::Damage { .. }
        | SpellEffect::CastingAbilityDamage { .. }
        | SpellEffect::Healing { .. }
        | SpellEffect::CastingAbilityHealing { .. }
        | SpellEffect::RemoveOneCondition { .. }
        | SpellEffect::RestoreResource { .. }
        | SpellEffect::SceneFlag { .. }
        | SpellEffect::PointWandNorth
        | SpellEffect::PriorIncantato => false,
    })
}

pub(super) fn effect_contains_held_object_target(effect: &SpellEffect) -> bool {
    match effect {
        SpellEffect::DropHeldObject { .. }
        | SpellEffect::ProtectHeldObjectAgainstDisarm { .. }
        | SpellEffect::Knockback {
            allow_held_object_target: true,
            ..
        }
        | SpellEffect::CreateCombatArea {
            allow_unattended_object_target: true,
            ..
        } => true,
        SpellEffect::RangedSpellAttack { on_hit, .. } => {
            on_hit.iter().any(effect_contains_held_object_target)
        }
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            upcast,
            ..
        } => {
            on_success
                .iter()
                .chain(on_failure)
                .any(effect_contains_held_object_target)
                || upcast.iter().any(|step| {
                    step.additional_effects
                        .iter()
                        .any(effect_contains_held_object_target)
                })
        }
        SpellEffect::Area { effects, .. } => effects.iter().any(effect_contains_held_object_target),
        SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            effect_contains_held_object_target(effect)
        }
        _ => false,
    }
}

pub(super) fn effect_contains_held_object_drop(effect: &SpellEffect) -> bool {
    match effect {
        SpellEffect::DropHeldObject { .. } => true,
        SpellEffect::RangedSpellAttack { on_hit, .. } => {
            on_hit.iter().any(effect_contains_held_object_drop)
        }
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            upcast,
            ..
        } => {
            on_success
                .iter()
                .chain(on_failure)
                .any(effect_contains_held_object_drop)
                || upcast.iter().any(|step| {
                    step.additional_effects
                        .iter()
                        .any(effect_contains_held_object_drop)
                })
        }
        SpellEffect::Area { effects, .. } => effects.iter().any(effect_contains_held_object_drop),
        SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            effect_contains_held_object_drop(effect)
        }
        _ => false,
    }
}
