use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Ability, ContentId, DiceRoll, PlayerCharacter, RollMode};

/// Represents the current state of an active game session.
///
/// This structure contains all information needed to resume gameplay or save
/// progress. As more gameplay systems are added, additional player state,
/// inventory, quests, and flags can be stored here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    /// Identifier of the scene currently being shown to the player.
    pub active_scene: ContentId,

    /// Index of the currently highlighted choice within the active scene.
    ///
    /// The UI updates this as the player navigates the available options.
    pub selected_choice: usize,

    /// Number of turns that have elapsed since the game started.
    ///
    /// This can be used for gameplay logic, scripting, or analytics.
    pub turn: u64,

    /// Chronological record of gameplay events that have occurred.
    ///
    /// This is useful for debugging, replay systems, or displaying a history
    /// to the player.
    pub event_log: Vec<GameEvent>,

    /// Finished player character installed after creation confirmation.
    pub player_character: Option<PlayerCharacter>,

    /// Seed used by the gameplay random stream.
    #[serde(default)]
    pub rng_seed: u64,

    /// Number of random values already consumed from the gameplay stream.
    #[serde(default)]
    pub rng_counter: u64,

    /// Story flags set by resolved scene effects.
    #[serde(default)]
    pub flags: BTreeMap<String, i32>,

    /// Scenes entered in order, including the starting scene.
    #[serde(default)]
    pub scene_history: Vec<ContentId>,

    /// Most recent visible ability-check result.
    #[serde(default)]
    pub last_check: Option<CheckResult>,
}

impl GameState {
    /// Creates a new game state starting at the given scene.
    ///
    /// # Parameters
    ///
    /// * `active_scene` - The first scene that should become active.
    ///
    /// # Returns
    ///
    /// A fresh `GameState` where:
    /// - the supplied scene becomes the active scene
    /// - the first choice is selected (`0`)
    /// - the turn counter starts at `0`
    /// - the event log is empty
    #[must_use]
    #[allow(clippy::needless_pass_by_value)]
    pub fn new(active_scene: ContentId) -> Self {
        let scene_history = vec![active_scene.clone()];
        Self {
            active_scene,

            // Start by highlighting the first available choice.
            // Should always be valid index into the scene's choice list.
            selected_choice: 0,

            // No turns have elapsed yet.
            // should never decrease
            turn: 0,

            // No gameplay events have occurred yet.
            // Should be ordered chronologically.
            event_log: Vec::new(),

            player_character: None,
            rng_seed: 0,
            rng_counter: 0,
            flags: BTreeMap::new(),
            scene_history,
            last_check: None,
        }
    }
}

/// Represents an action or notable occurrence during gameplay.
///
/// Events provide a history of what happened and can be used for debugging,
/// replay functionality, achievements, or analytics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameEvent {
    /// The player moved the cursor to a different choice.
    ///
    /// Stores the previously selected choice index.
    ChoiceSelectionChanged {
        /// Choice index before the selection changed.
        previous: usize,
        /// Choice index after the selection changed.
        current: usize,
    },

    /// The player attempted an action that could not be completed.
    ///
    /// The reason is intended for logging or developer diagnostics.
    CommandRejected {
        /// Human-readable explanation of why the command failed.
        reason: String,
    },

    /// The game's turn counter advanced.
    TurnAdvanced {
        /// The new current turn number.
        turn: u64,
    },

    /// The finished character entered the playable game aggregate.
    CharacterInstalled {
        /// Character now owned by the game state.
        character: Box<PlayerCharacter>,
    },

    /// A visible scene choice was resolved.
    SceneChoiceResolved {
        /// Stable choice identifier.
        choice_id: String,
    },

    /// A story flag was changed by a scene effect.
    FlagChanged {
        /// Flag key.
        key: String,
        /// New flag value.
        value: i32,
    },

    /// A scene ability check was rolled and resolved.
    AbilityCheckRolled {
        /// Ability used by the check.
        ability: Ability,
        /// Difficulty class.
        dc: u8,
        /// Selected d20 face retained for compatibility with earlier save logs.
        roll: u8,
        /// Combined ability and check modifier.
        modifier: i8,
        /// Final check total.
        total: i16,
        /// Whether the check met the DC.
        success: bool,
        /// Complete d20 dice result for the tray.
        #[serde(default)]
        dice: Option<Box<DiceRoll>>,
    },

    /// The active scene changed after a resolved choice.
    SceneEntered {
        /// Previous scene.
        from: ContentId,
        /// New scene.
        to: ContentId,
    },

    /// A generic dice request resolved through the gameplay stream.
    DiceRolled {
        /// Complete dice result for the tray and replay log.
        roll: Box<DiceRoll>,
    },
}

/// Condition that controls whether a choice is available.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SceneCondition {
    /// Requires a story flag to equal a value.
    FlagEquals {
        /// Flag key.
        key: String,
        /// Required value.
        value: i32,
    },
}

/// State change caused by a resolved scene choice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SceneEffect {
    /// Sets a story flag.
    SetFlag {
        /// Flag key.
        key: String,
        /// New value.
        value: i32,
    },
    /// Adds a delta to a story flag.
    AddFlag {
        /// Flag key.
        key: String,
        /// Value delta.
        amount: i32,
    },
}

/// Definition of a visible ability check in content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbilityCheckDefinition {
    /// Ability used for the roll.
    pub ability: Ability,
    /// Difficulty class.
    pub dc: u8,
    /// Advantage or disadvantage applied to the d20.
    #[serde(default)]
    pub mode: RollMode,
    /// Additional check modifier before the DC comparison.
    #[serde(default)]
    pub modifier: i16,
    /// Scene entered on success.
    pub success_target: Option<ContentId>,
    /// Scene entered on failure.
    pub failure_target: Option<ContentId>,
}

/// The last resolved ability check shown by the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckResult {
    /// Ability used for the roll.
    pub ability: Ability,
    /// Difficulty class.
    pub dc: u8,
    /// Complete d20 dice result.
    #[serde(default)]
    pub dice: Option<DiceRoll>,
    /// Selected d20 face retained for compatibility with earlier save logs.
    pub roll: u8,
    /// Combined ability and check modifier.
    pub modifier: i8,
    /// Final check total.
    pub total: i16,
    /// Whether the check succeeded.
    pub success: bool,
}
