//! Serializable magic commands, events, and cast resolutions.

use super::{
    BTreeMap, CharacterResource, ContentId, Deserialize, FlexibleCastingAction, Serialize,
    SpellEffect,
};

/// A typed request to learn, prepare, cast, or refresh spell slots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MagicCommand {
    /// Learn a spell when the named class or feature grants it.
    LearnSpell {
        /// Spell to learn.
        spell: ContentId,
        /// Content source that grants this spell.
        source: ContentId,
    },
    /// Replace one known spell during a profile-authorized learning window.
    ReplaceSpell {
        /// Known spell to forget.
        previous: ContentId,
        /// Granted replacement spell.
        replacement: ContentId,
        /// Content source that grants the replacement.
        source: ContentId,
    },
    /// Replace the prepared leveled-spell list.
    PrepareSpells {
        /// Known leveled spells to prepare.
        spells: Vec<ContentId>,
    },
    /// Recalculate slot maxima after a level change.
    RecalculateSlots {
        /// New total character level.
        character_level: u8,
    },
    /// Cast a known spell at its base level or a chosen higher slot.
    CastSpell {
        /// Spell to cast.
        spell: ContentId,
        /// Selected slot level, or `None` for a cantrip.
        slot_level: Option<u8>,
        /// Current total character level for cantrip scaling.
        character_level: u8,
    },
    /// Cast a known spell with the ritual tag without spending a spell slot.
    CastRitual {
        /// Spell to cast.
        spell: ContentId,
        /// Current total character level for cast resolution.
        character_level: u8,
    },
    /// Cast a known spell at a feature-granted level without spending a slot.
    ///
    /// The root game engine verifies the selected option and available
    /// resource before accepting this request.
    CastFreeSpell {
        /// Spell to cast.
        spell: ContentId,
        /// Resource granted by the selected spell option.
        resource: ContentId,
        /// Slot level used to scale the free cast.
        cast_level: u8,
        /// Current total character level for cantrip scaling.
        character_level: u8,
    },
    /// Cast a known spell with learned Metamagic options.
    CastSpellWithMetamagic {
        /// Spell to cast.
        spell: ContentId,
        /// Selected slot level, or `None` for a cantrip.
        slot_level: Option<u8>,
        /// Current total character level for cantrip scaling.
        character_level: u8,
        /// Learned Metamagic options applied to the spell.
        metamagic_options: Vec<ContentId>,
    },
    /// Cast a feature-granted spell with Metamagic and no slot.
    CastFreeSpellWithMetamagic {
        /// Spell to cast.
        spell: ContentId,
        /// Resource granted by the selected spell option.
        resource: ContentId,
        /// Slot level used to scale the free cast.
        cast_level: u8,
        /// Current total character level for cantrip scaling.
        character_level: u8,
        /// Learned Metamagic options applied to the spell.
        metamagic_options: Vec<ContentId>,
    },
    /// Cast a spell with a feature-granted level increase and optional
    /// Metamagic, preserving the selected slot or free-cast use.
    CastSpellWithAdjustments {
        /// Spell to cast.
        spell: ContentId,
        /// Slot level consumed, or the level of a free cast.
        slot_level: Option<u8>,
        /// Free-cast use consumed instead of a slot, when applicable.
        free_cast_resource: Option<ContentId>,
        /// Current total character level for cantrip scaling.
        character_level: u8,
        /// Learned Metamagic options applied to the spell.
        metamagic_options: Vec<ContentId>,
        /// Effective spell-level increase granted by Fierce Spell.
        fierce_spell_level_increase: u8,
        /// Defensive-only level increase granted by Resistant Spell.
        #[serde(default)]
        resistant_spell_level_increase: u8,
    },
}

/// Events emitted when validated spellcasting commands are resolved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MagicEvent {
    /// A ruleset-granted spell became known.
    SpellLearned {
        /// Spell learned.
        spell: ContentId,
        /// Source that granted it.
        source: ContentId,
        /// Whether the spell is excluded from the class's known-spell limit.
        #[serde(default)]
        bonus: bool,
    },
    /// A known spell was replaced during an authorized progression window.
    SpellReplaced {
        /// Spell removed from the known list.
        previous: ContentId,
        /// Spell added to the known list.
        replacement: ContentId,
        /// Source that granted the replacement.
        source: ContentId,
    },
    /// Prepared leveled spells were atomically replaced.
    PreparedSpellsChanged {
        /// Prepared list before the command.
        previous: Vec<ContentId>,
        /// Prepared list after the command.
        current: Vec<ContentId>,
    },
    /// Slot capacities were recalculated while preserving spent slots.
    SpellSlotsRecalculated {
        /// Character level used to select the slot progression.
        #[serde(default)]
        character_level: u8,
        /// Slot resources before recalculation.
        previous: BTreeMap<u8, CharacterResource>,
        /// Slot resources after recalculation.
        current: BTreeMap<u8, CharacterResource>,
    },
    /// One slot was spent by a leveled spell cast.
    SpellSlotSpent {
        /// Slot level spent.
        level: u8,
        /// Remaining slots before the cast.
        previous: i32,
        /// Remaining slots after the cast.
        current: i32,
    },
    /// One temporary slot was spent by a leveled spell cast.
    TemporarySpellSlotSpent {
        /// Slot level spent.
        level: u8,
        /// Remaining temporary slots before the cast.
        previous: u8,
        /// Remaining temporary slots after the cast.
        current: u8,
    },
    /// A cast resolved to the effects shown to the player before confirmation.
    SpellCastResolved {
        /// Resolved cast and all scaling effects.
        resolution: SpellCastResolution,
    },
    /// A command failed before changing spellcasting state.
    MagicCommandRejected {
        /// Human-readable rejection reason.
        reason: String,
    },
}

/// The effect plan for one cantrip or leveled spell cast.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellCastResolution {
    /// Spell that resolved.
    pub spell: ContentId,
    /// Slot level used, or `None` for a cantrip.
    pub slot_level: Option<u8>,
    /// Character level used to select cantrip scaling.
    pub character_level: u8,
    /// Resource spent instead of a spell slot for a feature-granted cast.
    #[serde(default)]
    pub free_cast_resource: Option<ContentId>,
    /// Learned Metamagic options applied to this spell.
    #[serde(default)]
    pub metamagic_options: Vec<ContentId>,
    /// Sorcery Point resource consumed by Metamagic, when applicable.
    #[serde(default)]
    pub sorcery_point_resource: Option<ContentId>,
    /// Sorcery Points spent on Metamagic and feature-granted adjustments.
    #[serde(default)]
    pub sorcery_points_spent: u8,
    /// Levels added to the selected cast level by Fierce Spell.
    #[serde(default)]
    pub fierce_spell_level_increase: u8,
    /// Levels added only when another spell checks this spell's resistance.
    #[serde(default)]
    pub resistant_spell_level_increase: u8,
    /// Levels added automatically by an active feature for the spell's source tags.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub automatic_spell_level_increase: u8,
    /// Whether the selected target's first save is made with disadvantage.
    #[serde(default)]
    pub heightened_first_save: bool,
    /// Whether Quickened Spell changed this cast to a bonus action.
    #[serde(default)]
    pub quickened_spell: bool,
    /// Whether this Quickened Spell cast limits the next action spell to a cantrip.
    #[serde(default = "default_true")]
    pub quickened_spell_action_cantrip_only: bool,
    /// Most recent wand spell revealed by a Prior Incantato cast, if any.
    ///
    /// This is derived from the saved cast-event log when the command resolves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prior_incantato_reveal: Option<ContentId>,
    /// Base and threshold effects in application order.
    pub effects: Vec<SpellEffect>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "Serde passes fields by reference"
)]
const fn is_zero_u8(value: &u8) -> bool {
    *value == 0
}

impl SpellCastResolution {
    /// Returns the effective spell level after slot selection and Fierce Spell.
    #[must_use]
    pub const fn effective_spell_level(&self) -> u8 {
        match self.slot_level {
            Some(level) => level
                .saturating_add(self.fierce_spell_level_increase)
                .saturating_add(self.automatic_spell_level_increase),
            None => 0,
        }
    }

    /// Returns the spell level used by defensive and dispelling interactions.
    #[must_use]
    pub const fn resistant_spell_level(&self) -> u8 {
        self.effective_spell_level()
            .saturating_add(self.resistant_spell_level_increase)
    }

    /// Returns whether this cast can remove an active named condition.
    ///
    /// A cure effect may require its effective cast level to meet the
    /// condition's recorded source spell level. Conditions without a recorded
    /// source level remain eligible because their resistance cannot be
    /// determined from the saved state.
    #[must_use]
    pub fn can_cure_condition(
        &self,
        target: crate::CombatTarget,
        condition: &ContentId,
        active_conditions: &[crate::CombatCondition],
    ) -> bool {
        let matching_conditions: Vec<_> = active_conditions
            .iter()
            .filter(|active| active.target == target && active.condition == *condition)
            .collect();
        if matching_conditions.is_empty() {
            return false;
        }

        self.effects.iter().any(|effect| match effect {
            SpellEffect::RemoveOneCondition {
                conditions,
                must_meet_source_spell_level,
            } if conditions.contains(condition) => {
                !must_meet_source_spell_level
                    || matching_conditions.iter().all(|active| {
                        active
                            .source_spell_level
                            .is_none_or(|source_level| source_level <= self.effective_spell_level())
                    })
            }
            _ => false,
        })
    }
}

/// Audited state transition for one Flexible Casting conversion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlexibleCastingResolution {
    /// Conversion requested by the player.
    pub action: FlexibleCastingAction,
    /// Sorcery Point pool changed by the conversion.
    pub sorcery_point_resource: ContentId,
    /// Sorcery Point value before the conversion.
    pub previous_sorcery_points: CharacterResource,
    /// Sorcery Point value after the conversion.
    pub current_sorcery_points: CharacterResource,
    /// Permanent slots before the conversion.
    pub previous_spell_slots: BTreeMap<u8, CharacterResource>,
    /// Permanent slots after the conversion.
    pub current_spell_slots: BTreeMap<u8, CharacterResource>,
    /// Temporary slots before the conversion.
    pub previous_temporary_slots: BTreeMap<u8, u8>,
    /// Temporary slots after the conversion.
    pub current_temporary_slots: BTreeMap<u8, u8>,
    /// Pool used when converting a slot into Sorcery Points.
    pub converted_slot_source: Option<FlexibleCastingSlotSource>,
}

/// Identifies which slot pool supplied a Flexible Casting conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlexibleCastingSlotSource {
    /// A spell slot granted by the character's class progression.
    Permanent,
    /// A slot created by Flexible Casting and lost on a long rest.
    Temporary,
}

const fn default_true() -> bool {
    true
}
