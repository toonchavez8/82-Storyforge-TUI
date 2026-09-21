use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use storyforge_core::{
    AtomicEffect, CharacterSheetDefinition, ContentId, RuleFormula, RulePredicate, RulesEdition,
    RulesetCapabilities, RulesetCatalog,
};

use crate::{ContentError, Diagnostic, Severity, loader::fingerprint_sources};

/// Current on-disk ruleset-pack schema.
pub const RULESET_SCHEMA_VERSION: u32 = 1;

/// File references used by one ruleset pack.
#[derive(Debug, Clone, Deserialize)]
pub struct RulesetFiles {
    /// Atomic character rules and options.
    pub catalog: PathBuf,
    /// Dynamic character-sheet definition.
    pub sheet: PathBuf,
}

/// Metadata and capabilities declared by `ruleset.ron`.
#[derive(Debug, Clone, Deserialize)]
pub struct RulesetManifest {
    /// Version of the ruleset-pack schema.
    pub schema_version: u32,
    /// Stable namespaced ruleset identifier.
    pub id: ContentId,
    /// Human-readable ruleset name.
    pub name: String,
    /// Ruleset content version.
    pub version: String,
    /// Rules family and edition.
    pub edition: RulesEdition,
    /// Optional parent ruleset used by future inheritance support.
    #[serde(default)]
    pub extends: Option<ContentId>,
    /// Runtime capabilities.
    pub capabilities: RulesetCapabilities,
    /// Labels for shared concepts such as class, species, and subclass.
    #[serde(default)]
    pub terminology: BTreeMap<String, String>,
    /// Files loaded by this pack.
    pub files: RulesetFiles,
    /// Human-facing source citation. This is never loaded as executable data.
    #[serde(default)]
    pub source_reference: Option<String>,
}

/// A parsed, fingerprinted ruleset pack.
#[derive(Debug)]
pub struct LoadedRuleset {
    /// Ruleset root directory.
    pub root: PathBuf,
    /// Parsed pack manifest.
    pub manifest: RulesetManifest,
    /// Atomic rules catalog.
    pub catalog: RulesetCatalog,
    /// Dynamic character-sheet definition.
    pub sheet: CharacterSheetDefinition,
    /// SHA-256 fingerprint of all loaded ruleset files.
    pub fingerprint: String,
}

impl LoadedRuleset {
    /// Finds an ability by stable ID.
    #[must_use]
    pub fn ability(&self, id: &ContentId) -> Option<&storyforge_core::AbilityDefinition> {
        self.catalog
            .abilities
            .iter()
            .find(|ability| &ability.id == id)
    }

    /// Finds a skill by stable ID or case-insensitive import alias.
    #[must_use]
    pub fn skill(&self, value: &str) -> Option<&storyforge_core::SkillDefinition> {
        self.catalog.skills.iter().find(|skill| {
            skill.id.as_str() == value
                || skill.title.eq_ignore_ascii_case(value)
                || skill
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(value))
        })
    }
}

/// Loads one ruleset directory without applying campaign-specific policy.
///
/// # Errors
///
/// Returns a contextual content error when a required file cannot be read or
/// parsed.
pub fn load_ruleset(root: &Path) -> Result<LoadedRuleset, ContentError> {
    let manifest_path = root.join("ruleset.ron");
    let manifest_text =
        fs::read_to_string(&manifest_path).map_err(|source| ContentError::Read {
            path: manifest_path.clone(),
            source,
        })?;
    let manifest: RulesetManifest =
        ron::from_str(&manifest_text).map_err(|source| ContentError::RulesetManifest {
            path: manifest_path.clone(),
            source: Box::new(source),
        })?;

    let catalog_path = root.join(&manifest.files.catalog);
    let catalog = load_ruleset_data(&catalog_path)?;
    let sheet_path = root.join(&manifest.files.sheet);
    let sheet = load_ruleset_data(&sheet_path)?;
    let fingerprint = fingerprint_sources(root, &[manifest_path, catalog_path, sheet_path])?;

    Ok(LoadedRuleset {
        root: root.to_path_buf(),
        manifest,
        catalog,
        sheet,
        fingerprint,
    })
}

/// Validates a loaded ruleset and returns every discovered issue.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "ruleset validation keeps cross-reference diagnostics in one auditable pass"
)]
pub fn validate_ruleset(ruleset: &LoadedRuleset) -> Vec<Diagnostic> {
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
    if ruleset.manifest.capabilities.maximum_level == 0 {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-maximum-level",
            message: "maximum character level must be greater than zero".to_owned(),
            path,
        });
    }

    let ability_ids = unique_ids(
        ruleset.catalog.abilities.iter().map(|ability| &ability.id),
        "ability",
        &mut diagnostics,
    );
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

    let skill_ids = unique_ids(
        ruleset.catalog.skills.iter().map(|skill| &skill.id),
        "skill",
        &mut diagnostics,
    );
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
    let derived_ids = unique_ids(
        ruleset.catalog.derived.iter().map(|derived| &derived.id),
        "derived value",
        &mut diagnostics,
    );
    let spell_ids = unique_ids(
        ruleset.catalog.spells.iter().map(|spell| &spell.id),
        "spell",
        &mut diagnostics,
    );
    for class in &ruleset.catalog.classes {
        if class.hit_die < 2 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-class-hit-die",
                message: format!("class `{}` has an invalid hit die", class.id),
                path: None,
            });
        }
        validate_predicates(
            &class.prerequisites,
            &ability_ids,
            &option_ids,
            &feature_ids,
            &mut diagnostics,
        );
        validate_predicates(
            &class.multiclass_prerequisites,
            &ability_ids,
            &option_ids,
            &feature_ids,
            &mut diagnostics,
        );
    }

    for category in &ruleset.catalog.creation_categories {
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
            &ability_ids,
            &option_ids,
            &feature_ids,
            &mut diagnostics,
        );
        validate_effects(
            &option.effects,
            &ability_ids,
            &category_ids,
            &feature_ids,
            &resource_ids,
            &skill_ids,
            &spell_ids,
            &derived_ids,
            &mut diagnostics,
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
            &ability_ids,
            &option_ids,
            &feature_ids,
            &mut diagnostics,
        );
        validate_effects(
            &feature.effects,
            &ability_ids,
            &category_ids,
            &feature_ids,
            &resource_ids,
            &skill_ids,
            &spell_ids,
            &derived_ids,
            &mut diagnostics,
        );
    }
    for resource in &ruleset.catalog.resources {
        validate_formula(
            &resource.maximum,
            &ability_ids,
            &class_ids,
            &derived_ids,
            &mut diagnostics,
        );
    }
    for derived in &ruleset.catalog.derived {
        validate_formula(
            &derived.formula,
            &ability_ids,
            &class_ids,
            &derived_ids,
            &mut diagnostics,
        );
    }
    validate_derived_cycles(&ruleset.catalog.derived, &mut diagnostics);

    unique_ids(
        ruleset.sheet.sections.iter().map(|section| &section.id),
        "sheet section",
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

fn load_ruleset_data<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, ContentError> {
    let text = fs::read_to_string(path).map_err(|source| ContentError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    ron::from_str(&text).map_err(|source| ContentError::RulesetData {
        path: path.to_path_buf(),
        source: Box::new(source),
    })
}

fn unique_ids<'a>(
    ids: impl Iterator<Item = &'a ContentId>,
    label: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeSet<&'a str> {
    let mut unique = BTreeSet::new();
    for id in ids {
        if !unique.insert(id.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.duplicate-id",
                message: format!("{label} ID `{id}` appears more than once"),
                path: None,
            });
        }
    }
    unique
}

fn validate_predicates(
    predicates: &[RulePredicate],
    abilities: &BTreeSet<&str>,
    options: &BTreeSet<&str>,
    features: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for predicate in predicates {
        match predicate {
            RulePredicate::HasOption(id) if !options.contains(id.as_str()) => {
                missing_reference("predicate option", id, diagnostics);
            }
            RulePredicate::HasFeature(id) if !features.contains(id.as_str()) => {
                missing_reference("predicate feature", id, diagnostics);
            }
            RulePredicate::MinimumAbility { ability, .. }
                if !abilities.contains(ability.as_str()) =>
            {
                missing_reference("predicate ability", ability, diagnostics);
            }
            RulePredicate::All(children) | RulePredicate::Any(children) => {
                validate_predicates(children, abilities, options, features, diagnostics);
            }
            RulePredicate::Not(child) => validate_predicates(
                std::slice::from_ref(child),
                abilities,
                options,
                features,
                diagnostics,
            ),
            RulePredicate::HasOption(_)
            | RulePredicate::HasFeature(_)
            | RulePredicate::MinimumAbility { .. }
            | RulePredicate::MinimumLevel(_) => {}
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "effect validation passes each typed reference set explicitly"
)]
fn validate_effects(
    effects: &[AtomicEffect],
    abilities: &BTreeSet<&str>,
    categories: &BTreeSet<&str>,
    features: &BTreeSet<&str>,
    resources: &BTreeSet<&str>,
    skills: &BTreeSet<&str>,
    spells: &BTreeSet<&str>,
    derived: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for effect in effects {
        match effect {
            AtomicEffect::AdjustAbility { ability, .. }
            | AtomicEffect::SetCastingAbility(ability)
                if !abilities.contains(ability.as_str()) =>
            {
                missing_reference("effect ability", ability, diagnostics);
            }
            AtomicEffect::GrantFeature(feature) if !features.contains(feature.as_str()) => {
                missing_reference("effect feature", feature, diagnostics);
            }
            AtomicEffect::GrantResource { resource, maximum } => {
                if !resources.contains(resource.as_str()) {
                    missing_reference("effect resource", resource, diagnostics);
                }
                validate_formula(maximum, abilities, &BTreeSet::new(), derived, diagnostics);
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
                validate_formula(maximum, abilities, &BTreeSet::new(), derived, diagnostics);
            }
            AtomicEffect::GrantChoice { category, .. }
                if !categories.contains(category.as_str()) =>
            {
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
            AtomicEffect::AddModifier { value, .. } => {
                validate_formula(value, abilities, &BTreeSet::new(), derived, diagnostics);
            }
            AtomicEffect::SetHitDie { sides } if *sides < 2 => diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-hit-die",
                message: "hit die must have at least two sides".to_owned(),
                path: None,
            }),
            AtomicEffect::AdjustAbility { .. }
            | AtomicEffect::GrantProficiency { .. }
            | AtomicEffect::GrantFeature(_)
            | AtomicEffect::GrantChoice { .. }
            | AtomicEffect::GrantAbilityChoice { .. }
            | AtomicEffect::SetCastingAbility(_)
            | AtomicEffect::SetHitDie { .. }
            | AtomicEffect::LearnSpell(_) => {}
        }
    }
}

fn validate_formula(
    formula: &RuleFormula,
    abilities: &BTreeSet<&str>,
    classes: &BTreeSet<&str>,
    derived: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    match formula {
        RuleFormula::AbilityModifier(id) if !abilities.contains(id.as_str()) => {
            missing_reference("formula ability", id, diagnostics);
        }
        RuleFormula::ClassLevel(id) if !classes.contains(id.as_str()) => {
            missing_reference("formula class", id, diagnostics);
        }
        RuleFormula::Derived(id) if !derived.contains(id.as_str()) => {
            missing_reference("formula derived value", id, diagnostics);
        }
        RuleFormula::Add(children) | RuleFormula::Multiply(children) if children.is_empty() => {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.empty-formula",
                message: "add and multiply formulas require at least one term".to_owned(),
                path: None,
            });
        }
        RuleFormula::Add(children) | RuleFormula::Multiply(children) => {
            for child in children {
                validate_formula(child, abilities, classes, derived, diagnostics);
            }
        }
        RuleFormula::Minimum(left, right) | RuleFormula::Maximum(left, right) => {
            validate_formula(left, abilities, classes, derived, diagnostics);
            validate_formula(right, abilities, classes, derived, diagnostics);
        }
        RuleFormula::Constant(_)
        | RuleFormula::ProficiencyBonus
        | RuleFormula::TotalLevel
        | RuleFormula::AbilityModifier(_)
        | RuleFormula::ClassLevel(_)
        | RuleFormula::Derived(_) => {}
    }
}

fn validate_derived_cycles(
    definitions: &[storyforge_core::DerivedDefinition],
    diagnostics: &mut Vec<Diagnostic>,
) {
    let formulas = definitions
        .iter()
        .map(|definition| (definition.id.as_str(), &definition.formula))
        .collect::<BTreeMap<_, _>>();
    let mut visited = BTreeSet::new();
    for id in formulas.keys().copied() {
        validate_derived_path(id, &formulas, &mut visited, &mut Vec::new(), diagnostics);
    }
}

fn validate_derived_path<'a>(
    id: &'a str,
    formulas: &BTreeMap<&'a str, &'a RuleFormula>,
    visited: &mut BTreeSet<&'a str>,
    active: &mut Vec<&'a str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if active.contains(&id) {
        let start = active
            .iter()
            .position(|candidate| *candidate == id)
            .unwrap_or(0);
        let mut cycle = active[start..].join(" -> ");
        cycle.push_str(" -> ");
        cycle.push_str(id);
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.derived-cycle",
            message: format!("derived formulas contain a cycle: {cycle}"),
            path: None,
        });
        return;
    }
    if !visited.insert(id) {
        return;
    }
    let Some(formula) = formulas.get(id) else {
        return;
    };
    active.push(id);
    for child in formula_derived_ids(formula) {
        if formulas.contains_key(child.as_str()) {
            validate_derived_path(child.as_str(), formulas, visited, active, diagnostics);
        }
    }
    active.pop();
}

fn formula_derived_ids(formula: &RuleFormula) -> Vec<&ContentId> {
    match formula {
        RuleFormula::Derived(id) => vec![id],
        RuleFormula::Add(children) | RuleFormula::Multiply(children) => {
            children.iter().flat_map(formula_derived_ids).collect()
        }
        RuleFormula::Minimum(left, right) | RuleFormula::Maximum(left, right) => {
            let mut ids = formula_derived_ids(left);
            ids.extend(formula_derived_ids(right));
            ids
        }
        RuleFormula::Constant(_)
        | RuleFormula::AbilityModifier(_)
        | RuleFormula::ProficiencyBonus
        | RuleFormula::TotalLevel
        | RuleFormula::ClassLevel(_) => Vec::new(),
    }
}

fn missing_reference(label: &str, id: &ContentId, diagnostics: &mut Vec<Diagnostic>) {
    diagnostics.push(Diagnostic {
        severity: Severity::Error,
        code: "ruleset.missing-reference",
        message: format!("{label} references missing ID `{id}`"),
        path: None,
    });
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use storyforge_core::{ContentId, DerivedDefinition, RuleFormula, RulesEdition};

    use super::{load_ruleset, validate_ruleset};

    fn ruleset_path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../rulesets")
            .join(name)
    }

    #[test]
    fn bundled_rulesets_should_load_without_diagnostics() {
        for name in ["dnd-5e-2014-srd", "dnd-5e-2024-srd", "wands-wizards"] {
            let ruleset = load_ruleset(&ruleset_path(name)).expect("bundled ruleset should load");
            assert_eq!(validate_ruleset(&ruleset), Vec::new(), "ruleset {name}");
        }
    }

    #[test]
    fn edition_profiles_should_keep_distinct_multiclass_capabilities() {
        let classic = load_ruleset(&ruleset_path("dnd-5e-2014-srd")).unwrap();
        let revised = load_ruleset(&ruleset_path("dnd-5e-2024-srd")).unwrap();
        let wizarding = load_ruleset(&ruleset_path("wands-wizards")).unwrap();

        assert_eq!(classic.manifest.edition, RulesEdition::Dnd5e2014);
        assert_eq!(revised.manifest.edition, RulesEdition::Dnd5e2024);
        assert!(classic.manifest.capabilities.multiclass);
        assert!(revised.manifest.capabilities.multiclass);
        assert!(!wizarding.manifest.capabilities.multiclass);
    }

    #[test]
    fn wizarding_skills_should_use_configured_abilities_and_aliases() {
        let ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        let herbology = ruleset.skill("Herbology").unwrap();
        let potion_making = ruleset.skill("Potion-making").unwrap();
        let history = ruleset.skill("Magical Theory").unwrap();

        assert_eq!(herbology.ability.as_str(), "core.ability.intelligence");
        assert_eq!(potion_making.ability.as_str(), "core.ability.wisdom");
        assert_eq!(history.id.as_str(), "ww.skill.history_of_magic");
        assert_eq!(ruleset.catalog.skills.len(), 18);
    }

    #[test]
    fn validation_should_report_a_missing_skill_ability() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        ruleset.catalog.skills[0].ability =
            storyforge_core::ContentId::new("missing.ability").unwrap();

        let diagnostics = validate_ruleset(&ruleset);

        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.missing-skill-ability")
        );
    }

    #[test]
    fn validation_should_report_derived_formula_cycles() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2014-srd")).unwrap();
        let first = ContentId::new("test.derived.first").unwrap();
        let second = ContentId::new("test.derived.second").unwrap();
        ruleset.catalog.derived = vec![
            DerivedDefinition {
                id: first.clone(),
                title: "First".to_owned(),
                formula: RuleFormula::Derived(second.clone()),
            },
            DerivedDefinition {
                id: second,
                title: "Second".to_owned(),
                formula: RuleFormula::Derived(first),
            },
        ];

        let diagnostics = validate_ruleset(&ruleset);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.derived-cycle")
        );
    }
}
