use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use storyforge_core::DiceRoll;

/// Maximum number of resolved rolls retained in the visible tray history.
const MAX_ROLL_HISTORY: usize = 64;
const FRAME_DURATION: Duration = Duration::from_millis(80);

/// Transient UI state for the dice tray overlay.
#[derive(Debug, Default)]
pub(crate) struct DiceTray {
    /// Whether the dedicated dice screen is visible.
    pub(crate) open: bool,
    /// Every roll recorded during this save session.
    pub(crate) history: Vec<DiceRoll>,
    /// Current roll animation, if one is still playing.
    animation: Option<DiceAnimation>,
    queue: VecDeque<DiceRoll>,
    /// Scroll position for the retained roll history.
    pub(crate) scroll: u16,
}

#[derive(Debug)]
struct DiceAnimation {
    roll: DiceRoll,
    ticks: u8,
    next_frame: Instant,
}

impl DiceTray {
    /// Records a resolved roll and starts its short reveal animation.
    pub(crate) fn record(&mut self, roll: DiceRoll) {
        self.record_at(roll, Instant::now());
    }

    fn record_at(&mut self, roll: DiceRoll, now: Instant) {
        self.history.push(roll.clone());
        if self.history.len() > MAX_ROLL_HISTORY {
            self.history.remove(0);
        }
        if self.animation.is_some() {
            self.queue.push_back(roll);
        } else {
            self.animation = Some(DiceAnimation {
                roll,
                ticks: 0,
                next_frame: now + FRAME_DURATION,
            });
        }
        self.scroll = 0;
    }

    /// Advances due frames using wall-clock time, independent of game time.
    pub(crate) fn advance(&mut self, now: Instant) -> bool {
        let mut changed = false;
        while let Some(animation) = &mut self.animation {
            if now < animation.next_frame {
                break;
            }
            changed = true;
            let next_frame = animation.next_frame + FRAME_DURATION;
            if animation.ticks >= 7 {
                self.animation = self.queue.pop_front().map(|roll| DiceAnimation {
                    roll,
                    ticks: 0,
                    next_frame,
                });
            } else {
                animation.ticks += 1;
                animation.next_frame = next_frame;
            }
        }
        changed
    }

    /// Returns the next time at which the reveal changes.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.animation
            .as_ref()
            .map(|animation| animation.next_frame)
    }

    /// Completes all reveals while retaining their resolved rolls.
    pub(crate) fn finish(&mut self) {
        self.animation = None;
        self.queue.clear();
    }

    /// Returns the active reveal and its deterministic animation phase.
    #[must_use]
    pub(crate) fn animation(&self) -> Option<(&DiceRoll, u8)> {
        self.animation
            .as_ref()
            .map(|animation| (&animation.roll, animation.ticks))
    }

    /// Moves the retained history toward older rolls.
    pub(crate) fn scroll_up(&mut self) {
        self.scroll = self.scroll.saturating_add(1);
    }

    /// Moves the retained history toward newer rolls.
    pub(crate) fn scroll_down(&mut self) {
        self.scroll = self.scroll.saturating_sub(1);
    }

    /// Restores persisted history without replaying an animation.
    pub(crate) fn restore_history(&mut self, history: Vec<DiceRoll>) {
        self.history = history;
        self.animation = None;
        self.queue.clear();
        if self.history.len() > MAX_ROLL_HISTORY {
            let start = self.history.len() - MAX_ROLL_HISTORY;
            self.history.drain(..start);
        }
        self.scroll = 0;
    }
}

#[cfg(test)]
mod tests {
    use storyforge_core::{DiceGroup, DiceRoll, DiceRollRequest, RollMode, RolledDie};

    use super::{DiceTray, FRAME_DURATION};
    use std::time::Instant;

    fn roll() -> storyforge_core::DiceRoll {
        DiceRoll {
            request: DiceRollRequest {
                label: "test".to_owned(),
                dice: vec![DiceGroup { count: 1, sides: 6 }],
                modifier: 2,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
            dice: vec![RolledDie {
                sides: 6,
                value: 4,
                kept: true,
            }],
            total: 6,
        }
    }

    #[test]
    fn recording_roll_starts_then_finishes_animation() {
        let mut tray = DiceTray::default();
        let start = Instant::now();
        tray.record_at(roll(), start);
        assert!(tray.animation().is_some());
        assert!(!tray.advance(start));
        assert!(tray.advance(start + FRAME_DURATION * 8));
        assert!(tray.animation().is_none());
        assert_eq!(tray.history.len(), 1);
    }

    #[test]
    fn skipping_a_queue_keeps_all_resolved_rolls() {
        let mut tray = DiceTray::default();
        tray.record(roll());
        tray.record(roll());
        tray.finish();
        assert!(tray.deadline().is_none());
        assert_eq!(tray.history.len(), 2);
    }
}
