//! Terminal lifecycle and animation timing.

use super::{
    App, ArtPlayback, DefaultTerminal, Event, Instant, KeyEventKind, Screen, TextReveal, event, io,
    ui,
};

impl App {
    /// Runs the application's main loop.
    ///
    /// The loop repeatedly:
    ///
    /// 1. Renders the current UI.
    /// 2. Waits for the next terminal event.
    /// 3. Updates the application state.
    ///
    /// The loop exits once `should_quit` becomes `true`.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if Ratatui cannot draw a frame or if Crossterm
    /// fails while reading terminal input.
    pub fn run(mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        let mut dirty = true;
        self.sync_scene_reveal();
        while !self.should_quit {
            if dirty {
                terminal.draw(|frame| {
                    ui::render(frame, &self);
                })?;
                dirty = false;
            }

            let input = if let Some(deadline) = self.animation_deadline() {
                if event::poll(deadline.saturating_duration_since(Instant::now()))? {
                    Some(event::read()?)
                } else {
                    None
                }
            } else {
                Some(event::read()?)
            };
            dirty |= self.advance_animations(Instant::now());
            if let Some(input) = input {
                let skip = matches!(&input, Event::Key(key) if key.kind == KeyEventKind::Press)
                    && self.animation_deadline().is_some();
                if skip {
                    self.finish_animations();
                } else {
                    self.handle_event(&input);
                    self.sync_scene_reveal();
                    if self.settings.reduced_motion || !self.dice_tray.open {
                        self.dice_tray.finish();
                    }
                }
                dirty = true;
            }
        }

        if !self.content_warning_declined && self.recovery_message.is_none() {
            self.persist_save().map_err(io::Error::other)?;
        }
        Ok(())
    }

    pub(in crate::app) fn sync_scene_reveal(&mut self) {
        if self.content_notice.is_some()
            || self.screen != Screen::Story
            || self.engine.state().combat.is_some()
        {
            return;
        }
        let Some(scene) = self.active_scene() else {
            return;
        };
        if self.revealed_scene.as_ref() == Some(&scene.id) {
            return;
        }
        let total = self.scene_body(scene).chars().count();
        let art_timing = self
            .scene_art(scene)
            .and_then(|art| art.animation.as_ref())
            .map(|animation| (animation.frames.len(), animation.loops, animation.frame_ms));
        self.revealed_scene = Some(scene.id.clone());
        self.text_reveal = (!self.settings.instant_text && !self.settings.reduced_motion)
            .then(|| TextReveal::new(total, Instant::now()));
        self.art_frame = art_timing.map(|(frames, _, _)| {
            if self.settings.reduced_motion {
                frames.saturating_sub(1)
            } else {
                0
            }
        });
        self.art_playback = art_timing.and_then(|(frames, loops, ms)| {
            (!self.settings.reduced_motion)
                .then(|| ArtPlayback::new(frames, loops, ms, Instant::now()))
        });
    }

    pub(in crate::app) fn animation_deadline(&self) -> Option<Instant> {
        self.dice_tray
            .deadline()
            .into_iter()
            .chain(self.text_reveal.as_ref().map(TextReveal::deadline))
            .chain(self.art_playback.as_ref().map(ArtPlayback::deadline))
            .min()
    }

    pub(in crate::app) fn advance_animations(&mut self, now: Instant) -> bool {
        let mut changed = self.dice_tray.advance(now);
        if let Some(reveal) = self.text_reveal.as_mut() {
            let previous = reveal.visible();
            let finished = reveal.advance(now);
            changed |= previous != reveal.visible();
            if finished {
                self.text_reveal = None;
            }
        }
        if let Some(playback) = self.art_playback.as_mut() {
            let previous = playback.frame();
            let finished = playback.advance(now);
            self.art_frame = Some(playback.frame());
            changed |= previous != playback.frame() || finished;
            if finished {
                self.art_playback = None;
            }
        }
        changed
    }

    pub(in crate::app) fn finish_animations(&mut self) {
        self.dice_tray.finish();
        self.text_reveal = None;
        if let Some(playback) = self.art_playback.take() {
            self.art_frame = Some(playback.last_frame());
        }
    }
}
