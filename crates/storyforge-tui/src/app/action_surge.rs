//! TUI activation and save feedback for Fighter Action Surge.

use super::App;
use storyforge_core::{GameCommand, GameEvent};

impl App {
    /// Activates the first available Action Surge feature in the current duel.
    pub(crate) fn dispatch_action_surge(&mut self) {
        let Some((feature_index, _)) = self.engine.action_surge_options().first().copied() else {
            self.creation_message = Some(
                "Action Surge requires an active Fighter turn and an available use.".to_owned(),
            );
            return;
        };
        let events = self
            .engine
            .dispatch_interactive(GameCommand::UseActionSurge { feature_index });
        self.sync_character_from_engine();
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        self.creation_message = events.iter().find_map(|event| match event {
            GameEvent::ActionSurgeUsed {
                current_resource, ..
            } => Some(format!(
                "Action Surge ready. Take one normal action, then one extra non-Magic action; {} use(s) remain.",
                current_resource.current
            )),
            _ => None,
        });
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(error.to_string());
        }
    }
}
