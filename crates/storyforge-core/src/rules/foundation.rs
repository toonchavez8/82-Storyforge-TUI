//! Rules editions, capabilities, and ability definitions.

use super::{ContentId, Deserialize, Serialize};

/// Supported families of d20 rules represented by a ruleset pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RulesEdition {
    /// Classic fifth-edition rules first published in 2014.
    Dnd5e2014,
    /// Revised fifth-edition rules first published in 2024.
    Dnd5e2024,
    /// Wands & Wizards adaptation built on the 2014 chassis.
    WandsAndWizards,
    /// A user-authored rules family.
    Custom,
}

/// Runtime capabilities declared by one ruleset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesetCapabilities {
    /// Whether one character may hold levels in multiple classes.
    pub multiclass: bool,
    /// Highest supported total character level.
    pub maximum_level: u8,
    /// Highest supported spell level.
    pub maximum_spell_level: u8,
    /// Maximum simultaneously attuned items, or `None` when the pack does not
    /// define attunement.
    #[serde(default)]
    pub attunement_limit: Option<u8>,
}

/// A profile-defined effect applied at or above one exhaustion level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExhaustionPenalty {
    /// First level at which the penalty applies.
    pub minimum_level: u8,
    /// Typed penalty understood by the shared engine.
    pub effect: ExhaustionPenaltyEffect,
}

/// Supported declarative exhaustion penalties.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExhaustionPenaltyEffect {
    /// Disadvantage on ability checks.
    DisadvantageOnAbilityChecks,
    /// Halve the creature's movement speed.
    HalveSpeed,
    /// Disadvantage on attack rolls and saving throws.
    DisadvantageOnAttacksAndSaves,
    /// Halve the creature's maximum hit points.
    HalveMaximumHitPoints,
    /// The creature's movement speed becomes zero.
    SpeedZero,
    /// Subtract a fixed amount per exhaustion level from every d20 test.
    D20TestPenaltyPerLevel {
        /// Points subtracted per level.
        points: u8,
    },
    /// Reduce speed by a fixed distance per exhaustion level.
    SpeedReductionPerLevel {
        /// Feet subtracted per level.
        feet: u8,
    },
}

/// Edition-specific exhaustion rules supplied by a ruleset pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExhaustionRules {
    /// Highest exhaustion level represented by the ruleset.
    pub maximum_level: u8,
    /// Level at which the creature dies.
    pub death_level: u8,
    /// Levels removed when a qualifying long rest finishes.
    pub long_rest_recovery_levels: u8,
    /// Whether long-rest recovery requires food and drink during the rest.
    #[serde(default)]
    pub long_rest_requires_food_and_drink: bool,
    /// Cumulative penalties; every entry applies once `minimum_level` is met.
    #[serde(default)]
    pub penalties: Vec<ExhaustionPenalty>,
}

/// Exhaustion consequences resolved for one current level.
#[expect(
    clippy::struct_excessive_bools,
    reason = "ruleset penalties are independent and may apply at the same level"
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExhaustionEffects {
    /// Ability checks roll with disadvantage.
    pub ability_check_disadvantage: bool,
    /// Attack rolls and saving throws roll with disadvantage.
    pub attack_and_save_disadvantage: bool,
    /// Speed is halved before flat reductions are applied.
    pub speed_halved: bool,
    /// Speed is reduced to zero.
    pub speed_zero: bool,
    /// Maximum hit points are halved.
    pub maximum_hit_points_halved: bool,
    /// Fixed penalty subtracted from each d20 test.
    pub d20_test_penalty: u16,
    /// Fixed speed reduction in feet.
    pub speed_reduction_feet: u16,
    /// The current level has reached the profile's death threshold.
    pub dead: bool,
}

impl ExhaustionRules {
    /// Resolves the cumulative exhaustion effects for a creature's level.
    #[must_use]
    pub fn effects_at_level(&self, level: u8) -> ExhaustionEffects {
        let active_level = level.min(self.maximum_level);
        let mut effects = ExhaustionEffects {
            dead: level >= self.death_level,
            ..ExhaustionEffects::default()
        };
        for penalty in &self.penalties {
            if active_level < penalty.minimum_level {
                continue;
            }
            match &penalty.effect {
                ExhaustionPenaltyEffect::DisadvantageOnAbilityChecks => {
                    effects.ability_check_disadvantage = true;
                }
                ExhaustionPenaltyEffect::HalveSpeed => effects.speed_halved = true,
                ExhaustionPenaltyEffect::DisadvantageOnAttacksAndSaves => {
                    effects.attack_and_save_disadvantage = true;
                }
                ExhaustionPenaltyEffect::HalveMaximumHitPoints => {
                    effects.maximum_hit_points_halved = true;
                }
                ExhaustionPenaltyEffect::SpeedZero => effects.speed_zero = true,
                ExhaustionPenaltyEffect::D20TestPenaltyPerLevel { points } => {
                    effects.d20_test_penalty = effects
                        .d20_test_penalty
                        .saturating_add(u16::from(*points).saturating_mul(u16::from(active_level)));
                }
                ExhaustionPenaltyEffect::SpeedReductionPerLevel { feet } => {
                    effects.speed_reduction_feet = effects
                        .speed_reduction_feet
                        .saturating_add(u16::from(*feet).saturating_mul(u16::from(active_level)));
                }
            }
        }
        effects
    }

    /// Returns the maximum hit points after applying this profile's effects
    /// at `level` to an otherwise-normal maximum.
    #[must_use]
    pub fn maximum_hit_points_at_level(&self, level: u8, normal_maximum: i32) -> i32 {
        if self.effects_at_level(level).maximum_hit_points_halved {
            (normal_maximum / 2).max(1)
        } else {
            normal_maximum
        }
    }
}

/// One configurable ability score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbilityDefinition {
    /// Stable ability identifier.
    pub id: ContentId,
    /// Character-sheet label.
    pub title: String,
    /// Compact character-sheet label.
    pub abbreviation: String,
    /// Lowest legal player score.
    pub minimum: i16,
    /// Highest legal player score.
    pub maximum: i16,
}

/// One skill and the ability used by its default check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillDefinition {
    /// Stable skill identifier.
    pub id: ContentId,
    /// Character-sheet label.
    pub title: String,
    /// Ability used when no rule overrides the check.
    pub ability: ContentId,
    /// Alternate source or import names.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Author-facing summary of the skill's purpose.
    #[serde(default)]
    pub description: String,
}
