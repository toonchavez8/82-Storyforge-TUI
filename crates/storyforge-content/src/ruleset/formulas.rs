//! Formulas for ruleset validation.

use super::{BTreeMap, BTreeSet, ContentId, Diagnostic, RuleFormula, Severity, missing_reference};

pub(super) fn validate_formula(
    formula: &RuleFormula,
    abilities: &BTreeSet<&str>,
    classes: &BTreeSet<&str>,
    magic_profiles: &BTreeSet<&str>,
    derived: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    match formula {
        RuleFormula::ClassLevelTable(class_id, values) => {
            if !classes.contains(class_id.as_str()) {
                missing_reference("formula class", class_id, diagnostics);
            }
            if values.is_empty() || values.len() > usize::from(u8::MAX) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-class-level-table",
                    message: "class level tables require between one and 255 values".to_owned(),
                    path: None,
                });
            }
        }
        RuleFormula::AbilityModifier(id) if !abilities.contains(id.as_str()) => {
            missing_reference("formula ability", id, diagnostics);
        }
        RuleFormula::ClassLevel(id) | RuleFormula::ClassHitPoints(id)
            if !classes.contains(id.as_str()) =>
        {
            missing_reference("formula class", id, diagnostics);
        }
        RuleFormula::ClassMagicProgression(class_id, _) => {
            if !classes.contains(class_id.as_str()) {
                missing_reference("formula class", class_id, diagnostics);
            }
            if !magic_profiles.contains(class_id.as_str()) {
                missing_reference("formula class magic profile", class_id, diagnostics);
            }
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
                validate_formula(
                    child,
                    abilities,
                    classes,
                    magic_profiles,
                    derived,
                    diagnostics,
                );
            }
        }
        RuleFormula::HalfRoundedDown(child) => {
            validate_formula(
                child,
                abilities,
                classes,
                magic_profiles,
                derived,
                diagnostics,
            );
        }
        RuleFormula::Minimum(left, right) | RuleFormula::Maximum(left, right) => {
            validate_formula(
                left,
                abilities,
                classes,
                magic_profiles,
                derived,
                diagnostics,
            );
            validate_formula(
                right,
                abilities,
                classes,
                magic_profiles,
                derived,
                diagnostics,
            );
        }
        RuleFormula::Constant(_)
        | RuleFormula::ProficiencyBonus
        | RuleFormula::TotalLevel
        | RuleFormula::AbilityModifier(_)
        | RuleFormula::ClassLevel(_)
        | RuleFormula::ClassHitPoints(_)
        | RuleFormula::Derived(_) => {}
    }
}

pub(super) fn validate_derived_cycles(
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
        RuleFormula::HalfRoundedDown(child) => formula_derived_ids(child),
        RuleFormula::Minimum(left, right) | RuleFormula::Maximum(left, right) => {
            let mut ids = formula_derived_ids(left);
            ids.extend(formula_derived_ids(right));
            ids
        }
        RuleFormula::Constant(_)
        | RuleFormula::AbilityModifier(_)
        | RuleFormula::ProficiencyBonus
        | RuleFormula::TotalLevel
        | RuleFormula::ClassLevel(_)
        | RuleFormula::ClassLevelTable(_, _)
        | RuleFormula::ClassHitPoints(_)
        | RuleFormula::ClassMagicProgression(_, _) => Vec::new(),
    }
}
