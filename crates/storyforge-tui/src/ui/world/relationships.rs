//! Relationship and rumor screen rendering.

use super::super::{App, Constraint, Frame, Layout, Rect, render_pane};
use super::known_rumor_lines;

pub(super) fn render_relationships_screen(frame: &mut Frame, area: Rect, app: &App) {
    use storyforge_core::RelationshipAxis;
    let [actions, details] =
        Layout::vertical([Constraint::Length(8), Constraint::Min(3)]).areas(area);
    let options = app.relationship_options();
    let mut lines = Vec::new();
    let start = app.relationship_selected.saturating_sub(3);
    for (index, (_, label, _)) in options.iter().enumerate().skip(start).take(4) {
        lines.push(format!(
            "{} {label}",
            if index == app.relationship_selected {
                ">"
            } else {
                " "
            }
        ));
    }
    if lines.is_empty() {
        lines.push("No conversations are available here.".into());
    }
    lines.push("↑/↓ select  Enter confirm  j/k scroll  Esc return".into());
    render_pane(
        frame,
        actions,
        "Relationships",
        lines.join("\n"),
        app.theme,
        true,
        0,
    );

    let mut text = Vec::new();
    if let Some(message) = &app.creation_message {
        text.push(message.clone());
    }
    if let Some((id, _, command)) = options.get(app.relationship_selected) {
        let rules = app.engine.relationship_rules();
        if let Some(actor) = rules.actor(id) {
            let axes = rules
                .relationship(app.engine.state(), id)
                .unwrap_or_default();
            let band = rules.attitude(app.engine.state(), id);
            let attitude = band.map_or_else(|| "Unknown".to_owned(), |band| format!("{band:?}"));
            text.push(format!("{} ({}) · {attitude}", actor.name, actor.pronouns));
            if let Some(minutes) = rules.veela_charm_minutes_remaining(app.engine.state(), id) {
                text.push(format!("Friendly while charmed · {minutes} minutes remain"));
            } else if rules.actor_knows_veela_charm(app.engine.state(), id) {
                text.push("Remembers being charmed.".into());
            }
            for axis in [
                RelationshipAxis::Trust,
                RelationshipAxis::Respect,
                RelationshipAxis::Fear,
                RelationshipAxis::Affection,
                RelationshipAxis::Rivalry,
                RelationshipAxis::Obligation,
            ] {
                text.push(format!(
                    "{axis:?} {:+}",
                    axes.get(&axis).copied().unwrap_or_default()
                ));
            }
            if let Some(entry) = app.engine.state().relationships.actors.get(id) {
                for memory in entry.memories.iter().rev() {
                    text.push(format!(
                        "{}{}",
                        memory.summary,
                        if memory.discussed { " (discussed)" } else { "" }
                    ));
                }
            }
            if !matches!(
                command,
                storyforge_core::RelationshipCommand::ListenRumor { .. }
                    | storyforge_core::RelationshipCommand::DisproveRumor { .. }
                    | storyforge_core::RelationshipCommand::UseVeelaCharm { .. }
            ) && let Err(reason) =
                rules.plan_with_inventory(app.engine.state(), command, app.engine.inventory_rules())
            {
                text.push(reason);
            }
        }
    }
    text.extend(known_rumor_lines(app));
    render_pane(
        frame,
        details,
        "NPC details",
        text.join("\n"),
        app.theme,
        false,
        app.scroll.story,
    );
}
