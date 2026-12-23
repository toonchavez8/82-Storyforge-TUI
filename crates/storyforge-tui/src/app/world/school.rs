//! School classes and exam workflows.

use super::super::{
    App, ContentId, Focus, GameCommand, GameEvent, InspirationAction, PendingInspiration,
    QuestSchoolCommand, Screen,
};

impl App {
    pub(crate) fn selected_exam(&self) -> Option<&storyforge_core::ExamDefinition> {
        self.engine.exam_definitions().nth(self.exam_selected)
    }

    pub(crate) fn exam_actions(&self) -> Vec<(String, storyforge_core::ExamCommand)> {
        use storyforge_core::ExamCommand;
        let Some(exam) = self.selected_exam() else {
            return Vec::new();
        };
        let Some(progress) = self.engine.state().exams.get(&exam.id) else {
            return exam
                .preparations
                .iter()
                .map(|option| {
                    (
                        format!("Prepare: {} ({:+})", option.title, option.points),
                        ExamCommand::Prepare {
                            exam: exam.id.clone(),
                            option: option.id.clone(),
                        },
                    )
                })
                .collect();
        };
        if progress.result.is_some() {
            return Vec::new();
        }
        let mut actions = vec![(
            "Take independently".to_owned(),
            ExamCommand::Take {
                exam: exam.id.clone(),
                assistance: None,
            },
        )];
        actions.extend(exam.assistance.iter().map(|option| {
            (
                format!("Take with {} ({:+})", option.title, option.points),
                ExamCommand::Take {
                    exam: exam.id.clone(),
                    assistance: Some(option.id.clone()),
                },
            )
        }));
        actions
    }

    pub(in crate::app) fn move_exam(&mut self, direction: isize) {
        self.exam_selected = self
            .exam_selected
            .saturating_add_signed(direction)
            .min(self.engine.exam_definitions().count().saturating_sub(1));
        self.exam_action_selected = 0;
        self.scroll.story = 0;
        self.creation_message = None;
    }

    pub(in crate::app) fn confirm_exam_action(&mut self, foresight: Option<usize>) {
        let Some((_, command)) = self.exam_actions().get(self.exam_action_selected).cloned() else {
            return;
        };
        if foresight.is_none()
            && let Some((roll, dc)) = self.engine.exam_inspiration_preview(&command)
        {
            self.pending_inspiration = Some(PendingInspiration {
                action: InspirationAction::Exam(Box::new(command)),
                roll,
                dc: i16::from(dc),
            });
            return;
        }
        let command = match (command, foresight) {
            (storyforge_core::ExamCommand::Take { exam, assistance }, Some(roll_index)) => {
                storyforge_core::ExamCommand::TakeWithForesight {
                    exam,
                    assistance,
                    roll_index,
                }
            }
            (_, Some(_)) => return,
            (command, None) => command,
        };
        self.finish_exam_command(GameCommand::Exam(Box::new(command)));
    }

    pub(in crate::app) fn finish_exam_command(&mut self, command: GameCommand) {
        let events = self.engine.dispatch_interactive(command);
        self.record_game_rolls(&events);
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        if let Some(GameEvent::ExamChanged(transition)) = events
            .iter()
            .find(|event| matches!(event, GameEvent::ExamChanged(_)))
        {
            self.creation_message = Some(if transition.current.result.is_some() {
                "Exam recorded.".to_owned()
            } else {
                "Preparation recorded.".to_owned()
            });
            self.exam_action_selected = 0;
            self.scroll.story = 0;
            if let Err(error) = self.persist_save() {
                self.creation_message = Some(format!("Exam updated, but saving failed: {error}"));
            }
        }
    }

    pub(in crate::app) fn selected_class_id(&self) -> Option<ContentId> {
        self.engine
            .class_schedule()
            .nth(self.school_selected)
            .map(|session| session.id.clone())
    }

    pub(in crate::app) fn dispatch_class_command(
        &mut self,
        command: QuestSchoolCommand,
        attend: bool,
    ) {
        let events = self
            .engine
            .dispatch_interactive(GameCommand::QuestSchool(Box::new(command)));
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        self.creation_message = None;
        self.sync_character_from_engine();
        if attend {
            self.screen = Screen::Story;
            self.select_focus(Focus::Actions);
        }
        if let Err(error) = self.persist_save() {
            self.creation_message =
                Some(format!("The class updated, but the save failed: {error}"));
        }
    }
}
