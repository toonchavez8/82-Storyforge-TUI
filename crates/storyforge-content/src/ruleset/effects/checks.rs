//! Validate check and saving throw effects and their references.

use super::{
    AtomicEffect, BTreeSet, Diagnostic, EffectReferences, Severity, missing_reference,
    validate_magic_save_advantage_effect, validate_save_advantage_effect,
};

#[expect(
    clippy::too_many_lines,
    reason = "the check validator keeps each typed effect beside its diagnostics"
)]
pub(super) fn validate(
    effect: &AtomicEffect,
    references: &EffectReferences<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let &EffectReferences {
        abilities,
        skills,
        condition_tags,
        allow_feature_passives,
        ..
    } = references;
    match effect {
        AtomicEffect::AddPassiveSkillBonus { skill, bonus, .. } => {
            if !skills.contains(skill.as_str()) {
                missing_reference("passive skill bonus", skill, diagnostics);
            }
            if !allow_feature_passives || *bonus <= 0 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-skill-bonus",
                    message: "passive skill bonuses must be positive and declared on a feature"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::GrantTrapSavingThrowAdvantage | AtomicEffect::ResistTrapDamage => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-trap-defense",
                    message: "trap defenses must be declared on a feature".to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::GrantSaveAdvantageAgainst(tag) => validate_save_advantage_effect(
            *tag,
            condition_tags,
            allow_feature_passives,
            diagnostics,
        ),
        AtomicEffect::GrantSaveAdvantageAgainstExcept {
            condition_tag,
            excluded_tag,
        } => {
            validate_save_advantage_effect(
                *condition_tag,
                condition_tags,
                allow_feature_passives,
                diagnostics,
            );
            if condition_tag == excluded_tag {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-save-advantage-exclusion",
                    message: "save-advantage condition and exclusion tags must differ".to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::GrantSaveAdvantageAgainstSpellTag(_) => {
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message:
                        "Spell-tag saving throw advantage must be granted by an atomic feature"
                            .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::GrantMagicSavingThrowAdvantage { abilities } => {
            validate_magic_save_advantage_effect(abilities, allow_feature_passives, diagnostics);
        }
        AtomicEffect::FloorProficientAbilityCheckD20 {
            abilities: effect_abilities,
            minimum,
        } => {
            if effect_abilities.is_empty() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.empty-proficient-check-abilities",
                    message: "proficient-check d20 floors must name at least one ability"
                        .to_owned(),
                    path: None,
                });
            }
            let mut seen = BTreeSet::new();
            for ability in effect_abilities {
                if !abilities.contains(ability.as_str()) {
                    missing_reference("proficient-check ability", ability, diagnostics);
                }
                if !seen.insert(ability) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.duplicate-proficient-check-ability",
                        message: format!("proficient-check d20 floor repeats ability `{ability}`"),
                        path: None,
                    });
                }
            }
            if !(1..=20).contains(minimum) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-proficient-check-d20-floor",
                    message: "proficient-check d20 floor must be from one through twenty"
                        .to_owned(),
                    path: None,
                });
            }
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "proficient-check d20 floors must be declared by an atomic feature"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::GrantAbilityCheckAdvantage {
            ability,
            tags: check_tags,
        } => {
            let ability_id = match ability {
                storyforge_core::Ability::Strength => "core.ability.strength",
                storyforge_core::Ability::Dexterity => "core.ability.dexterity",
                storyforge_core::Ability::Constitution => "core.ability.constitution",
                storyforge_core::Ability::Intelligence => "core.ability.intelligence",
                storyforge_core::Ability::Wisdom => "core.ability.wisdom",
                storyforge_core::Ability::Charisma => "core.ability.charisma",
            };
            if !abilities.contains(ability_id) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-reference",
                    message: format!(
                        "ability-check advantage references missing ability `{ability_id}`"
                    ),
                    path: None,
                });
            }
            if check_tags.is_empty() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.empty-ability-check-advantage-tags",
                    message: "ability-check Advantage must name at least one situation tag"
                        .to_owned(),
                    path: None,
                });
            }
            let mut seen = BTreeSet::new();
            for tag in check_tags {
                if !seen.insert(tag) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.duplicate-ability-check-advantage-tag",
                        message: format!("ability-check Advantage repeats situation tag `{tag:?}`"),
                        path: None,
                    });
                }
            }
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "ability-check Advantage must be declared by an atomic feature"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::AddProficiencyBonusToAbilityCheck {
            ability,
            tags: check_tags,
        } => {
            let ability_id = match ability {
                storyforge_core::Ability::Strength => "core.ability.strength",
                storyforge_core::Ability::Dexterity => "core.ability.dexterity",
                storyforge_core::Ability::Constitution => "core.ability.constitution",
                storyforge_core::Ability::Intelligence => "core.ability.intelligence",
                storyforge_core::Ability::Wisdom => "core.ability.wisdom",
                storyforge_core::Ability::Charisma => "core.ability.charisma",
            };
            if !abilities.contains(ability_id) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-reference",
                    message: format!(
                        "proficiency-bonus ability check references missing ability `{ability_id}`"
                    ),
                    path: None,
                });
            }
            if check_tags.is_empty() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.empty-proficiency-ability-check-tags",
                    message:
                        "proficiency-bonus ability checks must name at least one situation tag"
                            .to_owned(),
                    path: None,
                });
            }
            let mut seen = BTreeSet::new();
            for tag in check_tags {
                if !seen.insert(tag) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.duplicate-proficiency-ability-check-tag",
                        message: format!(
                            "proficiency-bonus ability check repeats situation tag `{tag:?}`"
                        ),
                        path: None,
                    });
                }
            }
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message:
                        "proficiency-bonus ability checks must be declared by an atomic feature"
                            .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::GrantSkillCheckAdvantage {
            ability,
            skills: check_skills,
            tags: check_tags,
        } => {
            if let Some(ability) = ability {
                let id = match ability {
                    storyforge_core::Ability::Strength => "core.ability.strength",
                    storyforge_core::Ability::Dexterity => "core.ability.dexterity",
                    storyforge_core::Ability::Constitution => "core.ability.constitution",
                    storyforge_core::Ability::Intelligence => "core.ability.intelligence",
                    storyforge_core::Ability::Wisdom => "core.ability.wisdom",
                    storyforge_core::Ability::Charisma => "core.ability.charisma",
                };
                if !abilities.contains(id) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.missing-reference",
                        message: format!("skill-check Advantage references missing ability `{id}`"),
                        path: None,
                    });
                }
            }
            if check_skills.is_empty() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.empty-skill-check-advantage-skills",
                    message: "skill-check Advantage must name at least one skill".to_owned(),
                    path: None,
                });
            }
            let mut seen_skills = BTreeSet::new();
            for skill in check_skills {
                if !skills.contains(skill.as_str()) {
                    missing_reference("skill-check Advantage skill", skill, diagnostics);
                }
                if !seen_skills.insert(skill) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.duplicate-skill-check-advantage-skill",
                        message: format!("skill-check Advantage repeats skill `{skill}`"),
                        path: None,
                    });
                }
            }
            if check_tags.is_empty() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.empty-skill-check-advantage-tags",
                    message: "skill-check Advantage must name at least one situation tag"
                        .to_owned(),
                    path: None,
                });
            }
            let mut seen_tags = BTreeSet::new();
            for tag in check_tags {
                if !seen_tags.insert(tag) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.duplicate-skill-check-advantage-tag",
                        message: format!("skill-check Advantage repeats situation tag `{tag:?}`"),
                        path: None,
                    });
                }
            }
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "skill-check Advantage must be declared by an atomic feature"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::AddAbilityModifierToProficientSkillCheck { skill, ability } => {
            if !skills.contains(skill.as_str()) {
                missing_reference("proficient-check skill", skill, diagnostics);
            }
            let ability_id = match ability {
                storyforge_core::Ability::Strength => "core.ability.strength",
                storyforge_core::Ability::Dexterity => "core.ability.dexterity",
                storyforge_core::Ability::Constitution => "core.ability.constitution",
                storyforge_core::Ability::Intelligence => "core.ability.intelligence",
                storyforge_core::Ability::Wisdom => "core.ability.wisdom",
                storyforge_core::Ability::Charisma => "core.ability.charisma",
            };
            if !abilities.contains(ability_id) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-reference",
                    message: format!(
                        "proficient-check bonus references missing ability `{ability_id}`"
                    ),
                    path: None,
                });
            }
            if !allow_feature_passives {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-passive-feature-effect",
                    message: "proficient-check bonuses must be declared by an atomic feature"
                        .to_owned(),
                    path: None,
                });
            }
        }
        AtomicEffect::GrantConcentrationSaveAdvantage => {}
        _ => unreachable!("effect routed to the wrong validator"),
    }
}
