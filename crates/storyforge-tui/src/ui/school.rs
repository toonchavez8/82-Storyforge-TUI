//! School rendering and presentation.

use super::{
    App, ContentId, ability_title, foresight_story_hint, quest_clock_display,
    quest_deadline_warnings, quest_time_remaining,
};

pub(super) fn class_status_title(status: storyforge_core::ClassStatus) -> &'static str {
    use storyforge_core::ClassStatus;
    match status {
        ClassStatus::Invited => "Invited",
        ClassStatus::Attended => "Attended",
        ClassStatus::Late => "Late",
        ClassStatus::Skipped => "Skipped",
        ClassStatus::Excused => "Excused",
        ClassStatus::Missed => "Missed",
    }
}

pub(super) fn resource_details(app: &App) -> String {
    let Some(node) = app.resources_here().get(app.resource_selected).copied() else {
        return "No gatherable resources are available here.".into();
    };
    let stock = node.stock(app.engine.state());
    let mut lines = vec![
        node.title.clone(),
        format!("Item: {}", node.item),
        format!("Available: {}/{}", stock.remaining, node.capacity),
        format!("Gather per action: {}", node.harvest_quantity),
    ];
    if let Some(message) = &app.creation_message {
        lines.push(message.clone());
    }
    lines.join("\n")
}

pub(super) fn resource_actions(app: &App) -> String {
    let mut lines = Vec::new();
    for (index, node) in app.resources_here().iter().enumerate() {
        let marker = if index == app.resource_selected {
            ">"
        } else {
            " "
        };
        lines.push(format!("{marker} {}", node.title));
    }
    lines.push("[Up/Down] Choose  [Enter] Gather  [Esc] Return".into());
    lines.join("\n")
}

pub(super) fn render_school_details(app: &App) -> String {
    let Some(session) = app.engine.class_schedule().nth(app.school_selected) else {
        return "No classes are scheduled for this campaign.".to_owned();
    };
    let status = app
        .engine
        .state()
        .class_sessions
        .get(&session.id)
        .map_or("Upcoming", |progress| class_status_title(progress.status));
    let mut lines = vec![
        format!("Course: {}", session.title),
        format!("Status: {status}"),
        format!("Starts: {}", quest_clock_display(session.start_minute)),
        format!("Ends: {}", quest_clock_display(session.end_minute())),
        format!(
            "Attend before: {}",
            quest_clock_display(session.attendance_cutoff())
        ),
        format!("Location: {}", app.location_title(&session.location)),
    ];
    for award in &session.training_awards {
        if let Some(subject) = app.engine.training_subject(&award.subject) {
            let progress = app.engine.state().training.get(&award.subject);
            let points = progress.map_or(0, |value| value.points);
            let status = if progress.is_some_and(|value| value.learned) {
                if subject.carry_excess {
                    format!("learned, {points} excess")
                } else {
                    "learned".to_owned()
                }
            } else {
                format!("{points}/{}", subject.threshold)
            };
            lines.push(format!(
                "{}: {status} (+{} practice)",
                subject.title, award.points
            ));
        }
    }
    if let Some(message) = &app.creation_message {
        lines.push(message.clone());
    }
    lines.join("\n")
}

/// Shows discovered activities and schedules using the shared world clock.
pub(super) fn planner_text(app: &App) -> String {
    let (Some(campaign), Some(world)) = (&app.campaign, &app.engine.state().world) else {
        return "No world planner is available for this campaign.".into();
    };
    let state = app.engine.state();
    let mut lines = vec![format!("World planner — {}", world.clock.display())];
    if let Some(cycle) = world.lunar_cycle
        && let Some(night) = cycle.full_moon_night(world.clock)
    {
        let label = if cycle.is_full_moon_night(world.clock) {
            "Full-moon night"
        } else {
            "Next full-moon night"
        };
        lines.push(format!(
            "{label} — {} to {}",
            night.begins.display(),
            night.ends.display()
        ));
    }
    if let Ok(occurrences) = campaign.living_world.upcoming(world.clock, 7 * 1440) {
        for occurrence in occurrences {
            if let Some(activity) =
                campaign.living_world.calendar.iter().find(|activity| {
                    activity.id == occurrence.definition && activity.is_known(state)
                })
            {
                lines.push(format!(
                    "{}  {}  ({})",
                    storyforge_core::WorldClock {
                        total_minutes: occurrence.begins
                    }
                    .display(),
                    activity.title,
                    app.location_title(&activity.location)
                ));
            }
        }
    }
    lines.push(String::new());
    for schedule in campaign
        .living_world
        .schedules
        .iter()
        .filter(|entry| entry.is_known(state))
    {
        let name = campaign
            .relationships
            .actors
            .iter()
            .find(|actor| actor.id == schedule.actor)
            .map_or_else(|| schedule.actor.to_string(), |actor| actor.name.clone());
        let override_ = state.living_world.overrides.get(&schedule.actor);
        let location =
            storyforge_core::simulation::resolve_npc_location(schedule, override_, state);
        lines.push(format!("{name} — now at {}", app.location_title(&location)));
        if let Some((clock, next)) = storyforge_core::simulation::next_npc_location_change(
            schedule,
            override_,
            state,
            world.clock,
        ) {
            lines.push(format!(
                "  Next {} at {}",
                app.location_title(&next),
                clock.display()
            ));
        }
    }
    lines.push("[Esc] Return".into());
    lines.join("\n")
}

pub(super) fn render_school_actions(app: &App) -> String {
    let mut lines = vec![String::new()];
    for (index, session) in app.engine.class_schedule().enumerate() {
        let marker = if index == app.school_selected {
            ">"
        } else {
            " "
        };
        let status = app
            .engine
            .state()
            .class_sessions
            .get(&session.id)
            .map_or("Upcoming", |progress| class_status_title(progress.status));
        lines.push(format!("{marker} {} [{status}]", session.title));
    }
    lines.extend([
        String::new(),
        "[Enter] Attend  [x] Skip  [e] Excuse".to_owned(),
    ]);
    lines.join("\n")
}

pub(super) fn render_exam_details(app: &App) -> String {
    let Some(exam) = app.selected_exam() else {
        return "No exams are configured for this campaign.".to_owned();
    };
    let mut lines = vec![
        format!(
            "{}  ({}/{})",
            exam.title,
            app.exam_selected + 1,
            app.engine.exam_definitions().count()
        ),
        format!("Location: {}", app.location_title(&exam.location)),
        format!(
            "Final available: {}  Pass: {} points",
            quest_clock_display(exam.available_at),
            exam.passing_score
        ),
    ];
    if let Some(progress) = app.engine.state().exams.get(&exam.id) {
        let preparation = exam
            .preparations
            .iter()
            .find(|option| option.id == progress.preparation)
            .map_or(progress.preparation.as_str(), |option| {
                option.title.as_str()
            });
        lines.push(format!("Preparation: {preparation}"));
        if let Some(result) = &progress.result {
            let score = &result.score;
            lines.extend([
                format!(
                    "{}  Score: {}",
                    if score.passed { "Passed" } else { "Failed" },
                    score.total
                ),
                format!(
                    "Attendance {}  Notes {}  Preparation {}",
                    score.attendance, score.notes, score.preparation
                ),
                format!(
                    "Final check {}  Assistance {}",
                    score.check, score.assistance
                ),
                format!(
                    "Check: {} vs {} ({})",
                    result.check.total,
                    result.check.dc,
                    if result.check.success {
                        "success"
                    } else {
                        "failure"
                    }
                ),
            ]);
        }
    } else {
        lines.push("Choose one preparation before taking the exam.".to_owned());
    }
    if app
        .engine
        .state()
        .exams
        .get(&exam.id)
        .is_none_or(|progress| progress.result.is_none())
    {
        lines.extend(exam_learning_lines(app, exam));
    }
    lines.push(format!(
        "Final check: {} DC {}",
        ability_title(exam.check.ability),
        exam.check.dc
    ));
    if let Some((_, command)) = app.exam_actions().get(app.exam_action_selected) {
        let selected = match command {
            storyforge_core::ExamCommand::Prepare { option, .. } => {
                exam.preparations.iter().find(|entry| &entry.id == option)
            }
            storyforge_core::ExamCommand::Take { assistance, .. }
            | storyforge_core::ExamCommand::TakeWithForesight { assistance, .. } => assistance
                .as_ref()
                .and_then(|id| exam.assistance.iter().find(|entry| &entry.id == id)),
        };
        if let Some(text) = selected.and_then(|option| option.consequence_text.as_ref()) {
            lines.insert(3, text.clone());
        }
        if let Err(reason) = app.engine.exam_preview(command) {
            lines.push(reason);
        }
    }
    if let Some(message) = &app.creation_message {
        lines.push(message.clone());
    }
    lines.join("\n")
}

pub(super) fn exam_learning_lines(
    app: &App,
    exam: &storyforge_core::ExamDefinition,
) -> Vec<String> {
    let mut lines = Vec::new();
    for entry in &exam.attendance {
        let attended = app
            .engine
            .state()
            .class_sessions
            .get(&entry.session)
            .is_some_and(|progress| {
                matches!(
                    progress.status,
                    storyforge_core::ClassStatus::Attended | storyforge_core::ClassStatus::Late
                )
            });
        lines.push(format!(
            "Attendance {}: {} / {}",
            entry.session,
            if attended { entry.points } else { 0 },
            entry.points
        ));
    }
    for note in &exam.notes {
        let learned = app.engine.state().flags.get(&note.flag) == Some(&1);
        lines.push(format!(
            "{}: {} / {}",
            note.title,
            if learned { note.points } else { 0 },
            note.points
        ));
    }
    lines
}

pub(super) fn render_exam_actions(app: &App) -> String {
    let actions = app.exam_actions();
    if actions.is_empty() {
        return "No actions available.".to_owned();
    }
    let mut text = actions
        .iter()
        .enumerate()
        .skip(app.exam_action_selected.saturating_sub(4))
        .take(6)
        .map(|(index, (title, _))| {
            format!(
                "{} {title}",
                if index == app.exam_action_selected {
                    ">"
                } else {
                    " "
                }
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    if let Some((_, command)) = actions.get(app.exam_action_selected)
        && app.engine.can_use_exam_foresight(command)
        && let Some(hint) = foresight_story_hint(app.engine.state(), "this exam check")
    {
        text.push_str(&hint);
    }
    text
}

pub(super) fn render_puzzle_details(app: &App) -> String {
    let Some(puzzle) = app.selected_puzzle() else {
        return "No puzzles are configured for this campaign.".to_owned();
    };
    let mut lines = vec![
        format!(
            "{}  ({}/{})",
            puzzle.title,
            app.puzzle_selected + 1,
            app.engine.puzzle_definitions().count()
        ),
        puzzle.description.clone(),
        format!("Location: {}", app.location_title(&puzzle.location)),
    ];
    if let Some(progress) = app.engine.state().puzzles.get(&puzzle.id) {
        lines.push(format!(
            "{}  Attempts: {}  Pressure: {}",
            if progress.solved { "Solved" } else { "Active" },
            progress.attempts,
            app.engine
                .state()
                .flags
                .get(&puzzle.pressure_flag)
                .copied()
                .unwrap_or(0)
        ));
        let rune_title = |id: &ContentId| {
            puzzle
                .runes
                .iter()
                .find(|rune| &rune.id == id)
                .map_or_else(|| id.to_string(), |rune| rune.title.clone())
        };
        let answer = if progress.solved {
            &progress.solution
        } else {
            &app.puzzle_draft
        };
        lines.push(format!(
            "Answer: {}",
            answer
                .iter()
                .map(rune_title)
                .collect::<Vec<_>>()
                .join(" → ")
        ));
        if !progress.solved
            && let Some(position) = (0..puzzle.length)
                .filter(|position| !progress.bypassed.contains(position))
                .nth(app.puzzle_draft.len())
            && let Some(prompt) = puzzle.prompt_at(position)
        {
            lines.push(format!("Position {}: {prompt}", position + 1));
        }
        for position in &progress.bypassed {
            if let Some(rune) = progress.solution.get(*position) {
                lines.push(format!(
                    "Position {} bypassed with {}",
                    position + 1,
                    rune_title(rune)
                ));
            }
        }
        for hint in puzzle
            .hints
            .iter()
            .filter(|hint| progress.revealed_hints.contains(&hint.id))
        {
            let position = hint
                .position
                .and_then(|index| progress.solution.get(index).map(|rune| (index, rune)));
            let suffix = position.map_or_else(String::new, |(index, rune)| {
                format!(" Position {} is {}.", index + 1, rune_title(rune))
            });
            lines.push(format!("{}{}", hint.text, suffix));
        }
    } else {
        lines.push("Start to open the puzzle.".to_owned());
    }
    lines.extend(puzzle.clue_texts());
    if let Some((_, action)) = app.puzzle_actions().get(app.puzzle_action_selected)
        && let Some(command) = app.puzzle_action_command(action)
        && let Err(reason) = app.engine.puzzle_preview(&command)
    {
        lines.push(reason);
    }
    if let Some(message) = &app.creation_message {
        lines.push(message.clone());
    }
    lines.join("\n")
}

pub(super) fn render_puzzle_actions(app: &App) -> String {
    let actions = app.puzzle_actions();
    if actions.is_empty() {
        return "No actions available.".to_owned();
    }
    let start = app.puzzle_action_selected.saturating_sub(4);
    actions
        .iter()
        .enumerate()
        .skip(start)
        .take(6)
        .map(|(index, (title, _))| {
            format!(
                "{} {title}",
                if index == app.puzzle_action_selected {
                    ">"
                } else {
                    " "
                }
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn render_wait_details(app: &App) -> String {
    let Some(world) = app.engine.state().world.as_ref() else {
        return "The world clock is unavailable.".to_owned();
    };
    let minutes = app.selected_wait_minutes();
    let mut lines = vec![
        format!(
            "Current time: {}",
            quest_clock_display(world.clock.total_minutes)
        ),
        format!(
            "After waiting: {}",
            quest_clock_display(world.clock.total_minutes.saturating_add(u64::from(minutes)))
        ),
    ];
    lines.extend(quest_deadline_warnings(app, u64::from(minutes)));
    if let Some(message) = &app.creation_message {
        lines.push(message.clone());
    }
    lines.join("\n")
}

pub(super) fn render_wait_actions(app: &App) -> String {
    if let Some(minutes) = app.wait_custom_minutes {
        return format!(
            "\nWait {}\n[Enter] Wait  [Esc] Cancel",
            quest_time_remaining(u64::from(minutes))
        );
    }
    let mut lines = vec![String::new()];
    for (index, minutes) in crate::app::WAIT_DURATIONS.iter().enumerate() {
        let marker = if index == app.wait_selected { ">" } else { " " };
        lines.push(format!(
            "{marker} {}",
            quest_time_remaining(u64::from(*minutes))
        ));
    }
    lines.push("[Enter] Wait  [Esc] Cancel".to_owned());
    lines.join("\n")
}
