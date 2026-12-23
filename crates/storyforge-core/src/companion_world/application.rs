//! Apply validated changes and resolve due activities.

use super::{
    AssignmentStatus, CompanionWorldChanges, CompanionWorldCommand, CompanionWorldEffect,
    CompanionWorldEvent, CompanionWorldRules, DowntimeAssignment, GameState, GoalStatus,
    RelationshipRules, Weekday,
};

impl CompanionWorldRules {
    pub(super) fn arrival_override(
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

    pub(super) fn apply_changes(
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

    pub(super) fn apply_effects(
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
