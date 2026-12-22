//! Named tactical areas and explicit visibility between them.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{BattlefieldActor, CombatState, ContentId, Cover};

/// A named interval on the encounter's movement axis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TacticalZone {
    /// Stable encounter-local identifier.
    pub id: ContentId,
    /// Name shown in the combat panel.
    pub title: String,
    /// Inclusive first coordinate.
    pub start: i32,
    /// Inclusive last coordinate.
    pub end: i32,
}

/// Visibility and cover from one named zone to another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZoneVisibility {
    /// Source zone.
    pub from: ContentId,
    /// Target zone.
    pub to: ContentId,
    /// Cover for a target in the destination zone.
    pub cover: Cover,
    /// Whether the link blocks direct sight.
    pub blocks_sight: bool,
    /// Whether the same rule applies in reverse.
    #[serde(default)]
    pub bidirectional: bool,
}

/// An opposing objective that progresses once per completed round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimedThreat {
    /// Stable encounter-local identifier.
    pub id: ContentId,
    /// Name displayed in the combat panel.
    pub title: String,
    /// Number of completed rounds before the threat succeeds.
    pub rounds: u16,
    /// Completing this objective stops the threat.
    pub stopped_by: ContentId,
}

/// A temporary helper that can operate specified nearby interactions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummonDefinition {
    /// Stable encounter-local identifier.
    pub id: ContentId,
    /// Name shown in the combat menu.
    pub title: String,
    /// Number of rounds the helper remains available.
    pub rounds: u16,
    /// Maximum distance from the helper to an interaction.
    pub range_feet: u16,
    /// Interactions the helper can operate.
    pub interactions: Vec<ContentId>,
}

/// A called helper's saved position and expiry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummonedAlly {
    /// Position when the helper was called.
    pub position: i32,
    /// First round in which the helper is unavailable.
    pub expires_round: u32,
}

pub(super) fn valid_zones(zones: &[TacticalZone], links: &[ZoneVisibility]) -> bool {
    let mut ids = BTreeSet::new();
    let valid = zones.iter().enumerate().all(|(index, zone)| {
        ids.insert(&zone.id)
            && !zone.title.trim().is_empty()
            && (-65_535..=65_535).contains(&zone.start)
            && zone.start <= zone.end
            && (-65_535..=65_535).contains(&zone.end)
            && zones[..index]
                .iter()
                .all(|other| zone.end < other.start || other.end < zone.start)
    });
    let mut directions = BTreeSet::new();
    valid
        && links.iter().all(|link| {
            link.from != link.to
                && ids.contains(&link.from)
                && ids.contains(&link.to)
                && directions.insert((&link.from, &link.to))
                && (!link.bidirectional || directions.insert((&link.to, &link.from)))
        })
}

impl CombatState {
    fn summon_definitions(&self) -> &[SummonDefinition] {
        self.setup
            .battlefield
            .as_ref()
            .and_then(|field| field.tactics.as_ref())
            .map_or(&[], |tactics| tactics.summons.as_slice())
    }

    /// Lists uncalled helpers when the encounter has capacity for another.
    #[must_use]
    pub fn available_summon_calls(&self) -> Vec<(u16, &SummonDefinition)> {
        let Some(field) = &self.battlefield else {
            return Vec::new();
        };
        let limit = self
            .setup
            .battlefield
            .as_ref()
            .and_then(|map| map.tactics.as_ref())
            .and_then(|tactics| tactics.max_active_summons);
        if limit.is_some_and(|limit| {
            field
                .summons
                .values()
                .filter(|ally| self.round < ally.expires_round)
                .count()
                >= usize::from(limit)
        }) {
            return Vec::new();
        }
        self.summon_definitions()
            .iter()
            .enumerate()
            .filter_map(|(index, definition)| {
                if field.summons.contains_key(&definition.id)
                    || field.retired_summons.contains(&definition.id)
                {
                    return None;
                }
                Some((u16::try_from(index).ok()?, definition))
            })
            .collect()
    }

    /// Returns the saved state produced by calling a helper.
    pub(crate) fn summon_call(&self, index: u16) -> Option<(ContentId, SummonedAlly)> {
        let (_, definition) = self
            .available_summon_calls()
            .into_iter()
            .find(|(i, _)| *i == index)?;
        let position = *self
            .battlefield
            .as_ref()?
            .positions
            .get(&BattlefieldActor::Player)?;
        let expires_round = self.round.checked_add(u32::from(definition.rounds))?;
        Some((
            definition.id.clone(),
            SummonedAlly {
                position,
                expires_round,
            },
        ))
    }

    /// Removes a helper only after its authored lifetime has ended.
    pub(crate) fn expire_summon(&mut self, summon: &ContentId) -> bool {
        let Some(field) = self.battlefield.as_ref() else {
            return false;
        };
        if field
            .summons
            .get(summon)
            .is_none_or(|ally| self.round < ally.expires_round)
        {
            return false;
        }
        self.retire_summon(summon)
    }

    /// Lists active helpers the player can dismiss.
    #[must_use]
    pub fn available_summon_dismissals(&self) -> Vec<(u16, &SummonDefinition)> {
        let Some(field) = &self.battlefield else {
            return Vec::new();
        };
        self.summon_definitions()
            .iter()
            .enumerate()
            .filter_map(|(index, definition)| {
                field
                    .summons
                    .get(&definition.id)
                    .filter(|ally| self.round < ally.expires_round)?;
                Some((u16::try_from(index).ok()?, definition))
            })
            .collect()
    }

    /// Ends an active helper selected by its authored index.
    pub(crate) fn dismiss_summon(&mut self, index: u16) -> Option<ContentId> {
        let (_, definition) = self
            .available_summon_dismissals()
            .into_iter()
            .find(|(i, _)| *i == index)?;
        let summon = definition.id.clone();
        self.retire_summon(&summon).then_some(summon)
    }

    fn retire_summon(&mut self, summon: &ContentId) -> bool {
        let Some(field) = self.battlefield.as_mut() else {
            return false;
        };
        if field.summons.remove(summon).is_none() {
            return false;
        }
        field.retired_summons.insert(summon.clone());
        true
    }

    /// Returns helpers due to expire at the start of the supplied round.
    pub(crate) fn summons_expiring_at(&self, round: u32) -> Vec<ContentId> {
        self.battlefield.as_ref().map_or_else(Vec::new, |field| {
            field
                .summons
                .iter()
                .filter(|(_, ally)| round >= ally.expires_round)
                .map(|(id, _)| id.clone())
                .collect()
        })
    }

    /// Lists legal interactions that a called helper can perform this round.
    #[must_use]
    pub fn available_summon_interactions(&self) -> Vec<(u16, u16, &crate::InteractableDefinition)> {
        let Some(field) = &self.battlefield else {
            return Vec::new();
        };
        let Some(tactics) = self
            .setup
            .battlefield
            .as_ref()
            .and_then(|map| map.tactics.as_ref())
        else {
            return Vec::new();
        };
        let mut available = Vec::new();
        for (summon_index, definition) in tactics.summons.iter().enumerate() {
            let Some(summon) = field
                .summons
                .get(&definition.id)
                .filter(|summon| self.round < summon.expires_round)
            else {
                continue;
            };
            for (item_index, item) in tactics.interactables.iter().enumerate() {
                if definition.interactions.contains(&item.id)
                    && self.ritual_step_ready(&item.id)
                    && !field.disabled_interactables.contains(&item.id)
                    && summon.position.abs_diff(item.position) <= u32::from(definition.range_feet)
                    && let (Ok(summon_index), Ok(item_index)) =
                        (u16::try_from(summon_index), u16::try_from(item_index))
                {
                    available.push((summon_index, item_index, item));
                }
            }
        }
        available
    }
}

impl CombatState {
    pub(crate) fn next_threat_step(&self) -> Option<(&TimedThreat, u16)> {
        let field = self.battlefield.as_ref()?;
        let threat = self
            .setup
            .battlefield
            .as_ref()?
            .tactics
            .as_ref()?
            .threat
            .as_ref()?;
        if field.completed_objectives.contains(&threat.stopped_by)
            || field.threat_progress >= threat.rounds
        {
            return None;
        }
        Some((threat, field.threat_progress + 1))
    }

    /// Whether the participant occupies an area authored as direct sunlight.
    #[must_use]
    pub fn in_direct_sunlight(&self, actor: &BattlefieldActor) -> bool {
        let Some(zone) = self.zone_for(actor) else {
            return false;
        };
        self.setup
            .battlefield
            .as_ref()
            .and_then(|field| field.tactics.as_ref())
            .is_some_and(|tactics| tactics.sunlit_zones.contains(&zone.id))
    }

    /// Returns the named zone occupied by a participant, when the map defines one.
    #[must_use]
    pub fn zone_for(&self, actor: &BattlefieldActor) -> Option<&TacticalZone> {
        let position = self.battlefield.as_ref()?.positions.get(actor)?;
        self.setup
            .battlefield
            .as_ref()?
            .tactics
            .as_ref()?
            .zones
            .iter()
            .find(|zone| (zone.start..=zone.end).contains(position))
    }

    pub(super) fn zone_visibility(
        &self,
        from: &BattlefieldActor,
        to: &BattlefieldActor,
    ) -> Option<(bool, Cover)> {
        let tactics = self.setup.battlefield.as_ref()?.tactics.as_ref()?;
        if tactics.zones.is_empty() {
            return None;
        }
        let (Some(source), Some(target)) = (self.zone_for(from), self.zone_for(to)) else {
            return Some((false, Cover::Full));
        };
        if source.id == target.id {
            return Some((true, Cover::None));
        }
        Some(
            tactics
                .visibility
                .iter()
                .find(|link| {
                    (link.from == source.id && link.to == target.id)
                        || (link.bidirectional && link.from == target.id && link.to == source.id)
                })
                .map_or((false, Cover::Full), |link| {
                    (!link.blocks_sight, link.cover)
                }),
        )
    }
}
