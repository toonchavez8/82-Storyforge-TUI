//! Companion goals, scheduled downtime, and return summaries.

use std::collections::{BTreeMap, BTreeSet};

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

mod application;
mod assignments;
mod goals;
mod planning;
mod scheduling;
mod validation;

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
