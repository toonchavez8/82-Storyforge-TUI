//! Companion planner and roster screen rendering.

use super::super::{App, Constraint, Frame, Layout, Rect, crafting_item_title, render_pane};
use super::{companion_action_lines, companion_planner_details};

pub(super) fn render_companion_planner(frame: &mut Frame, area: Rect, app: &App) {
    let [actions, details] =
        Layout::vertical([Constraint::Length(8), Constraint::Min(3)]).areas(area);
    let options = app.companion_world_options();
    let mut lines: Vec<_> = options
        .iter()
        .enumerate()
        .skip(app.companion_world_selected.saturating_sub(3))
        .take(4)
        .map(|(index, (label, _))| {
            format!(
                "{} {label}",
                if index == app.companion_world_selected {
                    ">"
                } else {
                    " "
                }
            )
        })
        .collect();
    if lines.is_empty() {
        lines.push("No companion actions are available.".into());
    }
    lines.push("↑/↓ select  Enter confirm  Esc return".into());
    render_pane(
        frame,
        actions,
        "Companion plans",
        lines.join("\n"),
        app.theme,
        true,
        0,
    );
    render_pane(
        frame,
        details,
        "Goals and returns",
        companion_planner_details(app),
        app.theme,
        false,
        app.scroll.story,
    );
}

pub(super) fn render_companions_screen(frame: &mut Frame, area: Rect, app: &App) {
    let [actions, details] =
        Layout::vertical([Constraint::Length(8), Constraint::Min(3)]).areas(area);
    let companions = app.visible_companions();
    let Some(definition) = companions.get(app.companion_selected) else {
        render_pane(
            frame,
            area,
            "Companions",
            "No companions are known here.",
            app.theme,
            true,
            0,
        );
        return;
    };
    let name = app
        .engine
        .relationship_rules()
        .actor(&definition.actor)
        .map_or(definition.actor.as_str(), |actor| actor.name.as_str());
    render_pane(
        frame,
        actions,
        "Companions",
        companion_action_lines(app, name, companions.len()),
        app.theme,
        true,
        0,
    );
    let mut text = Vec::new();
    if let Some(message) = &app.creation_message {
        text.push(message.clone());
    }
    if let Some(record) = app.engine.state().companions.records.get(&definition.actor) {
        if app.has_companion_conversation(&definition.actor) {
            text.push("New conversation available.".into());
        }
        text.push(format!(
            "{:?} · Loyalty {:+} · Stress {}",
            record.status, record.loyalty, record.stress
        ));
        text.push(format!(
            "Control {:?} · Tactic {:?}",
            record.control, record.tactic
        ));
        if definition
            .aid
            .as_ref()
            .and_then(|aid| aid.slot_level)
            .is_some()
        {
            for (level, slot) in &record.spellcasting.slots {
                text.push(format!(
                    "Level {level} slots {}/{}",
                    slot.current, slot.maximum
                ));
            }
        }
        for (item, quantity) in record.inventory.stacks() {
            text.push(format!(
                "Carried: {quantity} x {}",
                crafting_item_title(app, item)
            ));
        }
        for item in record.inventory.unique_items().values() {
            text.push(format!(
                "Carried: {}",
                crafting_item_title(app, &item.definition_id)
            ));
        }
        if record.warned {
            text.push("Departure warning given.".into());
        }
        if let Ok(proposal) = app.engine.companion_proposal(&definition.actor) {
            text.push(format!(
                "Suggestion · {} · {}",
                app.companion_action_label(proposal.action),
                proposal.reason
            ));
        }
    } else {
        text.push("Available for recruitment when the story conditions are met.".into());
    }
    if let Some(quest) = &definition.personal_quest {
        text.push(format!("Personal quest · {quest}"));
    }
    render_pane(
        frame,
        details,
        "Companion details",
        text.join("\n"),
        app.theme,
        false,
        0,
    );
}
