//! Spell inspection for ruleset validation.

use super::{BTreeSet, ConditionTag, ContentId, RuleFormula, SpellEffect};

pub(super) fn formula_uses_sorcery_points(formula: &RuleFormula, class_id: &ContentId) -> bool {
    match formula {
        RuleFormula::ClassMagicProgression(
            class,
            storyforge_core::ClassMagicValue::SorceryPoints,
        ) => class == class_id,
        RuleFormula::Add(formulas) | RuleFormula::Multiply(formulas) => formulas
            .iter()
            .any(|formula| formula_uses_sorcery_points(formula, class_id)),
        RuleFormula::HalfRoundedDown(child) => formula_uses_sorcery_points(child, class_id),
        RuleFormula::Minimum(left, right) | RuleFormula::Maximum(left, right) => {
            formula_uses_sorcery_points(left, class_id)
                || formula_uses_sorcery_points(right, class_id)
        }
        RuleFormula::Constant(_)
        | RuleFormula::AbilityModifier(_)
        | RuleFormula::ProficiencyBonus
        | RuleFormula::TotalLevel
        | RuleFormula::ClassLevel(_)
        | RuleFormula::ClassLevelTable(_, _)
        | RuleFormula::ClassHitPoints(_)
        | RuleFormula::ClassMagicProgression(_, _)
        | RuleFormula::Derived(_) => false,
    }
}

pub(super) fn spell_effect_condition_ids(effects: &[SpellEffect], ids: &mut Vec<ContentId>) {
    for effect in effects {
        match effect {
            SpellEffect::ApplyCondition { condition, .. }
            | SpellEffect::ApplyTemporaryExhaustionCondition { condition, .. }
            | SpellEffect::HitPointBudgetAreaCondition { condition, .. }
            | SpellEffect::RemoveCondition { condition }
            | SpellEffect::InterruptHostileSpell { condition, .. } => {
                ids.push(condition.clone());
            }
            SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
                spell_effect_condition_ids(std::slice::from_ref(effect.as_ref()), ids);
            }
            SpellEffect::ConditionalConditionByTargetHitPoints {
                at_or_below, above, ..
            }
            | SpellEffect::ConditionalByTargetHitPoints {
                at_or_below, above, ..
            } => {
                spell_effect_condition_ids(std::slice::from_ref(at_or_below.as_ref()), ids);
                spell_effect_condition_ids(std::slice::from_ref(above.as_ref()), ids);
            }
            SpellEffect::RemoveOneCondition { conditions, .. } => {
                ids.extend(conditions.iter().cloned());
            }
            SpellEffect::RangedSpellAttack {
                on_hit,
                on_hit_cantrip_scaling,
                on_hit_upcast,
                ..
            } => {
                spell_effect_condition_ids(on_hit, ids);
                for scale in on_hit_cantrip_scaling {
                    spell_effect_condition_ids(&scale.additional_effects, ids);
                }
                for step in on_hit_upcast {
                    spell_effect_condition_ids(&step.additional_effects, ids);
                }
            }
            SpellEffect::SavingThrow {
                on_success,
                on_failure,
                upcast,
                ..
            } => {
                spell_effect_condition_ids(on_success, ids);
                spell_effect_condition_ids(on_failure, ids);
                for step in upcast {
                    spell_effect_condition_ids(&step.additional_effects, ids);
                }
            }
            SpellEffect::Area { effects, .. } => spell_effect_condition_ids(effects, ids),
            SpellEffect::Damage { .. }
            | SpellEffect::CastingAbilityDamage { .. }
            | SpellEffect::Healing { .. }
            | SpellEffect::CastingAbilityHealing { .. }
            | SpellEffect::RestoreResource { .. }
            | SpellEffect::Knockback { .. }
            | SpellEffect::PullTogether { .. }
            | SpellEffect::DropHeldObject { .. }
            | SpellEffect::ProtectHeldObjectAgainstDisarm { .. }
            | SpellEffect::AddExhaustion { .. }
            | SpellEffect::DispelSpell { .. }
            | SpellEffect::DispelAllSpells
            | SpellEffect::DispelSpellsByConditionTag { .. }
            | SpellEffect::DispelCombatAreasBySpellTag { .. }
            | SpellEffect::SceneFlag { .. }
            | SpellEffect::CreateCombatArea { .. }
            | SpellEffect::PointWandNorth
            | SpellEffect::PriorIncantato
            | SpellEffect::Stabilize
            | SpellEffect::KillTarget => {}
        }
    }
}

pub(super) fn spell_effect_condition_tags(
    effects: &[SpellEffect],
    tags: &mut BTreeSet<ConditionTag>,
) {
    for effect in effects {
        match effect {
            SpellEffect::DispelSpellsByConditionTag { tag } => {
                tags.insert(*tag);
            }
            SpellEffect::RangedSpellAttack {
                on_hit,
                on_hit_cantrip_scaling,
                on_hit_upcast,
                ..
            } => {
                spell_effect_condition_tags(on_hit, tags);
                for scale in on_hit_cantrip_scaling {
                    spell_effect_condition_tags(&scale.additional_effects, tags);
                }
                for step in on_hit_upcast {
                    spell_effect_condition_tags(&step.additional_effects, tags);
                }
            }
            SpellEffect::SavingThrow {
                on_success,
                on_failure,
                upcast,
                ..
            } => {
                spell_effect_condition_tags(on_success, tags);
                spell_effect_condition_tags(on_failure, tags);
                for step in upcast {
                    spell_effect_condition_tags(&step.additional_effects, tags);
                }
            }
            SpellEffect::Area { effects, .. } => spell_effect_condition_tags(effects, tags),
            SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
                spell_effect_condition_tags(std::slice::from_ref(effect.as_ref()), tags);
            }
            SpellEffect::ConditionalConditionByTargetHitPoints {
                at_or_below, above, ..
            }
            | SpellEffect::ConditionalByTargetHitPoints {
                at_or_below, above, ..
            } => {
                spell_effect_condition_tags(std::slice::from_ref(at_or_below.as_ref()), tags);
                spell_effect_condition_tags(std::slice::from_ref(above.as_ref()), tags);
            }
            _ => {}
        }
    }
}

pub(super) fn spell_effect_automatic_success_feature_ids(
    effects: &[SpellEffect],
    ids: &mut Vec<ContentId>,
) {
    for effect in effects {
        match effect {
            SpellEffect::DispelSpell {
                automatic_success_feature: Some(feature),
                ..
            } => ids.push(feature.clone()),
            SpellEffect::RangedSpellAttack {
                on_hit,
                on_hit_cantrip_scaling,
                on_hit_upcast,
                ..
            } => {
                spell_effect_automatic_success_feature_ids(on_hit, ids);
                for scale in on_hit_cantrip_scaling {
                    spell_effect_automatic_success_feature_ids(&scale.additional_effects, ids);
                }
                for step in on_hit_upcast {
                    spell_effect_automatic_success_feature_ids(&step.additional_effects, ids);
                }
            }
            SpellEffect::SavingThrow {
                on_success,
                on_failure,
                upcast,
                ..
            } => {
                spell_effect_automatic_success_feature_ids(on_success, ids);
                spell_effect_automatic_success_feature_ids(on_failure, ids);
                for step in upcast {
                    spell_effect_automatic_success_feature_ids(&step.additional_effects, ids);
                }
            }
            SpellEffect::Area { effects, .. } => {
                spell_effect_automatic_success_feature_ids(effects, ids);
            }
            SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
                spell_effect_automatic_success_feature_ids(
                    std::slice::from_ref(effect.as_ref()),
                    ids,
                );
            }
            SpellEffect::ConditionalConditionByTargetHitPoints {
                at_or_below, above, ..
            }
            | SpellEffect::ConditionalByTargetHitPoints {
                at_or_below, above, ..
            } => {
                spell_effect_automatic_success_feature_ids(
                    std::slice::from_ref(at_or_below.as_ref()),
                    ids,
                );
                spell_effect_automatic_success_feature_ids(
                    std::slice::from_ref(above.as_ref()),
                    ids,
                );
            }
            SpellEffect::Damage { .. }
            | SpellEffect::CastingAbilityDamage { .. }
            | SpellEffect::Healing { .. }
            | SpellEffect::CastingAbilityHealing { .. }
            | SpellEffect::ApplyCondition { .. }
            | SpellEffect::ApplyTemporaryExhaustionCondition { .. }
            | SpellEffect::HitPointBudgetAreaCondition { .. }
            | SpellEffect::InterruptHostileSpell { .. }
            | SpellEffect::RemoveCondition { .. }
            | SpellEffect::RemoveOneCondition { .. }
            | SpellEffect::DispelSpell { .. }
            | SpellEffect::DispelAllSpells
            | SpellEffect::DispelSpellsByConditionTag { .. }
            | SpellEffect::DispelCombatAreasBySpellTag { .. }
            | SpellEffect::Knockback { .. }
            | SpellEffect::PullTogether { .. }
            | SpellEffect::DropHeldObject { .. }
            | SpellEffect::ProtectHeldObjectAgainstDisarm { .. }
            | SpellEffect::AddExhaustion { .. }
            | SpellEffect::RestoreResource { .. }
            | SpellEffect::SceneFlag { .. }
            | SpellEffect::CreateCombatArea { .. }
            | SpellEffect::PointWandNorth
            | SpellEffect::PriorIncantato
            | SpellEffect::Stabilize
            | SpellEffect::KillTarget => {}
        }
    }
}

pub(super) fn spell_effect_ability_ids(effects: &[SpellEffect], ids: &mut Vec<ContentId>) {
    for effect in effects {
        match effect {
            SpellEffect::SavingThrow {
                ability,
                on_success,
                on_failure,
                upcast,
                ..
            } => {
                ids.push(ability.clone());
                spell_effect_ability_ids(on_success, ids);
                spell_effect_ability_ids(on_failure, ids);
                for step in upcast {
                    spell_effect_ability_ids(&step.additional_effects, ids);
                }
            }
            SpellEffect::Area { effects, .. } => spell_effect_ability_ids(effects, ids),
            SpellEffect::RangedSpellAttack {
                on_hit,
                on_hit_cantrip_scaling,
                on_hit_upcast,
                ..
            } => {
                spell_effect_ability_ids(on_hit, ids);
                for scale in on_hit_cantrip_scaling {
                    spell_effect_ability_ids(&scale.additional_effects, ids);
                }
                for step in on_hit_upcast {
                    spell_effect_ability_ids(&step.additional_effects, ids);
                }
            }
            SpellEffect::ApplyCondition { ends_on_save, .. } => {
                if let Some(ability) = ends_on_save {
                    ids.push(ability.clone());
                }
            }
            SpellEffect::ConditionalConditionByTargetHitPoints {
                at_or_below, above, ..
            }
            | SpellEffect::ConditionalByTargetHitPoints {
                at_or_below, above, ..
            } => {
                spell_effect_ability_ids(std::slice::from_ref(at_or_below.as_ref()), ids);
                spell_effect_ability_ids(std::slice::from_ref(above.as_ref()), ids);
            }
            SpellEffect::ApplyTemporaryExhaustionCondition { ends_on_save, .. } => {
                ids.push(ends_on_save.clone());
            }
            SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
                spell_effect_ability_ids(std::slice::from_ref(effect.as_ref()), ids);
            }
            SpellEffect::Damage { .. }
            | SpellEffect::CastingAbilityDamage { .. }
            | SpellEffect::Healing { .. }
            | SpellEffect::CastingAbilityHealing { .. }
            | SpellEffect::HitPointBudgetAreaCondition { .. }
            | SpellEffect::RemoveCondition { .. }
            | SpellEffect::RemoveOneCondition { .. }
            | SpellEffect::InterruptHostileSpell { .. }
            | SpellEffect::DispelSpell { .. }
            | SpellEffect::DispelAllSpells
            | SpellEffect::DispelSpellsByConditionTag { .. }
            | SpellEffect::DispelCombatAreasBySpellTag { .. }
            | SpellEffect::Knockback { .. }
            | SpellEffect::PullTogether { .. }
            | SpellEffect::DropHeldObject { .. }
            | SpellEffect::ProtectHeldObjectAgainstDisarm { .. }
            | SpellEffect::AddExhaustion { .. }
            | SpellEffect::RestoreResource { .. }
            | SpellEffect::SceneFlag { .. }
            | SpellEffect::CreateCombatArea { .. }
            | SpellEffect::PointWandNorth
            | SpellEffect::PriorIncantato
            | SpellEffect::Stabilize
            | SpellEffect::KillTarget => {}
        }
    }
}

pub(super) fn spell_effects_use_strength_contest(effects: &[SpellEffect]) -> bool {
    effects.iter().any(|effect| match effect {
        SpellEffect::Knockback {
            contest_strength_modifier: Some(_),
            ..
        } => true,
        SpellEffect::RangedSpellAttack { on_hit, .. } => spell_effects_use_strength_contest(on_hit),
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            upcast,
            ..
        } => {
            spell_effects_use_strength_contest(on_success)
                || spell_effects_use_strength_contest(on_failure)
                || upcast
                    .iter()
                    .any(|step| spell_effects_use_strength_contest(&step.additional_effects))
        }
        SpellEffect::Area { effects, .. } => spell_effects_use_strength_contest(effects),
        SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            spell_effects_use_strength_contest(std::slice::from_ref(effect.as_ref()))
        }
        _ => false,
    })
}
