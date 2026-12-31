//! Persistent combat area state and spatial queries.

use serde::{Deserialize, Serialize};

use super::CombatTarget;
use crate::ContentId;

/// A persistent spatial effect represented on the duel's one-dimensional axis.
///
/// The player is the moving origin. `center_feet_from_player` is shifted when
/// the player changes separation, keeping the area fixed in encounter space.
/// This supports line-of-sight and membership checks for the current
/// one-opponent duel model; it does not represent a general battle map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatArea {
    /// Kind of spatial rule supplied by the active ruleset spell.
    pub kind: CombatAreaKind,
    /// Spell that created this area.
    pub source_spell: ContentId,
    /// Area center in feet along the duel axis, measured from the player's
    /// current position. Negative values are behind the player.
    pub center_feet_from_player: i32,
    /// Radius of the area in feet.
    pub radius_feet: u16,
    /// Remaining combat rounds before the area expires.
    pub rounds_remaining: u16,
    /// Whether releasing or losing concentration ends this area.
    pub requires_concentration: bool,
    /// Wind speed in miles per hour that disperses the area, if applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disperses_at_wind_speed_mph: Option<u16>,
    /// Highest spell level an active barrier blocks when cast from outside.
    ///
    /// Older saves omit this field; non-barrier areas leave it unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocks_spell_levels_through: Option<u8>,
}

/// Spatial behavior supported by a persistent combat area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatAreaKind {
    /// Blocks sight through the area as heavy obscurement does.
    HeavyObscurement,
    /// Costs one extra foot per foot of ground movement within the area.
    DifficultTerrain,
    /// Blocks attacks and qualifying spells from outside the area.
    SpellBarrier,
    /// Extinguishes exposed flames in the forward 30-foot duel-axis cone.
    FlameDousingCone,
}

impl CombatArea {
    /// Moves the area's player-relative center after the player changes
    /// separation, while leaving the area fixed relative to the opponent.
    pub fn follow_player_distance_change(
        &mut self,
        previous_distance_feet: u16,
        current_distance_feet: u16,
    ) {
        // Aguamenti's water cone is a sustained effect centered on its caster,
        // so it follows the player's origin instead of staying fixed in the
        // encounter space like Darkness or a barrier.
        if self.kind == CombatAreaKind::FlameDousingCone {
            self.center_feet_from_player = 0;
            return;
        }
        let distance_change = i32::from(current_distance_feet) - i32::from(previous_distance_feet);
        self.center_feet_from_player = self.center_feet_from_player.saturating_add(distance_change);
    }

    /// Reverses the player-relative axis when crossing to the opponent's far side.
    pub(crate) fn follow_player_crossing(&mut self, previous: u16, clearance: u16) {
        if self.kind == CombatAreaKind::FlameDousingCone {
            self.center_feet_from_player = 0;
            return;
        }
        let traveled = i32::from(previous) + i32::from(clearance);
        self.center_feet_from_player = traveled.saturating_sub(self.center_feet_from_player);
    }

    /// Reports whether the area covers a combatant on the duel axis.
    #[must_use]
    pub fn contains_combatant(&self, target: CombatTarget, opponent_distance_feet: u16) -> bool {
        let position = match target {
            CombatTarget::Player => 0,
            CombatTarget::Enemy => i32::from(opponent_distance_feet),
            // This legacy helper only receives the primary opponent's distance.
            // Callers with an added opponent use `contains_axis_position`.
            CombatTarget::AdditionalOpponent(_) | CombatTarget::Ally(_) => return false,
        };
        self.contains_axis_position(position)
    }

    /// Reports whether this area intersects the line segment between two
    /// positions on the duel axis.
    #[must_use]
    pub fn intersects_sight_segment(&self, from_feet: i32, to_feet: i32) -> bool {
        if self.rounds_remaining == 0 {
            return false;
        }
        let segment_start = i64::from(from_feet.min(to_feet));
        let segment_end = i64::from(from_feet.max(to_feet));
        let center = i64::from(self.center_feet_from_player);
        let radius = i64::from(self.radius_feet);
        segment_start <= center + radius && center - radius <= segment_end
    }

    pub(crate) fn contains_axis_position(&self, position_feet: i32) -> bool {
        let offset = i64::from(position_feet) - i64::from(self.center_feet_from_player);
        let inside = if self.kind == CombatAreaKind::FlameDousingCone {
            (0..=i64::from(self.radius_feet)).contains(&offset)
        } else {
            offset.abs() <= i64::from(self.radius_feet)
        };
        inside && self.rounds_remaining > 0
    }

    /// Whether this barrier protects a target inside it from the source outside.
    ///
    /// Basic attacks pass `None`; spells pass their authored base spell level,
    /// so spending a higher slot does not change whether this barrier blocks it.
    #[must_use]
    pub(crate) fn blocks_effect_from_outside(
        &self,
        source_feet: i32,
        target_feet: i32,
        spell_level: Option<u8>,
    ) -> bool {
        if self.kind != CombatAreaKind::SpellBarrier || self.rounds_remaining == 0 {
            return false;
        }
        let Some(maximum_spell_level) = self.blocks_spell_levels_through else {
            return false;
        };
        !self.contains_axis_position(source_feet)
            && self.contains_axis_position(target_feet)
            && spell_level.is_none_or(|level| level <= maximum_spell_level)
    }
}
