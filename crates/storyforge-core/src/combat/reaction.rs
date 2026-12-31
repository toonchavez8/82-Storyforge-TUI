use serde::{Deserialize, Serialize};

use crate::{CombatState, CombatTarget, GameCommand, GameState};

/// The event that opened a combat reaction window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatReactionTrigger {
    /// An incoming attack hit and is waiting for damage resolution.
    HitByAttack,
    /// An attack on a nearby ally is waiting for the Protection choice.
    Protection,
    /// An added opponent's attack is waiting for a pre-roll Foresight choice.
    AdditionalOpponentPreRoll,
    /// An opponent's spell is waiting for its effects to resolve.
    OpponentCastSpell,
    /// A magical effect applied a condition that the character can resist.
    ConditionApplied,
}

/// A saved reaction window. The ID changes whenever a new window opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatReactionPrompt {
    /// Monotonic identifier within the game session.
    pub id: u64,
    /// The event being answered.
    pub trigger: CombatReactionTrigger,
}

impl CombatState {
    /// Returns the pending reaction's trigger, if any.
    #[must_use]
    pub fn reaction_trigger(&self) -> Option<CombatReactionTrigger> {
        if self.pending_condition_resistance.is_some()
            || !self.pending_hazard_resistances.is_empty()
        {
            Some(CombatReactionTrigger::ConditionApplied)
        } else if self.pending_protection_attack.is_some() {
            Some(CombatReactionTrigger::Protection)
        } else if self.pending_additional_opponent_foresight.is_some()
            || self
                .pending_additional_opponent_condition_foresight
                .is_some()
        {
            Some(CombatReactionTrigger::AdditionalOpponentPreRoll)
        } else if self.pending_enemy_attack.is_some() {
            Some(CombatReactionTrigger::HitByAttack)
        } else if self.pending_enemy_spell.is_some() {
            Some(CombatReactionTrigger::OpponentCastSpell)
        } else {
            None
        }
    }
}

impl GameState {
    /// Returns the current reaction window, including windows loaded from older saves.
    #[must_use]
    pub fn combat_reaction_prompt(&self) -> Option<CombatReactionPrompt> {
        Some(CombatReactionPrompt {
            id: self.combat_reaction_sequence,
            trigger: self.combat.as_ref()?.reaction_trigger()?,
        })
    }

    pub(crate) fn advance_combat_reaction_sequence(&mut self) {
        self.combat_reaction_sequence = self.combat_reaction_sequence.saturating_add(1);
    }
}

pub(crate) fn reaction_accepts(trigger: CombatReactionTrigger, command: &GameCommand) -> bool {
    let target = match command {
        GameCommand::DeclineCombatReaction => return true,
        GameCommand::UseProtectionReaction => {
            return trigger == CombatReactionTrigger::Protection;
        }
        GameCommand::UseAdditionalOpponentAttackForesight { .. }
        | GameCommand::UseAdditionalOpponentConditionSaveForesight { .. } => {
            return trigger == CombatReactionTrigger::AdditionalOpponentPreRoll;
        }
        GameCommand::UsePreparedCounter | GameCommand::DeflectHostileSpell { .. } => {
            return trigger == CombatReactionTrigger::OpponentCastSpell;
        }
        GameCommand::ResistCombatCondition { .. } => {
            return trigger == CombatReactionTrigger::ConditionApplied;
        }
        GameCommand::CastSpellAtTarget { target, .. }
        | GameCommand::CastFreeSpellAtTarget { target, .. }
        | GameCommand::CastSpellAtTargetWithMetamagic { target, .. }
        | GameCommand::CastFreeSpellAtTargetWithMetamagic { target, .. }
        | GameCommand::CastSpellAtTargetWithAdjustments { target, .. }
        | GameCommand::CastSpellAtAreaPoint { target, .. } => *target,
        _ => return false,
    };
    matches!(
        (trigger, target),
        (
            CombatReactionTrigger::HitByAttack | CombatReactionTrigger::OpponentCastSpell,
            CombatTarget::Player
        ) | (
            CombatReactionTrigger::OpponentCastSpell,
            CombatTarget::Enemy
        )
    )
}
