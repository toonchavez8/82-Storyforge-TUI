//! Coordinates validation of special scene actions and hostile spells.

mod perception;
mod spells;

pub(super) use perception::{
    validate_magic_sense_scene, validate_magical_aging, validate_substance_interactions,
    validate_visual_observations,
};
#[cfg(test)]
pub(super) use spells::collect_hostile_spell_definition_rules;
pub(super) use spells::{HostileSpellActionValidation, validate_hostile_spell_action};
