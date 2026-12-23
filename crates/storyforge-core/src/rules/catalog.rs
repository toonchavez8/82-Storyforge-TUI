//! The ruleset catalog and its query helpers.

use super::{
    AbilityDefinition, AtomicEffect, BTreeMap, BonusSpellGrant, CharacterAggregate,
    CharacterOptionDefinition, ClassDefinition, ClassMagicProfile, ClassMulticlassEntry,
    ConditionAbilityCheckAdvantage, ConditionAbilityCheckDisadvantage, ConditionAbilityScoreFloor,
    ConditionDamageImmunity, ConditionDamageResistance, ConditionDamageVulnerability,
    ConditionDefinition, ConditionSavingThrowAdvantageExcept, ConditionSkillCheckAdvantage,
    ConditionSkillCheckBonus, ConditionSkillCheckDisadvantage, ContentId,
    CreationCategoryDefinition, CreationStepDefinition, DerivedDefinition, Deserialize,
    ExhaustionRules, FeatureDefinition, HitDiceProfile, ItemConditionAntidote, ItemDefinition,
    MagicItemIdentification, ResourceDefinition, RulesetCapabilities, Serialize, SkillDefinition,
    SpellDefinition,
};

/// All atomic character content loaded from a ruleset catalog.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesetCatalog {
    /// Manifest capabilities supplied by the content loader at runtime.
    ///
    /// The manifest owns these values. Standalone catalog serialization omits
    /// them, and callers constructing catalogs directly must supply them when
    /// enabling multiclass advancement.
    #[serde(skip)]
    pub runtime_capabilities: Option<RulesetCapabilities>,
    /// Number of days in a natural year. Absence leaves natural aging unconfigured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aging_year_days: Option<u16>,
    /// Optional travel pace and passive observation rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub travel_pace: Option<crate::TravelPaceRules>,
    /// Optional rules for spending Hit Dice to heal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hit_dice: Option<HitDiceProfile>,
    /// Whether ordinary spellcasting requires a wand in this ruleset.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub requires_wand: bool,
    /// Optional cover bonuses for tactical battlefields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<crate::CoverRules>,
    /// Optional identification details for unique magic consumables.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub magic_item_identifications: Vec<MagicItemIdentification>,
    /// Optional fifth-edition carrying calculation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carrying: Option<crate::CarryingRules>,
    /// Optional item weights in half pounds. A nonempty map enables weight limits.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub inventory_weights_half_pounds: BTreeMap<ContentId, u32>,
    /// Ability definitions.
    #[serde(default)]
    pub abilities: Vec<AbilityDefinition>,
    /// Skill definitions.
    #[serde(default)]
    pub skills: Vec<SkillDefinition>,
    /// Creation categories.
    #[serde(default)]
    pub creation_categories: Vec<CreationCategoryDefinition>,
    /// Ordered character-creation screens. Empty means a legacy host flow.
    #[serde(default)]
    pub creation_steps: Vec<CreationStepDefinition>,
    /// Selectable character options.
    #[serde(default)]
    pub options: Vec<CharacterOptionDefinition>,
    /// Typed items that may be granted to a character's inventory.
    #[serde(default)]
    pub items: Vec<ItemDefinition>,
    /// Reusable atomic features.
    #[serde(default)]
    pub features: Vec<FeatureDefinition>,
    /// Ruleset-specific resources.
    #[serde(default)]
    pub resources: Vec<ResourceDefinition>,
    /// Spells and magical techniques available to the ruleset.
    #[serde(default)]
    pub spells: Vec<SpellDefinition>,
    /// Automatic spells granted by selected options or features at slot levels.
    #[serde(default)]
    pub bonus_spell_grants: Vec<BonusSpellGrant>,
    /// Conditions with mechanics supported by the current combat engine.
    #[serde(default)]
    pub conditions: Vec<ConditionDefinition>,
    /// Item conditions that counter other item conditions while active.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub item_condition_antidotes: Vec<ItemConditionAntidote>,
    /// Skill checks granted advantage by active conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_skill_check_advantages: Vec<ConditionSkillCheckAdvantage>,
    /// Extra dice on specific skill checks while conditions are active.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_skill_check_bonuses: Vec<ConditionSkillCheckBonus>,
    /// Skill checks disadvantaged by active conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_skill_check_disadvantages: Vec<ConditionSkillCheckDisadvantage>,
    /// Ability checks advantaged by active conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_ability_check_advantages: Vec<ConditionAbilityCheckAdvantage>,
    /// Ability checks disadvantaged by active conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_ability_check_disadvantages: Vec<ConditionAbilityCheckDisadvantage>,
    /// Saving throw advantages with an excluded condition tag.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_saving_throw_advantage_excepts: Vec<ConditionSavingThrowAdvantageExcept>,
    /// Effective ability score minimums granted by active conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_ability_score_floors: Vec<ConditionAbilityScoreFloor>,
    /// Damage type resistances granted by active conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_damage_resistances: Vec<ConditionDamageResistance>,
    /// Damage types prevented by active conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_damage_immunities: Vec<ConditionDamageImmunity>,
    /// Damage type vulnerabilities granted by active conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_damage_vulnerabilities: Vec<ConditionDamageVulnerability>,
    /// Named values used by formulas and generic character sheets.
    #[serde(default)]
    pub derived: Vec<DerivedDefinition>,
    /// Multiclassable class definitions.
    #[serde(default)]
    pub classes: Vec<ClassDefinition>,
    /// Classes whose first level can be entered during play.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub multiclass_entries: Vec<ClassMulticlassEntry>,
    /// Runtime spellcasting profiles keyed by class.
    #[serde(default)]
    pub magic_profiles: Vec<ClassMagicProfile>,
    /// Optional XP requirements and rewards available to campaign choices.
    #[serde(default)]
    pub experience: ExperienceRules,
    /// Optional edition-specific exhaustion behavior.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exhaustion: Option<ExhaustionRules>,
}

/// Advancement thresholds and named experience rewards supplied by a pack.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExperienceRules {
    /// Cumulative XP by character level, starting with zero at level one.
    /// An empty table leaves advancement under manual campaign control.
    #[serde(default)]
    pub thresholds: Vec<u32>,
    /// Positive awards that scene effects can grant once per character's run.
    #[serde(default)]
    pub awards: BTreeMap<ContentId, u32>,
}

impl ExperienceRules {
    /// Looks up the cumulative XP required to enter a character level.
    #[must_use]
    pub fn threshold_for_level(&self, level: u8) -> Option<u32> {
        self.thresholds
            .get(usize::from(level.checked_sub(1)?))
            .copied()
    }

    /// Checks the XP gate shared by the level-up workflow and engine.
    ///
    /// # Errors
    ///
    /// Returns the remaining XP or a missing threshold in an XP-based pack.
    pub fn validate_level_up(&self, current_xp: u32, next_level: u8) -> Result<(), String> {
        if self.thresholds.is_empty() {
            return Ok(());
        }
        let required = self
            .threshold_for_level(next_level)
            .ok_or_else(|| format!("No XP threshold is configured for level {next_level}."))?;
        if current_xp < required {
            return Err(format!(
                "Level {next_level} requires {required} XP. You have {current_xp} XP.",
            ));
        }
        Ok(())
    }

    /// Projects a named award at the given XP total before claims are applied.
    ///
    /// # Errors
    ///
    /// Returns an error for an unknown or zero award, or an overflowing total.
    pub fn plan_award(
        &self,
        reward: &ContentId,
        previous: u32,
    ) -> Result<crate::ExperienceAward, String> {
        let amount = self
            .awards
            .get(reward)
            .copied()
            .filter(|amount| *amount > 0)
            .ok_or_else(|| format!("XP reward `{reward}` has no positive configured award."))?;
        let current = previous
            .checked_add(amount)
            .ok_or_else(|| "The XP award exceeds the maximum total.".to_owned())?;
        Ok(crate::ExperienceAward {
            reward: reward.clone(),
            previous,
            current,
        })
    }
}

impl RulesetCatalog {
    /// Returns the die for an enabled class hit point progression.
    #[must_use]
    pub fn level_up_hit_die(&self, class_id: &ContentId) -> Option<u8> {
        let class = self.classes.iter().find(|class| &class.id == class_id)?;
        class.hit_point_ability.as_ref()?;
        u8::try_from(class.hit_die).ok().filter(|sides| *sides >= 2)
    }

    /// Returns the base level and preparation policy of a selected at-will spell.
    #[must_use]
    pub fn at_will_spell_cast(
        &self,
        character: &CharacterAggregate,
        spell_id: &ContentId,
    ) -> Option<(u8, bool)> {
        if !character.spellcasting.known_spells.contains(spell_id) {
            return None;
        }
        let option = self.options.iter().find(|option| {
            &option.id == spell_id
                && character
                    .selections
                    .get(&option.category)
                    .is_some_and(|selected| selected.contains(spell_id))
        })?;
        let always_prepared = option.effects.iter().find_map(|effect| match effect {
            AtomicEffect::GrantAtWillSpellCast {
                spell,
                always_prepared,
                ..
            } if spell == spell_id => Some(*always_prepared),
            _ => None,
        })?;
        let level = self
            .spells
            .iter()
            .find(|spell| &spell.id == spell_id)?
            .level;
        (level > 0).then_some((level, always_prepared))
    }

    /// Whether an active spell choice prepares this spell without using capacity.
    #[must_use]
    pub fn is_always_prepared_spell(
        &self,
        character: &CharacterAggregate,
        spell: &ContentId,
    ) -> bool {
        self.at_will_spell_cast(character, spell)
            .is_some_and(|(_, always_prepared)| always_prepared)
            || (character.spellcasting.known_spells.contains(spell)
                && self.options.iter().any(|option| {
                    &option.id == spell
                        && character
                            .selections
                            .get(&option.category)
                            .is_some_and(|selected| selected.contains(spell))
                        && option.effects.iter().any(|effect| {
                            matches!(
                                effect,
                                AtomicEffect::GrantFreeSpellCast {
                                    always_prepared: true,
                                    ..
                                }
                            )
                        })
                }))
    }

    /// Returns a selected spell's available slot-free cast resource and level.
    ///
    /// The option must be selected, its spell must be known, and the resource
    /// granted by its typed effect must have an available use. At-will casts
    /// use the spell ID as their resource marker and consume no resource.
    #[must_use]
    pub fn available_free_spell_cast(
        &self,
        character: &CharacterAggregate,
        spell_id: &ContentId,
    ) -> Option<(ContentId, u8)> {
        if let Some((level, _)) = self.at_will_spell_cast(character, spell_id) {
            return Some((spell_id.clone(), level));
        }
        if !character.spellcasting.known_spells.contains(spell_id)
            || !character
                .selections
                .values()
                .any(|selections| selections.contains(spell_id))
        {
            return None;
        }
        let option = self.options.iter().find(|option| &option.id == spell_id)?;
        let (resource, cast_level) = option.effects.iter().find_map(|effect| match effect {
            AtomicEffect::GrantFreeSpellCast {
                resource,
                cast_level,
                ..
            } => Some((resource, *cast_level)),
            _ => None,
        })?;
        let current = character.resources.get(resource)?;
        (current.current > 0 && current.maximum > 0).then(|| (resource.clone(), cast_level))
    }
}
