use serde::{Deserialize, Serialize};

use crate::{ContentId, DiceRollRequest};

/// A player action available during the minimal duel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatAction {
    /// Cast a repeatable low-power spell.
    CastCantrip,
    /// Spend a first-level slot for a stronger spell.
    CastLeveledSpell,
    /// Consume the duel's one healing item.
    UseItem,
    /// Make a Dexterity escape check.
    AttemptEscape,
}

/// The three terminal outcomes of the duel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatOutcome {
    /// The player reduced the enemy to zero hit points.
    Victory,
    /// The player escaped successfully.
    Escaped,
    /// The enemy reduced the player to zero hit points.
    Defeat,
}

/// Identifies the combatant affected by damage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatTarget {
    /// The player character.
    Player,
    /// The duel opponent.
    Enemy,
}

/// Identifies which combatant made an attack roll.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatActor {
    /// The player character.
    Player,
    /// The duel opponent.
    Enemy,
}

/// Content-authored setup for one one-versus-one duel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuelSetup {
    /// Stable encounter identifier.
    pub encounter_id: ContentId,
    /// Enemy name shown in the combat panel.
    pub enemy_name: String,
    /// Enemy starting hit points.
    pub enemy_hp: i32,
    /// Enemy armor class.
    pub enemy_ac: u8,
    /// Enemy d20 attack modifier.
    pub enemy_attack_bonus: i8,
    /// Enemy damage expression.
    pub enemy_damage: DiceRollRequest,
    /// DC used by the player's escape check.
    pub escape_dc: u8,
    /// Scene entered after victory.
    pub victory_target: Option<ContentId>,
    /// Scene entered after escape.
    pub escape_target: Option<ContentId>,
    /// Scene entered after defeat.
    pub defeat_target: Option<ContentId>,
    /// Name of the one healing item available in the duel.
    pub item_name: String,
    /// Hit points restored by the item.
    pub item_heal: i32,
}

/// Runtime state for an active or just-completed duel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatState {
    /// Content setup that defines the encounter.
    pub setup: DuelSetup,
    /// Current enemy hit points.
    pub enemy_hp: i32,
    /// Current round number, beginning at one.
    pub round: u32,
    /// Whether the one-use item remains available.
    pub item_available: bool,
    /// Terminal outcome, when the duel has ended.
    pub outcome: Option<CombatOutcome>,
}

impl CombatState {
    /// Creates runtime state from content-authored duel setup.
    #[must_use]
    pub fn from_setup(setup: DuelSetup) -> Self {
        Self {
            enemy_hp: setup.enemy_hp,
            setup,
            round: 1,
            item_available: true,
            outcome: None,
        }
    }
}
