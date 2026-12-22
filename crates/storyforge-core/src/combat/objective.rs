use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{
    AiProfile, BattlefieldActor, BossDefinition, CombatState, ContentId, CounterDefinition,
    MoraleDefinition, SurrenderStatus,
};

/// A visible hazard that acts at the start of each opposing turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HazardDefinition {
    /// Stable encounter-local identifier.
    pub id: ContentId,
    /// Warning displayed before the hazard activates.
    pub warning: String,
    /// Inclusive starting coordinate on the battlefield axis.
    pub start: i32,
    /// Inclusive ending coordinate.
    pub end: i32,
    /// Number of rounds for which the hazard remains active.
    pub duration_rounds: u16,
    /// Ability used to resist the hazard.
    pub save_ability: ContentId,
    /// Difficulty of the saving throw.
    pub save_dc: u8,
    /// Damage on a failed save.
    pub damage: u16,
    /// Whether a successful save halves damage. Otherwise it avoids damage.
    pub half_on_save: bool,
    /// Interaction that disables this hazard.
    pub disabled_by: ContentId,
    /// Whether this hazard is a trap for features that protect against traps.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_trap: bool,
    /// Optional magical condition imposed on a failed save.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magical_condition: Option<MagicalHazardCondition>,
}

/// A non-spell magical effect produced by a battlefield hazard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MagicalHazardCondition {
    /// Ruleset condition imposed when the hazard save fails.
    pub condition: ContentId,
    /// Duration in combat rounds.
    pub rounds: u16,
}

impl HazardDefinition {
    /// Whether the hazard affects a position in the given round.
    #[must_use]
    pub fn affects(&self, position: i32, round: u32) -> bool {
        (self.start..=self.end).contains(&position)
            && round > 0
            && round <= u32::from(self.duration_rounds)
    }
}

/// An object a combatant can use while within range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InteractableDefinition {
    /// Stable encounter-local identifier.
    pub id: ContentId,
    /// Name shown in the combat menu.
    pub title: String,
    /// Coordinate on the battlefield axis.
    pub position: i32,
    /// Maximum distance from the player.
    pub range_feet: u16,
}

/// A supported way to complete a combat objective.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatObjectiveKind {
    /// Disable the named interactable.
    DisableInteractable(ContentId),
    /// Retrieve a stackable item from an interactable.
    RetrieveItem {
        /// Interaction that retrieves the item.
        interactable: ContentId,
        /// Inventory definition awarded once on retrieval.
        item: ContentId,
    },
    /// Complete these interactions in their authored order.
    CompleteRitual {
        /// Distinct interactions, in the order they must be used.
        steps: Vec<ContentId>,
    },
    /// Keep an interaction intact for the specified number of full rounds.
    ProtectInteractable {
        /// Interaction the opponent may disable.
        interactable: ContentId,
        /// Number of full rounds to protect it.
        rounds: u16,
    },
    /// Reach an inclusive interval on the battlefield axis.
    Reach {
        /// Inclusive starting coordinate.
        start: i32,
        /// Inclusive ending coordinate.
        end: i32,
    },
    /// Reach a named tactical zone.
    ReachZone(ContentId),
    /// Escape through a named zone after the other required objectives are complete.
    EscapeZone(ContentId),
    /// Remain in the encounter for this many completed rounds.
    SurviveRounds(u16),
    /// Obtain and accept the opponent's surrender.
    ForceSurrender,
}

/// An encounter objective evaluated after movement or interaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatObjectiveDefinition {
    /// Stable encounter-local identifier.
    pub id: ContentId,
    /// Name shown in combat.
    pub title: String,
    /// Completion rule.
    pub kind: CombatObjectiveKind,
    /// Required for an objective-based victory.
    pub required: bool,
}

/// Optional tactical content for a duel battlefield.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TacticalDefinition {
    /// Optional temporary helpers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub summons: Vec<crate::SummonDefinition>,
    /// Optional maximum number of helpers active at the same time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_active_summons: Option<u16>,
    /// Optional opposing objective with a round limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threat: Option<crate::TimedThreat>,
    /// Optional named areas along the movement axis.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<crate::TacticalZone>,
    /// Named areas exposed to direct sunlight.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub sunlit_zones: BTreeSet<ContentId>,
    /// Explicit sight and cover links between named areas.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub visibility: Vec<crate::ZoneVisibility>,
    /// Counters available to prepare in this encounter.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub counters: Vec<CounterDefinition>,
    /// Optional ordered phases for the opponent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boss: Option<BossDefinition>,
    /// Optional morale and surrender rules for the opponent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub morale: Option<MoraleDefinition>,
    /// Optional policy for selecting the opponent's legal actions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai: Option<AiProfile>,
    /// Optional public goals that replace the profile's default action weights.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ai_goals: Vec<crate::AiGoalDefinition>,
    /// Optional scene entered when the opponent escapes. Defaults to the victory route.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent_escape_target: Option<ContentId>,
    /// Hazards in stable initiative order.
    pub hazards: Vec<HazardDefinition>,
    /// Available battlefield interactions.
    pub interactables: Vec<InteractableDefinition>,
    /// Objectives that can be completed during the encounter.
    pub objectives: Vec<CombatObjectiveDefinition>,
}

impl TacticalDefinition {
    fn valid_objectives<'a>(
        &'a self,
        ids: &mut BTreeSet<&'a ContentId>,
        interactions: &BTreeSet<&'a ContentId>,
    ) -> bool {
        let mut retrievals = BTreeSet::new();
        let mut ritual_steps = BTreeSet::new();
        let mut protected = BTreeSet::new();
        let valid_coordinate = |value: i32| (-65_535..=65_535).contains(&value);
        self.objectives.iter().all(|objective| {
            ids.insert(&objective.id)
                && !objective.title.trim().is_empty()
                && match &objective.kind {
                    CombatObjectiveKind::DisableInteractable(id) => interactions.contains(id),
                    CombatObjectiveKind::RetrieveItem { interactable, .. } => {
                        interactions.contains(interactable) && retrievals.insert(interactable)
                    }
                    CombatObjectiveKind::CompleteRitual { steps } => {
                        (2..=32).contains(&steps.len())
                            && steps.iter().all(|step| {
                                interactions.contains(step) && ritual_steps.insert(step)
                            })
                            && !self.objectives.iter().any(|other| {
                                matches!(
                                    &other.kind,
                                    CombatObjectiveKind::ProtectInteractable { interactable, .. }
                                        if steps.contains(interactable)
                                )
                            })
                    }
                    CombatObjectiveKind::ProtectInteractable {
                        interactable,
                        rounds,
                    } => {
                        interactions.contains(interactable)
                            && (1..=1000).contains(rounds)
                            && protected.insert(interactable)
                            && !self
                                .hazards
                                .iter()
                                .any(|hazard| hazard.disabled_by == *interactable)
                            && !self
                                .summons
                                .iter()
                                .any(|summon| summon.interactions.contains(interactable))
                            && !self.objectives.iter().any(|other| {
                                matches!(
                                    &other.kind,
                                    CombatObjectiveKind::DisableInteractable(id)
                                        | CombatObjectiveKind::RetrieveItem { interactable: id, .. }
                                        if id == interactable
                                )
                            })
                    }
                    CombatObjectiveKind::Reach { start, end } => {
                        start <= end && valid_coordinate(*start) && valid_coordinate(*end)
                    }
                    CombatObjectiveKind::ReachZone(id) | CombatObjectiveKind::EscapeZone(id) => {
                        self.zones.iter().any(|zone| zone.id == *id)
                    }
                    CombatObjectiveKind::SurviveRounds(rounds) => (1..=1000).contains(rounds),
                    CombatObjectiveKind::ForceSurrender => self.morale.is_some(),
                }
        })
    }

    /// Checks identifiers, ranges, timing, and objective references.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let mut ids = BTreeSet::new();
        let valid_coordinate = |value: i32| (-65_535..=65_535).contains(&value);
        let interactions: BTreeSet<_> = self.interactables.iter().map(|item| &item.id).collect();
        super::zones::valid_zones(&self.zones, &self.visibility)
            && self
                .sunlit_zones
                .iter()
                .all(|id| self.zones.iter().any(|zone| zone.id == *id))
            && self.threat.as_ref().is_none_or(|threat| {
                !threat.title.trim().is_empty()
                    && (1..=1000).contains(&threat.rounds)
                    && self
                        .objectives
                        .iter()
                        .any(|objective| objective.id == threat.stopped_by)
            })
            && self.morale.as_ref().is_none_or(MoraleDefinition::is_valid)
            && self.morale.as_ref().is_none_or(|morale| {
                morale
                    .loss_on_objectives
                    .keys()
                    .all(|id| self.objectives.iter().any(|objective| objective.id == *id))
            })
            && u16::try_from(self.counters.len()).is_ok()
            && self.counters.iter().all(|counter| ids.insert(&counter.id))
            && self
                .boss
                .as_ref()
                .is_none_or(|boss| boss.is_valid(&self.objectives))
            && (self.ai.is_some()
                || self.boss.as_ref().is_none_or(|boss| {
                    boss.phases
                        .iter()
                        .all(|phase| phase.actions.is_none() && phase.action_changes.is_none())
                }))
            && self.ai.is_none_or(AiProfile::is_valid)
            && (self.ai_goals.is_empty() || self.ai.is_some())
            && self.ai_goals.len() <= 32
            && self.ai_goals.iter().all(|goal| {
                goal.is_valid()
                    && ids.insert(&goal.id)
                    && goal.target.as_ref().is_none_or(|target| {
                        if goal.kind == crate::AiGoalKind::DisableTarget {
                            self.objectives.iter().any(|objective| {
                                matches!(
                                    &objective.kind,
                                    CombatObjectiveKind::ProtectInteractable { interactable, .. }
                                        if interactable == target
                                )
                            })
                        } else {
                            self.zones.iter().any(|zone| zone.id == *target)
                        }
                    })
            })
            && u16::try_from(self.interactables.len()).is_ok()
            && self.interactables.iter().all(|item| {
                ids.insert(&item.id)
                    && !item.title.trim().is_empty()
                    && valid_coordinate(item.position)
            })
            && u16::try_from(self.summons.len()).is_ok()
            && self
                .max_active_summons
                .is_none_or(|limit| limit > 0 && usize::from(limit) <= self.summons.len())
            && self.summons.iter().all(|summon| {
                ids.insert(&summon.id)
                    && !summon.title.trim().is_empty()
                    && (1..=1000).contains(&summon.rounds)
                    && (1..=120).contains(&summon.range_feet)
                    && !summon.interactions.is_empty()
                    && summon
                        .interactions
                        .iter()
                        .all(|id| interactions.contains(id))
            })
            && self.hazards.iter().all(|hazard| {
                ids.insert(&hazard.id)
                    && !hazard.warning.trim().is_empty()
                    && hazard.start <= hazard.end
                    && valid_coordinate(hazard.start)
                    && valid_coordinate(hazard.end)
                    && hazard.duration_rounds > 0
                    && (1..=30).contains(&hazard.save_dc)
                    && (hazard.damage > 0 || hazard.magical_condition.is_some())
                    && hazard
                        .magical_condition
                        .as_ref()
                        .is_none_or(|effect| effect.rounds > 0)
                    && interactions.contains(&hazard.disabled_by)
            })
            && self.valid_objectives(&mut ids, &interactions)
    }
}

impl CombatState {
    /// Returns the inventory item awarded when this interaction is used.
    #[must_use]
    pub fn retrieval_item(&self, interactable: &ContentId) -> Option<&ContentId> {
        self.setup
            .battlefield
            .as_ref()?
            .tactics
            .as_ref()?
            .objectives
            .iter()
            .find_map(|objective| match &objective.kind {
                CombatObjectiveKind::RetrieveItem {
                    interactable: id,
                    item,
                } if id == interactable => Some(item),
                _ => None,
            })
    }

    /// Whether an interaction's preceding ritual steps have been completed.
    pub(crate) fn ritual_step_ready(&self, interaction: &ContentId) -> bool {
        let Some(field) = self.battlefield.as_ref() else {
            return false;
        };
        let Some(tactics) = self
            .setup
            .battlefield
            .as_ref()
            .and_then(|map| map.tactics.as_ref())
        else {
            return false;
        };
        tactics
            .objectives
            .iter()
            .all(|objective| match &objective.kind {
                CombatObjectiveKind::CompleteRitual { steps } => steps
                    .iter()
                    .position(|step| step == interaction)
                    .is_none_or(|index| {
                        steps[..index]
                            .iter()
                            .all(|step| field.disabled_interactables.contains(step))
                    }),
                _ => true,
            })
    }

    /// Returns unused interactions currently within the player's reach.
    #[must_use]
    pub fn available_interactables(&self) -> Vec<(u16, &InteractableDefinition)> {
        let Some(field) = self.battlefield.as_ref() else {
            return Vec::new();
        };
        let Some(position) = field.positions.get(&BattlefieldActor::Player) else {
            return Vec::new();
        };
        self.interactables_at(*position)
    }

    /// Returns available interactions within reach of a battlefield coordinate.
    pub(crate) fn interactables_at(&self, position: i32) -> Vec<(u16, &InteractableDefinition)> {
        let Some(field) = self.battlefield.as_ref() else {
            return Vec::new();
        };
        let Some(tactics) = self
            .setup
            .battlefield
            .as_ref()
            .and_then(|field| field.tactics.as_ref())
        else {
            return Vec::new();
        };
        tactics
            .interactables
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                if field.disabled_interactables.contains(&item.id)
                    || !self.ritual_step_ready(&item.id)
                    || tactics.objectives.iter().any(|objective| {
                        matches!(
                            &objective.kind,
                            CombatObjectiveKind::ProtectInteractable { interactable, .. }
                                if *interactable == item.id
                        )
                    })
                    || position.abs_diff(item.position) > u32::from(item.range_feet)
                {
                    return None;
                }
                Some((u16::try_from(index).ok()?, item))
            })
            .collect()
    }

    pub(crate) fn satisfied_objectives(&self) -> Vec<ContentId> {
        let Some(field) = self.battlefield.as_ref() else {
            return Vec::new();
        };
        let Some(tactics) = self
            .setup
            .battlefield
            .as_ref()
            .and_then(|field| field.tactics.as_ref())
        else {
            return Vec::new();
        };
        tactics
            .objectives
            .iter()
            .filter(|objective| {
                !field.completed_objectives.contains(&objective.id)
                    && match &objective.kind {
                        CombatObjectiveKind::DisableInteractable(id)
                        | CombatObjectiveKind::RetrieveItem {
                            interactable: id, ..
                        } => field.disabled_interactables.contains(id),
                        CombatObjectiveKind::CompleteRitual { steps } => steps
                            .iter()
                            .all(|step| field.disabled_interactables.contains(step)),
                        CombatObjectiveKind::Reach { start, end } => field
                            .positions
                            .get(&BattlefieldActor::Player)
                            .is_some_and(|position| (start..=end).contains(&position)),
                        CombatObjectiveKind::ReachZone(id) => self
                            .zone_for(&BattlefieldActor::Player)
                            .is_some_and(|zone| zone.id == *id),
                        CombatObjectiveKind::EscapeZone(id) => {
                            self.zone_for(&BattlefieldActor::Player)
                                .is_some_and(|zone| zone.id == *id)
                                && tactics
                                    .objectives
                                    .iter()
                                    .filter(|other| {
                                        other.required
                                            && !matches!(
                                                other.kind,
                                                CombatObjectiveKind::EscapeZone(_)
                                            )
                                    })
                                    .all(|other| field.completed_objectives.contains(&other.id))
                        }
                        CombatObjectiveKind::SurviveRounds(rounds) => {
                            self.round.saturating_sub(1) >= u32::from(*rounds)
                        }
                        CombatObjectiveKind::ProtectInteractable {
                            interactable,
                            rounds,
                        } => {
                            !field.opponent_disabled_targets.contains(interactable)
                                && self.round.saturating_sub(1) >= u32::from(*rounds)
                        }
                        CombatObjectiveKind::ForceSurrender => field
                            .morale
                            .as_ref()
                            .is_some_and(|morale| morale.surrender == SurrenderStatus::Accepted),
                    }
            })
            .map(|objective| objective.id.clone())
            .collect()
    }

    pub(crate) fn objectives_complete(&self) -> bool {
        let Some(field) = self.battlefield.as_ref() else {
            return false;
        };
        let Some(tactics) = self
            .setup
            .battlefield
            .as_ref()
            .and_then(|field| field.tactics.as_ref())
        else {
            return false;
        };
        tactics
            .objectives
            .iter()
            .any(|objective| objective.required)
            && tactics
                .objectives
                .iter()
                .filter(|objective| objective.required)
                .all(|objective| field.completed_objectives.contains(&objective.id))
    }

    pub(crate) fn objective_outcome(&self) -> Option<crate::CombatOutcome> {
        let field = self.battlefield.as_ref()?;
        let tactics = self.setup.battlefield.as_ref()?.tactics.as_ref()?;
        if tactics.objectives.iter().any(|objective| {
            matches!(objective.kind, CombatObjectiveKind::EscapeZone(_))
                && field.completed_objectives.contains(&objective.id)
        }) {
            Some(crate::CombatOutcome::Escaped)
        } else {
            self.objectives_complete()
                .then_some(crate::CombatOutcome::Victory)
        }
    }
}
