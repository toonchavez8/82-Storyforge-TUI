use serde::{Deserialize, Serialize};

use crate::{
    AbilityCheckDefinition, CharacterAggregate, CombatAction, DiceRollRequest, DuelSetup,
    JourneySetup, PlayerCharacter, SceneCondition, SceneEffect, WorldState,
};

/// A player action that requests the game state to change.
///
/// Commands represent *intent*, not the result of that intent. The game state
/// is responsible for validating a command and applying any resulting changes.
///
/// For example, attempting to move to the next choice does not guarantee the
/// selection will change if there are no available choices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameCommand {
    /// Requests that the selection move to the next available choice.
    ///
    /// # Fields
    ///
    /// * `choice_count` - Total number of choices currently available in the
    ///   active scene. This allows the game state to wrap or clamp the
    ///   selection without needing to query the scene itself.
    SelectNextChoice {
        /// Number of available choices in the active scene.
        choice_count: usize,
    },

    /// Requests that the selection move to the previous available choice.
    ///
    /// # Fields
    ///
    /// * `choice_count` - Total number of choices currently available in the
    ///   active scene.
    SelectPreviousChoice {
        /// Number of available choices in the active scene.
        choice_count: usize,
    },

    /// Installs the finished character after creation confirmation.
    InstallCharacter {
        /// Character to place in the game aggregate.
        character: Box<PlayerCharacter>,
    },

    /// Installs the ruleset-aware character aggregate.
    InstallCharacterAggregate {
        /// Generic character aggregate to place in game state.
        character: Box<CharacterAggregate>,
    },

    /// Installs campaign world data when a new save is created.
    InstallWorld {
        /// Initial world aggregate.
        world: Box<WorldState>,
    },

    /// Resolves one content-defined scene choice.
    ChooseSceneChoice {
        /// Choice payload supplied by the validated content pack.
        choice: Box<SceneChoiceSelection>,
    },

    /// Rolls a generic dice request through the authoritative gameplay stream.
    RollDice {
        /// Dice expression and modifier to resolve.
        request: Box<DiceRollRequest>,
    },

    /// Starts a content-authored one-versus-one duel.
    StartDuel {
        /// Encounter setup to install in game state.
        setup: Box<DuelSetup>,
    },

    /// Resolves one player action in the active duel.
    CombatAction {
        /// Action to resolve.
        action: CombatAction,
    },

    /// Starts a deterministic journey from the current world location.
    StartTravel {
        /// Validated route setup.
        journey: Box<JourneySetup>,
    },

    /// Advances one hour of an active journey.
    AdvanceJourney,

    /// Rests for one in-game night at a location that permits rest.
    Rest,
}

/// Content-independent scene choice data passed to the game engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneChoiceSelection {
    /// Stable choice identifier.
    pub choice_id: String,
    /// Whether the content currently marks this choice as unavailable.
    pub disabled: bool,
    /// Optional condition required before this choice may resolve.
    pub condition: Option<SceneCondition>,
    /// Optional duel that starts after entering the choice target.
    pub combat: Option<DuelSetup>,
    /// Default destination when no check overrides it.
    pub target: Option<crate::ContentId>,
    /// Effects to apply after resolving the choice.
    pub effects: Vec<SceneEffect>,
    /// Optional visible ability check.
    pub check: Option<AbilityCheckDefinition>,
}
