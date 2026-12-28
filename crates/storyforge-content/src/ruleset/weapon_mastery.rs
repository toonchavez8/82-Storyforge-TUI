//! Validate typed weapon references in Weapon Mastery choice categories.

use storyforge_core::{CharacterChoiceKind, CreationCategoryDefinition, RuleValue};
use storyforge_core::{ConditionTag, RollMode, WeaponMasteryProperty};

use super::{Diagnostic, LoadedRuleset, Severity};

pub(super) fn validate_category(
    ruleset: &LoadedRuleset,
    category: &CreationCategoryDefinition,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if category.kind != CharacterChoiceKind::WeaponMastery {
        return;
    }

    let mut mastered_items = std::collections::BTreeSet::new();
    for option_id in &category.options {
        let option = ruleset
            .catalog
            .options
            .iter()
            .find(|option| option.id == *option_id && option.category == category.id);
        let item_id = option
            .filter(|option| option.effects.is_empty() && option.features.is_empty())
            .filter(|option| option.values.len() == 1)
            .and_then(|option| option.values.get("weapon"))
            .and_then(|value| match value {
                RuleValue::Id(id) => Some(id),
                _ => None,
            });
        let item = item_id.and_then(|item_id| {
            ruleset
                .catalog
                .items
                .iter()
                .find(|item| &item.id == item_id)
        });
        let valid = item.is_some_and(|item| {
            item.weapon_profile
                .as_ref()
                .is_some_and(|profile| profile.mastery.is_some())
        }) && item_id.is_some_and(|id| mastered_items.insert(id.clone()));
        validate_nick_profile(option_id, item, diagnostics);
        if item
            .and_then(|item| item.weapon_profile.as_ref())
            .is_some_and(|profile| profile.mastery == Some(WeaponMasteryProperty::Sap))
            && !ruleset.catalog.conditions.iter().any(|condition| {
                condition
                    .tags
                    .contains(&ConditionTag::DisadvantageOnNextAttack)
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.weapon-mastery-sap-condition-missing",
                message: format!(
                    "weapon mastery option `{option_id}` uses Sap but the ruleset has no condition tagged for disadvantage on the next attack"
                ),
                path: None,
            });
        }
        if item
            .and_then(|item| item.weapon_profile.as_ref())
            .is_some_and(|profile| profile.mastery == Some(WeaponMasteryProperty::Slow))
            && !ruleset.catalog.conditions.iter().any(|condition| {
                condition.title == "Slow"
                    && condition.movement_restriction
                        == Some(storyforge_core::MovementRestriction::ReducedBy(10))
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.weapon-mastery-slow-condition-missing",
                message: format!(
                    "weapon mastery option `{option_id}` uses Slow but the ruleset has no 10-foot movement reduction condition"
                ),
                path: None,
            });
        }
        let uses_vex = item
            .and_then(|item| item.weapon_profile.as_ref())
            .is_some_and(|profile| profile.mastery == Some(WeaponMasteryProperty::Vex));
        validate_vex_condition(ruleset, option_id, uses_vex, diagnostics);
        let uses_topple = item
            .and_then(|item| item.weapon_profile.as_ref())
            .is_some_and(|profile| profile.mastery == Some(WeaponMasteryProperty::Topple));
        validate_topple_condition(ruleset, option_id, uses_topple, diagnostics);
        if !valid {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-weapon-mastery-option",
                message: format!(
                    "weapon mastery option `{option_id}` in category `{}` must reference one unique weapon item with a mastery property",
                    category.id
                ),
                path: None,
            });
        }
    }
}

fn validate_nick_profile(
    option_id: &storyforge_core::ContentId,
    item: Option<&storyforge_core::ItemDefinition>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let requires_light_melee = item
        .and_then(|item| item.weapon_profile.as_ref())
        .is_some_and(|profile| {
            profile.mastery == Some(WeaponMasteryProperty::Nick)
                && (!profile.light || profile.normal_range_feet.is_some())
        });
    if requires_light_melee {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.weapon-mastery-nick-requires-light-melee",
            message: format!(
                "weapon mastery option `{option_id}` uses Nick but its weapon is not a Light melee weapon"
            ),
            path: None,
        });
    }
}

fn validate_topple_condition(
    ruleset: &LoadedRuleset,
    option_id: &storyforge_core::ContentId,
    uses_topple: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let has_prone = ruleset.catalog.conditions.iter().any(|condition| {
        condition.tags.contains(&ConditionTag::Prone)
            && condition.action_escape_ability.is_none()
            && condition.attack_rolls_by == Some(RollMode::Disadvantage)
    });
    if uses_topple && !has_prone {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.weapon-mastery-topple-condition-missing",
            message: format!(
                "weapon mastery option `{option_id}` uses Topple but the ruleset has no typed Prone condition"
            ),
            path: None,
        });
    }
}

fn validate_vex_condition(
    ruleset: &LoadedRuleset,
    option_id: &storyforge_core::ContentId,
    uses_vex: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let has_next_attack_advantage = ruleset.catalog.conditions.iter().any(|condition| {
        condition
            .tags
            .contains(&ConditionTag::AdvantageOnNextAttack)
            && condition.attack_rolls_by == Some(RollMode::Advantage)
    });
    if uses_vex && !has_next_attack_advantage {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.weapon-mastery-vex-condition-missing",
            message: format!(
                "weapon mastery option `{option_id}` uses Vex but the ruleset has no Advantage-on-next-attack condition"
            ),
            path: None,
        });
    }
}
