//! Advance companion goals and resolve required scenes.

use super::{
    CompanionWorldChanges, CompanionWorldEffect, CompanionWorldRules, ContentId, DowntimeActivity,
    DowntimeAssignment, GameState, GoalChoiceOutcome, GoalProgress, GoalStatus, GoalUpdate,
};

impl CompanionWorldRules {
    pub(super) fn advance_goal(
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

    pub(super) fn goal_progress(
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

    pub(super) fn goal_scene(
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
}
