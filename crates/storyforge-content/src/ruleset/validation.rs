//! Ordered cross-catalog validation for a loaded ruleset.

use super::{
    AtomicEffect, BTreeSet, CharacterChoiceKind, ContentId, Diagnostic, InventoryRules,
    LoadedRuleset, RULESET_SCHEMA_VERSION, RollMode, Severity, character_catalog, conditions,
    magic_profiles, spells, unique_ids, valid_exhaustion_profile, validate_formula,
    validate_magic_item_identifications, validate_metamagic_option_metadata, validate_predicates,
};

pub(super) fn missing_reference(label: &str, id: &ContentId, diagnostics: &mut Vec<Diagnostic>) {
    diagnostics.push(Diagnostic {
        severity: Severity::Error,
        code: "ruleset.missing-reference",
        message: format!("{label} references missing ID `{id}`"),
        path: None,
    });
}

fn valid_travel_check_modifiers(
    rules: &storyforge_core::TravelPaceRules,
    skills: &BTreeSet<&str>,
) -> bool {
    let mut seen = BTreeSet::new();
    rules.check_modifiers.iter().all(|modifier| {
        modifier.mode != RollMode::Normal
            && !modifier.skills.is_empty()
            && modifier.skills.iter().all(|skill| {
                skills.contains(skill.as_str())
                    && seen.insert((modifier.pace, modifier.ability, skill.as_str()))
            })
    })
}

/// Validates a loaded ruleset and returns every discovered issue.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "ruleset validation keeps cross-reference diagnostics in one auditable pass"
)]
pub(super) fn validate(ruleset: &LoadedRuleset) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let path = Some(ruleset.root.join("ruleset.ron"));
    if ruleset.manifest.schema_version != RULESET_SCHEMA_VERSION {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.unsupported-schema",
            message: format!(
                "ruleset schema {} is not supported",
                ruleset.manifest.schema_version
            ),
            path: path.clone(),
        });
    }
    if ruleset.catalog.aging_year_days == Some(0) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-aging-year",
            message: "a natural year must contain at least one day".into(),
            path: Some(ruleset.root.join("catalog.ron")),
        });
    }
    if ruleset.manifest.capabilities.maximum_level == 0 {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-maximum-level",
            message: "maximum character level must be greater than zero".to_owned(),
            path: path.clone(),
        });
    }
    if ruleset.manifest.capabilities.attunement_limit == Some(0) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-attunement-limit",
            message: "attunement capacity must be greater than zero when configured".to_owned(),
            path,
        });
    }
    if ruleset
        .catalog
        .cover
        .as_ref()
        .is_some_and(|profile| !profile.is_valid())
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-cover-profile",
            message: "cover bonuses must be between 1 and 10, with three-quarters cover greater than partial cover".to_owned(),
            path: Some(ruleset.root.join("catalog.ron")),
        });
    }
    if ruleset
        .catalog
        .exhaustion
        .as_ref()
        .is_some_and(|profile| !valid_exhaustion_profile(profile))
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-exhaustion-profile",
            message: "exhaustion levels, recovery, and penalties must fit the configured profile."
                .to_owned(),
            path: Some(ruleset.root.join("catalog.ron")),
        });
    }
    if ruleset.catalog.exhaustion.is_none()
        && ruleset.catalog.features.iter().any(|feature| {
            feature
                .effects
                .iter()
                .any(|effect| matches!(effect, AtomicEffect::LunarRecovery { .. }))
        })
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.missing-lunar-exhaustion-profile",
            message: "lunar recovery requires an exhaustion profile".to_owned(),
            path: Some(ruleset.root.join("catalog.ron")),
        });
    }
    let experience = &ruleset.catalog.experience;
    if !experience.thresholds.is_empty()
        && (experience.thresholds.first() != Some(&0)
            || experience.thresholds.len()
                != usize::from(ruleset.manifest.capabilities.maximum_level)
            || experience
                .thresholds
                .windows(2)
                .any(|pair| pair[0] >= pair[1]))
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-experience-thresholds",
            message:
                "XP thresholds must start at zero and rise strictly for every character level."
                    .to_owned(),
            path: None,
        });
    }
    for (reward, amount) in &experience.awards {
        if *amount == 0 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-experience-award",
                message: format!("XP reward `{reward}` must grant a positive amount."),
                path: None,
            });
        }
    }

    let ability_ids = unique_ids(
        ruleset.catalog.abilities.iter().map(|ability| &ability.id),
        "ability",
        &mut diagnostics,
    );
    if let Some(carrying) = &ruleset.catalog.carrying {
        if !ability_ids.contains(carrying.strength_ability.as_str())
            || carrying.pounds_per_strength == 0
            || carrying.push_drag_lift_multiplier == 0
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-carrying-rules",
                message: "carrying rules require a known ability and positive multipliers"
                    .to_owned(),
                path: Some(ruleset.root.join("catalog.ron")),
            });
        }
    } else if ruleset.catalog.features.iter().any(|feature| {
        feature
            .effects
            .iter()
            .any(|effect| matches!(effect, AtomicEffect::IncreaseCarryingSize(_)))
    }) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.missing-carrying-rules",
            message: "carrying size features require carrying rules".to_owned(),
            path: Some(ruleset.root.join("catalog.ron")),
        });
    }
    for ability in &ruleset.catalog.abilities {
        if ability.minimum > ability.maximum || ability.abbreviation.trim().is_empty() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-ability",
                message: format!(
                    "ability `{}` has invalid bounds or abbreviation",
                    ability.id
                ),
                path: None,
            });
        }
    }

    let tool_ids = ruleset
        .catalog
        .items
        .iter()
        .filter(|item| item.kind == storyforge_core::ItemKind::Tool)
        .map(|item| item.id.as_str())
        .collect::<BTreeSet<_>>();
    let skill_ids = unique_ids(
        ruleset.catalog.skills.iter().map(|skill| &skill.id),
        "skill",
        &mut diagnostics,
    );
    if let Some(pace) = &ruleset.catalog.travel_pace {
        if !skill_ids.contains(pace.perception_skill.as_str())
            || !(1..=100).contains(&pace.fast_time_percent)
            || !(100..=400).contains(&pace.slow_time_percent)
            || pace.fast_passive_penalty > 20
            || (pace.fast_passive_penalty == 0 && pace.check_modifiers.is_empty())
            || !valid_travel_check_modifiers(pace, &skill_ids)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-travel-pace",
                message: "travel pace requires known skills, valid time percentages, and a passive penalty or unique skill modifiers".into(),
                path: Some(ruleset.root.join("catalog.ron")),
            });
        }
    } else if ruleset.catalog.features.iter().any(|feature| {
        feature
            .effects
            .iter()
            .any(|effect| matches!(effect, AtomicEffect::IgnoreFastTravelPassivePenalty))
    }) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.missing-travel-pace",
            message: "fast-travel features require travel pace rules".into(),
            path: Some(ruleset.root.join("catalog.ron")),
        });
    }
    for skill in &ruleset.catalog.skills {
        if !ability_ids.contains(skill.ability.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-skill-ability",
                message: format!(
                    "skill `{}` references missing ability `{}`",
                    skill.id, skill.ability
                ),
                path: None,
            });
        }
    }

    let category_ids = unique_ids(
        ruleset
            .catalog
            .creation_categories
            .iter()
            .map(|category| &category.id),
        "creation category",
        &mut diagnostics,
    );
    let option_ids = unique_ids(
        ruleset.catalog.options.iter().map(|option| &option.id),
        "character option",
        &mut diagnostics,
    );
    let metamagic_option_ids = ruleset
        .catalog
        .options
        .iter()
        .filter(|option| option.metamagic.is_some())
        .map(|option| option.id.as_str())
        .collect::<BTreeSet<_>>();
    validate_metamagic_option_metadata(&ruleset.catalog, &mut diagnostics);
    let item_ids = unique_ids(
        ruleset.catalog.items.iter().map(|item| &item.id),
        "inventory item",
        &mut diagnostics,
    );
    if !ruleset.catalog.inventory_weights_half_pounds.is_empty() {
        let weights = &ruleset.catalog.inventory_weights_half_pounds;
        let missing = ruleset
            .catalog
            .items
            .iter()
            .any(|item| item.inventory.is_some() && !weights.contains_key(&item.id));
        let unknown = weights.keys().any(|id| {
            !ruleset
                .catalog
                .items
                .iter()
                .any(|item| item.id == *id && item.inventory.is_some())
        });
        if ruleset.catalog.carrying.is_none() || missing || unknown {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-inventory-weights",
                message: "inventory weights require carrying rules and one weight for every inventory item".to_owned(),
                path: Some(ruleset.root.join("catalog.ron")),
            });
        }
    }
    let mut inventory_rules =
        InventoryRules::with_attunement_limit(ruleset.manifest.capabilities.attunement_limit)
            .unwrap_or_default();
    for item in &ruleset.catalog.items {
        if let Some(requirement) = &item.armor_strength_requirement
            && (item.armor_proficiency.is_none()
                || item.inventory.as_ref().is_none_or(|profile| {
                    profile.stack_limit.is_some()
                        || profile.equipment_slot != Some(storyforge_core::EquipmentSlot::Robe)
                })
                || requirement.minimum_score <= 0
                || requirement.speed_penalty_feet == 0
                || !ruleset.catalog.abilities.iter().any(|ability| {
                    ability.id == requirement.ability
                        && (ability.minimum..=ability.maximum).contains(&requirement.minimum_score)
                }))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-armor-strength-requirement",
                message: format!("item `{}` needs armor proficiency, a valid ability score, and a positive speed penalty", item.id),
                path: None,
            });
        }
        if let Some(skill) = &item.equipped_skill_disadvantage
            && (item
                .inventory
                .as_ref()
                .is_none_or(|profile| profile.equipment_slot.is_none())
                || !ruleset
                    .catalog
                    .skills
                    .iter()
                    .any(|definition| definition.id == *skill))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-equipped-skill-disadvantage",
                message: format!("item `{}` needs an equipment slot and a known skill for its check disadvantage", item.id),
                path: None,
            });
        }
        if item.armor_proficiency.is_some()
            && !item.inventory.as_ref().is_some_and(|profile| {
                profile.stack_limit.is_none()
                    && matches!(
                        profile.equipment_slot,
                        Some(
                            storyforge_core::EquipmentSlot::Robe
                                | storyforge_core::EquipmentSlot::Shield
                        )
                    )
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-armor-proficiency-profile",
                message: format!(
                    "item `{}` needs a unique armor or shield slot for an armor proficiency",
                    item.id
                ),
                path: None,
            });
        }
        if item.title.trim().is_empty() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-item",
                message: format!("inventory item `{}` must have a title", item.id),
                path: None,
            });
        }
        if let Some(inventory_profile) = &item.inventory
            && let Err(error) = inventory_rules.insert(item.id.clone(), inventory_profile.clone())
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-item-inventory",
                message: format!("inventory item `{}`: {error}", item.id),
                path: None,
            });
        }
        if !item.use_effects.is_empty()
            && (!item.is_single_dose()
                || item.use_effects.values().any(|effect| !effect.is_valid()))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-item-use",
                message: format!(
                    "item `{}` requires a unique consumable profile and valid use effects",
                    item.id
                ),
                path: None,
            });
        }
        let occupies_weapon_slot = item.inventory.as_ref().is_some_and(|profile| {
            profile.stack_limit.is_none()
                && profile.equipment_slot == Some(storyforge_core::EquipmentSlot::Weapon)
        });
        if occupies_weapon_slot != item.weapon_profile.is_some()
            || item.weapon_profile.as_ref().is_some_and(|profile| {
                profile.reach_feet == 0
                    || profile.thrown_range.is_some_and(|range| {
                        range.normal_feet == 0 || range.long_feet < range.normal_feet
                    })
                    || (profile.light && profile.two_handed)
                    || profile
                        .normal_range_feet
                        .is_some_and(|range| range == 0 || range > profile.reach_feet)
                    || profile.damage_dice.is_empty()
                    || profile
                        .damage_dice
                        .iter()
                        .any(|die| die.count == 0 || die.sides == 0)
                    || profile.versatile_damage_dice.as_ref().is_some_and(|dice| {
                        profile.two_handed
                            || profile.normal_range_feet.is_some()
                            || dice.is_empty()
                            || dice.iter().any(|die| die.count == 0 || die.sides == 0)
                    })
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-item-weapon-profile",
                message: format!(
                    "item `{}` must pair a valid weapon profile with a unique Weapon-slot inventory profile",
                    item.id
                ),
                path: None,
            });
        }
        if !item.modifiers.is_empty()
            && !item.inventory.as_ref().is_some_and(|profile| {
                profile.stack_limit.is_none() && profile.equipment_slot.is_some()
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-item-modifier-profile",
                message: format!(
                    "item `{}` has equipment modifiers but no unique equipment profile",
                    item.id
                ),
                path: None,
            });
        }
        if item.use_effects.values().any(|effect| {
            effect.timed_condition.as_ref().is_some_and(|timed| {
                ruleset.catalog.conditions.iter().any(|condition| {
                    condition.id == timed.condition
                        && condition
                            .tags
                            .contains(&storyforge_core::ConditionTag::UntilDispelled)
                })
            })
        }) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.nonfinite-item-condition",
                message: format!(
                    "item `{}` requires a condition with a finite duration",
                    item.id
                ),
                path: None,
            });
        }
    }
    unique_ids(
        ruleset.catalog.creation_steps.iter().map(|step| &step.id),
        "creation step",
        &mut diagnostics,
    );
    let feature_ids = unique_ids(
        ruleset.catalog.features.iter().map(|feature| &feature.id),
        "feature",
        &mut diagnostics,
    );
    let equipment_tags = ruleset
        .catalog
        .items
        .iter()
        .filter(|item| {
            item.inventory.as_ref().is_some_and(|profile| {
                profile.stack_limit.is_none() && profile.equipment_slot.is_some()
            })
        })
        .flat_map(|item| item.tags.iter().cloned())
        .collect::<BTreeSet<_>>();
    for item in &ruleset.catalog.items {
        if let Some(profile) = &item.inventory {
            for tag in &profile.incompatible_equipment_tags {
                if !equipment_tags.contains(tag) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.unknown-equipment-compatibility-tag",
                        message: format!(
                            "item `{}` has an equipment compatibility rule for tag `{tag}`, but no equippable item declares it",
                            item.id
                        ),
                        path: None,
                    });
                }
            }
            validate_predicates(
                &profile.equipment_requirements,
                &ability_ids,
                &option_ids,
                &feature_ids,
                &skill_ids,
                &tool_ids,
                &mut diagnostics,
            );
            validate_predicates(
                &profile.attunement_requirements,
                &ability_ids,
                &option_ids,
                &feature_ids,
                &skill_ids,
                &tool_ids,
                &mut diagnostics,
            );
        }
    }
    let resource_ids = unique_ids(
        ruleset
            .catalog
            .resources
            .iter()
            .map(|resource| &resource.id),
        "resource",
        &mut diagnostics,
    );
    let class_ids = unique_ids(
        ruleset.catalog.classes.iter().map(|class| &class.id),
        "class",
        &mut diagnostics,
    );
    let magic_profile_class_ids = ruleset
        .catalog
        .magic_profiles
        .iter()
        .map(|profile| profile.class_id.as_str())
        .collect::<BTreeSet<_>>();
    let derived_ids = unique_ids(
        ruleset.catalog.derived.iter().map(|derived| &derived.id),
        "derived value",
        &mut diagnostics,
    );
    let shared_derived_ids = [
        "core.derived.proficiency_bonus",
        "core.derived.armor_class",
        "core.derived.initiative",
        "core.derived.speed",
        "core.derived.max_hit_points",
        "core.derived.spell_attack_bonus",
        "core.derived.spell_save_dc",
    ]
    .into_iter()
    .collect::<BTreeSet<_>>();
    let mut formula_derived_ids = derived_ids.clone();
    formula_derived_ids.extend(shared_derived_ids.iter().copied());
    let mut equipment_modifier_targets = ability_ids.clone();
    equipment_modifier_targets.extend(skill_ids.iter().copied());
    equipment_modifier_targets.extend(derived_ids.iter().copied());
    equipment_modifier_targets.extend(shared_derived_ids.iter().copied());
    for item in &ruleset.catalog.items {
        for (target, formulas) in &item.modifiers {
            if !equipment_modifier_targets.contains(target.as_str()) {
                missing_reference("equipment modifier target", target, &mut diagnostics);
            }
            if formulas.is_empty() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.empty-item-modifier",
                    message: format!("item `{}` modifier `{target}` has no formulas", item.id),
                    path: None,
                });
            }
            for formula in formulas {
                validate_formula(
                    formula,
                    &ability_ids,
                    &class_ids,
                    &magic_profile_class_ids,
                    &formula_derived_ids,
                    &mut diagnostics,
                );
            }
        }
    }
    let spell_ids = unique_ids(
        ruleset.catalog.spells.iter().map(|spell| &spell.id),
        "spell",
        &mut diagnostics,
    );
    validate_magic_item_identifications(&ruleset.catalog, &mut diagnostics);
    let condition_tags = ruleset
        .catalog
        .conditions
        .iter()
        .flat_map(|condition| condition.tags.iter().copied())
        .collect::<BTreeSet<_>>();
    for option in &ruleset.catalog.options {
        for effect in &option.effects {
            if let AtomicEffect::GrantAtWillSpellCast {
                spell,
                requires_action,
                exchange_on_long_rest,
                ..
            } = effect
            {
                let definition = ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|entry| &entry.id == spell);
                let spell_choice = ruleset.catalog.creation_categories.iter().any(|category| {
                    category.id == option.category && category.kind == CharacterChoiceKind::Spell
                });
                if !spell_choice
                    || &option.id != spell
                    || (*exchange_on_long_rest
                        && (option.effects.len() != 1
                            || !option.features.is_empty()
                            || !option.values.is_empty()))
                    || !definition.is_some_and(|entry| {
                        entry.level > 0
                            && (!requires_action
                                || (entry.casting.time
                                    == storyforge_core::SpellCastingTime::Action
                                    && entry.casting.reaction_trigger.is_none()))
                    })
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-at-will-spell",
                        message: format!(
                            "option `{}` must identify an eligible leveled spell choice",
                            option.id
                        ),
                        path: None,
                    });
                }
            }
            let AtomicEffect::GrantFreeSpellCast {
                resource,
                cast_level,
                always_prepared,
            } = effect
            else {
                continue;
            };
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id == option.id);
            let spell_choice = ruleset.catalog.creation_categories.iter().any(|category| {
                category.id == option.category && category.kind == CharacterChoiceKind::Spell
            });
            let rest_recovery = ruleset
                .catalog
                .resources
                .iter()
                .find(|definition| definition.id == *resource)
                .and_then(|definition| definition.recovery.as_deref())
                .is_some_and(|recovery| {
                    matches!(recovery, "short-rest" | "long-rest" | "short-or-long-rest")
                });
            if !spell_choice
                || !spell.is_some_and(|spell| {
                    spell.level > 0
                        && *cast_level >= spell.level
                        && *cast_level <= 9
                        && (!always_prepared || *cast_level == spell.level)
                })
                || !rest_recovery
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-free-spell-cast",
                    message: format!(
                        "option `{}` must be a leveled spell choice with a valid cast level and rest-recovering resource",
                        option.id
                    ),
                    path: None,
                });
            }
        }
    }
    let condition_ids = unique_ids(
        ruleset
            .catalog
            .conditions
            .iter()
            .map(|condition| &condition.id),
        "condition",
        &mut diagnostics,
    );
    for item in &ruleset.catalog.items {
        if item.use_effects.values().any(|effect| {
            effect
                .removes_magical_condition
                .as_ref()
                .is_some_and(|condition| !condition_ids.contains(condition.as_str()))
                || effect.timed_condition.as_ref().is_some_and(|timed| {
                    !condition_ids.contains(timed.condition.as_str())
                        || timed
                            .temporary_indifference_condition
                            .as_ref()
                            .is_some_and(|condition| !condition_ids.contains(condition.as_str()))
                })
        }) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.unknown-item-condition",
                message: format!("item `{}` refers to an unknown condition", item.id),
                path: None,
            });
        }
    }
    let rest_recovery_resource_ids = ruleset
        .catalog
        .resources
        .iter()
        .filter(|resource| {
            matches!(
                resource.recovery.as_deref(),
                Some("long-rest" | "short-or-long-rest")
            )
        })
        .map(|resource| resource.id.as_str())
        .collect::<BTreeSet<_>>();
    conditions::validate(
        ruleset,
        &ability_ids,
        &skill_ids,
        &condition_ids,
        &mut diagnostics,
    );
    spells::validate(
        ruleset,
        &ability_ids,
        &feature_ids,
        &condition_tags,
        &condition_ids,
        &mut diagnostics,
    );
    magic_profiles::validate(
        ruleset,
        magic_profiles::References {
            abilities: &ability_ids,
            options: &option_ids,
            features: &feature_ids,
            classes: &class_ids,
            magic_profile_classes: &magic_profile_class_ids,
            derived: &derived_ids,
            spells: &spell_ids,
        },
        &mut diagnostics,
    );
    character_catalog::validate(
        ruleset,
        character_catalog::References {
            abilities: &ability_ids,
            tools: &tool_ids,
            skills: &skill_ids,
            categories: &category_ids,
            options: &option_ids,
            metamagic_options: &metamagic_option_ids,
            items: &item_ids,
            features: &feature_ids,
            resources: &resource_ids,
            classes: &class_ids,
            magic_profile_classes: &magic_profile_class_ids,
            derived: &derived_ids,
            spells: &spell_ids,
            conditions: &condition_ids,
            rest_recovery_resources: &rest_recovery_resource_ids,
            condition_tags: &condition_tags,
        },
        &mut diagnostics,
    );
    let mut field_ids = BTreeSet::new();
    for section in &ruleset.sheet.sections {
        for field in &section.fields {
            if !field_ids.insert(field.id.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.duplicate-sheet-field",
                    message: format!("sheet repeats field ID `{}`", field.id),
                    path: None,
                });
            }
            if field.source.trim().is_empty() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.empty-sheet-source",
                    message: format!("sheet field `{}` has no source", field.id),
                    path: None,
                });
            }
        }
    }

    diagnostics
}
