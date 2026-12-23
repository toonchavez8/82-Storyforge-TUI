//! Find goals, activities, routes, and available schedules.

use super::{
    AssignmentStatus, AssignmentUpdate, BTreeMap, BTreeSet, CompanionGoal, CompanionStatus,
    CompanionWorldChanges, CompanionWorldRules, ContentId, DowntimeActivity, DowntimeAssignment,
    DowntimeKind, GameState, GoalStatus, LivingWorldDefinition, RelationshipRules, SceneCondition,
    Weekday, scene_condition_matches_with_relationships,
};

impl CompanionWorldRules {
    pub(super) fn goal(&self, id: &ContentId) -> Option<&CompanionGoal> {
        self.catalog.goals.iter().find(|goal| &goal.id == id)
    }

    pub(super) fn activity(&self, id: &ContentId) -> Option<&DowntimeActivity> {
        self.catalog
            .activities
            .iter()
            .find(|activity| &activity.id == id)
    }

    pub(super) fn minute(game: &GameState) -> Result<u64, String> {
        game.world
            .as_ref()
            .map(|world| world.clock.total_minutes)
            .ok_or_else(|| "a world clock is required".into())
    }

    pub(super) fn arc(game: &GameState) -> Option<ContentId> {
        game.campaign
            .as_ref()
            .map(|campaign| campaign.active_arc.clone())
    }

    pub(super) fn travel_time(&self, from: &ContentId, to: &ContentId) -> Option<u64> {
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

    pub(super) fn schedule_free(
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

    pub(super) fn conditions(
        game: &GameState,
        relationships: &RelationshipRules,
        conditions: &[SceneCondition],
    ) -> bool {
        conditions.iter().all(|condition| {
            scene_condition_matches_with_relationships(game, condition, relationships)
        })
    }

    pub(super) fn location_at(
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

    pub(super) fn assignment_change(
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

    pub(super) fn ranked(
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
}
