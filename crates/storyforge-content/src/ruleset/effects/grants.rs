//! Validate character grant effects and their references.

use super::{
    AtomicEffect, BTreeSet, Diagnostic, EffectReferences, Severity, missing_reference,
    validate_formula, validate_free_spell_cast_effect,
};

#[expect(
    clippy::too_many_lines,
    reason = "grant validation keeps reference checks and their fallback patterns together"
)]
pub(super) fn validate(
    effect: &AtomicEffect,
    references: &EffectReferences<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let &EffectReferences {
        abilities,
        categories,
        metamagic_options,
        features,
        resources,
        skills,
        spells,
        items,
        derived,
        classes,
        magic_profiles,
        allow_feature_passives,
        ..
    } = references;
    match effect {
        AtomicEffect::GrantAbilityChoice {
            allowed_abilities, ..
        } => {
            let mut seen = BTreeSet::new();
            for ability in allowed_abilities {
                if !abilities.contains(ability.as_str()) {
                    missing_reference("ability choice", ability, diagnostics);
                }
                if !seen.insert(ability) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.duplicate-ability-choice",
                        message: format!("ability choice repeats `{ability}`"),
                        path: None,
                    });
                }
            }
        }
        AtomicEffect::SetCreatureSize(_)
        | AtomicEffect::IncreaseCarryingSize(_)
        | AtomicEffect::MoveThroughLargerCreatures
        | AtomicEffect::IgnoreClimbingMovementCost => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "movement and size effects must be declared on a feature".to_owned(),
                    path: None,
                });
            }
            if matches!(effect, AtomicEffect::IncreaseCarryingSize(0 | 5..)) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-carrying-size-increase",
                    message: "carrying size increases must be between one and four categories"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::AdjustAbility { ability, .. } | AtomicEffect::SetCastingAbility(ability)
            if !abilities.contains(ability.as_str()) =>
        {
            missing_reference("effect ability", ability, diagnostics);
        }
        AtomicEffect::GrantFeature(feature) if !features.contains(feature.as_str()) => {
            missing_reference("effect feature", feature, diagnostics);
        }
        AtomicEffect::GrantMetamagicOption(option)
            if !metamagic_options.contains(option.as_str()) =>
        {
            missing_reference("feature Metamagic option", option, diagnostics);
        }
        AtomicEffect::GrantResource { resource, maximum } => {
            if !resources.contains(resource.as_str()) {
                missing_reference("effect resource", resource, diagnostics);
            }
            validate_formula(
                maximum,
                abilities,
                classes,
                magic_profiles,
                derived,
                diagnostics,
            );
        }
        AtomicEffect::GrantFreeSpellCast {
            resource,
            cast_level,
            ..
        } => validate_free_spell_cast_effect(resource, *cast_level, resources, diagnostics),
        AtomicEffect::GrantAtWillSpellCast { spell, .. } => {
            if allow_feature_passives || !spells.contains(spell.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-at-will-spell",
                    message: format!("at-will casting requires a known spell choice: `{spell}`"),
                    path: None,
                });
            }
        }
        AtomicEffect::GrantSpellSlots { level, maximum } => {
            if *level == 0 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-spell-slot-level",
                    message: "spell-slot grants must target level one or higher".to_owned(),
                    path: None,
                });
            }
            validate_formula(
                maximum,
                abilities,
                classes,
                magic_profiles,
                derived,
                diagnostics,
            );
        }
        AtomicEffect::GrantChoice { category, .. } if !categories.contains(category.as_str()) => {
            missing_reference("effect choice category", category, diagnostics);
        }
        AtomicEffect::GrantProficiency { domain, id }
            if *domain == storyforge_core::ProficiencyDomain::Skill
                && !skills.contains(id.as_str()) =>
        {
            missing_reference("skill proficiency", id, diagnostics);
        }
        AtomicEffect::LearnSpell(spell) if !spells.contains(spell.as_str()) => {
            missing_reference("effect spell", spell, diagnostics);
        }
        AtomicEffect::GrantItem(item) if !items.contains(item.as_str()) => {
            missing_reference("effect inventory item", item, diagnostics);
        }
        AtomicEffect::GrantStartingMoney(_) if allow_feature_passives => {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.starting-money-on-feature",
                message: "starting currency must be granted by a character option, not a feature"
                    .to_owned(),
                path: None,
            });
        }
        AtomicEffect::AddModifier { value, .. } => {
            validate_formula(
                value,
                abilities,
                classes,
                magic_profiles,
                derived,
                diagnostics,
            );
        }
        AtomicEffect::SetHitDie { sides } if *sides < 2 => diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-hit-die",
            message: "hit die must have at least two sides".to_owned(),
            path: None,
        }),
        AtomicEffect::GrantMetamorphMagic
        | AtomicEffect::AdjustAbility { .. }
        | AtomicEffect::GrantProficiency { .. }
        | AtomicEffect::GrantFeature(_)
        | AtomicEffect::GrantMetamagicOption(_)
        | AtomicEffect::AllowLeveledActionSpellAfterQuickened
        | AtomicEffect::GrantChoice { .. }
        | AtomicEffect::SetCastingAbility(_)
        | AtomicEffect::SetHitDie { .. }
        | AtomicEffect::LearnSpell(_)
        | AtomicEffect::LearnRecipe(_)
        | AtomicEffect::GrantItem(_)
        | AtomicEffect::GrantStartingMoney(_) => {}
        _ => unreachable!("effect routed to the wrong validator"),
    }
}
