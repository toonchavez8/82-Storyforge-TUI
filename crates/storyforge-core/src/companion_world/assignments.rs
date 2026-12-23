//! Resolve downtime assignments and recalls.

use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::{
    AssignmentStatus, AssignmentUpdate, CompanionStatus, CompanionWorldChanges,
    CompanionWorldEffect, CompanionWorldRules, DowntimeAssignment, DowntimeSummary, GameState,
    RelationshipRules, SummaryUpdate,
};

impl CompanionWorldRules {
    pub(super) fn assignment_finish(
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

    pub(super) fn recall(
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
}
