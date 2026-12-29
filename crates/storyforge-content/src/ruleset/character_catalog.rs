//! Validates character progression, options, features, and resource grants.

use super::{
    BTreeSet, CharacterChoiceKind, ConditionTag, Diagnostic, LoadedRuleset, Severity,
    missing_reference, unique_ids, validate_derived_cycles, validate_effects, validate_formula,
    validate_predicates,
};

#[derive(Clone, Copy)]
pub(super) struct References<'a> {
    pub(super) abilities: &'a BTreeSet<&'a str>,
    pub(super) tools: &'a BTreeSet<&'a str>,
    pub(super) skills: &'a BTreeSet<&'a str>,
    pub(super) categories: &'a BTreeSet<&'a str>,
    pub(super) options: &'a BTreeSet<&'a str>,
    pub(super) metamagic_options: &'a BTreeSet<&'a str>,
    pub(super) items: &'a BTreeSet<&'a str>,
    pub(super) features: &'a BTreeSet<&'a str>,
    pub(super) resources: &'a BTreeSet<&'a str>,
    pub(super) classes: &'a BTreeSet<&'a str>,
    pub(super) magic_profile_classes: &'a BTreeSet<&'a str>,
    pub(super) derived: &'a BTreeSet<&'a str>,
    pub(super) spells: &'a BTreeSet<&'a str>,
    pub(super) conditions: &'a BTreeSet<&'a str>,
    pub(super) rest_recovery_resources: &'a BTreeSet<&'a str>,
    pub(super) condition_tags: &'a BTreeSet<ConditionTag>,
}

#[expect(
    clippy::too_many_lines,
    reason = "character catalog diagnostics follow the authored order"
)]
pub(super) fn validate(
    ruleset: &LoadedRuleset,
    references: References<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let References {
        abilities: ability_ids,
        tools: tool_ids,
        skills: skill_ids,
        categories: category_ids,
        options: option_ids,
        metamagic_options: metamagic_option_ids,
        items: item_ids,
        features: feature_ids,
        resources: resource_ids,
        classes: class_ids,
        magic_profile_classes: magic_profile_class_ids,
        derived: derived_ids,
        spells: spell_ids,
        conditions: condition_ids,
        rest_recovery_resources: rest_recovery_resource_ids,
        condition_tags,
    } = references;
    for class in &ruleset.catalog.classes {
        if class.hit_die < 2
            || (class.hit_point_ability.is_some() && class.hit_die > u16::from(u8::MAX))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-class-hit-die",
                message: format!("class `{}` has an invalid hit die", class.id),
                path: None,
            });
        }
        if let Some(ability) = &class.hit_point_ability
            && !ability_ids.contains(ability.as_str())
        {
            missing_reference("class hit point ability", ability, diagnostics);
        }
        validate_predicates(
            &class.prerequisites,
            ability_ids,
            option_ids,
            feature_ids,
            skill_ids,
            tool_ids,
            diagnostics,
        );
        validate_predicates(
            &class.multiclass_prerequisites,
            ability_ids,
            option_ids,
            feature_ids,
            skill_ids,
            tool_ids,
            diagnostics,
        );
    }

    unique_ids(
        ruleset
            .catalog
            .multiclass_entries
            .iter()
            .map(|entry| &entry.class_id),
        "multiclass entry",
        diagnostics,
    );
    for entry in &ruleset.catalog.multiclass_entries {
        if !class_ids.contains(entry.class_id.as_str()) {
            missing_reference("multiclass entry class", &entry.class_id, diagnostics);
        }
        if !ruleset.catalog.magic_profiles.iter().any(|profile| {
            profile.class_id == entry.class_id && profile.progression_at(1).is_some()
        }) {
            missing_reference("multiclass entry progression", &entry.class_id, diagnostics);
        }
        validate_effects(
            &entry.effects,
            ability_ids,
            category_ids,
            metamagic_option_ids,
            feature_ids,
            resource_ids,
            rest_recovery_resource_ids,
            skill_ids,
            spell_ids,
            item_ids,
            &ruleset.catalog.conditions,
            condition_ids,
            derived_ids,
            class_ids,
            magic_profile_class_ids,
            condition_tags,
            false,
            diagnostics,
        );
    }

    for category in &ruleset.catalog.creation_categories {
        if category.creation_minimum.is_some_and(|minimum| {
            minimum < category.minimum
                || minimum > category.maximum
                || !ruleset.catalog.creation_steps.iter().any(|step| {
                    matches!(&step.kind, storyforge_core::CreationStepKind::Category(id) if id == &category.id)
                })
        }) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-creation-minimum",
                message: format!("category `{}` has an invalid creation minimum", category.id),
                path: None,
            });
        }
        if category.creation_maximum.is_some_and(|maximum| {
            maximum < category.creation_minimum.unwrap_or(category.minimum)
                || maximum > category.maximum
                || !ruleset.catalog.creation_steps.iter().any(|step| {
                    matches!(&step.kind, storyforge_core::CreationStepKind::Category(id) if id == &category.id)
                })
        }) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-creation-maximum",
                message: format!("category `{}` has an invalid creation maximum", category.id),
                path: None,
            });
        }
        validate_predicates(
            &category.prerequisites,
            ability_ids,
            option_ids,
            feature_ids,
            skill_ids,
            tool_ids,
            diagnostics,
        );
        if category.deferred_feature_choice
            && (category.deferred_recipe_choice
                || !matches!(
                    category.kind,
                    CharacterChoiceKind::Custom | CharacterChoiceKind::Spell
                )
                || category.minimum != 0
                || category.maximum == 0
                || !ruleset.catalog.magic_profiles.iter().any(|profile| {
                    profile.class_progression.iter().any(|row| {
                        row.feature_choices.iter().any(|grant| {
                            grant.category == category.id
                                && grant.minimum == category.maximum
                                && grant.maximum == category.maximum
                                && match category.kind {
                                    CharacterChoiceKind::Custom => grant.spell_level.is_none(),
                                    CharacterChoiceKind::Spell => grant.spell_level.is_some(),
                                    _ => false,
                                }
                        })
                    })
                }))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-deferred-feature-choice",
                message: format!(
                    "category `{}` must be granted as a complete class-feature choice",
                    category.id
                ),
                path: None,
            });
        }
        if category.deferred_recipe_choice
            && (category.kind != storyforge_core::CharacterChoiceKind::Custom
                || category.minimum == 0
                || category.minimum != category.maximum
                || category.options.iter().any(|id| {
                    !ruleset.catalog.options.iter().any(|option| {
                        &option.id == id
                            && option.category == category.id
                            && option.features.is_empty()
                            && option.values.is_empty()
                            && matches!(
                                option.effects.as_slice(),
                                [storyforge_core::AtomicEffect::LearnRecipe(_)]
                            )
                    })
                }))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-deferred-recipe-choice",
                message: format!("category `{}` must contain only recipe grants with a fixed positive choice count", category.id),
                path: None,
            });
        }
        if category.minimum > category.maximum {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-choice-count",
                message: format!("category `{}` has minimum above maximum", category.id),
                path: None,
            });
        }
        for option in &category.options {
            if !option_ids.contains(option.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-category-option",
                    message: format!(
                        "category `{}` references missing option `{option}`",
                        category.id
                    ),
                    path: None,
                });
            }
        }
        if category.kind == CharacterChoiceKind::WeaponMastery {
            super::weapon_mastery::validate_category(ruleset, category, diagnostics);
        }
    }

    for step in &ruleset.catalog.creation_steps {
        if let storyforge_core::CreationStepKind::Category(category) = &step.kind
            && !category_ids.contains(category.as_str())
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-step-category",
                message: format!(
                    "creation step `{}` references missing category `{category}`",
                    step.id
                ),
                path: None,
            });
        }
        validate_predicates(
            &step.prerequisites,
            ability_ids,
            option_ids,
            feature_ids,
            skill_ids,
            tool_ids,
            diagnostics,
        );
    }

    for option in &ruleset.catalog.options {
        if !category_ids.contains(option.category.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-option-category",
                message: format!(
                    "option `{}` references missing category `{}`",
                    option.id, option.category
                ),
                path: None,
            });
        }
        for feature in &option.features {
            if !feature_ids.contains(feature.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-option-feature",
                    message: format!("option `{}` grants missing feature `{feature}`", option.id),
                    path: None,
                });
            }
        }
        validate_predicates(
            &option.prerequisites,
            ability_ids,
            option_ids,
            feature_ids,
            skill_ids,
            tool_ids,
            diagnostics,
        );
        validate_effects(
            &option.effects,
            ability_ids,
            category_ids,
            metamagic_option_ids,
            feature_ids,
            resource_ids,
            rest_recovery_resource_ids,
            skill_ids,
            spell_ids,
            item_ids,
            &ruleset.catalog.conditions,
            condition_ids,
            derived_ids,
            class_ids,
            magic_profile_class_ids,
            condition_tags,
            false,
            diagnostics,
        );
        for detail in &option.details {
            if let storyforge_core::OptionDetailBlock::Table { columns, rows, .. } = detail {
                if columns.is_empty() {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.empty-detail-table",
                        message: format!(
                            "option `{}` has a detail table without columns",
                            option.id
                        ),
                        path: None,
                    });
                }
                if rows.iter().any(|row| row.len() != columns.len()) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-detail-table-row",
                        message: format!(
                            "option `{}` has a detail table row with the wrong cell count",
                            option.id
                        ),
                        path: None,
                    });
                }
            }
        }
    }
    for feature in &ruleset.catalog.features {
        validate_predicates(
            &feature.prerequisites,
            ability_ids,
            option_ids,
            feature_ids,
            skill_ids,
            tool_ids,
            diagnostics,
        );
        validate_effects(
            &feature.effects,
            ability_ids,
            category_ids,
            metamagic_option_ids,
            feature_ids,
            resource_ids,
            rest_recovery_resource_ids,
            skill_ids,
            spell_ids,
            item_ids,
            &ruleset.catalog.conditions,
            condition_ids,
            derived_ids,
            class_ids,
            magic_profile_class_ids,
            condition_tags,
            true,
            diagnostics,
        );
    }
    if let Some(profile) = &ruleset.catalog.hit_dice {
        if !resource_ids.contains(profile.resource.as_str()) {
            missing_reference("Hit Dice resource", &profile.resource, diagnostics);
        }
        if !ability_ids.contains(profile.ability.as_str()) {
            missing_reference("Hit Dice healing ability", &profile.ability, diagnostics);
        }
    }
    for resource in &ruleset.catalog.resources {
        validate_formula(
            &resource.maximum,
            ability_ids,
            class_ids,
            magic_profile_class_ids,
            derived_ids,
            diagnostics,
        );
        if let Some(recovery) = &resource.short_rest_recovery {
            if !class_ids.contains(recovery.class_id.as_str()) {
                missing_reference("short-rest recovery class", &recovery.class_id, diagnostics);
            }
            if recovery.amount == 0 || !(1..=20).contains(&recovery.minimum_class_level) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-short-rest-resource-recovery",
                    message: format!(
                        "resource `{}` must restore a positive amount at a class level from 1 through 20",
                        resource.id
                    ),
                    path: None,
                });
            }
        }
    }
    for derived in &ruleset.catalog.derived {
        validate_formula(
            &derived.formula,
            ability_ids,
            class_ids,
            magic_profile_class_ids,
            derived_ids,
            diagnostics,
        );
    }
    validate_derived_cycles(&ruleset.catalog.derived, diagnostics);

    unique_ids(
        ruleset.sheet.sections.iter().map(|section| &section.id),
        "sheet section",
        diagnostics,
    );
}
