use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{ContentId, SceneEffect};

/// Journal category used to group quests for presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestCategory {
    /// Main story progression.
    Main,
    /// Optional campaign work.
    Side,
    /// Companion-focused progression.
    Companion,
    /// Faction assignments and reputation work.
    Faction,
    /// School coursework or extracurricular work.
    Class,
}

/// A declarative fact checked while a quest or objective advances.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestCondition {
    /// A story flag has the required value.
    FlagEquals {
        /// Flag key.
        key: String,
        /// Required value.
        value: i32,
    },
    /// The player has entered the named scene at least once.
    SceneVisited {
        /// Scene to find in the run's history.
        scene: ContentId,
    },
    /// Another objective has reached the required state.
    ObjectiveState {
        /// Stable ID of an objective in the same quest.
        objective: String,
        /// Required state.
        state: ObjectiveState,
    },
}

/// Campaign-authored quest rules consumed by the core state machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestDefinition {
    /// Stable namespaced quest ID.
    pub id: ContentId,
    /// Journal grouping.
    pub category: QuestCategory,
    /// Player-facing title.
    pub title: String,
    /// Short journal summary.
    pub summary: String,
    /// Campaign arc that owns this quest.
    pub arc: ContentId,
    /// All conditions required before the hidden quest starts.
    #[serde(default)]
    pub start_when: Vec<QuestCondition>,
    /// Objectives evaluated after activation.
    pub objectives: Vec<ObjectiveDefinition>,
    /// Any matching condition fails an active quest.
    #[serde(default)]
    pub fail_when: Vec<QuestCondition>,
    /// Typed scene effects emitted once when all required objectives complete.
    #[serde(default)]
    pub rewards: Vec<SceneEffect>,
}

/// One stable, optionally required step in a quest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectiveDefinition {
    /// Stable ID within the quest.
    pub id: String,
    /// Journal text.
    pub text: String,
    /// Optional objectives do not block quest completion.
    #[serde(default)]
    pub optional: bool,
    /// All conditions required to unlock this objective; empty activates it immediately.
    #[serde(default)]
    pub activate_when: Vec<QuestCondition>,
    /// All conditions required to complete this objective.
    pub complete_when: Vec<QuestCondition>,
    /// Any matching condition fails this active objective.
    #[serde(default)]
    pub fail_when: Vec<QuestCondition>,
}

/// State of an individual quest objective.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectiveState {
    /// Not yet unlocked.
    #[default]
    Locked,
    /// Available for progress.
    Active,
    /// Its completion requirements were met.
    Completed,
    /// A failure condition was met.
    Failed,
    /// The containing quest was abandoned.
    Abandoned,
}

/// State of one quest in a run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestState {
    /// Not yet discovered or activated.
    #[default]
    Hidden,
    /// In progress.
    Active,
    /// All required objectives are complete.
    Completed,
    /// A failure condition was met.
    Failed,
    /// The player abandoned the quest.
    Abandoned,
}

/// Serializable progress for one quest.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestProgress {
    /// Current overall state.
    #[serde(default)]
    pub state: QuestState,
    /// Objective states keyed by their stable definition IDs.
    #[serde(default)]
    pub objectives: BTreeMap<String, ObjectiveState>,
    /// Reward indexes already emitted for this quest.
    #[serde(default)]
    pub applied_rewards: BTreeSet<usize>,
}

/// A replayable transition produced by quest evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestEvent {
    /// A hidden quest became available.
    QuestStarted {
        /// Quest that started.
        quest: ContentId,
    },
    /// One objective changed state.
    ObjectiveStateChanged {
        /// Containing quest.
        quest: ContentId,
        /// Stable objective ID.
        objective: String,
        /// Prior objective state.
        previous: ObjectiveState,
        /// New objective state.
        current: ObjectiveState,
    },
    /// The overall quest became terminal.
    QuestStateChanged {
        /// Quest that changed.
        quest: ContentId,
        /// Prior quest state.
        previous: QuestState,
        /// New quest state.
        current: QuestState,
    },
    /// One authored reward should be applied exactly once by the event consumer.
    QuestRewardApplied {
        /// Quest that granted the reward.
        quest: ContentId,
        /// Stable index into the definition's reward list.
        reward_index: usize,
        /// Typed effect to apply.
        effect: SceneEffect,
    },
}

/// Current facts used by deterministic quest evaluation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuestFacts {
    /// Story flags currently set.
    pub flags: BTreeMap<String, i32>,
    /// Scenes visited during this run.
    pub scene_history: Vec<ContentId>,
}

/// Result of evaluating a quest without mutating caller-owned state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestEvaluation {
    /// Progress snapshot after the transitions.
    pub progress: QuestProgress,
    /// Ordered transitions and one-time reward effects.
    pub events: Vec<QuestEvent>,
}

/// Error returned when quest definitions or saved progress are inconsistent.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum QuestError {
    /// The authored definition is malformed.
    #[error("invalid quest definition: {0}")]
    InvalidDefinition(String),
    /// Saved progress refers to data that the definition does not contain.
    #[error("invalid quest progress: {0}")]
    InvalidProgress(String),
    /// Two definitions use the same quest ID.
    #[error("quest ID `{0}` appears more than once")]
    DuplicateQuest(ContentId),
    /// Objective evaluation exceeded its strict convergence bound.
    #[error("quest objectives did not converge")]
    EvaluationDidNotConverge,
}

/// Validated quest definitions available to root gameplay commands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuestRules {
    definitions: BTreeMap<ContentId, QuestDefinition>,
}

impl QuestRules {
    /// Builds a deterministic registry from campaign-authored definitions.
    ///
    /// # Errors
    ///
    /// Returns [`QuestError::InvalidDefinition`] for malformed definitions or
    /// [`QuestError::DuplicateQuest`] when two definitions share an ID.
    pub fn new(definitions: impl IntoIterator<Item = QuestDefinition>) -> Result<Self, QuestError> {
        let mut rules = Self::default();
        for definition in definitions {
            definition.validate()?;
            let id = definition.id.clone();
            if rules.definitions.insert(id.clone(), definition).is_some() {
                return Err(QuestError::DuplicateQuest(id));
            }
        }
        Ok(rules)
    }

    /// Returns one quest definition by its stable ID.
    #[must_use]
    pub fn definition(&self, id: &ContentId) -> Option<&QuestDefinition> {
        self.definitions.get(id)
    }

    /// Iterates definitions in stable ID order.
    pub fn iter(&self) -> impl Iterator<Item = &QuestDefinition> {
        self.definitions.values()
    }
}

/// Root gameplay actions for the quest slice of the quest/school command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestSchoolCommand {
    /// Starts one quest when its authored start conditions pass.
    StartQuest {
        /// Quest to start.
        quest: ContentId,
    },
    /// Re-evaluates every registered quest after direct command effects.
    ReevaluateQuests,
}

/// Replayable progress change produced by a quest command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestSchoolEvent {
    /// Changes one quest and applies its emitted rewards atomically.
    ProgressChanged {
        /// Quest whose progress changed.
        quest: ContentId,
        /// Previous saved progress, or `None` before the quest was tracked.
        previous: Option<QuestProgress>,
        /// Progress after all generated transitions.
        current: QuestProgress,
        /// Ordered transitions that must produce `current` from `previous`.
        transitions: Vec<QuestEvent>,
    },
}

impl QuestDefinition {
    /// Iterates all conditions in the quest and its objectives in authored order.
    pub fn conditions(&self) -> impl Iterator<Item = &QuestCondition> {
        self.start_when
            .iter()
            .chain(&self.fail_when)
            .chain(self.objectives.iter().flat_map(|objective| {
                objective
                    .activate_when
                    .iter()
                    .chain(&objective.complete_when)
                    .chain(&objective.fail_when)
            }))
    }

    /// Validates stable objective IDs, condition references, and reward keys.
    ///
    /// # Errors
    ///
    /// Returns [`QuestError::InvalidDefinition`] when the quest lacks a
    /// required objective, an objective ID is duplicated, a condition
    /// reference is invalid, or required text or reward keys are empty.
    pub fn validate(&self) -> Result<(), QuestError> {
        if self.title.trim().is_empty() {
            return Err(invalid_definition("quest title cannot be empty"));
        }
        if self.objectives.is_empty() {
            return Err(invalid_definition(
                "quest must define at least one objective",
            ));
        }
        if self.objectives.iter().all(|objective| objective.optional) {
            return Err(invalid_definition(
                "quest must define at least one required objective",
            ));
        }

        let mut objective_ids = BTreeSet::new();
        for objective in &self.objectives {
            if objective.id.trim().is_empty() || objective.text.trim().is_empty() {
                return Err(invalid_definition(
                    "objective IDs and journal text cannot be empty",
                ));
            }
            if !objective_ids.insert(objective.id.as_str()) {
                return Err(invalid_definition(format!(
                    "duplicate objective ID `{}`",
                    objective.id
                )));
            }
            if objective.complete_when.is_empty() {
                return Err(invalid_definition(format!(
                    "objective `{}` needs at least one completion condition",
                    objective.id
                )));
            }
        }

        for condition in self.conditions() {
            validate_condition(condition, &objective_ids)?;
        }

        for effect in &self.rewards {
            match effect {
                SceneEffect::SetFlag { key, .. } | SceneEffect::AddFlag { key, .. }
                    if key.trim().is_empty() =>
                {
                    return Err(invalid_definition("reward flag key cannot be empty"));
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// Evaluates activation, objective transitions, failure, and completion.
///
/// The returned progress and events form one atomic result. Callers should
/// commit them together and apply each emitted reward event in order. Repeated
/// evaluation of a completed quest emits no duplicate rewards.
///
/// # Errors
///
/// Returns [`QuestError::InvalidDefinition`] for malformed content,
/// [`QuestError::InvalidProgress`] for stale progress, or
/// [`QuestError::EvaluationDidNotConverge`] if objective evaluation exceeds
/// its strict pass limit.
#[expect(
    clippy::too_many_lines,
    reason = "the ordered quest transition and reward sequence stays auditable in one function"
)]
pub fn evaluate_quest(
    definition: &QuestDefinition,
    progress: &QuestProgress,
    facts: &QuestFacts,
) -> Result<QuestEvaluation, QuestError> {
    definition.validate()?;
    validate_progress(definition, progress)?;

    let mut progress = progress.clone();
    let mut events = Vec::new();
    if progress.state == QuestState::Hidden {
        if !conditions_all_match(&definition.start_when, &progress, facts) {
            return Ok(QuestEvaluation { progress, events });
        }
        progress.state = QuestState::Active;
        events.push(QuestEvent::QuestStarted {
            quest: definition.id.clone(),
        });
    }

    if progress.state != QuestState::Active {
        return Ok(QuestEvaluation { progress, events });
    }

    let maximum_passes = definition
        .objectives
        .len()
        .saturating_mul(2)
        .saturating_add(1);
    let mut converged = false;
    for _ in 0..maximum_passes {
        let events_before_pass = events.len();
        for objective in &definition.objectives {
            let previous = progress
                .objectives
                .get(&objective.id)
                .copied()
                .unwrap_or_default();
            let current = match previous {
                ObjectiveState::Locked
                    if conditions_all_match(&objective.activate_when, &progress, facts) =>
                {
                    ObjectiveState::Active
                }
                ObjectiveState::Active
                    if conditions_all_match(&objective.complete_when, &progress, facts) =>
                {
                    ObjectiveState::Completed
                }
                ObjectiveState::Active
                    if conditions_any_match(&objective.fail_when, &progress, facts) =>
                {
                    ObjectiveState::Failed
                }
                state => state,
            };
            if current != previous {
                progress.objectives.insert(objective.id.clone(), current);
                events.push(QuestEvent::ObjectiveStateChanged {
                    quest: definition.id.clone(),
                    objective: objective.id.clone(),
                    previous,
                    current,
                });
            }
        }
        if events.len() == events_before_pass {
            converged = true;
            break;
        }
    }
    if !converged {
        return Err(QuestError::EvaluationDidNotConverge);
    }

    let required = definition
        .objectives
        .iter()
        .filter(|objective| !objective.optional)
        .collect::<Vec<_>>();
    let failed_objective = required
        .iter()
        .any(|objective| progress.objectives.get(&objective.id) == Some(&ObjectiveState::Failed));
    let completed_required = !required.is_empty()
        && required.iter().all(|objective| {
            progress.objectives.get(&objective.id) == Some(&ObjectiveState::Completed)
        });
    let next_state =
        if conditions_any_match(&definition.fail_when, &progress, facts) || failed_objective {
            QuestState::Failed
        } else if completed_required {
            QuestState::Completed
        } else {
            QuestState::Active
        };

    if next_state != progress.state {
        let previous = progress.state;
        progress.state = next_state;
        events.push(QuestEvent::QuestStateChanged {
            quest: definition.id.clone(),
            previous,
            current: next_state,
        });
    }

    if progress.state == QuestState::Completed {
        for (reward_index, effect) in definition.rewards.iter().enumerate() {
            if progress.applied_rewards.insert(reward_index) {
                events.push(QuestEvent::QuestRewardApplied {
                    quest: definition.id.clone(),
                    reward_index,
                    effect: effect.clone(),
                });
            }
        }
    }

    Ok(QuestEvaluation { progress, events })
}

fn conditions_all_match(
    conditions: &[QuestCondition],
    progress: &QuestProgress,
    facts: &QuestFacts,
) -> bool {
    conditions
        .iter()
        .all(|condition| condition_matches(condition, progress, facts))
}

fn conditions_any_match(
    conditions: &[QuestCondition],
    progress: &QuestProgress,
    facts: &QuestFacts,
) -> bool {
    conditions
        .iter()
        .any(|condition| condition_matches(condition, progress, facts))
}

fn condition_matches(
    condition: &QuestCondition,
    progress: &QuestProgress,
    facts: &QuestFacts,
) -> bool {
    match condition {
        QuestCondition::FlagEquals { key, value } => facts.flags.get(key) == Some(value),
        QuestCondition::SceneVisited { scene } => facts.scene_history.contains(scene),
        QuestCondition::ObjectiveState { objective, state } => {
            progress
                .objectives
                .get(objective)
                .copied()
                .unwrap_or_default()
                == *state
        }
    }
}

fn validate_condition(
    condition: &QuestCondition,
    objective_ids: &BTreeSet<&str>,
) -> Result<(), QuestError> {
    match condition {
        QuestCondition::FlagEquals { key, .. } if key.trim().is_empty() => {
            Err(invalid_definition("condition flag key cannot be empty"))
        }
        QuestCondition::ObjectiveState { objective, .. }
            if !objective_ids.contains(objective.as_str()) =>
        {
            Err(invalid_definition(format!(
                "condition refers to unknown objective `{objective}`"
            )))
        }
        _ => Ok(()),
    }
}

fn validate_progress(
    definition: &QuestDefinition,
    progress: &QuestProgress,
) -> Result<(), QuestError> {
    let objective_ids = definition
        .objectives
        .iter()
        .map(|objective| objective.id.as_str())
        .collect::<BTreeSet<_>>();
    if let Some(unknown) = progress
        .objectives
        .keys()
        .find(|objective| !objective_ids.contains(objective.as_str()))
    {
        return Err(QuestError::InvalidProgress(format!(
            "saved quest progress contains unknown objective `{unknown}`"
        )));
    }
    if let Some(unknown) = progress
        .applied_rewards
        .iter()
        .find(|index| **index >= definition.rewards.len())
    {
        return Err(QuestError::InvalidProgress(format!(
            "saved quest progress contains unknown reward index `{unknown}`"
        )));
    }
    Ok(())
}

fn invalid_definition(reason: impl Into<String>) -> QuestError {
    QuestError::InvalidDefinition(reason.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quest() -> QuestDefinition {
        QuestDefinition {
            id: ContentId::new("academy.quest.missing-notes").expect("valid quest ID"),
            category: QuestCategory::Main,
            title: "Find the Missing Notes".to_owned(),
            summary: "Recover the notes before the next lesson.".to_owned(),
            arc: ContentId::new("academy.arc.first-week").expect("valid arc ID"),
            start_when: vec![QuestCondition::FlagEquals {
                key: "notes_discovered".to_owned(),
                value: 1,
            }],
            objectives: vec![ObjectiveDefinition {
                id: "recover-notes".to_owned(),
                text: "Recover the notes from the side passage.".to_owned(),
                optional: false,
                activate_when: Vec::new(),
                complete_when: vec![QuestCondition::SceneVisited {
                    scene: ContentId::new("academy.side-passage").expect("valid scene ID"),
                }],
                fail_when: vec![QuestCondition::FlagEquals {
                    key: "notes_destroyed".to_owned(),
                    value: 1,
                }],
            }],
            fail_when: Vec::new(),
            rewards: vec![SceneEffect::AwardExperience {
                reward: ContentId::new("academy.xp.missing-notes").expect("valid XP ID"),
            }],
        }
    }

    #[test]
    fn hidden_quest_applies_pre_discovery_progress_and_emits_reward_once() {
        let definition = quest();
        let facts = QuestFacts {
            flags: BTreeMap::from([("notes_discovered".to_owned(), 1)]),
            scene_history: vec![ContentId::new("academy.side-passage").expect("valid scene ID")],
        };

        let first = evaluate_quest(&definition, &QuestProgress::default(), &facts)
            .expect("quest should evaluate");
        assert_eq!(first.progress.state, QuestState::Completed);
        assert_eq!(
            first.progress.objectives.get("recover-notes"),
            Some(&ObjectiveState::Completed)
        );
        assert!(first.events.iter().any(|event| matches!(
            event,
            QuestEvent::QuestRewardApplied {
                reward_index: 0,
                ..
            }
        )));

        let second = evaluate_quest(&definition, &first.progress, &facts)
            .expect("repeat evaluation should be stable");
        assert_eq!(second.progress, first.progress);
        assert!(second.events.is_empty());
    }

    #[test]
    fn objective_failure_fails_required_quest_without_rewards() {
        let definition = quest();
        let started = evaluate_quest(
            &definition,
            &QuestProgress::default(),
            &QuestFacts {
                flags: BTreeMap::from([("notes_discovered".to_owned(), 1)]),
                ..QuestFacts::default()
            },
        )
        .expect("quest should start");
        let failed = evaluate_quest(
            &definition,
            &started.progress,
            &QuestFacts {
                flags: BTreeMap::from([
                    ("notes_discovered".to_owned(), 1),
                    ("notes_destroyed".to_owned(), 1),
                ]),
                ..QuestFacts::default()
            },
        )
        .expect("quest should fail");

        assert_eq!(failed.progress.state, QuestState::Failed);
        assert_eq!(
            failed.progress.objectives.get("recover-notes"),
            Some(&ObjectiveState::Failed)
        );
        assert!(
            !failed
                .events
                .iter()
                .any(|event| matches!(event, QuestEvent::QuestRewardApplied { .. }))
        );
    }

    #[test]
    fn objective_activation_reaches_a_stable_chain_independent_of_definition_order() {
        let mut definition = quest();
        definition.start_when.clear();
        definition.objectives.insert(
            0,
            ObjectiveDefinition {
                id: "deliver-notes".to_owned(),
                text: "Deliver the recovered notes.".to_owned(),
                optional: false,
                activate_when: vec![QuestCondition::ObjectiveState {
                    objective: "recover-notes".to_owned(),
                    state: ObjectiveState::Completed,
                }],
                complete_when: vec![QuestCondition::FlagEquals {
                    key: "notes_delivered".to_owned(),
                    value: 1,
                }],
                fail_when: Vec::new(),
            },
        );
        let evaluation = evaluate_quest(
            &definition,
            &QuestProgress::default(),
            &QuestFacts {
                flags: BTreeMap::from([
                    ("notes_discovered".to_owned(), 1),
                    ("notes_delivered".to_owned(), 1),
                ]),
                scene_history: vec![
                    ContentId::new("academy.side-passage").expect("valid scene ID"),
                ],
            },
        )
        .expect("objective chain should converge");

        assert_eq!(evaluation.progress.state, QuestState::Completed);
        assert_eq!(
            evaluation.progress.objectives.get("deliver-notes"),
            Some(&ObjectiveState::Completed)
        );
    }

    #[test]
    fn definition_rejects_duplicate_objective_ids_and_unknown_references() {
        let mut definition = quest();
        definition.objectives.push(definition.objectives[0].clone());
        assert!(matches!(
            definition.validate(),
            Err(QuestError::InvalidDefinition(reason)) if reason.contains("duplicate")
        ));

        let mut definition = quest();
        definition.objectives[0]
            .activate_when
            .push(QuestCondition::ObjectiveState {
                objective: "missing-objective".to_owned(),
                state: ObjectiveState::Completed,
            });
        assert!(matches!(
            definition.validate(),
            Err(QuestError::InvalidDefinition(reason)) if reason.contains("unknown objective")
        ));
    }

    #[test]
    fn definition_rejects_quests_without_required_objectives() {
        let mut definition = quest();
        definition.objectives[0].optional = true;

        assert!(matches!(
            definition.validate(),
            Err(QuestError::InvalidDefinition(reason))
                if reason == "quest must define at least one required objective"
        ));
    }

    #[test]
    fn legacy_progress_defaults_new_maps_and_reward_ledger() {
        let legacy = ron::from_str::<QuestProgress>("(state:Active)")
            .expect("older progress payload should deserialize");
        assert_eq!(legacy.state, QuestState::Active);
        assert!(legacy.objectives.is_empty());
        assert!(legacy.applied_rewards.is_empty());
    }
}
