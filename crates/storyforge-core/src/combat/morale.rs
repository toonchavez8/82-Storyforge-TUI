use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{Ability, CombatState, CombatTarget, ContentId, GameEvent};

/// An optional attempt to reduce an opponent's morale through intimidation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoraleIntimidation {
    /// Ability used for the check.
    pub ability: Ability,
    /// Optional ruleset skill used for proficiency and feature bonuses.
    pub skill: Option<ContentId>,
    /// Difficulty class for the check.
    pub dc: u8,
    /// Morale lost on a successful check.
    pub loss: u16,
}

/// Optional morale rules for a duel opponent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoraleDefinition {
    /// Starting morale.
    pub maximum: u16,
    /// Morale at or below which the opponent offers surrender.
    pub surrender_threshold: u16,
    /// Morale lost per hit point of damage received.
    pub loss_per_hit_point: u8,
    /// Morale lost when each named objective is completed by the player.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub loss_on_objectives: BTreeMap<ContentId, u16>,
    /// Optional once-per-encounter intimidation check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intimidation: Option<MoraleIntimidation>,
    /// Terms shown when the player requests them.
    pub terms: String,
}

impl MoraleDefinition {
    /// Checks the threshold and the authored terms.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.maximum > self.surrender_threshold
            && self.loss_per_hit_point > 0
            && self.loss_on_objectives.values().all(|loss| *loss > 0)
            && self
                .intimidation
                .as_ref()
                .is_none_or(|rule| (1..=30).contains(&rule.dc) && rule.loss > 0)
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

/// The player's response state for an opponent's surrender demand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurrenderDemandStatus {
    /// The player must respond before combat continues.
    Pending,
    /// The player surrendered.
    Accepted,
    /// The player chose to continue fighting.
    Refused,
}

/// Saved morale and offer state for one opponent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoraleState {
    /// Current morale.
    pub current: u16,
    /// Hit points at the last morale evaluation.
    pub last_hit_points: Option<i32>,
    /// Objectives already charged against morale.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub accounted_objectives: BTreeSet<ContentId>,
    /// Whether the player has attempted the authored intimidation check.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub intimidation_attempted: bool,
    /// Current surrender offer state.
    pub surrender: SurrenderStatus,
}

impl MoraleState {
    pub(crate) fn new(definition: &MoraleDefinition) -> Self {
        Self {
            current: definition.maximum,
            last_hit_points: None,
            accounted_objectives: BTreeSet::new(),
            intimidation_attempted: false,
            surrender: SurrenderStatus::Unoffered,
        }
    }
}

impl CombatState {
    /// Returns the saved response state for an opponent's surrender demand.
    #[must_use]
    pub fn surrender_demand_status(&self) -> Option<SurrenderDemandStatus> {
        self.battlefield.as_ref()?.surrender_demand
    }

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

    /// Whether the player may attempt the encounter's intimidation check.
    #[must_use]
    pub fn can_intimidate(&self) -> bool {
        self.morale_definition()
            .is_some_and(|definition| definition.intimidation.is_some())
            && self
                .battlefield
                .as_ref()
                .and_then(|field| field.morale.as_ref())
                .is_some_and(|morale| {
                    !morale.intimidation_attempted && morale.surrender == SurrenderStatus::Unoffered
                })
    }

    pub(crate) fn apply_intimidation(&mut self, success: bool) -> Option<u16> {
        if !self.can_intimidate() {
            return None;
        }
        let loss = self.morale_definition()?.intimidation.as_ref()?.loss;
        let morale = self.battlefield.as_mut()?.morale.as_mut()?;
        morale.intimidation_attempted = true;
        if success {
            morale.current = morale.current.saturating_sub(loss);
        }
        Some(morale.current)
    }

    pub(crate) fn next_morale(&self, hp: i32) -> Option<u16> {
        let definition = self.morale_definition()?;
        let state = self.battlefield.as_ref()?.morale.as_ref()?;
        let previous_hp = state.last_hit_points.unwrap_or(self.setup.enemy_hp).max(0);
        let loss = u32::try_from(previous_hp.saturating_sub(hp.max(0))).unwrap_or(0);
        let loss = loss.saturating_mul(u32::from(definition.loss_per_hit_point));
        u16::try_from(u32::from(state.current).saturating_sub(loss)).ok()
    }

    pub(crate) fn next_morale_objective(&self) -> Option<(ContentId, u16, u16)> {
        let definition = self.morale_definition()?;
        let field = self.battlefield.as_ref()?;
        let morale = field.morale.as_ref()?;
        definition.loss_on_objectives.iter().find_map(|(id, loss)| {
            (field.completed_objectives.contains(id) && !morale.accounted_objectives.contains(id))
                .then(|| {
                    (
                        id.clone(),
                        morale.current,
                        morale.current.saturating_sub(*loss),
                    )
                })
        })
    }

    pub(crate) fn apply_morale_objective(&mut self, id: &ContentId, previous: u16, current: u16) {
        if self.next_morale_objective() != Some((id.clone(), previous, current)) {
            return;
        }
        if let Some(morale) = self
            .battlefield
            .as_mut()
            .and_then(|field| field.morale.as_mut())
        {
            morale.current = current;
            morale.accounted_objectives.insert(id.clone());
        }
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
    while let Some((objective, previous, current)) = combat.next_morale_objective() {
        combat.apply_morale_objective(&objective, previous, current);
        events.push(GameEvent::CombatMoraleObjectiveLost {
            objective,
            previous,
            current,
        });
    }
    let Some(morale) = combat
        .battlefield
        .as_mut()
        .and_then(|field| field.morale.as_mut())
    else {
        return false;
    };
    if morale.current <= threshold && morale.surrender == SurrenderStatus::Unoffered {
        morale.surrender = SurrenderStatus::Pending;
        events.push(GameEvent::CombatSurrenderOffered);
        return true;
    }
    false
}
