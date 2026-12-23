//! Plan deterministic companion-world commands.

use super::{
    AssignmentStatus, AssignmentUpdate, BTreeSet, CompanionControl, CompanionStatus,
    CompanionWorldChanges, CompanionWorldCommand, CompanionWorldEvent, CompanionWorldRules,
    ContentId, GameState, GoalArcOutcome, GoalProgress, GoalStatus, GoalUpdate, RelationshipRules,
    SummaryUpdate,
};

impl CompanionWorldRules {
    pub(super) fn deadline(&self, id: &ContentId, progress: &GoalProgress) -> Option<u64> {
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

    pub(super) fn event_time(
        &self,
        game: &GameState,
        command: &CompanionWorldCommand,
    ) -> Result<u64, String> {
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
    pub(super) fn plan_at(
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
}
