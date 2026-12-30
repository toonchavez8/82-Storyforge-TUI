//! Held-object targeting inspection and compact movement previews.

use super::super::SpellEffect;

pub(in crate::app) fn spell_effect_contains_held_object_drop(effect: &SpellEffect) -> bool {
    match effect {
        SpellEffect::DropHeldObject { .. } => true,
        SpellEffect::RangedSpellAttack { on_hit, .. } => {
            on_hit.iter().any(spell_effect_contains_held_object_drop)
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
                .any(spell_effect_contains_held_object_drop)
                || upcast.iter().any(|step| {
                    step.additional_effects
                        .iter()
                        .any(spell_effect_contains_held_object_drop)
                })
        }
        SpellEffect::Area { effects, .. } => {
            effects.iter().any(spell_effect_contains_held_object_drop)
        }
        SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            spell_effect_contains_held_object_drop(effect)
        }
        _ => false,
    }
}

pub(in crate::app) fn spell_effect_requires_held_object_target(effect: &SpellEffect) -> bool {
    match effect {
        SpellEffect::DropHeldObject { .. }
        | SpellEffect::ProtectHeldObjectAgainstDisarm { .. }
        | SpellEffect::Knockback {
            allow_held_object_target: true,
            ..
        } => true,
        SpellEffect::RangedSpellAttack { on_hit, .. } => {
            on_hit.iter().any(spell_effect_requires_held_object_target)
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
                .any(spell_effect_requires_held_object_target)
                || upcast.iter().any(|step| {
                    step.additional_effects
                        .iter()
                        .any(spell_effect_requires_held_object_target)
                })
        }
        SpellEffect::Area { effects, .. } => {
            effects.iter().any(spell_effect_requires_held_object_target)
        }
        SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            spell_effect_requires_held_object_target(effect)
        }
        _ => false,
    }
}

pub(in crate::app) fn spell_effect_allows_optional_held_object_target(
    effect: &SpellEffect,
) -> bool {
    match effect {
        SpellEffect::Knockback {
            allow_held_object_target: true,
            ..
        }
        | SpellEffect::CreateCombatArea {
            allow_unattended_object_target: true,
            ..
        } => true,
        SpellEffect::RangedSpellAttack { on_hit, .. } => on_hit
            .iter()
            .any(spell_effect_allows_optional_held_object_target),
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            upcast,
            ..
        } => {
            on_success
                .iter()
                .chain(on_failure)
                .any(spell_effect_allows_optional_held_object_target)
                || upcast.iter().any(|step| {
                    step.additional_effects
                        .iter()
                        .any(spell_effect_allows_optional_held_object_target)
                })
        }
        SpellEffect::Area { effects, .. } => effects
            .iter()
            .any(spell_effect_allows_optional_held_object_target),
        SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            spell_effect_allows_optional_held_object_target(effect)
        }
        _ => false,
    }
}

pub(in crate::app) fn spell_effect_drop_distance(effect: &SpellEffect) -> Option<(u16, u16)> {
    match effect {
        SpellEffect::DropHeldObject {
            base_distance_feet,
            distance_feet_per_slot_above_base,
        } => Some((*base_distance_feet, *distance_feet_per_slot_above_base)),
        SpellEffect::RangedSpellAttack { on_hit, .. } => {
            on_hit.iter().find_map(spell_effect_drop_distance)
        }
        _ => None,
    }
}
