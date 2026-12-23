//! Waiting, puzzles, and exploration choices.

use super::super::{
    App, Focus, GameCommand, GameEvent, PuzzleCommand, PuzzleUiAction, Screen, WAIT_DURATIONS,
};

impl App {
    pub(crate) fn selected_wait_minutes(&self) -> u32 {
        if let Some(minutes) = self.wait_custom_minutes {
            return minutes;
        }
        WAIT_DURATIONS
            .get(self.wait_selected)
            .copied()
            .unwrap_or(60)
    }

    pub(in crate::app) fn confirm_wait(&mut self) {
        let events = self.engine.dispatch_interactive(GameCommand::Wait {
            minutes: self.selected_wait_minutes(),
        });
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        self.sync_character_from_engine();
        self.wait_custom_minutes = None;
        self.screen = Screen::Map;
        self.select_focus(Focus::Actions);
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(format!("Time advanced, but the save failed: {error}"));
        }
    }

    pub(crate) fn selected_puzzle(&self) -> Option<&storyforge_core::PuzzleDefinition> {
        self.engine.puzzle_definitions().nth(self.puzzle_selected)
    }

    pub(crate) fn puzzle_actions(&self) -> Vec<(String, PuzzleUiAction)> {
        let Some(puzzle) = self.selected_puzzle() else {
            return Vec::new();
        };
        let Some(progress) = self.engine.state().puzzles.get(&puzzle.id) else {
            return vec![("Start puzzle".to_owned(), PuzzleUiAction::Start)];
        };
        if progress.solved {
            return Vec::new();
        }
        let mut actions = Vec::new();
        let remaining = puzzle.length.saturating_sub(progress.bypassed.len());
        if self.puzzle_draft.len() == remaining {
            actions.push(("Submit answer".to_owned(), PuzzleUiAction::Submit));
        } else {
            actions.extend(puzzle.runes.iter().map(|rune| {
                (
                    if matches!(puzzle.kind, storyforge_core::PuzzleKind::Sequence) {
                        format!("Add {}", rune.title)
                    } else {
                        format!("Choose {}", rune.title)
                    },
                    PuzzleUiAction::AddRune(rune.id.clone()),
                )
            }));
        }
        actions.extend(
            puzzle
                .hints
                .iter()
                .filter(|hint| !progress.revealed_hints.contains(&hint.id))
                .map(|hint| {
                    (
                        format!("Hint: {}", hint.title),
                        PuzzleUiAction::Hint(hint.id.clone()),
                    )
                }),
        );
        if puzzle.bypass_cost.is_some() {
            actions.extend(
                (0..puzzle.length)
                    .filter(|position| !progress.bypassed.contains(position))
                    .map(|position| {
                        (
                            format!("Bypass position {}", position + 1),
                            PuzzleUiAction::Bypass(position),
                        )
                    }),
            );
        }
        if !progress.last_answer.is_empty() {
            actions.push(("Reset submission".to_owned(), PuzzleUiAction::Reset));
        }
        actions
    }

    pub(crate) fn puzzle_action_command(&self, action: &PuzzleUiAction) -> Option<PuzzleCommand> {
        let puzzle = self.selected_puzzle()?.id.clone();
        Some(match action {
            PuzzleUiAction::Start => PuzzleCommand::Start { puzzle },
            PuzzleUiAction::Submit => PuzzleCommand::Submit {
                puzzle,
                answer: self.puzzle_draft.clone(),
            },
            PuzzleUiAction::Hint(hint) => PuzzleCommand::Hint {
                puzzle,
                hint: hint.clone(),
            },
            PuzzleUiAction::Bypass(position) => PuzzleCommand::Bypass {
                puzzle,
                position: *position,
            },
            PuzzleUiAction::Reset => PuzzleCommand::Reset { puzzle },
            PuzzleUiAction::AddRune(_) => return None,
        })
    }

    pub(in crate::app) fn confirm_puzzle_action(&mut self) {
        let Some((_, action)) = self
            .puzzle_actions()
            .get(self.puzzle_action_selected)
            .cloned()
        else {
            return;
        };
        if let PuzzleUiAction::AddRune(rune) = action {
            self.puzzle_draft.push(rune);
            self.puzzle_action_selected = 0;
            self.creation_message = None;
            return;
        }
        let Some(command) = self.puzzle_action_command(&action) else {
            return;
        };
        let events = self
            .engine
            .dispatch_interactive(GameCommand::Puzzle(Box::new(command)));
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        if let Some(GameEvent::PuzzleChanged(transition)) = events.first() {
            self.creation_message = Some(match &transition.command {
                PuzzleCommand::Start { .. } => "Puzzle started.".to_owned(),
                PuzzleCommand::Submit { .. } if transition.current.solved => {
                    "Puzzle solved.".to_owned()
                }
                PuzzleCommand::Submit { .. } => "Incorrect. Pressure increased.".to_owned(),
                PuzzleCommand::Hint { .. } => "Hint revealed.".to_owned(),
                PuzzleCommand::Bypass { .. } => "Position bypassed.".to_owned(),
                PuzzleCommand::Reset { .. } => "Submission reset.".to_owned(),
            });
            self.puzzle_draft.clear();
            self.puzzle_action_selected = 0;
            if let Err(error) = self.persist_save() {
                self.creation_message = Some(format!("Puzzle updated, but saving failed: {error}"));
            }
        }
    }

    pub(in crate::app) fn move_puzzle(&mut self, direction: isize) {
        self.puzzle_selected = self
            .puzzle_selected
            .saturating_add_signed(direction)
            .min(self.engine.puzzle_definitions().count().saturating_sub(1));
        self.puzzle_action_selected = 0;
        self.scroll.story = 0;
        self.puzzle_draft.clear();
        self.creation_message = None;
    }
}
