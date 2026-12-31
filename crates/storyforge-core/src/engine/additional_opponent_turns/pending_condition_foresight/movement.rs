//! Coordinate the pause and resume paths for movement-triggered saves.

mod continuation;
mod resolution;

pub(super) use resolution::resolve_pending_movement_condition_foresight;

/// State retained while a movement-triggered save is resolved and replayed.
pub(super) struct MovementSaveResolution<'a> {
    pub(super) state: &'a crate::GameState,
    pub(super) events: Vec<crate::GameEvent>,
    pub(super) success: bool,
    pub(super) pending: &'a crate::PendingAdditionalOpponentConditionForesight,
    pub(super) trigger: &'a crate::ConditionMovementTrigger,
    pub(super) condition_definition: &'a crate::ConditionDefinition,
    pub(super) ruleset: &'a crate::RulesetCatalog,
    pub(super) rng: &'a mut super::super::super::ChaCha8Rng,
}
