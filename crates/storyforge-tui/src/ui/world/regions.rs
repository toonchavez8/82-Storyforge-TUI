//! Regional control and faction screen rendering.

use super::super::{App, Constraint, Frame, Layout, Rect, render_pane};
use super::regional_details;

pub(super) fn render_regions_screen(frame: &mut Frame, area: Rect, app: &App) {
    let [actions, details] =
        Layout::vertical([Constraint::Length(8), Constraint::Min(3)]).areas(area);
    let options = app.regional_options();
    let mut lines: Vec<_> = options
        .iter()
        .enumerate()
        .skip(app.region_selected.saturating_sub(3))
        .take(4)
        .map(|(index, (label, _))| {
            format!(
                "{} {label}",
                if index == app.region_selected {
                    ">"
                } else {
                    " "
                }
            )
        })
        .collect();
    if lines.is_empty() {
        lines.push("No regional actions are available here.".into());
    }
    lines.push("↑/↓ select  Enter confirm  Esc return".into());
    render_pane(
        frame,
        actions,
        "Regional actions",
        lines.join("\n"),
        app.theme,
        true,
        0,
    );
    render_pane(
        frame,
        details,
        "Regional control",
        regional_details(app),
        app.theme,
        false,
        app.scroll.story,
    );
}

pub(super) fn render_factions_screen(frame: &mut Frame, area: Rect, app: &App) {
    let [actions, details] =
        Layout::vertical([Constraint::Length(8), Constraint::Min(3)]).areas(area);
    let Some(faction) = app.selected_faction() else {
        render_pane(
            frame,
            area,
            "Factions",
            "No factions are configured.",
            app.theme,
            true,
            0,
        );
        return;
    };
    let options = app.faction_actions();
    let mut lines = vec![faction.name.clone()];
    for (index, action) in options
        .iter()
        .enumerate()
        .skip(app.faction_action_selected.saturating_sub(2))
        .take(3)
    {
        lines.push(format!(
            "{} {}{}",
            if index == app.faction_action_selected {
                ">"
            } else {
                " "
            },
            action.label,
            if app
                .engine
                .state()
                .factions
                .completed_actions
                .contains(&action.id)
            {
                " (completed)"
            } else {
                ""
            }
        ));
    }
    if options.is_empty() {
        lines.push("No actions available in this scene.".into());
    }
    lines.push("←/→ faction  ↑/↓ select  Enter confirm  Esc return".into());
    render_pane(
        frame,
        actions,
        "Factions",
        lines.join("\n"),
        app.theme,
        true,
        0,
    );
    render_pane(
        frame,
        details,
        "Reputation history",
        faction_details(app, faction),
        app.theme,
        false,
        app.scroll.story,
    );
}

pub(super) fn faction_details(app: &App, faction: &storyforge_core::FactionDefinition) -> String {
    let rules = &app.engine.social_rules().factions;
    let state = app.engine.state();
    let mut text = Vec::new();
    if let Some(message) = &app.creation_message {
        text.push(message.clone());
    }
    if let Some(rank) = rules.rank(state, &faction.id) {
        let reputation = storyforge_core::FactionRules::reputation(state, &faction.id);
        let filled = usize::try_from((reputation + 100) / 10)
            .unwrap_or(0)
            .min(20);
        text.push(format!("{} · Reputation {reputation:+}", rank.name));
        text.push(format!(
            "[{}{}]",
            "#".repeat(filled),
            "-".repeat(20 - filled)
        ));
    }
    if let Some(leader) = rules.leader(state, &faction.id) {
        let name = faction
            .groups
            .iter()
            .find(|group| &group.id == leader)
            .map_or(leader.as_str(), |group| group.name.as_str());
        text.push(format!("Leadership · {name}"));
    }
    for goal in &faction.known_goals {
        text.push(format!("Known goal · {goal}"));
    }
    for group in &faction.groups {
        text.push(format!("Subgroup · {}", group.name));
    }
    for (label, related) in [("Ally", &faction.allies), ("Rival", &faction.rivals)] {
        for id in related {
            let name = rules
                .factions()
                .find(|entry| &entry.id == id)
                .map_or(id.as_str(), |entry| entry.name.as_str());
            text.push(format!("{label} · {name}"));
        }
    }
    for (quest, progress) in app
        .tracked_quests()
        .filter(|(quest, _)| faction.quests.contains(&quest.id))
    {
        text.push(format!("Quest · {} · {:?}", quest.title, progress.state));
    }
    for entry in state
        .factions
        .ledger
        .iter()
        .rev()
        .filter(|entry| entry.faction == faction.id)
    {
        let reason = rules
            .actions()
            .find(|action| action.id == entry.reason)
            .map_or(entry.reason.as_str(), |action| action.label.as_str());
        text.push(format!("{:+} · {reason}", entry.change.applied));
    }
    text.join("\n")
}
