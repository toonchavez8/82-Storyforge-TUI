//! Validates magic profiles and bonus spell grants against the catalog.

use super::{
    BTreeSet, BonusSpellSourceKind, Diagnostic, LoadedRuleset, PreparedSpellCapacity, RuleFormula,
    Severity, formula_uses_sorcery_points, unique_ids, validate_class_magic_progression,
    validate_formula, validate_metamagic_category, validate_short_rest_slot_recovery,
};

#[derive(Clone, Copy)]
pub(super) struct References<'a> {
    pub(super) abilities: &'a BTreeSet<&'a str>,
    pub(super) options: &'a BTreeSet<&'a str>,
    pub(super) features: &'a BTreeSet<&'a str>,
    pub(super) classes: &'a BTreeSet<&'a str>,
    pub(super) magic_profile_classes: &'a BTreeSet<&'a str>,
    pub(super) derived: &'a BTreeSet<&'a str>,
    pub(super) spells: &'a BTreeSet<&'a str>,
}

#[expect(
    clippy::too_many_lines,
    reason = "profile diagnostics follow the authored catalog order"
)]
pub(super) fn validate(
    ruleset: &LoadedRuleset,
    references: References<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let References {
        abilities: ability_ids,
        options: option_ids,
        features: feature_ids,
        classes: class_ids,
        magic_profile_classes: magic_profile_class_ids,
        derived: derived_ids,
        spells: spell_ids,
    } = references;
    let _magic_profile_ids = unique_ids(
        ruleset
            .catalog
            .magic_profiles
            .iter()
            .map(|profile| &profile.class_id),
        "class magic profile",
        diagnostics,
    );
    let mut spell_grant_sources = class_ids.clone();
    spell_grant_sources.extend(option_ids.iter().copied());
    spell_grant_sources.extend(feature_ids.iter().copied());
    for profile in &ruleset.catalog.magic_profiles {
        if !class_ids.contains(profile.class_id.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-magic-profile-class",
                message: format!(
                    "magic profile references missing class `{}`",
                    profile.class_id
                ),
                path: None,
            });
        }
        if profile.maximum_spell_level > 9 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-magic-maximum-level",
                message: format!(
                    "magic profile for `{}` exceeds spell level 9",
                    profile.class_id
                ),
                path: None,
            });
        }
        validate_short_rest_slot_recovery(
            profile,
            &ruleset.catalog,
            ruleset.manifest.capabilities.maximum_level,
            diagnostics,
        );
        if let Some(level) = profile.short_rest_prepared_exchange_minimum_level
            && (level == 0
                || level > ruleset.manifest.capabilities.maximum_level
                || !matches!(
                    profile.preparation,
                    storyforge_core::SpellPreparation::Prepared { .. }
                )
                || !profile
                    .class_progression
                    .iter()
                    .any(|row| row.class_level == level))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-short-rest-spell-exchange",
                message: format!(
                    "magic profile for `{}` has an invalid short-rest spell exchange level",
                    profile.class_id
                ),
                path: None,
            });
        }
        if let Some(capacity) = &profile.preparation_capacity {
            let valid = matches!(
                profile.preparation,
                storyforge_core::SpellPreparation::Prepared { .. }
            );
            if !valid {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-preparation-capacity",
                    message: format!(
                        "magic profile for `{}` configures capacity without preparing spells",
                        profile.class_id
                    ),
                    path: None,
                });
            }
            match capacity {
                PreparedSpellCapacity::Formula(formula) => {
                    validate_formula(
                        formula,
                        ability_ids,
                        class_ids,
                        magic_profile_class_ids,
                        derived_ids,
                        diagnostics,
                    );
                    if matches!(formula, RuleFormula::Constant(value) if !(1..=255).contains(value))
                    {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "ruleset.invalid-preparation-capacity",
                            message: format!("magic profile for `{}` has a nonpositive or excessive preparation capacity", profile.class_id),
                            path: None,
                        });
                    }
                }
                PreparedSpellCapacity::ClassLevelTable(table) => {
                    if table.len() != usize::from(ruleset.manifest.capabilities.maximum_level)
                        || table.contains(&0)
                    {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "ruleset.invalid-preparation-capacity",
                            message: format!("magic profile for `{}` must define a positive preparation capacity for every class level", profile.class_id),
                            path: None,
                        });
                    }
                }
            }
        }
        if let Some(flexible) = &profile.flexible_casting {
            if flexible.minimum_class_level == 0
                || !profile.class_progression.iter().any(|row| {
                    row.class_level == flexible.minimum_class_level && row.sorcery_points > 0
                })
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-flexible-casting-unlock",
                    message: format!(
                        "Flexible Casting for `{}` must unlock at a class level with Sorcery Points",
                        profile.class_id
                    ),
                    path: None,
                });
            }
            if flexible.create_slot_costs.is_empty() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.empty-flexible-casting-costs",
                    message: format!(
                        "Flexible Casting for `{}` must define at least one slot cost",
                        profile.class_id
                    ),
                    path: None,
                });
            }
            for (slot_level, points) in &flexible.create_slot_costs {
                if *slot_level == 0 || *slot_level > profile.maximum_spell_level || *points == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-flexible-casting-cost",
                        message: format!(
                            "Flexible Casting for `{}` has invalid level {slot_level} or point cost {points}",
                            profile.class_id
                        ),
                        path: None,
                    });
                }
            }
            let sorcery_resources = ruleset
                .catalog
                .resources
                .iter()
                .filter(|resource| {
                    formula_uses_sorcery_points(&resource.maximum, &profile.class_id)
                })
                .count();
            if sorcery_resources != 1 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.flexible-casting-resource-count",
                    message: format!(
                        "Flexible Casting for `{}` requires exactly one Sorcery Point resource; found {sorcery_resources}",
                        profile.class_id
                    ),
                    path: None,
                });
            }
        }
        if let Some(fierce) = &profile.fierce_spell {
            if fierce.minimum_class_level == 0
                || !profile.class_progression.iter().any(|row| {
                    row.class_level == fierce.minimum_class_level && row.sorcery_points > 0
                })
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-fierce-spell-unlock",
                    message: format!(
                        "Fierce Spell for `{}` must unlock at a class level with Sorcery Points",
                        profile.class_id
                    ),
                    path: None,
                });
            }
            if fierce.maximum_level_increase == 0
                || fierce.maximum_level_increase > profile.maximum_spell_level
                || fierce.sorcery_points_per_level == 0
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-fierce-spell-cost",
                    message: format!(
                        "Fierce Spell for `{}` must define a positive level limit, per-level cost, and supported spell level",
                        profile.class_id
                    ),
                    path: None,
                });
            }
            let sorcery_resources = ruleset
                .catalog
                .resources
                .iter()
                .filter(|resource| {
                    formula_uses_sorcery_points(&resource.maximum, &profile.class_id)
                })
                .count();
            if sorcery_resources != 1 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.fierce-spell-resource-count",
                    message: format!(
                        "Fierce Spell for `{}` requires exactly one Sorcery Point resource; found {sorcery_resources}",
                        profile.class_id
                    ),
                    path: None,
                });
            }
        }
        if let Some(resistant) = &profile.resistant_spell {
            if resistant.minimum_class_level == 0
                || !profile.class_progression.iter().any(|row| {
                    row.class_level == resistant.minimum_class_level && row.sorcery_points > 0
                })
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-resistant-spell-unlock",
                    message: format!(
                        "Resistant Spell for `{}` must unlock at a class level with Sorcery Points",
                        profile.class_id
                    ),
                    path: None,
                });
            }
            if resistant.sorcery_points_per_level == 0 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-resistant-spell-cost",
                    message: format!(
                        "Resistant Spell for `{}` must define a positive per-level cost",
                        profile.class_id
                    ),
                    path: None,
                });
            }
            let sorcery_resources = ruleset
                .catalog
                .resources
                .iter()
                .filter(|resource| {
                    formula_uses_sorcery_points(&resource.maximum, &profile.class_id)
                })
                .count();
            if sorcery_resources != 1 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.resistant-spell-resource-count",
                    message: format!(
                        "Resistant Spell for `{}` requires exactly one Sorcery Point resource; found {sorcery_resources}",
                        profile.class_id
                    ),
                    path: None,
                });
            }
        }

        let mut grant_sources = BTreeSet::new();
        for grant in &profile.spell_grants {
            if !grant_sources.insert(grant.source.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.duplicate-magic-grant-source",
                    message: format!(
                        "magic profile for `{}` repeats grant source `{}`",
                        profile.class_id, grant.source
                    ),
                    path: None,
                });
            }
            if !spell_grant_sources.contains(grant.source.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-magic-grant-source",
                    message: format!(
                        "magic profile for `{}` references missing grant source `{}`",
                        profile.class_id, grant.source
                    ),
                    path: None,
                });
            }
            if grant.spells.is_empty() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.empty-magic-grant",
                    message: format!(
                        "magic profile for `{}` has an empty grant from `{}`",
                        profile.class_id, grant.source
                    ),
                    path: None,
                });
            }
            let mut granted_spells = BTreeSet::new();
            for spell in &grant.spells {
                if !granted_spells.insert(spell.as_str()) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.duplicate-magic-grant-spell",
                        message: format!(
                            "magic profile for `{}` repeats spell `{spell}` in grant `{}`",
                            profile.class_id, grant.source
                        ),
                        path: None,
                    });
                }
                if !spell_ids.contains(spell.as_str()) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.missing-magic-grant-spell",
                        message: format!(
                            "magic profile for `{}` grants missing spell `{spell}`",
                            profile.class_id
                        ),
                        path: None,
                    });
                }
            }
        }

        let mut progression_levels = BTreeSet::new();
        for progression in &profile.slot_progression {
            if progression.class_level == 0
                || progression.class_level > ruleset.manifest.capabilities.maximum_level
                || !progression_levels.insert(progression.class_level)
                || progression.maxima.iter().enumerate().any(|(index, slots)| {
                    *slots > 0 && index >= usize::from(profile.maximum_spell_level)
                })
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-magic-slot-progression",
                    message: format!(
                        "magic profile for `{}` has an invalid slot progression at class level {}",
                        profile.class_id, progression.class_level
                    ),
                    path: None,
                });
            }
        }
        validate_class_magic_progression(
            profile,
            ruleset.manifest.capabilities.maximum_level,
            &ruleset.catalog,
            diagnostics,
        );
        validate_metamagic_category(profile, &ruleset.catalog, diagnostics);
    }
    let mut bonus_grant_keys = BTreeSet::new();
    for grant in &ruleset.catalog.bonus_spell_grants {
        let source_kind = match grant.source_kind {
            BonusSpellSourceKind::Selection => "selection",
            BonusSpellSourceKind::Feature => "feature",
        };
        let source_exists = match grant.source_kind {
            BonusSpellSourceKind::Selection => option_ids.contains(grant.source.as_str()),
            BonusSpellSourceKind::Feature => feature_ids.contains(grant.source.as_str()),
        };
        if !source_exists {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-bonus-spell-source",
                message: format!(
                    "bonus spell grant references missing {source_kind} `{}`",
                    grant.source
                ),
                path: None,
            });
        }
        if grant.slot_level.is_some_and(|slot_level| slot_level > 9) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-bonus-spell-slot-level",
                message: format!(
                    "bonus spell grant from `{}` has unsupported slot level {}",
                    grant.source,
                    grant.slot_level.unwrap_or_default()
                ),
                path: None,
            });
        }
        if !bonus_grant_keys.insert((grant.source.as_str(), source_kind, grant.slot_level)) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.duplicate-bonus-spell-grant",
                message: format!(
                    "bonus spell source `{}` repeats slot-level grant {:?}",
                    grant.source, grant.slot_level
                ),
                path: None,
            });
        }
        if grant.spells.is_empty() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.empty-bonus-spell-grant",
                message: format!("bonus spell grant from `{}` has no spells", grant.source),
                path: None,
            });
        }
        let mut spells_in_grant = BTreeSet::new();
        for spell_id in &grant.spells {
            if !spells_in_grant.insert(spell_id.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.duplicate-bonus-spell",
                    message: format!(
                        "bonus spell grant from `{}` repeats spell `{spell_id}`",
                        grant.source
                    ),
                    path: None,
                });
            }
            let Some(spell) = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id == *spell_id)
            else {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-bonus-spell",
                    message: format!(
                        "bonus spell grant from `{}` references missing spell `{spell_id}`",
                        grant.source
                    ),
                    path: None,
                });
                continue;
            };
            if grant
                .slot_level
                .is_some_and(|slot_level| spell.level != slot_level)
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.bonus-spell-level-mismatch",
                    message: format!(
                        "bonus spell `{spell_id}` has level {}, but its grant requires slot level {}",
                        spell.level, grant.slot_level.unwrap_or_default()
                    ),
                    path: None,
                });
            }
        }
    }
}
