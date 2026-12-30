//! Journal rendering and presentation.

mod auras;
mod memories;
mod reports;
#[cfg(test)]
mod tests;

use super::{
    App, Constraint, Focus, Frame, JournalTab, Layout, Line, Modifier, ObjectiveState, Paragraph,
    QuestState, Rect, Screen, Span, Style, game_event_line, render_dice_tray, render_pane,
    secret_journal_text,
};

pub(super) fn render_journal_screen(frame: &mut Frame, area: Rect, app: &App) {
    let [tabs, body] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
    let categories = app
        .available_journal_tabs()
        .into_iter()
        .map(|tab| {
            if tab == app.journal_tab {
                Span::styled(
                    format!(" [{}] ", tab.title()),
                    Style::default()
                        .fg(app.theme.focus)
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                Span::raw(format!(" {} ", tab.title()))
            }
        })
        .collect::<Vec<_>>();
    frame.render_widget(
        Paragraph::new(Line::from(categories))
            .style(Style::default().fg(app.theme.text).bg(app.theme.background)),
        tabs,
    );
    render_pane(
        frame,
        body,
        "Journal",
        journal_text(app),
        app.theme,
        true,
        app.scroll.story,
    );
}

pub(super) use memories::memory_journal;

pub(super) fn journal_text(app: &App) -> String {
    if app.journal_tab == JournalTab::Memories {
        return memory_journal(app);
    }
    if app.journal_tab == JournalTab::Secrets {
        return secret_journal_text(app);
    }
    let mut entries = Vec::new();
    for (quest, progress) in app.tracked_quests() {
        if !app.journal_tab.shows(quest.category, progress.state) {
            continue;
        }
        let state = match progress.state {
            QuestState::Hidden => continue,
            QuestState::Active => "Active",
            QuestState::Completed => "Completed",
            QuestState::Failed => "Failed",
            QuestState::Abandoned => "Abandoned",
        };
        let mut lines = vec![
            format!("{} [{}]", quest.title, state),
            quest.summary.clone(),
        ];
        if let Some(region) = &quest.region {
            lines.push(format!("Region: {region}"));
        }
        if let Some(due) = quest.deadline_minute {
            lines.push(format!("Due: {}", quest_clock_display(due)));
            if progress.state == QuestState::Active
                && let Some(world) = &app.engine.state().world
            {
                lines.push(format!(
                    "Time remaining: {}",
                    quest_time_remaining(due.saturating_sub(world.clock.total_minutes))
                ));
            }
        }
        if let Some(minute) = progress.last_updated_minute {
            lines.push(format!("Last update: {}", quest_clock_display(minute)));
        }
        for objective in &quest.objectives {
            let state = match progress.objectives.get(&objective.id) {
                None | Some(ObjectiveState::Locked) => continue,
                Some(ObjectiveState::Active) => "Open",
                Some(ObjectiveState::Completed) => "Done",
                Some(ObjectiveState::Failed) => "Failed",
                Some(ObjectiveState::Abandoned) => "Abandoned",
            };
            let optional = if objective.optional {
                " (optional)"
            } else {
                ""
            };
            lines.push(format!("- [{state}] {}{optional}", objective.text));
        }
        entries.push(lines.join("\n"));
    }
    if entries.is_empty() {
        "No quests in this category.".to_owned()
    } else {
        entries.join("\n\n")
    }
}

pub(super) fn quest_clock_display(minute: u64) -> String {
    let clock = storyforge_core::WorldClock {
        total_minutes: minute,
    };
    let time = clock.minute_of_day();
    format!("Day {} at {:02}:{:02}", clock.day(), time / 60, time % 60)
}

pub(super) fn quest_time_remaining(minutes: u64) -> String {
    let mut parts = Vec::new();
    for (value, unit) in [
        (minutes / 1_440, "day"),
        (minutes % 1_440 / 60, "hour"),
        (minutes % 60, "minute"),
    ] {
        if value > 0 {
            parts.push(format!(
                "{value} {unit}{}",
                if value == 1 { "" } else { "s" }
            ));
        }
    }
    if parts.is_empty() {
        "0 minutes".to_owned()
    } else {
        parts.join(", ")
    }
}

pub(super) fn quest_deadline_warnings(app: &App, minutes: u64) -> Vec<String> {
    app.engine
        .quest_deadlines_crossed_by(minutes)
        .into_iter()
        .map(|quest| {
            format!(
                "Warning: {} is due {}.",
                quest.title,
                quest_clock_display(
                    quest
                        .deadline_minute
                        .expect("preview includes timed quests")
                )
            )
        })
        .collect()
}

/// Quest tracker pane.
pub(super) fn render_quest_panel(frame: &mut Frame, area: Rect, app: &App) {
    if app.dice_tray.open {
        render_dice_tray(frame, area, app);
        return;
    }
    let theme = app.theme;
    let focused = app.focus == Focus::Quest;
    let text = if app.screen == Screen::Creation {
        let problems = app.creation.problems();
        let mut lines = vec![format!("\n{} steps left", problems.len())];
        lines.extend(
            problems
                .into_iter()
                .map(|problem| format!("- {}", problem.message)),
        );
        lines.join("\n")
    } else {
        let mut titles = app
            .tracked_quests()
            .filter(|(_, progress)| progress.state == QuestState::Active)
            .map(|(quest, _)| format!("- {}", quest.title))
            .peekable();
        if titles.peek().is_none() {
            "No active quests".to_owned()
        } else {
            titles.collect::<Vec<_>>().join("\n")
        }
    };
    render_pane(
        frame,
        area,
        "Quests",
        text,
        theme,
        focused,
        app.scroll.quest,
    );
}

/// Recent event log pane.
pub(super) fn render_log_panel(frame: &mut Frame, area: Rect, app: &App) {
    let theme = app.theme;
    let focused = app.focus == Focus::Log;
    let text = if app.screen == Screen::Creation {
        app.creation_log.join("\n")
    } else if app.screen == Screen::Story {
        let condition_definitions = app.campaign.as_ref().map_or(&[][..], |campaign| {
            campaign.ruleset.catalog.conditions.as_slice()
        });
        let lines = app
            .engine
            .state()
            .event_log
            .iter()
            .rev()
            .map(|event| game_event_line(event, condition_definitions))
            .filter(|line| !line.is_empty())
            .take(8)
            .collect::<Vec<_>>();
        if lines.is_empty() {
            "\nStoryforge is awake.".to_owned()
        } else {
            lines.into_iter().rev().collect::<Vec<_>>().join("\n")
        }
    } else {
        "\nStoryforge is awake.".to_owned()
    };
    render_pane(frame, area, "Log", text, theme, focused, app.scroll.log);
}
