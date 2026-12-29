//! Validates ruleset spells and their references.

use super::{
    BTreeSet, ConditionTag, Diagnostic, LoadedRuleset, Severity, SpellEffect, SpellReactionTrigger,
    SpellTargets, spell_effect_ability_ids, spell_effect_automatic_success_feature_ids,
    spell_effect_condition_ids, spell_effect_condition_tags, spell_effects_use_strength_contest,
};

#[expect(
    clippy::too_many_lines,
    reason = "validates related catalog entries in diagnostic order"
)]
pub(super) fn validate(
    ruleset: &LoadedRuleset,
    ability_ids: &BTreeSet<&str>,
    feature_ids: &BTreeSet<&str>,
    condition_tags: &BTreeSet<ConditionTag>,
    condition_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for spell in &ruleset.catalog.spells {
        if let Some(incoming_spell) = &spell.casting.targeted_spell_reaction
            && !ruleset
                .catalog
                .spells
                .iter()
                .any(|candidate| candidate.id == *incoming_spell && candidate.id != spell.id)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-targeted-spell-reaction-spell",
                message: format!(
                    "reaction spell `{}` references undefined or identical incoming spell `{incoming_spell}`",
                    spell.id
                ),
                path: None,
            });
        }
        if spell_effects_use_strength_contest(&spell.effects)
            && !ruleset.catalog.skills.iter().any(|skill| {
                skill.title.eq_ignore_ascii_case("Athletics")
                    && skill.ability.as_str() == "core.ability.strength"
                    && ability_ids.contains(skill.ability.as_str())
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.knockback-contest-requires-athletics",
                message: format!(
                    "spell `{}` has a Strength contest but the ruleset does not define Strength (Athletics)",
                    spell.id
                ),
                path: None,
            });
        }
        if matches!(
            spell.casting.reaction_trigger,
            Some(SpellReactionTrigger::WhenHitByAttack)
        ) && (spell.casting.targets != SpellTargets::SelfOnly
            || !spell
                .effects
                .iter()
                .any(|effect| matches!(effect, SpellEffect::ApplyCondition { .. })))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-reaction",
                message: format!(
                    "reaction spell `{}` must target the caster and apply a condition",
                    spell.id
                ),
                path: None,
            });
        }
        if (spell.casting.concentration || spell.casting.dedication)
            && !ability_ids.contains("core.ability.constitution")
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-concentration-ability",
                message: format!(
                    "spell `{}` requires a configured Constitution ability for concentration or dedication saves",
                    spell.id
                ),
                path: None,
            });
        }
        if let Some(required_through) = spell.casting.concentration_required_through_slot_level
            && (!spell.casting.concentration
                || spell.level == 0
                || required_through < spell.level
                || required_through > 8)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-concentration-slot-level",
                message: format!(
                    "spell `{}` must require concentration and set its highest concentration slot from its level through 8th",
                    spell.id
                ),
                path: None,
            });
        }
        let invalid_effect = !spell.has_valid_effects();
        if invalid_effect {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-effect",
                message: format!("spell `{}` contains an invalid typed effect", spell.id),
                path: None,
            });
        }
        if spell.casting.cantrip_slot_upcast && spell.level != 0 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-upcast",
                message: format!(
                    "spell `{}` enables cantrip slot upcasting but is not a cantrip",
                    spell.id
                ),
                path: None,
            });
        }
        if spell.casting.additional_targets_per_slot_above_base > 0 && spell.level == 0 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-target-upcast",
                message: format!(
                    "cantrip `{}` cannot grant additional targets by spell-slot level",
                    spell.id
                ),
                path: None,
            });
        }
        if matches!(
            spell.casting.targets,
            SpellTargets::VisibleLivingWithin { feet: 0 }
                | SpellTargets::VisibleBeingWithin { feet: 0 }
                | SpellTargets::VisibleCreatureWithin { feet: 0 }
                | SpellTargets::VisibleCreatureExceptUndeadWithin { feet: 0 }
                | SpellTargets::VisibleHumanoidWithin { feet: 0 }
                | SpellTargets::VisibleCreatureWithinRangeBySlot { base_feet: 0, .. }
                | SpellTargets::VisibleCreatureWearingShoesWithin { feet: 0 }
                | SpellTargets::VisibleCreatureWithinSizeBySlot { feet: 0, .. }
                | SpellTargets::PointWithin { feet: 0 }
                | SpellTargets::OpponentWithin { feet: 0 }
                | SpellTargets::VisibleGroundedOpponentAtMostSizeWithin { feet: 0, .. }
                | SpellTargets::BeingOrBeastWithin { feet: 0, .. }
        ) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-target-range",
                message: format!("spell `{}` must have a positive target range", spell.id),
                path: None,
            });
        }
        if matches!(spell.casting.targets, SpellTargets::PointWithin { .. })
            && !spell.effects.iter().any(|effect| {
                matches!(
                    effect,
                    SpellEffect::Area { .. } | SpellEffect::CreateCombatArea { .. }
                )
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-point-target",
                message: format!(
                    "spell `{}` requires an area effect for point targeting",
                    spell.id
                ),
                path: None,
            });
        }
        if let SpellTargets::BeingOrBeastWithin {
            beasts_from_slot, ..
        } = spell.casting.targets
            && (beasts_from_slot < spell.level || beasts_from_slot > 9)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-target-upcast",
                message: format!(
                    "spell `{}` must enable beast targets at a valid slot level",
                    spell.id
                ),
                path: None,
            });
        }
        if !spell.casting.targets.has_valid_size_upcast(spell.level) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-target-upcast",
                message: format!(
                    "spell `{}` has an invalid slot-based target-size rule",
                    spell.id
                ),
                path: None,
            });
        }
        if !spell.casting.targets.has_valid_range_upcast(spell.level) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-target-upcast",
                message: format!(
                    "spell `{}` has an invalid slot-based target-range rule",
                    spell.id
                ),
                path: None,
            });
        }
        let mut referenced_conditions = Vec::new();
        spell_effect_condition_ids(&spell.effects, &mut referenced_conditions);
        for effects in spell
            .cantrip_scaling
            .iter()
            .map(|scale| scale.additional_effects.as_slice())
            .chain(
                spell
                    .upcast
                    .iter()
                    .map(|step| step.additional_effects.as_slice()),
            )
        {
            spell_effect_condition_ids(effects, &mut referenced_conditions);
        }
        for condition in referenced_conditions {
            if !condition_ids.contains(condition.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-spell-condition",
                    message: format!(
                        "spell `{}` references undefined condition `{condition}`",
                        spell.id
                    ),
                    path: None,
                });
            }
        }
        let mut referenced_condition_tags = BTreeSet::new();
        spell_effect_condition_tags(&spell.effects, &mut referenced_condition_tags);
        for effects in spell
            .cantrip_scaling
            .iter()
            .map(|scale| scale.additional_effects.as_slice())
            .chain(
                spell
                    .upcast
                    .iter()
                    .map(|step| step.additional_effects.as_slice()),
            )
        {
            spell_effect_condition_tags(effects, &mut referenced_condition_tags);
        }
        for tag in referenced_condition_tags {
            if !condition_tags.contains(&tag) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-spell-condition-tag",
                    message: format!(
                        "spell `{}` references condition tag `{tag:?}` with no matching condition",
                        spell.id
                    ),
                    path: None,
                });
            }
        }
        let mut referenced_features = Vec::new();
        spell_effect_automatic_success_feature_ids(&spell.effects, &mut referenced_features);
        for effects in spell
            .cantrip_scaling
            .iter()
            .map(|scale| scale.additional_effects.as_slice())
            .chain(
                spell
                    .upcast
                    .iter()
                    .map(|step| step.additional_effects.as_slice()),
            )
        {
            spell_effect_automatic_success_feature_ids(effects, &mut referenced_features);
        }
        for feature in referenced_features {
            if !feature_ids.contains(feature.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-spell-effect-feature",
                    message: format!(
                        "spell `{}` references missing automatic-success feature `{feature}`",
                        spell.id
                    ),
                    path: None,
                });
            }
        }
        let mut referenced_abilities = Vec::new();
        spell_effect_ability_ids(&spell.effects, &mut referenced_abilities);
        for effects in spell
            .cantrip_scaling
            .iter()
            .map(|scale| scale.additional_effects.as_slice())
            .chain(
                spell
                    .upcast
                    .iter()
                    .map(|step| step.additional_effects.as_slice()),
            )
        {
            spell_effect_ability_ids(effects, &mut referenced_abilities);
        }
        for ability in referenced_abilities {
            if !ability_ids.contains(ability.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-spell-save-ability",
                    message: format!(
                        "spell `{}` references undefined saving-throw ability `{ability}`",
                        spell.id
                    ),
                    path: None,
                });
            }
        }
    }
}
