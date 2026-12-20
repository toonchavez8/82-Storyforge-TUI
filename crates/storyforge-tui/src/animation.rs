//! Presentation timing that never changes the game clock.

use std::time::{Duration, Instant};

const TEXT_FRAME: Duration = Duration::from_millis(30);
const CHARACTERS_PER_FRAME: usize = 3;

#[derive(Debug)]
pub(crate) struct TextReveal {
    total: usize,
    visible: usize,
    next_frame: Instant,
}

/// Timed playback of a bounded sequence of art frames.
#[derive(Debug)]
pub(crate) struct ArtPlayback {
    frame_count: usize,
    remaining_frames: usize,
    frame: usize,
    interval: Duration,
    next_frame: Instant,
}

impl ArtPlayback {
    pub(crate) fn new(frame_count: usize, loops: u8, frame_ms: u64, now: Instant) -> Self {
        let interval = Duration::from_millis(frame_ms);
        Self {
            frame_count,
            remaining_frames: frame_count.saturating_mul(usize::from(loops)),
            frame: 0,
            interval,
            next_frame: now + interval,
        }
    }

    pub(crate) fn frame(&self) -> usize {
        self.frame
    }

    pub(crate) fn last_frame(&self) -> usize {
        self.frame_count.saturating_sub(1)
    }

    pub(crate) fn deadline(&self) -> Instant {
        self.next_frame
    }

    /// Advances due frames and reports whether playback has finished.
    pub(crate) fn advance(&mut self, now: Instant) -> bool {
        while now >= self.next_frame && self.remaining_frames > 0 {
            self.remaining_frames -= 1;
            if self.remaining_frames == 0 {
                self.frame = self.last_frame();
                return true;
            }
            self.frame = (self.frame + 1) % self.frame_count;
            self.next_frame += self.interval;
        }
        self.remaining_frames == 0
    }
}

impl TextReveal {
    pub(crate) fn new(total: usize, now: Instant) -> Self {
        Self {
            total,
            visible: 0,
            next_frame: now + TEXT_FRAME,
        }
    }

    pub(crate) fn visible(&self) -> usize {
        self.visible
    }

    pub(crate) fn deadline(&self) -> Instant {
        self.next_frame
    }

    /// Returns true when the reveal has completed.
    pub(crate) fn advance(&mut self, now: Instant) -> bool {
        while now >= self.next_frame && self.visible < self.total {
            self.visible = self
                .visible
                .saturating_add(CHARACTERS_PER_FRAME)
                .min(self.total);
            self.next_frame += TEXT_FRAME;
        }
        self.visible >= self.total
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::{ArtPlayback, TEXT_FRAME, TextReveal};

    #[test]
    fn reveal_advances_only_at_its_deadline() {
        let now = Instant::now();
        let mut reveal = TextReveal::new(7, now);
        assert!(!reveal.advance(now));
        assert_eq!(reveal.visible(), 0);
        assert!(!reveal.advance(now + TEXT_FRAME));
        assert_eq!(reveal.visible(), 3);
        assert!(reveal.advance(now + TEXT_FRAME * 3));
    }

    #[test]
    fn art_loops_and_holds_the_final_frame() {
        let now = Instant::now();
        let mut art = ArtPlayback::new(3, 2, 90, now);
        assert!(!art.advance(now + std::time::Duration::from_millis(270)));
        assert_eq!(art.frame(), 0);
        assert!(art.advance(now + std::time::Duration::from_millis(540)));
        assert_eq!(art.frame(), 2);
    }
}
