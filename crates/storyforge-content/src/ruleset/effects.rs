//! Effects for ruleset validation.

use super::{
    Ability, AtomicEffect, BTreeSet, ConditionTag, ContentId, Diagnostic, Severity,
    missing_reference, validate_formula,
};

#[expect(
    clippy::too_many_lines,
    reason = "effect validation keeps typed reference diagnostics together"
)]
#[expect(
    clippy::too_many_arguments,
    reason = "effect validation passes each typed reference set explicitly"
)]
pub(super) fn validate_effects(
    effects: &[AtomicEffect],
    abilities: &BTreeSet<&str>,
    categories: &BTreeSet<&str>,
    metamagic_options: &BTreeSet<&str>,
    features: &BTreeSet<&str>,
    resources: &BTreeSet<&str>,
    rest_recovery_resources: &BTreeSet<&str>,
    skills: &BTreeSet<&str>,
    spells: &BTreeSet<&str>,
    items: &BTreeSet<&str>,
    condition_definitions: &[storyforge_core::ConditionDefinition],
    conditions: &BTreeSet<&str>,
    derived: &BTreeSet<&str>,
    classes: &BTreeSet<&str>,
    magic_profiles: &BTreeSet<&str>,
    condition_tags: &BTreeSet<storyforge_core::ConditionTag>,
    allow_feature_passives: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for effect in effects {
        match effect {
            AtomicEffect::FreezeAge => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-freeze-age",
                        message: "age immunity requires an atomic feature".into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::AgeAtOneTenthRate => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-age-rate",
                        message: "a natural aging rate requires an atomic feature".into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::SubstanceAversion { substance } => {
                if !allow_feature_passives || !items.contains(substance.as_str()) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-substance-aversion",
                        message: format!("substance aversion requires an atomic feature and a known item: {substance}"),
                        path: None,
                    });
                }
            }
            AtomicEffect::RequireResidenceInvitation => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-residence-invitation",
                        message: "the residence invitation rule requires an atomic feature".into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::DisadvantageInDirectSunlight => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-sunlight-disadvantage",
                        message: "sunlight disadvantage requires an atomic feature".into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::DamageAtTurnStartInDirectSunlight { amount } => {
                if !allow_feature_passives || *amount == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-sunlight-damage",
                        message: "sunlight damage requires an atomic feature and a positive amount"
                            .into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::ReplaceRestProvisions { .. } => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-rest-provision-override",
                        message: "rest provision replacement requires an atomic feature".into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::Darkvision { range_feet } => {
                if !allow_feature_passives || *range_feet == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-darkvision",
                        message: "darkvision requires an atomic feature and a positive range"
                            .into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::SenseMagic { profile } => {
                if !allow_feature_passives || !profile.is_valid() {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-magic-sense",
                        message: "magic sensing requires an atomic feature and positive thresholds"
                            .into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::SenseHuntedCreature { range_feet } => {
                if !allow_feature_passives || *range_feet == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-hunted-sense",
                        message: "Hunted sensing requires an atomic feature and a positive range"
                            .into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::StudyCreatureTracks => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "creature track study must be declared by an atomic feature"
                            .into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::ArmorClassBonusWhileEquipped { bonus, .. } => {
                if !allow_feature_passives || *bonus == 0 || *bonus > 10 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-equipped-armor-class-bonus",
                        message: "equipped armor class bonuses must be declared by a feature and be between 1 and 10".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::IgnoreArmorStrengthSpeedPenalty => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-armor-speed-exemption",
                        message: "armor speed exemptions must be granted by a feature".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::OffhandWeaponAbilityModifier => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-offhand-ability-modifier",
                        message: "offhand ability modifiers must be granted by a feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::WeaponDamageBonusWhileEquipped { bonus, .. }
            | AtomicEffect::WeaponDamageBonusWhileSoleWeaponEquipped { bonus, .. } => {
                if !allow_feature_passives || *bonus == 0 || *bonus > 10 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-equipped-weapon-damage-bonus",
                        message: "equipped weapon damage bonuses must be declared by a feature and be between 1 and 10".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::WeaponAttackBonusWhileEquipped { bonus, .. } => {
                if !allow_feature_passives || *bonus == 0 || *bonus > 10 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-equipped-weapon-attack-bonus",
                        message: "equipped weapon attack bonuses must be declared by a feature and be between 1 and 10".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::RerollLowWeaponDamageDiceWhileEquipped { maximum, .. } => {
                if !allow_feature_passives || !(1..=10).contains(maximum) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-equipped-weapon-damage-reroll",
                        message: "weapon damage rerolls must be declared by a feature with a positive threshold up to 10".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::LunarTransformation { alignment } => {
                if !allow_feature_passives || alignment.trim().is_empty() {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-lunar-transformation",
                        message: "lunar transformation requires an atomic feature and a nonempty alignment".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::LunarRecovery {
                ability,
                score_penalty,
                exhaustion_levels,
                days_after: _,
            } => {
                if !abilities.contains(ability.as_str()) {
                    missing_reference("lunar recovery ability", ability, diagnostics);
                }
                if !allow_feature_passives || *score_penalty == 0 || *exhaustion_levels == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-lunar-recovery",
                        message: "lunar recovery requires a feature and positive penalty and exhaustion values".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::SetStandingMovementCost(feet) => {
                if !allow_feature_passives || *feet == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-standing-cost",
                        message: "standing costs must be positive and declared on a feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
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
            AtomicEffect::PreventSurpriseWhileConscious => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "surprise protection must be declared on a feature".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::SenseIntelligentAttitudes => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "attitude sensing must be declared on a feature".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::SenseHitPointsAfterObservation { seconds } => {
                if !allow_feature_passives || *seconds == 0 || *seconds > 3600 || seconds % 6 != 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-hit-point-sensing",
                        message: "hit point sensing must be a feature with an observation time of 6 to 3600 seconds in whole rounds".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::GrantForesight {
                classes: configured_classes,
                rolls,
                improved_at_level,
                improved_rolls,
            } => {
                let mut seen = BTreeSet::new();
                for class in configured_classes {
                    if !classes.contains(class.as_str()) {
                        missing_reference("foresight class", class, diagnostics);
                    }
                    if !seen.insert(class) {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "ruleset.invalid-foresight",
                            message: "foresight classes must be unique".to_owned(),
                            path: None,
                        });
                    }
                }
                if !allow_feature_passives
                    || configured_classes.is_empty()
                    || !(1..=4).contains(rolls)
                    || !(1..=20).contains(improved_at_level)
                    || *improved_rolls < *rolls
                    || *improved_rolls > 4
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-foresight",
                        message: "foresight must be a feature with a valid class, level, and one to four rolls".to_owned(),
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
            AtomicEffect::GrantAbilityChoice {
                allowed_abilities, ..
            } => {
                let mut seen = BTreeSet::new();
                for ability in allowed_abilities {
                    if !abilities.contains(ability.as_str()) {
                        missing_reference("ability choice", ability, diagnostics);
                    }
                    if !seen.insert(ability) {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "ruleset.duplicate-ability-choice",
                            message: format!("ability choice repeats `{ability}`"),
                            path: None,
                        });
                    }
                }
            }
            AtomicEffect::SetCreatureSize(_)
            | AtomicEffect::IncreaseCarryingSize(_)
            | AtomicEffect::MoveThroughLargerCreatures
            | AtomicEffect::IgnoreClimbingMovementCost => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "movement and size effects must be declared on a feature"
                            .to_owned(),
                        path: None,
                    });
                }
                if matches!(effect, AtomicEffect::IncreaseCarryingSize(0 | 5..)) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-carrying-size-increase",
                        message: "carrying size increases must be between one and four categories"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::AdjustAbility { ability, .. }
            | AtomicEffect::SetCastingAbility(ability)
                if !abilities.contains(ability.as_str()) =>
            {
                missing_reference("effect ability", ability, diagnostics);
            }
            AtomicEffect::GrantFeature(feature) if !features.contains(feature.as_str()) => {
                missing_reference("effect feature", feature, diagnostics);
            }
            AtomicEffect::GrantMetamagicOption(option)
                if !metamagic_options.contains(option.as_str()) =>
            {
                missing_reference("feature Metamagic option", option, diagnostics);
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
                        message: "save-advantage condition and exclusion tags must differ"
                            .to_owned(),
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
                validate_magic_save_advantage_effect(
                    abilities,
                    allow_feature_passives,
                    diagnostics,
                );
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
                            message: format!(
                                "proficient-check d20 floor repeats ability `{ability}`"
                            ),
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
                        message:
                            "proficient-check d20 floors must be declared by an atomic feature"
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
                            message: format!(
                                "ability-check Advantage repeats situation tag `{tag:?}`"
                            ),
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
                            message: format!(
                                "skill-check Advantage references missing ability `{id}`"
                            ),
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
                            message: format!(
                                "skill-check Advantage repeats situation tag `{tag:?}`"
                            ),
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
            AtomicEffect::BonusSpellHealing {
                minimum_spell_level,
                base_bonus,
                bonus_per_spell_level,
            } => {
                if !(1..=9).contains(minimum_spell_level)
                    || u32::from(*base_bonus) + u32::from(*bonus_per_spell_level) * 9
                        > i16::MAX as u32
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-spell-healing-bonus",
                        message: "spell-healing bonuses need a minimum level from 1 through 9 and a maximum bonus within the supported range".to_owned(),
                        path: None,
                    });
                }
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "spell-healing bonuses must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::BonusSpellDamageDice { dice } => {
                if dice.is_empty()
                    || dice
                        .iter()
                        .any(|group| group.count == 0 || group.sides == 0)
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-spell-damage-bonus-dice",
                        message: "spell damage bonuses must contain positive dice groups"
                            .to_owned(),
                        path: None,
                    });
                }
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "spell damage bonuses must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::ResistDamageType { .. } => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "damage resistance must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::VulnerableToDamageType { .. } => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "damage vulnerability must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::ImmuneToDamageType { .. } => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "damage immunity must be declared by an atomic feature".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::DoubleCharmAreaSize => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "Charm area size bonuses must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::BonusHalfDexterityToSpellAttack
            | AtomicEffect::ReduceCoverForRangedSpellAttacks => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "spell attack bonuses must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::BonusProficiencyToUnarmedStrikeDamage => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message:
                            "unarmed strike damage bonuses must be declared by an atomic feature"
                                .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::UnarmedStrikeDamageDie(sides) => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "unarmed damage dice must be granted by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
                if !(2..=20).contains(sides) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-unarmed-damage-die",
                        message: "unarmed damage dice must have two through twenty sides"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::AllowWandlessCasting { spells: allowed } => {
                let unique: BTreeSet<_> = allowed.iter().collect();
                if !allow_feature_passives
                    || allowed.is_empty()
                    || unique.len() != allowed.len()
                    || allowed.iter().any(|spell| !spells.contains(spell.as_str()))
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-wandless-casting",
                        message: "wandless casting requires a feature with unique, defined spells"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::IgnoreBroomstickFlightAttackDisadvantage => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "broomstick flight benefits must be granted by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::GrantAttackAdvantageAgainstGrappled
            | AtomicEffect::GrantBonusGrappleAfterUnarmedHit
            | AtomicEffect::GrantGrapplePin
            | AtomicEffect::GrantGrappleTakedown
            | AtomicEffect::GrantGrappleDisarm => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "grapple benefits must be granted by an atomic feature".to_owned(),
                        path: None,
                    });
                }
                if matches!(effect, AtomicEffect::GrantGrapplePin)
                    && condition_definitions
                        .iter()
                        .filter(|condition| condition.tags.contains(&ConditionTag::GrapplePin))
                        .count()
                        != 1
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-grapple-pin-condition",
                        message: "Pin requires exactly one grapple-linked condition".to_owned(),
                        path: None,
                    });
                }
                if matches!(effect, AtomicEffect::GrantGrappleTakedown)
                    && !condition_tags.contains(&ConditionTag::Prone)
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.missing-takedown-prone-condition",
                        message: "Takedown requires a Prone condition".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::ClassHealing {
                class,
                resource,
                die_sides,
            } => {
                if !allow_feature_passives || !(2..=100).contains(die_sides) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-class-healing",
                        message: "class healing must be an atomic feature with a valid die"
                            .to_owned(),
                        path: None,
                    });
                }
                if !classes.contains(class.as_str()) {
                    missing_reference("class healing class", class, diagnostics);
                }
                if !resources.contains(resource.as_str()) || !effects.iter().any(|effect| {
                    matches!(effect, AtomicEffect::GrantResource { resource: granted, .. } if granted == resource)
                }) {
                    missing_reference("class healing granted resource", resource, diagnostics);
                }
            }
            AtomicEffect::AttackActionAttackCount { attacks } => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "Attack action counts must be granted by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
                if !(2..=20).contains(attacks) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-attack-action-count",
                        message: "Attack action counts must be from two through twenty".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::IncreaseTaggedSpellLevel { levels, .. } => {
                if !allow_feature_passives || !(1..=9).contains(levels) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "Tagged spell level increases must be granted by an atomic feature and range from one through nine".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::ExtendHealingSpellRange => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "Healing spell range bonuses must be granted by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::AllowHealingSpellsOnBeasts => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message:
                            "Healing spells targeting beasts must be granted by an atomic feature"
                                .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::RitualCasting => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "ritual casting must be granted by an atomic feature".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::DeflectIncomingSpell {
                sorcery_points_per_spell_level,
                redirection_range_feet,
            } => {
                if *sorcery_points_per_spell_level == 0 || *redirection_range_feet == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-spell-deflection",
                        message: "spell deflection needs a positive Sorcery Point cost and redirection range"
                            .to_owned(),
                        path: None,
                    });
                }
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "spell deflection must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::GrantWrittenCiphers {
                ability,
                proficiency,
            } => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-cipher-feature",
                        message: "written cipher creation must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
                if !abilities.contains(ability.as_str()) {
                    missing_reference("cipher ability", ability, diagnostics);
                }
                if !derived.contains(proficiency.as_str()) {
                    missing_reference("cipher proficiency bonus", proficiency, diagnostics);
                }
            }
            AtomicEffect::RecallSeenScenes { days } => {
                if !allow_feature_passives || *days == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-scene-recall",
                        message: "scene recall must be an atomic feature with a positive day count"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::KnowNorthAndDaylight => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "direction knowledge must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::ProtectRestingGroupWhileWatching => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-rest-watch-feature",
                        message: "resting group protection must be declared by an atomic feature"
                            .into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::IgnoreDifficultTerrainWhileTraveling => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-terrain-travel-feature",
                        message: "Ignoring difficult terrain while traveling must be declared by an atomic feature".into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::RerollLowHitDice => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-hit-die-reroll",
                        message: "Hit Die rerolls must be declared by an atomic feature".into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::MinimumHitDieHealing {
                ability_multiplier,
                minimum,
            } => {
                if !allow_feature_passives || *ability_multiplier == 0 || *minimum == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-hit-die-healing",
                        message: "a Hit Die healing floor must be an atomic feature with a positive multiplier and minimum".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::GrantResource { resource, maximum } => {
                if !resources.contains(resource.as_str()) {
                    missing_reference("effect resource", resource, diagnostics);
                }
                validate_formula(
                    maximum,
                    abilities,
                    classes,
                    magic_profiles,
                    derived,
                    diagnostics,
                );
            }
            AtomicEffect::ResistOneConditionOncePerLongRest { resource } => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-condition-resistance",
                        message: "condition resistance must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
                if !effects.iter().any(|candidate| {
                    matches!(
                        candidate,
                        AtomicEffect::GrantResource {
                            resource: granted_resource,
                            ..
                        } if granted_resource == resource
                    )
                }) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-condition-resistance-resource",
                        message: "condition resistance features must grant their tracked resource"
                            .to_owned(),
                        path: None,
                    });
                }
                if !rest_recovery_resources.contains(resource.as_str()) {
                    missing_reference(
                        "long-rest condition-resistance resource",
                        resource,
                        diagnostics,
                    );
                }
            }
            AtomicEffect::HeroicInspiration { resource } => {
                if !allow_feature_passives
                    || !effects.iter().any(|candidate| {
                        matches!(candidate,
                        AtomicEffect::GrantResource {
                            resource: granted,
                            maximum: storyforge_core::RuleFormula::Constant(1),
                        } if granted == resource)
                    })
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-heroic-inspiration",
                        message: "Heroic Inspiration must be a feature that grants one unit of its resource".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::CalmBeast {
                resource,
                skill,
                dc,
                condition,
            } => {
                let valid_resource = rest_recovery_resources.contains(resource.as_str())
                    && effects.iter().any(|effect| matches!(effect,
                        AtomicEffect::GrantResource { resource: granted, maximum: storyforge_core::RuleFormula::Constant(1) }
                        if granted == resource));
                let valid_condition = condition_definitions.iter().any(|definition| {
                    definition.id == *condition
                        && definition.prevents_hostile_actions
                        && definition.ends_when_harmed_by_player
                        && definition
                            .tags
                            .contains(&storyforge_core::ConditionTag::UntilHarmed)
                });
                if !allow_feature_passives
                    || !valid_resource
                    || !skills.contains(skill.as_str())
                    || !(1..=30).contains(dc)
                    || !valid_condition
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-calm-beast",
                        message: "Beast calming requires an atomic feature, a single recoverable use, a skill, a valid DC, and a persistent harm-ended condition".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::CharmHumanoid {
                resource,
                range_feet,
                save_ability,
                save_dc,
                condition,
                duration_rounds,
                ..
            } => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-charm-action",
                        message: "humanoid charm actions must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
                if !effects.iter().any(|candidate| {
                    matches!(
                        candidate,
                        AtomicEffect::GrantResource {
                            resource: granted_resource,
                            ..
                        } if granted_resource == resource
                    )
                }) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-charm-resource",
                        message: "humanoid charm features must grant their tracked resource"
                            .to_owned(),
                        path: None,
                    });
                }
                if !rest_recovery_resources.contains(resource.as_str()) {
                    missing_reference("long-rest charm resource", resource, diagnostics);
                }
                if !abilities.contains(save_ability.as_str()) {
                    missing_reference("charm saving throw ability", save_ability, diagnostics);
                }
                if !conditions.contains(condition.as_str()) {
                    missing_reference("charm condition", condition, diagnostics);
                }
                if let Some(definition) = condition_definitions
                    .iter()
                    .find(|definition| definition.id == *condition)
                    && !(definition.prevents_hostile_actions
                        && definition.ends_when_harmed_by_player)
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-charm-condition",
                        message: "humanoid charm conditions must suppress hostile responses and end when the player harms the target".to_owned(),
                        path: None,
                    });
                }
                if *range_feet == 0 || *duration_rounds == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-charm-action",
                        message: "humanoid charm actions need a positive range and duration"
                            .to_owned(),
                        path: None,
                    });
                }
                validate_formula(
                    save_dc,
                    abilities,
                    classes,
                    magic_profiles,
                    derived,
                    diagnostics,
                );
            }
            AtomicEffect::GrantFreeSpellCast {
                resource,
                cast_level,
                ..
            } => validate_free_spell_cast_effect(resource, *cast_level, resources, diagnostics),
            AtomicEffect::GrantAtWillSpellCast { spell, .. } => {
                if allow_feature_passives || !spells.contains(spell.as_str()) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-at-will-spell",
                        message: format!(
                            "at-will casting requires a known spell choice: `{spell}`"
                        ),
                        path: None,
                    });
                }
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
                validate_formula(
                    maximum,
                    abilities,
                    classes,
                    magic_profiles,
                    derived,
                    diagnostics,
                );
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
            AtomicEffect::GrantItem(item) if !items.contains(item.as_str()) => {
                missing_reference("effect inventory item", item, diagnostics);
            }
            AtomicEffect::AddModifier { value, .. } => {
                validate_formula(
                    value,
                    abilities,
                    classes,
                    magic_profiles,
                    derived,
                    diagnostics,
                );
            }
            AtomicEffect::SetHitDie { sides } if *sides < 2 => diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-hit-die",
                message: "hit die must have at least two sides".to_owned(),
                path: None,
            }),
            AtomicEffect::GrantMetamorphMagic
            | AtomicEffect::IgnoreFastTravelPassivePenalty
            | AtomicEffect::AdjustAbility { .. }
            | AtomicEffect::GrantProficiency { .. }
            | AtomicEffect::GrantFeature(_)
            | AtomicEffect::GrantMetamagicOption(_)
            | AtomicEffect::AllowLeveledActionSpellAfterQuickened
            | AtomicEffect::GrantConcentrationSaveAdvantage
            | AtomicEffect::GrantChoice { .. }
            | AtomicEffect::SetCastingAbility(_)
            | AtomicEffect::SetHitDie { .. }
            | AtomicEffect::LearnSpell(_)
            | AtomicEffect::LearnRecipe(_)
            | AtomicEffect::GrantItem(_) => {}
        }
    }
}

fn validate_save_advantage_effect(
    tag: storyforge_core::ConditionTag,
    condition_tags: &BTreeSet<storyforge_core::ConditionTag>,
    allow_feature_passives: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !condition_tags.contains(&tag) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.missing-condition-tag",
            message: format!(
                "save-advantage effect references condition tag `{tag:?}` with no matching condition"
            ),
            path: None,
        });
    }
    if !allow_feature_passives {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-passive-feature-effect",
            message: "save-advantage effects must be declared by an atomic feature".to_owned(),
            path: None,
        });
    }
}

fn validate_magic_save_advantage_effect(
    abilities: &[Ability],
    allow_feature_passives: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if abilities.is_empty() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.empty-magic-save-abilities",
            message: "magic-save advantage effects must name at least one ability".to_owned(),
            path: None,
        });
    }
    if abilities.iter().copied().collect::<BTreeSet<_>>().len() != abilities.len() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.duplicate-magic-save-ability",
            message: "magic-save advantage abilities must not be repeated".to_owned(),
            path: None,
        });
    }
    if !allow_feature_passives {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-passive-feature-effect",
            message: "magic-save advantage effects must be declared by an atomic feature"
                .to_owned(),
            path: None,
        });
    }
}

fn validate_free_spell_cast_effect(
    resource: &ContentId,
    cast_level: u8,
    resources: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !resources.contains(resource.as_str()) {
        missing_reference("free-spell-cast resource", resource, diagnostics);
    }
    if !(1..=9).contains(&cast_level) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-free-spell-cast-level",
            message: format!(
                "free spell cast for resource `{resource}` must use a slot level from one to nine"
            ),
            path: None,
        });
    }
}
