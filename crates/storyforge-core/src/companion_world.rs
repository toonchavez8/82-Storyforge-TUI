//! Companion goals, scheduled downtime, and return summaries.

use std::collections::{BTreeMap, BTreeSet};

use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::{
    CompanionControl, CompanionStatus, ContentId, GameState, RelationshipRules, SceneCondition,
    scene_condition_matches_with_relationships,
    simulation::{LivingWorldDefinition, Weekday},
};

/// The lifecycle of a companion's long-running goal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoalStatus {
    /// The goal can receive progress.
    Active,
    /// A player scene must resolve before progress continues.
    WaitingForScene,
    /// All stages were completed.
    Completed,
    /// A deadline or authored outcome ended the goal.
    Failed,
    /// The companion or player abandoned the goal.
    Abandoned,
}

/// A bounded effect of an authored goal or activity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompanionWorldEffect {
    /// Set an authored story flag.
    Flag {
        /// Story flag key.
        key: String,
        /// Value to store.
        value: i32,
    },
    /// Adjust the acting companion's stress.
    Stress(i16),
    /// Adjust the acting companion's loyalty.
    Loyalty(i8),
    /// Credit the player with a bounded amount of currency.
    Money(i64),
    /// Share an authored report when the companion returns.
    Rumor {
        /// Report identifier.
        rumor: ContentId,
        /// Version learned during the activity.
        variant: ContentId,
    },
}

/// The result of a choice at a goal's required scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoalChoiceOutcome {
    /// Advance to the next stage.
    Advance,
    /// Fail the goal.
    Fail,
    /// Abandon the goal.
    Abandon,
    /// Leave the request pending.
    Postpone,
}

/// An authored response to a companion's request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoalChoice {
    /// Stable choice identifier.
    pub id: ContentId,
    /// Text shown to the player.
    pub label: String,
    /// Result of selecting this choice.
    pub outcome: GoalChoiceOutcome,
}

/// One stage of a companion goal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoalStage {
    /// Stable stage identifier.
    pub id: ContentId,
    /// Player-facing description.
    pub text: String,
    /// Progress needed to reach the next stage.
    pub required: u16,
    /// Activity tags that can advance the stage.
    pub tags: BTreeSet<ContentId>,
    /// Scene required once progress reaches the threshold.
    #[serde(default)]
    pub help_scene: Option<ContentId>,
    /// Choices available in the help scene.
    #[serde(default)]
    pub choices: Vec<GoalChoice>,
    /// Exclusive zero-based game-day deadline.
    #[serde(default)]
    pub deadline_day: Option<u64>,
    /// Effects applied once when the stage advances.
    #[serde(default)]
    pub success: Vec<CompanionWorldEffect>,
    /// Effects applied once when the stage fails.
    #[serde(default)]
    pub failure: Vec<CompanionWorldEffect>,
}

/// An authored companion goal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionGoal {
    /// Stable goal identifier.
    pub id: ContentId,
    /// Owning companion.
    pub actor: ContentId,
    /// Player-facing title.
    pub title: String,
    /// Conditions required to start.
    #[serde(default)]
    pub conditions: Vec<SceneCondition>,
    /// Stages in order.
    pub stages: Vec<GoalStage>,
    /// Effects applied when the final stage completes.
    #[serde(default)]
    pub completion: Vec<CompanionWorldEffect>,
    /// Effects applied when the goal fails.
    #[serde(default)]
    pub failure: Vec<CompanionWorldEffect>,
}

/// A kind of downtime activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DowntimeKind {
    /// Recover from stress.
    Rest,
    /// Study a subject.
    Study,
    /// Practice a skill.
    Train,
    /// Work for a reward.
    Work,
    /// Gather resources.
    Gather,
    /// Investigate a lead.
    Investigate,
    /// Meet another person.
    Socialize,
    /// Advance an active personal goal.
    PursueGoal,
    /// Care for a familiar.
    CareForFamiliar,
}

/// An optional deterministic check for an activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DowntimeCheck {
    /// Authored modifier to the d20.
    pub modifier: i16,
    /// Minimum successful total.
    pub difficulty: u8,
}

/// An authored activity available to eligible reserve companions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DowntimeActivity {
    /// Stable activity identifier.
    pub id: ContentId,
    /// Player-facing title.
    pub title: String,
    /// Activity category.
    pub kind: DowntimeKind,
    /// Eligible companions. An empty set permits any recruited companion.
    #[serde(default)]
    pub actors: BTreeSet<ContentId>,
    /// Location where the activity occurs.
    pub location: ContentId,
    /// Duration in world minutes.
    pub minutes: u32,
    /// Maximum assignments in one calendar week.
    pub weekly_limit: u8,
    /// Conditions required at assignment and completion.
    #[serde(default)]
    pub conditions: Vec<SceneCondition>,
    /// Tags used to advance the selected goal.
    #[serde(default)]
    pub tags: BTreeSet<ContentId>,
    /// Optional check resolved once at completion.
    #[serde(default)]
    pub check: Option<DowntimeCheck>,
    /// Effects applied on success.
    #[serde(default)]
    pub success: Vec<CompanionWorldEffect>,
    /// Effects applied on failure.
    #[serde(default)]
    pub failure: Vec<CompanionWorldEffect>,
    /// Stress applied if the player recalls the companion early.
    #[serde(default)]
    pub interruption_stress: i16,
    /// Whether autonomous companions may choose this activity.
    #[serde(default)]
    pub autonomous: bool,
    /// Risky activities require an explicit permission condition.
    #[serde(default)]
    pub risky: bool,
}

/// Travel time between two locations for companion returns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionTravelLink {
    /// First endpoint.
    pub from: ContentId,
    /// Second endpoint.
    pub to: ContentId,
    /// Travel time in either direction.
    pub minutes: u32,
}

/// The result of carrying an unfinished goal into another arc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoalArcOutcome {
    /// Keep the goal and its progress.
    Preserve,
    /// Fail the goal at the transition.
    Fail,
    /// Abandon the goal at the transition.
    Abandon,
}

/// An authored outcome for an unfinished goal at an arc transition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoalArcRule {
    /// Goal affected.
    pub goal: ContentId,
    /// Previous arc.
    pub from: ContentId,
    /// New arc.
    pub to: ContentId,
    /// How the goal continues.
    pub outcome: GoalArcOutcome,
    /// Optional replacement for a pending help scene in the new arc.
    #[serde(default)]
    pub replacement_scene: Option<ContentId>,
    /// Optional effects at the transition.
    #[serde(default)]
    pub effects: Vec<CompanionWorldEffect>,
}

/// Optional companion-world content.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionWorldCatalog {
    /// Long-running goals.
    #[serde(default)]
    pub goals: Vec<CompanionGoal>,
    /// Available downtime activities.
    #[serde(default)]
    pub activities: Vec<DowntimeActivity>,
    /// Travel links for returns and recalls.
    #[serde(default)]
    pub travel: Vec<CompanionTravelLink>,
    /// Outcomes for goals crossing arcs.
    #[serde(default)]
    pub arc_rules: Vec<GoalArcRule>,
}

/// Persistent progress for one goal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoalProgress {
    /// Current status.
    pub status: GoalStatus,
    /// Current stage index.
    pub stage: usize,
    /// Progress in this stage.
    pub progress: u16,
    /// Assignment IDs already credited to this goal.
    pub sources: BTreeSet<u64>,
    /// Arc in which this goal last continued.
    pub arc: Option<ContentId>,
    /// Replacement scene selected when crossing an arc.
    #[serde(default)]
    pub help_scene_override: Option<ContentId>,
}

/// The lifecycle of an assignment and its return journey.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssignmentStatus {
    /// The companion is performing the activity.
    Active,
    /// The companion is traveling back.
    Returning,
    /// The companion returned after completing the activity.
    Completed,
    /// The companion returned after a recall or interruption.
    Interrupted,
}

/// A timed companion activity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DowntimeAssignment {
    /// Monotonic source identifier.
    pub id: u64,
    /// Assigned companion.
    pub actor: ContentId,
    /// Selected activity.
    pub activity: ContentId,
    /// Location occupied during the activity.
    pub location: ContentId,
    /// Optional goal advanced by this activity.
    pub goal: Option<ContentId>,
    /// Inclusive absolute start minute.
    pub starts: u64,
    /// Exclusive absolute end minute.
    pub ends: u64,
    /// Return destination captured at assignment or recall.
    pub return_location: ContentId,
    /// Arc in which the assignment began.
    #[serde(default)]
    pub arc: Option<ContentId>,
    /// Arrival time while returning.
    pub return_at: Option<u64>,
    /// Whether the activity was interrupted.
    pub interrupted: bool,
    /// Current status.
    pub status: AssignmentStatus,
    /// Effects delivered when the companion reaches the return destination.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_effects: Vec<CompanionWorldEffect>,
}

/// A result retained for the player after a companion returns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DowntimeSummary {
    /// Assignment identifier.
    pub assignment: u64,
    /// Companion who returned.
    pub actor: ContentId,
    /// Activity performed.
    pub activity: ContentId,
    /// Whether the activity succeeded.
    pub success: bool,
    /// Optional d20 result.
    pub roll: Option<u8>,
    /// Whether the player has read the summary.
    pub acknowledged: bool,
}

/// Persistent companion goals and downtime history.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionWorldState {
    /// Goal progress keyed by goal ID.
    pub goals: BTreeMap<ContentId, GoalProgress>,
    /// All assignments, including completed ones used for weekly limits.
    pub assignments: BTreeMap<u64, DowntimeAssignment>,
    /// Return summaries keyed by assignment.
    pub summaries: BTreeMap<u64, DowntimeSummary>,
    /// Next assignment identifier.
    pub next_assignment: u64,
}

impl CompanionWorldState {
    /// Returns whether older saves may omit this state.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.goals.is_empty() && self.assignments.is_empty() && self.summaries.is_empty()
    }

    /// Returns whether a companion is away on an activity or return journey.
    #[must_use]
    pub fn is_away(&self, actor: &ContentId) -> bool {
        self.assignments.values().any(|assignment| {
            &assignment.actor == actor
                && matches!(
                    assignment.status,
                    AssignmentStatus::Active | AssignmentStatus::Returning
                )
        })
    }
}

/// A requested or scheduled companion-world transition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompanionWorldCommand {
    /// Start an eligible goal.
    StartGoal {
        /// Goal identifier.
        goal: ContentId,
    },
    /// Assign an activity to a reserve companion.
    Assign {
        /// Companion identifier.
        actor: ContentId,
        /// Activity identifier.
        activity: ContentId,
        /// Optional active goal.
        goal: Option<ContentId>,
    },
    /// Let an autonomous companion select a legal activity.
    ChooseAutonomous {
        /// Companion identifier.
        actor: ContentId,
    },
    /// Recall an active companion.
    Recall {
        /// Assignment identifier.
        assignment: u64,
    },
    /// Interrupt an assignment when its arc changes.
    InterruptForArc {
        /// Assignment identifier.
        assignment: u64,
    },
    /// Open the scene requested by a goal.
    OpenGoal {
        /// Goal identifier.
        goal: ContentId,
    },
    /// Resolve a goal's required scene.
    ResolveGoal {
        /// Goal identifier.
        goal: ContentId,
        /// Authored response.
        choice: ContentId,
    },
    /// Read a return summary.
    Acknowledge {
        /// Assignment identifier.
        assignment: u64,
    },
    /// Resolve an activity at its scheduled end.
    ResolveAssignment {
        /// Assignment identifier.
        assignment: u64,
    },
    /// Finish a return journey at its scheduled arrival.
    Return {
        /// Assignment identifier.
        assignment: u64,
    },
    /// Apply a goal deadline.
    Expire {
        /// Goal identifier.
        goal: ContentId,
    },
    /// Reconcile a goal with the active campaign arc.
    Transition {
        /// Goal identifier.
        goal: ContentId,
    },
}

/// A verified update to a goal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoalUpdate {
    /// Goal identifier.
    pub id: ContentId,
    /// Previous progress, if the goal had started.
    pub previous: Option<GoalProgress>,
    /// New progress.
    pub current: GoalProgress,
}

/// A verified update to an assignment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssignmentUpdate {
    /// Previous assignment, if one existed.
    pub previous: Option<DowntimeAssignment>,
    /// New assignment.
    pub current: DowntimeAssignment,
}

/// A verified update to a return summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryUpdate {
    /// Previous summary, if one existed.
    pub previous: Option<DowntimeSummary>,
    /// New summary.
    pub current: DowntimeSummary,
}

/// Replayable changes caused by one companion-world transition.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionWorldChanges {
    /// Companion receiving any personal effects.
    pub actor: Option<ContentId>,
    /// Optional goal change.
    pub goal: Option<GoalUpdate>,
    /// Optional assignment change.
    pub assignment: Option<AssignmentUpdate>,
    /// Optional summary change.
    pub summary: Option<SummaryUpdate>,
    /// Scene requested for the player.
    pub scene: Option<ContentId>,
    /// Effects applied alongside the change.
    pub effects: Vec<CompanionWorldEffect>,
}

/// A transition and its authored effects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionWorldEvent {
    /// Intent that produced the transition.
    pub command: CompanionWorldCommand,
    /// World minute at which it took effect.
    pub at: u64,
    /// Validated changes.
    pub changes: CompanionWorldChanges,
}

/// Validated companion goals and activities.
#[derive(Debug, Clone, Default)]
pub struct CompanionWorldRules {
    catalog: CompanionWorldCatalog,
    world: LivingWorldDefinition,
}

impl CompanionWorldRules {
    /// Returns the authored catalog.
    #[must_use]
    pub const fn catalog(&self) -> &CompanionWorldCatalog {
        &self.catalog
    }

    /// Validates goals, activities, travel links, and arc rules.
    ///
    /// # Errors
    /// Returns a diagnostic for invalid definitions or unknown companions.
    pub fn new(
        catalog: CompanionWorldCatalog,
        companions: &crate::CompanionRules,
    ) -> Result<Self, String> {
        let valid_effects = |effects: &[CompanionWorldEffect]| {
            effects.iter().all(|effect| match effect {
                CompanionWorldEffect::Flag { key, .. } => !key.trim().is_empty(),
                CompanionWorldEffect::Stress(amount) => {
                    *amount != 0 && (-100..=100).contains(amount)
                }
                CompanionWorldEffect::Loyalty(amount) => {
                    *amount != 0 && (-10..=10).contains(amount)
                }
                CompanionWorldEffect::Money(amount) => (1..=10_000).contains(amount),
                CompanionWorldEffect::Rumor { .. } => true,
            })
        };
        let mut goals = BTreeSet::new();
        let mut stages = BTreeSet::new();
        let mut choices = BTreeSet::new();
        for goal in &catalog.goals {
            if !goals.insert(goal.id.clone())
                || companions.definition(&goal.actor).is_none()
                || goal.title.trim().is_empty()
                || goal.stages.is_empty()
                || !valid_effects(&goal.completion)
                || !valid_effects(&goal.failure)
            {
                return Err(format!("invalid companion goal `{}`", goal.id));
            }
            for stage in &goal.stages {
                if !stages.insert(stage.id.clone())
                    || stage.text.trim().is_empty()
                    || stage.required == 0
                    || stage.tags.is_empty()
                    || stage.help_scene.is_some() == stage.choices.is_empty()
                    || stage.choices.iter().any(|choice| {
                        choice.label.trim().is_empty() || !choices.insert(choice.id.clone())
                    })
                    || !valid_effects(&stage.success)
                    || !valid_effects(&stage.failure)
                {
                    return Err(format!("invalid companion goal stage `{}`", stage.id));
                }
            }
        }
        let mut activities = BTreeSet::new();
        for activity in &catalog.activities {
            if !activities.insert(activity.id.clone())
                || activity.title.trim().is_empty()
                || !(1..=10_080).contains(&activity.minutes)
                || !(1..=52).contains(&activity.weekly_limit)
                || activity
                    .actors
                    .iter()
                    .any(|actor| companions.definition(actor).is_none())
                || activity.check.is_some_and(|check| {
                    !(1..=30).contains(&check.difficulty) || !(-100..=100).contains(&check.modifier)
                })
                || !(-100..=100).contains(&activity.interruption_stress)
                || (activity.risky && activity.conditions.is_empty())
                || (activity.kind == DowntimeKind::PursueGoal && activity.tags.is_empty())
                || !valid_effects(&activity.success)
                || !valid_effects(&activity.failure)
            {
                return Err(format!("invalid downtime activity `{}`", activity.id));
            }
        }
        let mut links = BTreeSet::new();
        for link in &catalog.travel {
            let endpoints = if link.from < link.to {
                (&link.from, &link.to)
            } else {
                (&link.to, &link.from)
            };
            if link.from == link.to || link.minutes == 0 || !links.insert(endpoints) {
                return Err("invalid companion travel link".into());
            }
        }
        let mut arcs = BTreeSet::new();
        for rule in &catalog.arc_rules {
            if !goals.contains(&rule.goal)
                || rule.from == rule.to
                || !valid_effects(&rule.effects)
                || !arcs.insert((&rule.goal, &rule.from, &rule.to))
            {
                return Err(format!("invalid arc rule for goal `{}`", rule.goal));
            }
        }
        Ok(Self {
            catalog,
            world: LivingWorldDefinition::default(),
        })
    }

    pub(crate) fn set_world(&mut self, world: &LivingWorldDefinition) {
        self.world.clone_from(world);
    }

    fn goal(&self, id: &ContentId) -> Option<&CompanionGoal> {
        self.catalog.goals.iter().find(|goal| &goal.id == id)
    }

    fn activity(&self, id: &ContentId) -> Option<&DowntimeActivity> {
        self.catalog
            .activities
            .iter()
            .find(|activity| &activity.id == id)
    }

    fn minute(game: &GameState) -> Result<u64, String> {
        game.world
            .as_ref()
            .map(|world| world.clock.total_minutes)
            .ok_or_else(|| "a world clock is required".into())
    }

    fn arc(game: &GameState) -> Option<ContentId> {
        game.campaign
            .as_ref()
            .map(|campaign| campaign.active_arc.clone())
    }

    fn travel_time(&self, from: &ContentId, to: &ContentId) -> Option<u64> {
        if from == to {
            return Some(0);
        }
        let mut distances = BTreeMap::from([(from.clone(), 0_u64)]);
        let mut visited = BTreeSet::new();
        loop {
            let (node, distance) = distances
                .iter()
                .filter(|(node, _)| !visited.contains(*node))
                .min_by_key(|(node, distance)| (**distance, (*node).clone()))?;
            let node = node.clone();
            let distance = *distance;
            if &node == to {
                return Some(distance);
            }
            visited.insert(node.clone());
            for link in &self.catalog.travel {
                let next = if link.from == node {
                    Some(&link.to)
                } else if link.to == node {
                    Some(&link.from)
                } else {
                    None
                };
                if let Some(next) = next {
                    let candidate = distance.checked_add(u64::from(link.minutes))?;
                    let best = distances.entry(next.clone()).or_insert(candidate);
                    *best = (*best).min(candidate);
                }
            }
        }
    }

    fn schedule_free(
        world: &LivingWorldDefinition,
        game: &GameState,
        actor: &ContentId,
        start: u64,
        end: u64,
    ) -> bool {
        if game.living_world.overrides.get(actor).is_some_and(|entry| {
            let arrived = game.companion_world.assignments.values().any(|assignment| {
                &assignment.actor == actor
                    && assignment.activity == entry.reason
                    && assignment.return_at == Some(entry.begins)
                    && matches!(
                        assignment.status,
                        AssignmentStatus::Completed | AssignmentStatus::Interrupted
                    )
            });
            !arrived && entry.begins < end && start < entry.ends
        }) {
            return false;
        }
        let Some(schedule) = world.schedules.iter().find(|entry| &entry.actor == actor) else {
            return true;
        };
        for day in start / 1440..=(end.saturating_sub(1) / 1440) {
            let Some(base) = day.checked_mul(1440) else {
                return false;
            };
            for slot in &schedule.slots {
                if slot.weekdays.contains(&Weekday::from_day(day))
                    && slot
                        .conditions
                        .iter()
                        .all(|condition| condition.matches(game))
                    && base.saturating_add(u64::from(slot.start_minute)) < end
                    && start < base.saturating_add(u64::from(slot.end_minute))
                {
                    return false;
                }
            }
        }
        true
    }

    fn conditions(
        game: &GameState,
        relationships: &RelationshipRules,
        conditions: &[SceneCondition],
    ) -> bool {
        conditions.iter().all(|condition| {
            scene_condition_matches_with_relationships(game, condition, relationships)
        })
    }

    fn location_at(
        &self,
        game: &GameState,
        actor: &ContentId,
        now: u64,
        fallback: &ContentId,
    ) -> ContentId {
        let override_ = game.living_world.overrides.get(actor);
        self.world
            .schedules
            .iter()
            .find(|schedule| &schedule.actor == actor)
            .map_or_else(
                || {
                    override_
                        .filter(|entry| (entry.begins..entry.ends).contains(&now))
                        .map_or_else(|| fallback.clone(), |entry| entry.location.clone())
                },
                |schedule| crate::simulation::resolve_npc_location(schedule, override_, game),
            )
    }

    fn assignment_change(
        &self,
        game: &GameState,
        relationships: &RelationshipRules,
        actor: &ContentId,
        activity: &ContentId,
        goal: Option<&ContentId>,
        now: u64,
    ) -> Result<CompanionWorldChanges, String> {
        let record = game
            .companions
            .records
            .get(actor)
            .ok_or("the companion has not joined")?;
        let activity = self.activity(activity).ok_or("unknown downtime activity")?;
        let player = game.world.as_ref().ok_or("a world clock is required")?;
        let location = self.location_at(game, actor, now, &player.current_location);
        let ends = now
            .checked_add(u64::from(activity.minutes))
            .ok_or("activity time overflowed")?;
        let travel = self
            .travel_time(&activity.location, &player.current_location)
            .ok_or("no return route is available")?;
        let arrival = ends.checked_add(travel).ok_or("return time overflowed")?;
        let count = game
            .companion_world
            .assignments
            .values()
            .filter(|assignment| {
                assignment.activity == activity.id
                    && &assignment.actor == actor
                    && assignment.starts / 10_080 == now / 10_080
            })
            .count();
        if record.status != CompanionStatus::Reserve
            || game.companion_world.is_away(actor)
            || (!activity.actors.is_empty() && !activity.actors.contains(actor))
            || location != activity.location
            || player.journey.is_some()
            || game
                .combat
                .as_ref()
                .is_some_and(|combat| combat.outcome.is_none())
            || count >= usize::from(activity.weekly_limit)
            || !Self::conditions(game, relationships, &activity.conditions)
            || !Self::schedule_free(&self.world, game, actor, now, arrival)
        {
            return Err("the companion or activity is unavailable in this window".into());
        }
        if activity.kind == DowntimeKind::PursueGoal && goal.is_none() {
            return Err("this activity requires an active goal".into());
        }
        if let Some(goal) = goal {
            let definition = self
                .goal(goal)
                .filter(|definition| definition.actor == *actor)
                .ok_or("the goal belongs to another companion")?;
            let progress = game
                .companion_world
                .goals
                .get(goal)
                .ok_or("the goal has not started")?;
            let stage = definition
                .stages
                .get(progress.stage)
                .ok_or("invalid goal stage")?;
            if progress.status != GoalStatus::Active || activity.tags.is_disjoint(&stage.tags) {
                return Err("the activity cannot advance this goal".into());
            }
        }
        let id = game.companion_world.next_assignment;
        id.checked_add(1)
            .ok_or("assignment identifiers are exhausted")?;
        let assignment = DowntimeAssignment {
            id,
            actor: actor.clone(),
            activity: activity.id.clone(),
            goal: goal.cloned(),
            location: activity.location.clone(),
            starts: now,
            ends,
            return_location: player.current_location.clone(),
            arc: Self::arc(game),
            return_at: Some(arrival),
            interrupted: false,
            status: AssignmentStatus::Active,
            pending_effects: Vec::new(),
        };
        Ok(CompanionWorldChanges {
            actor: Some(actor.clone()),
            assignment: Some(AssignmentUpdate {
                previous: None,
                current: assignment,
            }),
            ..Default::default()
        })
    }

    fn ranked(
        &self,
        game: &GameState,
        relationships: &RelationshipRules,
        actor: &ContentId,
        now: u64,
        autonomous: bool,
    ) -> Vec<(i32, ContentId, Option<ContentId>)> {
        let stress = game
            .companions
            .records
            .get(actor)
            .map_or(0, |record| record.stress);
        let mut options = Vec::new();
        for activity in &self.catalog.activities {
            if autonomous && !activity.autonomous {
                continue;
            }
            let mut goals: Vec<_> = game
                .companion_world
                .goals
                .iter()
                .filter_map(|(id, progress)| {
                    let definition = self.goal(id)?;
                    let stage = definition.stages.get(progress.stage)?;
                    (definition.actor == *actor
                        && progress.status == GoalStatus::Active
                        && !activity.tags.is_disjoint(&stage.tags))
                    .then(|| Some(id.clone()))
                })
                .collect();
            if activity.kind != DowntimeKind::PursueGoal {
                goals.push(None);
            }
            for goal in goals {
                if self
                    .assignment_change(game, relationships, actor, &activity.id, goal.as_ref(), now)
                    .is_ok()
                {
                    let score = i32::from(goal.is_some()) * 50
                        + if activity.kind == DowntimeKind::Rest {
                            i32::from(stress)
                        } else {
                            0
                        };
                    options.push((score, activity.id.clone(), goal));
                }
            }
        }
        options.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        options
    }

    /// Lists up to three legal suggestions in deterministic priority order.
    #[must_use]
    pub fn suggestions(
        &self,
        game: &GameState,
        relationships: &RelationshipRules,
        actor: &ContentId,
    ) -> Vec<(ContentId, Option<ContentId>)> {
        let Ok(now) = Self::minute(game) else {
            return Vec::new();
        };
        self.ranked(game, relationships, actor, now, false)
            .into_iter()
            .take(3)
            .map(|(_, activity, goal)| (activity, goal))
            .collect()
    }

    fn advance_goal(
        &self,
        id: &ContentId,
        previous: &GoalProgress,
        mut current: GoalProgress,
    ) -> Result<(GoalUpdate, Vec<CompanionWorldEffect>), String> {
        let goal = self.goal(id).ok_or("unknown goal")?;
        let stage = goal.stages.get(current.stage).ok_or("invalid goal stage")?;
        let mut effects = stage.success.clone();
        current.stage += 1;
        current.progress = 0;
        current.help_scene_override = None;
        current.status = if current.stage == goal.stages.len() {
            effects.extend(goal.completion.clone());
            GoalStatus::Completed
        } else {
            GoalStatus::Active
        };
        Ok((
            GoalUpdate {
                id: id.clone(),
                previous: Some(previous.clone()),
                current,
            },
            effects,
        ))
    }

    fn goal_progress(
        &self,
        game: &GameState,
        assignment: &DowntimeAssignment,
        activity: &DowntimeActivity,
    ) -> Result<(Option<GoalUpdate>, Vec<CompanionWorldEffect>), String> {
        let Some(id) = &assignment.goal else {
            return Ok((None, Vec::new()));
        };
        let Some(previous) = game.companion_world.goals.get(id) else {
            return Ok((None, Vec::new()));
        };
        let goal = self.goal(id).ok_or("unknown goal")?;
        if previous.status != GoalStatus::Active {
            return Ok((None, Vec::new()));
        }
        let stage = goal
            .stages
            .get(previous.stage)
            .ok_or("invalid goal stage")?;
        if previous.status != GoalStatus::Active
            || previous.sources.contains(&assignment.id)
            || activity.tags.is_disjoint(&stage.tags)
        {
            return Ok((None, Vec::new()));
        }
        let mut current = previous.clone();
        current.sources.insert(assignment.id);
        current.progress = current.progress.saturating_add(1).min(stage.required);
        if current.progress == stage.required {
            if stage.help_scene.is_some() {
                current.status = GoalStatus::WaitingForScene;
            } else {
                let (update, effects) = self.advance_goal(id, previous, current)?;
                return Ok((Some(update), effects));
            }
        }
        Ok((
            Some(GoalUpdate {
                id: id.clone(),
                previous: Some(previous.clone()),
                current,
            }),
            Vec::new(),
        ))
    }

    fn goal_scene(
        &self,
        game: &GameState,
        id: &ContentId,
        choice: Option<&ContentId>,
    ) -> Result<CompanionWorldChanges, String> {
        let goal = self.goal(id).ok_or("unknown goal")?;
        let previous = game
            .companion_world
            .goals
            .get(id)
            .ok_or("the goal has not started")?;
        let stage = goal
            .stages
            .get(previous.stage)
            .ok_or("invalid goal stage")?;
        let scene = previous
            .help_scene_override
            .as_ref()
            .or(stage.help_scene.as_ref())
            .ok_or("this stage has no help scene")?;
        if previous.status != GoalStatus::WaitingForScene {
            return Err("the goal is not waiting for help".into());
        }
        let mut changes = CompanionWorldChanges {
            actor: Some(goal.actor.clone()),
            ..Default::default()
        };
        let Some(choice) = choice else {
            changes.scene = Some(scene.clone());
            return Ok(changes);
        };
        if &game.active_scene != scene {
            return Err("the requested scene is not open".into());
        }
        let choice = stage
            .choices
            .iter()
            .find(|entry| &entry.id == choice)
            .ok_or("unknown goal response")?;
        let mut current = previous.clone();
        match choice.outcome {
            GoalChoiceOutcome::Advance => {
                let (update, effects) = self.advance_goal(id, previous, current)?;
                changes.goal = Some(update);
                changes.effects = effects;
            }
            GoalChoiceOutcome::Fail | GoalChoiceOutcome::Abandon => {
                current.status = if choice.outcome == GoalChoiceOutcome::Fail {
                    GoalStatus::Failed
                } else {
                    GoalStatus::Abandoned
                };
                changes.goal = Some(GoalUpdate {
                    id: id.clone(),
                    previous: Some(previous.clone()),
                    current,
                });
                changes.effects.clone_from(&stage.failure);
                changes.effects.extend(goal.failure.clone());
            }
            GoalChoiceOutcome::Postpone => {}
        }
        Ok(changes)
    }

    fn assignment_finish(
        &self,
        game: &GameState,
        relationships: &RelationshipRules,
        assignment: &DowntimeAssignment,
        now: u64,
    ) -> Result<CompanionWorldChanges, String> {
        if assignment.status != AssignmentStatus::Active || now != assignment.ends {
            return Err("the activity has not reached its end".into());
        }
        let activity = self
            .activity(&assignment.activity)
            .ok_or("unknown activity")?;
        let available = game
            .companions
            .records
            .get(&assignment.actor)
            .is_some_and(|record| record.status == CompanionStatus::Reserve)
            && Self::conditions(game, relationships, &activity.conditions);
        let roll = activity.check.map(|_| {
            let mut rng =
                ChaCha8Rng::seed_from_u64(game.rng_seed ^ assignment.id ^ 0x636f_6d70_616e_696f);
            u8::try_from(rng.next_u32() % 20 + 1).unwrap_or(1)
        });
        let success = available
            && activity.check.zip(roll).is_none_or(|(check, roll)| {
                i16::from(roll) + check.modifier >= i16::from(check.difficulty)
            });
        let mut current = assignment.clone();
        current.status = AssignmentStatus::Returning;
        current.interrupted = !available;
        let (goal, mut effects) = if success {
            self.goal_progress(game, assignment, activity)?
        } else {
            (None, Vec::new())
        };
        effects.extend(if success {
            activity.success.clone()
        } else {
            activity.failure.clone()
        });
        current.pending_effects = effects;
        let summary = DowntimeSummary {
            assignment: assignment.id,
            actor: assignment.actor.clone(),
            activity: activity.id.clone(),
            success,
            roll,
            acknowledged: false,
        };
        Ok(CompanionWorldChanges {
            actor: Some(assignment.actor.clone()),
            goal,
            assignment: Some(AssignmentUpdate {
                previous: Some(assignment.clone()),
                current,
            }),
            summary: Some(SummaryUpdate {
                previous: None,
                current: summary,
            }),
            ..Default::default()
        })
    }
}

impl CompanionWorldRules {
    fn recall(
        &self,
        game: &GameState,
        assignment: &DowntimeAssignment,
        now: u64,
        for_arc: bool,
    ) -> Result<CompanionWorldChanges, String> {
        if assignment.status != AssignmentStatus::Active || now >= assignment.ends {
            return Err("the activity cannot be recalled".into());
        }
        let player = game.world.as_ref().ok_or("a world clock is required")?;
        if player.journey.is_some() {
            return Err("recall is unavailable during travel".into());
        }
        let destination = if for_arc {
            &assignment.return_location
        } else {
            &player.current_location
        };
        let activity = self
            .activity(&assignment.activity)
            .ok_or("unknown activity")?;
        let travel = self
            .travel_time(&activity.location, destination)
            .ok_or("no return route is available")?;
        let mut current = assignment.clone();
        current.status = AssignmentStatus::Returning;
        current.interrupted = true;
        current.return_location = destination.clone();
        current.return_at = Some(now.checked_add(travel).ok_or("return time overflowed")?);
        Ok(CompanionWorldChanges {
            actor: Some(assignment.actor.clone()),
            assignment: Some(AssignmentUpdate {
                previous: Some(assignment.clone()),
                current,
            }),
            summary: Some(SummaryUpdate {
                previous: None,
                current: DowntimeSummary {
                    assignment: assignment.id,
                    actor: assignment.actor.clone(),
                    activity: assignment.activity.clone(),
                    success: false,
                    roll: None,
                    acknowledged: false,
                },
            }),
            effects: if activity.interruption_stress == 0 {
                Vec::new()
            } else {
                vec![CompanionWorldEffect::Stress(activity.interruption_stress)]
            },
            ..Default::default()
        })
    }

    fn deadline(&self, id: &ContentId, progress: &GoalProgress) -> Option<u64> {
        if !matches!(
            progress.status,
            GoalStatus::Active | GoalStatus::WaitingForScene
        ) {
            return None;
        }
        self.goal(id)?
            .stages
            .get(progress.stage)?
            .deadline_day?
            .checked_mul(1440)
    }

    fn event_time(&self, game: &GameState, command: &CompanionWorldCommand) -> Result<u64, String> {
        let now = Self::minute(game)?;
        let due = match command {
            CompanionWorldCommand::ResolveAssignment { assignment } => game
                .companion_world
                .assignments
                .get(assignment)
                .map(|entry| entry.ends),
            CompanionWorldCommand::Return { assignment } => game
                .companion_world
                .assignments
                .get(assignment)
                .and_then(|entry| entry.return_at),
            CompanionWorldCommand::Expire { goal } => game
                .companion_world
                .goals
                .get(goal)
                .and_then(|progress| self.deadline(goal, progress)),
            _ => Some(now),
        }
        .ok_or("unknown scheduled transition")?;
        if due > now {
            return Err("the scheduled transition is not due".into());
        }
        Ok(due)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "each companion transition is validated in one place"
    )]
    fn plan_at(
        &self,
        game: &GameState,
        relationships: &RelationshipRules,
        command: &CompanionWorldCommand,
        at: u64,
    ) -> Result<CompanionWorldEvent, String> {
        let mut snapshot = game.clone();
        snapshot
            .world
            .as_mut()
            .ok_or("a world clock is required")?
            .clock
            .total_minutes = at;
        let game = &snapshot;
        let assignment = |id: &u64| {
            game.companion_world
                .assignments
                .get(id)
                .ok_or("unknown assignment")
        };
        let changes = match command {
            CompanionWorldCommand::StartGoal { goal } => {
                let definition = self.goal(goal).ok_or("unknown goal")?;
                let record = game
                    .companions
                    .records
                    .get(&definition.actor)
                    .ok_or("companion has not joined")?;
                if record.status == CompanionStatus::Departed
                    || game.companion_world.goals.contains_key(goal)
                    || !Self::conditions(game, relationships, &definition.conditions)
                {
                    return Err("the goal cannot be started".into());
                }
                let current = GoalProgress {
                    status: GoalStatus::Active,
                    stage: 0,
                    progress: 0,
                    sources: BTreeSet::new(),
                    arc: Self::arc(game),
                    help_scene_override: None,
                };
                if self
                    .deadline(goal, &current)
                    .is_some_and(|deadline| at >= deadline)
                {
                    return Err("the goal's first stage has expired".into());
                }
                CompanionWorldChanges {
                    actor: Some(definition.actor.clone()),
                    goal: Some(GoalUpdate {
                        id: goal.clone(),
                        previous: None,
                        current,
                    }),
                    ..Default::default()
                }
            }
            CompanionWorldCommand::Assign {
                actor,
                activity,
                goal,
            } => {
                let control = game
                    .companions
                    .records
                    .get(actor)
                    .ok_or("unknown companion")?
                    .control;
                if control == CompanionControl::Autonomous {
                    return Err("let the autonomous companion choose an activity".into());
                }
                if control == CompanionControl::Suggested
                    && !self
                        .suggestions(game, relationships, actor)
                        .contains(&(activity.clone(), goal.clone()))
                {
                    return Err("the activity is not among the current suggestions".into());
                }
                self.assignment_change(game, relationships, actor, activity, goal.as_ref(), at)?
            }
            CompanionWorldCommand::ChooseAutonomous { actor } => {
                if game
                    .companions
                    .records
                    .get(actor)
                    .is_none_or(|record| record.control != CompanionControl::Autonomous)
                {
                    return Err("the companion is not autonomous".into());
                }
                let (_, activity, goal) = self
                    .ranked(game, relationships, actor, at, true)
                    .into_iter()
                    .next()
                    .ok_or("no legal autonomous activity is available")?;
                self.assignment_change(game, relationships, actor, &activity, goal.as_ref(), at)?
            }
            CompanionWorldCommand::Recall { assignment: id } => {
                self.recall(game, assignment(id)?, at, false)?
            }
            CompanionWorldCommand::InterruptForArc { assignment: id } => {
                let entry = assignment(id)?;
                if entry.arc == Self::arc(game) {
                    return Err("the assignment's arc has not changed".into());
                }
                self.recall(game, entry, at, true)?
            }
            CompanionWorldCommand::OpenGoal { goal } => self.goal_scene(game, goal, None)?,
            CompanionWorldCommand::ResolveGoal { goal, choice } => {
                self.goal_scene(game, goal, Some(choice))?
            }
            CompanionWorldCommand::Acknowledge { assignment: id } => {
                let entry = assignment(id)?;
                if !matches!(
                    entry.status,
                    AssignmentStatus::Completed | AssignmentStatus::Interrupted
                ) {
                    return Err("the companion has not returned".into());
                }
                let previous = game
                    .companion_world
                    .summaries
                    .get(id)
                    .ok_or("no return summary")?;
                if previous.acknowledged {
                    return Err("the summary was already read".into());
                }
                let mut current = previous.clone();
                current.acknowledged = true;
                CompanionWorldChanges {
                    summary: Some(SummaryUpdate {
                        previous: Some(previous.clone()),
                        current,
                    }),
                    ..Default::default()
                }
            }
            CompanionWorldCommand::ResolveAssignment { assignment: id } => {
                self.assignment_finish(game, relationships, assignment(id)?, at)?
            }
            CompanionWorldCommand::Return { assignment: id } => {
                let previous = assignment(id)?;
                if previous.status != AssignmentStatus::Returning || previous.return_at != Some(at)
                {
                    return Err("the companion has not reached the return destination".into());
                }
                let mut current = previous.clone();
                current.status = if current.interrupted {
                    AssignmentStatus::Interrupted
                } else {
                    AssignmentStatus::Completed
                };
                let effects = std::mem::take(&mut current.pending_effects);
                CompanionWorldChanges {
                    actor: Some(current.actor.clone()),
                    assignment: Some(AssignmentUpdate {
                        previous: Some(previous.clone()),
                        current,
                    }),
                    effects,
                    ..Default::default()
                }
            }
            CompanionWorldCommand::Expire { goal: id } => {
                let previous = game
                    .companion_world
                    .goals
                    .get(id)
                    .ok_or("unknown goal progress")?;
                if self.deadline(id, previous) != Some(at) {
                    return Err("the goal has no deadline at this time".into());
                }
                let goal = self.goal(id).ok_or("unknown goal")?;
                let stage = goal
                    .stages
                    .get(previous.stage)
                    .ok_or("invalid goal stage")?;
                let mut current = previous.clone();
                current.status = GoalStatus::Failed;
                let mut effects = stage.failure.clone();
                effects.extend(goal.failure.clone());
                CompanionWorldChanges {
                    actor: Some(goal.actor.clone()),
                    effects,
                    goal: Some(GoalUpdate {
                        id: id.clone(),
                        previous: Some(previous.clone()),
                        current,
                    }),
                    ..Default::default()
                }
            }
            CompanionWorldCommand::Transition { goal: id } => {
                let previous = game
                    .companion_world
                    .goals
                    .get(id)
                    .ok_or("unknown goal progress")?;
                let from = previous
                    .arc
                    .as_ref()
                    .ok_or("the goal has no previous arc")?;
                let to = Self::arc(game).ok_or("the campaign has no active arc")?;
                if from == &to
                    || !matches!(
                        previous.status,
                        GoalStatus::Active | GoalStatus::WaitingForScene
                    )
                {
                    return Err("the goal does not need an arc transition".into());
                }
                let goal = self.goal(id).ok_or("unknown goal")?;
                let rule = self
                    .catalog
                    .arc_rules
                    .iter()
                    .find(|rule| &rule.goal == id && &rule.from == from && rule.to == to);
                let mut current = previous.clone();
                current.arc = Some(to);
                if let Some(rule) = rule {
                    current.status = match rule.outcome {
                        GoalArcOutcome::Preserve => previous.status,
                        GoalArcOutcome::Fail => GoalStatus::Failed,
                        GoalArcOutcome::Abandon => GoalStatus::Abandoned,
                    };
                    current
                        .help_scene_override
                        .clone_from(&rule.replacement_scene);
                }
                CompanionWorldChanges {
                    actor: Some(goal.actor.clone()),
                    effects: rule.map_or_else(Vec::new, |rule| rule.effects.clone()),
                    goal: Some(GoalUpdate {
                        id: id.clone(),
                        previous: Some(previous.clone()),
                        current,
                    }),
                    ..Default::default()
                }
            }
        };
        if !matches!(
            command,
            CompanionWorldCommand::ResolveAssignment { .. }
                | CompanionWorldCommand::Return { .. }
                | CompanionWorldCommand::Expire { .. }
                | CompanionWorldCommand::Transition { .. }
                | CompanionWorldCommand::InterruptForArc { .. }
        ) && (game
            .world
            .as_ref()
            .is_some_and(|world| world.journey.is_some())
            || game
                .combat
                .as_ref()
                .is_some_and(|combat| combat.outcome.is_none()))
        {
            return Err("companion planning is unavailable during travel or combat".into());
        }
        let event = CompanionWorldEvent {
            command: command.clone(),
            at,
            changes,
        };
        self.apply_changes(&mut snapshot, &event.changes, at)?;
        Ok(event)
    }

    /// Plans a companion action or a due scheduled transition.
    ///
    /// # Errors
    /// Returns the reason the action is unavailable or its effects cannot be applied.
    pub fn plan(
        &self,
        game: &GameState,
        relationships: &RelationshipRules,
        command: &CompanionWorldCommand,
    ) -> Result<CompanionWorldEvent, String> {
        let at = self.event_time(game, command)?;
        self.plan_at(game, relationships, command, at)
    }

    fn arrival_override(
        &self,
        game: &GameState,
        entry: &DowntimeAssignment,
    ) -> Option<crate::simulation::ScheduleOverride> {
        let begins = entry.return_at?;
        let mut ends = u64::MAX;
        if let Some(schedule) = self
            .world
            .schedules
            .iter()
            .find(|item| item.actor == entry.actor)
        {
            for day in begins / 1440..=begins / 1440 + 7 {
                let base = day.checked_mul(1440)?;
                for slot in &schedule.slots {
                    if !slot.weekdays.contains(&Weekday::from_day(day)) {
                        continue;
                    }
                    let start = base.checked_add(u64::from(slot.start_minute))?;
                    let end = base.checked_add(u64::from(slot.end_minute))?;
                    if (start..end).contains(&begins)
                        && slot
                            .conditions
                            .iter()
                            .all(|condition| condition.matches(game))
                    {
                        return None;
                    }
                    if start > begins {
                        ends = ends.min(start);
                    }
                }
            }
        }
        Some(crate::simulation::ScheduleOverride {
            location: entry.return_location.clone(),
            begins,
            ends,
            reason: entry.activity.clone(),
        })
    }

    fn apply_changes(
        &self,
        game: &mut GameState,
        changes: &CompanionWorldChanges,
        at: u64,
    ) -> Result<(), String> {
        if let Some(update) = &changes.goal {
            game.companion_world
                .goals
                .insert(update.id.clone(), update.current.clone());
        }
        if let Some(update) = &changes.assignment {
            let entry = &update.current;
            if update.previous.is_none() {
                game.companion_world.next_assignment = entry
                    .id
                    .checked_add(1)
                    .ok_or("assignment identifiers are exhausted")?;
            }
            if matches!(
                entry.status,
                AssignmentStatus::Active | AssignmentStatus::Returning
            ) {
                let activity = entry.activity.clone();
                let end = entry.return_at.ok_or("missing return time")?;
                // The activity location remains the last known position during the return.
                game.living_world.overrides.insert(
                    entry.actor.clone(),
                    crate::simulation::ScheduleOverride {
                        location: entry.location.clone(),
                        begins: entry.starts,
                        ends: end,
                        reason: activity,
                    },
                );
            } else if game
                .living_world
                .overrides
                .get(&entry.actor)
                .is_some_and(|old| old.reason == entry.activity)
            {
                game.living_world.overrides.remove(&entry.actor);
                if let Some(arrival) = self.arrival_override(game, entry) {
                    game.living_world
                        .overrides
                        .insert(entry.actor.clone(), arrival);
                }
            }
            game.companion_world
                .assignments
                .insert(entry.id, entry.clone());
        }
        if let Some(update) = &changes.summary {
            game.companion_world
                .summaries
                .insert(update.current.assignment, update.current.clone());
        }
        self.apply_effects(game, changes, at)
    }

    fn apply_effects(
        &self,
        game: &mut GameState,
        changes: &CompanionWorldChanges,
        at: u64,
    ) -> Result<(), String> {
        for effect in &changes.effects {
            match effect {
                CompanionWorldEffect::Flag { key, value } => {
                    game.flags.insert(key.clone(), *value);
                }
                CompanionWorldEffect::Money(amount) => {
                    let amount = crate::Money::new(*amount).map_err(|error| error.to_string())?;
                    game.money = game
                        .money
                        .checked_add(amount)
                        .map_err(|error| error.to_string())?;
                }
                CompanionWorldEffect::Rumor { rumor, variant } => {
                    if self.world.rumors.text(rumor, variant).is_none() {
                        return Err("unknown rumor version".into());
                    }
                    let actor = changes.actor.as_ref().ok_or("missing effect actor")?;
                    let knowledge = crate::simulation::RumorKnowledge {
                        rumor: rumor.clone(),
                        variant: variant.clone(),
                        heard_from: Some(actor.clone()),
                        heard_at: at,
                        confidence: crate::simulation::RumorConfidence::Heard,
                        repetitions: 0,
                    };
                    game.living_world
                        .rumors
                        .player_known
                        .entry(rumor.clone())
                        .or_insert(knowledge);
                }
                CompanionWorldEffect::Stress(amount) => {
                    let actor = changes.actor.as_ref().ok_or("missing effect actor")?;
                    let record = game
                        .companions
                        .records
                        .get_mut(actor)
                        .ok_or("unknown effect actor")?;
                    record.stress = u8::try_from((i16::from(record.stress) + amount).clamp(0, 100))
                        .unwrap_or(0);
                }
                CompanionWorldEffect::Loyalty(amount) => {
                    let actor = changes.actor.as_ref().ok_or("missing effect actor")?;
                    let record = game
                        .companions
                        .records
                        .get_mut(actor)
                        .ok_or("unknown effect actor")?;
                    record.loyalty = record.loyalty.saturating_add(*amount).clamp(-5, 5);
                }
            }
        }
        Ok(())
    }

    pub(crate) fn apply(
        &self,
        game: &mut GameState,
        relationships: &RelationshipRules,
        event: &CompanionWorldEvent,
    ) -> bool {
        if self.plan(game, relationships, &event.command).as_ref() != Ok(event) {
            return false;
        }
        let mut projected = game.clone();
        if self
            .apply_changes(&mut projected, &event.changes, event.at)
            .is_err()
        {
            return false;
        }
        *game = projected;
        true
    }

    /// Plans due activity, return, deadline, and arc transitions in stable time order.
    ///
    /// # Errors
    /// Returns an error if a saved assignment or goal cannot be reconciled.
    pub(crate) fn due(
        &self,
        game: &GameState,
        relationships: &RelationshipRules,
    ) -> Result<Vec<CompanionWorldEvent>, String> {
        let now = Self::minute(game)?;
        let mut projected = game.clone();
        let mut events = Vec::new();
        loop {
            let mut due = Vec::new();
            for (id, progress) in &projected.companion_world.goals {
                if let Some(deadline) = self
                    .deadline(id, progress)
                    .filter(|deadline| *deadline <= now)
                {
                    due.push((
                        deadline,
                        0_u8,
                        id.to_string(),
                        CompanionWorldCommand::Expire { goal: id.clone() },
                    ));
                }
                if progress.arc.is_some()
                    && progress.arc != Self::arc(&projected)
                    && matches!(
                        progress.status,
                        GoalStatus::Active | GoalStatus::WaitingForScene
                    )
                {
                    due.push((
                        now,
                        1,
                        id.to_string(),
                        CompanionWorldCommand::Transition { goal: id.clone() },
                    ));
                }
            }
            for entry in projected.companion_world.assignments.values() {
                let command = match entry.status {
                    AssignmentStatus::Active if entry.ends <= now => Some((
                        entry.ends,
                        3,
                        CompanionWorldCommand::ResolveAssignment {
                            assignment: entry.id,
                        },
                    )),
                    AssignmentStatus::Active
                        if entry.arc.is_some() && entry.arc != Self::arc(&projected) =>
                    {
                        Some((
                            now,
                            2,
                            CompanionWorldCommand::InterruptForArc {
                                assignment: entry.id,
                            },
                        ))
                    }
                    AssignmentStatus::Returning => {
                        entry.return_at.filter(|time| *time <= now).map(|time| {
                            (
                                time,
                                4,
                                CompanionWorldCommand::Return {
                                    assignment: entry.id,
                                },
                            )
                        })
                    }
                    _ => None,
                };
                if let Some((at, priority, command)) = command {
                    due.push((at, priority, format!("{:020}", entry.id), command));
                }
            }
            let Some((_, _, _, command)) = due
                .into_iter()
                .min_by(|a, b| (&a.0, &a.1, &a.2).cmp(&(&b.0, &b.1, &b.2)))
            else {
                break;
            };
            let event = self.plan(&projected, relationships, &command)?;
            self.apply_changes(&mut projected, &event.changes, event.at)?;
            events.push(event);
        }
        Ok(events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CompanionRecord, CompanionTactic, WorldState};

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn fixture() -> (CompanionWorldRules, GameState) {
        let actor = id("test.actor.iona");
        let hall = id("test.location.hall");
        let archive = id("test.location.archive");
        let tag = id("test.tag.account");
        let catalog = CompanionWorldCatalog {
            goals: vec![CompanionGoal {
                id: id("test.goal.bell"),
                actor: actor.clone(),
                title: "Bell".into(),
                conditions: vec![],
                stages: vec![GoalStage {
                    id: id("test.stage.help"),
                    text: "Inspect the bell".into(),
                    required: 1,
                    tags: [tag.clone()].into(),
                    help_scene: Some(id("test.scene.bell")),
                    choices: vec![GoalChoice {
                        id: id("test.choice.help"),
                        label: "Help".into(),
                        outcome: GoalChoiceOutcome::Advance,
                    }],
                    deadline_day: Some(2),
                    success: vec![],
                    failure: vec![],
                }],
                completion: vec![CompanionWorldEffect::Flag {
                    key: "bell_done".into(),
                    value: 1,
                }],
                failure: vec![],
            }],
            activities: vec![DowntimeActivity {
                id: id("test.activity.research"),
                title: "Research".into(),
                kind: DowntimeKind::PursueGoal,
                actors: [actor.clone()].into(),
                location: hall.clone(),
                minutes: 30,
                weekly_limit: 1,
                conditions: vec![],
                tags: [tag].into(),
                check: None,
                success: vec![CompanionWorldEffect::Stress(3)],
                failure: vec![],
                interruption_stress: 2,
                autonomous: true,
                risky: false,
            }],
            travel: vec![CompanionTravelLink {
                from: hall.clone(),
                to: archive,
                minutes: 15,
            }],
            arc_rules: vec![],
        };
        let mut state = GameState::new(id("test.scene.hall"));
        state.world = Some(WorldState::new(hall, true, vec![]));
        state.companions.records.insert(
            actor,
            CompanionRecord {
                status: CompanionStatus::Reserve,
                loyalty: 1,
                stress: 0,
                control: CompanionControl::Direct,
                tactic: CompanionTactic::Support,
                inventory: crate::Inventory::default(),
                equipment: crate::Equipment::default(),
                spellcasting: crate::CharacterSpellcasting::default(),
                warned: false,
            },
        );
        (
            CompanionWorldRules {
                catalog,
                world: LivingWorldDefinition::default(),
            },
            state,
        )
    }

    fn execute(
        rules: &CompanionWorldRules,
        state: &mut GameState,
        command: &CompanionWorldCommand,
    ) {
        let relationships = RelationshipRules::default();
        let event = rules.plan(state, &relationships, command).unwrap();
        assert!(rules.apply(state, &relationships, &event));
    }

    fn advance(rules: &CompanionWorldRules, state: &mut GameState, minute: u64) {
        state.world.as_mut().unwrap().clock.total_minutes = minute;
        let relationships = RelationshipRules::default();
        for event in rules.due(state, &relationships).unwrap() {
            assert!(rules.apply(state, &relationships, &event));
        }
    }

    fn assign() -> CompanionWorldCommand {
        CompanionWorldCommand::Assign {
            actor: id("test.actor.iona"),
            activity: id("test.activity.research"),
            goal: Some(id("test.goal.bell")),
        }
    }

    #[test]
    fn goal_waits_for_help_and_replays_after_resume() {
        let (rules, mut state) = fixture();
        let relationships = RelationshipRules::default();
        execute(
            &rules,
            &mut state,
            &CompanionWorldCommand::StartGoal {
                goal: id("test.goal.bell"),
            },
        );
        let event = rules.plan(&state, &relationships, &assign()).unwrap();
        let mut forged = event.clone();
        forged.at += 1;
        let before = state.clone();
        assert!(!rules.apply(&mut state, &relationships, &forged));
        assert_eq!(state, before);
        assert!(rules.apply(&mut state, &relationships, &event));
        assert!(rules.plan(&state, &relationships, &assign()).is_err());
        let saved = ron::to_string(&state).unwrap();
        let mut resumed: GameState = ron::from_str(&saved).unwrap();
        advance(&rules, &mut state, 30);
        advance(&rules, &mut resumed, 30);
        assert_eq!(state, resumed);
        assert_eq!(
            state.companion_world.goals[&id("test.goal.bell")].status,
            GoalStatus::WaitingForScene
        );
        assert!(rules.plan(&state, &relationships, &assign()).is_err());
        execute(
            &rules,
            &mut state,
            &CompanionWorldCommand::OpenGoal {
                goal: id("test.goal.bell"),
            },
        );
        state.active_scene = id("test.scene.bell");
        execute(
            &rules,
            &mut state,
            &CompanionWorldCommand::ResolveGoal {
                goal: id("test.goal.bell"),
                choice: id("test.choice.help"),
            },
        );
        assert_eq!(state.flags.get("bell_done"), Some(&1));
        assert_eq!(
            state.companion_world.goals[&id("test.goal.bell")].status,
            GoalStatus::Completed
        );
        assert!(
            rules
                .plan(
                    &state,
                    &relationships,
                    &CompanionWorldCommand::ResolveGoal {
                        goal: id("test.goal.bell"),
                        choice: id("test.choice.help"),
                    }
                )
                .is_err()
        );
    }

    #[test]
    fn recall_takes_travel_time_and_deadline_is_exact() {
        let (rules, mut state) = fixture();
        execute(
            &rules,
            &mut state,
            &CompanionWorldCommand::StartGoal {
                goal: id("test.goal.bell"),
            },
        );
        execute(&rules, &mut state, &assign());
        state.world.as_mut().unwrap().clock.total_minutes = 10;
        state.world.as_mut().unwrap().current_location = id("test.location.archive");
        execute(
            &rules,
            &mut state,
            &CompanionWorldCommand::Recall { assignment: 0 },
        );
        assert_eq!(state.companion_world.assignments[&0].return_at, Some(25));
        advance(&rules, &mut state, 24);
        assert!(state.companion_world.is_away(&id("test.actor.iona")));
        advance(&rules, &mut state, 25);
        assert_eq!(
            state.companion_world.assignments[&0].status,
            AssignmentStatus::Interrupted
        );
        assert_eq!(
            state.companion_world.goals[&id("test.goal.bell")].progress,
            0
        );
        advance(&rules, &mut state, 2 * 1440 - 1);
        assert_eq!(
            state.companion_world.goals[&id("test.goal.bell")].status,
            GoalStatus::Active
        );
        advance(&rules, &mut state, 2 * 1440);
        assert_eq!(
            state.companion_world.goals[&id("test.goal.bell")].status,
            GoalStatus::Failed
        );
    }

    #[test]
    fn return_delivers_rumors_once_after_travel_and_time_skips_match() {
        use crate::simulation::{NpcScheduleDefinition, RumorDefinition, RumorVariant};

        let (mut rules, mut game) = fixture();
        rules.world.schedules.push(NpcScheduleDefinition {
            actor: id("test.actor.iona"),
            default_location: id("test.location.hall"),
            slots: vec![],
            known_when: None,
        });
        rules.world.rumors.definitions.push(RumorDefinition {
            id: id("test.rumor.bell"),
            subject: id("test.subject.bell"),
            variants: vec![RumorVariant {
                id: id("test.variant.bell"),
                text: "The bell moved.".into(),
            }],
            spread_percent: 100,
            expires_on_day: None,
            allowed_factions: BTreeSet::new(),
            disproof_evidence: BTreeSet::new(),
        });
        rules.catalog.activities[0]
            .success
            .push(CompanionWorldEffect::Rumor {
                rumor: id("test.rumor.bell"),
                variant: id("test.variant.bell"),
            });
        game.world.as_mut().unwrap().current_location = id("test.location.archive");
        execute(
            &rules,
            &mut game,
            &CompanionWorldCommand::StartGoal {
                goal: id("test.goal.bell"),
            },
        );
        execute(&rules, &mut game, &assign());
        let mut skipped = game.clone();
        advance(&rules, &mut game, 30);
        assert!(game.living_world.rumors.player_known.is_empty());
        let serialized = ron::to_string(&game).unwrap();
        let mut resumed: GameState = ron::from_str(&serialized).unwrap();
        advance(&rules, &mut game, 7 * 1440);
        advance(&rules, &mut resumed, 7 * 1440);
        advance(&rules, &mut skipped, 7 * 1440);
        assert_eq!(game, resumed);
        assert_eq!(game, skipped);
        assert_eq!(
            game.living_world.rumors.player_known[&id("test.rumor.bell")].heard_at,
            45
        );
        assert_eq!(
            game.living_world.overrides[&id("test.actor.iona")].location,
            id("test.location.archive")
        );
    }
}
