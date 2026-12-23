//! References for ruleset validation.

use super::{BTreeSet, ContentId, Diagnostic, RulePredicate, Severity, missing_reference};

pub(super) fn unique_ids<'a>(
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

pub(super) fn validate_predicates(
    predicates: &[RulePredicate],
    abilities: &BTreeSet<&str>,
    options: &BTreeSet<&str>,
    features: &BTreeSet<&str>,
    skills: &BTreeSet<&str>,
    tools: &BTreeSet<&str>,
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
            RulePredicate::HasSkillProficiency(id) if !skills.contains(id.as_str()) => {
                missing_reference("predicate skill proficiency", id, diagnostics);
            }
            RulePredicate::HasToolProficiency(id) if !tools.contains(id.as_str()) => {
                missing_reference("predicate tool proficiency", id, diagnostics);
            }
            RulePredicate::MinimumAbility { ability, .. }
                if !abilities.contains(ability.as_str()) =>
            {
                missing_reference("predicate ability", ability, diagnostics);
            }
            RulePredicate::All(children) | RulePredicate::Any(children) => {
                validate_predicates(
                    children,
                    abilities,
                    options,
                    features,
                    skills,
                    tools,
                    diagnostics,
                );
            }
            RulePredicate::Not(child) => validate_predicates(
                std::slice::from_ref(child),
                abilities,
                options,
                features,
                skills,
                tools,
                diagnostics,
            ),
            RulePredicate::HasOption(_)
            | RulePredicate::HasFeature(_)
            | RulePredicate::HasSkillProficiency(_)
            | RulePredicate::HasToolProficiency(_)
            | RulePredicate::HasArmorProficiency(_)
            | RulePredicate::HasLanguageProficiency(_)
            | RulePredicate::MinimumAbility { .. }
            | RulePredicate::MinimumLevel(_) => {}
        }
    }
}
