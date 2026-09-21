//! Core gameplay engine for Storyforge.
//!
//! This crate owns the game's state, command processing, event generation,
//! and deterministic simulation. User interfaces should interact with the
//! engine by dispatching `GameCommand`s and rendering the resulting
//! `GameState`.

mod character;
mod character_model;
mod combat;
mod command;
mod creation;
mod dice;
mod engine;
mod id;
mod rules;
mod state;
mod world;

pub use character::{
    Ability, AbilityScores, CastingStyle, CharacterError, PlayerCharacter, SpellSlotState,
    SpellcastingState, ability_modifier, proficiency_bonus,
};
pub use character_model::{
    CharacterAggregate, CharacterIdentity, CharacterOrigin, CharacterResource,
    CharacterSpellcasting, ClassLevel, DerivedCharacter, ability_adjustment_grants, apply_option,
    derive_character,
};
pub use combat::{CombatAction, CombatActor, CombatOutcome, CombatState, CombatTarget, DuelSetup};
pub use command::{GameCommand, SceneChoiceSelection};
pub use creation::{
    AbilityGenerationMethod, CharacterCreationState, CharacterDraft, CharacterProblem,
    ConfiguredCreationOutcome, CreationCatalog, CreationCommand, CreationEngine, CreationEvent,
    CreationOutcome, CreationStage, apply_creation_events, complete_character,
    complete_configured_character, configured_creation_problems, handle_creation_command,
    handle_creation_command_with_catalog,
};
pub use dice::{DiceGroup, DiceRoll, DiceRollRequest, RollMode, RolledDie, roll_dice};
pub use engine::{GameEngine, apply_events, handle_command, scene_condition_matches};
pub use id::{ContentId, IdError};
pub use rules::{
    AbilityAdjustmentGrant, AbilityDefinition, AtomicEffect, CharacterChoiceKind,
    CharacterOptionDefinition, CharacterSheetDefinition, ClassDefinition,
    CreationCategoryDefinition, CreationStepDefinition, CreationStepKind, DerivedDefinition,
    FeatureDefinition, OptionDetailBlock, ProficiencyDomain, ResourceDefinition, RuleFormula,
    RulePredicate, RuleValue, RulesEdition, RulesetCapabilities, RulesetCatalog,
    SheetFieldDefinition, SheetFieldKind, SheetSectionDefinition, SkillDefinition,
};
pub use state::{
    AbilityCheckDefinition, CheckResult, GameEvent, GameState, SceneCondition, SceneEffect,
};
pub use world::{
    JourneySetup, JourneyState, ScheduleHookSetup, TravelEventSetup, WorldClock, WorldState,
};
