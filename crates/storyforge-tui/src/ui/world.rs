//! World rendering and presentation.

mod campaign;
mod companions;
mod investigations;
mod regions;
mod relationships;
mod school;

use super::{App, Frame, Rect, Screen};

pub(super) fn render_focused_screen(frame: &mut Frame, area: Rect, app: &App) -> bool {
    match app.screen {
        Screen::Campaign => campaign::render_campaign_screen(frame, area, app),
        Screen::Investigations => investigations::render_investigations_screen(frame, area, app),
        Screen::Companions => companions::render_companions_screen(frame, area, app),
        Screen::Factions => regions::render_factions_screen(frame, area, app),
        Screen::Regions => regions::render_regions_screen(frame, area, app),
        Screen::CompanionPlanner => companions::render_companion_planner(frame, area, app),
        Screen::Relationships => relationships::render_relationships_screen(frame, area, app),
        Screen::Planner => school::render_planner_screen(frame, area, app),
        Screen::Cohorts => school::render_cohorts_screen(frame, area, app),
        Screen::School | Screen::Resources | Screen::Wait | Screen::Puzzles | Screen::Exams => {
            school::render_time_action_screen(frame, area, app);
        }
        Screen::LongRest => super::render_long_rest_screen(frame, area, app),
        Screen::ShortRest => super::render_short_rest_screen(frame, area, app),
        Screen::Journal => super::render_journal_screen(frame, area, app),
        Screen::Ciphers => super::render_cipher_screen(frame, area, app),
        Screen::Shop => super::render_shop_screen(frame, area, app),
        Screen::Inventory => super::render_inventory_screen(frame, area, app),
        Screen::Spellbook => super::render_spellbook_screen(frame, area, app),
        Screen::LevelUp => super::render_level_up_screen(frame, area, app),
        _ => return false,
    }
    true
}

pub(super) fn known_rumor_lines(app: &App) -> Vec<String> {
    let Some(campaign) = &app.campaign else {
        return Vec::new();
    };
    app.engine
        .state()
        .living_world
        .rumors
        .player_known
        .values()
        .filter_map(|knowledge| {
            let text = campaign
                .living_world
                .rumors
                .text(&knowledge.rumor, &knowledge.variant)?;
            Some(format!("Report ({:?}) · {text}", knowledge.confidence))
        })
        .collect()
}

pub(super) fn companion_planner_details(app: &App) -> String {
    let state = app.engine.state();
    let catalog = app.engine.social_rules().companion_world.catalog();
    let mut lines = Vec::new();
    if let Some(message) = &app.creation_message {
        lines.push(message.clone());
    }
    for goal in &catalog.goals {
        if let Some(progress) = state.companion_world.goals.get(&goal.id) {
            lines.push(format!("{} · {:?}", goal.title, progress.status));
            if let Some(stage) = goal.stages.get(progress.stage) {
                lines.push(format!(
                    "  {} ({}/{})",
                    stage.text, progress.progress, stage.required
                ));
                if let Some(day) = stage.deadline_day {
                    lines.push(format!("  Deadline at day {}", day.saturating_add(1)));
                }
            }
        }
    }
    for assignment in state.companion_world.assignments.values() {
        let activity = catalog
            .activities
            .iter()
            .find(|entry| entry.id == assignment.activity)
            .map_or_else(
                || assignment.activity.to_string(),
                |entry| entry.title.clone(),
            );
        let time = storyforge_core::WorldClock {
            total_minutes: assignment.return_at.unwrap_or(assignment.ends),
        }
        .display();
        lines.push(format!(
            "{activity} · {:?} · return {time}",
            assignment.status
        ));
        if let Some(summary) = state.companion_world.summaries.get(&assignment.id) {
            let result = if summary.success {
                "Succeeded"
            } else if assignment.interrupted {
                "Recalled"
            } else {
                "Failed"
            };
            let roll = summary
                .roll
                .map_or_else(String::new, |roll| format!(" · d20 {roll}"));
            lines.push(format!(
                "  {result}{roll}{}",
                if summary.acknowledged { " · read" } else { "" }
            ));
        }
    }
    if lines.is_empty() {
        lines.push("Start a goal or reserve a companion to plan downtime.".into());
    }
    lines.join("\n")
}

pub(super) fn regional_details(app: &App) -> String {
    let social = app.engine.social_rules();
    let state = app.engine.state();
    let mut lines = Vec::new();
    if let Some(message) = &app.creation_message {
        lines.push(message.clone());
    }
    for region in &social.regions.catalog().regions {
        let control = match social.regions.control(state, &region.id) {
            Some(storyforge_core::RegionControl::Controlled(faction)) => social
                .factions
                .factions()
                .find(|entry| entry.id == faction)
                .map_or_else(|| faction.to_string(), |entry| entry.name.clone()),
            Some(storyforge_core::RegionControl::Contested) => "Contested".into(),
            _ => "Uncontrolled".into(),
        };
        lines.push(format!("{} · {control}", region.name));
        let influence = state
            .regions
            .influence
            .get(&region.id)
            .unwrap_or(&region.initial_influence);
        for (faction, value) in influence {
            let name = social
                .factions
                .factions()
                .find(|entry| &entry.id == faction)
                .map_or_else(|| faction.to_string(), |entry| entry.name.clone());
            lines.push(format!("  {name} · {value}"));
        }
        for effect in social.regions.active_effects(state, &region.id) {
            lines.push(format!("  {}", effect.description));
        }
    }
    if lines.is_empty() {
        lines.push("No regions are configured.".into());
    }
    lines.join("\n")
}

pub(super) fn secret_journal_text(app: &App) -> String {
    let rules = &app.engine.social_rules().secrets;
    let entries: Vec<_> = app
        .engine
        .state()
        .secrets
        .entries
        .iter()
        .map(|entry| {
            let title = rules
                .definition(&entry.secret)
                .map_or(entry.secret.as_str(), |secret| secret.title.as_str());
            let actor = app
                .engine
                .relationship_rules()
                .actor(&entry.actor)
                .map_or(entry.actor.as_str(), |actor| actor.name.as_str());
            format!(
                "{title} · {:?}\n{actor} · {:?}\n{}",
                entry.confidence, entry.knowledge, entry.testimony
            )
        })
        .collect();
    if entries.is_empty() {
        "No testimony recorded yet.".into()
    } else {
        entries.join("\n\n")
    }
}

pub(super) fn companion_action_lines(app: &App, name: &str, count: usize) -> String {
    let options = app.companion_options();
    let mut lines = vec![format!(
        "{name}  ·  {}/{}",
        app.companion_selected + 1,
        count
    )];
    for (index, (label, _)) in options
        .iter()
        .enumerate()
        .skip(app.companion_action_selected.saturating_sub(2))
        .take(3)
    {
        lines.push(format!(
            "{} {label}",
            if index == app.companion_action_selected {
                ">"
            } else {
                " "
            }
        ));
    }
    if options.is_empty() {
        lines.push("No actions available now.".into());
    }
    lines.push("←/→ companion  ↑/↓ select  Enter confirm  Esc return".into());
    lines.join("\n")
}

pub(super) fn cohort_text(app: &App) -> String {
    let standings = app.engine.cohort_standings();
    if standings.is_empty() {
        return "No cohorts are configured for this campaign.".to_owned();
    }
    let mut lines = vec!["Standings".to_owned()];
    for (index, standing) in standings.iter().enumerate() {
        lines.push(format!(
            "{}. {}  {} points",
            index + 1,
            standing.title,
            standing.points
        ));
    }
    lines.extend([String::new(), "Recent changes".to_owned()]);
    let ledger = &app.engine.state().cohort_points;
    if ledger.is_empty() {
        lines.push("No points have been recorded.".to_owned());
    }
    for entry in ledger.iter().rev() {
        let title = standings
            .iter()
            .find(|standing| standing.cohort == entry.cohort)
            .map_or(entry.cohort.as_str(), |standing| standing.title.as_str());
        lines.push(format!(
            "Day {}  {title} {:+}  {} (event {})",
            entry.day, entry.amount, entry.reason, entry.source_event
        ));
    }
    lines.join("\n")
}
