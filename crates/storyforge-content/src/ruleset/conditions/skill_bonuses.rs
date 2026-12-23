//! Validate condition dice on skill checks.

use std::collections::BTreeSet;

use storyforge_core::ConditionSkillCheckBonus;

use super::{Diagnostic, Severity};

pub(super) fn validate(
    bonuses: &[ConditionSkillCheckBonus],
    conditions: &BTreeSet<&str>,
    skills: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut seen = BTreeSet::new();
    for bonus in bonuses {
        if !conditions.contains(bonus.condition.as_str())
            || !skills.contains(bonus.skill.as_str())
            || !(2..=12).contains(&bonus.die_sides)
            || !seen.insert((
                bonus.condition.as_str(),
                bonus.ability,
                bonus.skill.as_str(),
            ))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-condition-skill-bonus",
                message: format!(
                    "condition skill bonus for `{}` and `{}` is unknown, repeated, or outside 2–12 sides",
                    bonus.condition, bonus.skill
                ),
                path: None,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use storyforge_core::{Ability, ConditionSkillCheckBonus, ContentId};

    use super::validate;

    #[test]
    fn rejects_unknown_duplicate_and_invalid_dice() {
        let id = |value| ContentId::new(value).unwrap();
        let bonus = ConditionSkillCheckBonus {
            condition: id("test.condition.bonus"),
            ability: Ability::Charisma,
            skill: id("test.skill.deception"),
            die_sides: 4,
        };
        let mut invalid = bonus.clone();
        invalid.die_sides = 0;
        let mut unknown = bonus.clone();
        unknown.condition = id("test.condition.unknown");
        let mut diagnostics = Vec::new();
        validate(
            &[bonus.clone(), bonus, invalid, unknown],
            &BTreeSet::from(["test.condition.bonus"]),
            &BTreeSet::from(["test.skill.deception"]),
            &mut diagnostics,
        );
        assert_eq!(diagnostics.len(), 3);
        assert!(
            diagnostics
                .iter()
                .all(|entry| entry.code == "ruleset.invalid-condition-skill-bonus")
        );
    }
}
