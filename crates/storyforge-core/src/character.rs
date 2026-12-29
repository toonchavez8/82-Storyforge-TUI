use serde::{Deserialize, Serialize};

use crate::ContentId;

/// The six classic ability scores used throughout the game.
///
/// These are the raw numbers that feed into modifiers, saves, and skill checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Ability {
    /// Physical power and melee effectiveness.
    Strength,

    /// Agility, reflexes, and armor class contribution.
    Dexterity,

    /// Health, stamina, and hit points per level.
    Constitution,

    /// Reasoning, knowledge, and arcane aptitude.
    Intelligence,

    /// Perception, insight, and willpower in some traditions.
    Wisdom,

    /// Force of personality, social influence, and some magical traditions.
    Charisma,
}

/// How the character channels magic.
///
/// Each style maps to a primary casting ability. That ability determines
/// spell save DCs, attack rolls, and which stats the spell sheet highlights.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CastingStyle {
    /// Raw will and force of personality.
    Willpower,

    /// Disciplined technique and practiced precision.
    Technique,

    /// Analytical understanding and arcane theory.
    Intellect,

    /// Compatibility projection for a ruleset-defined casting ability.
    /// The authoritative ability remains on the generic character aggregate.
    Configured(Option<Ability>),
}

impl CastingStyle {
    /// Returns the ability that drives this casting style.
    ///
    /// A noncasting compatibility projection uses Intelligence as its unused
    /// legacy spellcasting value. The aggregate records the absence of casting.
    #[must_use]
    pub const fn casting_ability(self) -> Ability {
        match self {
            Self::Willpower => Ability::Charisma,
            Self::Technique => Ability::Wisdom,
            Self::Intellect => Ability::Intelligence,
            Self::Configured(ability) => match ability {
                Some(ability) => ability,
                None => Ability::Intelligence,
            },
        }
    }
}

/// The six ability scores that define a finished character.
///
/// Scores are stored as `u8` but validated to the 3-20 range expected for
/// player characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbilityScores {
    /// Strength score.
    pub strength: u8,

    /// Dexterity score.
    pub dexterity: u8,

    /// Constitution score.
    pub constitution: u8,

    /// Intelligence score.
    pub intelligence: u8,

    /// Wisdom score.
    pub wisdom: u8,

    /// Charisma score.
    pub charisma: u8,
}

impl AbilityScores {
    /// Returns the six abilities in their stable character-sheet order.
    #[must_use]
    pub const fn abilities() -> [Ability; 6] {
        [
            Ability::Strength,
            Ability::Dexterity,
            Ability::Constitution,
            Ability::Intelligence,
            Ability::Wisdom,
            Ability::Charisma,
        ]
    }

    /// Creates the minimum legal point-buy array.
    #[must_use]
    pub const fn point_buy_default() -> Self {
        Self {
            strength: 8,
            dexterity: 8,
            constitution: 8,
            intelligence: 8,
            wisdom: 8,
            charisma: 8,
        }
    }

    /// Returns the score assigned to one ability.
    #[must_use]
    pub const fn get(&self, ability: Ability) -> u8 {
        match ability {
            Ability::Strength => self.strength,
            Ability::Dexterity => self.dexterity,
            Ability::Constitution => self.constitution,
            Ability::Intelligence => self.intelligence,
            Ability::Wisdom => self.wisdom,
            Ability::Charisma => self.charisma,
        }
    }

    /// Replaces one ability score.
    pub const fn set(&mut self, ability: Ability, score: u8) {
        match ability {
            Ability::Strength => self.strength = score,
            Ability::Dexterity => self.dexterity = score,
            Ability::Constitution => self.constitution = score,
            Ability::Intelligence => self.intelligence = score,
            Ability::Wisdom => self.wisdom = score,
            Ability::Charisma => self.charisma = score,
        }
    }

    /// Returns the point-buy cost for one score.
    #[must_use]
    pub const fn point_buy_cost(score: u8) -> Option<u8> {
        match score {
            8 => Some(0),
            9 => Some(1),
            10 => Some(2),
            11 => Some(3),
            12 => Some(4),
            13 => Some(5),
            14 => Some(7),
            15 => Some(9),
            _ => None,
        }
    }

    /// Returns the total points spent by this array.
    #[must_use]
    pub fn point_buy_cost_total(&self) -> u8 {
        Self::abilities()
            .into_iter()
            .filter_map(|ability| Self::point_buy_cost(self.get(ability)))
            .sum()
    }

    /// Checks that every score sits in the supported player range.
    ///
    /// # Errors
    ///
    /// Returns [`CharacterError::AbilityOutOfRange`] when any score is lower
    /// than 3 or greater than 20.
    pub fn validate(&self) -> Result<(), CharacterError> {
        let scores = [
            self.strength,
            self.dexterity,
            self.constitution,
            self.intelligence,
            self.wisdom,
            self.charisma,
        ];

        if scores.into_iter().all(|score| (3..=20).contains(&score)) {
            Ok(())
        } else {
            Err(CharacterError::AbilityOutOfRange)
        }
    }
}

/// Remaining and maximum uses for one spell-slot tier.
///
/// The tier is determined by the slot's index inside [`SpellcastingState`].
/// Index `0` is first-level slots, index `1` is second-level, and so on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellSlotState {
    /// Slots left to cast today.
    pub remaining: u8,

    /// Total slots available at this tier.
    pub maximum: u8,
}

/// Everything a character needs to cast spells.
///
/// This is intentionally separate from the rest of [`PlayerCharacter`] so the
/// spell sheet can work with just this struct when that becomes useful.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellcastingState {
    /// Ability used for spell attack rolls and save DCs.
    pub casting_ability: Ability,

    /// Cantrips the character knows.
    pub known_cantrips: Vec<ContentId>,

    /// All spells the character has learned.
    pub known_spells: Vec<ContentId>,

    /// Spells currently prepared and ready to cast.
    pub prepared_spells: Vec<ContentId>,

    /// Slot counts for each leveled tier, from 1st to 9th.
    pub slots: [SpellSlotState; 9],
}

/// A finished player character.
///
/// This struct only exists after the creation prologue is confirmed. Until
/// then, use [`crate::CharacterDraft`] for unfinished choices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerCharacter {
    /// Character name.
    pub name: String,

    /// Character pronouns.
    pub pronouns: String,

    /// Current level, starting at 1.
    pub level: u8,

    /// Total experience points earned.
    pub experience: u32,

    /// Six ability scores.
    pub abilities: AbilityScores,

    /// Background content ID.
    pub background: ContentId,

    /// Chosen casting style.
    pub casting_style: CastingStyle,

    /// Field of study content ID.
    pub study_interest: ContentId,

    /// Affiliation content ID.
    pub affiliation: ContentId,

    /// Starting equipment package content ID.
    pub equipment_package: ContentId,

    /// Wand content ID.
    pub wand: ContentId,

    /// Companion content ID.
    pub companion: ContentId,

    /// Selected personality trait content IDs.
    pub traits: Vec<ContentId>,

    /// Skill proficiency content IDs.
    pub skill_proficiencies: Vec<ContentId>,

    /// Current hit points.
    pub hp: i32,

    /// Spellcasting details.
    pub spellcasting: SpellcastingState,
}

/// Things that can go wrong when building or validating a character.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CharacterError {
    /// Active features specify incompatible physical sizes.
    #[error("active features specify conflicting creature sizes")]
    ConflictingCreatureSizes,
    /// Name was empty or too long.
    #[error("character name must contain between 1 and 32 visible characters")]
    InvalidName,

    /// One or more ability scores fell outside the supported range.
    #[error("ability scores must be between 3 and 20")]
    AbilityOutOfRange,

    /// The wrong number of personality traits was selected.
    #[error("exactly two personality traits are required")]
    TraitCount,

    /// A required draft field was missing when confirming the character.
    #[error("draft is missing required field `{0}`")]
    MissingField(&'static str),

    /// A generic character attempted to exceed the ruleset level cap.
    #[error("character has reached the ruleset maximum level")]
    MaximumLevel,

    /// The selected ruleset does not permit multiclassing.
    #[error("the selected ruleset does not allow multiclassing")]
    MulticlassNotAllowed,

    /// A class prerequisite was not met.
    #[error("class `{0}` prerequisites are not met")]
    ClassPrerequisites(ContentId),

    /// A selectable option or feature prerequisite was not met.
    #[error("character option or feature `{0}` prerequisites are not met")]
    EffectPrerequisites(ContentId),

    /// A referenced ruleset definition was not found.
    #[error("ruleset reference `{0}` was not found")]
    MissingRuleReference(ContentId),

    /// A hit point formula references a class without a configured hit point ability.
    #[error("class `{0}` has no hit point progression")]
    MissingHitPointProgression(ContentId),

    /// A stored hit point roll does not match the character's class progression.
    #[error("class `{0}` has an invalid hit point roll")]
    InvalidHitPointRoll(ContentId),

    /// A feature recursively granted itself through declarative effects.
    #[error("feature effect cycle detected: {0:?}")]
    FeatureCycle(Vec<ContentId>),

    /// A derived formula recursively referenced itself.
    #[error("derived formula cycle detected: {0:?}")]
    DerivedCycle(Vec<ContentId>),

    /// A class magic formula has no progression row for the character's class level.
    #[error("class `{class_id}` has no magic progression for level {level}")]
    MissingClassMagicProgression {
        /// Class whose formula requested the missing row.
        class_id: ContentId,
        /// Character level in that class.
        level: u8,
    },
    /// A class-level formula has no value for the character's class level.
    #[error("class `{class_id}` has no formula table value for level {level}")]
    MissingClassTableValue {
        /// Class whose table was requested.
        class_id: ContentId,
        /// Character level in that class.
        level: u8,
    },

    /// A formula operation exceeded the supported numeric range.
    #[error("ruleset formula result exceeded the supported numeric range")]
    FormulaOverflow,

    /// Starting currency grants exceeded the supported wallet range.
    #[error("character starting money exceeded the supported currency range")]
    StartingMoneyOverflow,

    /// A migration or pack supplied an invalid content identifier.
    #[error("invalid content ID while building character aggregate: `{0}`")]
    InvalidContentId(String),

    /// A configured creation category has an invalid number of selections.
    #[error(
        "creation category `{category}` has {actual} selections, expected {minimum}..={maximum}"
    )]
    InvalidChoiceCount {
        /// Category being validated.
        category: ContentId,
        /// Actual number of selections.
        actual: usize,
        /// Minimum allowed selections.
        minimum: u8,
        /// Maximum allowed selections.
        maximum: u8,
    },

    /// A creation selection does not belong to the configured category.
    #[error("option `{option}` is not valid for category `{category}`")]
    OptionCategory {
        /// Configured category.
        category: ContentId,
        /// Selected option.
        option: ContentId,
    },

    /// A creation selection does not exist in the ruleset catalog.
    #[error("unknown creation option `{0}`")]
    UnknownOption(ContentId),

    /// A pack-granted ability increase has the wrong number of assignments.
    #[error(
        "ability adjustment grant `{grant_source}` has {actual} assignments, expected {expected}"
    )]
    InvalidAbilityAdjustmentCount {
        /// Option or feature that granted the adjustments.
        grant_source: ContentId,
        /// Number of assignments supplied by the character.
        actual: usize,
        /// Number of assignments required by the grant.
        expected: u8,
    },

    /// An ability increase was assigned outside the grant's allowed abilities.
    #[error("ability adjustment `{grant_source}` cannot target `{ability}`")]
    DisallowedAbilityAdjustment {
        /// Granting option or feature.
        grant_source: ContentId,
        /// Disallowed ability.
        ability: ContentId,
    },

    /// A selected ability adjustment does not reference a configured ability.
    #[error("ability adjustment references unknown ability `{0}`")]
    UnknownAbilityAdjustment(ContentId),

    /// An equipment slot references an item instance not present in inventory.
    #[error("equipped item instance {0:?} is not present in inventory")]
    EquipmentInstanceMissing(crate::ItemInstanceId),

    /// An equipped definition has no unique equipment profile in the ruleset.
    #[error("item `{0}` has no unique equipment profile in the active ruleset")]
    EquipmentDefinitionNotEquippable(ContentId),
}

/// Computes the standard d20 ability modifier for a score.
///
/// `(score - 10) / 2`, rounded down. A score of 10 gives +0, 8 gives -1,
/// and 18 gives +4.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "modifier is bounded between -4 and +5 for supported scores"
)]
pub const fn ability_modifier(score: u8) -> i8 {
    let score = score as i16;
    let modifier = score.saturating_sub(10).div_euclid(2);
    modifier as i8
}

/// Proficiency bonus by character level.
///
/// Increases by 1 at every tier break: +2 at levels 1-4, +3 at 5-8, and so on.
#[must_use]
pub const fn proficiency_bonus(level: u8) -> i8 {
    match level {
        0..=4 => 2,
        5..=8 => 3,
        9..=12 => 4,
        13..=16 => 5,
        _ => 6,
    }
}
