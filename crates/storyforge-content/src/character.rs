use std::collections::BTreeSet;

use storyforge_core::{CharacterAggregate, ProficiencyDomain, derive_character};

use crate::{Diagnostic, LoadedRuleset, Severity};

/// Validates an imported or exported generic character against one ruleset.
///
/// The validator reports every discoverable issue in one pass. It deliberately
/// does not mutate the aggregate or fill in omitted values.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "character validation keeps cross-field diagnostics in one auditable pass"
)]
pub fn validate_character(
    character: &CharacterAggregate,
    ruleset: &LoadedRuleset,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    if character.ruleset_id != ruleset.manifest.id {
        diagnostics.push(error(
            "character.ruleset-mismatch",
            format!(
                "character uses ruleset `{}`, expected `{}`",
                character.ruleset_id, ruleset.manifest.id
            ),
        ));
    }
    if !character.ruleset_fingerprint.is_empty()
        && character.ruleset_fingerprint != ruleset.fingerprint
    {
        diagnostics.push(error(
            "character.ruleset-fingerprint-mismatch",
            "character ruleset fingerprint does not match the loaded ruleset".to_owned(),
        ));
    }
    if character.identity.name.trim().is_empty() {
        diagnostics.push(error(
            "character.empty-name",
            "character name must not be empty".to_owned(),
        ));
    }
    if character.total_level() > ruleset.manifest.capabilities.maximum_level {
        diagnostics.push(error(
            "character.maximum-level",
            format!(
                "character level {} exceeds ruleset maximum {}",
                character.total_level(),
                ruleset.manifest.capabilities.maximum_level
            ),
        ));
    }
    if !ruleset.manifest.capabilities.multiclass && character.classes.len() > 1 {
        diagnostics.push(error(
            "character.multiclass-disabled",
            "character has multiple classes but this ruleset disables multiclassing".to_owned(),
        ));
    }

    let ability_ids = ruleset
        .catalog
        .abilities
        .iter()
        .map(|ability| ability.id.clone())
        .collect::<BTreeSet<_>>();
    for ability in &ruleset.catalog.abilities {
        match character.abilities.get(&ability.id) {
            Some(score) if (*score < ability.minimum) || (*score > ability.maximum) => {
                diagnostics.push(error(
                    "character.ability-out-of-range",
                    format!(
                        "ability `{}` has score {score} outside its legal range",
                        ability.id
                    ),
                ));
            }
            None => diagnostics.push(error(
                "character.missing-ability",
                format!("character is missing ability `{}`", ability.id),
            )),
            _ => {}
        }
    }
    for ability in character.abilities.keys() {
        if !ability_ids.contains(ability) {
            diagnostics.push(error(
                "character.unknown-ability",
                format!("character references unknown ability `{ability}`"),
            ));
        }
    }

    for category in &ruleset.catalog.creation_categories {
        let selected = character.selections.get(&category.id);
        let count = selected.map_or(0, Vec::len);
        let active = category.prerequisites.iter().all(|rule| character.satisfies(rule))
            && ruleset.catalog.creation_steps.iter()
                .find(|step| matches!(&step.kind, storyforge_core::CreationStepKind::Category(id) if id == &category.id))
                .is_none_or(|step| step.prerequisites.iter().all(|rule| character.satisfies(rule)));
        let minimum = if active {
            category.creation_minimum.unwrap_or(category.minimum)
        } else {
            0
        };
        if count < usize::from(minimum) || count > usize::from(category.maximum) {
            diagnostics.push(error(
                "character.invalid-choice-count",
                format!(
                    "category `{}` has {count} selections, expected {}..={}",
                    category.id, minimum, category.maximum
                ),
            ));
        }
        if let Some(selected) = selected {
            for option_id in selected {
                if !category.options.contains(option_id) {
                    diagnostics.push(error(
                        "character.option-not-in-category",
                        format!(
                            "option `{option_id}` is not allowed in category `{}`",
                            category.id
                        ),
                    ));
                }
            }
        }
    }

    for class in &character.classes {
        if class.level == 0 {
            diagnostics.push(error(
                "character.zero-class-level",
                format!("class `{}` has zero levels", class.class_id),
            ));
        }
        if let Some(definition) = ruleset
            .catalog
            .classes
            .iter()
            .find(|candidate| candidate.id == class.class_id)
        {
            if definition.hit_die != class.hit_die {
                diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    code: "character.hit-die-differs",
                    message: format!(
                        "class `{}` stores d{} but the ruleset defines d{}",
                        class.class_id, class.hit_die, definition.hit_die
                    ),
                    path: None,
                });
            }
        } else {
            diagnostics.push(error(
                "character.unknown-class",
                format!("character references unknown class `{}`", class.class_id),
            ));
        }
    }

    validate_proficiencies(character, ruleset, &mut diagnostics);
    for (resource_id, resource) in &character.resources {
        if !ruleset
            .catalog
            .resources
            .iter()
            .any(|definition| &definition.id == resource_id)
        {
            diagnostics.push(error(
                "character.unknown-resource",
                format!("character references unknown resource `{resource_id}`"),
            ));
        }
        if resource.current < 0 || resource.current > resource.maximum || resource.maximum < 0 {
            diagnostics.push(error(
                "character.invalid-resource-value",
                format!("resource `{resource_id}` has invalid current or maximum values"),
            ));
        }
    }

    if let Err(source) = derive_character(character, &ruleset.catalog) {
        diagnostics.push(error("character.derivation-failed", source.to_string()));
    }
    diagnostics
}

fn validate_proficiencies(
    character: &CharacterAggregate,
    ruleset: &LoadedRuleset,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let valid_skills = ruleset
        .catalog
        .skills
        .iter()
        .map(|skill| &skill.id)
        .collect::<BTreeSet<_>>();
    let valid_abilities = ruleset
        .catalog
        .abilities
        .iter()
        .map(|ability| &ability.id)
        .collect::<BTreeSet<_>>();
    for (domain, ids) in &character.proficiencies {
        for id in ids {
            let known = match domain {
                ProficiencyDomain::Skill => valid_skills.contains(id),
                ProficiencyDomain::SavingThrow => valid_abilities.contains(id),
                _ => true,
            };
            if !known {
                diagnostics.push(error(
                    "character.unknown-proficiency",
                    format!("{domain:?} proficiency references unknown ID `{id}`"),
                ));
            }
        }
    }
}

fn error(code: &'static str, message: String) -> Diagnostic {
    Diagnostic {
        severity: Severity::Error,
        code,
        message,
        path: None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use storyforge_core::ContentId;

    use super::validate_character;
    use crate::load_ruleset;

    fn id(value: &str) -> ContentId {
        ContentId::new(value).expect("test ID should be valid")
    }

    #[test]
    fn valid_generic_character_passes_ruleset_validation() {
        let ruleset = load_ruleset(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../rulesets/dnd-5e-2014-srd")
                .as_path(),
        )
        .expect("bundled ruleset should load");
        let abilities = ruleset
            .catalog
            .abilities
            .iter()
            .map(|ability| (ability.id.clone(), 10))
            .collect();
        let mut draft = storyforge_core::CharacterCreationState::new(42);
        for category in &ruleset.catalog.creation_categories {
            if ruleset.catalog.creation_steps.iter().any(|step| {
                matches!(&step.kind, storyforge_core::CreationStepKind::Category(id) if id == &category.id)
                    && !storyforge_core::creation_step_is_available(
                        &draft, step, &ruleset.catalog.options, &ruleset.catalog.features,
                    )
            }) {
                continue;
            }
            draft.draft.selections.insert(
                category.id.clone(),
                category
                    .options
                    .iter()
                    .take(usize::from(category.minimum))
                    .cloned()
                    .collect(),
            );
        }
        let selections = draft.draft.selections;
        let character = storyforge_core::CharacterAggregate::from_configured_selections(
            ruleset.manifest.id.clone(),
            ruleset.fingerprint.clone(),
            storyforge_core::CharacterIdentity {
                name: "Ada".to_owned(),
                pronouns: "she/her".to_owned(),
            },
            abilities,
            selections,
            &ruleset.catalog,
            &ruleset.manifest.capabilities,
        )
        .expect("the configured character should be valid");

        assert_eq!(validate_character(&character, &ruleset), Vec::new());
    }

    #[test]
    fn invalid_generic_character_reports_multiple_diagnostics() {
        let ruleset = load_ruleset(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../rulesets/dnd-5e-2014-srd")
                .as_path(),
        )
        .expect("bundled ruleset should load");
        let mut character = storyforge_core::CharacterAggregate::new(
            ruleset.manifest.id.clone(),
            ruleset.fingerprint.clone(),
        );
        character.abilities.insert(id("core.ability.strength"), 30);
        character.abilities.insert(id("unknown.ability"), 10);

        let diagnostics = validate_character(&character, &ruleset);
        assert!(diagnostics.len() >= 3);
        assert!(
            diagnostics
                .iter()
                .any(|item| item.code == "character.empty-name")
        );
        assert!(
            diagnostics
                .iter()
                .any(|item| item.code == "character.ability-out-of-range")
        );
        assert!(
            diagnostics
                .iter()
                .any(|item| item.code == "character.missing-ability")
        );
    }
}
