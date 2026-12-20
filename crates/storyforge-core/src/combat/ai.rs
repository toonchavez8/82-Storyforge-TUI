use serde::{Deserialize, Serialize};

use crate::Cover;

/// A reusable preference for an opponent's legal actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiPersonality {
    /// Prioritize damage.
    Aggressive,
    /// Prefer actions that protect the actor.
    Defensive,
    /// Preserve the actor's resources and safety.
    Cowardly,
    /// Prioritize the current objective.
    Strategic,
    /// Give equal preference to the available approaches.
    Chaotic,
    /// Prefer support and protection.
    Protective,
}

/// Optional weights replacing a personality's defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiWeights {
    /// Importance of progress toward an objective.
    pub objective: i8,
    /// Importance of survival.
    pub survival: i8,
    /// Importance of damage.
    pub damage: i8,
    /// Importance of support.
    pub support: i8,
    /// Penalty for spending a limited resource, from 0 to 10.
    pub resource_cost: i8,
}

impl AiPersonality {
    /// Returns the default weights for this personality.
    #[must_use]
    pub const fn weights(self) -> AiWeights {
        let (objective, survival, damage, support, resource_cost) = match self {
            Self::Aggressive => (2, 1, 5, 1, 1),
            Self::Defensive => (2, 5, 2, 2, 2),
            Self::Cowardly => (1, 6, 1, 1, 4),
            Self::Strategic => (5, 3, 3, 2, 2),
            Self::Chaotic => (2, 2, 2, 2, 0),
            Self::Protective => (2, 3, 2, 5, 1),
        };
        AiWeights {
            objective,
            survival,
            damage,
            support,
            resource_cost,
        }
    }
}

/// Optional encounter policy for choosing among legal actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiProfile {
    /// Default preference package.
    pub personality: AiPersonality,
    /// Optional authored weights for this encounter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weights: Option<AiWeights>,
}

impl AiProfile {
    /// Checks the authored weight bounds.
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.weights.is_none_or(|w| {
            [w.objective, w.survival, w.damage, w.support]
                .into_iter()
                .all(|value| (-10..=10).contains(&value))
                && (0..=10).contains(&w.resource_cost)
        })
    }
}

/// A previously observed player action, without private character information.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiObservedAction {
    /// The player attacked.
    Attack,
    /// The player cast a spell.
    Spell,
    /// The player moved.
    Movement,
    /// No relevant action has been observed.
    Other,
}

/// The information available to an opponent when selecting an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiView {
    /// Opponent's current hit points.
    pub own_hp: i32,
    /// Opponent's starting hit points.
    pub own_max_hp: i32,
    /// Public distance to the player.
    pub distance_feet: u16,
    /// Cover protecting the opponent from the player.
    pub cover: Cover,
    /// Whether an authored objective is active.
    pub objective_active: bool,
    /// Most recent observed player action.
    pub observed: AiObservedAction,
}

/// An action the combat resolver has already determined is legal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiAction {
    /// Advance the encounter's public timed objective.
    AdvanceObjective,
    /// Use the opponent's basic attack.
    BasicAttack,
    /// Use the opponent's authored spell.
    CastSpell,
    /// Take no action when no attack or spell is available.
    Wait,
}

/// Public estimates of a legal action's effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiCandidate {
    /// Legal action to consider.
    pub action: AiAction,
    /// Expected progress toward the objective, from 0 to 10.
    pub objective: u8,
    /// Estimated damage, from 0 to 10.
    pub damage: u8,
    /// Estimated support, from 0 to 10.
    pub support: u8,
    /// Limited resources spent, from 0 to 10.
    pub resource_cost: u8,
}

/// The components recorded for one legal action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiActionScore {
    /// Candidate action.
    pub action: AiAction,
    /// Objective contribution.
    pub objective: i32,
    /// Survival contribution.
    pub survival: i32,
    /// Damage contribution.
    pub damage: i32,
    /// Support contribution.
    pub support: i32,
    /// Additional preference for the action.
    pub personality: i32,
    /// Cost of limited resources.
    pub resource_cost: i32,
}

impl AiActionScore {
    /// Combines the components using saturating arithmetic.
    #[must_use]
    pub fn total(self) -> i32 {
        [
            self.objective,
            self.survival,
            self.damage,
            self.support,
            self.personality,
        ]
        .into_iter()
        .fold(0_i32, i32::saturating_add)
        .saturating_sub(self.resource_cost.max(0))
    }
}

/// The complete, replayable explanation of an opponent's selection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiDecision {
    /// Scores in the same order as the legal candidates.
    pub scores: Vec<AiActionScore>,
    /// Index of the selected score.
    pub winning_index: usize,
    /// Raw encounter random value, used only when scores tie.
    pub tie_break: Option<u32>,
}

/// Scores legal candidates and draws from the encounter RNG only to break ties.
#[must_use]
pub fn choose_ai_action(
    profile: AiProfile,
    view: AiView,
    candidates: &[AiCandidate],
    mut draw: impl FnMut() -> u32,
) -> Option<AiDecision> {
    if !profile.is_valid() || candidates.is_empty() {
        return None;
    }
    let weights = profile
        .weights
        .unwrap_or_else(|| profile.personality.weights());
    let hurt = view.own_hp.saturating_mul(2) <= view.own_max_hp;
    let scores: Vec<_> = candidates
        .iter()
        .map(|candidate| {
            let personality = match (profile.personality, candidate.action) {
                (AiPersonality::Aggressive, AiAction::BasicAttack)
                | (AiPersonality::Defensive | AiPersonality::Protective, AiAction::CastSpell) => 1,
                _ => 0,
            };
            let survival = if hurt && candidate.support > 0 {
                i32::from(weights.survival)
            } else {
                0
            };
            let observed = if view.observed == AiObservedAction::Spell
                && view.cover == Cover::Partial
                && candidate.support > 0
            {
                i32::from(weights.survival)
            } else {
                0
            };
            let range =
                i32::from(view.distance_feet == 0 && candidate.action == AiAction::BasicAttack);
            AiActionScore {
                action: candidate.action,
                objective: if view.objective_active {
                    i32::from(candidate.objective) * i32::from(weights.objective)
                } else {
                    0
                },
                survival: survival.saturating_add(observed),
                damage: i32::from(candidate.damage) * i32::from(weights.damage),
                support: i32::from(candidate.support) * i32::from(weights.support),
                personality: personality + range,
                resource_cost: i32::from(candidate.resource_cost)
                    * i32::from(weights.resource_cost),
            }
        })
        .collect();
    let best = scores.iter().map(|score| score.total()).max()?;
    let tied: Vec<_> = scores
        .iter()
        .enumerate()
        .filter_map(|(index, score)| (score.total() == best).then_some(index))
        .collect();
    let tie_break = (tied.len() > 1).then(&mut draw);
    let choice = tie_break.map_or(0, |value| usize::try_from(value).unwrap_or(0) % tied.len());
    Some(AiDecision {
        scores,
        winning_index: tied[choice],
        tie_break,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> AiView {
        AiView {
            own_hp: 10,
            own_max_hp: 10,
            distance_feet: 5,
            cover: Cover::None,
            objective_active: false,
            observed: AiObservedAction::Other,
        }
    }

    #[test]
    fn scores_only_legal_candidates_and_draws_only_for_ties() {
        let profile = AiProfile {
            personality: AiPersonality::Chaotic,
            weights: None,
        };
        let basic = AiCandidate {
            action: AiAction::BasicAttack,
            objective: 0,
            damage: 2,
            support: 0,
            resource_cost: 0,
        };
        let spell = AiCandidate {
            action: AiAction::CastSpell,
            ..basic
        };
        let first =
            choose_ai_action(profile, view(), &[basic], || panic!("unexpected draw")).unwrap();
        assert_eq!(first.winning_index, 0);
        assert_eq!(first.tie_break, None);
        let tied = choose_ai_action(profile, view(), &[basic, spell], || 1).unwrap();
        assert_eq!(tied.winning_index, 1);
        assert_eq!(tied.tie_break, Some(1));
        assert_eq!(tied.scores[0].total(), tied.scores[1].total());
        assert!(choose_ai_action(profile, view(), &[], || 0).is_none());
    }

    #[test]
    fn support_and_weight_validation_are_explicit() {
        let profile = AiProfile {
            personality: AiPersonality::Protective,
            weights: None,
        };
        let candidates = [
            AiCandidate {
                action: AiAction::BasicAttack,
                objective: 0,
                damage: 3,
                support: 0,
                resource_cost: 0,
            },
            AiCandidate {
                action: AiAction::CastSpell,
                objective: 0,
                damage: 0,
                support: 3,
                resource_cost: 1,
            },
        ];
        let decision = choose_ai_action(
            profile,
            AiView {
                own_hp: 2,
                ..view()
            },
            &candidates,
            || 0,
        )
        .unwrap();
        assert_eq!(decision.winning_index, 1);
        let invalid = AiProfile {
            weights: Some(AiWeights {
                damage: 11,
                ..profile.personality.weights()
            }),
            ..profile
        };
        assert!(!invalid.is_valid());
        assert!(choose_ai_action(invalid, view(), &candidates, || 0).is_none());
    }
}
