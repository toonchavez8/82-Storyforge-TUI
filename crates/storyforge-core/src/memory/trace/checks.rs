//! Reconstructs the latest active scene check for each authored choice.

use super::MemoryTrace;
use crate::{GameEvent, SceneCheckMemory, WorldClock};

impl MemoryTrace {
    /// Records a check only when a scene choice in the current scene owns it.
    pub(super) fn record_scene_check(&mut self, events: &[GameEvent], event_index: usize) {
        let Some(GameEvent::AbilityCheckRolled {
            ability,
            dc,
            roll,
            modifier,
            total,
            success,
            dice,
        }) = events.get(event_index)
        else {
            return;
        };
        // Opposed stealth stores its complete outcome in a neighboring event and
        // rewrites this generic check's DC and success fields for that outcome.
        if matches!(
            events.get(event_index + 1),
            Some(GameEvent::StealthOpeningResolved { .. })
        ) {
            return;
        }

        // Scene choice events begin the authored action; a scene transition or
        // world replacement ends the interval in which that choice can own a check.
        let choice_id = events[..event_index]
            .iter()
            .rev()
            .take_while(|event| {
                !matches!(
                    event,
                    GameEvent::SceneEntered { .. }
                        | GameEvent::WorldInstalled { .. }
                        | GameEvent::CommandRejected { .. }
                )
            })
            .find_map(|event| match event {
                GameEvent::SceneChoiceResolved { choice_id } => Some(choice_id),
                _ => None,
            });
        let Some(choice_id) = choice_id else {
            return;
        };
        let identity = (self.scene.clone(), choice_id.clone());
        if !self.scene_check_ids.insert(identity) {
            return;
        }
        self.scene_checks.push(SceneCheckMemory {
            scene: self.scene.clone(),
            choice_id: choice_id.clone(),
            ability: *ability,
            dc: *dc,
            roll: *roll,
            modifier: *modifier,
            total: *total,
            success: *success,
            dice: dice.as_deref().cloned(),
            completed_at: WorldClock {
                total_minutes: self.cursor,
            },
        });
    }
}
