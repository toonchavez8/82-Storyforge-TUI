//! Journal rendering and presentation.

use super::{
    App, Constraint, ContentId, Focus, Frame, JournalTab, Layout, Line, Modifier, ObjectiveState,
    Paragraph, QuestState, Rect, Screen, Span, Style, game_event_line, render_dice_tray,
    render_pane, secret_journal_text,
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

pub(super) fn memory_journal(app: &App) -> String {
    let Some(campaign) = &app.campaign else {
        return "No memories recorded.".to_owned();
    };
    let memories = storyforge_core::recent_memories(app.engine.state(), &campaign.ruleset.catalog);
    let mut entries = memories
        .scenes
        .into_iter()
        .filter_map(|memory| scene_memory_entry(app, &memory))
        .collect::<Vec<_>>();
    entries.extend(
        memories
            .observations
            .into_iter()
            .filter_map(|memory| observation_memory_entry(app, &memory)),
    );
    entries.extend(memories.reports.into_iter().filter_map(|memory| {
        let text = campaign
            .living_world
            .rumors
            .text(&memory.rumor, &memory.variant)?;
        let speaker = app
            .engine
            .relationship_rules()
            .actor(&memory.speaker)
            .map_or(memory.speaker.as_str(), |actor| actor.name.as_str());
        Some((
            memory.last_heard.total_minutes,
            format!(
                "Heard from {speaker} [{}]\n{text}",
                memory.last_heard.display()
            ),
        ))
    }));
    entries.extend(memories.ciphers.into_iter().map(|memory| {
        (
            memory.learned_at.total_minutes,
            format!(
                "Read {} [{}]\n{}",
                memory.title,
                memory.learned_at.display(),
                memory.text
            ),
        )
    }));
    entries.extend(
        memories
            .testimonies
            .into_iter()
            .map(|memory| testimony_memory_entry(app, memory)),
    );
    entries.extend(
        memories
            .recipes
            .into_iter()
            .filter_map(|memory| recipe_memory_entry(app, &memory)),
    );
    entries.extend(
        memories
            .puzzle_hints
            .into_iter()
            .filter_map(|memory| puzzle_hint_memory_entry(app, &memory)),
    );
    entries.extend(
        memories
            .exams
            .into_iter()
            .filter_map(|memory| exam_memory_entry(app, &memory)),
    );
    entries.extend(
        memories
            .classes
            .into_iter()
            .filter_map(|memory| class_memory_entry(app, &memory)),
    );
    entries.extend(
        memories
            .quests
            .iter()
            .filter_map(|memory| quest_memory_entry(app, memory)),
    );
    entries.extend(memories.travel_events.iter().map(travel_memory_entry));
    entries.extend(
        memories
            .magic_items
            .into_iter()
            .filter_map(|memory| magic_item_memory_entry(app, &memory)),
    );
    entries.sort_by_key(|(minute, _)| std::cmp::Reverse(*minute));
    if entries.is_empty() {
        "No memories recorded.".to_owned()
    } else {
        entries
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}

pub(super) fn observation_memory_entry(
    app: &App,
    memory: &storyforge_core::ObservationMemory,
) -> Option<(u64, String)> {
    let scene = app.campaign.as_ref()?.scene(&memory.observation.scene)?;
    if app.settings.preference(&scene.content_tags) == crate::accessibility::ContentPreference::Skip
        && scene.skip_choice.is_some()
    {
        return None;
    }
    Some((
        memory.observed_at.total_minutes,
        format!(
            "Observation · {} [{}]\n{}",
            scene.title,
            memory.observed_at.display(),
            super::visual_observation_text(&memory.observation)
        ),
    ))
}

pub(super) fn quest_memory_entry(
    app: &App,
    memory: &storyforge_core::QuestMemory,
) -> Option<(u64, String)> {
    let quest = app
        .campaign
        .as_ref()?
        .quests
        .quests
        .iter()
        .find(|quest| quest.id == memory.quest)?;
    let text = match &memory.change {
        storyforge_core::QuestMemoryChange::Quest(state) => {
            let status = match state {
                QuestState::Hidden => return None,
                QuestState::Active => "Active",
                QuestState::Completed => "Completed",
                QuestState::Failed => "Failed",
                QuestState::Abandoned => "Abandoned",
            };
            format!(
                "Quest · {} [{status}] [{}]\n{}",
                quest.title,
                memory.learned_at.display(),
                quest.summary
            )
        }
        storyforge_core::QuestMemoryChange::Objective { id, state } => {
            let objective = quest
                .objectives
                .iter()
                .find(|objective| &objective.id == id)?;
            let status = match state {
                ObjectiveState::Locked => return None,
                ObjectiveState::Active => "Open",
                ObjectiveState::Completed => "Done",
                ObjectiveState::Failed => "Failed",
                ObjectiveState::Abandoned => "Abandoned",
            };
            format!(
                "{} · {status} [{}]\n{}",
                quest.title,
                memory.learned_at.display(),
                objective.text
            )
        }
    };
    Some((memory.learned_at.total_minutes, text))
}

pub(super) fn scene_memory_entry(
    app: &App,
    memory: &storyforge_core::SceneMemory,
) -> Option<(u64, String)> {
    let scene = app.campaign.as_ref()?.scene(&memory.scene)?;
    if app.settings.preference(&scene.content_tags) == crate::accessibility::ContentPreference::Skip
        && scene.skip_choice.is_some()
    {
        return None;
    }
    Some((
        memory.last_seen.total_minutes,
        format!(
            "{} [{}]\n{}",
            scene.title,
            memory.last_seen.display(),
            app.scene_body(scene)
        ),
    ))
}

pub(super) fn class_memory_entry(
    app: &App,
    memory: &storyforge_core::ClassMemory,
) -> Option<(u64, String)> {
    let session = app
        .engine
        .class_schedule()
        .find(|session| session.id == memory.session)?;
    let attendance = if memory.status == storyforge_core::ClassStatus::Late {
        "Attended late"
    } else {
        "Attended"
    };
    let mut lines = vec![format!(
        "{attendance} {} [{}]",
        session.title,
        memory.completed_at.display()
    )];
    let campaign = app.campaign.as_ref()?;
    let standings = app.engine.cohort_standings();
    for point in &memory.points {
        let Some(cohort) = standings
            .iter()
            .find(|standing| standing.cohort == point.cohort)
        else {
            continue;
        };
        lines.push(format!(
            "{} {:+} points · {}",
            cohort.title, point.amount, point.reason
        ));
    }
    for change in &memory.training {
        let Some(subject) = app.engine.training_subject(&change.subject) else {
            continue;
        };
        if change.current.learned {
            if change.learned_feature.as_ref() != Some(&subject.feature) {
                continue;
            }
            let Some(feature) = campaign
                .ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id == subject.feature)
            else {
                continue;
            };
            lines.push(format!("{} · Learned {}", subject.title, feature.title));
        } else {
            lines.push(format!(
                "{} · {}/{} points",
                subject.title, change.current.points, subject.threshold
            ));
        }
    }
    Some((memory.completed_at.total_minutes, lines.join("\n")))
}

pub(super) fn travel_memory_entry(memory: &storyforge_core::TravelEventMemory) -> (u64, String) {
    (
        memory.observed_at.total_minutes,
        format!(
            "Travel event {} [{}]\n{}",
            memory.title,
            memory.observed_at.display(),
            memory.description
        ),
    )
}

pub(super) fn magic_item_memory_entry(
    app: &App,
    memory: &storyforge_core::MagicItemMemory,
) -> Option<(u64, String)> {
    let catalog = &app.campaign.as_ref()?.ruleset.catalog;
    let profile = catalog
        .magic_item_identifications
        .iter()
        .find(|profile| profile.item == memory.definition)?;
    let title = catalog
        .items
        .iter()
        .find(|item| item.id == memory.definition)?
        .title
        .as_str();
    let spell_title = |id: &ContentId| {
        catalog
            .spells
            .iter()
            .find(|spell| &spell.id == id)
            .map_or_else(|| id.to_string(), |spell| spell.title.clone())
    };
    let mut lines = vec![format!(
        "Identified {title} [{}]",
        memory.identified_at.display()
    )];
    lines.extend(profile.properties.iter().cloned());
    lines.push(format!("Usage: {}", profile.usage));
    if let Some(spell) = &profile.created_by {
        lines.push(format!("Created by: {}", spell_title(spell)));
    }
    if !profile.affecting_spells.is_empty() {
        lines.push(format!(
            "Affecting spells: {}",
            profile
                .affecting_spells
                .iter()
                .map(spell_title)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    Some((memory.identified_at.total_minutes, lines.join("\n")))
}

pub(super) fn testimony_memory_entry(
    app: &App,
    memory: storyforge_core::TestimonyMemory,
) -> (u64, String) {
    let entry = memory.entry;
    let title = app
        .engine
        .social_rules()
        .secrets
        .definition(&entry.secret)
        .map_or(entry.secret.as_str(), |secret| secret.title.as_str());
    let speaker = app
        .engine
        .relationship_rules()
        .actor(&entry.actor)
        .map_or(entry.actor.as_str(), |actor| actor.name.as_str());
    (
        memory.learned_at.total_minutes,
        format!(
            "{title} · {speaker} · {:?} [{}]\n{}",
            entry.confidence,
            memory.learned_at.display(),
            entry.testimony,
        ),
    )
}

pub(super) fn exam_memory_entry(
    app: &App,
    memory: &storyforge_core::ExamMemory,
) -> Option<(u64, String)> {
    let exam = app
        .engine
        .exam_definitions()
        .find(|exam| exam.id == memory.exam)?;
    let preparation = exam
        .preparations
        .iter()
        .find(|option| option.id == memory.preparation)?;
    let result = &memory.result;
    let assistance = result.assistance.as_ref().and_then(|id| {
        exam.assistance
            .iter()
            .find(|option| &option.id == id)
            .map(|option| option.title.as_str())
    });
    let outcome = if result.score.passed {
        "Passed"
    } else {
        "Failed"
    };
    let mut text = format!(
        "Exam result · {} [{}]\n{outcome} · Score {}/{} · Check {} vs DC {}\nPreparation: {}",
        exam.title,
        memory.learned_at.display(),
        result.score.total,
        exam.passing_score,
        result.check.total,
        result.check.dc,
        preparation.title,
    );
    if let Some(assistance) = assistance {
        text.push_str("\nAssistance: ");
        text.push_str(assistance);
    }
    Some((memory.learned_at.total_minutes, text))
}

pub(super) fn puzzle_hint_memory_entry(
    app: &App,
    memory: &storyforge_core::PuzzleHintMemory,
) -> Option<(u64, String)> {
    let campaign = app.campaign.as_ref()?;
    let puzzle = campaign
        .puzzles
        .puzzles
        .iter()
        .find(|puzzle| puzzle.id == memory.puzzle)?;
    let hint = puzzle.hints.iter().find(|hint| hint.id == memory.hint)?;
    Some((
        memory.learned_at.total_minutes,
        format!(
            "Revealed hint · {} · {} [{}]\n{}",
            puzzle.title,
            hint.title,
            memory.learned_at.display(),
            hint.text
        ),
    ))
}

pub(super) fn recipe_memory_entry(
    app: &App,
    memory: &storyforge_core::RecipeMemory,
) -> Option<(u64, String)> {
    let campaign = app.campaign.as_ref()?;
    let item_title = |id: &storyforge_core::ContentId| {
        campaign
            .ruleset
            .catalog
            .items
            .iter()
            .find(|item| item.id == *id)
            .map_or_else(|| id.to_string(), |item| item.title.clone())
    };
    let recipe = app.engine.recipe_definition(&memory.recipe)?;
    let output = recipe.standard.first().map_or_else(
        || recipe.id.to_string(),
        |item| item_title(&item.definition),
    );
    let ingredients = recipe
        .ingredients
        .iter()
        .map(|ingredient| format!("{} × {}", ingredient.quantity, item_title(&ingredient.item)))
        .collect::<Vec<_>>()
        .join(", ");
    Some((
        memory.learned_at.total_minutes,
        format!(
            "Learned recipe · {output} [{}]\nRequires {ingredients}",
            memory.learned_at.display()
        ),
    ))
}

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
