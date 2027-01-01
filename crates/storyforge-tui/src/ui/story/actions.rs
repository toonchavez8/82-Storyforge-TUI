//! Available actions, shortcuts, and selection guidance for the actions pane.
//!
//! This module only formats choices from App state; input handling dispatches the selected command.

use super::super::combat::{render_combat_actions, selected_action_line};
use super::super::creation::{render_ability_actions, render_creation_actions};
use super::super::weapon_rerolls::weapon_reroll_actions_text;
use super::super::{
    App, CreationStepKind, Focus, Frame, PaneRenderOptions, Rect, Screen, ability_title,
    quest_deadline_warnings, render_cipher_actions, render_condition_appearance,
    render_crafting_actions, render_deferred_recipe_actions, render_exam_actions,
    render_metamorph_actions, render_pane, render_pane_with_selected_line, render_puzzle_actions,
    render_school_actions, render_wait_actions, render_world_conditions_actions, resource_actions,
};

/// Renders the actions pane.
///
/// When the Story screen is active this pane displays the currently available
/// story choices. The selected choice is read directly from the game engine's
/// state so rendering remains a pure operation.
///
/// For every other screen this pane falls back to showing the application's
/// keyboard shortcuts.
///
/// Note that this function never dispatches commands or mutates game state.
/// It simply reads the current state and renders it.
pub(in crate::ui) fn render_actions_panel(frame: &mut Frame, area: Rect, app: &App) {
    let theme = app.theme;
    let focused = app.focus == Focus::Actions;

    if app.screen == Screen::Creation && app.creation_step_is(CreationStepKind::AbilityScores) {
        render_pane(
            frame,
            area,
            "Actions",
            render_ability_actions(app),
            theme,
            focused,
            app.scroll.actions,
        );
        return;
    }

    let text = if app.screen == Screen::Creation {
        render_creation_actions(app)
    } else if app.screen == Screen::Crafting {
        render_crafting_actions(app)
    } else if app.screen == Screen::School {
        render_school_actions(app)
    } else if app.screen == Screen::Resources {
        resource_actions(app)
    } else if app.screen == Screen::Puzzles {
        render_puzzle_actions(app)
    } else if app.screen == Screen::Exams {
        render_exam_actions(app)
    } else if app.screen == Screen::Wait {
        render_wait_actions(app)
    } else if app.screen == Screen::Map {
        render_map_actions(app)
    } else if app.screen == Screen::RecipeChoices {
        render_deferred_recipe_actions(app)
    } else if app.screen == Screen::Ciphers {
        render_cipher_actions(app)
    } else if app.screen == Screen::MetamorphMagic {
        render_metamorph_actions(app)
    } else if app.screen == Screen::ConditionAppearance {
        render_condition_appearance(app)
    } else if app.screen == Screen::WorldConditions {
        render_world_conditions_actions(app)
    } else if app.screen == Screen::Story {
        render_story_actions(app)
    } else {
        "\n[c] Character\n[p] Spellbook\n[u] Level Up\n[l] Journal\n[m] Map\n[?] Help\n[Esc] Back/Quit".to_owned()
    };

    let selected_line = selected_action_line(app, &text, focused);
    render_pane_with_selected_line(
        frame,
        area,
        "Actions",
        text,
        PaneRenderOptions {
            theme,
            focused,
            scroll_offset: app.scroll.actions,
            selected_line,
        },
    );
}

pub(in crate::ui) fn render_map_actions(app: &App) -> String {
    if let Some(world) = &app.engine.state().world {
        if let Some(journey) = &world.journey {
            let lines = [
                String::new(),
                format!("Journey active · {:?} pace", journey.pace),
                "[n] Advance one segment".to_owned(),
                "[r/R] Rest is unavailable while traveling".to_owned(),
            ];
            lines.join("\n")
        } else {
            let routes = app.available_routes();
            let mut lines = vec![String::new()];
            for (index, route) in routes.iter().enumerate() {
                let marker = if index == app.world_route_selected {
                    ">"
                } else {
                    " "
                };
                let regional = app
                    .engine
                    .social_rules()
                    .regions
                    .travel_view(app.engine.state(), &route.id);
                let label = regional.map_or_else(
                    || {
                        format!(
                            "{}m",
                            u64::from(route.distance)
                                * u64::from(
                                    app.travel_segment_minutes(100, route.difficult_terrain)
                                )
                        )
                    },
                    |view| {
                        if view.blocked.is_some() {
                            "blocked".into()
                        } else {
                            format!(
                                "{}m · danger {}/10",
                                u64::from(route.distance)
                                    * u64::from(app.travel_segment_minutes(
                                        view.time_percent,
                                        route.difficult_terrain
                                    )),
                                view.danger
                            )
                        }
                    },
                );
                let terrain = if route.difficult_terrain {
                    " · difficult terrain"
                } else {
                    ""
                };
                lines.push(format!(
                    "{marker} {}  ({label}{terrain})",
                    app.location_title(&route.to)
                ));
            }
            lines.push(String::new());
            lines.push("[Up/Down] Choose  [Enter] Travel".to_owned());
            if app.travel_pace_rules().is_some() {
                lines.push(format!("[x] Travel pace: {:?}", app.travel_pace));
            }
            lines.push("[r] Rest at current location".to_owned());
            lines.push("[R] Short rest (one hour)".to_owned());
            lines.push("[W] Preview waiting".to_owned());
            lines.join("\n")
        }
    } else {
        "\nNo world map loaded.".to_owned()
    }
}

pub(in crate::ui) fn render_story_actions(app: &App) -> String {
    if let Some(pending) = &app.pending_weapon_damage_rerolls {
        return weapon_reroll_actions_text(pending);
    }
    if let Some(combat) = &app.engine.state().combat {
        return render_combat_actions(app, combat);
    }
    let Some(_) = app.active_scene() else {
        return "\nNo choices loaded.".to_owned();
    };
    let selected = app.engine.state().selected_choice;
    let mut lines = vec![String::new()];
    let warnings = quest_deadline_warnings(app, 480);
    if !warnings.is_empty() {
        lines.push("Long rest may reach a deadline".to_owned());
        lines.extend(warnings);
    }
    for (index, choice) in app.visible_choices().iter().enumerate() {
        let marker = if index == selected { ">" } else { " " };
        let check = choice.check.as_ref().map_or(String::new(), |check| {
            let passive = if check
                .tags
                .contains(&storyforge_core::AbilityCheckTag::Passive)
            {
                " passive"
            } else {
                ""
            };
            let mode = match check.mode {
                storyforge_core::RollMode::Normal => "",
                storyforge_core::RollMode::Advantage => " ADV",
                storyforge_core::RollMode::Disadvantage => " DIS",
            };
            format!(
                " [{}{} DC {}{}]",
                ability_title(check.ability),
                passive,
                check.dc,
                mode
            )
        });
        let status = if choice.disabled {
            " (unavailable)"
        } else {
            ""
        };
        lines.push(format!("{marker} {}{check}{status}", choice.label));
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Confirm".to_owned(),
        "[r] Long rest  [R] Short rest (one hour)".to_owned(),
    ]);
    append_story_hints(app, &mut lines);
    lines.join("\n")
}

pub(in crate::ui) fn append_story_hints(app: &App, lines: &mut Vec<String>) {
    if !app.engine.tactical_mind_options().is_empty() {
        lines.push("[T] Tactical Mind: add 1d10 to the failed check".to_owned());
    }
    if !app.world_action_removable_conditions().is_empty() {
        lines.push("[x] Dismiss a world condition".to_owned());
    }
    if !app.deferred_choices().is_empty() {
        lines.push("[E] Choose remaining features or recipes".to_owned());
    }
    if app.engine.class_schedule().next().is_some() {
        lines.push("[K] School schedule".to_owned());
    }
    if app.campaign.as_ref().is_some_and(|campaign| {
        !campaign.living_world.calendar.is_empty() || !campaign.living_world.schedules.is_empty()
    }) {
        lines.push("[D] World planner".to_owned());
    }
    if !app.resources_here().is_empty() {
        lines.push("[J] Gather resources".into());
    }
    if app.engine.exam_definitions().next().is_some() {
        lines.push("[X] Exams".to_owned());
    }
    if app.engine.puzzle_definitions().next().is_some() {
        lines.push("[P] Puzzles".to_owned());
    }
    if !app.engine.appearance_conditions().is_empty() {
        lines.push("[L] Describe spell appearance".to_owned());
    }
    if !app.engine.cohort_standings().is_empty() {
        lines.push("[H] Cohort standings".to_owned());
    }
    if app.engine.relationship_rules().actions().next().is_some() {
        lines.push("[O] Relationships".to_owned());
    }
    if app
        .engine
        .social_rules()
        .companions
        .definitions()
        .next()
        .is_some()
    {
        lines.push("[U] Companions".to_owned());
    }
    if app.engine.social_rules().secrets.sources().next().is_some() {
        lines.push("[V] Investigations".to_owned());
    }
    if app
        .engine
        .social_rules()
        .factions
        .factions()
        .next()
        .is_some()
    {
        lines.push("[F] Faction reputation".to_owned());
    }
    if !app
        .engine
        .social_rules()
        .regions
        .catalog()
        .regions
        .is_empty()
    {
        lines.push("[N] Regional control".into());
    }
    if !app
        .engine
        .social_rules()
        .companion_world
        .catalog()
        .goals
        .is_empty()
        || !app
            .engine
            .social_rules()
            .companion_world
            .catalog()
            .activities
            .is_empty()
    {
        lines.push("[Z] Companion planner".into());
    }
    if !app.cipher_options().is_empty() {
        lines.push("[C] Ciphers".to_owned());
    }
    if app.engine.metamorph_magic_available() {
        lines.push("[A] Metamorph Magic".to_owned());
    }
}
