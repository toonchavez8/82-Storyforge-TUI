//! Duel actions and their supported Foresight options.

use serde::{Deserialize, Serialize};

use super::SurrenderResponse;

/// A player action available during the minimal duel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatAction {
    /// End the player's turn after using a bonus action.
    EndTurn,
    /// Complete a spell delayed on the previous turn.
    CompleteDelayedSpell,
    /// Call a temporary helper using the player's action.
    CallSummon {
        /// Index into the authored summons.
        index: u16,
    },
    /// Dismiss an active helper without spending the turn.
    DismissSummon {
        /// Index into the authored summons.
        index: u16,
    },
    /// Attempt the encounter's authored intimidation check.
    Intimidate,
    /// Direct a called helper to operate an interaction.
    UseSummon {
        /// Index into the authored summons.
        summon_index: u16,
        /// Index into the authored interactions.
        interaction_index: u16,
    },
    /// Spend an action to prepare the selected counter.
    PrepareCounter {
        /// Index in the encounter's counter list.
        index: u16,
    },
    /// Respond to the opponent's pending surrender offer.
    RespondToSurrender {
        /// The player's response.
        response: SurrenderResponse,
    },
    /// Respond to an opponent's demand that the player surrender.
    RespondToSurrenderDemand {
        /// Accepting ends the encounter through its defeat route.
        accept: bool,
    },
    /// Spend an action to use a nearby battlefield interaction.
    UseInteractable {
        /// Index in the encounter's authored interaction list.
        index: u16,
    },
    /// The action used when a character changes shape through Metamorph Magic.
    UseMetamorphMagic,
    /// Attempt a Strength (Athletics) grapple against the duel opponent.
    Grapple,
    /// Spend the bonus action to grapple after a Martial Artist unarmed hit.
    MartialGrapple,
    /// Spend an action on a Martial Artist's Pin contest while holding the target.
    MartialPin,
    /// Contest a held target, then strike and knock it prone on success.
    MartialTakedown,
    /// Release a grapple without spending an action.
    ReleaseGrapple,
    /// Attempt to disarm one encounter-authored object held by the opponent.
    Disarm {
        /// Index into the opponent's current held-object list.
        object_index: u16,
    },
    /// Contest a held object while grappling, optionally taking it on success.
    MartialDisarm {
        /// Index in the opponent's held-object list.
        object_index: u16,
        /// Take the item into inventory and release the grapple on success.
        take: bool,
    },
    /// Make a melee strike without a weapon against an opponent within reach.
    UnarmedStrike,
    /// Use an active ruleset feature that charms an eligible humanoid.
    UseCharmAction,
    /// Use a ruleset feature to calm a hostile beast.
    CalmBeast,
    /// Use a ruleset-defined class healing feature as a bonus action.
    UseClassHealing {
        /// Index of the feature in the ruleset catalog.
        feature_index: u16,
    },
    /// Sense the visible opponent's hit points after sufficient observation.
    SenseHitPoints,
    /// Attack with the currently equipped, pack-defined weapon.
    WeaponStrike,
    /// Strike and reroll eligible low weapon damage dice once.
    WeaponStrikeRerollLowDamage,
    /// Strike and reroll only selected eligible low weapon damage dice.
    ///
    /// Each bit selects one damage die in order across successful attacks in
    /// this action. Bit zero is the first die in the first damage roll. The
    /// fixed mask keeps combat actions copyable for the event and replay APIs.
    WeaponStrikeRerollSelectedLowDamage {
        /// Four 64-bit words select up to 256 damage dice across the action.
        die_mask: [u64; 4],
    },
    /// Attack with a versatile melee weapon using its two-handed damage die.
    WeaponStrikeVersatileTwoHanded,
    /// Take the Attack action and make the Light-property extra attack with the offhand.
    /// A selected Nick mastery moves that attack into the Attack action.
    WeaponStrikeWithOffhand,
    /// Make the once-per-turn Cleave attack with the weapon that triggered it.
    CleaveExtraAttack,
    /// Make a ranged attack with the equipped melee weapon's Thrown property.
    WeaponThrow,
    /// Pick up a thrown weapon lying at the opponent's feet.
    RecoverThrownWeapon {
        /// Index into the duel's current dropped-object list.
        object_index: u16,
    },
    /// Cast a repeatable low-power spell.
    CastCantrip,
    /// Spend a first-level slot for a stronger spell.
    CastLeveledSpell,
    /// Consume the duel's one healing item.
    UseItem,
    /// Spend the action to remove an active condition selected from the
    /// player's action-removable conditions.
    ///
    RemoveActionRemovableCondition {
        /// Index into [`crate::GameEngine::player_action_removable_conditions`].
        condition_index: u16,
    },
    /// End a condition that can be dismissed with a bonus action.
    DismissBonusCondition {
        /// Index in the available bonus-action conditions.
        condition_index: u16,
    },
    /// Make a Dexterity escape check.
    AttemptEscape,
    /// Use the action granted by an active concentration effect.
    UseSustainedSpell,
    /// Make a pack-configured skill check to stabilize a downed, bandaged opponent.
    AttemptStabilization,
    /// Spend this turn's action maintaining an active dedication.
    MaintainDedication,
    /// End the player's concentration without spending the turn.
    ReleaseConcentration,
    /// Spend movement to close the distance to the opponent.
    MoveCloser,
    /// Spend movement to increase the distance to the opponent.
    MoveAway,
    /// Cross a larger opponent's occupied space using movement.
    MoveThroughOpponent,
    /// Spend half the creature's speed to end Prone.
    StandUp,
}

impl CombatAction {
    /// Returns whether this action makes an attack that can use Foresight.
    #[must_use]
    pub const fn supports_foresight_attack(self) -> bool {
        matches!(
            self,
            Self::WeaponStrike
                | Self::WeaponStrikeRerollLowDamage
                | Self::WeaponStrikeRerollSelectedLowDamage { .. }
                | Self::WeaponStrikeVersatileTwoHanded
                | Self::CleaveExtraAttack
                | Self::WeaponThrow
                | Self::UnarmedStrike
                | Self::CastCantrip
                | Self::CastLeveledSpell
        )
    }

    /// Returns whether this action makes a player ability check eligible for Foresight.
    #[must_use]
    pub const fn supports_foresight_check(self) -> bool {
        matches!(
            self,
            Self::Grapple
                | Self::MartialGrapple
                | Self::MartialPin
                | Self::MartialTakedown
                | Self::Disarm { .. }
                | Self::MartialDisarm { .. }
                | Self::AttemptEscape
                | Self::AttemptStabilization
                | Self::Intimidate
        )
    }

    /// Returns whether the action can replace a visible opponent's check or save.
    #[must_use]
    pub const fn supports_opponent_foresight(self) -> bool {
        matches!(
            self,
            Self::Grapple
                | Self::MartialGrapple
                | Self::MartialPin
                | Self::MartialTakedown
                | Self::Disarm { .. }
                | Self::MartialDisarm { .. }
                | Self::UseSustainedSpell
        )
    }
}
