//! Deterministic quest transitions and replayable progress validation.

use std::collections::BTreeSet;

use super::{
    ObjectiveState, QuestCondition, QuestDefinition, QuestError, QuestEvaluation, QuestEvent,
    QuestFacts, QuestProgress, QuestState,
};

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

    if let Some(deadline) = definition.deadline_minute {
        let now = facts.world_minute.ok_or(QuestError::MissingClock)?;
        if now >= deadline {
            for objective in &definition.objectives {
                if progress.objectives.get(&objective.id) == Some(&ObjectiveState::Active) {
                    progress
                        .objectives
                        .insert(objective.id.clone(), ObjectiveState::Failed);
                    events.push(QuestEvent::ObjectiveStateChanged {
                        quest: definition.id.clone(),
                        objective: objective.id.clone(),
                        previous: ObjectiveState::Active,
                        current: ObjectiveState::Failed,
                    });
                }
            }
            progress.state = QuestState::Failed;
            events.push(QuestEvent::QuestStateChanged {
                quest: definition.id.clone(),
                previous: QuestState::Active,
                current: QuestState::Failed,
            });
            progress.last_updated_minute = Some(now);
            return Ok(QuestEvaluation { progress, events });
        }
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

    if !events.is_empty() {
        progress.last_updated_minute = facts.world_minute;
    }
    Ok(QuestEvaluation { progress, events })
}

/// Requires every authored condition to match the current facts and progress.
fn conditions_all_match(
    conditions: &[QuestCondition],
    progress: &QuestProgress,
    facts: &QuestFacts,
) -> bool {
    conditions
        .iter()
        .all(|condition| condition_matches(condition, progress, facts))
}

/// Requires at least one authored condition to match the current facts.
fn conditions_any_match(
    conditions: &[QuestCondition],
    progress: &QuestProgress,
    facts: &QuestFacts,
) -> bool {
    conditions
        .iter()
        .any(|condition| condition_matches(condition, progress, facts))
}

/// Checks one declarative condition without mutating quest progress.
fn condition_matches(
    condition: &QuestCondition,
    progress: &QuestProgress,
    facts: &QuestFacts,
) -> bool {
    match condition {
        QuestCondition::FactionReputationAtLeast { faction, minimum } => {
            facts
                .faction_reputation
                .get(faction)
                .copied()
                .unwrap_or_default()
                >= *minimum
        }
        QuestCondition::FactionLeader { faction, group } => {
            facts.faction_leaders.get(faction) == Some(group)
        }
        QuestCondition::CompanionStatus { actor, status } => {
            facts.companions.get(actor) == Some(status)
        }
        QuestCondition::HasMemory {
            actor,
            memory,
            discussed,
        } => {
            let key = (actor.clone(), memory.clone());
            if *discussed {
                facts.discussed_memories.contains(&key)
            } else {
                facts.memories.contains(&key)
            }
        }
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

/// Rejects saved state that names objects absent from the current definition.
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
