//! Core gameplay engine for Storyforge.
//!
//! This crate owns the game's state, command processing, event generation,
//! and deterministic simulation. User interfaces should interact with the
//! engine by dispatching `GameCommand`s and rendering the resulting
//! `GameState`.

mod character;
mod command;
mod creation;
mod engine;
mod id;
mod state;

pub use character::{
    Ability, AbilityScores, CastingStyle, CharacterError, PlayerCharacter, SpellSlotState,
    SpellcastingState, ability_modifier, proficiency_bonus,
};
pub use command::GameCommand;
pub use creation::{
    CharacterCreationState, CharacterDraft, CharacterProblem, CreationCommand, CreationEngine,
    CreationEvent, CreationOutcome, CreationStage, apply_creation_events, complete_character,
    handle_creation_command,
};
pub use engine::{GameEngine, apply_events, handle_command};
pub use id::{ContentId, IdError};
pub use state::{GameEvent, GameState};
