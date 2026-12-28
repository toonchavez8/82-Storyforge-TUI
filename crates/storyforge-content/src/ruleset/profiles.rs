//! Profiles for ruleset validation.

use super::{
    BTreeSet, CharacterChoiceKind, ClassMagicProfile, ClassMagicProgression,
    CreationCategoryDefinition, Diagnostic, ExhaustionPenaltyEffect, ExhaustionRules,
    LevelUpChoiceGrant, MetamagicPointCost, MetamagicTransformation, RuleFormula, RulesetCatalog,
    Severity, validate_predicates,
};

mod replaceable_choices;

use replaceable_choices::validate_replaceable_choice_category;

pub(super) fn validate_magic_item_identifications(
    catalog: &RulesetCatalog,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut seen = BTreeSet::new();
    for profile in &catalog.magic_item_identifications {
        let item_valid = catalog.items.iter().any(|item| {
            item.id == profile.item
                && item.kind == storyforge_core::ItemKind::Consumable
                && item.weapon_profile.is_none()
                && item
                    .inventory
                    .as_ref()
                    .is_some_and(|inventory| inventory.stack_limit.is_none())
        });
        let spell_valid = catalog.spells.iter().any(|spell| {
            spell.id == profile.spell
                && spell.level > 0
                && spell.effects.is_empty()
                && spell.upcast.is_empty()
                && spell.cantrip_scaling.is_empty()
        });
        let provenance_valid = profile
            .created_by
            .iter()
            .chain(&profile.affecting_spells)
            .all(|id| catalog.spells.iter().any(|spell| &spell.id == id));
        let mut affecting = BTreeSet::new();
        let unique_spells = profile
            .affecting_spells
            .iter()
            .all(|id| affecting.insert(id));
        if !seen.insert(&profile.item)
            || !item_valid
            || !spell_valid
            || !provenance_valid
            || !unique_spells
            || profile.properties.is_empty()
            || profile
                .properties
                .iter()
                .any(|property| property.trim().is_empty())
            || profile.usage.trim().is_empty()
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-magic-item-identification",
                message: format!(
                    "identification for `{}` requires a unique consumable, a leveled spell without other effects, and valid property and spell details",
                    profile.item
                ),
                path: None,
            });
        }
    }
}

pub(super) fn valid_exhaustion_profile(profile: &ExhaustionRules) -> bool {
    if profile.maximum_level == 0
        || profile.death_level == 0
        || profile.death_level > profile.maximum_level
        || profile.long_rest_recovery_levels > profile.maximum_level
    {
        return false;
    }
    for (index, penalty) in profile.penalties.iter().enumerate() {
        if penalty.minimum_level == 0 || penalty.minimum_level > profile.maximum_level {
            return false;
        }
        if profile.penalties[..index].iter().any(|previous| {
            previous.minimum_level == penalty.minimum_level && previous.effect == penalty.effect
        }) {
            return false;
        }
        match penalty.effect {
            ExhaustionPenaltyEffect::D20TestPenaltyPerLevel { points: 0 }
            | ExhaustionPenaltyEffect::SpeedReductionPerLevel { feet: 0 } => return false,
            ExhaustionPenaltyEffect::DisadvantageOnAbilityChecks
            | ExhaustionPenaltyEffect::HalveSpeed
            | ExhaustionPenaltyEffect::DisadvantageOnAttacksAndSaves
            | ExhaustionPenaltyEffect::HalveMaximumHitPoints
            | ExhaustionPenaltyEffect::SpeedZero
            | ExhaustionPenaltyEffect::D20TestPenaltyPerLevel { .. }
            | ExhaustionPenaltyEffect::SpeedReductionPerLevel { .. } => {}
        }
    }
    true
}

pub(super) fn validate_metamagic_category(
    profile: &ClassMagicProfile,
    catalog: &RulesetCatalog,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let required_options = profile
        .class_progression
        .iter()
        .map(|row| row.metamagic_options)
        .max()
        .unwrap_or(0);
    let Some(category_id) = &profile.metamagic_category else {
        if required_options > 0 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-metamagic-category",
                message: format!(
                    "magic profile for `{}` grants Metamagic options but has no choice category",
                    profile.class_id
                ),
                path: None,
            });
        }
        return;
    };

    let Some(category) = catalog
        .creation_categories
        .iter()
        .find(|category| &category.id == category_id)
    else {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.missing-metamagic-category",
            message: format!(
                "magic profile for `{}` references missing Metamagic category `{category_id}`",
                profile.class_id
            ),
            path: None,
        });
        return;
    };

    if category.kind != CharacterChoiceKind::Metamagic {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-metamagic-category",
            message: format!(
                "category `{category_id}` used by `{}` must have kind Metamagic",
                profile.class_id
            ),
            path: None,
        });
    }
    let unique_options = category.options.iter().collect::<BTreeSet<_>>();
    if unique_options.len() != category.options.len() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.duplicate-metamagic-option",
            message: format!("category `{category_id}` repeats a Metamagic option"),
            path: None,
        });
    }
    if unique_options.len() < usize::from(required_options) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.insufficient-metamagic-options",
            message: format!(
                "category `{category_id}` has fewer options than `{}` can learn",
                profile.class_id
            ),
            path: None,
        });
    }
}

pub(super) fn validate_metamagic_option_metadata(
    catalog: &RulesetCatalog,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for option in &catalog.options {
        let is_metamagic = catalog.creation_categories.iter().any(|category| {
            category.id == option.category && category.kind == CharacterChoiceKind::Metamagic
        });
        match (&option.metamagic, is_metamagic) {
            (None, true) => diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-metamagic-rules",
                message: format!(
                    "Metamagic option `{}` has no typed cost and compatibility rules",
                    option.id
                ),
                path: None,
            }),
            (Some(_), false) => diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.unexpected-metamagic-rules",
                message: format!(
                    "non-Metamagic option `{}` defines Metamagic rules",
                    option.id
                ),
                path: None,
            }),
            (Some(rules), true) => {
                if matches!(rules.cost, MetamagicPointCost::Fixed(0)) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-metamagic-cost",
                        message: format!(
                            "Metamagic option `{}` must cost at least one Sorcery Point",
                            option.id
                        ),
                        path: None,
                    });
                }

                for transformation in &rules.transformations {
                    match transformation {
                        MetamagicTransformation::DoubleConditionDuration {
                            minimum_rounds,
                            maximum_rounds,
                        } if *minimum_rounds == 0 || maximum_rounds < minimum_rounds => {
                            diagnostics.push(Diagnostic {
                                severity: Severity::Error,
                                code: "ruleset.invalid-metamagic-transformation",
                                message: format!(
                                    "Metamagic option `{}` has an invalid condition-duration range",
                                    option.id
                                ),
                                path: None,
                            });
                        }
                        MetamagicTransformation::DoubleConditionDuration { .. }
                        | MetamagicTransformation::DisadvantageOnFirstSavingThrow
                        | MetamagicTransformation::QuickenedSpell => {}
                    }
                }

                let mut seen = BTreeSet::new();
                for compatible_id in &rules.compatible_with {
                    let compatible_option = catalog
                        .options
                        .iter()
                        .find(|candidate| &candidate.id == compatible_id);
                    if compatible_id == &option.id
                        || !seen.insert(compatible_id)
                        || !compatible_option.is_some_and(|candidate| {
                            candidate.category == option.category && candidate.metamagic.is_some()
                        })
                    {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "ruleset.invalid-metamagic-compatibility",
                            message: format!(
                                "Metamagic option `{}` has a duplicate, self, or non-matching compatibility reference `{compatible_id}`",
                                option.id
                            ),
                            path: None,
                        });
                    }
                }
            }
            (None, false) => {}
        }
    }
}

pub(super) fn validate_short_rest_slot_recovery(
    profile: &ClassMagicProfile,
    catalog: &RulesetCatalog,
    maximum_class_level: u8,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(recovery) = &profile.short_rest_slot_recovery else {
        return;
    };
    let resource_valid = catalog.resources.iter().any(|resource| {
        resource.id == recovery.resource
            && resource.maximum == RuleFormula::Constant(1)
            && matches!(resource.recovery.as_deref(), Some("long-rest" | "daily"))
    });
    let budget_valid = !matches!(
        recovery.budget,
        storyforge_core::SlotRecoveryBudget::Fixed(0)
    );
    if !resource_valid
        || !budget_valid
        || recovery.minimum_class_level == 0
        || recovery.minimum_class_level > maximum_class_level
        || recovery.maximum_slot_level == 0
        || recovery.maximum_slot_level > profile.maximum_spell_level
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-short-rest-slot-recovery",
            message: format!(
                "magic profile for `{}` has an invalid short-rest slot recovery",
                profile.class_id
            ),
            path: None,
        });
    }
}

pub(super) fn validate_class_magic_progression(
    profile: &ClassMagicProfile,
    maximum_class_level: u8,
    catalog: &RulesetCatalog,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if profile.class_progression.is_empty() {
        return;
    }

    let mut levels = BTreeSet::new();
    let mut previous: Option<&ClassMagicProgression> = None;
    let mut invalid = !profile.slot_progression.is_empty();
    for progression in &profile.class_progression {
        invalid |= progression.class_level == 0
            || progression.class_level > maximum_class_level
            || !levels.insert(progression.class_level)
            || !(1..=10).contains(&progression.proficiency_bonus)
            || (progression.class_level == 1 && progression.spell_replacements_on_level_up != 0)
            || progression
                .slot_maxima
                .iter()
                .enumerate()
                .any(|(index, slots)| {
                    *slots > 0 && index >= usize::from(profile.maximum_spell_level)
                });

        validate_level_up_choice_grants(profile, progression, catalog, diagnostics);
        validate_level_up_feature_grants(profile, progression, catalog, diagnostics);

        if let Some(previous) = previous {
            let exchangeable_spells = u16::from(previous.spells_known)
                + if profile.allow_cantrip_replacements {
                    u16::from(previous.cantrips_known)
                } else {
                    0
                };
            invalid |= progression.class_level <= previous.class_level
                || u16::from(progression.spell_replacements_on_level_up) > exchangeable_spells
                || progression.proficiency_bonus < previous.proficiency_bonus
                || progression.cantrips_known < previous.cantrips_known
                || progression.spells_known < previous.spells_known
                || progression.sorcery_points < previous.sorcery_points
                || progression.metamagic_options < previous.metamagic_options
                || progression
                    .slot_maxima
                    .iter()
                    .zip(previous.slot_maxima)
                    .any(|(current, old)| *current < old);
        }
        previous = Some(progression);
    }

    if invalid {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-class-magic-progression",
            message: format!(
                "magic profile for `{}` has conflicting, invalid, or decreasing class progression data",
                profile.class_id
            ),
            path: None,
        });
    }

    let complete = levels.len() == usize::from(maximum_class_level)
        && (1..=maximum_class_level).all(|level| levels.contains(&level));
    if !complete {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.incomplete-class-magic-progression",
            message: format!(
                "magic profile for `{}` must define one progression row for every class level from 1 through {maximum_class_level}",
                profile.class_id
            ),
            path: None,
        });
    }
}

fn validate_level_up_feature_grants(
    profile: &ClassMagicProfile,
    progression: &ClassMagicProgression,
    catalog: &RulesetCatalog,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let known_features = catalog
        .features
        .iter()
        .map(|feature| feature.id.as_str())
        .collect::<BTreeSet<_>>();
    let mut grants = BTreeSet::new();
    for feature in &progression.feature_grants {
        if !known_features.contains(feature.as_str()) || !grants.insert(feature.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-class-feature-grant",
                message: format!(
                    "magic profile for `{}` has a missing or duplicate feature grant `{feature}` at class level {}",
                    profile.class_id, progression.class_level
                ),
                path: None,
            });
        }
    }
}

fn validate_level_up_choice_grants(
    profile: &ClassMagicProfile,
    progression: &ClassMagicProgression,
    catalog: &RulesetCatalog,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let abilities = catalog
        .abilities
        .iter()
        .map(|ability| ability.id.as_str())
        .collect::<BTreeSet<_>>();
    let options = catalog
        .options
        .iter()
        .map(|option| option.id.as_str())
        .collect::<BTreeSet<_>>();
    let features = catalog
        .features
        .iter()
        .map(|feature| feature.id.as_str())
        .collect::<BTreeSet<_>>();
    let skills = catalog
        .skills
        .iter()
        .map(|skill| skill.id.as_str())
        .collect::<BTreeSet<_>>();
    let tools = catalog
        .items
        .iter()
        .filter(|item| item.kind == storyforge_core::ItemKind::Tool)
        .map(|item| item.id.as_str())
        .collect::<BTreeSet<_>>();
    let mut choice_categories = BTreeSet::new();
    for grant in &progression.feature_choices {
        validate_level_up_choice_predicates(
            grant,
            &abilities,
            &options,
            &features,
            &skills,
            &tools,
            diagnostics,
        );
        if !choice_categories.insert(grant.category.as_str()) || !valid_level_up_choice_shape(grant)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-class-feature-choice",
                message: format!(
                    "magic profile for `{}` has an invalid feature-choice grant at class level {}",
                    profile.class_id, progression.class_level
                ),
                path: None,
            });
            continue;
        }
        let Some(category) = catalog
            .creation_categories
            .iter()
            .find(|category| category.id == grant.category)
        else {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-class-feature-choice-category",
                message: format!(
                    "magic profile for `{}` grants a missing feature-choice category `{}`",
                    profile.class_id, grant.category
                ),
                path: None,
            });
            continue;
        };
        let option_count = category.options.iter().collect::<BTreeSet<_>>().len();
        if category.kind == CharacterChoiceKind::Metamagic
            || usize::from(grant.maximum) > option_count
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-class-feature-choice",
                message: format!(
                    "magic profile for `{}` has an invalid feature-choice category `{}` at class level {}",
                    profile.class_id, grant.category, progression.class_level
                ),
                path: None,
            });
        }
        validate_replaceable_choice_category(
            grant,
            category,
            catalog,
            profile,
            progression,
            diagnostics,
        );
        validate_level_up_spell_choice(profile, grant, category, catalog, diagnostics);
    }
}

fn validate_level_up_choice_predicates(
    grant: &LevelUpChoiceGrant,
    abilities: &BTreeSet<&str>,
    options: &BTreeSet<&str>,
    features: &BTreeSet<&str>,
    skills: &BTreeSet<&str>,
    tools: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    validate_predicates(
        &grant.prerequisites,
        abilities,
        options,
        features,
        skills,
        tools,
        diagnostics,
    );
    if let Some(required_when) = &grant.required_when {
        validate_predicates(
            std::slice::from_ref(required_when),
            abilities,
            options,
            features,
            skills,
            tools,
            diagnostics,
        );
    }
}

fn valid_level_up_choice_shape(grant: &LevelUpChoiceGrant) -> bool {
    grant.minimum <= grant.maximum
        && grant.maximum != 0
        && (!grant.replace_existing
            || (grant.minimum == 0 && grant.maximum == 1 && grant.spell_level.is_none()))
}

fn validate_level_up_spell_choice(
    profile: &ClassMagicProfile,
    grant: &LevelUpChoiceGrant,
    category: &CreationCategoryDefinition,
    catalog: &RulesetCatalog,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(spell_level) = grant.spell_level else {
        return;
    };
    let spells_match = category.kind == CharacterChoiceKind::Spell
        && (1..=9).contains(&spell_level)
        && category.options.iter().all(|option_id| {
            catalog
                .spells
                .iter()
                .any(|spell| spell.id == *option_id && spell.level == spell_level)
        });
    if !spells_match {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-class-spell-choice",
            message: format!(
                "magic profile for `{}` grants spell choices from `{}` that do not all reference level-{spell_level} spells",
                profile.class_id, grant.category
            ),
            path: None,
        });
    }
}
