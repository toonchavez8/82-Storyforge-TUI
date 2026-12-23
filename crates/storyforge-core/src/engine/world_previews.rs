//! Expose world, quest, school, and exam previews.

use super::GameEngine;

impl GameEngine {
    /// Lists active quests whose deadlines would be reached by advancing the clock.
    /// The preview leaves the clock, quest progress, and random state unchanged.
    #[must_use]
    pub fn quest_deadlines_crossed_by(&self, minutes: u64) -> Vec<&crate::QuestDefinition> {
        let Some(world) = self.state.world.as_ref() else {
            return Vec::new();
        };
        let now = world.clock.total_minutes;
        let end = now.saturating_add(minutes);
        self.quest_rules
            .iter()
            .filter(|quest| {
                self.state
                    .quests
                    .get(&quest.id)
                    .is_some_and(|progress| progress.state == crate::QuestState::Active)
                    && quest
                        .deadline_minute
                        .is_some_and(|due| now < due && due <= end)
            })
            .collect()
    }

    /// Returns classes in start-time order, with stable identifiers breaking ties.
    pub fn class_schedule(&self) -> impl Iterator<Item = &crate::ClassSessionDefinition> {
        let mut sessions = self.quest_rules.school().iter().collect::<Vec<_>>();
        sessions.sort_by(|left, right| {
            (left.start_minute, &left.id).cmp(&(right.start_minute, &right.id))
        });
        sessions.into_iter()
    }

    /// Iterates the campaign's validated puzzles in stable ID order.
    pub fn puzzle_definitions(&self) -> impl Iterator<Item = &crate::PuzzleDefinition> {
        self.quest_rules.puzzles()
    }

    /// Checks a puzzle action without modifying progress or spending items.
    ///
    /// # Errors
    /// Returns the first unmet requirement for the action.
    pub fn puzzle_preview(&self, command: &crate::PuzzleCommand) -> Result<(), String> {
        crate::puzzle::plan(
            &self.state,
            &self.quest_rules,
            &self.inventory_rules,
            command,
        )
        .map(|_| ())
    }

    /// Iterates the campaign's validated exams in stable ID order.
    pub fn exam_definitions(&self) -> impl Iterator<Item = &crate::ExamDefinition> {
        self.quest_rules.exams()
    }

    /// Checks an exam action without rolling or changing progress.
    ///
    /// # Errors
    /// Returns the first unmet requirement for the action.
    pub fn exam_preview(&self, command: &crate::ExamCommand) -> Result<(), String> {
        crate::exam::validate_action(&self.state, &self.quest_rules, command).map(|_| ())
    }

    /// Returns cohort rankings calculated from the persistent point ledger.
    #[must_use]
    pub fn cohort_standings(&self) -> Vec<crate::CohortStanding> {
        self.quest_rules
            .school()
            .standings(&self.state.cohort_points)
    }
}
