//! Errors reported by magic rules and command validation.

use super::ContentId;

/// Failures reported by magic command validation.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MagicError {
    /// A rules profile declared a spell level above the supported ninth level.
    #[error("maximum spell level {0} exceeds the supported level 9")]
    InvalidMaximumSpellLevel(u8),
    /// A slot progression is invalid for the configured profile.
    #[error("spell-slot progression contains an unsupported level")]
    InvalidProgression,
    /// A preparation capacity is absent, nonpositive, or outside the supported range.
    #[error("invalid spell preparation capacity")]
    InvalidPreparationCapacity,
    /// This profile needs a character to determine its preparation capacity.
    #[error("spell preparation capacity requires a character")]
    PreparationRequiresCharacter,
    /// A character's class level has no preparation capacity row.
    #[error("no spell preparation capacity is configured for class level {0}")]
    MissingPreparationProgression(u8),
    /// A preparation formula could not be evaluated.
    #[error("spell preparation formula failed: {0}")]
    PreparationFormula(String),
    /// The profile does not yet define how multiple casting classes combine.
    #[error("spellcasting for multiclass characters is not configured")]
    MultipleCastingClassesUnsupported,
    /// The active ruleset disallows multiple classes.
    #[error("the selected ruleset does not allow multiclassing")]
    MulticlassNotAllowed,
    /// Spell content or scaling thresholds are malformed.
    #[error("spell definition `{0}` has invalid level or scaling data")]
    InvalidSpellDefinition(ContentId),
    /// A requested spell does not exist in the loaded ruleset.
    #[error("spell `{0}` is not defined by the loaded ruleset")]
    SpellNotFound(ContentId),
    /// A source does not grant the requested spell.
    #[error("source `{source_id}` does not grant spell `{spell}`")]
    SourceDoesNotGrantSpell {
        /// Requested spell.
        spell: ContentId,
        /// Supplied source.
        source_id: ContentId,
    },
    /// A spell is already in the known-spell list.
    #[error("spell `{0}` is already known")]
    SpellAlreadyKnown(ContentId),
    /// An automatically granted spell cannot be replaced by class progression.
    #[error("bonus spell `{0}` cannot be replaced")]
    BonusSpellCannotBeReplaced(ContentId),
    /// Learning or replacement was attempted outside an authorized window.
    #[error("spells can only be learned or replaced when the active rules allow it")]
    LearningWindowClosed,
    /// The profile casts all known spells and does not prepare a list.
    #[error("the active profile casts spells known and does not prepare spells")]
    PreparationNotSupported,
    /// Preparation was attempted outside an allowed context.
    #[error("spells can only be prepared during a permitted long rest")]
    PreparationWindowClosed,
    /// The requested list is larger than the configured preparation limit.
    #[error("prepared list has {requested} spells, capacity is {capacity}")]
    PreparationCapacityExceeded {
        /// Maximum prepared leveled spells.
        capacity: u8,
        /// Requested prepared spells.
        requested: usize,
    },
    /// A cantrip was placed in a leveled-spell preparation list.
    #[error("cantrip `{0}` is always available and cannot be prepared")]
    CantripCannotBePrepared(ContentId),
    /// A preparation request repeated a spell ID.
    #[error("spell `{0}` appears more than once in the prepared list")]
    DuplicatePreparedSpell(ContentId),
    /// A requested spell is not known.
    #[error("spell `{0}` is not known")]
    SpellNotKnown(ContentId),
    /// A prepared caster attempted to cast an unprepared leveled spell.
    #[error("spell `{0}` is not prepared")]
    SpellNotPrepared(ContentId),
    /// A spell slot was unavailable or exhausted.
    #[error("no spell slot of level {0} is available")]
    NoSlotAvailable(u8),
    /// A character level has no configured slot progression.
    #[error("no slot progression is configured for character level {0}")]
    MissingSlotProgression(u8),
    /// A leveled spell requires a slot selection.
    #[error("a leveled spell requires a slot level")]
    SlotLevelRequired,
    /// The spell or cast options do not allow ritual casting.
    #[error("this spell cannot be cast as a ritual")]
    RitualNotAllowed,
    /// A selected slot cannot cast the requested spell.
    #[error(
        "spell level {spell_level} cannot use slot {slot_level}; maximum supported is {maximum}"
    )]
    InvalidSlotLevel {
        /// Spell's base level.
        spell_level: u8,
        /// Selected slot level.
        slot_level: u8,
        /// Ruleset maximum.
        maximum: u8,
    },
    /// A cantrip must not spend a slot.
    #[error("cantrips do not use spell slots")]
    CantripDoesNotUseSlots,
    /// Character level zero cannot resolve a spell cast.
    #[error("character level must be at least one to cast a spell")]
    InvalidCharacterLevel,
    /// A cast selected an option not learned by this character.
    #[error("Metamagic option `{0}` is not known by this character")]
    MetamagicOptionNotKnown(ContentId),
    /// A learned option lacks runtime cost and pairing metadata.
    #[error("Metamagic option `{0}` has no runtime rules")]
    MetamagicOptionUnavailable(ContentId),
    /// A selected transformation has no eligible typed spell effect.
    #[error("Metamagic option `{0}` cannot apply to this spell's typed effects")]
    MetamagicOptionInapplicable(ContentId),
    /// Quickened Spell can change only an action spell's casting time.
    #[error("Quickened Spell applies only to spells with a casting time of one action")]
    QuickenedSpellRequiresActionCastingTime,
    /// The same Metamagic option was requested more than once.
    #[error("Metamagic option `{0}` was selected more than once")]
    MetamagicOptionRepeated(ContentId),
    /// More than two options were selected for one spell.
    #[error("no more than two Metamagic options can apply to one spell")]
    TooManyMetamagicOptions,
    /// Two selected Metamagic options are not configured as a valid pair.
    #[error("Metamagic options `{first}` and `{second}` cannot be combined")]
    MetamagicOptionsCannotCombine {
        /// First selected option.
        first: ContentId,
        /// Second selected option.
        second: ContentId,
    },
    /// Total cost exceeded the supported cost range.
    #[error("Metamagic Sorcery Point cost exceeds the supported range")]
    MetamagicCostOverflow,
    /// A ruleset with Metamagic selections has no Sorcery Point resource.
    #[error("this cast adjustment requires a configured Sorcery Point resource")]
    MissingSorceryPointResource,
    /// Fierce Spell is not granted or has not reached its class-level unlock.
    #[error("Fierce Spell is unavailable for the active class or level")]
    FierceSpellUnavailable,
    /// The requested Fierce Spell increase exceeds the class feature's limit.
    #[error("Fierce Spell cannot increase the cast by {requested} levels; maximum is {maximum}")]
    InvalidFierceSpellIncrease {
        /// Requested increase.
        requested: u8,
        /// Profiled increase limit.
        maximum: u8,
    },
    /// Fierce Spell cannot raise a cantrip, which does not use a spell slot.
    #[error("Fierce Spell cannot increase a cantrip's level")]
    FierceSpellCannotModifyCantrip,
    /// The increased spell level exceeds the highest level of spell slot available.
    #[error(
        "Fierce Spell raises the cast to level {effective}, above the highest available slot level {maximum}"
    )]
    FierceSpellExceedsAvailableSlot {
        /// Resulting effective spell level.
        effective: u8,
        /// Highest available slot level.
        maximum: u8,
    },
    /// Resistant Spell is not granted or has not reached its class-level unlock.
    #[error("Resistant Spell is unavailable for the active class or level")]
    ResistantSpellUnavailable,
    /// The requested defensive increase exceeds the available spell-slot level.
    #[error(
        "Resistant Spell raises the cast to level {effective}, above the highest available slot level {maximum}"
    )]
    ResistantSpellExceedsAvailableSlot {
        /// Resulting defensive spell level.
        effective: u8,
        /// Highest spell-slot level available to the caster.
        maximum: u8,
    },
    /// More than one resource is configured as this class's Sorcery Point pool.
    #[error("multiple resources are configured as the class's Sorcery Point pool")]
    AmbiguousSorceryPointResource,
    /// A spell effect does not match the active root exploration context.
    #[error("this spell effect requires a combat target or a dedicated resolution context")]
    UnsupportedEffectContext,
    /// The generic root cast command cannot resolve spells during combat.
    #[error("spells in an active encounter must use a combat action")]
    CombatEncounterActive,
    /// Adding a spell effect to a story flag exceeded the supported integer range.
    #[error("spell effect overflows story flag `{0}`")]
    SceneFlagOverflow(String),
    /// A saved resource has negative values or current above maximum.
    #[error("spellcasting resource has invalid current or maximum values")]
    InvalidResource,
    /// An event batch is malformed, stale, or inconsistent with the rules.
    #[error("magic event batch does not match the current character and rules")]
    InvalidEventSequence,
}
