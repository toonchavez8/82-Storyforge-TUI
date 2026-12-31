//! Investigation and testimony screen rendering.

use super::super::{
    App, Constraint, Frame, Layout, Rect, foresight_story_hint, inspiration_text, render_pane,
};
use super::secret_journal_text;

pub(super) fn render_investigations_screen(frame: &mut Frame, area: Rect, app: &App) {
    if let Some(pending) = &app.pending_inspiration {
        render_pane(
            frame,
            area,
            "Heroic Inspiration",
            inspiration_text(pending),
            app.theme,
            true,
            0,
        );
        return;
    }
    let [actions, details] =
        Layout::vertical([Constraint::Length(10), Constraint::Min(3)]).areas(area);
    let sources = app.investigation_sources();
    let mut lines = Vec::new();
    for (index, source) in sources
        .iter()
        .enumerate()
        .skip(app.secret_selected.saturating_sub(3))
        .take(4)
    {
        lines.push(format!(
            "{} {}",
            if index == app.secret_selected {
                ">"
            } else {
                " "
            },
            source.label
        ));
    }
    if lines.is_empty() {
        lines.push("No investigations available here.".into());
    }
    lines.push("↑/↓ select  Enter investigate  Esc return".into());
    if sources
        .get(app.secret_selected)
        .is_some_and(|source| app.engine.can_use_investigation_foresight(&source.id))
        && let Some(hint) = foresight_story_hint(app.engine.state(), "this investigation")
    {
        lines.push(hint.trim().to_owned());
    }
    render_pane(
        frame,
        actions,
        "Investigations",
        lines.join("\n"),
        app.theme,
        true,
        0,
    );
    let mut details_text = secret_journal_text(app);
    if let Some(message) = &app.creation_message {
        details_text = format!("{message}\n\n{details_text}");
    }
    render_pane(
        frame,
        details,
        "Recorded testimony",
        details_text,
        app.theme,
        false,
        app.scroll.story,
    );
}
