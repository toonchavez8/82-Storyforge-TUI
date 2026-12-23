//! Validate the condition references used by item antidotes.

use super::{BTreeSet, Diagnostic, Severity};
use storyforge_core::ItemConditionAntidote;

pub(super) fn validate(
    rules: &[ItemConditionAntidote],
    conditions: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut seen = BTreeSet::new();
    for rule in rules {
        let pair = (rule.antidote.as_str(), rule.countered.as_str());
        if pair.0 == pair.1
            || !conditions.contains(pair.0)
            || !conditions.contains(pair.1)
            || !seen.insert(pair)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-item-condition-antidote",
                message: format!(
                    "item antidote `{}` and countered condition `{}` must be distinct, defined, and unique",
                    rule.antidote, rule.countered
                ),
                path: None,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use storyforge_core::ContentId;

    #[test]
    fn rejects_missing_self_and_duplicate_references() {
        let id = |value| ContentId::new(value).unwrap();
        let valid = ItemConditionAntidote {
            antidote: id("test.antidote"),
            countered: id("test.effect"),
        };
        let rules = [
            valid.clone(),
            valid,
            ItemConditionAntidote {
                antidote: id("test.antidote"),
                countered: id("test.antidote"),
            },
            ItemConditionAntidote {
                antidote: id("test.missing"),
                countered: id("test.effect"),
            },
        ];
        let mut diagnostics = Vec::new();
        validate(
            &rules,
            &BTreeSet::from(["test.antidote", "test.effect"]),
            &mut diagnostics,
        );
        assert_eq!(diagnostics.len(), 3);
    }
}
