use serde::{Deserialize, Serialize};

use crate::{CombatState, CombatTarget, GameEvent};

/// Optional morale rules for a duel opponent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoraleDefinition {
    /// Starting morale.
    pub maximum: u16,
    /// Morale at or below which the opponent offers surrender.
    pub surrender_threshold: u16,
    /// Morale lost per hit point of damage received.
    pub loss_per_hit_point: u8,
    /// Terms shown when the player requests them.
    pub terms: String,
}

impl MoraleDefinition {
    /// Checks the threshold and the authored terms.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.maximum > self.surrender_threshold
            && self.loss_per_hit_point > 0
            && !self.terms.trim().is_empty()
    }
}

/// The current state of an opponent's surrender offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurrenderStatus {
    /// No offer has been made.
    Unoffered,
    /// The player may respond.
    Pending,
    /// Terms were requested and the player may accept or refuse.
    TermsRequested,
    /// The player refused the offer.
    Refused,
    /// The player accepted the offer.
    Accepted,
}

/// A response to an opponent's surrender offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurrenderResponse {
    /// End the duel peacefully.
    Accept,
    /// Continue the duel.
    Refuse,
    /// Show the opponent's authored terms.
    DemandTerms,
}

/// Saved morale and offer state for one opponent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoraleState {
    /// Current morale.
    pub current: u16,
    /// Hit points at the last morale evaluation.
    pub last_hit_points: Option<i32>,
    /// Current surrender offer state.
    pub surrender: SurrenderStatus,
}

impl MoraleState {
    pub(crate) fn new(definition: &MoraleDefinition) -> Self {
        Self {
            current: definition.maximum,
            last_hit_points: None,
            surrender: SurrenderStatus::Unoffered,
        }
    }
}

impl CombatState {
    pub(crate) fn morale_definition(&self) -> Option<&MoraleDefinition> {
        self.setup
            .battlefield
            .as_ref()?
            .tactics
            .as_ref()?
            .morale
            .as_ref()
    }

    /// Returns the saved surrender status when the encounter uses morale.
    #[must_use]
    pub fn surrender_status(&self) -> Option<SurrenderStatus> {
        Some(self.battlefield.as_ref()?.morale.as_ref()?.surrender)
    }

    pub(crate) fn next_morale(&self, hp: i32) -> Option<u16> {
        let definition = self.morale_definition()?;
        let state = self.battlefield.as_ref()?.morale.as_ref()?;
        let previous_hp = state.last_hit_points.unwrap_or(self.setup.enemy_hp).max(0);
        let loss = u32::try_from(previous_hp.saturating_sub(hp.max(0))).unwrap_or(0);
        let loss = loss.saturating_mul(u32::from(definition.loss_per_hit_point));
        u16::try_from(u32::from(state.current).saturating_sub(loss)).ok()
    }
}

/// Evaluates damage once before the opponent's turn and pauses for an offer.
pub(crate) fn advance_morale(events: &mut Vec<GameEvent>, combat: &mut CombatState) -> bool {
    let hp = events
        .iter()
        .rev()
        .find_map(|event| match event {
            GameEvent::CombatDamageApplied {
                target: CombatTarget::Enemy,
                remaining_hp,
                ..
            } => Some(*remaining_hp),
            _ => None,
        })
        .unwrap_or(combat.enemy_hp)
        .min(combat.enemy_hp);
    if hp <= 0 {
        return false;
    }
    let Some(next) = combat.next_morale(hp) else {
        return false;
    };
    let Some(threshold) = combat
        .morale_definition()
        .map(|definition| definition.surrender_threshold)
    else {
        return false;
    };
    let Some(morale) = combat
        .battlefield
        .as_mut()
        .and_then(|field| field.morale.as_mut())
    else {
        return false;
    };
    if next != morale.current
        || morale
            .last_hit_points
            .is_some_and(|previous| previous != hp)
    {
        events.push(GameEvent::CombatMoraleChanged {
            previous: morale.current,
            current: next,
            hit_points: hp,
        });
        morale.current = next;
        morale.last_hit_points = Some(hp);
    }
    if morale.current <= threshold && morale.surrender == SurrenderStatus::Unoffered {
        morale.surrender = SurrenderStatus::Pending;
        events.push(GameEvent::CombatSurrenderOffered);
        return true;
    }
    false
}
