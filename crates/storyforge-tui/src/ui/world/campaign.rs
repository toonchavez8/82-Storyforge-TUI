//! Campaign arc, pressure, and ending screen rendering.

use super::super::{App, Constraint, Frame, Layout, Rect, render_pane};

pub(super) fn render_campaign_screen(frame: &mut Frame, area: Rect, app: &App) {
    let [actions, details] =
        Layout::vertical([Constraint::Length(9), Constraint::Min(3)]).areas(area);
    let options = app.campaign_options();
    let mut actions_text = Vec::new();
    for (index, (label, _)) in options
        .iter()
        .enumerate()
        .skip(app.campaign_progress_selected.saturating_sub(3))
        .take(4)
    {
        actions_text.push(format!(
            "{} {label}",
            if index == app.campaign_progress_selected {
                ">"
            } else {
                " "
            }
        ));
    }
    if options.is_empty() {
        actions_text.push("No campaign actions are available here.".into());
    }
    actions_text.push("↑/↓ select  Enter confirm  Esc return".into());
    render_pane(
        frame,
        actions,
        "Campaign actions",
        actions_text.join("\n"),
        app.theme,
        true,
        0,
    );
    let Some(progress) = &app.engine.state().campaign else {
        render_pane(
            frame,
            details,
            "Campaign",
            "This campaign has no arc rules.",
            app.theme,
            false,
            0,
        );
        return;
    };
    let mut text = vec![
        format!("Arc · {}", progress.active_arc),
        format!("World phase · {}", progress.world_phase),
    ];
    if let Some(message) = &app.creation_message {
        text.push(message.clone());
    }
    if let Some(definition) = app.engine.campaign_rules().definition() {
        for pressure in &definition.pressures {
            if let Some(value) = progress.pressures.get(&pressure.id) {
                text.push(format!("{} · {value}", pressure.title));
            }
        }
    }
    if let Some(preview) = &progress.pending {
        text.push(format!("Next arc · {}", preview.destination));
        for blocker in &preview.blockers {
            text.push(format!("Blocked · {blocker}"));
        }
        for pack in &preview.packs {
            text.push(format!("Unlock · {pack}"));
        }
        for conversation in &preview.companion_conversations {
            text.push(format!("Conversation · {conversation}"));
        }
        for variant in &preview.faction_leaders {
            text.push(format!(
                "Leadership · {} → {}",
                variant.faction, variant.leader
            ));
        }
    }
    for decision in &progress.decisions {
        text.push(format!("Decision · {}", decision.summary));
    }
    if let Some(ending) = &progress.ending {
        text.push(format!("Ending · {}", ending.ending));
        text.push(ending.world.text.clone());
        for passage in ending.companions.values().chain(ending.factions.values()) {
            text.push(passage.text.clone());
        }
    } else if !progress.ending_candidates.is_empty() {
        for candidate in &progress.ending_candidates {
            text.push(format!("Eligible ending · {candidate}"));
        }
    }
    render_pane(
        frame,
        details,
        "Campaign progress",
        text.join("\n"),
        app.theme,
        false,
        app.scroll.story,
    );
}
