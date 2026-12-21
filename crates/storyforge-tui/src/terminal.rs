//! Shared terminal lifecycle for interactive application sessions.

/// Runs an interactive session with Ratatui's normal and panic restoration.
pub(crate) fn run<T>(session: impl FnOnce(&mut ratatui::DefaultTerminal) -> T) -> T {
    ratatui::run(session)
}
