//! Ruleset-configured creation choices and prerequisites.

use super::commands::rejected;
use super::{
    CharacterCreationState, CharacterOptionDefinition, CharacterProblem, ContentId,
    CreationCatalog, CreationCategoryDefinition, CreationCommand, CreationEvent, CreationStage,
    CreationStepDefinition, CreationStepKind, RulePredicate, RulesetCatalog,
    ability_adjustment_grants, apply_creation_events, handle_creation_command,
};

/// Applies campaign catalog membership checks to an otherwise valid command.
#[must_use]
pub fn handle_creation_command_with_catalog(
    creation: &CharacterCreationState,
    command: &CreationCommand,
    catalog: CreationCatalog<'_>,
) -> Vec<CreationEvent> {
    if !catalog.steps.is_empty() && creation.stage == CreationStage::Configured {
        return handle_configured_command(creation, command, catalog);
    }

    let events = handle_creation_command(creation, command);
    if events
        .iter()
        .any(|event| matches!(event, CreationEvent::CreationRejected { .. }))
    {
        return events;
    }

    let invalid = match command {
        CreationCommand::ChooseBackground { background } => {
            (!catalog.backgrounds.contains(background)).then_some("background")
        }
        CreationCommand::ChooseCastingStyle { style } => {
            (!catalog.casting_styles.contains(style)).then_some("casting style")
        }
        CreationCommand::ChooseStudyInterest { interest } => {
            (!catalog.study_interests.contains(interest)).then_some("field of study")
        }
        CreationCommand::ChooseAffiliation { affiliation } => {
            (!catalog.affiliations.contains(affiliation)).then_some("affiliation")
        }
        CreationCommand::ChooseEquipmentPackage { package } => {
            (!catalog.equipment_packages.contains(package)).then_some("equipment package")
        }
        CreationCommand::InspectCompanion { companion }
        | CreationCommand::ChooseCompanion { companion } => {
            (!catalog.companions.contains(companion)).then_some("companion")
        }
        CreationCommand::RegisterWandCandidates { candidates } => candidates
            .iter()
            .find(|candidate| !catalog.wands.contains(candidate))
            .map(|_| "wand candidate"),
        CreationCommand::ChooseWand { wand } => (!catalog.wands.contains(wand)).then_some("wand"),
        CreationCommand::AddTrait { trait_id } | CreationCommand::RemoveTrait { trait_id } => {
            (!catalog.traits.contains(trait_id)).then_some("trait")
        }
        _ => None,
    };

    invalid.map_or(events, |kind| {
        rejected(format!("That {kind} is not in the active catalog."))
    })
}

/// Handles one command while a ruleset-configured creation step is active.
#[expect(
    clippy::too_many_lines,
    reason = "configured creation dispatch keeps each serializable command explicit"
)]
fn handle_configured_command(
    creation: &CharacterCreationState,
    command: &CreationCommand,
    catalog: CreationCatalog<'_>,
) -> Vec<CreationEvent> {
    let Some(step) = catalog.steps.get(creation.configured_step) else {
        return rejected("The active creation step is not in the ruleset catalog.");
    };
    if !creation_step_is_available(creation, step, catalog.options, catalog.features) {
        return rejected("This creation step's prerequisites are not satisfied.");
    }

    match command {
        CreationCommand::ChooseConfiguredOption { category, option } => {
            let Some(definition) = configured_category(step, catalog.categories) else {
                return rejected("This creation step does not accept a ruleset option.");
            };
            if &definition.id != category || !definition.options.contains(option) {
                return rejected("That option is not part of the active creation step.");
            }
            if !definition.prerequisites.iter().all(|predicate| {
                creation_predicate_matches(creation, predicate, catalog.options, catalog.features)
            }) {
                return rejected("This choice category's prerequisites are not satisfied.");
            }
            let Some(option_definition) = catalog
                .options
                .iter()
                .find(|candidate| &candidate.id == option && candidate.category == *category)
            else {
                return rejected("That option is not defined by the active ruleset.");
            };
            if !creation_option_prerequisites_match(
                creation,
                option_definition,
                catalog.options,
                catalog.features,
            ) {
                return rejected("That option's prerequisites are not satisfied.");
            }
            let selected = creation
                .draft
                .selections
                .get(category)
                .cloned()
                .unwrap_or_default();
            if selected.contains(option) {
                return rejected("That option is already selected.");
            }
            let mut events = Vec::new();
            let maximum = definition.creation_maximum.unwrap_or(definition.maximum);
            if maximum == 1 {
                events.extend(selected.into_iter().map(|option| {
                    CreationEvent::ConfiguredOptionRemoved {
                        category: category.clone(),
                        option,
                    }
                }));
            } else if selected.len() >= usize::from(maximum) {
                return rejected(format!(
                    "Choose no more than {} options for {}.",
                    maximum, definition.title
                ));
            }
            events.push(CreationEvent::ConfiguredOptionSelected {
                category: category.clone(),
                option: option.clone(),
            });
            events.extend(invalid_option_removal_events(creation, &events, catalog));
            events
        }
        CreationCommand::ChooseAbilityAdjustment { source, ability } => {
            if !matches!(step.kind, CreationStepKind::AbilityAdjustments) {
                return rejected("Ability increases are not available during this step.");
            }
            let rules_catalog = RulesetCatalog {
                abilities: catalog.abilities.to_vec(),
                features: catalog.features.to_vec(),
                options: catalog.options.to_vec(),
                ..RulesetCatalog::default()
            };
            let Some(grant) = ability_adjustment_grants(&creation.draft.selections, &rules_catalog)
                .into_iter()
                .find(|grant| grant.source == *source)
            else {
                return rejected("That ability-increase grant is not active.");
            };
            if !catalog
                .abilities
                .iter()
                .any(|candidate| &candidate.id == ability)
            {
                return rejected("That ability is not defined by the active ruleset.");
            }
            if !grant.allowed_abilities.is_empty() && !grant.allowed_abilities.contains(ability) {
                return rejected("That ability is not eligible for this increase.");
            }
            let selected = creation
                .draft
                .ability_adjustments
                .get(source)
                .cloned()
                .unwrap_or_default();
            if selected.len() >= usize::from(grant.count) {
                return rejected("All increases from that grant are already assigned.");
            }
            vec![CreationEvent::AbilityAdjustmentChosen {
                source: source.clone(),
                ability: ability.clone(),
            }]
        }
        CreationCommand::RemoveAbilityAdjustment { source, ability } => {
            if !matches!(step.kind, CreationStepKind::AbilityAdjustments) {
                return rejected("Ability increases are not available during this step.");
            }
            let Some(selected) = creation.draft.ability_adjustments.get(source) else {
                return rejected("That ability increase has not been assigned.");
            };
            if !selected.contains(ability) {
                return rejected("That ability increase has not been assigned.");
            }
            vec![CreationEvent::AbilityAdjustmentRemoved {
                source: source.clone(),
                ability: ability.clone(),
            }]
        }
        CreationCommand::RemoveConfiguredOption { category, option } => {
            let Some(definition) = configured_category(step, catalog.categories) else {
                return rejected("This creation step does not accept a ruleset option.");
            };
            if &definition.id != category
                || !creation
                    .draft
                    .selections
                    .get(category)
                    .is_some_and(|selected| selected.contains(option))
            {
                return rejected("That option is not selected in the active creation step.");
            }
            let mut events = vec![CreationEvent::ConfiguredOptionRemoved {
                category: category.clone(),
                option: option.clone(),
            }];
            events.extend(invalid_option_removal_events(creation, &events, catalog));
            events
        }
        CreationCommand::AdvanceStage => {
            if let Some(reason) = configured_step_problem(creation, step, catalog) {
                return rejected(reason);
            }
            let Some(next) = ((creation.configured_step + 1)..catalog.steps.len()).find(|index| {
                creation_step_is_available(
                    creation,
                    &catalog.steps[*index],
                    catalog.options,
                    catalog.features,
                )
            }) else {
                return rejected("Already at the final configured step.");
            };
            vec![CreationEvent::ConfiguredStepChanged { index: next }]
        }
        CreationCommand::GoBack => {
            let Some(previous) = (0..creation.configured_step).rev().find(|index| {
                creation_step_is_available(
                    creation,
                    &catalog.steps[*index],
                    catalog.options,
                    catalog.features,
                )
            }) else {
                return rejected("Already at the first configured step.");
            };
            vec![CreationEvent::ConfiguredStepChanged { index: previous }]
        }
        CreationCommand::Confirm | CreationCommand::ConfirmCharacter => {
            if !matches!(step.kind, CreationStepKind::Review) {
                return rejected("Character can only be confirmed from the review step.");
            }
            let problems = configured_creation_problems(creation, catalog);
            if problems.is_empty() {
                vec![if matches!(command, CreationCommand::ConfirmCharacter) {
                    CreationEvent::CharacterCreated
                } else {
                    CreationEvent::CreationConfirmed
                }]
            } else {
                rejected(format!(
                    "{} required choices are still missing.",
                    problems.len()
                ))
            }
        }
        _ => {
            let mut adapted = creation.clone();
            adapted.stage = match step.kind {
                CreationStepKind::Identity => CreationStage::Identity,
                CreationStepKind::AbilityScores => CreationStage::AbilityScores,
                CreationStepKind::Review
                | CreationStepKind::Category(_)
                | CreationStepKind::AbilityAdjustments => {
                    return rejected("That action is not available in this creation step.");
                }
            };
            handle_creation_command(&adapted, command)
        }
    }
}

/// Evaluates one ruleset prerequisite against a character-creation draft.
#[must_use]
pub fn creation_predicate_matches(
    creation: &CharacterCreationState,
    predicate: &RulePredicate,
    options: &[CharacterOptionDefinition],
    features: &[crate::FeatureDefinition],
) -> bool {
    creation_predicate_matches_excluding(creation, predicate, options, features, None)
}

fn creation_predicate_matches_excluding(
    creation: &CharacterCreationState,
    predicate: &RulePredicate,
    options: &[CharacterOptionDefinition],
    features: &[crate::FeatureDefinition],
    excluded_option: Option<&ContentId>,
) -> bool {
    match predicate {
        RulePredicate::HasOption(option) => creation
            .draft
            .selections
            .values()
            .flatten()
            .any(|selected| selected == option && excluded_option != Some(selected)),
        RulePredicate::MinimumAbility { ability, score } => creation
            .draft
            .ability_scores
            .as_ref()
            .and_then(|scores| match ability.as_str() {
                "core.ability.strength" => Some(scores.strength),
                "core.ability.dexterity" => Some(scores.dexterity),
                "core.ability.constitution" => Some(scores.constitution),
                "core.ability.intelligence" => Some(scores.intelligence),
                "core.ability.wisdom" => Some(scores.wisdom),
                "core.ability.charisma" => Some(scores.charisma),
                _ => None,
            })
            .is_some_and(|value| i16::from(value) >= *score),
        RulePredicate::MinimumLevel(level) => *level <= 1,
        RulePredicate::HasFeature(feature) => creation
            .draft
            .selections
            .values()
            .flatten()
            .filter_map(|selected| {
                (excluded_option != Some(selected))
                    .then(|| options.iter().find(|option| &option.id == selected))
                    .flatten()
            })
            .any(|option| {
                option.features.contains(feature)
                    || option.effects.iter().any(|effect| {
                        matches!(effect, crate::AtomicEffect::GrantFeature(granted) if granted == feature)
                    })
            }),
        RulePredicate::HasSkillProficiency(id)
        | RulePredicate::HasToolProficiency(id)
        | RulePredicate::HasArmorProficiency(id)
        | RulePredicate::HasLanguageProficiency(id) => {
            let domain = match predicate {
                RulePredicate::HasSkillProficiency(_) => crate::ProficiencyDomain::Skill,
                RulePredicate::HasToolProficiency(_) => crate::ProficiencyDomain::Tool,
                RulePredicate::HasArmorProficiency(_) => crate::ProficiencyDomain::Armor,
                _ => crate::ProficiencyDomain::Language,
            };
            creation.draft.selections.values().flatten()
                .filter(|selected| excluded_option != Some(*selected))
                .filter_map(|selected| options.iter().find(|option| &option.id == selected))
                .any(|option| option_grants_proficiency(option, domain, id, features))
        }
        RulePredicate::All(predicates) => predicates
            .iter()
            .all(|predicate| {
                creation_predicate_matches_excluding(
                    creation,
                    predicate,
                    options,
                    features,
                    excluded_option,
                )
            }),
        RulePredicate::Any(predicates) => predicates
            .iter()
            .any(|predicate| {
                creation_predicate_matches_excluding(
                    creation,
                    predicate,
                    options,
                    features,
                    excluded_option,
                )
            }),
        RulePredicate::Not(predicate) => {
            !creation_predicate_matches_excluding(
                creation,
                predicate,
                options,
                features,
                excluded_option,
            )
        }
    }
}

/// Evaluates an option's prerequisites without treating its own effects as prior choices.
///
/// A selected option may grant the very proficiency that its prerequisite says
/// must not already be present. Excluding that option while evaluating its own
/// prerequisites keeps it valid while still checking every other selection.
#[must_use]
pub fn creation_option_prerequisites_match(
    creation: &CharacterCreationState,
    option: &CharacterOptionDefinition,
    options: &[CharacterOptionDefinition],
    features: &[crate::FeatureDefinition],
) -> bool {
    option.prerequisites.iter().all(|predicate| {
        creation_predicate_matches_excluding(
            creation,
            predicate,
            options,
            features,
            Some(&option.id),
        )
    })
}

/// Returns whether a configured creation step applies to the current draft.
#[must_use]
pub fn creation_step_is_available(
    creation: &CharacterCreationState,
    step: &CreationStepDefinition,
    options: &[CharacterOptionDefinition],
    features: &[crate::FeatureDefinition],
) -> bool {
    step.prerequisites
        .iter()
        .all(|predicate| creation_predicate_matches(creation, predicate, options, features))
}

fn invalid_option_removal_events(
    creation: &CharacterCreationState,
    planned_events: &[CreationEvent],
    catalog: CreationCatalog<'_>,
) -> Vec<CreationEvent> {
    let mut simulated = creation.clone();
    apply_creation_events(&mut simulated, planned_events);
    let mut removals = Vec::new();

    loop {
        let invalid = simulated
            .draft
            .selections
            .iter()
            .flat_map(|(category, selected)| {
                let step_available = catalog
                    .steps
                    .iter()
                    .find(|step| matches!(&step.kind, CreationStepKind::Category(id) if id == category))
                    .is_none_or(|step| creation_step_is_available(&simulated, step, catalog.options, catalog.features));
                let simulated = &simulated;
                selected.iter().filter_map(move |selected_id| {
                    let option = catalog.options.iter().find(|option| &option.id == selected_id)?;
                    (!step_available || !creation_option_prerequisites_match(simulated, option, catalog.options, catalog.features))
                        .then(|| CreationEvent::ConfiguredOptionRemoved {
                            category: category.clone(),
                            option: selected_id.clone(),
                        })
                })
            })
            .collect::<Vec<_>>();
        if invalid.is_empty() {
            break;
        }
        apply_creation_events(&mut simulated, &invalid);
        removals.extend(invalid);
    }
    removals
}

fn option_grants_proficiency(
    option: &CharacterOptionDefinition,
    domain: crate::ProficiencyDomain,
    id: &ContentId,
    features: &[crate::FeatureDefinition],
) -> bool {
    let grants = |effect: &crate::AtomicEffect| {
        matches!(
            effect,
            crate::AtomicEffect::GrantProficiency { domain: granted, id: proficiency }
                if *granted == domain && proficiency == id
        )
    };
    option.effects.iter().any(grants)
        || option
            .features
            .iter()
            .chain(option.effects.iter().filter_map(|effect| match effect {
                crate::AtomicEffect::GrantFeature(feature) => Some(feature),
                _ => None,
            }))
            .filter_map(|id| features.iter().find(|feature| &feature.id == id))
            .any(|feature| feature.effects.iter().any(grants))
}

fn configured_category<'a>(
    step: &CreationStepDefinition,
    categories: &'a [CreationCategoryDefinition],
) -> Option<&'a CreationCategoryDefinition> {
    let CreationStepKind::Category(category_id) = &step.kind else {
        return None;
    };
    categories
        .iter()
        .find(|category| category.id == *category_id)
}

fn configured_step_problem(
    creation: &CharacterCreationState,
    step: &CreationStepDefinition,
    catalog: CreationCatalog<'_>,
) -> Option<String> {
    if !creation_step_is_available(creation, step, catalog.options, catalog.features) {
        return None;
    }
    match &step.kind {
        CreationStepKind::Category(_) => {
            let category = configured_category(step, catalog.categories)?;
            let count = creation
                .draft
                .selections
                .get(&category.id)
                .map_or(0, Vec::len);
            let minimum = category.creation_minimum.unwrap_or(category.minimum);
            let maximum = category.creation_maximum.unwrap_or(category.maximum);
            (!(usize::from(minimum)..=usize::from(maximum)).contains(&count)).then(|| {
                format!(
                    "Choose between {} and {} options for {} before continuing.",
                    minimum, maximum, category.title
                )
            })
        }
        CreationStepKind::Identity if creation.draft.name.trim().is_empty() => {
            Some("Enter a name before continuing.".to_owned())
        }
        CreationStepKind::Identity if creation.draft.pronouns.trim().is_empty() => {
            Some("Choose pronouns before continuing.".to_owned())
        }
        CreationStepKind::AbilityScores if creation.draft.ability_scores.is_none() => {
            Some("Confirm your ability scores before continuing.".to_owned())
        }
        CreationStepKind::AbilityAdjustments => ability_adjustment_grants(
            &creation.draft.selections,
            &RulesetCatalog {
                abilities: catalog.abilities.to_vec(),
                features: catalog.features.to_vec(),
                options: catalog.options.to_vec(),
                ..RulesetCatalog::default()
            },
        )
        .into_iter()
        .find_map(|grant| {
            let count = creation
                .draft
                .ability_adjustments
                .get(&grant.source)
                .map_or(0, Vec::len);
            (count != usize::from(grant.count)).then(|| {
                format!(
                    "Assign {} ability increase(s) from {} before continuing.",
                    usize::from(grant.count).saturating_sub(count),
                    grant.source
                )
            })
        }),
        CreationStepKind::Identity | CreationStepKind::AbilityScores | CreationStepKind::Review => {
            None
        }
    }
}

/// Returns every missing value in a ruleset-configured creation flow.
#[must_use]
pub fn configured_creation_problems(
    creation: &CharacterCreationState,
    catalog: CreationCatalog<'_>,
) -> Vec<CharacterProblem> {
    let mut problems = catalog
        .steps
        .iter()
        .filter(|step| {
            creation_step_is_available(creation, step, catalog.options, catalog.features)
        })
        .filter_map(|step| configured_step_problem(creation, step, catalog))
        .map(|message| CharacterProblem::new("configured_step", message))
        .collect::<Vec<_>>();

    for (category, selected) in &creation.draft.selections {
        for selected_id in selected {
            let Some(option) = catalog
                .options
                .iter()
                .find(|option| &option.id == selected_id && &option.category == category)
            else {
                problems.push(CharacterProblem::new(
                    "configured_option",
                    format!("A selected option in {category} is no longer available."),
                ));
                continue;
            };
            if !creation_option_prerequisites_match(
                creation,
                option,
                catalog.options,
                catalog.features,
            ) {
                problems.push(CharacterProblem::new(
                    "configured_option",
                    format!(
                        "The selected option {} no longer meets its prerequisites.",
                        option.title
                    ),
                ));
            }
        }
    }
    problems
}
