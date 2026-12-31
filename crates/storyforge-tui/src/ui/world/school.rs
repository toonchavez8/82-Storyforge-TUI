//! Timed actions, planner, and cohort screen rendering.

use super::super::{
    App, Constraint, Frame, Layout, Rect, Screen, inspiration_text, planner_text,
    render_actions_panel, render_pane, render_story_panel,
};
use super::cohort_text;

pub(super) fn render_time_action_screen(frame: &mut Frame, area: Rect, app: &App) {
    if app.screen == Screen::Exams
        && let Some(pending) = &app.pending_inspiration
    {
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
    let action_height = match app.screen {
        Screen::Wait => 10,
        _ => 8,
    };
    let [details, actions] =
        Layout::vertical([Constraint::Min(8), Constraint::Length(action_height)]).areas(area);
    render_story_panel(frame, details, app);
    render_actions_panel(frame, actions, app);
}

pub(super) fn render_planner_screen(frame: &mut Frame, area: Rect, app: &App) {
    render_pane(
        frame,
        area,
        "World planner",
        planner_text(app),
        app.theme,
        true,
        app.scroll.story,
    );
}

pub(super) fn render_cohorts_screen(frame: &mut Frame, area: Rect, app: &App) {
    render_pane(
        frame,
        area,
        "Cohort standings",
        cohort_text(app),
        app.theme,
        true,
        app.scroll.story,
    );
}
