//! Investigation choices and result handling.

use super::super::{App, GameCommand, GameEvent, InspirationAction, PendingInspiration};

impl App {
    /// Lists investigations available in the current scene.
    pub(crate) fn investigation_sources(&self) -> Vec<&storyforge_core::SecretSource> {
        let rules = &self.engine.social_rules().secrets;
        rules
            .sources()
            .filter(|source| {
                rules
                    .available(
                        self.engine.state(),
                        &self.engine.social_rules().relationships,
                        &source.id,
                    )
                    .is_ok()
            })
            .collect()
    }

    pub(in crate::app) fn confirm_investigation(&mut self, foresight: Option<usize>) {
        let Some(source) = self
            .investigation_sources()
            .get(self.secret_selected)
            .map(|source| source.id.clone())
        else {
            return;
        };
        if foresight.is_none()
            && let Some((roll, dc)) = self.engine.investigation_inspiration_preview(&source)
        {
            self.pending_inspiration = Some(PendingInspiration {
                action: InspirationAction::Investigation(source),
                roll,
                dc: i16::from(dc),
            });
            return;
        }
        let command = match foresight {
            Some(roll_index) => GameCommand::InvestigateSecretWithForesight { source, roll_index },
            None => GameCommand::InvestigateSecret { source },
        };
        self.finish_investigation(command);
    }

    pub(in crate::app) fn finish_investigation(&mut self, command: GameCommand) {
        let events = self.engine.dispatch_interactive(command);
        self.record_game_rolls(&events);
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        self.creation_message = Some("Investigation recorded.".into());
        self.secret_selected = self
            .secret_selected
            .min(self.investigation_sources().len().saturating_sub(1));
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(format!(
                "Investigation recorded, but saving failed: {error}"
            ));
        }
    }
}
