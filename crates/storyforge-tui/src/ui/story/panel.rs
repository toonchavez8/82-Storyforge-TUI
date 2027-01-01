//! Read-only narrative panel, scene art, and standard-mode detail rendering.
//!
//! The panel projects current story/world state for display; commands and state changes stay in App.

use super::super::combat::render_combat_with_foresight;
use super::super::weapon_rerolls::weapon_reroll_story_text;
use super::super::world::cohort_text;
use super::super::{
    App, Block, Constraint, Direction, Focus, Frame, Layout, Paragraph, Rect, Screen, Style,
    ability_title, companion_planner_details, journal_text, level_up_details_text, planner_text,
    regional_details, render_character_panel, render_crafting_preview, render_creation_story,
    render_exam_details, render_log_panel, render_pane, render_puzzle_details, render_quest_panel,
    render_school_details, render_wait_details, render_world_map, resource_details,
};
use super::actions::render_actions_panel;
use std::fmt::Write as _;

/// Main narrative panel. Shows placeholder text per screen until the story
/// content model is wired in.
pub(in crate::ui) fn foresight_story_hint(
    state: &storyforge_core::GameState,
    target: &str,
) -> Option<String> {
    let rolls = foresight_roll_labels(state)?;
    Some(format!(
        "\n\nForesight {rolls}. Select {target} and press 1–3 to use a roll."
    ))
}

pub(in crate::ui) fn foresight_roll_labels(state: &storyforge_core::GameState) -> Option<String> {
    if state.foresight_rolls.is_empty() {
        return None;
    }
    Some(
        state
            .foresight_rolls
            .iter()
            .enumerate()
            .map(|(index, value)| format!("{}={value}", index + 1))
            .collect::<Vec<_>>()
            .join(", "),
    )
}

pub(in crate::ui) fn inspiration_summary(pending: &crate::app::PendingInspiration) -> String {
    let roll = &pending.roll;
    let dice = roll
        .dice
        .iter()
        .enumerate()
        .map(|(index, die)| {
            format!(
                "{}={}{}",
                index + 1,
                die.value,
                if die.kept { " (kept)" } else { "" }
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let dc = pending.dc;
    format!(
        "Heroic Inspiration\n{dice}\nTotal {} vs DC {dc}",
        roll.total
    )
}

pub(in crate::ui) fn inspiration_text(pending: &crate::app::PendingInspiration) -> String {
    format!(
        "{}\n\nEnter to accept, press a die number to reroll, or Esc to cancel.",
        inspiration_summary(pending)
    )
}

pub(crate) fn visual_observation_text(observation: &storyforge_core::VisualObservation) -> String {
    let Some(subject) = &observation.subject else {
        return "The darkness hides the subject.".into();
    };
    let light = match observation.vision {
        storyforge_core::VisionMode::Bright => "bright light",
        storyforge_core::VisionMode::Dim => "dim light",
        storyforge_core::VisionMode::Darkvision => "shades of gray",
        storyforge_core::VisionMode::Unseen => return "The darkness hides the subject.".into(),
    };
    format!("{} · {light}\n{}", subject.name, subject.description)
}

pub(crate) fn magic_sense_text(sense: &storyforge_core::MagicSenseState) -> String {
    let mut lines = vec![if sense.sources.is_empty() {
        "Magic sense · no magic detected".to_owned()
    } else {
        "Magic sense · magic detected".to_owned()
    }];
    for source in sense.inspected_sources() {
        let school = source
            .school
            .as_deref()
            .unwrap_or("no associated spell school");
        lines.push(format!("Aura: {} · {school}", source.name));
    }
    lines.join("\n")
}

pub(in crate::ui) fn hunted_tracking_text(tracking: &storyforge_core::HuntedTracking) -> String {
    match tracking.sensed {
        Some(location) => format!(
            "Hunted creature sensed {} · {} ft",
            location.direction, location.distance_feet
        ),
        None => "Tracking Hunted creature · outside sensing range".into(),
    }
}

pub(in crate::ui) fn story_panel_text(app: &App, width: u16) -> String {
    if let Some(pending) = &app.pending_weapon_damage_rerolls {
        return weapon_reroll_story_text(pending);
    }
    if let Some(pending) = &app.pending_inspiration {
        return inspiration_text(pending);
    }
    app.engine.state().combat.as_ref().map_or_else(
        || {
            app.active_scene().map_or_else(
                || "No active scene loaded.".to_owned(),
                |scene| {
                    let mut text = app.visible_scene_text(scene);
                    if let Some(tracking) = &app.engine.state().hunted_tracking {
                        text.push_str("\n\n");
                        text.push_str(&hunted_tracking_text(tracking));
                    }
                    if let Some(hint) = foresight_story_hint(app.engine.state(), "an active check")
                    {
                        text.push_str(&hint);
                    }
                    if let Some(check) = &app.engine.state().last_check {
                        text.push_str("\n\n");
                        let _ = write!(
                            text,
                            "Last check: {} {} vs DC {} ({})",
                            ability_title(check.ability),
                            check.total,
                            check.dc,
                            if check.success { "success" } else { "failure" }
                        );
                    }
                    text
                },
            )
        },
        |combat| render_combat_with_foresight(app, combat, width),
    )
}

pub(in crate::ui) fn render_story_panel(frame: &mut Frame, area: Rect, app: &App) {
    let theme = app.theme;
    let focused = app.focus == Focus::Story;
    let area = if app.screen == Screen::Story
        && app.engine.state().combat.is_none()
        && app.pending_inspiration.is_none()
    {
        render_scene_art(frame, area, app)
    } else {
        area
    };

    let text = match app.screen {
        Screen::Story => story_panel_text(app, area.width.saturating_sub(2)),
        Screen::Journal => journal_text(app),
        Screen::LongRest => "Prepare spells. Use x for cantrips or y for mastered spells when available.".to_owned(),
        Screen::ShortRest => "Choose Hit Dice or expended spell slots for this rest.".to_owned(),
        Screen::Map => render_world_map(app),
        Screen::School => render_school_details(app),
        Screen::Planner => planner_text(app),
        Screen::Resources => resource_details(app),
        Screen::Puzzles => render_puzzle_details(app),
        Screen::Exams => render_exam_details(app),
        Screen::Wait => render_wait_details(app),
        Screen::Cohorts => cohort_text(app),
        Screen::Relationships => "Choose an NPC interaction or discuss a remembered action.".to_owned(),
        Screen::Factions => "Inspect public reputation and leadership.".to_owned(),
        Screen::Regions => regional_details(app),
        Screen::CompanionPlanner => companion_planner_details(app),
        Screen::Companions => "Manage companions and their duel actions.".to_owned(),
        Screen::Campaign => "Review arc progress and campaign decisions.".to_owned(),
        Screen::Investigations => app.pending_inspiration.as_ref().map_or_else(
            || "Investigate available sources and review testimony.".to_owned(),
            inspiration_text,
        ),
        Screen::RecipeChoices => {
            "Select a choice your character has been granted.".to_owned()
        }
        Screen::Ciphers => "Write, review, or decipher messages.".to_owned(),
        Screen::MetamorphMagic => "Change your appearance or adapt to water. Each change takes an action during a duel. Your size, basic shape, and statistics stay the same.".to_owned(),
        Screen::ConditionAppearance => "Describe the appearance changed by an active spell.".to_owned(),
        Screen::Crafting => app.pending_inspiration.as_ref().map_or_else(
            || render_crafting_preview(app),
            inspiration_text,
        ),
        Screen::Inventory => {
            "Starting kit and carried items are shown in the inventory screen.".to_owned()
        }
        Screen::Shop => "Shop offers and buyback quotes are shown here.".to_owned(),
        Screen::Spellbook => "Known and prepared spells are shown here.".to_owned(),
        Screen::WorldConditions => {
            "Choose an active condition to end with its listed action or bonus action."
                .to_owned()
        }
        Screen::LevelUp => level_up_details_text(app),
        Screen::Help => "Help text will appear here.".to_owned(),
        Screen::StartMenu => "Choose a campaign to load.".to_owned(),
        Screen::Creation => render_creation_story(app),
    };

    let title = match app.screen {
        Screen::RecipeChoices => "Pending Choices",
        Screen::Ciphers => "Ciphers",
        Screen::MetamorphMagic => "Metamorph Magic",
        Screen::ConditionAppearance => "Spell Appearance",
        Screen::Crafting => "Crafting Preview",
        Screen::Inventory => "Inventory",
        Screen::Shop => "Shop",
        Screen::Spellbook => "Spellbook",
        Screen::WorldConditions => "World Conditions",
        Screen::LevelUp => "Level Up",
        Screen::School => "School Schedule",
        Screen::Planner => "World planner",
        Screen::Resources => "Gathering",
        Screen::Puzzles => "Puzzle Details",
        Screen::Exams => "Exam Details",
        Screen::Wait => "Wait Preview",
        Screen::Cohorts => "Cohort Standings",
        Screen::Relationships => "Relationships",
        Screen::Factions => "Factions",
        Screen::Regions => "Regional control",
        Screen::CompanionPlanner => "Companion planner",
        Screen::Companions => "Companions",
        Screen::Campaign => "Campaign",
        Screen::Investigations => "Investigations",
        _ if app.engine.state().combat.is_some() => "Battle",
        _ => "Story",
    };
    render_pane(frame, area, title, text, theme, focused, app.scroll.story);
}

pub(in crate::ui) fn render_scene_art(frame: &mut Frame, area: Rect, app: &App) -> Rect {
    if app.active_scene().is_some_and(|scene| {
        app.settings.preference(&scene.content_tags)
            != crate::accessibility::ContentPreference::Allow
    }) {
        return area;
    }
    let Some(art) = app.active_scene().and_then(|scene| app.scene_art(scene)) else {
        return area;
    };
    let width = area.width.saturating_sub(2);
    let height = area.height.saturating_sub(8);
    let Some(variant) = art.variant(width, height) else {
        return area;
    };
    let animated = art.animation.as_ref().and_then(|animation| {
        if animation.width <= usize::from(width) && animation.height <= usize::from(height) {
            app.art_frame.and_then(|index| animation.frames.get(index))
        } else {
            None
        }
    });
    let text = animated.unwrap_or(&variant.text).trim_end_matches('\n');
    let rows = u16::try_from(text.lines().count()).unwrap_or(u16::MAX);
    let [art_area, story_area] = Layout::vertical([
        Constraint::Length(rows.saturating_add(2)),
        Constraint::Fill(1),
    ])
    .areas(area);
    frame.render_widget(
        Paragraph::new(text)
            .style(Style::default().fg(app.theme.text).bg(app.theme.background))
            .block(
                Block::bordered()
                    .title("Scene art")
                    .border_style(Style::default().fg(app.theme.accent)),
            ),
        art_area,
    );
    story_area
}

/// Four-column detail grid used in standard mode.
pub(in crate::ui) fn render_detail_grid(frame: &mut Frame, area: Rect, app: &App) {
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
        ])
        .split(area);

    render_actions_panel(frame, columns[0], app);
    render_character_panel(frame, columns[1], app);
    render_quest_panel(frame, columns[2], app);
    render_log_panel(frame, columns[3], app);
}
