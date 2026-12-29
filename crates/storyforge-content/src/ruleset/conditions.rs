//! Validates ruleset conditions and their references.

use super::{BTreeSet, Diagnostic, LoadedRuleset, RollMode, Severity};

mod antidotes;
mod skill_bonuses;

#[expect(
    clippy::too_many_lines,
    reason = "validates related catalog entries in diagnostic order"
)]
pub(super) fn validate(
    ruleset: &LoadedRuleset,
    ability_ids: &BTreeSet<&str>,
    skill_ids: &BTreeSet<&str>,
    condition_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    antidotes::validate(
        &ruleset.catalog.item_condition_antidotes,
        condition_ids,
        diagnostics,
    );
    skill_bonuses::validate(
        &ruleset.catalog.condition_skill_check_bonuses,
        condition_ids,
        skill_ids,
        diagnostics,
    );
    for condition in &ruleset.catalog.conditions {
        let mut tags = BTreeSet::new();
        let mut saving_throw_advantage_tags = BTreeSet::new();
        let invalid_save_ability = [&condition.auto_fail_saves, &condition.disadvantage_on_saves]
            .into_iter()
            .any(|abilities| {
                let mut seen = BTreeSet::new();
                abilities.iter().any(|ability| {
                    !ability_ids.contains(ability.as_str()) || !seen.insert(ability.as_str())
                })
            })
            || condition
                .saving_throw_modifiers
                .keys()
                .any(|ability| !ability_ids.contains(ability.as_str()))
            || condition
                .action_escape_ability
                .as_ref()
                .is_some_and(|ability| !ability_ids.contains(ability.as_str()));
        let invalid_save_damage_adjustment = condition
            .saving_throw_damage_adjustment
            .as_ref()
            .is_some_and(|adjustment| {
                let mut seen = BTreeSet::new();
                adjustment.abilities.is_empty()
                    || adjustment.abilities.iter().any(|ability| {
                        !ability_ids.contains(ability.as_str()) || !seen.insert(ability.as_str())
                    })
            });
        let duplicate_tag = condition.tags.iter().any(|tag| !tags.insert(*tag));
        let saving_throw_penalty_dice = condition
            .tags
            .iter()
            .filter_map(|tag| match tag {
                storyforge_core::ConditionTag::SavingThrowPenaltyDie { sides } => Some(*sides),
                _ => None,
            })
            .collect::<Vec<_>>();
        let invalid_saving_throw_penalty = saving_throw_penalty_dice.len() > 1
            || saving_throw_penalty_dice
                .iter()
                .any(|sides| !(2..=100).contains(sides));
        let delay_thresholds = condition
            .tags
            .iter()
            .filter_map(|tag| match tag {
                storyforge_core::ConditionTag::DelayActionSpell { minimum_roll } => {
                    Some(*minimum_roll)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let invalid_spell_delay = delay_thresholds.len() > 1
            || delay_thresholds
                .iter()
                .any(|minimum| !(1..=20).contains(minimum));
        let light_profiles = condition
            .tags
            .iter()
            .filter_map(|tag| match tag {
                storyforge_core::ConditionTag::EmitsLight {
                    bright_cone_feet,
                    dim_extension_feet,
                } => Some((*bright_cone_feet, *dim_extension_feet)),
                _ => None,
            })
            .collect::<Vec<_>>();
        let invalid_light_profile = light_profiles.len() > 1
            || light_profiles
                .iter()
                .any(|(bright, dim)| *bright == 0 || *dim == 0);
        let invalid_grapple_contest = condition
            .tags
            .contains(&storyforge_core::ConditionTag::GrappleContest)
            && (!condition
                .tags
                .contains(&storyforge_core::ConditionTag::Grappled)
                || !condition
                    .tags
                    .contains(&storyforge_core::ConditionTag::ActionRemovable)
                || !condition
                    .tags
                    .contains(&storyforge_core::ConditionTag::UntilDispelled)
                || condition.action_escape_ability.is_none()
                || condition.movement_restriction
                    != Some(storyforge_core::MovementRestriction::Stopped));
        let invalid_grapple_pin = condition
            .tags
            .contains(&storyforge_core::ConditionTag::GrapplePin)
            && (!condition
                .tags
                .contains(&storyforge_core::ConditionTag::UntilDispelled)
                || condition.movement_restriction
                    != Some(storyforge_core::MovementRestriction::Stopped)
                || condition.attack_rolls_against != Some(RollMode::Advantage)
                || condition.attack_rolls_by != Some(RollMode::Disadvantage)
                || condition.action_escape_ability.is_some());
        let invalid_saving_throw_advantage_tag =
            condition.saving_throw_advantage_against.iter().any(|tag| {
                !saving_throw_advantage_tags.insert(*tag)
                    || !ruleset
                        .catalog
                        .conditions
                        .iter()
                        .any(|candidate| candidate.tags.contains(tag))
            });
        let invalid_sustained_action = condition.sustained_action.as_ref().is_some_and(|action| {
            action.title.trim().is_empty()
                || !ability_ids.contains(action.save_ability.as_str())
                || !ability_ids.contains(action.escape_ability.as_str())
                || action.dice.count == 0
                || action.dice.sides == 0
                || action.extra_die_per_level == Some(0)
                || i32::from(action.dice.count) * i32::from(action.dice.sides)
                    + 9 * i32::from(action.extra_die_per_level.unwrap_or(0))
                    > i32::from(i16::MAX)
        });
        let invalid_movement_trigger = condition.movement_trigger.as_ref().is_some_and(|trigger| {
            let damage_dice = &trigger.damage_on_failure.dice;
            !ability_ids.contains(trigger.ability.as_str())
                || !condition_ids.contains(trigger.condition_on_failure.as_str())
                || trigger.condition_rounds == 0
                || damage_dice.is_empty()
                || damage_dice
                    .iter()
                    .any(|dice| dice.count == 0 || dice.sides == 0)
                || damage_dice
                    .iter()
                    .try_fold(0_i32, |total, dice| {
                        total.checked_add(i32::from(dice.count) * i32::from(dice.sides))
                    })
                    .is_none_or(|total| total > i32::from(i16::MAX))
        });
        let invalid_stabilization_check =
            condition.stabilization_check.as_ref().is_some_and(|check| {
                let ability_id = match check.ability {
                    storyforge_core::Ability::Strength => "core.ability.strength",
                    storyforge_core::Ability::Dexterity => "core.ability.dexterity",
                    storyforge_core::Ability::Constitution => "core.ability.constitution",
                    storyforge_core::Ability::Intelligence => "core.ability.intelligence",
                    storyforge_core::Ability::Wisdom => "core.ability.wisdom",
                    storyforge_core::Ability::Charisma => "core.ability.charisma",
                };
                !ability_ids.contains(ability_id)
                    || !skill_ids.contains(check.skill.as_str())
                    || !ruleset.catalog.skills.iter().any(|skill| {
                        skill.id == check.skill && skill.ability.as_str() == ability_id
                    })
                    || !(1..=30).contains(&check.dc)
                    || check.hit_points_on_success == 0
            });
        if condition.title.trim().is_empty()
            || condition.description.trim().is_empty()
            || condition.movement_restriction
                == Some(storyforge_core::MovementRestriction::ReducedBy(0))
            || condition.attack_rolls_against == Some(RollMode::Normal)
            || invalid_save_ability
            || invalid_save_damage_adjustment
            || duplicate_tag
            || invalid_saving_throw_penalty
            || invalid_spell_delay
            || invalid_light_profile
            || invalid_grapple_contest
            || invalid_grapple_pin
            || invalid_saving_throw_advantage_tag
            || invalid_sustained_action
            || invalid_movement_trigger
            || invalid_stabilization_check
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-condition",
                message: format!(
                    "condition `{}` has invalid display or combat rules",
                    condition.id
                ),
                path: None,
            });
        }
    }
    let mut condition_ability_floors = BTreeSet::new();
    for floor in &ruleset.catalog.condition_ability_score_floors {
        if !condition_ids.contains(floor.condition.as_str())
            || !ability_ids.contains(floor.ability.as_str())
            || !(3..=30).contains(&floor.minimum)
            || !condition_ability_floors.insert((floor.condition.as_str(), floor.ability.as_str()))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-condition-ability-floor",
                message: format!(
                    "condition ability floor for `{}` and `{}` is unknown, repeated, or outside 3–30",
                    floor.condition, floor.ability
                ),
                path: None,
            });
        }
    }
    let mut condition_skill_advantages = BTreeSet::new();
    for advantage in &ruleset.catalog.condition_skill_check_advantages {
        if !condition_ids.contains(advantage.condition.as_str())
            || !skill_ids.contains(advantage.skill.as_str())
            || !condition_skill_advantages.insert((
                advantage.condition.as_str(),
                advantage.ability,
                advantage.skill.as_str(),
            ))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-condition-skill-advantage",
                message: format!(
                    "condition skill advantage for `{}` and `{}` is unknown or repeated",
                    advantage.condition, advantage.skill
                ),
                path: None,
            });
        }
    }
    let mut condition_skill_disadvantages = BTreeSet::new();
    for rule in &ruleset.catalog.condition_skill_check_disadvantages {
        if !condition_ids.contains(rule.condition.as_str())
            || !skill_ids.contains(rule.skill.as_str())
            || !condition_skill_disadvantages.insert((
                rule.condition.as_str(),
                rule.ability,
                rule.skill.as_str(),
            ))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-condition-skill-disadvantage",
                message: format!(
                    "condition skill disadvantage for `{}` and `{}` is unknown or repeated",
                    rule.condition, rule.skill
                ),
                path: None,
            });
        }
    }
    let mut condition_check_advantages = BTreeSet::new();
    for rule in &ruleset.catalog.condition_ability_check_advantages {
        if !condition_ids.contains(rule.condition.as_str())
            || !condition_check_advantages.insert((rule.condition.as_str(), rule.ability))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-condition-check-advantage",
                message: format!(
                    "condition check advantage for `{}` and `{:?}` is unknown or repeated",
                    rule.condition, rule.ability
                ),
                path: None,
            });
        }
    }
    let mut condition_check_disadvantages = BTreeSet::new();
    for rule in &ruleset.catalog.condition_ability_check_disadvantages {
        if !condition_ids.contains(rule.condition.as_str())
            || !condition_check_disadvantages.insert((rule.condition.as_str(), rule.ability))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-condition-check-disadvantage",
                message: format!(
                    "condition check disadvantage for `{}` and `{:?}` is unknown or repeated",
                    rule.condition, rule.ability
                ),
                path: None,
            });
        }
    }
    let mut condition_save_advantages = BTreeSet::new();
    for rule in &ruleset.catalog.condition_saving_throw_advantage_excepts {
        if !condition_ids.contains(rule.condition.as_str())
            || rule.condition_tag == rule.excluded_tag
            || !condition_save_advantages.insert((
                rule.condition.as_str(),
                rule.condition_tag,
                rule.excluded_tag,
            ))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-condition-save-advantage",
                message: format!(
                    "condition saving throw advantage for `{}` has an unknown condition, identical tags, or a repeated rule",
                    rule.condition
                ),
                path: None,
            });
        }
    }
    let mut condition_damage_resistances = BTreeSet::new();
    for resistance in &ruleset.catalog.condition_damage_resistances {
        if !condition_ids.contains(resistance.condition.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-condition-damage-resistance-condition",
                message: format!(
                    "damage resistance references undefined condition `{}`",
                    resistance.condition
                ),
                path: None,
            });
        }
        if !condition_damage_resistances.insert((
            resistance.condition.as_str(),
            resistance.damage_type.as_str(),
        )) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.duplicate-condition-damage-resistance",
                message: format!(
                    "condition `{}` repeats resistance to damage type `{}`",
                    resistance.condition, resistance.damage_type
                ),
                path: None,
            });
        }
    }
    let mut condition_damage_immunities = BTreeSet::new();
    for immunity in &ruleset.catalog.condition_damage_immunities {
        if !condition_ids.contains(immunity.condition.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-condition-damage-immunity-condition",
                message: format!(
                    "damage immunity references undefined condition `{}`",
                    immunity.condition
                ),
                path: None,
            });
        }
        if let Some(spell) = &immunity.spell
            && !ruleset
                .catalog
                .spells
                .iter()
                .any(|candidate| candidate.id == *spell)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-condition-damage-immunity-spell",
                message: format!(
                    "damage immunity for condition `{}` references undefined spell `{spell}`",
                    immunity.condition
                ),
                path: None,
            });
        }
        if !condition_damage_immunities.insert((
            immunity.condition.as_str(),
            immunity.damage_type.as_str(),
            immunity
                .spell
                .as_ref()
                .map(storyforge_core::ContentId::as_str),
        )) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.duplicate-condition-damage-immunity",
                message: format!(
                    "condition `{}` repeats immunity to damage type `{}` and spell {:?}",
                    immunity.condition, immunity.damage_type, immunity.spell
                ),
                path: None,
            });
        }
    }
    let mut condition_damage_vulnerabilities = BTreeSet::new();
    for vulnerability in &ruleset.catalog.condition_damage_vulnerabilities {
        if !condition_ids.contains(vulnerability.condition.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-condition-damage-vulnerability-condition",
                message: format!(
                    "damage vulnerability references undefined condition `{}`",
                    vulnerability.condition
                ),
                path: None,
            });
        }
        if !condition_damage_vulnerabilities.insert((
            vulnerability.condition.as_str(),
            vulnerability.damage_type.as_str(),
        )) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.duplicate-condition-damage-vulnerability",
                message: format!(
                    "condition `{}` repeats vulnerability to damage type `{}`",
                    vulnerability.condition, vulnerability.damage_type
                ),
                path: None,
            });
        }
    }
}
