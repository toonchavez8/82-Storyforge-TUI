use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{AllyId, DuelAllyDefinition, OpponentId};
use crate::{
    CombatActor, CombatTarget, CompanionStatus, ContentId, GameState, MoraleState,
    TacticalDefinition,
};

/// An actor on the battlefield's one-dimensional duel axis.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BattlefieldActor {
    /// The player character.
    Player,
    /// The duel's primary opponent.
    Opponent,
    /// An additional opponent with a stable encounter-local ID.
    AdditionalOpponent(OpponentId),
    /// An identified companion.
    Companion(ContentId),
    /// A content-authored ally with encounter-local combat state.
    Ally(AllyId),
    /// Another identified combatant.
    Other(ContentId),
}

impl From<CombatTarget> for BattlefieldActor {
    fn from(target: CombatTarget) -> Self {
        match target {
            CombatTarget::Player => Self::Player,
            CombatTarget::Enemy => Self::Opponent,
            CombatTarget::AdditionalOpponent(id) => Self::AdditionalOpponent(id),
            CombatTarget::Ally(id) => Self::Ally(id),
        }
    }
}

/// A read-only view of one participant in the active encounter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombatantSnapshot {
    /// Stable battlefield identity.
    pub actor: BattlefieldActor,
    /// Position on the encounter axis, when recorded.
    pub position_feet: Option<i32>,
    /// Current hit points, when the participant tracks them.
    pub hit_points: Option<i32>,
    /// Cover from the opposing side.
    pub cover: Cover,
    /// Whether the companion has acted this round, when tracked.
    pub acted: Option<bool>,
}

impl GameState {
    /// Returns the active combatants in stable player, opponent, ally, and companion order.
    #[must_use]
    pub fn combatant_snapshots(&self) -> Vec<CombatantSnapshot> {
        let Some(combat) = self
            .combat
            .as_ref()
            .filter(|combat| combat.outcome.is_none())
        else {
            return Vec::new();
        };
        let position =
            |actor: &BattlefieldActor| combat.battlefield.as_ref()?.positions.get(actor).copied();
        let mut snapshots = vec![
            CombatantSnapshot {
                actor: BattlefieldActor::Player,
                position_feet: position(&BattlefieldActor::Player),
                hit_points: self.player_character.as_ref().map(|player| player.hp),
                cover: combat.cover_against(CombatTarget::Player),
                acted: None,
            },
            CombatantSnapshot {
                actor: BattlefieldActor::Opponent,
                position_feet: position(&BattlefieldActor::Opponent),
                hit_points: Some(combat.enemy_hp),
                cover: combat.cover_against(CombatTarget::Enemy),
                acted: None,
            },
        ];
        for ally in &combat.allies {
            if ally.hit_points <= 0 {
                continue;
            }
            let actor = BattlefieldActor::Ally(ally.id);
            snapshots.push(CombatantSnapshot {
                position_feet: position(&actor),
                hit_points: Some(ally.hit_points),
                cover: combat.cover_between_actors(&BattlefieldActor::Opponent, &actor),
                acted: None,
                actor,
            });
        }
        for (id, _) in self
            .companions
            .records
            .iter()
            .filter(|(_, record)| record.status == CompanionStatus::Active)
        {
            let acted = Some(self.companions.acted.contains(id));
            let actor = BattlefieldActor::Companion(id.clone());
            snapshots.push(CombatantSnapshot {
                position_feet: position(&actor),
                cover: combat.cover_between_actors(&BattlefieldActor::Opponent, &actor),
                acted,
                actor,
                hit_points: None,
            });
        }
        for additional in &combat.additional_opponents {
            if additional.hit_points <= 0 {
                continue;
            }
            let actor = BattlefieldActor::AdditionalOpponent(additional.id);
            snapshots.push(CombatantSnapshot {
                position_feet: position(&actor),
                hit_points: Some(additional.hit_points),
                cover: combat.cover_between_actors(&BattlefieldActor::Player, &actor),
                acted: None,
                actor,
            });
        }
        snapshots
    }
}

/// Protection provided by an authored stretch of the battlefield.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Cover {
    /// No cover.
    None,
    /// The target receives the ruleset's cover bonus.
    Partial,
    /// The target has three-quarters cover.
    ThreeQuarters,
    /// Direct targeting from outside the covered stretch is blocked.
    Full,
}

/// A fixed stretch of cover, measured in feet from the initial player position.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverArea {
    /// Inclusive starting coordinate.
    pub start: i32,
    /// Inclusive ending coordinate.
    pub end: i32,
    /// Protection provided to an actor in this area.
    pub cover: Cover,
}

/// Optional battlefield geometry for a duel.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattlefieldDefinition {
    /// Non-overlapping cover areas on the duel axis.
    pub cover_areas: Vec<CoverArea>,
    /// Passive allies whose positions and hit points belong to this encounter.
    ///
    /// Older battlefield definitions omit allies and continue to load as an
    /// encounter with only the player and opponents.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allies: Vec<DuelAllyDefinition>,
    /// Stable-ID ally chosen for the primary opponent's basic attack.
    ///
    /// The target is used while the ally is conscious; if the ally is downed,
    /// the primary opponent returns to targeting the player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enemy_attack_target: Option<AllyId>,
    /// Optional hazards, interactions, and objectives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tactics: Option<TacticalDefinition>,
}

impl BattlefieldDefinition {
    /// Checks bounds and overlap before a battlefield is installed.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let allies_valid = {
            let mut ids = BTreeSet::new();
            self.allies
                .iter()
                .all(|ally| ally.is_valid() && ids.insert(ally.id))
        };
        allies_valid
            && self
                .enemy_attack_target
                .is_none_or(|target| self.allies.iter().any(|ally| ally.id == target))
            && self
                .tactics
                .as_ref()
                .is_none_or(TacticalDefinition::is_valid)
            && self.cover_areas.iter().enumerate().all(|(index, area)| {
                area.start <= area.end
                    && (-65_535..=65_535).contains(&area.start)
                    && (-65_535..=65_535).contains(&area.end)
                    && self.cover_areas[..index]
                        .iter()
                        .all(|other| area.end < other.start || other.end < area.start)
            })
    }
}

/// The active ruleset's protection for partial cover.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverRules {
    /// Bonus to armor class and Dexterity saving throws.
    pub partial_bonus: u8,
    /// Optional bonus for three-quarters cover.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub three_quarters_bonus: Option<u8>,
}

impl CoverRules {
    /// Whether this profile has a supported bonus.
    #[must_use]
    pub const fn is_valid(&self) -> bool {
        self.partial_bonus > 0
            && self.partial_bonus <= 10
            && match self.three_quarters_bonus {
                Some(bonus) => bonus > self.partial_bonus && bonus <= 10,
                None => true,
            }
    }

    /// Returns the bonus for protective cover when this profile defines it.
    #[must_use]
    pub const fn bonus_for(&self, cover: Cover) -> Option<u8> {
        match cover {
            Cover::None => Some(0),
            Cover::Partial => Some(self.partial_bonus),
            Cover::ThreeQuarters => self.three_quarters_bonus,
            Cover::Full => None,
        }
    }
}

/// Saved positions and fixed cover for an active battlefield.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattlefieldState {
    /// Called helpers that have not yet expired.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub summons: BTreeMap<ContentId, crate::SummonedAlly>,
    /// Ended helpers, retained to prevent repeated calls in this encounter.
    #[serde(
        default,
        alias = "expired_summons",
        skip_serializing_if = "BTreeSet::is_empty"
    )]
    pub retired_summons: BTreeSet<ContentId>,
    /// Completed rounds of the opposing timed threat.
    #[serde(default)]
    pub threat_progress: u16,
    /// Most recently entered boss phase.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boss_phase: Option<ContentId>,
    /// Effective actions for bosses with cumulative phase changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boss_actions: Option<BTreeSet<crate::BossAction>>,
    /// Prioritized phases already entered. Legacy ordered phases use `boss_phase` alone.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub entered_boss_phases: BTreeSet<ContentId>,
    /// Optional saved morale for the opponent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub morale: Option<MoraleState>,
    /// The player's response to an opponent's demand, if one was made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surrender_demand: Option<crate::SurrenderDemandStatus>,
    /// Protected interactions disabled by the opponent.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub opponent_disabled_targets: BTreeSet<ContentId>,
    /// Positions in feet on the fixed encounter axis.
    pub positions: BTreeMap<BattlefieldActor, i32>,
    /// Fixed cover areas from the encounter definition.
    pub cover_areas: Vec<CoverArea>,
    /// Interactions already used in this encounter.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub disabled_interactables: BTreeSet<ContentId>,
    /// Objectives completed in this encounter.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub completed_objectives: BTreeSet<ContentId>,
}

impl BattlefieldState {
    /// Creates the initial battlefield and installs all authored actor positions.
    #[must_use]
    pub fn new(definition: &BattlefieldDefinition, distance: u16) -> Self {
        let mut positions = BTreeMap::from([
            (BattlefieldActor::Player, 0),
            (BattlefieldActor::Opponent, i32::from(distance)),
        ]);
        positions.extend(
            definition
                .allies
                .iter()
                .map(|ally| (BattlefieldActor::Ally(ally.id), ally.position_feet)),
        );
        Self {
            summons: BTreeMap::new(),
            retired_summons: BTreeSet::new(),
            threat_progress: 0,
            boss_phase: None,
            boss_actions: None,
            entered_boss_phases: BTreeSet::new(),
            morale: definition
                .tactics
                .as_ref()
                .and_then(|tactics| tactics.morale.as_ref())
                .map(MoraleState::new),
            surrender_demand: None,
            opponent_disabled_targets: BTreeSet::new(),
            positions,
            cover_areas: definition.cover_areas.clone(),
            disabled_interactables: BTreeSet::new(),
            completed_objectives: BTreeSet::new(),
        }
    }

    /// Returns the distance in feet between two known actors.
    #[must_use]
    pub fn distance(&self, from: &BattlefieldActor, to: &BattlefieldActor) -> Option<u32> {
        Some(self.positions.get(from)?.abs_diff(*self.positions.get(to)?))
    }

    /// Returns cover protecting the target from the source's position.
    #[must_use]
    pub fn cover_between(&self, from: &BattlefieldActor, to: &BattlefieldActor) -> Cover {
        let (Some(source), Some(target)) = (self.positions.get(from), self.positions.get(to))
        else {
            return Cover::None;
        };
        self.cover_areas
            .iter()
            .filter(|area| {
                (area.start..=area.end).contains(target)
                    && !(area.start..=area.end).contains(source)
            })
            .map(|area| area.cover)
            .max()
            .unwrap_or(Cover::None)
    }

    /// Updates positions after a validated duel movement event.
    pub(crate) fn duel_moved(&mut self, actor: CombatActor, previous: u16, current: u16) {
        let direction = self.duel_direction();
        let (actor, change) = match actor {
            CombatActor::Player => (
                BattlefieldActor::Player,
                i32::from(previous) - i32::from(current),
            ),
            CombatActor::Enemy => (
                BattlefieldActor::Opponent,
                i32::from(current) - i32::from(previous),
            ),
        };
        if let Some(position) = self.positions.get_mut(&actor) {
            *position = position.saturating_add(change * direction);
        }
    }

    /// Moves one opponent away from the player while preserving its side of the field.
    pub(crate) fn opponent_target_moved(
        &mut self,
        target: CombatTarget,
        previous: u16,
        current: u16,
    ) -> Option<i32> {
        let actor = BattlefieldActor::from(target);
        let player_position = self.positions.get(&BattlefieldActor::Player).copied()?;
        let position = self.positions.get_mut(&actor)?;
        let direction = if *position >= player_position { 1 } else { -1 };
        let movement = i32::from(current).saturating_sub(i32::from(previous));
        *position = position.saturating_add(direction * movement);
        Some(position.saturating_sub(player_position))
    }

    fn duel_direction(&self) -> i32 {
        match (
            self.positions.get(&BattlefieldActor::Player),
            self.positions.get(&BattlefieldActor::Opponent),
        ) {
            (Some(player), Some(opponent)) if player > opponent => -1,
            _ => 1,
        }
    }

    /// Places the player on the far side of the opponent after a validated crossing.
    pub(crate) fn player_crossed_opponent(&mut self, clearance: u16) {
        let direction = self.duel_direction();
        if let Some(opponent) = self.positions.get(&BattlefieldActor::Opponent).copied()
            && let Some(player) = self.positions.get_mut(&BattlefieldActor::Player)
        {
            *player = opponent.saturating_add(i32::from(clearance) * direction);
        }
    }

    /// Returns the cover against the other duel participant.
    #[must_use]
    pub fn duel_cover(&self, target: CombatTarget) -> Cover {
        let (from, to) = match target {
            CombatTarget::Player => (BattlefieldActor::Opponent, BattlefieldActor::Player),
            CombatTarget::Enemy => (BattlefieldActor::Player, BattlefieldActor::Opponent),
            CombatTarget::AdditionalOpponent(id) => (
                BattlefieldActor::Player,
                BattlefieldActor::AdditionalOpponent(id),
            ),
            CombatTarget::Ally(id) => (BattlefieldActor::Opponent, BattlefieldActor::Ally(id)),
        };
        self.cover_between(&from, &to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_cover_and_motion_use_fixed_coordinates() {
        let definition = BattlefieldDefinition {
            cover_areas: vec![CoverArea {
                start: 20,
                end: 35,
                cover: Cover::Partial,
            }],
            ..BattlefieldDefinition::default()
        };
        assert!(definition.is_valid());
        let mut field = BattlefieldState::new(&definition, 30);
        let companion = BattlefieldActor::Companion(ContentId::new("test.actor.ally").unwrap());
        field.positions.insert(companion.clone(), -10);
        assert_eq!(
            field.distance(&companion, &BattlefieldActor::Opponent),
            Some(40)
        );
        assert_eq!(field.duel_cover(CombatTarget::Enemy), Cover::Partial);
        field.duel_moved(CombatActor::Enemy, 30, 25);
        assert_eq!(
            field.distance(&BattlefieldActor::Player, &BattlefieldActor::Opponent),
            Some(25)
        );
        field.duel_moved(CombatActor::Player, 25, 5);
        assert_eq!(field.duel_cover(CombatTarget::Enemy), Cover::None);
        assert_eq!(
            field.distance(&BattlefieldActor::Player, &BattlefieldActor::Opponent),
            Some(5)
        );
        let mut invalid = definition;
        invalid.cover_areas.push(CoverArea {
            start: 35,
            end: 40,
            cover: Cover::Full,
        });
        assert!(!invalid.is_valid());
    }

    #[test]
    fn battlefield_validates_unique_allies_and_preserves_their_starting_positions() {
        let ally = DuelAllyDefinition {
            id: AllyId(1),
            name: "Courtyard partner".to_owned(),
            hit_points: 8,
            armor_class: 12,
            position_feet: 5,
        };
        let definition = BattlefieldDefinition {
            allies: vec![ally.clone()],
            enemy_attack_target: Some(ally.id),
            ..BattlefieldDefinition::default()
        };
        assert!(definition.is_valid());
        let state = BattlefieldState::new(&definition, 30);
        assert_eq!(
            state.positions.get(&BattlefieldActor::Ally(ally.id)),
            Some(&5)
        );

        let duplicate = BattlefieldDefinition {
            allies: vec![ally.clone(), ally],
            ..BattlefieldDefinition::default()
        };
        assert!(!duplicate.is_valid());

        let missing_target = BattlefieldDefinition {
            enemy_attack_target: Some(AllyId(8)),
            ..definition
        };
        assert!(!missing_target.is_valid());
    }

    #[test]
    fn old_battlefield_saves_default_to_player_attack_targeting() {
        let restored: BattlefieldDefinition =
            ron::from_str("(cover_areas: [], allies: [], tactics: None)")
                .expect("legacy battlefield data should still deserialize");

        assert_eq!(restored.enemy_attack_target, None);
    }
}
