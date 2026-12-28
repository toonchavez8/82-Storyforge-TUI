//! Class progression and magic resource definitions.

use super::{
    AtomicEffect, BTreeMap, ContentId, Deserialize, OptionDetailBlock, RuleFormula, RulePredicate,
    Serialize, SpellPreparation,
};

/// A class progression entry used by generic characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassDefinition {
    /// Stable class identifier.
    pub id: ContentId,
    /// Display name.
    pub title: String,
    /// Hit die sides granted by this class.
    pub hit_die: u16,
    /// Ability modifier applied to each level's hit point gain, when configured.
    #[serde(default)]
    pub hit_point_ability: Option<ContentId>,
    /// Requirements for taking the first level in the class.
    #[serde(default)]
    pub prerequisites: Vec<RulePredicate>,
    /// Requirements for adding this class after another class.
    #[serde(default)]
    pub multiclass_prerequisites: Vec<RulePredicate>,
}

/// Grants received when a character enters a class through multiclassing.
///
/// An absent entry leaves the class unavailable for new multiclass levels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassMulticlassEntry {
    /// Class receiving its first level.
    pub class_id: ContentId,
    /// Starting grants specific to multiclass entry.
    #[serde(default)]
    pub effects: Vec<AtomicEffect>,
}

/// Class-specific runtime spellcasting policy loaded with a ruleset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassMagicProfile {
    /// Class that uses this policy.
    pub class_id: ContentId,
    /// Highest spell level supported by this class profile.
    pub maximum_spell_level: u8,
    /// Whether the class uses known spells or prepares known spells.
    pub preparation: SpellPreparation,
    /// Optional character-dependent limit for prepared spells.
    ///
    /// When absent, the fixed capacity in `preparation` remains in effect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preparation_capacity: Option<PreparedSpellCapacity>,
    /// Whether the class's level-up exchanges may include cantrips.
    #[serde(default)]
    pub allow_cantrip_replacements: bool,
    /// Whether the class can exchange one cantrip at the end of a long rest.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_cantrip_exchange_on_long_rest: bool,
    /// Optional feature that restores selected permanent slots after a short rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_rest_slot_recovery: Option<ShortRestSlotRecoveryProfile>,
    /// Minimum class level at which one prepared spell can be exchanged on a short rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_rest_prepared_exchange_minimum_level: Option<u8>,
    /// Choice category containing options that may be learned as Metamagic.
    ///
    /// A progression table with nonzero Metamagic counts must reference a
    /// category whose kind is `Metamagic`.
    #[serde(default)]
    pub metamagic_category: Option<ContentId>,
    /// Sorcery-point conversions available as a class feature.
    ///
    /// When present, the class may create temporary spell slots at the
    /// configured point costs once it reaches the declared class level.
    #[serde(default)]
    pub flexible_casting: Option<FlexibleCastingProfile>,
    /// A class feature that raises a spell's effective level by spending
    /// Sorcery Points without consuming a higher-level slot.
    #[serde(default)]
    pub fierce_spell: Option<FierceSpellProfile>,
    /// A class feature that raises a spell's level only for defensive checks.
    #[serde(default)]
    pub resistant_spell: Option<ResistantSpellProfile>,
    /// Spells granted by a class, feature, or selectable option.
    #[serde(default)]
    pub spell_grants: Vec<SpellGrant>,
    /// Complete per-class-level numeric advancement for this casting class.
    ///
    /// When present, this table supplies slot maxima and source-defined
    /// spellcasting counts for every supported class level. Older packs may
    /// leave it empty and use `slot_progression` until their content is updated.
    #[serde(default)]
    pub class_progression: Vec<ClassMagicProgression>,
    /// Slot maxima granted at class levels.
    ///
    /// This legacy field remains readable for rulesets that predate
    /// `class_progression`.
    #[serde(default)]
    pub slot_progression: Vec<SpellSlotProgression>,
}

/// Source-defined capacity for a class that prepares spells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PreparedSpellCapacity {
    /// Evaluate a ruleset formula using the current character.
    Formula(RuleFormula),
    /// Capacity by class level, starting at level one.
    ClassLevelTable(Vec<u8>),
}

/// Budget for recovering spell slots during a short rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlotRecoveryBudget {
    /// Half the casting class level, rounded up.
    HalfClassLevelRoundedUp,
    /// A fixed number of combined slot levels.
    Fixed(u8),
}

/// A once-per-long-rest feature that recovers expended spell slots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortRestSlotRecoveryProfile {
    /// Single-use resource consumed when the recovery is used.
    pub resource: ContentId,
    /// Minimum level in the casting class.
    pub minimum_class_level: u8,
    /// Highest slot level this feature can recover.
    pub maximum_slot_level: u8,
    /// Maximum sum of the recovered slot levels.
    pub budget: SlotRecoveryBudget,
}

/// Ruleset configuration for spending a character's class Hit Dice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HitDiceProfile {
    /// Resource tracking the number of unspent Hit Dice.
    pub resource: ContentId,
    /// Ability whose modifier is added to each healing roll.
    pub ability: ContentId,
    /// Minimum hit points restored by each die before feature bonuses.
    #[serde(default)]
    pub minimum_healing: u8,
}

/// Available Hit Dice for a short rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortRestHitDiceOptions {
    /// Sides on the class Hit Die.
    pub sides: u8,
    /// Number of unspent dice.
    pub available: u8,
}

/// Available slot choices for one short-rest recovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortRestSlotRecoveryOptions {
    /// Maximum sum of the selected slot levels.
    pub budget: u8,
    /// Expended permanent slots available to recover, by level.
    pub available: BTreeMap<u8, u8>,
}

/// Class-profile rules for converting Sorcery Points into temporary slots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlexibleCastingProfile {
    /// Minimum level in this class required to use the conversions.
    pub minimum_class_level: u8,
    /// Sorcery Point cost keyed by the level of a created slot.
    ///
    /// A profile may omit levels the class cannot create. Temporary slots
    /// gained from this table disappear on a long rest.
    pub create_slot_costs: BTreeMap<u8, u8>,
}

/// Class-profile rules for raising a spell's effective level with Sorcery Points.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FierceSpellProfile {
    /// Minimum level in this class required to use the feature.
    pub minimum_class_level: u8,
    /// Maximum number of levels by which a cast may be raised.
    pub maximum_level_increase: u8,
    /// Sorcery Point cost for each level of increase.
    pub sorcery_points_per_level: u8,
}

/// Class-profile rules for raising a spell's level when another spell acts on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResistantSpellProfile {
    /// Minimum level in this class required to use the feature.
    pub minimum_class_level: u8,
    /// Sorcery Point cost for each level of defensive resistance.
    pub sorcery_points_per_level: u8,
}

impl ClassMagicProfile {
    /// Whether this class grants spellcasting, including cantrip-only profiles.
    ///
    /// Noncasting classes may still use this table for features and choices.
    #[must_use]
    pub fn has_spellcasting(&self) -> bool {
        self.maximum_spell_level > 0
            || self
                .class_progression
                .iter()
                .any(|row| row.cantrips_known > 0 || row.spells_known > 0)
            || self
                .spell_grants
                .iter()
                .any(|grant| !grant.spells.is_empty())
    }

    /// Returns whether an exchange keeps both spells in the same category
    /// and respects the highest slot level at the next class level.
    #[must_use]
    pub const fn allows_replacement_levels(
        &self,
        previous: u8,
        replacement: u8,
        maximum_spell_level: u8,
    ) -> bool {
        if previous == 0 {
            self.allow_cantrip_replacements && replacement == 0
        } else {
            replacement > 0 && replacement <= maximum_spell_level
        }
    }

    /// Returns the source-defined magic progression for one class level.
    #[must_use]
    pub fn progression_at(&self, class_level: u8) -> Option<&ClassMagicProgression> {
        self.class_progression
            .iter()
            .find(|progression| progression.class_level == class_level)
    }
}

/// Numeric magic and proficiency values granted at one class level.
///
/// The level-one row describes starting spell counts. Later rows describe the
/// resulting totals after that class level is gained, including the number of
/// known spells the class may replace during the level-up choice.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassMagicProgression {
    /// Class level represented by this row.
    pub class_level: u8,
    /// Proficiency bonus shown by the class table.
    pub proficiency_bonus: u8,
    /// Total cantrips known at this class level.
    pub cantrips_known: u8,
    /// Total leveled spells known at this class level.
    pub spells_known: u8,
    /// Maximum spell slots by spell level; index zero stores first-level slots.
    pub slot_maxima: [u8; 9],
    /// Sorcery points shown by this class table.
    pub sorcery_points: u8,
    /// Number of metamagic options known at this class level.
    pub metamagic_options: u8,
    /// Shared limit on exchanges of known spells when gaining this level.
    pub spell_replacements_on_level_up: u8,
    /// Features granted automatically when this class level is reached.
    #[serde(default)]
    pub feature_grants: Vec<ContentId>,
    /// Choice groups offered when this class level is gained.
    #[serde(default)]
    pub feature_choices: Vec<LevelUpChoiceGrant>,
}

/// One category of selectable class, school, or feature options awarded at a
/// specific class level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelUpChoiceGrant {
    /// Category containing the options offered by this grant.
    pub category: ContentId,
    /// Conditions that must hold after earlier grants in this level-up have
    /// been applied for this choice group to be available.
    #[serde(default)]
    pub prerequisites: Vec<RulePredicate>,
    /// When set, this grant's minimum is required only when the predicate is
    /// satisfied after earlier choices in the same level-up have been applied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_when: Option<RulePredicate>,
    /// Minimum number of options the player must choose.
    pub minimum: u8,
    /// Maximum number of options the player may choose.
    pub maximum: u8,
    /// Allows one optional choice to replace the existing selection in this
    /// category. Replacement is used only when the old option can be removed
    /// without leaving its effects active or undoing unrelated grants.
    #[serde(default)]
    pub replace_existing: bool,
    /// When set, choices must reference spells the character already knows
    /// at exactly this spell level. Spell IDs are used directly as option IDs.
    #[serde(default)]
    pub spell_level: Option<u8>,
}

/// Spells that a content source may teach during a learning window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellGrant {
    /// Class, feature, or selectable option that grants the spells.
    pub source: ContentId,
    /// Spell definitions available from this source.
    pub spells: Vec<ContentId>,
}

/// The kind of ruleset choice that activates an automatic spell grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BonusSpellSourceKind {
    /// The source ID is selected in a character choice category.
    Selection,
    /// The source ID is a feature granted to the character.
    Feature,
}

/// Spells a character learns automatically after meeting a slot-level gate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BonusSpellGrant {
    /// Selected option or feature that activates this grant.
    pub source: ContentId,
    /// How to find the active source on a character.
    pub source_kind: BonusSpellSourceKind,
    /// Minimum spell slot level required; zero represents a cantrip grant.
    /// `None` is used when selecting the feature itself grants the spell.
    pub slot_level: Option<u8>,
    /// Spell definitions learned without using the class's known-spell limit.
    pub spells: Vec<ContentId>,
}

/// Spell-slot maxima granted at one class level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellSlotProgression {
    /// Class level that grants these slot maxima.
    pub class_level: u8,
    /// Slot maxima by spell level; index zero stores first-level slots.
    pub maxima: [u8; 9],
}

/// Typed extension value carried by user-authored rules content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleValue {
    /// Text value.
    Text(String),
    /// Integer value.
    Integer(i32),
    /// Boolean value.
    Boolean(bool),
    /// Reference to another content definition.
    Id(ContentId),
    /// Ordered collection of extension values.
    List(Vec<Self>),
}

/// Sorcery-point cost rule for applying a Metamagic option to a spell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MetamagicPointCost {
    /// Spend an exact number of Sorcery Points.
    Fixed(u8),
    /// Spend points equal to the spell's base level, with cantrips costing one.
    SpellLevelMinimumOne,
}

impl MetamagicPointCost {
    /// Calculates the cost from a spell's base level.
    #[must_use]
    pub const fn points_for_spell_level(self, spell_level: u8) -> u8 {
        match self {
            Self::Fixed(points) => points,
            Self::SpellLevelMinimumOne => {
                if spell_level == 0 {
                    1
                } else {
                    spell_level
                }
            }
        }
    }
}

/// A typed spell transformation granted by a Metamagic option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MetamagicTransformation {
    /// Double condition durations that meet the configured minimum, up to a cap.
    DoubleConditionDuration {
        /// Minimum current duration eligible for doubling, in combat rounds.
        minimum_rounds: u16,
        /// Maximum resulting duration, in combat rounds.
        maximum_rounds: u16,
    },
    /// Give the selected target disadvantage on its first saving throw against the spell.
    DisadvantageOnFirstSavingThrow,
    /// Change an action spell's casting time to a bonus action for this cast.
    QuickenedSpell,
}

/// Cost, pairing, and transformation rules for one selectable Metamagic option.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetamagicOptionRules {
    /// Sorcery Points spent when this option modifies a spell.
    pub cost: MetamagicPointCost,
    /// Other option IDs this option may be paired with.
    #[serde(default)]
    pub compatible_with: Vec<ContentId>,
    /// Typed spell transformations applied when this option is selected.
    #[serde(default)]
    pub transformations: Vec<MetamagicTransformation>,
}

impl MetamagicOptionRules {
    /// Returns whether these two distinct options may be combined.
    ///
    /// Pairing is allowed when either option explicitly names the other. This
    /// permits packs to express an exception on the option that grants it.
    #[must_use]
    pub fn can_combine_with(
        &self,
        self_id: &ContentId,
        other: &Self,
        other_id: &ContentId,
    ) -> bool {
        self_id != other_id
            && (self.compatible_with.contains(other_id) || other.compatible_with.contains(self_id))
    }
}

/// One selectable ruleset option, assembled from atomic effects and features.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterOptionDefinition {
    /// Stable option identifier.
    pub id: ContentId,
    /// Category containing this option.
    pub category: ContentId,
    /// Display name.
    pub title: String,
    /// Rules and narrative summary.
    pub description: String,
    /// Long-form prose, callouts, and tables rendered in the details panel.
    #[serde(default)]
    pub details: Vec<OptionDetailBlock>,
    /// Requirements that must all be met.
    #[serde(default)]
    pub prerequisites: Vec<RulePredicate>,
    /// Direct effects supplied by the option.
    #[serde(default)]
    pub effects: Vec<AtomicEffect>,
    /// Reusable features granted by the option.
    #[serde(default)]
    pub features: Vec<ContentId>,
    /// Ruleset-defined typed values such as wand wood, core, or length.
    #[serde(default)]
    pub values: BTreeMap<String, RuleValue>,
    /// Typed point-cost and compatibility rules for Metamagic options.
    #[serde(default)]
    pub metamagic: Option<MetamagicOptionRules>,
}

/// A tracked ruleset-specific character resource.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceDefinition {
    /// Stable resource identifier.
    pub id: ContentId,
    /// Character-sheet label.
    pub title: String,
    /// Default maximum formula.
    pub maximum: RuleFormula,
    /// Rest or event key that restores the resource.
    pub recovery: Option<String>,
    /// Extra points restored on a short rest after reaching a class level.
    #[serde(default)]
    pub short_rest_recovery: Option<ShortRestResourceRecovery>,
}

/// A class-gated amount of a resource restored after a short rest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortRestResourceRecovery {
    /// Class that grants this recovery.
    pub class_id: ContentId,
    /// Minimum level in `class_id` required to gain this recovery.
    pub minimum_class_level: u8,
    /// Points restored, capped at the resource's current maximum.
    pub amount: u16,
}

/// Authored information revealed when a carried magic consumable is identified.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MagicItemIdentification {
    /// Unique consumable definition covered by this profile.
    pub item: ContentId,
    /// Spell used to identify the item.
    pub spell: ContentId,
    /// Properties revealed to the player.
    pub properties: Vec<String>,
    /// Instructions for using the item's properties.
    pub usage: String,
    /// Spell that created the item, when known.
    pub created_by: Option<ContentId>,
    /// Spells currently affecting the item in the authored scenario.
    #[serde(default)]
    pub affecting_spells: Vec<ContentId>,
}
