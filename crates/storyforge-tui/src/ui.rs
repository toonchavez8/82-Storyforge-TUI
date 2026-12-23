use std::fmt::Write as _;

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Alignment, Constraint, Direction, Layout, Position, Rect},
    style::{Modifier, Style},
    symbols,
    text::{Line, Span, Text},
    widgets::{
        Block, BorderType, Borders, Cell, LineGauge, List, ListItem, ListState, Paragraph, Row,
        Scrollbar, ScrollbarOrientation, ScrollbarState, Table, Widget, Wrap,
    },
};

use tui_checkbox::Checkbox;

use storyforge_core::{
    Ability, AbilityScores, CharacterAggregate, CharacterSheetDefinition, CombatAction,
    CombatActor, CombatOutcome, CombatTarget, ContentId, CreationStage, CreationStepKind,
    DerivedCharacter, GameEvent, GameState, ObjectiveState, OptionDetailBlock, PlayerCharacter,
    ProficiencyDomain, QuestState, RecipeDefinition, SheetFieldDefinition, SheetFieldKind,
    SpellDefinition, SpellEffectApplication, SpellPreparation, WorldClock,
    derive_character_in_world,
};

// file imports using crate
use crate::{
    app::{
        App, CipherField, CipherOption, Focus, InventoryEntrySource, JournalTab, LevelUpMode,
        LongRestMode, Screen, ShopMode, ShortRestMode, StartMenuPage,
    },
    layout::{LayoutMode, mode_for},
    theme::Theme,
};

/// Height of the top bar and bottom bar in both compact and standard layouts.
const BAR_HEIGHT: u16 = 3;
/// Minimum height left for the body after the header and footer are drawn.
const MIN_BODY_HEIGHT: u16 = 10;

/// Produces unwrapped text and choices for the line-oriented interface.
pub(crate) fn transcript_view(app: &App) -> crate::transcript::View {
    let mut view = transcript_view_inner(app);
    if let Some(alignment) = app.engine.headmaster_alignment() {
        view.body = format!("Headmaster control · {alignment}\n{}", view.body);
        view.key = format!("headmaster:{alignment}:{}", view.key);
    }
    view
}

#[expect(
    clippy::too_many_lines,
    reason = "the screen dispatch keeps transcript coverage visible in one place"
)]
fn transcript_view_inner(app: &App) -> crate::transcript::View {
    use crate::transcript::View;

    if let Some(message) = &app.recovery_message {
        return View {
            key: "save-recovery".into(),
            heading: "Save recovery".into(),
            body: message.clone(),
            actions: vec!["Quit and restore the matching pack".into()],
        };
    }
    if let Some(notice) = &app.content_notice {
        return View {
            key: "content-notice".into(),
            heading: "Campaign content notice".into(),
            body: notice.join("\n"),
            actions: vec!["Acknowledge and continue".into()],
        };
    }
    if let Some(pending) = &app.pending_inspiration {
        let mut actions = vec!["Accept the roll".into()];
        actions.extend(
            pending
                .roll
                .dice
                .iter()
                .enumerate()
                .map(|(index, die)| format!("Reroll die {} ({})", index + 1, die.value)),
        );
        actions.push("Cancel".into());
        return View {
            key: "heroic-inspiration".into(),
            heading: "Heroic Inspiration".into(),
            body: inspiration_summary(pending),
            actions,
        };
    }
    if app.character_open
        && let Some(character) = app.engine.state().character.as_ref()
        && let Some(campaign) = app.campaign.as_ref()
    {
        let state = app.engine.state();
        let body = derive_character_in_world(
            character,
            &campaign.ruleset.catalog,
            &state.inventory,
            &state.equipment,
            state.world.as_ref(),
        )
        .map_or_else(
            |error| format!("Unable to derive character: {error}"),
            |derived| {
                let mut lines = vec![format!("Exhaustion {}", derived.exhaustion_levels)];
                if let Some(armor_class) = derived.values.get(&id("core.derived.armor_class")) {
                    lines.push(format!("Armor Class: {armor_class}"));
                }
                if let Some(alignment) = &derived.lunar_alignment {
                    lines.push(format!("Alignment: {alignment}"));
                }
                lines.extend(active_condition_labels(state, &campaign.ruleset.catalog));
                for section in &campaign.ruleset.sheet.sections {
                    for field in &section.fields {
                        lines.extend(dynamic_field_lines(
                            field,
                            character,
                            &derived,
                            &campaign.ruleset.catalog,
                            state,
                        ));
                    }
                }
                lines.join("\n")
            },
        );
        return View {
            key: format!("character:{body}"),
            heading: format!("Character · {}", character.identity.name),
            body,
            actions: Vec::new(),
        };
    }
    match app.screen {
        Screen::Creation => {
            let key = format!(
                "creation:{:?}:{}",
                app.creation.stage, app.creation.configured_step
            );
            let actions = if app.creation_step_is(CreationStepKind::Identity)
                || app.creation_step_is(CreationStepKind::Review)
            {
                vec!["Confirm".into()]
            } else if app.creation_step_is(CreationStepKind::AbilityScores) {
                transcript_ability_choices(app)
            } else {
                app.creation_options()
                    .iter()
                    .map(|option| format!("{} — {}", option.title, option.description))
                    .collect()
            };
            View {
                key,
                heading: "Character creation".into(),
                body: render_creation_story(app),
                actions,
            }
        }
        Screen::Story => {
            if let Some(combat) = &app.engine.state().combat {
                let actions = if combat.pending_enemy_attack.is_some()
                    || combat.pending_enemy_spell.is_some()
                    || combat.pending_condition_resistance.is_some()
                    || !combat.pending_hazard_resistances.is_empty()
                {
                    Vec::new()
                } else {
                    app.combat_actions()
                        .iter()
                        .map(|action| render_combat_action_label(app, combat, *action))
                        .collect()
                };
                let mut status = Vec::new();
                append_combat_separation_status(&mut status, combat);
                append_combat_condition_status(&mut status, app, combat);
                let status = status.join("\n");
                return View {
                    key: format!("combat:{}:{status}", combat.round),
                    heading: format!("Duel, round {}", combat.round),
                    body: format!("{}\n{}", render_combat_battle(app, combat, 100), status),
                    actions,
                };
            }
            let scene = app.active_scene();
            let mut body = scene.map_or_else(String::new, |scene| app.visible_scene_text(scene));
            if let Some(tracking) = &app.engine.state().hunted_tracking {
                body.push_str("\n\n");
                body.push_str(&hunted_tracking_text(tracking));
            }
            if let Some(sense) = &app.engine.state().magic_sense {
                body.push_str("\n\n");
                body.push_str(&magic_sense_text(sense));
            }
            if let Some(observation) = &app.engine.state().visual_observation {
                body.push_str("\n\n");
                body.push_str(&visual_observation_text(observation));
            }
            View {
                key: scene.map_or_else(
                    || "story:empty".into(),
                    |scene| format!("story:{}", scene.id),
                ),
                heading: scene.map_or_else(|| "Story".into(), |scene| scene.title.clone()),
                body,
                actions: app
                    .visible_choices()
                    .iter()
                    .map(|choice| choice.label.clone())
                    .collect(),
            }
        }
        Screen::Map => {
            let body = format!("{}\n{}", render_world_map(app), render_map_actions(app));
            View {
                key: format!("map:{body}"),
                heading: "World map".into(),
                body,
                actions: if app
                    .engine
                    .state()
                    .world
                    .as_ref()
                    .is_some_and(|world| world.journey.is_none())
                {
                    app.available_routes()
                        .iter()
                        .map(|route| app.location_title(&route.to))
                        .collect()
                } else {
                    Vec::new()
                },
            }
        }
        Screen::Relationships => {
            let options = app.relationship_options();
            let mut lines = known_rumor_lines(app);
            if let Some((id, _, _)) = options.get(app.relationship_selected)
                && let Some(actor) = app.engine.relationship_rules().actor(id)
            {
                let band = app
                    .engine
                    .relationship_rules()
                    .attitude(app.engine.state(), id);
                lines.push(format!("{} · {band:?}", actor.name));
            }
            View {
                key: format!("relationships:{lines:?}"),
                heading: "Relationships".into(),
                body: lines.join("\n"),
                actions: options.into_iter().map(|(_, label, _)| label).collect(),
            }
        }
        Screen::Investigations => {
            let body = secret_journal_text(app);
            View {
                key: format!("investigations:{body}"),
                heading: "Investigations".into(),
                body,
                actions: app
                    .investigation_sources()
                    .into_iter()
                    .map(|source| source.label.clone())
                    .collect(),
            }
        }
        Screen::Regions => {
            let body = regional_details(app);
            View {
                key: format!("regions:{body}"),
                heading: "Regional control".into(),
                body,
                actions: app
                    .regional_options()
                    .into_iter()
                    .map(|(label, _)| label)
                    .collect(),
            }
        }
        Screen::Companions => {
            let name = app
                .visible_companions()
                .get(app.companion_selected)
                .map(|definition| {
                    app.engine
                        .relationship_rules()
                        .actor(&definition.actor)
                        .map_or(definition.actor.as_str(), |actor| actor.name.as_str())
                });
            View {
                key: format!("companions:{:?}:{:?}", name, app.companion_action_selected),
                heading: "Companions".into(),
                body: name.map_or_else(
                    || "No companions are known here.".into(),
                    |name| companion_action_lines(app, name, app.visible_companions().len()),
                ),
                actions: app
                    .companion_options()
                    .into_iter()
                    .map(|(label, _)| label)
                    .collect(),
            }
        }
        Screen::CompanionPlanner => {
            let body = companion_planner_details(app);
            View {
                key: format!("companion-planner:{body}"),
                heading: "Companion planner".into(),
                body,
                actions: app
                    .companion_world_options()
                    .into_iter()
                    .map(|(label, _)| label)
                    .collect(),
            }
        }
        Screen::Campaign => {
            let body = transcript_campaign_progress(app);
            View {
                key: format!("campaign:{body}"),
                heading: "Campaign progress".into(),
                body,
                actions: app
                    .campaign_options()
                    .into_iter()
                    .map(|(label, _)| label)
                    .collect(),
            }
        }
        Screen::Ciphers => {
            let body = render_cipher_actions(app);
            crate::transcript::View {
                key: format!("ciphers:{body}"),
                heading: "Ciphers".into(),
                body,
                actions: if app.cipher_editing.is_some() {
                    Vec::new()
                } else {
                    cipher_labels(app)
                },
            }
        }
        Screen::LevelUp => transcript_level_up(app),
        Screen::LongRest => {
            let draft = &app.long_rest;
            let heading = match draft.as_ref().map(|draft| draft.mode) {
                Some(LongRestMode::PreviousCantrip) => "Cantrip to replace",
                Some(LongRestMode::ReplacementCantrip) => "New cantrip",
                Some(LongRestMode::PreviousMastery) => "Mastered spell to replace",
                Some(LongRestMode::ReplacementMastery) => "New mastered spell",
                _ => "Long rest",
            };
            View {
                key: format!("long-rest:{draft:?}"),
                heading: heading.into(),
                body: "Select a numbered action. Use :keys r to finish or :back to cancel.".into(),
                actions: app.long_rest_transcript_actions(),
            }
        }
        Screen::ShortRest => {
            let mut actions = Vec::new();
            if let Some(draft) = &app.short_rest
                && draft.mode != ShortRestMode::Rest
            {
                return View {
                    key: format!("short-rest:{draft:?}"),
                    heading: "Memorize Spell".into(),
                    body: "Select a spell to exchange. Press Esc to return.".into(),
                    actions: app
                        .short_rest_exchange_spells()
                        .iter()
                        .map(|s| s.title.clone())
                        .collect(),
                };
            }
            for dice in app.engine.short_rest_hit_dice_choices() {
                actions.push(format!("Roll a d{} Hit Die", dice.sides));
            }
            if let Some(slots) = app.engine.short_rest_slot_recovery_options() {
                actions.extend(
                    slots
                        .available
                        .keys()
                        .map(|level| format!("Add a level {level} slot")),
                );
            }
            if !app.engine.short_rest_spell_exchanges().is_empty() {
                actions.push("Memorize Spell".into());
            }
            View {
                key: format!("short-rest:{:?}", app.short_rest),
                heading: "Short Rest".into(),
                body: format!(
                    "Roll Hit Dice, select slots, or Memorize Spell. Use :keys R to finish the rest.\nHit Dice rolled: {}",
                    app.engine.state().short_rest_hit_dice_spent.unwrap_or(0)
                ),
                actions,
            }
        }
        _ => {
            let body = match app.screen {
                Screen::Map => render_world_map(app),
                Screen::Journal => {
                    let tabs = app.available_journal_tabs().into_iter().map(|tab| {
                        if tab == app.journal_tab {
                            format!("[{}]", tab.title())
                        } else {
                            tab.title().to_owned()
                        }
                    }).collect::<Vec<_>>().join(" ");
                    format!("{tabs}\n\n{}", journal_text(app))
                }
                Screen::School => format!("{}\n{}", render_school_details(app), render_school_actions(app)),
                Screen::Planner => planner_text(app),
                Screen::Resources => format!("{}\n{}", resource_details(app), resource_actions(app)),
                Screen::Puzzles => format!("{}\n{}", render_puzzle_details(app), render_puzzle_actions(app)),
                Screen::Exams => format!("{}\n{}", render_exam_details(app), render_exam_actions(app)),
                Screen::Wait => format!("{}\n{}", render_wait_details(app), render_wait_actions(app)),
                Screen::Crafting => format!("{}\n{}", render_crafting_preview(app), render_crafting_actions(app)),
                Screen::Inventory => inventory_list_text(app, &app.inventory_entries()),
                Screen::Shop => shop_list_text(app),
                Screen::Spellbook => spellbook_list_text(app),
                Screen::Ciphers => render_cipher_actions(app),
                Screen::MetamorphMagic => render_metamorph_actions(app),
                Screen::ConditionAppearance => render_condition_appearance(app),
                Screen::RecipeChoices => render_deferred_recipe_actions(app),
                Screen::WorldConditions => render_world_conditions_actions(app),
                Screen::Help => "Use :keys followed by key names or letters. Examples include :keys c and :keys Esc.".into(),
                _ => "Use :keys Up, :keys Down, :confirm, or :back to navigate this screen.".into(),
            };
            View {
                key: format!("{:?}:{body}", app.screen),
                heading: format!("{:?}", app.screen),
                body,
                actions: Vec::new(),
            }
        }
    }
}

fn transcript_ability_choices(app: &App) -> Vec<String> {
    if app.creation.draft.ability_generation.is_none() {
        return vec!["Digital Roll".into(), "Point Buy".into()];
    }
    if app.creation.draft.ability_scores.is_some() {
        let mut actions = vec!["Accept these scores".into()];
        if app.next_ability_method().is_some() {
            actions.push("Switch ability method".into());
        }
        return actions;
    }
    let mut actions = AbilityScores::abilities()
        .iter()
        .enumerate()
        .map(|(index, ability)| {
            if app.creation.draft.ability_generation
                == Some(storyforge_core::AbilityGenerationMethod::DigitalRoll)
            {
                let score = app.creation.assigned_rolls[index]
                    .and_then(|roll| app.creation.ability_rolls.get(roll))
                    .map_or_else(|| "unassigned".to_owned(), ToString::to_string);
                format!(
                    "Assign {ability:?}: {score}. Pool {:?}, selected {} (use :keys Left or Right)",
                    app.creation.ability_rolls,
                    app.ability_pool_selected + 1
                )
            } else {
                format!(
                    "{ability:?}: {} (use :keys Left or Right to adjust)",
                    app.creation.point_buy_scores.get(*ability)
                )
            }
        })
        .collect::<Vec<_>>();
    actions.push("Confirm ability scores".into());
    if app.next_ability_method().is_some() {
        actions.push("Switch ability method".into());
    }
    actions
}

fn transcript_campaign_progress(app: &App) -> String {
    let Some(progress) = &app.engine.state().campaign else {
        return "This campaign has no arc rules.".into();
    };
    let mut lines = vec![
        format!("Arc: {}", progress.active_arc),
        format!("World phase: {}", progress.world_phase),
    ];
    for (pressure, value) in &progress.pressures {
        lines.push(format!("{pressure}: {value}"));
    }
    for decision in &progress.decisions {
        lines.push(format!("Decision: {}", decision.summary));
    }
    if let Some(preview) = &progress.pending {
        lines.push(format!("Next arc: {}", preview.destination));
        lines.extend(
            preview
                .blockers
                .iter()
                .map(|blocker| format!("Blocked: {blocker}")),
        );
        lines.extend(preview.packs.iter().map(|pack| format!("Unlock: {pack}")));
    }
    if let Some(ending) = &progress.ending {
        lines.push(ending.world.text.clone());
    }
    lines.join("\n")
}

fn transcript_level_up(app: &App) -> crate::transcript::View {
    use crate::transcript::View;

    let Some(workflow) = &app.level_up else {
        return View {
            key: "level:unavailable".into(),
            heading: "Level up".into(),
            body: "No level-up draft.".into(),
            actions: Vec::new(),
        };
    };
    let actions = match workflow.mode {
        LevelUpMode::Class => workflow
            .class_options
            .iter()
            .map(|id| app.level_up_class_title(id))
            .collect(),
        LevelUpMode::Review => vec!["Confirm level-up".into()],
        LevelUpMode::Metamagic => app
            .level_up_metamagic_candidates()
            .iter()
            .map(|option| option.title.clone())
            .collect(),
        LevelUpMode::FeatureChoices(_) => app
            .level_up_feature_choice_candidates()
            .iter()
            .map(|option| option.title.clone())
            .collect(),
        _ => app
            .level_up_candidates()
            .iter()
            .map(|spell| format!("Level {}: {}", spell.level, spell.title))
            .collect(),
    };
    View {
        key: format!("level:{:?}:{}", workflow.mode, workflow.next_level),
        heading: format!("Level up to {}", workflow.next_level),
        body: level_up_details_text(app),
        actions,
    }
}

/// Draws a frame with the start-menu placeholder or the active campaign UI.
pub(crate) fn render(frame: &mut Frame, app: &App) {
    if let Some(message) = &app.recovery_message {
        frame.render_widget(
            Paragraph::new(format!("{message}\n\nEnter or Esc to quit."))
                .style(Style::default().fg(app.theme.text).bg(app.theme.background))
                .block(Block::bordered().title("Save recovery"))
                .wrap(Wrap { trim: false }),
            frame.area(),
        );
        app.settings.apply(frame.buffer_mut());
        return;
    }
    if let Some(notice) = &app.content_notice {
        let text = format!(
            "{}\n\nEnter to acknowledge. Esc to quit.",
            notice.join("\n\n")
        );
        frame.render_widget(
            Paragraph::new(text)
                .style(Style::default().fg(app.theme.text).bg(app.theme.background))
                .block(Block::bordered().title("Campaign content notice"))
                .wrap(Wrap { trim: false }),
            frame.area(),
        );
    } else if app.screen == Screen::StartMenu {
        render_start_menu(frame, app);
    } else {
        // The live terminal size determines the layout after every resize.
        match mode_for(frame.area()) {
            LayoutMode::TooSmall => render_size_warning(frame, app.theme),
            LayoutMode::Compact => render_compact(frame, app),
            LayoutMode::Standard => render_standard(frame, app),
        }
    }
    app.settings.apply(frame.buffer_mut());
}

/// Renders a full-screen warning when the terminal is too small to play.
fn render_size_warning(frame: &mut Frame, theme: Theme) {
    let area = frame.area();

    let message = Text::from(vec![
        Line::from("Storyforge needs at least 80 columns x 24 rows."),
        Line::from(format!("Current size: {} x {}", area.width, area.height)),
        Line::from("Resize the terminal or press q to quit."),
    ]);

    let paragraph = Paragraph::new(message)
        .alignment(Alignment::Center)
        .style(Style::default().fg(theme.text).bg(theme.background))
        .block(
            Block::default()
                .title("Storyforge")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.danger)),
        );

    frame.render_widget(paragraph, area);
}

/// Campaign loader and start menu shown before any campaign state is opened.
fn render_start_menu(frame: &mut Frame, app: &App) {
    let theme = app.theme;
    let [main_area, footer_area] =
        Layout::vertical([Constraint::Min(12), Constraint::Length(3)]).areas(frame.area());
    let main_block = Block::bordered().border_style(Style::default().fg(theme.accent));
    let main_inner = main_block.inner(main_area);
    frame.render_widget(main_block, main_area);
    let [logo_area, menu_area] =
        Layout::vertical([Constraint::Percentage(68), Constraint::Min(5)]).areas(main_inner);
    let [_, logo_area, _] = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Percentage(62),
        Constraint::Fill(1),
    ])
    .areas(logo_area);
    frame.render_widget(
        Block::default().style(Style::default().bg(theme.background)),
        logo_area,
    );
    frame.render_widget(
        Paragraph::new("[ STORYFORGE ]\nTUI D&D TOOL")
            .alignment(Alignment::Center)
            .style(Style::default().fg(theme.text).bg(theme.background)),
        logo_area,
    );

    let (items, selected) = match app.start_menu_page {
        StartMenuPage::Home => (
            vec![
                "New campaign".to_owned(),
                "Load campaign".to_owned(),
                "Exit".to_owned(),
            ],
            app.start_menu_selected,
        ),
        StartMenuPage::Campaigns(_) => {
            let items = if app.campaign_choices.is_empty() {
                vec!["No campaigns found".to_owned()]
            } else {
                app.campaign_choices
                    .iter()
                    .map(|choice| {
                        let status = choice.error.as_deref().map_or_else(
                            || format!("ruleset: {}", choice.ruleset),
                            |error| format!("unavailable: {error}"),
                        );
                        format!("{}  | {status}", choice.title)
                    })
                    .collect()
            };
            (items, app.campaign_selected)
        }
    };
    let mut list_state = ListState::default();
    list_state.select(Some(selected.min(items.len().saturating_sub(1))));
    let items = items
        .into_iter()
        .enumerate()
        .map(|(index, item)| {
            let marker = if index == selected { "> " } else { "  " };
            ListItem::new(
                Line::from(format!("{marker}{item}"))
                    .alignment(Alignment::Center)
                    .style(if index == selected {
                        Style::default().fg(theme.primary)
                    } else {
                        Style::default().fg(theme.text)
                    }),
            )
        })
        .collect::<Vec<_>>();
    let list = List::new(items).highlight_style(Style::default().fg(theme.primary));
    frame.render_stateful_widget(list, menu_area, &mut list_state);
    let mut scrollbar_state =
        ScrollbarState::new(app.campaign_choices.len().max(3)).position(selected);
    frame.render_stateful_widget(
        Scrollbar::default().orientation(ScrollbarOrientation::VerticalRight),
        menu_area,
        &mut scrollbar_state,
    );

    let hint = match app.start_menu_page {
        StartMenuPage::Home => "[Up/Down]",
        StartMenuPage::Campaigns(_) => "[Up/Down]  [Enter] Open  [Esc] Back",
    };
    let footer = Paragraph::new(app.creation_message.as_deref().unwrap_or(hint))
        .alignment(Alignment::Center)
        .style(Style::default().fg(if app.creation_message.is_some() {
            theme.danger
        } else {
            theme.muted
        }))
        .block(Block::bordered().border_style(Style::default().fg(theme.accent)));
    frame.render_widget(footer, footer_area);
}

/// Compact layout for smaller terminals: header, combined story/actions area,
/// one selected detail tab, and footer.
fn render_compact(frame: &mut Frame, app: &App) {
    let area = frame.area();

    let [header_area, body_area, footer_area] = vertical_main_layout(area);

    render_header(frame, header_area, app);
    render_compact_body(frame, body_area, app);
    render_footer(frame, footer_area, app);
}

/// Standard layout for full-size terminals: header, body split into a story
/// panel and a four-column detail panel, and footer.
fn render_standard(frame: &mut Frame, app: &App) {
    let area = frame.area();

    let [header_area, body_area, footer_area] = vertical_main_layout(area);

    render_header(frame, header_area, app);
    render_standard_body(frame, body_area, app);
    render_footer(frame, footer_area, app);
}

/// Renders the animated reveal followed by the retained, scrollable roll log.
fn render_dice_tray(frame: &mut Frame, area: Rect, app: &App) {
    let focused = app.focus == Focus::Quest;
    let theme = if focused { app.theme } else { app.theme.dim() };
    let background = theme.secondary;
    let foreground = theme.primary;
    let accent = if focused { theme.focus } else { theme.accent };
    let mut lines = vec![String::new(), "LIVE ROLL SURFACE".to_owned()];

    if let Some((roll, phase)) = app.dice_tray.animation() {
        lines.push(format!("Rolling: {}", roll.notation()));
        lines.extend(animated_dice_lines(roll, phase));
        lines.push(format!("Modifier: {:+}", roll.request.modifier));
        lines.push(format!("TOTAL: {}", roll.total));
        lines.push(roll.summary());
    } else {
        lines.push("No roll in motion.".to_owned());
    }
    lines.extend([String::new(), "ROLL HISTORY".to_owned()]);
    if app.dice_tray.history.is_empty() {
        lines.push("No dice have been rolled yet.".to_owned());
    } else {
        lines.extend(
            app.dice_tray
                .history
                .iter()
                .rev()
                .map(storyforge_core::DiceRoll::summary),
        );
    }
    lines.extend([
        String::new(),
        "[v] close  [j/k] focus  [Up/Down] scroll when focused".to_owned(),
    ]);

    let block = Block::default()
        .title(" DICE TRAY ")
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(accent))
        .style(Style::default().fg(foreground).bg(background));
    let text = Text::from(lines.join("\n"));
    let inner_width = area.width.saturating_sub(2);
    let inner_height = area.height.saturating_sub(2);
    let content_lines = wrapped_line_count(&text, inner_width);
    let scroll = app
        .dice_tray
        .scroll
        .min(content_lines.saturating_sub(inner_height));
    let paragraph = Paragraph::new(text)
        .style(Style::default().fg(foreground).bg(background))
        .block(block)
        .wrap(Wrap { trim: false })
        .scroll((scroll, 0));
    frame.render_widget(paragraph, area);
    let mut scrollbar_state = ScrollbarState::new(usize::from(content_lines.max(inner_height)))
        .position(usize::from(scroll));
    frame.render_stateful_widget(
        Scrollbar::default().orientation(ScrollbarOrientation::VerticalRight),
        area,
        &mut scrollbar_state,
    );
}

/// Produces a small ASCII die for every die in the active result.
fn animated_dice_lines(roll: &storyforge_core::DiceRoll, phase: u8) -> Vec<String> {
    let values = roll
        .dice
        .iter()
        .enumerate()
        .map(|(index, die)| {
            let value = if phase >= 6 {
                die.value
            } else {
                let step = u16::from(phase) + u16::try_from(index * 3).unwrap_or_default();
                u8::try_from(step % u16::from(die.sides) + 1).unwrap_or(1)
            };
            format!("| {value:>3} |")
        })
        .collect::<Vec<_>>();
    let top = values
        .iter()
        .map(|_| "+-----+")
        .collect::<Vec<_>>()
        .join(" ");
    let middle = values.join(" ");
    vec![top.clone(), middle, top]
}

/// Formats a selected creation choice with the authored consequence text.
fn creation_summary(app: &App, id: &storyforge_core::ContentId) -> String {
    let description = app.creation_description(id);
    if description.is_empty() {
        app.creation_title(id)
    } else {
        format!("{} - {description}", app.creation_title(id))
    }
}

/// Splits the full frame into header, body, and footer.
///
/// The body gets the remaining space, but we enforce a minimum so tiny
/// terminals fall back to the `TooSmall` warning before reaching this code.
fn vertical_main_layout(area: Rect) -> [Rect; 3] {
    let parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(BAR_HEIGHT),
            Constraint::Min(MIN_BODY_HEIGHT),
            Constraint::Length(BAR_HEIGHT),
        ])
        .split(area);

    [parts[0], parts[1], parts[2]]
}

/// Top bar with the app title and keyboard hints.
fn render_header(frame: &mut Frame, area: Rect, app: &App) {
    let theme = app.theme;

    let hint = Line::from(vec![
        Span::styled("q/Esc", Style::default().fg(theme.focus)),
        Span::styled(" quit  ", Style::default().fg(theme.muted)),
        Span::styled("c/l/m/b/I/p/u/?", Style::default().fg(theme.focus)),
        Span::styled(" screens  ", Style::default().fg(theme.muted)),
        Span::styled("i", Style::default().fg(theme.focus)),
        Span::styled(" sidebar  ", Style::default().fg(theme.muted)),
        Span::styled("v", Style::default().fg(theme.focus)),
        Span::styled(" dice  ", Style::default().fg(theme.muted)),
        Span::styled("j/k", Style::default().fg(theme.focus)),
        Span::styled(" focus  ", Style::default().fg(theme.muted)),
        Span::styled("t", Style::default().fg(theme.focus)),
        Span::styled(" theme", Style::default().fg(theme.muted)),
    ]);

    let title = if let Some(alignment) = app.engine.headmaster_alignment() {
        format!("Headmaster control · {alignment}")
    } else if app.creation.draft.name.trim().is_empty() {
        format!("Storyforge - {}", app.theme_id.name())
    } else {
        format!(
            "{} - Storyforge - {}",
            app.creation.draft.name.trim(),
            app.theme_id.name()
        )
    };

    let block = Block::default()
        .title(title.as_str())
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent))
        .border_type(BorderType::Rounded);

    let header = Paragraph::new(hint)
        .alignment(Alignment::Left)
        .style(Style::default().fg(theme.text).bg(theme.background))
        .block(block);

    frame.render_widget(header, area);
}

/// Bottom bar showing discrete spell-slot and sorcery-point counts.
fn render_footer(frame: &mut Frame, area: Rect, app: &App) {
    let theme = app.theme;
    let mut spans: Vec<Span> = Vec::new();

    // Keep the inventory's item actions visible while that screen is active.
    if app.screen == Screen::Shop {
        spans.extend([
            Span::styled("Tab", Style::default().fg(theme.focus)),
            Span::styled(" mode  ", Style::default().fg(theme.muted)),
            Span::styled("↑/↓", Style::default().fg(theme.focus)),
            Span::styled(" select  ", Style::default().fg(theme.muted)),
            Span::styled("←/→", Style::default().fg(theme.focus)),
            Span::styled(" qty  ", Style::default().fg(theme.muted)),
            Span::styled("Enter", Style::default().fg(theme.focus)),
            Span::styled(" trade  ", Style::default().fg(theme.muted)),
            Span::styled("Esc", Style::default().fg(theme.focus)),
            Span::styled(" back", Style::default().fg(theme.muted)),
        ]);
    } else if app.screen == Screen::Spellbook {
        render_spellbook_footer_controls(&mut spans, app, theme);
    } else if app.screen == Screen::LevelUp {
        render_level_up_footer_controls(&mut spans, app, theme);
    } else if app.screen == Screen::Journal {
        spans.push(Span::raw("←/→ category   ↑/↓ scroll   Esc return"));
    } else if app.screen == Screen::LongRest {
        spans.push(Span::raw(
            "↑/↓ select   Enter toggle spell   r confirm rest   Esc cancel",
        ));
    } else if app.screen == Screen::ShortRest {
        spans.push(Span::raw(
            "↑/↓ select   Enter add one   Backspace remove   R rest   Esc cancel",
        ));
    } else if app.screen == Screen::Puzzles {
        spans.push(Span::raw(
            "←/→ puzzle  ↑/↓ action  j/k scroll  Enter select  Backspace undo  Esc back",
        ));
    } else if app.screen == Screen::Exams {
        spans.push(Span::raw(
            "←/→ exam  ↑/↓ action  j/k scroll  Enter select  Esc back",
        ));
    } else if app.screen == Screen::Inventory {
        if app.identification_pending.is_some() {
            spans.push(Span::raw("←/→ slot   Enter identify   Esc cancel"));
            return;
        }
        spans.push(Span::styled("↑/↓", Style::default().fg(theme.focus)));
        spans.push(Span::styled(" select  ", Style::default().fg(theme.muted)));
        spans.push(Span::styled("Enter", Style::default().fg(theme.focus)));
        spans.push(Span::styled(
            " use/equip/attune  ",
            Style::default().fg(theme.muted),
        ));
        spans.push(Span::styled("x", Style::default().fg(theme.focus)));
        spans.push(Span::styled(
            " unattune  ",
            Style::default().fg(theme.muted),
        ));
        spans.push(Span::styled("Y", Style::default().fg(theme.focus)));
        spans.push(Span::styled(
            " identify  ",
            Style::default().fg(theme.muted),
        ));
        spans.push(Span::styled("Esc", Style::default().fg(theme.focus)));
        spans.push(Span::styled(" return", Style::default().fg(theme.muted)));
    } else if app.screen == Screen::RecipeChoices {
        spans.push(Span::raw("↑/↓ choose   Enter select recipe   Esc back"));
    } else if app.screen == Screen::Ciphers {
        spans.push(Span::raw(if app.cipher_editing.is_some() {
            "Type text   Enter confirm   Esc cancel"
        } else {
            "↑/↓ choose   ←/→ scroll details   Enter select   Esc back"
        }));
    } else if app.screen == Screen::MetamorphMagic {
        spans.push(Span::raw(if app.metamorph_editing {
            "Type appearance   Enter confirm   Esc cancel"
        } else {
            "↑/↓ choose   Enter use action   Esc back"
        }));
    } else if app.screen == Screen::ConditionAppearance {
        spans.push(Span::raw(if app.appearance_editor.editing {
            "Type appearance   Enter confirm   Esc cancel"
        } else {
            "↑/↓ choose   Enter edit   Esc back"
        }));
    } else if app.screen == Screen::WorldConditions {
        spans.push(Span::raw("↑/↓ choose   Enter dismiss   Esc back"));
    } else {
        spans.extend(render_character_footer(app, theme));
    }

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent));

    let footer = Paragraph::new(Line::from(spans))
        .style(Style::default().fg(theme.text).bg(theme.background))
        .block(block);

    frame.render_widget(footer, area);
}

fn render_character_footer(app: &App, theme: Theme) -> Vec<Span<'static>> {
    let state = app.engine.state();
    let derived = derived_player(app);
    let player_hp = state
        .player_character
        .as_ref()
        .map(|character| character.hp);
    let mut spans = Vec::new();

    if let Some(derived) = derived.as_ref() {
        let (current, maximum) = current_hit_points(
            &derived.resources,
            derived_value(derived, "core.derived.max_hit_points"),
            player_hp,
            app.campaign
                .as_ref()
                .and_then(|campaign| campaign.ruleset.catalog.exhaustion.as_ref()),
            derived.exhaustion_levels,
        );
        spans.push(Span::styled("HP ", Style::default().fg(theme.muted)));
        spans.push(Span::styled(
            format!("{current}/{maximum}"),
            Style::default().fg(theme.success),
        ));
    } else if let Some(character) = state.player_character.as_ref() {
        spans.push(Span::styled("HP ", Style::default().fg(theme.muted)));
        spans.push(Span::styled(
            character.hp.to_string(),
            Style::default().fg(theme.success),
        ));
    } else {
        spans.push(Span::styled("HP --/--", Style::default().fg(theme.muted)));
    }

    spans.push(Span::styled(" | SLOTS ", Style::default().fg(theme.muted)));
    for (level, current, maximum) in
        footer_spell_slots(derived.as_ref(), state.player_character.as_ref())
    {
        spans.push(Span::styled(
            format!("{level}:{current}/{maximum}  "),
            Style::default().fg(if current == 0 {
                theme.danger
            } else {
                theme.text
            }),
        ));
    }
    if spans
        .last()
        .is_some_and(|span| span.content.as_ref() == " | SLOTS ")
    {
        spans.push(Span::styled("--", Style::default().fg(theme.muted)));
    }
    if app.settings.persistent_hints {
        spans.extend([
            Span::styled(" | ", Style::default().fg(theme.muted)),
            Span::styled("j/k", Style::default().fg(theme.focus)),
            Span::styled(" focus  ", Style::default().fg(theme.muted)),
            Span::styled("w/a/s/d", Style::default().fg(theme.focus)),
            Span::styled(" move  ", Style::default().fg(theme.muted)),
            Span::styled("t", Style::default().fg(theme.focus)),
            Span::styled(" theme", Style::default().fg(theme.muted)),
        ]);
    }
    spans
}

fn derived_player(app: &App) -> Option<DerivedCharacter> {
    let state = app.engine.state();
    let character = state.character.as_ref()?;
    let campaign = app.campaign.as_ref()?;
    derive_character_in_world(
        character,
        &campaign.ruleset.catalog,
        &state.inventory,
        &state.equipment,
        state.world.as_ref(),
    )
    .ok()
}

/// Prefers ruleset-derived slots, falling back to the legacy character shape.
fn footer_spell_slots(
    derived: Option<&DerivedCharacter>,
    legacy: Option<&PlayerCharacter>,
) -> Vec<(u8, i32, i32)> {
    let slots = if let Some(derived) = derived {
        derived
            .spell_slots
            .iter()
            .map(|(level, slot)| (*level, slot.current, slot.maximum))
            .collect::<Vec<_>>()
    } else if let Some(legacy) = legacy {
        legacy
            .spellcasting
            .slots
            .iter()
            .enumerate()
            .map(|(index, slot)| {
                (
                    u8::try_from(index + 1).unwrap_or(u8::MAX),
                    i32::from(slot.remaining),
                    i32::from(slot.maximum),
                )
            })
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    slots
        .into_iter()
        .filter(|(_, _, maximum)| *maximum > 0)
        .collect()
}

fn render_spellbook_footer_controls(spans: &mut Vec<Span>, app: &App, theme: Theme) {
    spans.push(Span::styled("↑/↓", Style::default().fg(theme.focus)));
    spans.push(Span::styled(" select  ", Style::default().fg(theme.muted)));
    if app.spellbook_casting() {
        if app.spellbook_casting_ritual() {
            spans.extend([
                Span::styled("Enter", Style::default().fg(theme.focus)),
                Span::styled(" cast ritual  ", Style::default().fg(theme.muted)),
                Span::styled("Esc", Style::default().fg(theme.focus)),
                Span::styled(" cancel", Style::default().fg(theme.muted)),
            ]);
            return;
        }
        spans.extend([
            Span::styled("Enter", Style::default().fg(theme.focus)),
            Span::styled(" cast  ", Style::default().fg(theme.muted)),
            Span::styled("g", Style::default().fg(theme.focus)),
            Span::styled(" Metamagic  ", Style::default().fg(theme.muted)),
        ]);
        if app.spellbook_cast_fierce_spell_available() {
            spans.extend([
                Span::styled("h", Style::default().fg(theme.focus)),
                Span::styled(" Fierce Spell  ", Style::default().fg(theme.muted)),
            ]);
        }
        if app.spellbook_cast_resistant_spell_available() {
            spans.extend([
                Span::styled("r", Style::default().fg(theme.focus)),
                Span::styled(" Resistant Spell  ", Style::default().fg(theme.muted)),
            ]);
        }
        spans.extend([
            Span::styled("Tab", Style::default().fg(theme.focus)),
            Span::styled(" target  ", Style::default().fg(theme.muted)),
            Span::styled("←/→", Style::default().fg(theme.focus)),
            Span::styled(" cast mode  ", Style::default().fg(theme.muted)),
            Span::styled("Esc", Style::default().fg(theme.focus)),
            Span::styled(" cancel", Style::default().fg(theme.muted)),
        ]);
        return;
    }
    spans.push(Span::styled("z", Style::default().fg(theme.focus)));
    spans.push(Span::styled(" cast  ", Style::default().fg(theme.muted)));
    if app.spellbook_can_cast_selected_as_ritual() {
        spans.extend([
            Span::styled("y", Style::default().fg(theme.focus)),
            Span::styled(" ritual  ", Style::default().fg(theme.muted)),
        ]);
    }
    if matches!(
        app.spellbook_preparation_policy(),
        Ok(Some(SpellPreparation::Prepared { .. }))
    ) {
        spans.push(Span::styled("r", Style::default().fg(theme.focus)));
        spans.push(Span::styled(
            " long rest  ",
            Style::default().fg(theme.muted),
        ));
    }
    spans.push(Span::styled("Esc", Style::default().fg(theme.focus)));
    spans.push(Span::styled(" return", Style::default().fg(theme.muted)));
}

fn render_level_up_footer_controls(spans: &mut Vec<Span>, app: &App, theme: Theme) {
    if let Some(workflow) = app.level_up.as_ref() {
        let modes = app.level_up_modes();
        let selected_mode = modes
            .iter()
            .position(|mode| *mode == workflow.mode)
            .map_or(0, |index| index + 1);
        spans.extend([
            Span::styled("↑/↓", Style::default().fg(theme.focus)),
            Span::styled(" select  ", Style::default().fg(theme.muted)),
            Span::styled("Enter", Style::default().fg(theme.focus)),
            Span::styled(" choose/apply  ", Style::default().fg(theme.muted)),
            Span::styled("Tab", Style::default().fg(theme.focus)),
            Span::styled(
                format!(" section {selected_mode}/{}  ", modes.len()),
                Style::default().fg(theme.muted),
            ),
            Span::styled("Backspace", Style::default().fg(theme.focus)),
            Span::styled(" undo  ", Style::default().fg(theme.muted)),
        ]);
    }
    spans.push(Span::styled("Esc", Style::default().fg(theme.focus)));
    spans.push(Span::styled(" cancel", Style::default().fg(theme.muted)));
}

/// Compact body: story on top, then the currently selected tab.
///
/// A small actions preview is rendered between them unless the selected tab
/// itself is already showing Actions, so the same content never appears twice.
fn render_compact_body(frame: &mut Frame, area: Rect, app: &App) {
    if render_focused_screen(frame, area, app) {
        return;
    }

    let actions_in_tab = app.selected_tab.is_multiple_of(4);

    // Resolve the main body area first. When the inventory sidebar is open it
    // takes a slice of `area` and we render the sidebar immediately.
    let main_area = if app.character_open {
        let [sidebar_area, main_area] = character_split(area, mode_for(frame.area()));
        render_character_sidebar(frame, sidebar_area, app);
        main_area
    } else if app.screen == Screen::Creation && app.creation_details_open {
        let [main_area, sidebar_area] = inventory_split(area, mode_for(frame.area()));
        render_creation_details_panel(frame, sidebar_area, app);
        main_area
    } else if app.inventory_open {
        let [main_area, inventory_area] = inventory_split(area, mode_for(frame.area()));
        render_inventory_panel(frame, inventory_area, app);
        main_area
    } else {
        area
    };

    if actions_in_tab {
        let [story_area, tab_area]: [Rect; 2] =
            Layout::vertical([Constraint::Percentage(40), Constraint::Min(8)]).areas(main_area);

        render_story_panel(frame, story_area, app);
        render_selected_tab(frame, tab_area, app);
    } else {
        // `Layout::areas()` returns `[Rect; N]` through a const generic. The
        // compiler can't infer `N` from the constraints alone, so the type
        // annotation has to be explicit. Using an array here also gives a
        // compile-time guarantee that the layout produces exactly three regions.
        let [story_area, actions_area, tab_area]: [Rect; 3] = Layout::vertical([
            Constraint::Percentage(40),
            Constraint::Length(5),
            Constraint::Min(8),
        ])
        .areas(main_area);

        render_story_panel(frame, story_area, app);
        render_actions_panel(frame, actions_area, app);
        render_selected_tab(frame, tab_area, app);
    }
}

/// Standard body: large story panel on top, four-column detail grid below.
fn render_standard_body(frame: &mut Frame, area: Rect, app: &App) {
    if render_focused_screen(frame, area, app) {
        return;
    }
    if app.character_open {
        let [sidebar_area, main_area] = character_split(area, mode_for(frame.area()));
        let [story_area, detail_area]: [Rect; 2] =
            Layout::vertical([Constraint::Percentage(45), Constraint::Percentage(55)])
                .areas(main_area);
        render_story_panel(frame, story_area, app);
        render_detail_grid(frame, detail_area, app);
        render_character_sidebar(frame, sidebar_area, app);
    } else if app.screen == Screen::Creation && app.creation_details_open {
        let [main_area, sidebar_area] = inventory_split(area, mode_for(frame.area()));
        let [story_area, detail_area]: [Rect; 2] =
            Layout::vertical([Constraint::Percentage(45), Constraint::Percentage(55)])
                .areas(main_area);
        render_story_panel(frame, story_area, app);
        render_detail_grid(frame, detail_area, app);
        render_creation_details_panel(frame, sidebar_area, app);
    } else if app.inventory_open {
        let [main_area, inventory_area] = inventory_split(area, mode_for(frame.area()));

        let [story_area, detail_area]: [Rect; 2] =
            Layout::vertical([Constraint::Percentage(45), Constraint::Percentage(55)])
                .areas(main_area);

        render_story_panel(frame, story_area, app);
        render_detail_grid(frame, detail_area, app);
        render_inventory_panel(frame, inventory_area, app);
    } else {
        let [story_area, detail_area]: [Rect; 2] =
            Layout::vertical([Constraint::Percentage(45), Constraint::Percentage(55)]).areas(area);

        render_story_panel(frame, story_area, app);
        render_detail_grid(frame, detail_area, app);
    }
}

fn render_focused_screen(frame: &mut Frame, area: Rect, app: &App) -> bool {
    match app.screen {
        Screen::Campaign => render_campaign_screen(frame, area, app),
        Screen::Investigations => render_investigations_screen(frame, area, app),
        Screen::Companions => render_companions_screen(frame, area, app),
        Screen::Factions => render_factions_screen(frame, area, app),
        Screen::Regions => render_regions_screen(frame, area, app),
        Screen::CompanionPlanner => render_companion_planner(frame, area, app),
        Screen::Relationships => render_relationships_screen(frame, area, app),
        Screen::Planner => render_planner_screen(frame, area, app),
        Screen::Cohorts => render_cohorts_screen(frame, area, app),
        Screen::School | Screen::Resources | Screen::Wait | Screen::Puzzles | Screen::Exams => {
            render_time_action_screen(frame, area, app);
        }
        Screen::LongRest => render_long_rest_screen(frame, area, app),
        Screen::ShortRest => render_short_rest_screen(frame, area, app),
        Screen::Journal => render_journal_screen(frame, area, app),
        Screen::Ciphers => render_cipher_screen(frame, area, app),
        Screen::Shop => render_shop_screen(frame, area, app),
        Screen::Inventory => render_inventory_screen(frame, area, app),
        Screen::Spellbook => render_spellbook_screen(frame, area, app),
        Screen::LevelUp => render_level_up_screen(frame, area, app),
        _ => return false,
    }
    true
}

fn render_time_action_screen(frame: &mut Frame, area: Rect, app: &App) {
    if app.screen == Screen::Exams
        && let Some(pending) = &app.pending_inspiration
    {
        render_pane(
            frame,
            area,
            "Heroic Inspiration",
            inspiration_text(pending),
            app.theme,
            true,
            0,
        );
        return;
    }
    let action_height = match app.screen {
        Screen::Wait => 10,
        _ => 8,
    };
    let [details, actions] =
        Layout::vertical([Constraint::Min(8), Constraint::Length(action_height)]).areas(area);
    render_story_panel(frame, details, app);
    render_actions_panel(frame, actions, app);
}

fn render_planner_screen(frame: &mut Frame, area: Rect, app: &App) {
    render_pane(
        frame,
        area,
        "World planner",
        planner_text(app),
        app.theme,
        true,
        app.scroll.story,
    );
}

fn render_cohorts_screen(frame: &mut Frame, area: Rect, app: &App) {
    render_pane(
        frame,
        area,
        "Cohort standings",
        cohort_text(app),
        app.theme,
        true,
        app.scroll.story,
    );
}

fn render_relationships_screen(frame: &mut Frame, area: Rect, app: &App) {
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
            let score = actor.attitude.score(&axes);
            let band = score.and_then(|score| actor.attitude.band(score));
            let attitude = band.map_or_else(|| "Unknown".to_owned(), |band| format!("{band:?}"));
            text.push(format!("{} ({}) · {attitude}", actor.name, actor.pronouns));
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

fn known_rumor_lines(app: &App) -> Vec<String> {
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

fn companion_planner_details(app: &App) -> String {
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

fn render_companion_planner(frame: &mut Frame, area: Rect, app: &App) {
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

fn regional_details(app: &App) -> String {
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

fn render_regions_screen(frame: &mut Frame, area: Rect, app: &App) {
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

fn render_factions_screen(frame: &mut Frame, area: Rect, app: &App) {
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

fn faction_details(app: &App, faction: &storyforge_core::FactionDefinition) -> String {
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

fn secret_journal_text(app: &App) -> String {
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

fn render_investigations_screen(frame: &mut Frame, area: Rect, app: &App) {
    if let Some(pending) = &app.pending_inspiration {
        render_pane(
            frame,
            area,
            "Heroic Inspiration",
            inspiration_text(pending),
            app.theme,
            true,
            0,
        );
        return;
    }
    let [actions, details] =
        Layout::vertical([Constraint::Length(10), Constraint::Min(3)]).areas(area);
    let sources = app.investigation_sources();
    let mut lines = Vec::new();
    for (index, source) in sources
        .iter()
        .enumerate()
        .skip(app.secret_selected.saturating_sub(3))
        .take(4)
    {
        lines.push(format!(
            "{} {}",
            if index == app.secret_selected {
                ">"
            } else {
                " "
            },
            source.label
        ));
    }
    if lines.is_empty() {
        lines.push("No investigations available here.".into());
    }
    lines.push("↑/↓ select  Enter investigate  Esc return".into());
    if sources
        .get(app.secret_selected)
        .is_some_and(|source| app.engine.can_use_investigation_foresight(&source.id))
        && let Some(hint) = foresight_story_hint(app.engine.state(), "this investigation")
    {
        lines.push(hint.trim().to_owned());
    }
    render_pane(
        frame,
        actions,
        "Investigations",
        lines.join("\n"),
        app.theme,
        true,
        0,
    );
    let mut details_text = secret_journal_text(app);
    if let Some(message) = &app.creation_message {
        details_text = format!("{message}\n\n{details_text}");
    }
    render_pane(
        frame,
        details,
        "Recorded testimony",
        details_text,
        app.theme,
        false,
        app.scroll.story,
    );
}

fn render_campaign_screen(frame: &mut Frame, area: Rect, app: &App) {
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

fn companion_action_lines(app: &App, name: &str, count: usize) -> String {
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

fn render_companions_screen(frame: &mut Frame, area: Rect, app: &App) {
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

fn cohort_text(app: &App) -> String {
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

/// Splits a body area into a main region and an inventory sidebar.
///
/// The sidebar width follows the requested ratios:
/// - Standard layout: one third of the width.
/// - Compact layout: one half of the width.
/// - Too-small layout: seven eighths of the width.
///
/// The too-small branch is a fallback. The `TooSmall` warning normally
/// renders instead of the body, so this branch is rarely visible.
fn inventory_split(area: Rect, mode: LayoutMode) -> [Rect; 2] {
    let inventory_width = match mode {
        LayoutMode::Standard => area.width / 3,
        LayoutMode::Compact => area.width / 2,
        LayoutMode::TooSmall => area.width * 7 / 8,
    };
    let main_width = area.width.saturating_sub(inventory_width);

    Layout::horizontal([
        Constraint::Length(main_width),
        Constraint::Length(inventory_width),
    ])
    .areas(area)
}

/// Splits the body with the full character mirror on the left.
fn character_split(area: Rect, mode: LayoutMode) -> [Rect; 2] {
    let character_width = match mode {
        LayoutMode::Standard => area.width / 3,
        LayoutMode::Compact => area.width / 2,
        LayoutMode::TooSmall => area.width / 8,
    };
    let main_width = area.width.saturating_sub(character_width);

    Layout::horizontal([
        Constraint::Length(character_width),
        Constraint::Length(main_width),
    ])
    .areas(area)
}

/// Renders the inventory sidebar with a temporary placeholder item list.
fn render_inventory_panel(frame: &mut Frame, area: Rect, app: &App) {
    let theme = app.theme;
    let focused = app.focus == Focus::Inventory;
    let entries = app.inventory_entries();
    let mut lines = vec![String::new()];
    for (index, item) in entries.iter().enumerate() {
        let marker = if index == app.inventory_selected {
            ">"
        } else {
            " "
        };
        let source = match item.source {
            InventoryEntrySource::StartingKit => "starting",
            InventoryEntrySource::Carried => "carried",
        };
        lines.push(format!(
            "{marker} {} × {} ({source})",
            item.quantity, item.title
        ));
    }
    if entries.is_empty() {
        lines.push("No starting or carried items.".to_owned());
    }
    lines.push(String::new());
    lines.push("[Up/Down] Select  [i] Close".to_owned());

    render_pane(
        frame,
        area,
        "Inventory",
        lines.join("\n"),
        theme,
        focused,
        0,
    );
}

/// Renders starting grants and runtime inventory beside the selected item's details.
fn render_inventory_screen(frame: &mut Frame, area: Rect, app: &App) {
    let [list_area, details_area] =
        Layout::horizontal([Constraint::Percentage(42), Constraint::Percentage(58)]).areas(area);
    let entries = app.inventory_entries();
    render_pane(
        frame,
        list_area,
        "Starting Kit & Inventory",
        inventory_list_text(app, &entries),
        app.theme,
        app.focus == Focus::Inventory,
        0,
    );

    render_pane(
        frame,
        details_area,
        "Item Details",
        inventory_entry_details(app, entries.get(app.inventory_selected)),
        app.theme,
        app.focus == Focus::Actions,
        0,
    );
}

/// Renders campaign-authored shops with buy/sell lists and current quote details.
fn render_shop_screen(frame: &mut Frame, area: Rect, app: &App) {
    let [list_area, details_area] =
        Layout::horizontal([Constraint::Percentage(42), Constraint::Percentage(58)]).areas(area);
    render_pane(
        frame,
        list_area,
        match app.shop_mode {
            ShopMode::Buy => "Shop - Buy",
            ShopMode::Sell => "Shop - Sell",
        },
        shop_list_text(app),
        app.theme,
        app.focus == Focus::Actions,
        0,
    );
    render_pane(
        frame,
        details_area,
        "Offer Details",
        shop_entry_details(app),
        app.theme,
        app.focus == Focus::Character,
        0,
    );
}

/// Renders known spells with details and profile-authorized preparation controls.
fn render_spellbook_screen(frame: &mut Frame, area: Rect, app: &App) {
    let [list_area, details_area] =
        Layout::horizontal([Constraint::Percentage(42), Constraint::Percentage(58)]).areas(area);
    render_pane(
        frame,
        list_area,
        "Known Spells",
        spellbook_list_text(app),
        app.theme,
        app.focus == Focus::Actions,
        0,
    );
    render_pane(
        frame,
        details_area,
        "Spell Details",
        spellbook_entry_details(app),
        app.theme,
        app.focus == Focus::Character,
        0,
    );
}

fn render_short_rest_screen(frame: &mut Frame, area: Rect, app: &App) {
    let Some(draft) = &app.short_rest else {
        return;
    };
    let hit_dice = app.engine.short_rest_hit_dice_choices();
    let slots = app.engine.short_rest_slot_recovery_options();
    let [list_area, details_area] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(area);
    if draft.mode != ShortRestMode::Rest {
        render_short_rest_exchange(frame, list_area, details_area, app, draft);
        return;
    }
    let mut lines = Vec::new();
    let cursor = |index| if index == draft.selected { '>' } else { ' ' };
    for dice in hit_dice {
        lines.push(format!(
            "{} Roll d{} Hit Die  ({} remaining)",
            cursor(lines.len()),
            dice.sides,
            dice.available
        ));
    }
    if let Some(options) = &slots {
        for (&level, &available) in &options.available {
            let selected = draft.slots.get(&level).copied().unwrap_or_default();
            lines.push(format!(
                "{} Level {level}  {selected}/{available} selected",
                cursor(lines.len())
            ));
        }
    }
    if !app.engine.short_rest_spell_exchanges().is_empty() {
        lines.push(format!("{} Memorize Spell", cursor(lines.len())));
    }
    render_pane_with_selected_line(
        frame,
        list_area,
        "Rest Choices",
        lines.join("\n"),
        PaneRenderOptions {
            theme: app.theme,
            focused: true,
            scroll_offset: 0,
            selected_line: Some(draft.selected),
        },
    );
    let mut details = vec![
        "Enter  Roll a Hit Die or add a slot".to_owned(),
        "Backspace  Remove a staged slot".to_owned(),
        "R  Finish short rest".to_owned(),
        "Esc  Cancel".to_owned(),
    ];
    if draft.hit_dice > 0 {
        details.insert(0, format!("Hit Dice rolled: {}", draft.hit_dice));
    }
    if let Some(options) = slots {
        details.insert(0, format!("Recovery budget {}", options.budget));
    }
    if let Some(exchange) = &draft.exchange {
        details.push(format!(
            "Exchange {} for {}",
            app.long_rest_spell_title(&exchange.previous),
            app.long_rest_spell_title(&exchange.replacement)
        ));
    }
    if let Some(message) = &app.creation_message {
        details.push(message.clone());
    }
    render_pane(
        frame,
        details_area,
        "Short Rest",
        details.join("\n"),
        app.theme,
        false,
        0,
    );
}

fn render_short_rest_exchange(
    frame: &mut Frame,
    list_area: Rect,
    details_area: Rect,
    app: &App,
    draft: &crate::app::ShortRestDraft,
) {
    let options = app.short_rest_exchange_spells();
    let list = options
        .iter()
        .enumerate()
        .map(|(index, spell)| {
            let cursor = if index == draft.selected { '>' } else { ' ' };
            format!("{cursor} {} (Lv {})", spell.title, spell.level)
        })
        .collect::<Vec<_>>()
        .join("\n");
    let title = if draft.mode == ShortRestMode::PreviousSpell {
        "Prepared Spell to Replace"
    } else {
        "New Prepared Spell"
    };
    render_pane_with_selected_line(
        frame,
        list_area,
        title,
        list,
        PaneRenderOptions {
            theme: app.theme,
            focused: true,
            scroll_offset: 0,
            selected_line: Some(draft.selected),
        },
    );
    let mut details = vec!["Enter  Select · Esc  Return".to_owned()];
    if let Some(spell) = options.get(draft.selected) {
        details.extend([
            String::new(),
            spell.title.clone(),
            spell.description.clone(),
        ]);
    }
    render_pane(
        frame,
        details_area,
        "Memorize Spell",
        details.join("\n"),
        app.theme,
        false,
        0,
    );
}

fn render_long_rest_screen(frame: &mut Frame, area: Rect, app: &App) {
    let Some(draft) = &app.long_rest else {
        return;
    };
    let [list_area, details_area] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(area);
    if draft.mode != LongRestMode::Preparation {
        render_long_rest_exchange(frame, list_area, details_area, app, draft);
        return;
    }
    let options = app.long_rest_spell_options();
    let list = if options.is_empty() {
        "No leveled spells available to prepare.".to_owned()
    } else {
        options
            .iter()
            .enumerate()
            .map(|(index, spell)| {
                let cursor = if index == draft.selected { '>' } else { ' ' };
                let selected = if draft.spells.contains(&spell.id) {
                    'x'
                } else {
                    ' '
                };
                format!("{cursor} [{selected}] {} (Lv {})", spell.title, spell.level)
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    render_pane_with_selected_line(
        frame,
        list_area,
        "Prepare Spells",
        list,
        PaneRenderOptions {
            theme: app.theme,
            focused: true,
            scroll_offset: 0,
            selected_line: Some(draft.selected),
        },
    );
    let mut details = Vec::new();
    if let Ok(Some(SpellPreparation::Prepared { capacity })) = app.spellbook_preparation_policy() {
        details.push(format!(
            "Prepared spells {}/{capacity}",
            app.long_rest_preparation_count()
        ));
    }
    details.push("Rest duration 8 hours".to_owned());
    if app.long_rest_cantrip_available() {
        details.push("x  Exchange one cantrip".to_owned());
    }
    if app.long_rest_mastery_available() && draft.mastery_exchange.is_none() {
        details.push("y  Exchange one mastered spell".to_owned());
    }
    if let Some(exchange) = &draft.exchange {
        details.push(format!(
            "Exchange {} for {}",
            app.long_rest_spell_title(&exchange.previous),
            app.long_rest_spell_title(&exchange.replacement)
        ));
        details.push("Backspace  Clear exchange".to_owned());
    }
    if let Some(exchange) = &draft.mastery_exchange {
        details.push(format!(
            "Mastery: {} for {}",
            app.long_rest_spell_title(&exchange.previous),
            app.long_rest_spell_title(&exchange.replacement)
        ));
        details.push("Backspace  Clear exchanges".to_owned());
    }
    details.push("Enter  Toggle spell · r  Finish · Esc  Cancel".to_owned());
    details.extend(quest_deadline_warnings(app, 480));
    if let Some(message) = &app.creation_message {
        details.push(message.clone());
    }
    if let Some(spell) = options.get(draft.selected) {
        details.extend([
            String::new(),
            spell.title.clone(),
            spell.description.clone(),
        ]);
    }
    render_pane(
        frame,
        details_area,
        "Long Rest",
        details.join("\n"),
        app.theme,
        false,
        0,
    );
}

fn render_long_rest_exchange(
    frame: &mut Frame,
    list_area: Rect,
    details_area: Rect,
    app: &App,
    draft: &crate::app::LongRestDraft,
) {
    let mastery = matches!(
        draft.mode,
        LongRestMode::PreviousMastery | LongRestMode::ReplacementMastery
    );
    let options = if mastery {
        app.long_rest_mastery_options()
    } else {
        app.long_rest_cantrip_options()
    };
    let list = options
        .iter()
        .enumerate()
        .map(|(index, spell)| {
            let cursor = if index == draft.selected { '>' } else { ' ' };
            format!("{cursor} {}", spell.title)
        })
        .collect::<Vec<_>>()
        .join("\n");
    let title = match draft.mode {
        LongRestMode::PreviousCantrip => "Cantrip to Replace",
        LongRestMode::ReplacementCantrip => "New Cantrip",
        LongRestMode::PreviousMastery => "Mastered Spell to Replace",
        LongRestMode::ReplacementMastery => "New Mastered Spell",
        LongRestMode::Preparation => "Prepare Spells",
    };
    render_pane_with_selected_line(
        frame,
        list_area,
        title,
        list,
        PaneRenderOptions {
            theme: app.theme,
            focused: true,
            scroll_offset: 0,
            selected_line: Some(draft.selected),
        },
    );
    let mut details = vec!["Enter  Select · Esc  Return".to_owned()];
    if let Some(spell) = options.get(draft.selected) {
        details.extend([
            String::new(),
            spell.title.clone(),
            spell.description.clone(),
        ]);
    }
    render_pane(
        frame,
        details_area,
        if mastery {
            "Spell Mastery Exchange"
        } else {
            "Cantrip Exchange"
        },
        details.join("\n"),
        app.theme,
        false,
        0,
    );
}

/// Renders staged class progression choices and their review summary.
fn render_level_up_screen(frame: &mut Frame, area: Rect, app: &App) {
    let [list_area, details_area] =
        Layout::horizontal([Constraint::Percentage(45), Constraint::Percentage(55)]).areas(area);
    let mode_title = level_up_mode_title(app);
    render_pane(
        frame,
        list_area,
        &mode_title,
        level_up_choices_text(app),
        app.theme,
        app.focus == Focus::Actions,
        0,
    );
    render_pane(
        frame,
        details_area,
        "Level-up Details",
        level_up_details_text(app),
        app.theme,
        app.focus == Focus::Character,
        0,
    );
}

fn level_up_mode_title(app: &App) -> String {
    match app.level_up.as_ref().map(|workflow| workflow.mode) {
        Some(LevelUpMode::Class) => "Choose Class".to_owned(),
        Some(LevelUpMode::Cantrips) => "New Cantrips".to_owned(),
        Some(LevelUpMode::Spells) => "New Spells".to_owned(),
        Some(LevelUpMode::Replacements) => "Spell Replacements".to_owned(),
        Some(LevelUpMode::Metamagic) => "New Metamagic Options".to_owned(),
        Some(LevelUpMode::FeatureChoices(index)) => app
            .level_up
            .as_ref()
            .and_then(|workflow| workflow.feature_choices.get(index))
            .and_then(|grant| {
                app.campaign.as_ref().and_then(|campaign| {
                    campaign
                        .ruleset
                        .catalog
                        .creation_categories
                        .iter()
                        .find(|category| category.id == grant.category)
                        .map(|category| format!("{} Choices", category.title))
                })
            })
            .unwrap_or_else(|| "Class and School Choices".to_owned()),
        Some(LevelUpMode::Review) => "Review Level-up".to_owned(),
        None => "Level-up Unavailable".to_owned(),
    }
}

fn level_up_class_choices_text(app: &App, workflow: &crate::app::LevelUpWorkflow) -> String {
    workflow
        .class_options
        .iter()
        .enumerate()
        .map(|(index, id)| {
            let cursor = if index == workflow.selected { ">" } else { " " };
            let active = if id == &workflow.class_id {
                " [selected]"
            } else {
                ""
            };
            format!("{cursor} {}{active}", app.level_up_class_title(id))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn level_up_spell_choice_status(app: &App, workflow: &crate::app::LevelUpWorkflow) -> Vec<String> {
    let mut lines = vec![
        String::new(),
        format!(
            "Class level {} -> {}",
            workflow.previous_level, workflow.next_level
        ),
    ];
    match workflow.mode {
        LevelUpMode::Cantrips => lines.push(format!(
            "Selected: {}/{}",
            workflow.selection.new_cantrips.len(),
            workflow.cantrips_required
        )),
        LevelUpMode::Spells => lines.push(format!(
            "Selected: {}/{}",
            workflow.selection.new_spells.len(),
            workflow.spells_required
        )),
        LevelUpMode::Replacements => {
            lines.push(format!(
                "Exchanges: {}/{}",
                workflow.selection.replacements.len(),
                workflow.replacements_allowed
            ));
            lines.push(
                if let Some(previous) = &workflow.pending_replacement_source {
                    format!(
                        "Choose a replacement for {}",
                        level_up_spell_title(app, previous)
                    )
                } else {
                    "Choose a known spell to exchange".to_owned()
                },
            );
        }
        LevelUpMode::Class
        | LevelUpMode::Metamagic
        | LevelUpMode::FeatureChoices(_)
        | LevelUpMode::Review => {}
    }
    lines
}

fn level_up_choices_text(app: &App) -> String {
    let Some(workflow) = app.level_up.as_ref() else {
        return format!(
            "\n{}",
            app.level_up_message
                .as_deref()
                .unwrap_or("No level-up draft is available.")
        );
    };
    if workflow.mode == LevelUpMode::Review {
        return level_up_summary_text(app);
    }
    if workflow.mode == LevelUpMode::Class {
        return level_up_class_choices_text(app, workflow);
    }
    if workflow.mode == LevelUpMode::Metamagic {
        return level_up_metamagic_choices_text(app);
    }
    if let LevelUpMode::FeatureChoices(index) = workflow.mode {
        return level_up_feature_choices_text(app, index);
    }
    let candidates = app.level_up_candidates();
    if candidates.is_empty() {
        return match workflow.mode {
            LevelUpMode::Replacements if workflow.pending_replacement_source.is_some() => {
                "\nNo eligible replacement spells are available. Press Backspace to cancel this exchange.".to_owned()
            }
            LevelUpMode::Replacements => {
                if workflow.selection.replacements.len() == workflow.replacements_allowed {
                    "\nAll available exchanges are staged. Press Tab to continue or Backspace to undo the last exchange.".to_owned()
                } else {
                    "\nNo eligible known spells are available to exchange.".to_owned()
                }
            }
            LevelUpMode::FeatureChoices(_) => {
                "\nNo eligible class or school options are available.".to_owned()
            }
            _ => "\nNo eligible spells are available from this class's configured grant.".to_owned(),
        };
    }
    let mut lines = level_up_spell_choice_status(app, workflow);
    lines.push(String::new());
    for (index, spell) in candidates.iter().enumerate() {
        let marker = if index == workflow.selected { ">" } else { " " };
        let selected = app.level_up_candidate_selected(&spell.id);
        let check = if selected { "[x]" } else { "[ ]" };
        let level = if spell.level == 0 {
            "Cantrip".to_owned()
        } else {
            format!("Level {}", spell.level)
        };
        let label = if workflow.mode == LevelUpMode::Replacements
            && workflow.pending_replacement_source.is_none()
        {
            "Replace"
        } else {
            "Choose"
        };
        lines.push(format!("{marker} {check} {label} {level}: {}", spell.title));
    }
    if let Some(message) = &workflow.message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

fn level_up_feature_choices_text(app: &App, index: usize) -> String {
    let Some(workflow) = app.level_up.as_ref() else {
        return "\nNo level-up draft is available.".to_owned();
    };
    let Some(grant) = workflow.feature_choices.get(index) else {
        return "\nThis level has no feature-choice grant.".to_owned();
    };
    let candidates = app.level_up_feature_choice_candidates();
    let selected_count = workflow
        .selection
        .new_feature_choices
        .get(&grant.category)
        .map_or(0, Vec::len);
    let minimum = app.level_up_feature_choice_minimum(index);
    if candidates.is_empty() {
        return format!(
            "\nNo eligible options are available. This level requires {} to {} choice(s).",
            minimum, grant.maximum
        );
    }
    let mut lines = vec![
        String::new(),
        format!(
            "Class level {} -> {}",
            workflow.previous_level, workflow.next_level
        ),
        format!(
            "Selected: {selected_count}/{} (minimum {})",
            grant.maximum, minimum
        ),
        String::new(),
    ];
    for (candidate_index, option) in candidates.iter().enumerate() {
        let marker = if candidate_index == workflow.selected {
            ">"
        } else {
            " "
        };
        let check = if app.level_up_candidate_selected(&option.id) {
            "[x]"
        } else {
            "[ ]"
        };
        lines.push(format!("{marker} {check} Choose {}", option.title));
    }
    if let Some(message) = &workflow.message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

fn level_up_metamagic_choices_text(app: &App) -> String {
    let Some(workflow) = app.level_up.as_ref() else {
        return "\nNo level-up draft is available.".to_owned();
    };
    let candidates = app.level_up_metamagic_candidates();
    if candidates.is_empty() {
        return "\nNo unlearned Metamagic options are available.".to_owned();
    }
    let mut lines = vec![
        String::new(),
        format!(
            "Class level {} -> {}",
            workflow.previous_level, workflow.next_level
        ),
        format!(
            "Selected: {}/{}",
            workflow.selection.new_metamagic.len(),
            workflow.metamagic_required
        ),
        String::new(),
    ];
    for (index, option) in candidates.iter().enumerate() {
        let marker = if index == workflow.selected { ">" } else { " " };
        let selected = app.level_up_candidate_selected(&option.id);
        let check = if selected { "[x]" } else { "[ ]" };
        lines.push(format!("{marker} {check} Choose {}", option.title));
    }
    if let Some(message) = &workflow.message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

fn level_up_details_text(app: &App) -> String {
    let Some(workflow) = app.level_up.as_ref() else {
        return format!(
            "\n{}",
            app.level_up_message
                .as_deref()
                .unwrap_or("Level-up is unavailable for this character.")
        );
    };
    if workflow.mode == LevelUpMode::Review {
        return level_up_review_text(app, workflow);
    }
    if workflow.mode == LevelUpMode::Class {
        return "\nChoose a class to advance or enter. Changing class clears staged choices."
            .to_owned();
    }
    if workflow.mode == LevelUpMode::Metamagic {
        let Some(option) = app
            .level_up_metamagic_candidates()
            .get(workflow.selected)
            .copied()
        else {
            return "\nChoose an available Metamagic option.".to_owned();
        };
        let mut lines = vec![
            String::new(),
            option.title.clone(),
            String::new(),
            option.description.clone(),
            String::new(),
            "Metamagic spending and cast effects are not resolved by level-up.".to_owned(),
        ];
        if let Some(message) = &workflow.message {
            lines.push(String::new());
            lines.push(message.clone());
        }
        return lines.join("\n");
    }
    if let LevelUpMode::FeatureChoices(index) = workflow.mode {
        return level_up_feature_choice_details_text(app, index);
    }
    let Some(spell) = app.level_up_candidates().get(workflow.selected).copied() else {
        return match workflow.mode {
            LevelUpMode::Replacements => workflow.pending_replacement_source.as_ref().map_or_else(
                || "\nNo spell is selected for exchange.".to_owned(),
                |previous| {
                    format!(
                        "\nNo spell can replace {} under the active class grant and slot progression.",
                        level_up_spell_title(app, previous)
                    )
                },
            ),
            LevelUpMode::Metamagic => "\nChoose a Metamagic option from the active class category.".to_owned(),
            LevelUpMode::FeatureChoices(_) => "\nChoose an available class or school option.".to_owned(),
            _ => "\nNo spell is selected. This level-up uses only spells granted by the active class.".to_owned(),
        };
    };
    let mut lines = vec![
        String::new(),
        spell.title.clone(),
        if spell.level == 0 {
            "Cantrip".to_owned()
        } else {
            format!("Level {} spell", spell.level)
        },
        format!("School: {}", spell.school),
        String::new(),
        spell.description.clone(),
    ];
    if workflow.mode == LevelUpMode::Replacements
        && let Some(previous) = &workflow.pending_replacement_source
    {
        lines.push(String::new());
        lines.push(format!(
            "Replacing: {}",
            level_up_spell_title(app, previous)
        ));
    }
    if let Some(message) = &workflow.message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

fn level_up_review_text(app: &App, workflow: &crate::app::LevelUpWorkflow) -> String {
    let mut lines = vec![
        String::new(),
        format!(
            "{} -> class level {}",
            app.level_up_class_title(&workflow.class_id),
            workflow.next_level
        ),
        String::new(),
        "Press Enter to confirm level-up.".to_owned(),
    ];
    if let Some(sides) = workflow.hit_die {
        let method = if workflow.selection.roll_hit_points {
            format!("Roll 1d{sides} on confirmation")
        } else {
            "Take the fixed gain".to_owned()
        };
        lines.push(format!("Hit points: {method}"));
        lines.push("Your class ability modifier applies to the gain.".to_owned());
        lines.push("←/→ Change hit point method".to_owned());
    }
    if let Some(message) = &workflow.message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

fn level_up_feature_choice_details_text(app: &App, index: usize) -> String {
    let Some(workflow) = app.level_up.as_ref() else {
        return "\nNo level-up draft is available.".to_owned();
    };
    let Some(option) = app
        .level_up_feature_choice_candidates()
        .get(workflow.selected)
        .copied()
    else {
        return "\nChoose an available class or school option.".to_owned();
    };
    let mut lines = vec![
        String::new(),
        option.title.clone(),
        String::new(),
        option.description.clone(),
    ];
    if let Some(grant) = workflow.feature_choices.get(index) {
        lines.extend([
            String::new(),
            format!("Choice category: {}", grant.category),
        ]);
    }
    if let Some(message) = &workflow.message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

fn level_up_summary_text(app: &App) -> String {
    let Some(workflow) = app.level_up.as_ref() else {
        return String::new();
    };
    let mut lines = vec![
        String::new(),
        format!("Class: {}", app.level_up_class_title(&workflow.class_id)),
        format!(
            "Class level {} -> {}",
            workflow.previous_level, workflow.next_level
        ),
        format!(
            "New cantrips: {}/{}",
            workflow.selection.new_cantrips.len(),
            workflow.cantrips_required
        ),
        format!(
            "New leveled spells: {}/{}",
            workflow.selection.new_spells.len(),
            workflow.spells_required
        ),
        format!(
            "Spell replacements: {}/{} maximum",
            workflow.selection.replacements.len(),
            workflow.replacements_allowed
        ),
        format!(
            "New Metamagic options: {}/{}",
            workflow.selection.new_metamagic.len(),
            workflow.metamagic_required
        ),
    ];
    for spell_id in &workflow.selection.new_cantrips {
        lines.push(format!(
            "+ Cantrip: {}",
            level_up_spell_title(app, spell_id)
        ));
    }
    for spell_id in &workflow.selection.new_spells {
        lines.push(format!("+ Spell: {}", level_up_spell_title(app, spell_id)));
    }
    for replacement in &workflow.selection.replacements {
        lines.push(format!(
            "{} -> {}",
            level_up_spell_title(app, &replacement.previous),
            level_up_spell_title(app, &replacement.replacement)
        ));
    }
    for option_id in &workflow.selection.new_metamagic {
        lines.push(format!(
            "+ Metamagic: {}",
            level_up_metamagic_title(app, option_id)
        ));
    }
    for (index, grant) in workflow.feature_choices.iter().enumerate() {
        let selected = workflow
            .selection
            .new_feature_choices
            .get(&grant.category)
            .map_or(&[][..], Vec::as_slice);
        let category_title = app
            .campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .creation_categories
                    .iter()
                    .find(|category| category.id == grant.category)
            })
            .map_or_else(
                || grant.category.to_string(),
                |category| category.title.clone(),
            );
        lines.push(format!(
            "{category_title} choices: {}/{}–{}",
            selected.len(),
            app.level_up_feature_choice_minimum(index),
            grant.maximum
        ));
        for option_id in selected {
            lines.push(format!(
                "+ {category_title}: {}",
                level_up_option_title(app, option_id)
            ));
        }
    }
    if let Some(previous) = &workflow.pending_replacement_source {
        lines.push(format!(
            "Incomplete exchange: {} is waiting for a replacement.",
            level_up_spell_title(app, previous)
        ));
    }
    if let Some(message) = &workflow.message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

fn level_up_metamagic_title(app: &App, option_id: &storyforge_core::ContentId) -> String {
    level_up_option_title(app, option_id)
}

fn level_up_option_title(app: &App, option_id: &storyforge_core::ContentId) -> String {
    app.campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .options
                .iter()
                .find(|option| &option.id == option_id)
        })
        .map_or_else(|| option_id.to_string(), |option| option.title.clone())
}

fn level_up_spell_title(app: &App, spell_id: &storyforge_core::ContentId) -> String {
    app.campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| &spell.id == spell_id)
        })
        .map_or_else(|| spell_id.to_string(), |spell| spell.title.clone())
}

fn spellbook_list_text(app: &App) -> String {
    let Some(character) = app.engine.state().character.as_ref() else {
        return "\nCreate a character to see its known spells.".to_owned();
    };
    let entries = app.spellbook_entries();
    if entries.is_empty() {
        return if character.spellcasting.known_spells.is_empty() {
            "\nNo spells are known.".to_owned()
        } else {
            "\nKnown spell IDs have no matching definitions in the active ruleset.".to_owned()
        };
    }

    let prepared_profile = matches!(
        app.spellbook_preparation_policy(),
        Ok(Some(SpellPreparation::Prepared { .. }))
    );
    let mut lines = vec![String::new()];
    for (index, spell) in entries.iter().enumerate() {
        let marker = if index == app.spellbook_selected {
            ">"
        } else {
            " "
        };
        let level = if spell.level == 0 {
            "Cantrip".to_owned()
        } else {
            format!("Level {}", spell.level)
        };
        let prepared =
            if prepared_profile && character.spellcasting.prepared_spells.contains(&spell.id) {
                " [prepared]"
            } else {
                ""
            };
        let bonus = if character.spellcasting.bonus_spells.contains(&spell.id) {
            " [bonus]"
        } else {
            ""
        };
        lines.push(format!(
            "{marker} {level}: {}{prepared}{bonus}",
            spell.title
        ));
    }
    if let Some(status) = app.spellbook_flexible_casting_status() {
        lines.push(String::new());
        lines.extend(status.lines().map(str::to_owned));
    }
    lines.join("\n")
}

fn spellbook_entry_details(app: &App) -> String {
    let Some(spell) = app.spellbook_entries().get(app.spellbook_selected).copied() else {
        return match app.engine.state().character.as_ref() {
            Some(character) if character.spellcasting.known_spells.is_empty() => {
                "\nNo spell is selected. Known spells from character creation or authorized progression will appear here.".to_owned()
            }
            Some(_) => "\nThe selected spell has no definition in the active ruleset.".to_owned(),
            None => "\nNo character is installed.".to_owned(),
        };
    };

    let mut lines = vec![
        String::new(),
        spell.title.clone(),
        if spell.level == 0 {
            "Cantrip".to_owned()
        } else {
            format!("Level {} spell", spell.level)
        },
        format!("School: {}", spell.school),
    ];
    if app.spellbook_casting_ritual() {
        append_spellbook_cast_preview(app, spell, &mut lines);
    }
    lines.extend([String::new(), spell.description.clone(), String::new()]);
    if app
        .engine
        .state()
        .character
        .as_ref()
        .is_some_and(|character| character.spellcasting.bonus_spells.contains(&spell.id))
    {
        lines.push("Bonus spell: does not count against the class's known-spell limit.".to_owned());
        lines.push(String::new());
    }
    if let Some((resource_id, cast_level)) = app.campaign.as_ref().and_then(|campaign| {
        app.engine.state().character.as_ref().and_then(|character| {
            campaign
                .ruleset
                .catalog
                .available_free_spell_cast(character, &spell.id)
        })
    }) {
        lines.push(format!(
            "Signature Spell: one level {cast_level} free cast ready."
        ));
        if let Some(resource) = app
            .engine
            .state()
            .character
            .as_ref()
            .and_then(|character| character.resources.get(&resource_id))
        {
            lines.push(format!(
                "Free casts remaining: {}/{}",
                resource.current, resource.maximum
            ));
        }
        lines.push(String::new());
    }
    match app.spellbook_preparation_policy() {
        Ok(Some(SpellPreparation::KnownSpells)) => lines.push(
            "Casting policy: spells known. This profile does not prepare spells at rest."
                .to_owned(),
        ),
        Ok(Some(SpellPreparation::Prepared { capacity })) => {
            let prepared = app
                .engine
                .state()
                .character
                .as_ref()
                .map_or(0, |character| character.spellcasting.prepared_spells.len());
            lines.push(format!("Prepared leveled spells: {prepared}/{capacity}"));
            if spell.level == 0 {
                lines.push("Cantrips are always known and cannot be prepared.".to_owned());
            } else {
                lines.push("Press r to change prepared spells during a long rest.".to_owned());
            }
        }
        Ok(None) => lines.push("No class spellcasting profile is configured.".to_owned()),
        Err(reason) => lines.push(format!("Spellcasting profile unavailable: {reason}")),
    }
    if !app.spellbook_casting_ritual() {
        append_spellbook_cast_preview(app, spell, &mut lines);
    }
    if let Some(message) = &app.creation_message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

fn append_effective_spell_level_preview(app: &App, lines: &mut Vec<String>) {
    if let Ok(resolution) = app.spellbook_cast_preview()
        && resolution.automatic_spell_level_increase > 0
    {
        lines.push(format!(
            "Effective spell level: {} (feature bonus +{})",
            resolution.effective_spell_level(),
            resolution.automatic_spell_level_increase,
        ));
    }
}

fn append_spellbook_cast_preview(app: &App, spell: &SpellDefinition, lines: &mut Vec<String>) {
    if !app.spellbook_casting() {
        return;
    }
    lines.push(String::new());
    let slot = if app.spellbook_casting_ritual() {
        "ritual (no spell slot)".to_owned()
    } else if app.spellbook_cast_free_resource.is_some() {
        app.spellbook_cast_slot.map_or_else(
            || "free cast".to_owned(),
            |level| format!("Signature free cast at level {level}"),
        )
    } else {
        app.spellbook_cast_slot.map_or_else(
            || "Cantrip".to_owned(),
            |level| format!("Level {level} slot"),
        )
    };
    let targeting = if let Some(feet) = app.spellbook_cast_area_center_feet_from_player {
        format!("around a point {feet} feet from you")
    } else if app.spellbook_cast_targets_actor() {
        format!("at {}", app.spellbook_cast_target_name())
    } else {
        "as a story effect".to_owned()
    };
    lines.push(format!(
        "Cast preview: {} {targeting} using {slot}",
        spell.title
    ));
    append_effective_spell_level_preview(app, lines);
    if app.spellbook_casting_ritual() {
        lines.push(
            "Ritual casting adds one minute; the spell uses its base level with no slot or upcast."
                .to_owned(),
        );
    } else if matches!(
        spell.casting.time,
        storyforge_core::SpellCastingTime::BonusAction { .. }
    ) {
        lines.push("Casting time: Bonus action".to_owned());
    }
    if app.spellbook_can_cycle_cast_target() {
        lines.push("Tab switches target.".to_owned());
    }
    if app.spellbook_can_cycle_area_center() {
        lines.push(
            if let Some(feet) = app.spellbook_cast_area_center_feet_from_player {
                format!("Area center: {feet} feet from you. Press o to change it.")
            } else {
                "Press o to choose an area center.".to_owned()
            },
        );
    }
    if !app.spellbook_casting_ritual() {
        if let Some(summary) = app.spellbook_cast_metamagic_summary() {
            lines.push(summary);
        } else {
            lines.push("Press g to choose up to two learned Metamagic options.".to_owned());
        }
        if let Some(summary) = app.spellbook_cast_fierce_spell_summary() {
            lines.push(summary);
        } else if app.spellbook_cast_fierce_spell_available() {
            lines.push("Press h to cycle Fierce Spell's level increase.".to_owned());
        }
        if let Some(summary) = app.spellbook_cast_resistant_spell_summary() {
            lines.push(summary);
        } else if app.spellbook_cast_resistant_spell_available() {
            lines.push("Press r to add defensive spell levels with Resistant Spell.".to_owned());
        }
    }
    if let Some(summary) = app.spellbook_condition_cure_summary() {
        lines.push(summary);
    }
    if let Some(cost) = app.spellbook_cast_sorcery_point_cost() {
        let unit = if cost == 1 {
            "Sorcery Point"
        } else {
            "Sorcery Points"
        };
        lines.push(format!("Total Sorcery Point cost: {cost} {unit}"));
    }
    if let Some(preview) = app.spellbook_cast_preview_text() {
        if preview.is_empty() {
            lines.push("No target effects are configured.".to_owned());
        } else {
            lines.extend(preview.lines().map(str::to_owned));
        }
    }
    if let Some(choices) = app.spellbook_metamagic_selection_text() {
        lines.push(String::new());
        lines.extend(choices.lines().map(str::to_owned));
    } else {
        lines.push("Enter casts; Esc returns to the spell list.".to_owned());
    }
}

fn shop_list_text(app: &App) -> String {
    let state = app.engine.state();
    let mut lines = vec![
        String::new(),
        format!("Wallet: {}", state.money.minor_units()),
    ];
    let Some(world) = state.world.as_ref() else {
        lines.push("World location is unavailable.".to_owned());
        return lines.join("\n");
    };
    lines.push(format!(
        "Location: {}",
        app.location_title(&world.current_location)
    ));
    if world.journey.is_some() {
        lines.push("Trading is unavailable during travel.".to_owned());
        return lines.join("\n");
    }
    let current_location = world.current_location.clone();
    lines.push(
        match app.shop_mode {
            ShopMode::Buy => "Mode: Buy",
            ShopMode::Sell => "Mode: Sell",
        }
        .to_owned(),
    );
    lines.push(String::new());
    lines.extend(closed_shop_lines(app, world));
    let entries = app.shop_entries();
    for (index, entry) in entries.iter().enumerate() {
        let marker = if index == app.shop_selected { ">" } else { " " };
        match app.shop_mode {
            ShopMode::Buy => lines.push(format!(
                "{marker} {} (stock: {})",
                entry.item_title, entry.stock
            )),
            ShopMode::Sell => lines.push(format!(
                "{marker} {} × {}",
                entry.item_title, entry.owned_quantity
            )),
        }
    }
    if entries.is_empty() {
        let has_shop_here = app.campaign.as_ref().is_some_and(|campaign| {
            campaign.shops.shops.iter().any(|shop| {
                shop.location == current_location
                    && state
                        .shops
                        .get(&shop.id)
                        .is_some_and(|shop| shop.is_open(world.clock))
            })
        });
        if has_shop_here {
            lines.push(match app.shop_mode {
                ShopMode::Buy => "This shop has no products to sell.".to_owned(),
                ShopMode::Sell => "No eligible owned items have a buyback offer.".to_owned(),
            });
        } else if !app.campaign.as_ref().is_some_and(|campaign| {
            campaign
                .shops
                .shops
                .iter()
                .any(|shop| shop.location == current_location)
        }) {
            lines.push("No runtime shop is authored at this location.".to_owned());
        }
    }
    lines.join("\n")
}

fn closed_shop_lines(app: &App, world: &storyforge_core::WorldState) -> Vec<String> {
    let state = app.engine.state();
    let mut lines = Vec::new();
    for shop in app
        .campaign
        .iter()
        .flat_map(|campaign| &campaign.shops.shops)
        .filter(|shop| shop.location == world.current_location)
    {
        if let Some(runtime) = state.shops.get(&shop.id)
            && !runtime.is_open(world.clock)
        {
            lines.push(format!("{} is closed.", shop.title));
            for window in runtime.opening_hours() {
                let days = window
                    .weekdays
                    .iter()
                    .map(|day| format!("{day:?}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                lines.push(format!(
                    "{days} {:02}:{:02}–{:02}:{:02}",
                    window.opens / 60,
                    window.opens % 60,
                    window.closes / 60,
                    window.closes % 60
                ));
            }
            if let Some(next) = runtime.next_open(world.clock) {
                lines.push(format!("Next opening: {}", next.display()));
            }
            lines.push("[x] Preview a wait for opening.".into());
        }
    }
    lines
}

fn shop_entry_details(app: &App) -> String {
    let Some(entry) = app.shop_entries().get(app.shop_selected).cloned() else {
        return match app.shop_mode {
            ShopMode::Buy => "\nChoose a shop product to inspect its price and stock.".to_owned(),
            ShopMode::Sell => {
                "\nChoose an accepted carried item to inspect its buyback quote.".to_owned()
            }
        };
    };
    let mut lines = vec![
        String::new(),
        format!("{} — {}", entry.shop_title, entry.item_title),
        format!("Definition: {}", entry.item_id),
        String::new(),
        entry.description.clone(),
        String::new(),
    ];
    match app.shop_mode {
        ShopMode::Buy => {
            lines.push(format!("Stock: {}", entry.stock));
            lines.push(format!("Already owned: {}", entry.owned_quantity));
        }
        ShopMode::Sell => {
            lines.push(format!("Owned: {}", entry.owned_quantity));
            if let Some(instance) = entry.unique_instance {
                lines.push(format!("Instance: #{}", instance.0));
            }
            lines.push(format!("Shop stock after sale: {}", entry.stock));
        }
    }
    lines.push(format!(
        "Quantity: {}",
        app.shop_quantity.min(entry.max_quantity).max(1)
    ));
    if let Some(price) = entry.unit_price {
        lines.push(format!("Unit price: {}", price.minor_units()));
    } else if let Some(error) = &entry.price_error {
        lines.push(format!("Price unavailable: {error}"));
    }
    match app.shop_quote_total(&entry) {
        Ok(total) => {
            lines.push(format!("Current total: {}", total.minor_units()));
            if app.shop_mode == ShopMode::Buy && total > app.engine.state().money {
                lines.push("Blocked: wallet balance is too low".to_owned());
            }
        }
        Err(error) => lines.push(format!("Current quote unavailable: {error}")),
    }
    lines.push(format!(
        "Modifiers (basis points): markup {}, scarcity {}, faction {}, relationship {}, difficulty {}; minimum {}",
        entry.modifiers.shop_markup,
        entry.modifiers.scarcity,
        entry.modifiers.faction,
        entry.modifiers.relationship,
        entry.modifiers.difficulty,
        entry.modifiers.minimum_legal_price.minor_units()
    ));
    if let Some(reason) = entry.blocked_reason {
        lines.push(format!("Unavailable: {reason}"));
    }
    if let Some(message) = &app.creation_message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

fn inventory_list_text(app: &App, entries: &[crate::app::InventoryEntry]) -> String {
    let state = app.engine.state();
    let mut lines = vec![
        String::new(),
        format!("Wallet: {}", wallet_amount(state.money)),
    ];
    if state.inventory.stacks().is_empty() && state.inventory.unique_items().is_empty() {
        lines.push("Runtime inventory: empty".to_owned());
    } else if let Some((used, capacity)) = app.inventory_usage() {
        lines.push(format!("Runtime capacity: {used}/{capacity} units"));
    }
    let rules = app.engine.inventory_rules();
    if let (Ok(Some(weight)), Some(limit)) = (
        state.inventory.weight_half_pounds(rules),
        rules.carrying_limit_half_pounds(),
    ) {
        lines.push(format!(
            "Carried weight: {} / {}",
            format_half_pounds(weight),
            format_half_pounds(u64::from(limit)),
        ));
    }
    lines.push(String::new());
    for (index, entry) in entries.iter().enumerate() {
        let marker = if index == app.inventory_selected {
            ">"
        } else {
            " "
        };
        let source = match entry.source {
            InventoryEntrySource::StartingKit => "starting",
            InventoryEntrySource::Carried => "carried",
        };
        lines.push(format!(
            "{marker} {} × {} ({source})",
            entry.quantity, entry.title
        ));
    }
    if entries.is_empty() {
        lines.push("No starting or carried items.".to_owned());
    }
    lines.extend([
        String::new(),
        "Prices appear in runtime shops.".to_owned(),
        "[Up/Down] Select  [Esc] Return".to_owned(),
    ]);
    lines.join("\n")
}

fn format_half_pounds(value: u64) -> String {
    if value.is_multiple_of(2) {
        format!("{} lb", value / 2)
    } else {
        format!("{}.5 lb", value / 2)
    }
}

fn magic_item_identification_notice(
    app: &App,
    entry: &crate::app::InventoryEntry,
) -> Option<String> {
    let instance = entry.unique_instance?;
    let profile = app.engine.magic_item_identification_profile(instance)?;
    if app.identification_pending == Some(instance) {
        let status = app
            .engine
            .magic_item_identification_preview(instance, app.identification_slot)
            .map_or_else(
                |reason| reason,
                |()| "Enter to cast and identify this item.".to_owned(),
            );
        return Some(format!(
            "\n{}\nIdentify with {}\nSpell slot: {}\n\n{}",
            entry.title, profile.spell, app.identification_slot, status
        ));
    }
    if app
        .engine
        .state()
        .identified_magic_items
        .contains(&instance)
    {
        return None;
    }
    let mut text = format!(
        "\n{}\nUnidentified magic consumable\n\n[Y] Identify with a spell",
        entry.title
    );
    if let Some(message) = &app.creation_message {
        text.push_str("\n\n");
        text.push_str(message);
    }
    Some(text)
}

fn append_identified_magic_item_details(
    app: &App,
    entry: &crate::app::InventoryEntry,
    lines: &mut Vec<String>,
) {
    let Some(profile) = entry
        .unique_instance
        .and_then(|id| app.engine.magic_item_identification_profile(id))
    else {
        return;
    };
    lines.push("Identified properties:".to_owned());
    lines.extend(
        profile
            .properties
            .iter()
            .map(|property| format!("  {property}")),
    );
    lines.push(format!("Usage: {}", profile.usage));
    let spell_title = |id: &ContentId| {
        app.campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| &spell.id == id)
            })
            .map_or_else(|| id.to_string(), |spell| spell.title.clone())
    };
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
}

fn inventory_entry_details(app: &App, entry: Option<&crate::app::InventoryEntry>) -> String {
    let Some(entry) = entry else {
        return "\nChoose a starting-kit or carried item to inspect it.".to_owned();
    };
    if let Some(notice) = magic_item_identification_notice(app, entry) {
        return notice;
    }
    let source = match entry.source {
        InventoryEntrySource::StartingKit => "Starting kit (character creation)",
        InventoryEntrySource::Carried => "Runtime inventory",
    };
    let kind = entry.kind.as_deref().unwrap_or("Unclassified");
    let mut lines = vec![
        String::new(),
        format!("{} × {}", entry.quantity, entry.title),
        format!("Source: {source}"),
        format!("Kind: {kind}"),
        format!("Definition: {}", entry.definition_id),
        String::new(),
        entry.description.clone(),
    ];
    if let Some(slot_cost) = entry.slot_cost {
        lines.push(format!("Capacity cost: {slot_cost} per item"));
    } else {
        lines.push("Runtime item profile: not configured".to_owned());
    }
    if let Some(instance) = entry.unique_instance {
        lines.push(format!("Instance: #{}", instance.0));
    }
    if let Some(quality) = entry.quality {
        lines.push(format!("Quality: {quality:?}"));
    }
    if let Some(charges) = entry.charges {
        lines.push(format!("Charges: {charges}"));
    }
    if entry.quest_item {
        lines.push("Quest item: protected".to_owned());
    }
    if let Some(slot) = entry.equipped_slot {
        lines.push(format!("Equipped: {}", equipment_slot_title(slot)));
    } else if let Some(slot) = entry.equipment_slot {
        lines.push(format!("Equipment slot: {}", equipment_slot_title(slot)));
    }
    if entry.requires_attunement {
        lines.push(if entry.attuned {
            "Attunement: attuned".to_owned()
        } else {
            "Attunement: required".to_owned()
        });
    }
    append_identified_magic_item_details(app, entry, &mut lines);
    lines.extend(
        entry
            .effects
            .iter()
            .map(|effect| format!("Effect: {effect}")),
    );
    if !entry.tags.is_empty() {
        lines.push(format!("Tags: {}", entry.tags.join(", ")));
    }
    lines.push(String::new());
    append_inventory_item_actions(entry, &mut lines);
    if let Some(message) = &app.creation_message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.push(String::new());
    lines.push("[Esc] Return".to_owned());
    lines.join("\n")
}

fn append_inventory_item_actions(entry: &crate::app::InventoryEntry, lines: &mut Vec<String>) {
    if entry.unique_instance.is_some() {
        if let Some(effect) = &entry.use_effect {
            if let Some(timed) = &effect.timed_condition {
                lines.push(format!("Applies a condition for {} rounds", timed.rounds));
                if !timed.removes_condition_tags.is_empty() {
                    lines.push("Removes matching conditions from you".to_owned());
                }
                lines.push("[Enter] Use one dose".to_owned());
                return;
            }
            if effect.stabilizes_downed_creature {
                lines.push("Stabilizes a downed living opponent within 5 feet".to_owned());
                lines.push("[Enter] Use one dose".to_owned());
                return;
            }
            if effect.removes_magical_condition.is_some() {
                lines.push("Removes the configured spell condition within 5 feet".to_owned());
                lines.push("[Enter] Use one dose".to_owned());
                return;
            }
            let dice = effect
                .healing
                .iter()
                .map(|group| format!("{}d{}", group.count, group.sides))
                .collect::<Vec<_>>()
                .join(" + ");
            let modifier = match effect.modifier.cmp(&0) {
                std::cmp::Ordering::Greater => format!(" + {}", effect.modifier),
                std::cmp::Ordering::Less => format!(" - {}", effect.modifier.unsigned_abs()),
                std::cmp::Ordering::Equal => String::new(),
            };
            lines.push(format!("Heals {dice}{modifier} HP"));
            if let Some(status) = &effect.scene_status {
                lines.push(format!("{} until the scene changes", status.title));
            }
            lines.push("[Enter] Use one dose".to_owned());
        } else if entry.equipped_slot.is_some() {
            lines.push("[Enter] Unequip".to_owned());
        } else if entry.requires_attunement && !entry.attuned {
            lines.push("[Enter] Attune, then Enter to equip".to_owned());
        } else if entry.equipment_slot.is_some() {
            lines.push("[Enter] Equip".to_owned());
        }
        if entry.offhand_action.is_some() && (!entry.requires_attunement || entry.attuned) {
            lines.push("[B] Equip in off hand".to_owned());
        }
        if entry.attuned {
            lines.push("[x] End attunement".to_owned());
        }
    } else if entry.source == InventoryEntrySource::StartingKit {
        lines.push(
            "This creation grant is view-only until runtime item rules are configured.".to_owned(),
        );
    } else {
        lines.push("No direct action is configured for this stack.".to_owned());
    }
}

fn equipment_slot_title(slot: storyforge_core::EquipmentSlot) -> &'static str {
    match slot {
        storyforge_core::EquipmentSlot::Wand => "Wand",
        storyforge_core::EquipmentSlot::Robe => "Robe",
        storyforge_core::EquipmentSlot::AccessoryOne => "Accessory 1",
        storyforge_core::EquipmentSlot::AccessoryTwo => "Accessory 2",
        storyforge_core::EquipmentSlot::Utility => "Utility",
        storyforge_core::EquipmentSlot::FamiliarGear => "Familiar gear",
        storyforge_core::EquipmentSlot::Weapon => "Weapon",
        storyforge_core::EquipmentSlot::OffhandWeapon => "Off hand",
        storyforge_core::EquipmentSlot::Shield => "Shield",
    }
}

/// Creation details use the same fixed sidebar geometry and focus treatment as inventory.
fn render_creation_details_panel(frame: &mut Frame, area: Rect, app: &App) {
    let theme = app.theme;
    let options = app.creation_options();
    let Some(option) = options.get(app.creation_selected) else {
        render_pane(
            frame,
            area,
            "Details [i] Close",
            "Choose an entry to read its details.",
            theme,
            true,
            0,
        );
        return;
    };
    let category = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .options
                .iter()
                .find(|candidate| candidate.id == option.id)
                .and_then(|candidate| {
                    campaign
                        .ruleset
                        .catalog
                        .creation_categories
                        .iter()
                        .find(|category| category.id == candidate.category)
                })
        })
        .map_or_else(
            || "Creation choice".to_owned(),
            |category| category.title.clone(),
        );
    let values = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .options
                .iter()
                .find(|candidate| candidate.id == option.id)
        })
        .map(|option| {
            option
                .values
                .iter()
                .map(|(key, value)| format!("{key}: {}", format_rule_value(value)))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|values| !values.is_empty());
    let mut rows = vec![
        Row::new([Cell::from("Category"), Cell::from(category)]),
        Row::new([Cell::from("Choice"), Cell::from(option.title.clone())]),
        Row::new([Cell::from("Source ID"), Cell::from(option.id.to_string())]),
    ];
    if let Some(values) = values {
        rows.push(Row::new([Cell::from("Attributes"), Cell::from(values)]));
    }
    let [table_area, description_area] =
        Layout::vertical([Constraint::Length(6), Constraint::Min(4)]).areas(area);
    let table = Table::new(rows, [Constraint::Length(12), Constraint::Fill(1)])
        .header(Row::new([Cell::from("Field"), Cell::from("Value")]))
        .column_spacing(1)
        .block(
            Block::bordered()
                .title("Details [i] Close")
                .border_style(Style::default().fg(theme.focus)),
        )
        .style(Style::default().fg(theme.text).bg(theme.background));
    frame.render_widget(table, table_area);
    render_pane(
        frame,
        description_area,
        "Description",
        structured_option_details(option),
        theme,
        true,
        0,
    );
}

fn structured_option_details(option: &storyforge_content::CreationOptionDefinition) -> String {
    let mut lines = vec![option.description.clone()];
    for block in &option.details {
        lines.push(String::new());
        match block {
            OptionDetailBlock::Prose { title, paragraphs } => {
                if let Some(title) = title {
                    lines.push(format!("== {title} =="));
                }
                for (index, paragraph) in paragraphs.iter().enumerate() {
                    if index > 0 {
                        lines.push(String::new());
                    }
                    lines.push(paragraph.clone());
                }
            }
            OptionDetailBlock::Callout { title, body } => {
                lines.push(format!("[{title}]"));
                lines.push(body.clone());
            }
            OptionDetailBlock::Table {
                title,
                columns,
                rows,
            } => {
                if let Some(title) = title {
                    lines.push(format!("== {title} =="));
                }
                lines.push(columns.join(" | "));
                lines.push(
                    columns
                        .iter()
                        .map(|column| "-".repeat(column.chars().count().max(3)))
                        .collect::<Vec<_>>()
                        .join("-+-"),
                );
                lines.extend(rows.iter().map(|row| row.join(" | ")));
            }
        }
    }
    lines.join("\n")
}

/// Renders the full character mirror opened with `c`.
fn render_character_sidebar(frame: &mut Frame, area: Rect, app: &App) {
    let state = app.engine.state();
    if let Some(character) = state.character.as_ref()
        && let Some(campaign) = app.campaign.as_ref()
    {
        render_character_sheet(
            frame,
            area,
            app,
            character,
            &campaign.ruleset.sheet,
            &campaign.ruleset.catalog,
            state,
        );
        return;
    }
    let Some(character) = &app.character else {
        render_pane(
            frame,
            area,
            "Character",
            "\nFinish character creation to open this panel.",
            app.theme,
            true,
            0,
        );
        return;
    };

    let mut lines = vec![
        String::new(),
        format!("{} ({})", character.name, character.pronouns),
        format!(
            "Level {}  HP {}/{}",
            character.level, character.hp, character.hp
        ),
        format!("Casting: {}", casting_style_title(character.casting_style)),
        String::new(),
        "Abilities".to_owned(),
    ];
    for ability in AbilityScores::abilities() {
        let score = character.abilities.get(ability);
        let modifier = storyforge_core::ability_modifier(score);
        lines.push(format!(
            "{} {:>2} ({:+})",
            ability_title(ability),
            score,
            modifier
        ));
    }
    lines.extend([
        String::new(),
        format!("Background: {}", app.creation_title(&character.background)),
        format!("Study: {}", app.creation_title(&character.study_interest)),
        format!(
            "Affiliation: {}",
            app.creation_title(&character.affiliation)
        ),
        format!("Wand: {}", app.creation_title(&character.wand)),
        format!("Companion: {}", app.creation_title(&character.companion)),
        String::new(),
        "[c] Close".to_owned(),
    ]);
    render_pane(
        frame,
        area,
        "Character",
        lines.join("\n"),
        app.theme,
        true,
        app.scroll.character,
    );
}

/// Main narrative panel. Shows placeholder text per screen until the story
/// content model is wired in.
fn foresight_story_hint(state: &storyforge_core::GameState, target: &str) -> Option<String> {
    let rolls = foresight_roll_labels(state)?;
    Some(format!(
        "\n\nForesight {rolls}. Select {target} and press 1–3 to use a roll."
    ))
}

fn foresight_roll_labels(state: &storyforge_core::GameState) -> Option<String> {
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

fn inspiration_summary(pending: &crate::app::PendingInspiration) -> String {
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

fn inspiration_text(pending: &crate::app::PendingInspiration) -> String {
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

fn hunted_tracking_text(tracking: &storyforge_core::HuntedTracking) -> String {
    match tracking.sensed {
        Some(location) => format!(
            "Hunted creature sensed {} · {} ft",
            location.direction, location.distance_feet
        ),
        None => "Tracking Hunted creature · outside sensing range".into(),
    }
}

fn story_panel_text(app: &App, width: u16) -> String {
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

fn render_story_panel(frame: &mut Frame, area: Rect, app: &App) {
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

fn render_scene_art(frame: &mut Frame, area: Rect, app: &App) -> Rect {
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

fn render_journal_screen(frame: &mut Frame, area: Rect, app: &App) {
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

fn memory_journal(app: &App) -> String {
    let Some(campaign) = &app.campaign else {
        return "No memories recorded.".to_owned();
    };
    let memories = storyforge_core::recent_memories(app.engine.state(), &campaign.ruleset.catalog);
    let mut entries = memories
        .scenes
        .into_iter()
        .filter_map(|memory| scene_memory_entry(app, &memory))
        .collect::<Vec<_>>();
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

fn quest_memory_entry(app: &App, memory: &storyforge_core::QuestMemory) -> Option<(u64, String)> {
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

fn scene_memory_entry(app: &App, memory: &storyforge_core::SceneMemory) -> Option<(u64, String)> {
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

fn class_memory_entry(app: &App, memory: &storyforge_core::ClassMemory) -> Option<(u64, String)> {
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

fn travel_memory_entry(memory: &storyforge_core::TravelEventMemory) -> (u64, String) {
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

fn magic_item_memory_entry(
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

fn testimony_memory_entry(app: &App, memory: storyforge_core::TestimonyMemory) -> (u64, String) {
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

fn exam_memory_entry(app: &App, memory: &storyforge_core::ExamMemory) -> Option<(u64, String)> {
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

fn puzzle_hint_memory_entry(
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

fn recipe_memory_entry(app: &App, memory: &storyforge_core::RecipeMemory) -> Option<(u64, String)> {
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

fn journal_text(app: &App) -> String {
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

fn quest_clock_display(minute: u64) -> String {
    let clock = storyforge_core::WorldClock {
        total_minutes: minute,
    };
    let time = clock.minute_of_day();
    format!("Day {} at {:02}:{:02}", clock.day(), time / 60, time % 60)
}

fn quest_time_remaining(minutes: u64) -> String {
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

fn quest_deadline_warnings(app: &App, minutes: u64) -> Vec<String> {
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

fn class_status_title(status: storyforge_core::ClassStatus) -> &'static str {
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

fn resource_details(app: &App) -> String {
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

fn resource_actions(app: &App) -> String {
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

fn render_school_details(app: &App) -> String {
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
fn planner_text(app: &App) -> String {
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

fn render_school_actions(app: &App) -> String {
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

fn render_exam_details(app: &App) -> String {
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

fn exam_learning_lines(app: &App, exam: &storyforge_core::ExamDefinition) -> Vec<String> {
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

fn render_exam_actions(app: &App) -> String {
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

fn render_puzzle_details(app: &App) -> String {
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

fn render_puzzle_actions(app: &App) -> String {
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

fn render_wait_details(app: &App) -> String {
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

fn render_wait_actions(app: &App) -> String {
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

fn map_deadline_warnings(app: &App, world: &storyforge_core::WorldState) -> Vec<String> {
    let mut actions = Vec::new();
    if world.journey.is_some() {
        let minutes = world
            .journey
            .as_ref()
            .and_then(|journey| journey.minutes_per_segment)
            .unwrap_or(60);
        actions.push(("advance", u64::from(minutes)));
    } else {
        if let Some(route) = app.available_routes().get(app.world_route_selected) {
            let percent = app
                .engine
                .social_rules()
                .regions
                .travel_view(app.engine.state(), &route.id)
                .map_or(100, |view| view.time_percent);
            actions.push((
                "travel",
                u64::from(route.distance)
                    * u64::from(app.travel_segment_minutes(percent, route.difficult_terrain)),
            ));
        }
        if world.can_rest {
            actions.extend([("long rest", 480), ("short rest", 60)]);
        }
        actions.push(("wait", 60));
    }
    let horizon = actions
        .iter()
        .map(|(_, minutes)| *minutes)
        .max()
        .unwrap_or(0);
    app.engine
        .quest_deadlines_crossed_by(horizon)
        .into_iter()
        .filter_map(|quest| {
            let due = quest.deadline_minute?;
            let remaining = due.saturating_sub(world.clock.total_minutes);
            let affected = actions
                .iter()
                .filter(|(_, minutes)| *minutes >= remaining)
                .map(|(name, _)| *name)
                .collect::<Vec<_>>();
            Some(format!(
                "Deadline risk ({}): {} due {}",
                affected.join(", "),
                quest.title,
                quest_clock_display(due)
            ))
        })
        .collect()
}

/// Renders the current location, clock, and deterministic journey progress.
fn render_world_map(app: &App) -> String {
    let Some(world) = &app.engine.state().world else {
        return "\nNo world map loaded.".to_owned();
    };
    let mut lines = vec![
        String::new(),
        format!("Location: {}", app.location_title(&world.current_location)),
        format!("Clock: {}", world.clock.display()),
    ];
    lines.extend(map_deadline_warnings(app, world));
    if let Some(campaign) = &app.campaign {
        let state = app.engine.state();
        let present: Vec<_> = campaign
            .living_world
            .schedules
            .iter()
            .filter_map(|schedule| {
                let override_ = state.living_world.overrides.get(&schedule.actor);
                let location =
                    storyforge_core::simulation::resolve_npc_location(schedule, override_, state);
                (location == world.current_location).then(|| {
                    campaign
                        .relationships
                        .actors
                        .iter()
                        .find(|actor| actor.id == schedule.actor)
                        .map_or_else(|| schedule.actor.to_string(), |actor| actor.name.clone())
                })
            })
            .collect();
        if !present.is_empty() {
            lines.push(format!("People here: {}", present.join(", ")));
        }
        if let Ok(activities) = campaign.living_world.upcoming(world.clock, 1440) {
            let known: Vec<_> = activities
                .iter()
                .filter_map(|occurrence| {
                    campaign
                        .living_world
                        .calendar
                        .iter()
                        .find(|entry| entry.id == occurrence.definition && entry.is_known(state))
                        .map(|activity| (occurrence, activity))
                })
                .take(4)
                .collect();
            if !known.is_empty() {
                lines.push("Upcoming activities:".to_owned());
            }
            for (occurrence, activity) in known {
                lines.push(format!(
                    "  {} at {} ({})",
                    activity.title,
                    storyforge_core::WorldClock {
                        total_minutes: occurrence.begins
                    }
                    .display(),
                    app.location_title(&activity.location)
                ));
            }
        }
    }
    if let Some(journey) = &world.journey {
        lines.push(format!(
            "Journey: {} -> {}",
            app.location_title(&journey.setup.from),
            app.location_title(&journey.setup.to)
        ));
        lines.push(format!(
            "Progress: {}/{} hours",
            journey.progress, journey.setup.distance
        ));
    } else {
        lines.push("Journey: none".to_owned());
        if let Some(route) = app.available_routes().get(app.world_route_selected)
            && let Some(view) = app
                .engine
                .social_rules()
                .regions
                .travel_view(app.engine.state(), &route.id)
        {
            lines.push(format!(
                "Route danger {}/10 · time {}%",
                view.danger, view.time_percent
            ));
            if let Some(reason) = view.blocked {
                lines.push(reason);
            }
            for source in view.sources {
                lines.push(format!("  {} ({:+})", source.description, source.amount));
            }
        }
    }
    if let Some(event) = &world.last_travel_event {
        lines.push(format!("Event: {}", event.title));
        lines.push(event.description.clone());
    }
    lines.push(String::new());
    lines.push("Select a route or inspect the actions panel.".to_owned());
    lines.join("\n")
}

fn render_crafting_actions(app: &App) -> String {
    if app.crafting_deconstruction {
        let mut lines = vec![String::new(), "Potions to analyze".to_owned()];
        for (index, item) in app.engine.potion_deconstruction_items().iter().enumerate() {
            let marker = if index == app.crafting_selected {
                ">"
            } else {
                " "
            };
            let title = item
                .custom_name
                .clone()
                .unwrap_or_else(|| crafting_item_title(app, &item.definition_id));
            lines.push(format!("{marker} {title} #{}", item.instance_id.0));
        }
        lines.extend([
            String::new(),
            "[Up/Down] Choose  [Enter] Analyze".to_owned(),
            "[Left/Right] Spell slot".to_owned(),
            "[x] Recipes  [Esc] Back".to_owned(),
        ]);
        return lines.join("\n");
    }
    let recipes = app.known_crafting_recipes();
    if recipes.is_empty() {
        return "\nNo recipes have been learned.\n\n[x] Analyze potions\n[Esc] Back".to_owned();
    }

    let mut lines = vec![String::new()];
    for (index, recipe) in recipes.iter().enumerate() {
        let marker = if index == app.crafting_selected {
            ">"
        } else {
            " "
        };
        lines.push(format!("{marker} {}", crafting_recipe_title(app, recipe)));
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Brew".to_owned(),
        "[x] Analyze potions".to_owned(),
        "[Esc] Back".to_owned(),
    ]);
    if recipes
        .get(app.crafting_selected)
        .is_some_and(|recipe| recipe.ingredient_quality.is_some())
    {
        lines.insert(
            lines.len().saturating_sub(1),
            format!(
                "[Left/Right] Grade: {} (DM-assessed)",
                ingredient_quality_title(app.crafting_ingredient_quality)
            ),
        );
    }
    lines.join("\n")
}

fn crafting_outcome_lines(app: &App, preview: &storyforge_core::CraftingPreview) -> [String; 2] {
    if let (Some(grade), Some(outcome)) = (preview.ingredient_quality, preview.quality_outcome) {
        return [
            format!(
                "Input grade: {} (DM-assessed).",
                ingredient_quality_title(grade)
            ),
            format!(
                "Result: {} (quality matrix; no roll).",
                craft_outcome_title(outcome)
            ),
        ];
    }
    if let Some(check) = &preview.check {
        let skill = check.skill.as_ref().map_or_else(
            || format!("{} check", ability_title(check.ability)),
            |skill_id| format!("{} check", crafting_skill_title(app, skill_id)),
        );
        let modifier = preview
            .check_modifier
            .map_or_else(|| "unavailable".to_owned(), |value| format!("{value:+}"));
        [
            format!(
                "Check: {skill} {modifier} vs DC {} ({} exceptional)",
                check.dc, check.exceptional_margin
            ),
            "Result: flawed on a miss, standard on success, exceptional at the margin.".to_owned(),
        ]
    } else {
        [
            "Check: None (crafting uses no roll).".to_owned(),
            "Result: standard outcome.".to_owned(),
        ]
    }
}

fn crafting_duration_line(duration_minutes: u32) -> String {
    if duration_minutes == 0 {
        "Duration: Instant".to_owned()
    } else {
        format!("Duration: {duration_minutes} minutes")
    }
}

fn ingredient_quality_title(quality: storyforge_core::IngredientQuality) -> &'static str {
    match quality {
        storyforge_core::IngredientQuality::Poor => "Poor",
        storyforge_core::IngredientQuality::Normal => "Normal",
        storyforge_core::IngredientQuality::Superior => "Superior",
    }
}

fn craft_outcome_title(outcome: storyforge_core::CraftOutcome) -> &'static str {
    match outcome {
        storyforge_core::CraftOutcome::Flawed => "Flawed",
        storyforge_core::CraftOutcome::Standard => "Normal",
        storyforge_core::CraftOutcome::Exceptional => "Exceptional",
    }
}

fn render_crafting_preview(app: &App) -> String {
    if app.crafting_deconstruction {
        return render_potion_deconstruction_preview(app);
    }
    let recipes = app.known_crafting_recipes();
    let Some(recipe) = recipes.get(app.crafting_selected).copied() else {
        return "\nNo known recipes are available.\n\nLearn a recipe through the story to see its preview here.".to_owned();
    };
    let ingredient_quality = recipe
        .ingredient_quality
        .as_ref()
        .map(|_| app.crafting_ingredient_quality);
    let Some(preview) = app
        .engine
        .crafting_preview_for_ingredient_quality(&recipe.id, ingredient_quality)
    else {
        return "\nThis recipe is not available in the active campaign.".to_owned();
    };

    let mut lines = vec![
        String::new(),
        format!("Recipe: {}", crafting_recipe_title(app, recipe)),
    ];
    if app.engine.can_use_crafting_foresight(&recipe.id)
        && let Some(rolls) = foresight_roll_labels(app.engine.state())
    {
        lines.push(format!("Foresight {rolls} · press a number to brew"));
    }
    lines.push(crafting_duration_line(preview.duration_minutes));
    if preview.duration_minutes > 0
        && let (Some(start), Some(end)) = (preview.current_minute, preview.completion_minute)
    {
        lines.push(format!(
            "Time: {} → {}",
            WorldClock {
                total_minutes: start
            }
            .display(),
            WorldClock { total_minutes: end }.display()
        ));
    }
    lines.extend(quest_deadline_warnings(
        app,
        u64::from(preview.duration_minutes),
    ));

    lines.push(String::new());
    lines.extend(crafting_outcome_lines(app, &preview));

    lines.push(String::new());
    lines.push("Ingredients:".to_owned());
    for ingredient in &preview.ingredients {
        lines.push(format!(
            "- {}  {}/{}",
            crafting_item_title(app, &ingredient.item),
            ingredient.available,
            ingredient.required
        ));
    }
    if let Some(tool) = &recipe.required_tool {
        lines.push(format!("Tool: {}", crafting_item_title(app, tool)));
    }
    if let Some(location) = &recipe.required_location {
        lines.push(format!("Location: {}", app.location_title(location)));
    }
    if let Some(permission) = &recipe.required_permission {
        lines.push(format!("Permission: {}", permission.description));
    }
    if !preview.due_schedules.is_empty() {
        lines.push(format!(
            "Schedule hooks due: {}",
            preview
                .due_schedules
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }

    lines.push(String::new());
    if let Some(reason) = &preview.blocked_reason {
        lines.push(format!("Unavailable: {reason}"));
    } else {
        lines.push("Inventory capacity is checked again when you brew.".to_owned());
        lines.push("Press Enter to brew; Esc returns without spending anything.".to_owned());
    }
    lines.join("\n")
}

fn render_potion_deconstruction_preview(app: &App) -> String {
    let mut lines = vec![String::new()];
    if let Some(message) = &app.creation_message {
        lines.push(message.clone());
        lines.push(String::new());
    }
    let Some(item) = app
        .engine
        .potion_deconstruction_items()
        .get(app.crafting_selected)
        .cloned()
    else {
        lines.push("No carried potions can teach an unknown recipe.".to_owned());
        return lines.join("\n");
    };
    let Some(profile) = app.engine.potion_deconstruction_profile(item.instance_id) else {
        return lines.join("\n");
    };
    let spell = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id == profile.spell)
        })
        .map_or_else(|| profile.spell.to_string(), |spell| spell.title.clone());
    lines.push(format!(
        "Potion: {}",
        crafting_item_title(app, &item.definition_id)
    ));
    lines.push(format!(
        "Spell: {spell}  (slot {})",
        app.deconstruction_slot
    ));
    lines.push(format!(
        "Check: {} vs DC {}",
        crafting_skill_title(app, &profile.skill),
        profile.dc
    ));
    match app
        .engine
        .potion_deconstruction_preview(item.instance_id, app.deconstruction_slot)
    {
        Ok(modifier) => {
            if app
                .engine
                .can_use_potion_deconstruction_foresight(item.instance_id, app.deconstruction_slot)
                && let Some(rolls) = foresight_roll_labels(app.engine.state())
            {
                lines.insert(0, format!("Foresight {rolls} · press a number to analyze"));
            }
            lines.push(format!("Modifier: {modifier:+}"));
            lines.push("Analysis destroys the potion and spends the spell slot.".to_owned());
            lines.push("Press Enter to analyze.".to_owned());
        }
        Err(reason) => lines.push(format!("Unavailable: {reason}")),
    }
    lines.join("\n")
}

fn crafting_recipe_title(app: &App, recipe: &RecipeDefinition) -> String {
    recipe.standard.first().map_or_else(
        || recipe.id.to_string(),
        |result| crafting_item_title(app, &result.definition),
    )
}

fn crafting_item_title(app: &App, item_id: &storyforge_core::ContentId) -> String {
    app.campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .items
                .iter()
                .find(|item| &item.id == item_id)
        })
        .map_or_else(|| item_id.to_string(), |item| item.title.clone())
}

fn crafting_skill_title(app: &App, skill_id: &storyforge_core::ContentId) -> String {
    app.campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .skills
                .iter()
                .find(|skill| &skill.id == skill_id)
        })
        .map_or_else(|| skill_id.to_string(), |skill| skill.title.clone())
}

/// Builds the static ASCII battle board used while combat is active.
fn render_combat_with_foresight(
    app: &App,
    combat: &storyforge_core::CombatState,
    width: u16,
) -> String {
    let mut text = render_combat_battle(app, combat, width);
    if combat.foresight_used_round != Some(combat.round) {
        let actions = app.combat_actions();
        let action = actions.get(app.engine.state().selected_choice);
        if action.is_some_and(|action| {
            action.supports_foresight_attack() || action.supports_foresight_check()
        }) && let Some(hint) = foresight_story_hint(app.engine.state(), "this action")
        {
            text.push_str(&hint);
        }
        if app.engine.can_use_spell_foresight()
            && action.is_some_and(|action| action.supports_opponent_foresight())
        {
            let rolls = app
                .engine
                .state()
                .foresight_rolls
                .iter()
                .enumerate()
                .map(|(index, value)| format!("{}={value}", index + 4))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = write!(
                text,
                "\nForesight {rolls}. Press a number for the opponent's check or save."
            );
        }
    }
    text
}

fn render_combat_battle(app: &App, combat: &storyforge_core::CombatState, width: u16) -> String {
    let state = app.engine.state();
    let derived_maximum = derived_player(app)
        .map(|derived| derived_value(&derived, "core.derived.max_hit_points"))
        .filter(|maximum| *maximum > 0);
    let (player_name, player_hp, player_max_hp) =
        state
            .player_character
            .as_ref()
            .map_or(("You".to_owned(), 0, 1), |character| {
                let max_hp = derived_maximum.unwrap_or_else(|| {
                    i32::from(
                        8 + storyforge_core::ability_modifier(character.abilities.constitution),
                    )
                    .max(1)
                });
                (character.name.clone(), character.hp, max_hp)
            });
    let player_life_label =
        match combat.life_state(storyforge_core::CombatTarget::Player, player_hp) {
            storyforge_core::CombatLifeState::Conscious => String::new(),
            storyforge_core::CombatLifeState::Downed => "DOWNED".to_owned(),
            storyforge_core::CombatLifeState::Stable => "STABLE".to_owned(),
        };
    let enemy_life_label = match combat.life_state(storyforge_core::CombatTarget::Enemy, player_hp)
    {
        storyforge_core::CombatLifeState::Conscious => String::new(),
        storyforge_core::CombatLifeState::Downed => "DOWNED".to_owned(),
        storyforge_core::CombatLifeState::Stable => "STABLE".to_owned(),
    };
    let player = [
        combat_player_role_label_for_app(app, state.character.as_ref()),
        player_name,
        hp_bar(player_hp, player_max_hp),
        player_life_label,
        "          /\\".to_owned(),
        "         /  \\".to_owned(),
        "        /_/\\_\\".to_owned(),
        "          ||".to_owned(),
        "      .---||---.".to_owned(),
        "     /    ||    \\".to_owned(),
        "          /\\".to_owned(),
        "         /__\\".to_owned(),
    ];
    let mut enemy = [
        "ENEMY 01 / 01 // WRAITH".to_owned(),
        combat.setup.enemy_name.clone(),
        opponent_hp_bar(combat.enemy_hp, combat.setup.enemy_hp),
        enemy_life_label,
        "       .-~~~~-.".to_owned(),
        "     .'  .--.  '.".to_owned(),
        "    /   (o  o)   \\".to_owned(),
        "   |      /\\      |".to_owned(),
        "   |   .-____-.   |".to_owned(),
        "    \\  \\_||||_/  /".to_owned(),
        "     '._/||||\\_.'".to_owned(),
        "        /_||_\\".to_owned(),
    ];
    apply_boss_art(combat, &mut enemy[4..]);
    let inner_width = usize::from(width);
    let gap = 4;
    let column_width = inner_width.saturating_sub(gap) / 2;
    let mut lines = vec![
        opposing_line(
            "COMBAT / PRACTICE RING",
            &format!("ROUND {:02}", combat.round),
            inner_width,
        ),
        "=".repeat(inner_width),
        String::new(),
    ];
    lines.extend(
        player
            .iter()
            .zip(enemy.iter())
            .map(|(left, right)| format!("{left:<column_width$}    {right:>column_width$}")),
    );
    if let Some(aura) = app.engine.visible_duel_aura() {
        lines.push(format!("Aura · {} · {aura:?}", combat.setup.enemy_name));
    }
    if let Some((elapsed, required)) = app.engine.duel_observation_progress() {
        lines.push(format!("Observation · {elapsed}/{required}s"));
    }
    lines.extend([
        String::new(),
        "-".repeat(inner_width),
        "LAST EXCHANGE".to_owned(),
    ]);
    let updates = recent_combat_updates(state, &combat.setup.enemy_name);
    if updates.is_empty() {
        lines.push("> The rain stills. Choose your opening move.".to_owned());
    } else {
        lines.extend(updates.into_iter().map(|update| format!("> {update}")));
    }
    lines.join("\n")
}

fn apply_boss_art(combat: &storyforge_core::CombatState, rows: &mut [String]) {
    if let Some(phase) = combat.active_boss_phase()
        && !phase.art.is_empty()
    {
        for (index, row) in rows.iter_mut().enumerate() {
            *row = phase.art.get(index).cloned().unwrap_or_default();
        }
    }
}

fn combat_player_role_label_for_app(app: &App, character: Option<&CharacterAggregate>) -> String {
    let catalog = app
        .campaign
        .as_ref()
        .map(|campaign| &campaign.ruleset.catalog);
    combat_player_role_label(character, catalog)
}

fn combat_player_role_label(
    character: Option<&CharacterAggregate>,
    catalog: Option<&storyforge_core::RulesetCatalog>,
) -> String {
    let Some(character) = character else {
        return "PLAYER // CASTER".to_owned();
    };
    if character.classes.len() > 1 {
        return "PLAYER // MULTICLASS".to_owned();
    }
    let Some(class) = character.classes.first() else {
        return "PLAYER".to_owned();
    };
    let Some(definition) = catalog.and_then(|catalog| {
        catalog
            .classes
            .iter()
            .find(|definition| definition.id == class.class_id)
    }) else {
        return "PLAYER".to_owned();
    };
    format!("PLAYER // {}", definition.title.to_uppercase())
}

/// Places a label at each edge of one fixed-width status line.
fn opposing_line(left: &str, right: &str, width: usize) -> String {
    let spacing = width.saturating_sub(left.len() + right.len());
    if spacing == 0 {
        format!("{left} | {right}")
    } else {
        format!("{left}{}{right}", " ".repeat(spacing))
    }
}

/// Formats a compact HP bar without introducing a second combat widget state.
fn hp_bar(current: i32, maximum: i32) -> String {
    const WIDTH: usize = 14;
    let maximum = maximum.max(1);
    let current = current.clamp(0, maximum);
    let width = i32::try_from(WIDTH).unwrap_or(i32::MAX);
    let filled = usize::try_from(current.saturating_mul(width) / maximum).unwrap_or(0);
    format!(
        "HP [{}{}] {}/{}",
        "#".repeat(filled),
        ".".repeat(WIDTH.saturating_sub(filled)),
        current,
        maximum
    )
}

/// Shows an opponent's condition without exposing its exact hit points.
fn opponent_hp_bar(current: i32, maximum: i32) -> String {
    let bar = hp_bar(current, maximum);
    bar.rsplit_once(' ')
        .map_or_else(|| bar.clone(), |(gauge, _)| gauge.to_owned())
}

/// Returns the last two meaningful exchanges in chronological order.
fn recent_combat_updates(state: &storyforge_core::GameState, enemy_name: &str) -> Vec<String> {
    let mut updates = state
        .event_log
        .iter()
        .rev()
        .filter_map(|event| match event {
            GameEvent::CombatSunlightDamageApplied { amount, .. } => {
                Some(format!("Direct sunlight deals {amount} damage to you."))
            }
            GameEvent::CombatDamageApplied { target, amount, .. }
                if *target == CombatTarget::Enemy =>
            {
                Some(format!("{enemy_name} takes {amount} damage."))
            }
            GameEvent::CombatDamageApplied {
                target,
                amount,
                remaining_hp,
                ..
            } => Some(format!(
                "{} takes {} damage. {} HP remains.",
                match target {
                    storyforge_core::CombatTarget::Player => "You",
                    storyforge_core::CombatTarget::Enemy => enemy_name,
                },
                amount,
                remaining_hp
            )),
            GameEvent::CombatHitPointsSensed { hit_points } => Some(format!(
                "Hit point reading · {enemy_name}: {hit_points} HP."
            )),
            GameEvent::CombatAttackResolved {
                attacker,
                total,
                target_ac,
                hit,
            } if !hit => Some(format!(
                "{} misses with {} against AC {}.",
                match attacker {
                    storyforge_core::CombatActor::Player => "Your spell",
                    storyforge_core::CombatActor::Enemy => enemy_name,
                },
                total,
                target_ac
            )),
            GameEvent::CombatPlayerHealed { hp } => Some(format!("You recover to {hp} HP.")),
            GameEvent::CombatEscapeResolved { total, dc, success } => Some(format!(
                "Escape check: {} vs DC {}. {}.",
                total,
                dc,
                if *success {
                    "You break away"
                } else {
                    "No escape"
                }
            )),
            event @ (GameEvent::CombatGrappleResolved { .. }
            | GameEvent::CombatDisarmResolved { .. }
            | GameEvent::GrappleEscapeContestResolved { .. }) => {
                grapple_combat_update(event, enemy_name)
            }
            GameEvent::CombatConditionEscapeResolved {
                check, dc, success, ..
            } => Some(format!(
                "{enemy_name} tries to break free: {} vs DC {dc}. {}.",
                check.total,
                if *success {
                    "Breaks free"
                } else {
                    "Still restrained"
                }
            )),
            GameEvent::CombatEnded { outcome, .. } => Some(
                match outcome {
                    storyforge_core::CombatOutcome::Victory => "Victory. The ring falls silent.",
                    storyforge_core::CombatOutcome::Escaped => "You escape the ring.",
                    storyforge_core::CombatOutcome::Defeat => "Defeat. The rain closes in.",
                    storyforge_core::CombatOutcome::OpponentEscaped => "The opponent escapes.",
                }
                .to_owned(),
            ),
            _ => healing_combat_update(event),
        })
        .take(2)
        .collect::<Vec<_>>();
    updates.reverse();
    updates
}

fn healing_combat_update(event: &GameEvent) -> Option<String> {
    let (title, previous_hp, current_hp, roll) = match event {
        GameEvent::MagicalAdrenalineUsed {
            previous_hp,
            current_hp,
            roll,
            ..
        } => ("Magical Adrenaline", previous_hp, current_hp, roll),
        GameEvent::ClassHealingUsed {
            feature_title,
            previous_hp,
            current_hp,
            roll,
            ..
        } => (feature_title.as_str(), previous_hp, current_hp, roll),
        _ => return None,
    };
    Some(format!(
        "{title} restores {} HP ({} HP total; {}).",
        current_hp.saturating_sub(*previous_hp),
        current_hp,
        roll.summary()
    ))
}

fn grapple_combat_update(event: &GameEvent, enemy_name: &str) -> Option<String> {
    match event {
        GameEvent::CombatGrappleResolved {
            player_total,
            opponent_total,
            success,
            ..
        } => Some(format!(
            "Grapple contest: you {player_total} vs. {enemy_name} {opponent_total}. {}.",
            if *success { "grappled" } else { "no hold" }
        )),
        GameEvent::CombatDisarmResolved {
            object,
            player_total,
            opponent_total,
            success,
            ..
        } => Some(format!(
            "Disarm contest: you {player_total} vs. {enemy_name} {opponent_total}. {} {}.",
            if *success { "dropped" } else { "kept" },
            object.title
        )),
        GameEvent::GrappleEscapeContestResolved {
            opponent_check,
            player_check,
            success,
            ..
        } => Some(format!(
            "{} grapple escape: {} vs. your {}. {}.",
            enemy_name,
            opponent_check.total,
            player_check.total,
            if *success {
                "broke free"
            } else {
                "remains grappled"
            }
        )),
        _ => None,
    }
}

/// Renders the current creation step and the player-facing state that will be saved.
#[expect(
    clippy::too_many_lines,
    reason = "creation copy is kept in one ordered story panel"
)]
fn render_creation_story(app: &App) -> String {
    let draft = &app.creation.draft;
    let heading = app.configured_creation_step().map_or_else(
        || format!("{:?}", app.creation.stage),
        |step| step.title.clone(),
    );
    let mut lines = vec![format!("Character creation: {heading}"), String::new()];
    match app.creation.stage {
        CreationStage::Configured => {
            let Some(step) = app.configured_creation_step() else {
                lines.push("The active ruleset step is missing.".to_owned());
                return lines.join("\n");
            };
            if !step.description.is_empty() {
                lines.push(step.description.clone());
                lines.push(String::new());
            }
            match &step.kind {
                CreationStepKind::Identity => {
                    let name_marker = if app.identity_field == crate::app::IdentityField::Name {
                        ">"
                    } else {
                        " "
                    };
                    let pronouns_marker =
                        if app.identity_field == crate::app::IdentityField::Pronouns {
                            ">"
                        } else {
                            " "
                        };
                    lines.push(format!("{name_marker} Name: {}", draft.name));
                    lines.push(format!(
                        "{pronouns_marker} Pronouns: {}",
                        ["he/him", "she/her", "they/them"][app.pronoun_selected]
                    ));
                    let age_marker = if app.identity_field == crate::app::IdentityField::Age {
                        ">"
                    } else {
                        " "
                    };
                    lines.push(format!(
                        "{age_marker} Age: {}",
                        draft
                            .age_years
                            .map_or_else(|| "optional".into(), |age| age.to_string())
                    ));
                    lines.push(
                        "Type directly. Tab switches fields. F2 edits age. Enter continues."
                            .to_owned(),
                    );
                }
                CreationStepKind::AbilityScores => lines.extend([
                    "Choose how your abilities are made.".to_owned(),
                    "Digital Roll uses six runtime-random 4d6-drop-lowest rolls.".to_owned(),
                    "Point Buy gives you 27 points across scores from 8 to 15.".to_owned(),
                    "Use Up/Down to choose a row and Left/Right to edit.".to_owned(),
                ]),
                CreationStepKind::AbilityAdjustments => {
                    let grants = app.ability_adjustment_grants();
                    if grants.is_empty() {
                        lines.push("No flexible ability increases are active.".to_owned());
                    } else {
                        lines.push("Assign each earned increase to an ability.".to_owned());
                        for grant in grants {
                            let assigned = draft
                                .ability_adjustments
                                .get(&grant.source)
                                .map_or(0, Vec::len);
                            lines.push(format!(
                                "{}: {}/{} assigned (+{} each)",
                                app.creation_title(&grant.source),
                                assigned,
                                grant.count,
                                grant.amount
                            ));
                        }
                    }
                    lines.push("Enter assigns the highlighted ability.".to_owned());
                }
                CreationStepKind::Review => {
                    lines.push(format!("Name: {} ({})", draft.name, draft.pronouns));
                    for (category, selected) in &draft.selections {
                        let title = app
                            .campaign
                            .as_ref()
                            .and_then(|campaign| {
                                campaign
                                    .ruleset
                                    .catalog
                                    .creation_categories
                                    .iter()
                                    .find(|candidate| candidate.id == *category)
                            })
                            .map_or_else(
                                || category.to_string(),
                                |category| category.title.clone(),
                            );
                        lines.push(format!(
                            "{title}: {}",
                            selected
                                .iter()
                                .map(|id| app.creation_title(id))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                    }
                    lines.extend([
                        String::new(),
                        "Press Enter to confirm this character.".to_owned(),
                    ]);
                }
                CreationStepKind::Category(_) => {
                    lines.push("Use Up/Down to choose. Enter selects. i opens details.".to_owned());
                }
            }
        }
        CreationStage::Identity => {
            let name_marker = if app.identity_field == crate::app::IdentityField::Name {
                ">"
            } else {
                " "
            };
            let pronouns_marker = if app.identity_field == crate::app::IdentityField::Pronouns {
                ">"
            } else {
                " "
            };
            lines.push(format!("{name_marker} Name: {}", draft.name));
            let pronouns = ["he/him", "her/she", "they/them"][app.pronoun_selected];
            lines.push(format!("{pronouns_marker} Pronouns: {pronouns}"));
            for (index, choice) in ["he/him", "her/she", "they/them"].iter().enumerate() {
                let marker = if index == app.pronoun_selected {
                    ">"
                } else {
                    " "
                };
                lines.push(format!("  {marker} {choice}"));
            }
            lines.push("[Up/Down] choose pronouns".to_owned());
            lines.push(String::new());
            let age_marker = if app.identity_field == crate::app::IdentityField::Age {
                ">"
            } else {
                " "
            };
            lines.push(format!(
                "{age_marker} Age: {}",
                draft
                    .age_years
                    .map_or_else(|| "optional".into(), |age| age.to_string())
            ));
            lines.push(
                "Type directly. Tab switches fields. F2 edits age. Enter continues.".to_owned(),
            );
        }
        CreationStage::Review => {
            lines.extend([
                format!("Name: {} ({})", draft.name, draft.pronouns),
                format!(
                    "Background: {}",
                    draft
                        .background
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id))
                ),
                format!(
                    "Traits: {}",
                    draft
                        .traits
                        .iter()
                        .map(|id| creation_summary(app, id))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                format!(
                    "Casting: {}; study: {}",
                    draft.casting_style.map_or("missing", casting_style_title),
                    draft
                        .study_interest
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id))
                ),
                format!(
                    "Affiliation: {}",
                    draft
                        .affiliation
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id))
                ),
                format!(
                    "Equipment: {}; companion: {}",
                    draft
                        .equipment_package
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id)),
                    draft
                        .companion
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id))
                ),
                format!(
                    "Wand: {}",
                    draft
                        .wand
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id))
                ),
                String::new(),
                "Press Enter to confirm this character.".to_owned(),
            ]);
        }
        CreationStage::AbilityScores => {
            lines.extend([
                "Final step: choose how your abilities are made.".to_owned(),
                "Digital Roll uses six runtime-random 4d6-drop-lowest rolls.".to_owned(),
                "Point Buy gives you 27 points across scores from 8 to 15.".to_owned(),
                "Use Up/Down to choose a row and Left/Right to edit.".to_owned(),
            ]);
        }
        _ => {
            lines.push("Use up/down to choose. Enter selects. i opens details.".to_owned());
            if app.creation.stage == CreationStage::CompanionShop {
                lines.push(
                    "Inspect a companion with Enter; press Enter again to adopt it.".to_owned(),
                );
            }
            if app.creation.stage == CreationStage::WandShop {
                lines.push(
                    "The trial candidates are recorded the first time this shop opens.".to_owned(),
                );
            }
        }
    }
    if let Some(message) = &app.creation_message {
        lines.extend([String::new(), message.to_owned()]);
    }
    lines.join("\n")
}
/// Four-column detail grid used in standard mode.
fn render_detail_grid(frame: &mut Frame, area: Rect, app: &App) {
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
fn render_actions_panel(frame: &mut Frame, area: Rect, app: &App) {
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

fn render_map_actions(app: &App) -> String {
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

fn render_story_actions(app: &App) -> String {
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

fn append_story_hints(app: &App, lines: &mut Vec<String>) {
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

fn render_cipher_screen(frame: &mut Frame, area: Rect, app: &App) {
    if let Some(pending) = &app.pending_inspiration {
        render_pane(
            frame,
            area,
            "Heroic Inspiration",
            inspiration_text(pending),
            app.theme,
            true,
            0,
        );
        return;
    }
    if app.cipher_editing.is_some() {
        render_pane(
            frame,
            area,
            "Write a cipher",
            render_cipher_actions(app),
            app.theme,
            true,
            u16::MAX,
        );
        return;
    }
    let [list, preview] =
        Layout::vertical([Constraint::Percentage(35), Constraint::Fill(1)]).areas(area);
    let labels = cipher_labels(app)
        .into_iter()
        .enumerate()
        .map(|(index, label)| {
            let marker = if index == app.cipher_selected {
                ">"
            } else {
                " "
            };
            format!("{marker} {label}")
        })
        .collect::<Vec<_>>()
        .join("\n");
    render_pane_with_selected_line(
        frame,
        list,
        "Ciphers",
        labels,
        PaneRenderOptions {
            theme: app.theme,
            focused: true,
            scroll_offset: 0,
            selected_line: Some(app.cipher_selected),
        },
    );
    let text = cipher_preview(app)
        .unwrap_or_else(|| "Choose Write a cipher to create a message.".to_owned());
    let text = if let Some(message) = &app.creation_message {
        format!("{message}\n\n{text}")
    } else {
        text
    };
    render_pane(
        frame,
        preview,
        "Cipher details",
        text,
        app.theme,
        true,
        app.scroll.story,
    );
}

fn cipher_preview(app: &App) -> Option<String> {
    match app.cipher_options().get(app.cipher_selected)? {
        CipherOption::Write => None,
        CipherOption::Written(id) => {
            let cipher = app.engine.state().ciphers.get(id)?;
            let recipients = cipher
                .recipients()
                .iter()
                .filter_map(|actor| app.engine.relationship_rules().actor(actor))
                .map(|actor| actor.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            Some(format!(
                "{}\nDecipher DC: {}\n\nCiphertext: {}\n\nOriginal: {}{}",
                cipher.title,
                cipher.difficulty,
                cipher.ciphertext,
                cipher.plaintext(),
                if recipients.is_empty() {
                    String::new()
                } else {
                    format!("\nTaught to: {recipients}")
                }
            ))
        }
        CipherOption::Discovered(id) => {
            let cipher = app.engine.state().discovered_ciphers.get(id)?;
            let reading = cipher.readable_text().map_or_else(
                || "Press Enter to attempt an Intelligence check.".to_owned(),
                |text| format!("Original: {text}"),
            );
            let foresight = if app.engine.can_use_cipher_foresight(id) {
                foresight_story_hint(app.engine.state(), "this cipher").unwrap_or_default()
            } else {
                String::new()
            };
            Some(format!(
                "{}\nAuthor: {}\n\nCiphertext: {}\n\n{reading}{foresight}",
                cipher.title(),
                cipher.author(),
                cipher.ciphertext()
            ))
        }
        CipherOption::RevealWithSpell(id) => {
            let spell = app.engine.cipher_reveal_spell(id)?;
            let cipher = app.engine.state().discovered_ciphers.get(id)?;
            Some(format!(
                "{}\n\nCast {} to reveal the message. The spell must be available. A leveled cast spends a slot.",
                cipher.title(),
                spell.title
            ))
        }
        CipherOption::Teach { cipher, actor } => {
            let written = app.engine.state().ciphers.get(cipher)?;
            let recipient = app.engine.relationship_rules().actor(actor)?;
            Some(format!("Teach {} to {}.", written.title, recipient.name))
        }
    }
}

fn cipher_labels(app: &App) -> Vec<String> {
    app.cipher_options()
        .into_iter()
        .filter_map(|option| match option {
            CipherOption::Write => Some("Write a cipher".to_owned()),
            CipherOption::Written(id) => app
                .engine
                .state()
                .ciphers
                .get(&id)
                .map(|cipher| cipher.title.clone()),
            CipherOption::Discovered(id) => app
                .engine
                .state()
                .discovered_ciphers
                .get(&id)
                .map(|cipher| cipher.title().to_owned()),
            CipherOption::RevealWithSpell(id) => {
                let spell = app.engine.cipher_reveal_spell(&id)?;
                let cipher = app.engine.state().discovered_ciphers.get(&id)?;
                Some(format!("Reveal {} with {}", cipher.title(), spell.title))
            }
            CipherOption::Teach { cipher, actor } => {
                let written = app.engine.state().ciphers.get(&cipher)?;
                let recipient = app.engine.relationship_rules().actor(&actor)?;
                Some(format!("Teach {} to {}", written.title, recipient.name))
            }
        })
        .collect()
}

fn render_cipher_actions(app: &App) -> String {
    if let Some(field) = app.cipher_editing {
        let prompt = match field {
            CipherField::Title => "Enter a cipher title.",
            CipherField::Message => "Enter the message to encode.",
        };
        return format!(
            "{prompt}\n\n> {}\n\n[Enter] Continue  [Esc] Cancel",
            app.cipher_input
        );
    }
    let mut lines = Vec::new();
    for (index, label) in cipher_labels(app).iter().enumerate() {
        let marker = if index == app.cipher_selected {
            ">"
        } else {
            " "
        };
        lines.push(format!("{marker} {label}"));
    }
    if let Some(preview) = cipher_preview(app) {
        lines.push(String::new());
        lines.push(preview);
    }
    if let Some(message) = &app.creation_message {
        lines.push(message.clone());
    }
    lines.join("\n")
}

fn render_metamorph_actions(app: &App) -> String {
    if app.metamorph_editing {
        return format!(
            "\nDescribe height, weight, face, voice, hair, or distinguishing marks.\n\n> {}\n\n[Enter] Apply  [Esc] Cancel",
            app.metamorph_input
        );
    }
    let character = app.engine.state().character.as_ref();
    let aquatic = character.is_some_and(|character| character.aquatic_adaptation);
    let appearance = character
        .and_then(|character| character.transformed_appearance.as_deref())
        .unwrap_or("Original");
    let choices = [
        "Describe a new appearance",
        "Restore original appearance",
        if aquatic {
            "Remove aquatic adaptation"
        } else {
            "Adapt to water"
        },
    ];
    let mut lines = vec![
        format!("Appearance: {appearance}"),
        format!(
            "Aquatic adaptation: {}",
            if aquatic { "Active" } else { "Inactive" }
        ),
        String::new(),
    ];
    for (index, choice) in choices.iter().enumerate() {
        let marker = if index == app.metamorph_selected {
            ">"
        } else {
            " "
        };
        lines.push(format!("{marker} {choice}"));
    }
    if let Some(message) = &app.creation_message {
        lines.push(message.clone());
    }
    lines.join("\n")
}

fn render_condition_appearance(app: &App) -> String {
    if app.appearance_editor.editing {
        return format!(
            "\nDescribe the changed appearance.\n\n> {}\n\n[Enter] Apply  [Esc] Cancel",
            app.appearance_editor.input
        );
    }
    let mut lines = Vec::new();
    for (index, (condition, description)) in app.engine.appearance_conditions().iter().enumerate() {
        let marker = if index == app.appearance_editor.selected {
            ">"
        } else {
            " "
        };
        lines.push(format!(
            "{marker} {condition}: {}",
            description.as_deref().unwrap_or("Not described")
        ));
    }
    if let Some(message) = &app.creation_message {
        lines.push(message.clone());
    }
    lines.join("\n")
}

fn render_deferred_recipe_actions(app: &App) -> String {
    let mut lines = vec![String::new()];
    let Some(campaign) = app.campaign.as_ref() else {
        return lines.join("\n");
    };
    for (index, (category, option)) in app.deferred_choices().iter().enumerate() {
        let catalog = &campaign.ruleset.catalog;
        let category_title = catalog
            .creation_categories
            .iter()
            .find(|entry| &entry.id == category)
            .map_or(category.as_str(), |entry| entry.title.as_str());
        let option_title = catalog
            .options
            .iter()
            .find(|entry| &entry.id == option)
            .map_or(option.as_str(), |entry| entry.title.as_str());
        let marker = if index == app.recipe_choice_selected {
            ">"
        } else {
            " "
        };
        lines.push(format!("{marker} {category_title} — {option_title}"));
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Select  [Esc] Back".to_owned(),
    ]);
    lines.join("\n")
}

fn render_world_conditions_actions(app: &App) -> String {
    let conditions = app.world_action_removable_conditions();
    let mut lines = vec![String::new()];
    for (index, condition) in conditions.iter().enumerate() {
        let marker = if index == app.world_condition_selected {
            ">"
        } else {
            " "
        };
        let title = app
            .campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .conditions
                    .iter()
                    .find(|definition| definition.id == *condition)
            })
            .map_or_else(
                || condition.to_string(),
                |definition| definition.title.clone(),
            );
        let cost = app
            .campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .conditions
                    .iter()
                    .find(|definition| definition.id == *condition)
            })
            .map_or("action", |definition| {
                if definition
                    .tags
                    .contains(&storyforge_core::ConditionTag::BonusActionRemovable)
                {
                    "a bonus action"
                } else {
                    "an action"
                }
            });
        lines.push(format!("{marker} Dismiss {title} with {cost}"));
    }
    if conditions.is_empty() {
        lines.push("No dismissible world conditions are active.".to_owned());
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Dismiss  [Esc] Back".to_owned(),
    ]);
    lines.join("\n")
}

fn selected_action_line(app: &App, content: &str, focused: bool) -> Option<usize> {
    if !matches!(
        app.screen,
        Screen::Creation
            | Screen::Story
            | Screen::WorldConditions
            | Screen::RecipeChoices
            | Screen::Ciphers
            | Screen::School
            | Screen::Resources
            | Screen::Puzzles
            | Screen::Exams
            | Screen::Wait
    ) || !focused
    {
        return None;
    }
    content.lines().position(|line| line.starts_with("> "))
}

/// Renders the actions currently available during a one-versus-one duel.
fn render_combat_actions(app: &App, combat: &storyforge_core::CombatState) -> String {
    let actions = app.combat_actions();
    let selected = app.engine.state().selected_choice % actions.len();
    let mut lines = vec![
        String::new(),
        format!("DUEL: {}", combat.setup.enemy_name),
        format!("Round {}", combat.round),
        String::new(),
    ];
    if let Some(message) = &app.creation_message
        && app.pending_combat_action.is_some()
    {
        lines.push(message.clone());
    }
    append_combat_exhaustion_status(&mut lines, combat, effective_player_exhaustion(app));
    append_combat_condition_status(&mut lines, app, combat);
    if let Some(pending) = &combat.pending_condition_resistance {
        return render_pending_condition_resistance(app, combat, pending, lines);
    }
    if let Some(pending) = combat.pending_hazard_resistances.first() {
        return render_pending_hazard_resistance(app, pending, lines);
    }
    if let Some(pending) = &combat.pending_enemy_attack {
        return render_pending_combat_reaction(app, combat, pending, lines);
    }
    if let Some(pending) = combat.pending_enemy_spell.as_deref() {
        return render_pending_hostile_spell_reaction(app, combat, pending, lines);
    }
    append_combat_separation_status(&mut lines, combat);
    for snapshot in app.engine.state().combatant_snapshots() {
        if let storyforge_core::BattlefieldActor::Companion(id) = snapshot.actor {
            let name = app
                .engine
                .relationship_rules()
                .actor(&id)
                .map_or(id.as_str(), |actor| actor.name.as_str());
            let position = snapshot.position_feet.map_or_else(
                || "position unknown".to_owned(),
                |feet| format!("{feet} ft"),
            );
            lines.push(format!(
                "{name}: {position}, {}",
                if snapshot.acted == Some(true) {
                    "acted"
                } else {
                    "ready"
                }
            ));
        }
    }
    for (index, action) in actions.iter().enumerate() {
        let marker = if index == selected { ">" } else { " " };
        let label = render_combat_action_label(app, combat, *action);
        let status = match action {
            CombatAction::CastLeveledSpell => {
                if app
                    .character
                    .as_ref()
                    .and_then(|character| character.spellcasting.slots.first())
                    .is_some_and(|slot| slot.remaining > 0)
                {
                    ""
                } else {
                    " (no slot)"
                }
            }
            CombatAction::UseItem if !combat.item_available => " (used)",
            _ => "",
        };
        lines.push(format!("{marker} {label}{status}"));
    }
    if app
        .engine
        .state()
        .character
        .as_ref()
        .is_some_and(|character| {
            character
                .features
                .iter()
                .any(|id| id.as_str() == "ww.feature.school.jinxes.magical-adrenaline")
        })
    {
        lines.push("[M] Use Magical Adrenaline bonus action".to_owned());
    }
    if app.engine.metamorph_magic_available() {
        lines.push("[A] Metamorph Magic".to_owned());
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Resolve".to_owned(),
    ]);
    lines.join("\n")
}

const WEAPON_REROLL_LABEL: &str = "Weapon strike · reroll low damage dice";

fn render_combat_action_label(
    app: &App,
    combat: &storyforge_core::CombatState,
    action: CombatAction,
) -> String {
    match action {
        CombatAction::CallSummon { .. }
        | CombatAction::DismissSummon { .. }
        | CombatAction::UseSummon { .. } => render_summon_action_label(combat, action),
        CombatAction::PrepareCounter { index } => {
            combat.counters().get(usize::from(index)).map_or_else(
                || "Prepare counter".to_owned(),
                |counter| format!("Prepare {}", counter.title),
            )
        }
        CombatAction::RespondToSurrender { response } => match response {
            storyforge_core::SurrenderResponse::Accept => "Accept surrender".to_owned(),
            storyforge_core::SurrenderResponse::Refuse => "Refuse surrender".to_owned(),
            storyforge_core::SurrenderResponse::DemandTerms => "Request surrender terms".to_owned(),
        },
        CombatAction::RespondToSurrenderDemand { accept: true } => "Surrender".to_owned(),
        CombatAction::RespondToSurrenderDemand { accept: false } => {
            "Refuse to surrender".to_owned()
        }
        CombatAction::UseInteractable { index } => combat
            .available_interactables()
            .iter()
            .find(|(i, _)| *i == index)
            .map_or_else(
                || "Use interaction".to_owned(),
                |(_, item)| {
                    let verb = if combat.retrieval_item(&item.id).is_some() {
                        "Retrieve"
                    } else {
                        "Use"
                    };
                    format!("{verb} {}", item.title)
                },
            ),
        CombatAction::Grapple => "Grapple (contest)".to_owned(),
        CombatAction::Intimidate => "Intimidate opponent".to_owned(),
        CombatAction::MartialGrapple => "Grapple (bonus action)".to_owned(),
        CombatAction::MartialPin => "Martial Artist: Pin (grapple contest)".to_owned(),
        CombatAction::MartialTakedown => "Martial Artist: Takedown (grapple contest)".to_owned(),
        CombatAction::ReleaseGrapple => "Release grapple".to_owned(),
        CombatAction::Disarm { object_index } => render_disarm_label(app, combat, object_index),
        CombatAction::MartialDisarm { object_index, take } => {
            render_martial_disarm_label(app, combat, object_index, take)
        }
        CombatAction::UnarmedStrike => attack_action_label(app, "Unarmed strike"),
        CombatAction::UseCharmAction => "Charm eligible humanoid".to_owned(),
        CombatAction::CalmBeast => "Beast Whisperer · Wisdom (Magical Creatures)".to_owned(),
        CombatAction::UseClassHealing { feature_index } => {
            class_healing_action_label(app, feature_index)
        }
        CombatAction::UseMetamorphMagic => "Use Metamorph Magic".to_owned(),
        CombatAction::SenseHitPoints => "Sense hit points".to_owned(),
        CombatAction::WeaponStrike => attack_action_label(app, "Weapon strike"),
        CombatAction::WeaponStrikeRerollLowDamage => attack_action_label(app, WEAPON_REROLL_LABEL),
        CombatAction::WeaponStrikeWithOffhand => "Weapon strike · offhand bonus attack".to_owned(),
        CombatAction::CastCantrip => "Cast cantrip".to_owned(),
        CombatAction::CastLeveledSpell => "Cast leveled spell".to_owned(),
        CombatAction::EndTurn => "End turn".to_owned(),
        CombatAction::CompleteDelayedSpell => "Complete delayed spell".to_owned(),
        CombatAction::UseItem => format!("Use {}", combat.setup.item_name),
        CombatAction::AttemptEscape => "Attempt escape".to_owned(),
        CombatAction::AttemptStabilization => "Medicine check to stabilize".to_owned(),
        CombatAction::UseSustainedSpell => app
            .engine
            .sustained_spell_action_title()
            .unwrap_or("Use sustained spell")
            .to_owned(),
        CombatAction::MaintainDedication => format!(
            "Maintain {} dedication",
            app.engine.dedication_upkeep_title().unwrap_or("spell")
        ),
        CombatAction::ReleaseConcentration => "Release concentration/dedication".to_owned(),
        CombatAction::MoveCloser | CombatAction::MoveAway | CombatAction::MoveThroughOpponent => {
            let label = match action {
                CombatAction::MoveCloser => "Move closer",
                CombatAction::MoveAway => "Move away",
                _ => "Move through the opponent's space",
            };
            app.engine.duel_movement_destination(action).map_or_else(
                || label.to_owned(),
                |feet| format!("{label} (to {feet} ft)"),
            )
        }
        CombatAction::StandUp => app.engine.duel_stand_cost().map_or_else(
            || "Stand up".to_owned(),
            |feet| format!("Stand up ({feet} ft)"),
        ),
        CombatAction::RemoveActionRemovableCondition { condition_index } => {
            render_action_removable_condition(app, condition_index)
        }
        CombatAction::DismissBonusCondition { condition_index } => app
            .engine
            .player_bonus_removable_conditions()
            .get(usize::from(condition_index))
            .map_or_else(
                || "Dismiss condition (bonus action)".to_owned(),
                |id| format!("Dismiss {id} (bonus action)"),
            ),
    }
}

fn class_healing_action_label(app: &App, feature_index: u16) -> String {
    app.engine
        .duel_class_healing_options()
        .into_iter()
        .find(|(index, _)| *index == feature_index)
        .map_or_else(
            || "Use healing feature".to_owned(),
            |(_, title)| format!("{title} (bonus action)"),
        )
}

fn render_summon_action_label(
    combat: &storyforge_core::CombatState,
    action: CombatAction,
) -> String {
    match action {
        CombatAction::CallSummon { index } => combat
            .available_summon_calls()
            .into_iter()
            .find(|(i, _)| *i == index)
            .map_or_else(
                || "Call helper".into(),
                |(_, summon)| format!("Call {}", summon.title),
            ),
        CombatAction::DismissSummon { index } => combat
            .available_summon_dismissals()
            .into_iter()
            .find(|(i, _)| *i == index)
            .map_or_else(
                || "Dismiss helper".into(),
                |(_, summon)| format!("Dismiss {}", summon.title),
            ),
        CombatAction::UseSummon {
            summon_index,
            interaction_index,
        } => combat
            .available_summon_interactions()
            .into_iter()
            .find(|(s, i, _)| *s == summon_index && *i == interaction_index)
            .map_or_else(
                || "Direct helper".into(),
                |(_, _, item)| format!("Direct helper: {}", item.title),
            ),
        _ => unreachable!("only summon actions are rendered here"),
    }
}

fn render_martial_disarm_label(
    app: &App,
    combat: &storyforge_core::CombatState,
    object_index: u16,
    take: bool,
) -> String {
    let outcome = if take { "take" } else { "drop" };
    format!(
        "Martial Artist: {} ({outcome} on success)",
        render_disarm_label(app, combat, object_index)
    )
}

fn render_disarm_label(
    app: &App,
    combat: &storyforge_core::CombatState,
    object_index: u16,
) -> String {
    app.engine
        .state()
        .combat
        .as_ref()
        .and_then(|combat| combat.enemy_held_objects.get(usize::from(object_index)))
        .map_or_else(
            || "Disarm held object".to_owned(),
            |object| {
                if object
                    .disarm_advantage_expires_after_round
                    .is_some_and(|expires_after_round| combat.round < expires_after_round)
                {
                    format!("Disarm {} (opponent Advantage)", object.title)
                } else {
                    format!("Disarm {}", object.title)
                }
            },
        )
}

fn attack_action_label(app: &App, title: &str) -> String {
    let attacks = app.engine.duel_attack_action_attack_count();
    if attacks > 1 {
        format!("{title} ({attacks} attacks)")
    } else {
        title.to_owned()
    }
}

fn render_action_removable_condition(app: &App, condition_index: u16) -> String {
    let title = app
        .engine
        .player_action_removable_conditions()
        .get(usize::from(condition_index))
        .and_then(|condition| {
            app.campaign.as_ref().and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .conditions
                    .iter()
                    .find(|definition| definition.id == *condition)
            })
        })
        .map_or("condition", |definition| definition.title.as_str());
    format!("Remove {title}")
}

fn append_duel_movement_status(lines: &mut Vec<String>, combat: &storyforge_core::CombatState) {
    if combat.setup.movement.is_some()
        && let Some(opponent) = combat.setup.opponent
    {
        let flight = combat.setup.movement.is_some_and(|movement| {
            movement.environment == storyforge_core::DuelMovementEnvironment::BroomstickFlight
        });
        lines.push(format!(
            "Separation: {} ft{}",
            opponent.distance_feet,
            if flight { " | Broomstick flight" } else { "" }
        ));
        if combat.player_movement_spent_feet > 0 {
            lines.push(format!(
                "Movement spent this turn: {} ft",
                combat.player_movement_spent_feet
            ));
        } else if combat.player_movement_used {
            lines.push("Movement used this turn".to_owned());
        }
    }
}

fn append_combat_separation_status(lines: &mut Vec<String>, combat: &storyforge_core::CombatState) {
    if combat.surrender_demand_status() == Some(storyforge_core::SurrenderDemandStatus::Pending) {
        lines.push("The opponent demands your surrender.".to_owned());
    }
    if let Some(morale) = combat
        .battlefield
        .as_ref()
        .and_then(|field| field.morale.as_ref())
    {
        lines.push(format!("Opponent morale: {}", morale.current));
        if matches!(
            morale.surrender,
            storyforge_core::SurrenderStatus::Pending
                | storyforge_core::SurrenderStatus::TermsRequested
        ) {
            lines.push("The opponent offers to surrender.".to_owned());
            if morale.surrender == storyforge_core::SurrenderStatus::TermsRequested
                && let Some(terms) = combat
                    .setup
                    .battlefield
                    .as_ref()
                    .and_then(|field| field.tactics.as_ref())
                    .and_then(|tactics| tactics.morale.as_ref())
                    .map(|definition| &definition.terms)
            {
                lines.push(format!("Terms: {terms}"));
            }
        }
    }
    append_duel_movement_status(lines, combat);
    if let Some(field) = &combat.battlefield {
        for (name, target) in [
            ("You", storyforge_core::CombatTarget::Player),
            ("Opponent", storyforge_core::CombatTarget::Enemy),
        ] {
            let cover = combat.cover_against(target);
            if cover != storyforge_core::Cover::None {
                let label = match cover {
                    storyforge_core::Cover::None => "no",
                    storyforge_core::Cover::Partial => "half",
                    storyforge_core::Cover::ThreeQuarters => "three-quarters",
                    storyforge_core::Cover::Full => "full",
                };
                lines.push(format!("{name}: {label} cover"));
            }
        }
        if let Some(tactics) = combat
            .setup
            .battlefield
            .as_ref()
            .and_then(|field| field.tactics.as_ref())
        {
            for (label, actor) in [
                ("You", storyforge_core::BattlefieldActor::Player),
                ("Opponent", storyforge_core::BattlefieldActor::Opponent),
            ] {
                if let Some(zone) = combat.zone_for(&actor) {
                    let sunlight = if combat.in_direct_sunlight(&actor) {
                        " (direct sunlight)"
                    } else {
                        ""
                    };
                    lines.push(format!("{label} zone: {}{sunlight}", zone.title));
                }
            }
            if let Some(threat) = &tactics.threat {
                lines.push(format!(
                    "{}: {}/{}",
                    threat.title, field.threat_progress, threat.rounds
                ));
            }
            if let Some(phase) = combat.active_boss_phase() {
                lines.push(format!("Opponent phase: {}", phase.title));
                if let Some(intent) = &phase.intent {
                    lines.push(format!("Opponent intent: {intent}"));
                }
            }
            for hazard in &tactics.hazards {
                if !field.disabled_interactables.contains(&hazard.disabled_by)
                    && combat.round <= u32::from(hazard.duration_rounds)
                {
                    lines.push(format!(
                        "Warning: {} ({} to {} ft)",
                        hazard.warning, hazard.start, hazard.end
                    ));
                }
            }
            append_tactical_objective_status(lines, tactics, field);
        }
    }
}

fn append_tactical_objective_status(
    lines: &mut Vec<String>,
    tactics: &storyforge_core::TacticalDefinition,
    field: &storyforge_core::BattlefieldState,
) {
    for objective in &tactics.objectives {
        let status = if field.completed_objectives.contains(&objective.id) {
            "complete"
        } else if matches!(&objective.kind,
            storyforge_core::CombatObjectiveKind::ProtectInteractable { interactable, .. }
                if field.opponent_disabled_targets.contains(interactable))
        {
            "failed"
        } else {
            "active"
        };
        lines.push(format!("Objective: {} ({status})", objective.title));
        if let storyforge_core::CombatObjectiveKind::CompleteRitual { steps } = &objective.kind {
            let completed = steps
                .iter()
                .filter(|step| field.disabled_interactables.contains(*step))
                .count();
            lines.push(format!("Ritual steps: {completed}/{}", steps.len()));
        }
        if let storyforge_core::CombatObjectiveKind::ProtectInteractable {
            interactable,
            rounds,
        } = &objective.kind
            && let Some(item) = tactics
                .interactables
                .iter()
                .find(|item| item.id == *interactable)
        {
            lines.push(format!(
                "Protect {} at {} ft for {} rounds",
                item.title, item.position, rounds
            ));
        }
    }
}

fn render_pending_hostile_spell_reaction(
    app: &App,
    combat: &storyforge_core::CombatState,
    pending: &storyforge_core::PendingEnemySpell,
    mut lines: Vec<String>,
) -> String {
    let options = app.pending_hostile_spell_options();
    let interruption = app.pending_hostile_spell_interruption_options();
    let spell_title = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id == pending.action.spell)
        })
        .map_or_else(
            || pending.action.spell.to_string(),
            |spell| spell.title.clone(),
        );
    lines.push(String::new());
    lines.push(format!(
        "REACTION: {} casts {spell_title}.",
        combat.setup.enemy_name
    ));
    let mut choices = Vec::new();
    if let Some(options) = options.as_ref() {
        lines.push(format!(
            "Spell Deflection costs {} Sorcery Points.",
            options.cost
        ));
        if options.has_saving_throw {
            lines.push("You automatically succeed on your saving throw.".to_owned());
        } else {
            lines.push("Without redirection, the spell has no effect on you.".to_owned());
        }
        choices.push("Deflect without redirection".to_owned());
        choices.extend(options.redirect_targets.iter().map(|target| match target {
            CombatTarget::Player => "Redirect to you".to_owned(),
            CombatTarget::Enemy => format!("Redirect to {}", combat.setup.enemy_name),
        }));
    }
    if let Some(options) = interruption.as_ref() {
        let title = app
            .campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| spell.id == options.spell)
            })
            .map_or_else(|| options.spell.to_string(), |spell| spell.title.clone());
        for slot_level in &options.slot_levels {
            choices.push(format!("Cast {title} at level {slot_level}"));
        }
    }
    if let Some(counter) = app.pending_prepared_counter() {
        choices.push(format!("Use {} (DC {})", counter.title, counter.difficulty));
    }
    choices.push("Allow the spell to resolve".to_owned());
    let selected = app.engine.state().selected_choice % choices.len();
    for (index, choice) in choices.iter().enumerate() {
        lines.push(format!(
            "{} {choice}",
            if index == selected { ">" } else { " " }
        ));
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Confirm  [Esc] Allow spell".to_owned(),
    ]);
    lines.join("\n")
}

fn render_pending_hazard_resistance(
    app: &App,
    pending: &storyforge_core::PendingHazardResistance,
    mut lines: Vec<String>,
) -> String {
    let condition = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .conditions
                .iter()
                .find(|definition| definition.id == pending.condition)
        })
        .map_or_else(
            || pending.condition.to_string(),
            |definition| definition.title.clone(),
        );
    let resource = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .resources
                .iter()
                .find(|definition| definition.id == pending.resource)
        })
        .map_or_else(
            || pending.resource.to_string(),
            |definition| definition.title.clone(),
        );
    lines.extend([
        String::new(),
        format!("REACTION: {} applied {condition}.", pending.hazard),
        format!("Use {resource} to resist the condition?"),
    ]);
    for (index, choice) in ["Resist the condition", "Let the condition remain"]
        .iter()
        .enumerate()
    {
        lines.push(format!(
            "{} {choice}",
            if index == app.engine.state().selected_choice % 2 {
                ">"
            } else {
                " "
            }
        ));
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Confirm  [Esc] Let condition remain".to_owned(),
    ]);
    lines.join("\n")
}

fn render_pending_condition_resistance(
    app: &App,
    combat: &storyforge_core::CombatState,
    pending: &storyforge_core::PendingConditionResistance,
    mut lines: Vec<String>,
) -> String {
    let spell_title = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id == pending.source_spell)
        })
        .map_or_else(
            || pending.source_spell.to_string(),
            |spell| spell.title.clone(),
        );
    let (resource_title, uses) = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            let title = campaign
                .ruleset
                .catalog
                .resources
                .iter()
                .find(|resource| resource.id == pending.resource)
                .map_or_else(
                    || pending.resource.to_string(),
                    |resource| resource.title.clone(),
                );
            let uses = app
                .engine
                .state()
                .character
                .as_ref()?
                .resources
                .get(&pending.resource)?
                .current;
            Some((title, uses))
        })
        .unwrap_or_else(|| (pending.resource.to_string(), 0));
    lines.extend([
        String::new(),
        format!(
            "REACTION: {}'s {spell_title} applied a condition.",
            combat.setup.enemy_name
        ),
        format!("{resource_title}: {uses} use(s) available."),
        "Choose one condition to resist:".to_owned(),
    ]);
    let choices = pending
        .conditions
        .iter()
        .map(|condition| {
            app.campaign
                .as_ref()
                .and_then(|campaign| {
                    campaign
                        .ruleset
                        .catalog
                        .conditions
                        .iter()
                        .find(|definition| definition.id == *condition)
                })
                .map_or_else(
                    || condition.to_string(),
                    |definition| definition.title.clone(),
                )
        })
        .chain(std::iter::once("Let the condition remain".to_owned()))
        .collect::<Vec<_>>();
    let selected = app.engine.state().selected_choice % choices.len();
    for (index, choice) in choices.iter().enumerate() {
        lines.push(format!(
            "{} {choice}",
            if index == selected { ">" } else { " " }
        ));
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Confirm  [Esc] Let condition remain".to_owned(),
    ]);
    lines.join("\n")
}

fn render_pending_combat_reaction(
    app: &App,
    combat: &storyforge_core::CombatState,
    pending: &storyforge_core::PendingEnemyAttack,
    mut lines: Vec<String>,
) -> String {
    lines.push(String::new());
    lines.push(format!(
        "REACTION: {} hit ({} vs AC {}).",
        combat.setup.enemy_name, pending.roll.total, pending.target_ac
    ));
    lines.push("Available reactions:".to_owned());
    lines.extend(
        app.spellbook_entries()
            .into_iter()
            .map(|spell| format!("  {}", spell.title)),
    );
    lines.extend([
        String::new(),
        "[p] Choose a reaction spell  [Esc] Take the hit".to_owned(),
    ]);
    lines.join("\n")
}

fn is_persistent_form(definition: Option<&storyforge_core::ConditionDefinition>) -> bool {
    definition.is_some_and(|definition| {
        definition
            .tags
            .contains(&storyforge_core::ConditionTag::PersistentForm)
    })
}

fn append_combat_condition_status(
    lines: &mut Vec<String>,
    app: &App,
    combat: &storyforge_core::CombatState,
) {
    if !combat.conditions.is_empty() {
        lines.push("Conditions:".to_owned());
        for condition in &combat.conditions {
            let target = match condition.target {
                CombatTarget::Player => "You",
                CombatTarget::Enemy => &combat.setup.enemy_name,
            };
            let definition = app.campaign.as_ref().and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .conditions
                    .iter()
                    .find(|definition| definition.id == condition.condition)
            });
            let duration = if is_persistent_form(definition) {
                "until restored".to_owned()
            } else if app.engine.condition_is_prone(&condition.condition) {
                "until standing".to_owned()
            } else {
                format!("{} rounds", condition.rounds_remaining)
            };
            let condition_title = definition.map_or(condition.condition.as_str(), |definition| {
                definition.title.as_str()
            });
            lines.push(format!("  {target}: {condition_title} ({duration})"));
        }
        lines.push(String::new());
    }
    for title in app.engine.state().scene_conditions.values() {
        lines.push(format!("You: {title} (until the scene changes)"));
    }
}

fn append_combat_exhaustion_status(
    lines: &mut Vec<String>,
    combat: &storyforge_core::CombatState,
    player_exhaustion_levels: u8,
) {
    if player_exhaustion_levels > 0 {
        lines.push(format!(
            "You: exhaustion {player_exhaustion_levels} level(s)"
        ));
    }
    if combat.enemy_exhaustion_levels > 0 {
        lines.push(format!(
            "{} exhaustion: {} level(s)",
            combat.setup.enemy_name, combat.enemy_exhaustion_levels
        ));
        lines.push(String::new());
    }
}

fn effective_player_exhaustion(app: &App) -> u8 {
    let state = app.engine.state();
    state.character.as_ref().map_or(0, |character| {
        app.campaign
            .as_ref()
            .map_or(character.exhaustion_levels, |campaign| {
                storyforge_core::effective_exhaustion_levels(
                    character,
                    &campaign.ruleset.catalog,
                    state.world.as_ref(),
                )
            })
    })
}

/// Renders the selectable rows for the active creation stage.
fn render_creation_actions(app: &App) -> String {
    if app.creation_step_is(CreationStepKind::Identity)
        || app.creation_step_is(CreationStepKind::Review)
    {
        return String::new();
    }
    let mut rows = Vec::new();
    let style_count = app
        .campaign
        .as_ref()
        .map_or(0, |campaign| campaign.creation.casting_styles.len());
    let options = app.creation_options();
    let background_count = if app.creation.stage == CreationStage::Background {
        options.len()
    } else {
        app.campaign
            .as_ref()
            .map_or(0, |campaign| campaign.creation.backgrounds.len())
    };
    for (index, option) in options.iter().enumerate() {
        if app.creation.stage == CreationStage::CastingStyle && index == 0 {
            rows.push("Casting style".to_owned());
        }
        if app.creation.stage == CreationStage::CastingStyle && index == style_count {
            rows.push("Study interest".to_owned());
        }
        let marker = if index == app.creation_selected {
            ">"
        } else {
            " "
        };
        let status = creation_option_status(app, index, &option.id, style_count, background_count);
        rows.push(format!("{marker} {}. {}{status}", index + 1, option.title));
    }
    rows.join("\n")
}

/// Returns the player-facing state tag for one creation option.
fn creation_option_status(
    app: &App,
    index: usize,
    id: &storyforge_core::ContentId,
    style_count: usize,
    background_count: usize,
) -> String {
    match app.creation.stage {
        CreationStage::Configured
            if app.creation_step_is(CreationStepKind::AbilityAdjustments)
                && app
                    .active_ability_adjustment_source()
                    .as_ref()
                    .is_some_and(|source| {
                        app.creation
                            .draft
                            .ability_adjustments
                            .get(source)
                            .is_some_and(|selected| selected.contains(id))
                    }) =>
        {
            " [assigned]".to_owned()
        }
        CreationStage::Configured
            if app
                .configured_creation_step()
                .and_then(|step| match &step.kind {
                    CreationStepKind::Category(category) => Some(category),
                    _ => None,
                })
                .and_then(|category| app.creation.draft.selections.get(category))
                .is_some_and(|selected| selected.contains(id)) =>
        {
            " [selected]".to_owned()
        }
        CreationStage::Background
            if index < background_count && app.creation.draft.background.as_ref() == Some(id) =>
        {
            " [selected]".to_owned()
        }
        CreationStage::Traits if app.creation.draft.traits.contains(id) => format!(
            " [selected {}/2]",
            app.creation
                .draft
                .traits
                .iter()
                .position(|trait_id| trait_id == id)
                .map_or(1, |position| position + 1)
        ),
        CreationStage::CastingStyle
            if index < style_count
                && app.creation.draft.casting_style == casting_style_for_index(index) =>
        {
            " [selected]".to_owned()
        }
        CreationStage::StudyInterest if app.creation.draft.study_interest.as_ref() == Some(id) => {
            " [selected]".to_owned()
        }
        CreationStage::MarketArrival if app.creation.draft.affiliation.as_ref() == Some(id) => {
            " [selected]".to_owned()
        }
        CreationStage::EquipmentShop
            if app.creation.draft.equipment_package.as_ref() == Some(id) =>
        {
            " [selected]".to_owned()
        }
        CreationStage::CompanionShop if app.creation.draft.companion.as_ref() == Some(id) => {
            " [adopted]".to_owned()
        }
        CreationStage::CompanionShop if app.creation.inspected_companions.contains(id) => {
            " [met]".to_owned()
        }
        CreationStage::WandShop if app.creation.draft.wand.as_ref() == Some(id) => {
            " [selected]".to_owned()
        }
        CreationStage::WandShop if app.creation.wand_candidates.contains(id) => {
            " [trial]".to_owned()
        }
        _ => String::new(),
    }
}

/// Renders the method picker, digital roll pool, or point-buy editor.
fn render_ability_actions(app: &App) -> Text<'static> {
    let Some(method) = app.creation.draft.ability_generation else {
        let digital_marker = if app.creation_selected == 0 { ">" } else { " " };
        let point_buy_marker = if app.creation_selected == 1 { ">" } else { " " };
        return Text::from(
            [
                format!("{digital_marker} 1. Digital Roll - let the dice decide"),
                format!("{point_buy_marker} 2. Point Buy - spend 27 points deliberately"),
                String::new(),
                "Enter to choose a method.".to_owned(),
            ]
            .join("\n"),
        );
    };

    let abilities = AbilityScores::abilities();
    let mut rows = Vec::new();
    if app.creation.draft.ability_scores.is_some() {
        rows.push("Scores confirmed".to_owned());
        rows.push(format!(
            "{} Accept these scores",
            if app.creation_selected == 0 { ">" } else { " " }
        ));
        if app.next_ability_method().is_some() {
            rows.push(format!(
                "{} Switch to the other method",
                if app.creation_selected == 1 { ">" } else { " " }
            ));
        }
        rows.push(String::new());
        rows.push("Enter accepts, or switches once more along the route.".to_owned());
        return Text::from(rows.join("\n"));
    }
    match method {
        storyforge_core::AbilityGenerationMethod::DigitalRoll => {
            return render_digital_ability_actions(app, abilities);
        }
        storyforge_core::AbilityGenerationMethod::PointBuy => {
            rows.push("Point Buy: 27 points".to_owned());
            for (index, ability) in abilities.iter().enumerate() {
                let marker = if index == app.creation_selected {
                    ">"
                } else {
                    " "
                };
                let score = app.creation.point_buy_scores.get(*ability);
                rows.push(format!(
                    "{marker} {} {:>2}  ({}/27 spent)",
                    ability_title(*ability),
                    score,
                    app.creation.point_buy_scores.point_buy_cost_total()
                ));
            }
        }
    }
    let marker = if app.creation_selected == abilities.len() {
        ">"
    } else {
        " "
    };
    rows.push(format!("{marker} Confirm ability scores"));
    if app.next_ability_method().is_some() {
        let marker = if app.creation_selected == abilities.len() + 1 {
            ">"
        } else {
            " "
        };
        rows.push(format!("{marker} Switch to the other method"));
    }
    rows.push(String::new());
    rows.push(match method {
        storyforge_core::AbilityGenerationMethod::DigitalRoll => {
            "Left/Right picks a pool value; Enter assigns it.".to_owned()
                + " R rerolls a selected score below 8."
        }
        storyforge_core::AbilityGenerationMethod::PointBuy => {
            "Left/Right spends or returns one point.".to_owned()
        }
    });
    Text::from(rows.join("\n"))
}

/// Renders the digital pool with used values dimmed instead of removed.
fn render_digital_ability_actions(app: &App, abilities: [Ability; 6]) -> Text<'static> {
    let theme = app.theme;
    let mut lines = vec![Line::from("Digital Roll")];
    let mut pool = vec![Span::raw("Pool: ")];
    for (index, score) in app.creation.ability_rolls.iter().enumerate() {
        let used = app
            .creation
            .assigned_rolls
            .iter()
            .flatten()
            .any(|assigned| *assigned == index);
        let low_marker = if *score < 8 { " R" } else { "" };
        let label = if index == app.ability_pool_selected {
            format!("[{score}{low_marker}]")
        } else {
            format!(" {score}{low_marker} ")
        };
        pool.push(Span::styled(
            label,
            Style::default().fg(if used { theme.muted } else { theme.text }),
        ));
        pool.push(Span::raw(" "));
    }
    lines.push(Line::from(pool));

    for (index, ability) in abilities.iter().enumerate() {
        let marker = if index == app.creation_selected {
            ">"
        } else {
            " "
        };
        let assignment = app.creation.assigned_rolls[index]
            .and_then(|roll| app.creation.ability_rolls.get(roll).copied())
            .map_or_else(|| "--".to_owned(), |score| score.to_string());
        lines.push(Line::from(format!(
            "{marker} {} {assignment}",
            ability_title(*ability)
        )));
    }

    let marker = if app.creation_selected == abilities.len() {
        ">"
    } else {
        " "
    };
    lines.push(Line::from(format!("{marker} Confirm ability scores")));
    if app.next_ability_method().is_some() {
        let marker = if app.creation_selected == abilities.len() + 1 {
            ">"
        } else {
            " "
        };
        lines.push(Line::from(format!("{marker} Switch to the other method")));
    }
    lines.push(Line::from(String::new()));
    lines.push(Line::from(
        "Left/Right picks a pool value; Enter assigns it. R rerolls a selected score below 8.",
    ));
    Text::from(lines)
}

/// Maps the content-defined casting-style row order to the core enum.
fn casting_style_for_index(index: usize) -> Option<storyforge_core::CastingStyle> {
    [
        storyforge_core::CastingStyle::Willpower,
        storyforge_core::CastingStyle::Technique,
        storyforge_core::CastingStyle::Intellect,
    ]
    .get(index)
    .copied()
}

fn casting_style_title(style: storyforge_core::CastingStyle) -> &'static str {
    match style {
        storyforge_core::CastingStyle::Willpower => "Willpower",
        storyforge_core::CastingStyle::Technique => "Technique",
        storyforge_core::CastingStyle::Intellect => "Intellect",
        storyforge_core::CastingStyle::Configured(_) => "Ruleset configured",
    }
}

fn ability_title(ability: Ability) -> &'static str {
    match ability {
        Ability::Strength => "STR",
        Ability::Dexterity => "DEX",
        Ability::Constitution => "CON",
        Ability::Intelligence => "INT",
        Ability::Wisdom => "WIS",
        Ability::Charisma => "CHA",
    }
}

/// Renders the configured ruleset sheet as a compact dashboard followed by its
/// full sections. The dashboard keeps the values needed during play visible.
fn render_character_dashboard(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    character: &CharacterAggregate,
    catalog: &storyforge_core::RulesetCatalog,
) {
    let focused = app.focus == Focus::Character;
    let theme = if focused { app.theme } else { app.theme.dim() };
    let state = app.engine.state();
    let Ok(derived) = derive_character_in_world(
        character,
        catalog,
        &state.inventory,
        &state.equipment,
        state.world.as_ref(),
    ) else {
        render_pane(
            frame,
            area,
            "At a glance",
            "Unable to derive this character from the active ruleset.",
            theme,
            focused,
            app.scroll.character,
        );
        return;
    };
    let slots = derived
        .spell_slots
        .iter()
        .filter(|(_, slot)| slot.maximum > 0)
        .map(|(level, slot)| format!("{level}:{}/{}", slot.current, slot.maximum))
        .collect::<Vec<_>>()
        .join(" ");
    let hp = derived_value(&derived, "core.derived.max_hit_points");
    let ac = derived_value(&derived, "core.derived.armor_class");
    let mut status_items = Vec::new();
    if derived.exhaustion_levels > 0 {
        status_items.push(format!("Exhaustion {}", derived.exhaustion_levels));
    }
    if let Some(alignment) = &derived.lunar_alignment {
        status_items.push(format!("Alignment: {alignment}"));
    }
    if !character.features.is_empty() {
        status_items.push(format!("{} features", character.features.len()));
    }
    let statuses = if status_items.is_empty() {
        "None".to_owned()
    } else {
        status_items.join(", ")
    };
    let money = wallet_amount(state.money);
    let dashboard_block = Block::bordered()
        .title("At a glance")
        .border_style(Style::default().fg(theme.accent));
    let dashboard_area = dashboard_block.inner(area);
    frame.render_widget(dashboard_block, area);
    let [gauge_area, details_area] =
        Layout::vertical([Constraint::Length(2), Constraint::Min(4)]).areas(dashboard_area);
    let health = current_hit_points(
        &derived.resources,
        hp,
        app.engine
            .state()
            .player_character
            .as_ref()
            .map(|player| player.hp),
        catalog.exhaustion.as_ref(),
        derived.exhaustion_levels,
    );
    render_health_gauge(frame, gauge_area, theme, health);
    let dashboard = Table::new(
        [
            Row::new([
                Cell::from("Slots"),
                Cell::from(if slots.is_empty() {
                    "-".to_owned()
                } else {
                    slots
                }),
            ]),
            Row::new([Cell::from("Money"), Cell::from(money)]),
            Row::new([
                Cell::from("Level / AC"),
                Cell::from(format!("{} / {ac}", character.total_level())),
            ]),
            Row::new([Cell::from("Statuses"), Cell::from(statuses)]),
        ],
        [Constraint::Length(12), Constraint::Fill(1)],
    )
    .column_spacing(1)
    .style(Style::default().fg(theme.text).bg(theme.background));
    frame.render_widget(dashboard, details_area);
}

/// Renders the complete ruleset sheet opened with `c`.
fn render_character_sheet(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    character: &CharacterAggregate,
    sheet: &CharacterSheetDefinition,
    catalog: &storyforge_core::RulesetCatalog,
    state: &GameState,
) {
    let focused = app.focus == Focus::Character;
    let theme = if focused { app.theme } else { app.theme.dim() };
    if derive_character_in_world(
        character,
        catalog,
        &state.inventory,
        &state.equipment,
        state.world.as_ref(),
    )
    .is_err()
    {
        render_pane(
            frame,
            area,
            &sheet.title,
            "Unable to derive this character from the active ruleset.",
            theme,
            focused,
            app.scroll.character,
        );
        return;
    }

    render_scrollable_character_sheet(
        frame,
        area,
        app.scroll.character,
        &sheet.title,
        character,
        sheet,
        catalog,
        state,
        theme,
        focused,
    );
}

/// Renders current hit points as a native Ratatui gauge.
fn render_health_gauge(
    frame: &mut Frame,
    area: Rect,
    theme: Theme,
    (current, maximum): (i32, i32),
) {
    let ratio = f64::from(current) / f64::from(maximum);
    let percent = u16::try_from(current.saturating_mul(100) / maximum).unwrap_or(100);
    let filled = if ratio <= 0.25 {
        theme.danger
    } else if ratio <= 0.5 {
        theme.accent
    } else {
        theme.success
    };
    let gauge = LineGauge::default()
        .filled_style(Style::default().fg(filled).bg(theme.background))
        .unfilled_style(Style::default().fg(theme.muted).bg(theme.background))
        .filled_symbol(symbols::line::THICK.horizontal)
        .unfilled_symbol(symbols::line::THICK.horizontal)
        .label(format!("HP {current}/{maximum}"))
        .ratio(f64::from(percent.min(100)) / 100.0);
    frame.render_widget(gauge, area);
}

/// Displays current gameplay HP with the ruleset's derived maximum.
fn current_hit_points(
    resources: &std::collections::BTreeMap<
        storyforge_core::ContentId,
        storyforge_core::CharacterResource,
    >,
    derived_maximum: i32,
    player_hp: Option<i32>,
    exhaustion_rules: Option<&storyforge_core::ExhaustionRules>,
    exhaustion_level: u8,
) -> (i32, i32) {
    let hit_points = resources
        .iter()
        .find(|(id, _)| id.as_str().ends_with("hit_points") || id.as_str().ends_with("hp"))
        .map(|(_, resource)| resource);
    let normal_maximum =
        hit_points.map_or(derived_maximum.max(1), |resource| resource.maximum.max(1));
    let maximum = exhaustion_rules.map_or(normal_maximum, |rules| {
        rules.maximum_hit_points_at_level(exhaustion_level, normal_maximum)
    });
    let current = player_hp
        .unwrap_or_else(|| hit_points.map_or(maximum, |resource| resource.current))
        .clamp(0, maximum);
    (current, maximum)
}

fn wallet_amount(money: storyforge_core::Money) -> String {
    let amount = money.minor_units();
    format!("{amount} base unit{}", if amount == 1 { "" } else { "s" })
}

/// Character summary pane. The full Magic tab will show all nine slot levels,
/// temporary slots, and long-rest recovery; this preview just lists the basics.
fn render_character_panel(frame: &mut Frame, area: Rect, app: &App) {
    let theme = app.theme;
    let focused = app.focus == Focus::Character;
    if app.screen == Screen::Creation {
        render_pane(
            frame,
            area,
            "Character",
            "\nCharacter creation in progress.\nFinish the review to open the character sheet.",
            theme,
            focused,
            app.scroll.character,
        );
        return;
    }
    if let Some(character) = app.engine.state().character.as_ref()
        && let Some(campaign) = app.campaign.as_ref()
    {
        render_character_dashboard(frame, area, app, character, &campaign.ruleset.catalog);
        return;
    }
    let lines = if let Some(character) = &app.character {
        vec![
            String::new(),
            format!("{}  Level {}", character.name, character.level),
            format!("HP {}/{}", character.hp, character.hp),
            format!("Casting: {}", casting_style_title(character.casting_style)),
            String::new(),
            format!(
                "Slots {}",
                character
                    .spellcasting
                    .slots
                    .iter()
                    .enumerate()
                    .filter(|(_, slot)| slot.maximum > 0)
                    .map(|(level, slot)| format!(
                        "{}:{}/{}",
                        level + 1,
                        slot.remaining,
                        slot.maximum
                    ))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
        ]
    } else {
        vec![
            String::new(),
            "No character saved yet.".into(),
            "Complete creation to unlock this panel.".into(),
        ]
    };
    render_pane(
        frame,
        area,
        "Character",
        lines.join("\n"),
        theme,
        focused,
        app.scroll.character,
    );
}

const SHEET_CANVAS_HEIGHT: u16 = 256;

#[expect(
    clippy::too_many_arguments,
    reason = "The outer sheet renderer receives the frame and the active ruleset view together."
)]
fn render_scrollable_character_sheet(
    frame: &mut Frame,
    area: Rect,
    scroll_offset: u16,
    title: &str,
    character: &CharacterAggregate,
    sheet: &CharacterSheetDefinition,
    catalog: &storyforge_core::RulesetCatalog,
    state: &GameState,
    theme: Theme,
    focused: bool,
) {
    let border_color = if focused { theme.focus } else { theme.accent };
    let block = Block::default()
        .title(title)
        .title_style(Style::default().fg(border_color))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let canvas_area = Rect::new(0, 0, inner.width, SHEET_CANVAS_HEIGHT);
    let mut canvas = Buffer::empty(canvas_area);
    Block::default()
        .style(Style::default().fg(theme.text).bg(theme.background))
        .render(canvas_area, &mut canvas);
    let content_height = render_sheet_canvas(
        &mut canvas,
        inner.width,
        character,
        sheet,
        catalog,
        state,
        theme,
    );
    let max_scroll = content_height.saturating_sub(inner.height);
    let scroll = scroll_offset.min(max_scroll);
    let target = frame.buffer_mut();
    for y in 0..inner.height {
        let source_y = scroll.saturating_add(y);
        if source_y >= SHEET_CANVAS_HEIGHT {
            break;
        }
        for x in 0..inner.width {
            let Some(source) = canvas.cell(Position::new(x, source_y)).cloned() else {
                continue;
            };
            if let Some(destination) = target.cell_mut(Position::new(inner.x + x, inner.y + y)) {
                *destination = source;
            }
        }
    }
    let mut scrollbar_state = ScrollbarState::new(usize::from(content_height.max(inner.height)))
        .position(usize::from(scroll));
    frame.render_stateful_widget(
        Scrollbar::default().orientation(ScrollbarOrientation::VerticalRight),
        area,
        &mut scrollbar_state,
    );
}

fn active_condition_labels(
    state: &GameState,
    catalog: &storyforge_core::RulesetCatalog,
) -> Vec<String> {
    let combat_conditions = state
        .combat
        .as_ref()
        .map_or(&[][..], |combat| combat.conditions.as_slice());
    let world_conditions = state
        .world
        .as_ref()
        .map_or(&[][..], |world| world.timed_conditions.as_slice());
    combat_conditions
        .iter()
        .chain(world_conditions)
        .filter(|condition| {
            condition.target == CombatTarget::Player && condition.rounds_remaining > 0
        })
        .map(|condition| {
            let definition = catalog
                .conditions
                .iter()
                .find(|definition| definition.id == condition.condition);
            let title = definition.map_or_else(
                || condition.condition.to_string(),
                |definition| definition.title.clone(),
            );
            if let Some((bright, dim)) = definition.and_then(|definition| {
                definition.tags.iter().find_map(|tag| match tag {
                    storyforge_core::ConditionTag::EmitsLightRadius {
                        bright_radius_feet,
                        dim_extension_feet,
                    } => Some((*bright_radius_feet, *dim_extension_feet)),
                    _ => None,
                })
            }) {
                return format!("{title} ({bright} ft bright radius, {dim} ft dim beyond)");
            }
            if let Some((bright, dim)) = definition.and_then(|definition| {
                definition.tags.iter().find_map(|tag| match tag {
                    storyforge_core::ConditionTag::EmitsLight {
                        bright_cone_feet,
                        dim_extension_feet,
                    } => Some((*bright_cone_feet, *dim_extension_feet)),
                    _ => None,
                })
            }) {
                return format!("{title} ({bright} ft bright cone, {dim} ft dim beyond)");
            }
            if is_persistent_form(definition) {
                format!("{title} (until restored)")
            } else if definition.is_some_and(|definition| {
                definition
                    .tags
                    .contains(&storyforge_core::ConditionTag::UntilDispelled)
            }) {
                format!("{title} (until dispelled)")
            } else {
                format!("{title} ({} rounds)", condition.rounds_remaining)
            }
        })
        .collect()
}

fn render_sheet_canvas(
    canvas: &mut Buffer,
    width: u16,
    character: &CharacterAggregate,
    sheet: &CharacterSheetDefinition,
    catalog: &storyforge_core::RulesetCatalog,
    state: &GameState,
    theme: Theme,
) -> u16 {
    let Ok(derived) = derive_character_in_world(
        character,
        catalog,
        &state.inventory,
        &state.equipment,
        state.world.as_ref(),
    ) else {
        Paragraph::new("Unable to derive this character from the active ruleset.")
            .render(Rect::new(0, 0, width, 3), canvas);
        return 3;
    };
    let active_conditions = active_condition_labels(state, catalog);
    let context = SheetRenderContext {
        width,
        character,
        sheet,
        catalog,
        state,
        player_hp: state.player_character.as_ref().map(|player| player.hp),
        scene_conditions: &state.scene_conditions,
        active_conditions,
        derived: &derived,
        theme,
    };
    let mut y = 0;
    y = render_identity_subpanel(canvas, y, &context);
    y = render_equipment_subpanel(canvas, y, &context);
    y = render_abilities_subpanel(canvas, y, &context);
    if sheet.sections.iter().any(|section| {
        section
            .fields
            .iter()
            .any(|field| field.kind == SheetFieldKind::Languages)
    }) {
        y = render_field_subpanel(canvas, y, "Languages", SheetPanel::Languages, &context);
    }
    y = render_spell_slots_subpanel(canvas, y, &context);
    y = render_field_subpanel(canvas, y, "Traits & Features", SheetPanel::Traits, &context);
    y = render_field_subpanel(canvas, y, "Background", SheetPanel::Background, &context);
    render_field_subpanel(canvas, y, "School Life", SheetPanel::SchoolLife, &context)
}

struct SheetRenderContext<'a> {
    width: u16,
    character: &'a CharacterAggregate,
    sheet: &'a CharacterSheetDefinition,
    catalog: &'a storyforge_core::RulesetCatalog,
    state: &'a GameState,
    player_hp: Option<i32>,
    scene_conditions: &'a std::collections::BTreeMap<storyforge_core::ContentId, String>,
    active_conditions: Vec<String>,
    derived: &'a DerivedCharacter,
    theme: Theme,
}

fn sheet_block(title: &str, theme: Theme) -> Block<'static> {
    Block::bordered()
        .title(title.to_owned())
        .title_style(
            Style::default()
                .fg(theme.primary)
                .add_modifier(Modifier::BOLD),
        )
        .border_style(Style::default().fg(theme.accent))
        .style(Style::default().bg(theme.background))
}

fn render_identity_subpanel(canvas: &mut Buffer, y: u16, context: &SheetRenderContext<'_>) -> u16 {
    let right = context
        .sheet
        .sections
        .first()
        .map_or_else(Vec::new, |section| {
            section
                .fields
                .iter()
                .flat_map(|field| {
                    dynamic_field_lines(
                        field,
                        context.character,
                        context.derived,
                        context.catalog,
                        context.state,
                    )
                })
                .collect::<Vec<_>>()
        });
    let (current_hp, maximum_hp) = current_hit_points(
        &context.derived.resources,
        derived_value(context.derived, "core.derived.max_hit_points"),
        context.player_hp,
        context.catalog.exhaustion.as_ref(),
        context.derived.exhaustion_levels,
    );
    let mut left =
        armor_class_badge(derived_value(context.derived, "core.derived.armor_class")).to_vec();
    left.extend([
        format!("★ LEVEL {}", context.character.total_level()),
        format!("HP {current_hp}/{maximum_hp}"),
    ]);
    left.extend(context.scene_conditions.values().cloned());
    left.extend(context.active_conditions.iter().cloned());
    let row_count = left.len().max(right.len());
    let rows = (0..row_count)
        .map(|index| {
            Row::new([
                Cell::from(left.get(index).map_or("", String::as_str))
                    .style(Style::default().fg(context.theme.primary).bold()),
                Cell::from(right.get(index).map_or("", String::as_str)),
            ])
        })
        .collect::<Vec<_>>();
    let height = u16::try_from(row_count)
        .unwrap_or(u16::MAX)
        .saturating_add(2);
    let table = Table::new(rows, [Constraint::Percentage(38), Constraint::Fill(1)])
        .block(sheet_block("Identity", context.theme))
        .style(
            Style::default()
                .fg(context.theme.text)
                .bg(context.theme.background),
        );
    table.render(Rect::new(0, y, context.width, height), canvas);
    y.saturating_add(height)
}

/// Keeps Armor Class visually prominent with a shield badge in text-only terminals.
fn armor_class_badge(armor_class: i32) -> [String; 4] {
    let value = armor_class.to_string();
    let interior_width = "⛨ AC"
        .chars()
        .count()
        .max(value.chars().count())
        .saturating_add(2);
    let border = "─".repeat(interior_width);

    [
        format!("╭{border}╮"),
        format!("│{:^interior_width$}│", "⛨ AC"),
        format!("│{value:^interior_width$}│"),
        format!("╰{border}╯"),
    ]
}

fn render_equipment_subpanel(canvas: &mut Buffer, y: u16, context: &SheetRenderContext<'_>) -> u16 {
    render_field_subpanel(canvas, y, "Equipment", SheetPanel::Equipment, context)
}

#[expect(
    clippy::too_many_lines,
    reason = "The abilities panel keeps its three related Ratatui tables together."
)]
fn render_abilities_subpanel(canvas: &mut Buffer, y: u16, context: &SheetRenderContext<'_>) -> u16 {
    let tool_entries = context
        .character
        .proficiencies
        .get(&ProficiencyDomain::Tool)
        .into_iter()
        .flatten()
        .map(|tool| {
            (
                proficiency_title(ProficiencyDomain::Tool, tool, context.catalog),
                true,
            )
        })
        .collect::<Vec<_>>();
    let tool_panel_height = if tool_entries.is_empty() {
        0
    } else {
        u16::try_from(tool_entries.len())
            .unwrap_or(u16::MAX)
            .saturating_add(2)
    };
    let outer_height = 22_u16.saturating_add(tool_panel_height);
    let outer = Rect::new(0, y, context.width, outer_height);
    let block = sheet_block("Abilities & Proficiencies", context.theme);
    let inner = block.inner(outer);
    block.render(outer, canvas);

    let abbreviations = context
        .catalog
        .abilities
        .iter()
        .map(|ability| Cell::from(ability.abbreviation.clone()))
        .collect::<Vec<_>>();
    let scores = context
        .catalog
        .abilities
        .iter()
        .map(|ability| {
            Cell::from(
                context
                    .character
                    .abilities
                    .get(&ability.id)
                    .copied()
                    .unwrap_or_default()
                    .to_string(),
            )
        })
        .collect::<Vec<_>>();
    let modifiers = context
        .catalog
        .abilities
        .iter()
        .map(|ability| {
            Cell::from(
                context
                    .derived
                    .ability_modifiers
                    .get(&ability.id)
                    .copied()
                    .unwrap_or_default()
                    .to_string(),
            )
        })
        .collect::<Vec<_>>();
    let mut score_row = vec![
        Cell::from("Score").style(
            Style::default()
                .fg(context.theme.primary)
                .add_modifier(Modifier::BOLD),
        ),
    ];
    score_row.extend(scores);
    let mut modifier_row = vec![
        Cell::from("Modifier").style(
            Style::default()
                .fg(context.theme.primary)
                .add_modifier(Modifier::BOLD),
        ),
    ];
    modifier_row.extend(modifiers);
    let mut ability_row = vec![
        Cell::from("Ability").style(
            Style::default()
                .fg(context.theme.primary)
                .add_modifier(Modifier::BOLD),
        ),
    ];
    ability_row.extend(abbreviations);
    let mut score_widths = vec![Constraint::Length(10)];
    score_widths.extend(std::iter::repeat_n(
        Constraint::Ratio(
            1,
            u32::try_from(context.catalog.abilities.len().max(1)).unwrap_or(u32::MAX),
        ),
        context.catalog.abilities.len(),
    ));
    Table::new(
        [
            Row::new(ability_row),
            Row::new(score_row),
            Row::new(modifier_row),
        ],
        score_widths,
    )
    .block(sheet_block("Ability Scores", context.theme))
    .style(
        Style::default()
            .fg(context.theme.text)
            .bg(context.theme.background)
            .add_modifier(Modifier::DIM),
    )
    .render(Rect::new(inner.x, inner.y, inner.width, 5), canvas);

    let saving_entries = context
        .catalog
        .abilities
        .iter()
        .map(|ability| {
            let checked = context
                .character
                .proficiencies
                .get(&ProficiencyDomain::SavingThrow)
                .is_some_and(|values| values.contains(&ability.id));
            (
                format!(
                    "{:+} {}",
                    context
                        .derived
                        .saving_throw_modifiers
                        .get(&ability.id)
                        .copied()
                        .unwrap_or_default(),
                    ability.abbreviation
                ),
                checked,
            )
        })
        .collect::<Vec<_>>();
    render_checkbox_grid(
        canvas,
        Rect::new(inner.x, inner.y + 5, inner.width, 4),
        "Saving Throws",
        &saving_entries,
        3,
        context.theme,
    );

    let skill_entries = context
        .catalog
        .skills
        .iter()
        .map(|skill| {
            let checked = context
                .character
                .proficiencies
                .get(&ProficiencyDomain::Skill)
                .is_some_and(|values| values.contains(&skill.id));
            (
                format!(
                    "{:+} {}",
                    context
                        .derived
                        .skill_modifiers
                        .get(&skill.id)
                        .copied()
                        .unwrap_or_default(),
                    skill.title
                ),
                checked,
            )
        })
        .collect::<Vec<_>>();
    render_checkbox_grid(
        canvas,
        Rect::new(inner.x, inner.y + 9, inner.width, 11),
        "Wizarding Skills",
        &skill_entries,
        2,
        context.theme,
    );

    if !tool_entries.is_empty() {
        render_checkbox_grid(
            canvas,
            Rect::new(inner.x, inner.y + 20, inner.width, tool_panel_height),
            "Tool Proficiencies",
            &tool_entries,
            1,
            context.theme,
        );
    }

    y.saturating_add(outer_height)
}

fn render_checkbox_grid(
    canvas: &mut Buffer,
    area: Rect,
    title: &str,
    entries: &[(String, bool)],
    column_count: usize,
    theme: Theme,
) {
    let block = sheet_block(title, theme);
    let inner = block.inner(area);
    block.render(area, canvas);
    if inner.width == 0 || inner.height == 0 || entries.is_empty() {
        return;
    }
    let columns = column_count.max(1);
    let rows = entries.len().div_ceil(columns).max(1);
    let column_width = inner.width / u16::try_from(columns).unwrap_or(u16::MAX);
    for (index, (label, checked)) in entries.iter().enumerate() {
        let column = index / rows;
        let row = index % rows;
        if column >= columns || row >= usize::from(inner.height) {
            continue;
        }
        let x = inner.x + column_width.saturating_mul(u16::try_from(column).unwrap_or(u16::MAX));
        let width = if column + 1 == columns {
            inner.right().saturating_sub(x)
        } else {
            column_width
        };
        Checkbox::new(label.as_str(), *checked)
            .checked_symbol("[x] ")
            .unchecked_symbol("[ ] ")
            .label_style(Style::default().fg(theme.text).add_modifier(Modifier::DIM))
            .checkbox_style(Style::default().fg(if *checked { theme.success } else { theme.muted }))
            .render(
                Rect::new(
                    x,
                    inner.y + u16::try_from(row).unwrap_or(u16::MAX),
                    width,
                    1,
                ),
                canvas,
            );
    }
}

fn render_spell_slots_subpanel(
    canvas: &mut Buffer,
    y: u16,
    context: &SheetRenderContext<'_>,
) -> u16 {
    let mut entries = Vec::new();
    for (level, resource) in &context.derived.spell_slots {
        let maximum = usize::try_from(resource.maximum.max(0)).unwrap_or(0);
        let available = usize::try_from(resource.current.max(0))
            .unwrap_or(0)
            .min(maximum);
        for slot in 0..maximum {
            entries.push((format!("Level {level} slot {}", slot + 1), slot < available));
        }
    }
    let rows = entries.len().div_ceil(2).max(1);
    let height = u16::try_from(rows).unwrap_or(u16::MAX).saturating_add(2);
    render_checkbox_grid(
        canvas,
        Rect::new(0, y, context.width, height),
        "Spell Slots",
        &entries,
        2,
        context.theme,
    );
    y.saturating_add(height)
}

fn render_field_subpanel(
    canvas: &mut Buffer,
    y: u16,
    title: &str,
    panel: SheetPanel,
    context: &SheetRenderContext<'_>,
) -> u16 {
    let fields = context
        .sheet
        .sections
        .iter()
        .skip(1)
        .flat_map(|section| section.fields.iter())
        .filter(|field| field_belongs_to_panel(field, panel))
        .collect::<Vec<_>>();
    let mut lines = Vec::new();
    for field in fields {
        lines.extend(dynamic_field_lines(
            field,
            context.character,
            context.derived,
            context.catalog,
            context.state,
        ));
    }
    if lines.is_empty() {
        lines.push("None recorded.".to_owned());
    }
    let text = Text::from(lines.join("\n"));
    let content_height = wrapped_line_count(&text, context.width.saturating_sub(2));
    let height = content_height.saturating_add(2).max(3);
    Paragraph::new(text)
        .block(sheet_block(title, context.theme))
        .style(
            Style::default()
                .fg(context.theme.text)
                .bg(context.theme.background),
        )
        .wrap(Wrap { trim: true })
        .render(Rect::new(0, y, context.width, height), canvas);
    y.saturating_add(height)
}

#[derive(Clone, Copy)]
enum SheetPanel {
    Equipment,
    Traits,
    Languages,
    Background,
    SchoolLife,
}

fn field_belongs_to_panel(field: &SheetFieldDefinition, panel: SheetPanel) -> bool {
    if field.kind == SheetFieldKind::Languages {
        return matches!(panel, SheetPanel::Languages);
    }
    if matches!(
        field.kind,
        SheetFieldKind::Abilities
            | SheetFieldKind::SavingThrows
            | SheetFieldKind::Skills
            | SheetFieldKind::ToolProficiencies
    ) {
        return false;
    }
    let is_health = field.kind == SheetFieldKind::Resource
        && (field.source.ends_with("hit_points") || field.source.ends_with("hp"));
    if is_health {
        return false;
    }
    match panel {
        SheetPanel::Equipment => {
            matches!(field.kind, SheetFieldKind::Wand | SheetFieldKind::Inventory)
        }
        SheetPanel::Traits => field.kind == SheetFieldKind::Features,
        SheetPanel::Languages => field.kind == SheetFieldKind::Languages,
        SheetPanel::Background => {
            field.source.ends_with("background") || field.id.as_str().ends_with("background")
        }
        SheetPanel::SchoolLife => {
            !field_belongs_to_panel(field, SheetPanel::Equipment)
                && !field_belongs_to_panel(field, SheetPanel::Traits)
                && !field_belongs_to_panel(field, SheetPanel::Background)
        }
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "generic sheet field rendering keeps field-kind behavior auditable"
)]
fn dynamic_field_lines(
    field: &SheetFieldDefinition,
    character: &CharacterAggregate,
    derived: &DerivedCharacter,
    catalog: &storyforge_core::RulesetCatalog,
    state: &GameState,
) -> Vec<String> {
    if field.source == "knowledge.north_and_daylight" && derived.direction_knowledge.is_none() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    match field.kind {
        SheetFieldKind::Abilities => {
            lines.push(format!("{}:", field.label));
            for ability in &catalog.abilities {
                let score = derived
                    .ability_scores
                    .get(&ability.id)
                    .copied()
                    .unwrap_or(0);
                let modifier = derived
                    .ability_modifiers
                    .get(&ability.id)
                    .copied()
                    .unwrap_or(0);
                lines.push(format!(
                    "  {} {:>2} ({modifier:+})",
                    ability.abbreviation, score
                ));
            }
        }
        SheetFieldKind::SavingThrows => {
            lines.push(format!("{}:", field.label));
            for ability in &catalog.abilities {
                let modifier = derived
                    .saving_throw_modifiers
                    .get(&ability.id)
                    .copied()
                    .unwrap_or(0);
                let checked = character
                    .proficiencies
                    .get(&ProficiencyDomain::SavingThrow)
                    .is_some_and(|values| values.contains(&ability.id));
                lines.push(format!(
                    "  [{}] {} {modifier:+}",
                    if checked { "x" } else { " " },
                    ability.title
                ));
            }
        }
        SheetFieldKind::Skills => {
            lines.push(format!("{}:", field.label));
            for skill in &catalog.skills {
                let modifier = derived.skill_modifiers.get(&skill.id).copied().unwrap_or(0);
                let checked = character
                    .proficiencies
                    .get(&ProficiencyDomain::Skill)
                    .is_some_and(|values| values.contains(&skill.id));
                lines.push(format!(
                    "  [{}] {} {modifier:+}",
                    if checked { "x" } else { " " },
                    skill.title
                ));
            }
        }
        SheetFieldKind::ToolProficiencies => {
            lines.push(format!("{}:", field.label));
            let tools = character
                .proficiencies
                .get(&ProficiencyDomain::Tool)
                .into_iter()
                .flatten()
                .collect::<Vec<_>>();
            if tools.is_empty() {
                lines.push("  None recorded.".to_owned());
            } else {
                lines.extend(tools.into_iter().map(|tool| {
                    format!(
                        "  - {}",
                        proficiency_title(ProficiencyDomain::Tool, tool, catalog)
                    )
                }));
            }
        }
        SheetFieldKind::Languages => {
            lines.push(format!("{}:", field.label));
            let languages = character
                .proficiencies
                .get(&ProficiencyDomain::Language)
                .into_iter()
                .flatten()
                .collect::<Vec<_>>();
            if languages.is_empty() {
                lines.push("  None recorded.".to_owned());
            } else {
                lines.extend(languages.into_iter().map(|language| {
                    format!(
                        "  - {}",
                        proficiency_title(ProficiencyDomain::Language, language, catalog)
                    )
                }));
            }
        }
        SheetFieldKind::Resource => {
            let value = field.source.strip_prefix("resources.").and_then(|value| {
                character
                    .resources
                    .iter()
                    .find(|(id, _)| id.as_str() == value || id.as_str().ends_with(value))
                    .map(|(id, _)| id)
                    .and_then(|id| {
                        character
                            .resources
                            .get(id)
                            .or_else(|| derived.resources.get(id))
                    })
                    .or_else(|| {
                        derived
                            .resources
                            .iter()
                            .find(|(id, _)| id.as_str() == value || id.as_str().ends_with(value))
                            .map(|(_, resource)| resource)
                    })
            });
            lines.push(format!(
                "{}: {}",
                field.label,
                value.map_or_else(
                    || "-".to_owned(),
                    |resource| { format!("{}/{}", resource.current, resource.maximum) }
                )
            ));
        }
        SheetFieldKind::Features => {
            let values = if field.source == "progression.classes" {
                character
                    .classes
                    .iter()
                    .map(|class| {
                        format!(
                            "{} {}",
                            content_title(&class.class_id, catalog),
                            class.level
                        )
                    })
                    .collect::<Vec<_>>()
            } else {
                character
                    .features
                    .iter()
                    .map(|feature| {
                        catalog
                            .features
                            .iter()
                            .find(|definition| &definition.id == feature)
                            .map_or_else(
                                || content_title(feature, catalog),
                                |definition| {
                                    format!("{} - {}", definition.title, definition.description)
                                },
                            )
                    })
                    .collect::<Vec<_>>()
            };
            lines.push(format!("{}:", field.label));
            if values.is_empty() {
                lines.push("  None recorded.".to_owned());
            } else {
                lines.extend(values.into_iter().map(|value| format!("  - {value}")));
            }
        }
        SheetFieldKind::Wand => {
            let value = resolve_source(&field.source, character, derived, catalog, state);
            let details = character
                .selections
                .iter()
                .flat_map(|(category, options)| {
                    options.iter().filter_map(|option_id| {
                        catalog.options.iter().find(|option| {
                            &option.id == option_id && category.as_str().ends_with("wand")
                        })
                    })
                })
                .flat_map(|option| {
                    option
                        .values
                        .iter()
                        .map(|(key, value)| format!("{key}: {}", format_rule_value(value)))
                })
                .collect::<Vec<_>>();
            lines.push(format!(
                "{}: {}{}",
                field.label,
                value,
                if details.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", details.join(", "))
                }
            ));
        }
        SheetFieldKind::Text
        | SheetFieldKind::Number
        | SheetFieldKind::Familiar
        | SheetFieldKind::Schedule => {
            let value = resolve_source(&field.source, character, derived, catalog, state);
            lines.push(format!("{}: {}", field.label, value));
        }
        SheetFieldKind::Inventory => {
            lines.push(format!("{}:", field.label));
            lines.push(format!("  Wallet: {}", wallet_amount(state.money)));
            lines.extend(character_inventory_lines(character, state, catalog));
        }
        SheetFieldKind::Spellcasting => {
            let ability = character
                .spellcasting
                .casting_ability
                .as_ref()
                .map_or_else(|| "-".to_owned(), ToString::to_string);
            lines.push(format!("{}: {}", field.label, ability));
        }
    }
    lines
}

fn inventory_lines(
    items: &[storyforge_core::ContentId],
    catalog: &storyforge_core::RulesetCatalog,
) -> Vec<String> {
    if items.is_empty() {
        return vec!["  None recorded.".to_owned()];
    }

    let mut grouped = Vec::<(storyforge_core::ContentId, usize)>::new();
    for item in items {
        if let Some(index) = grouped.iter().position(|(candidate, _)| candidate == item) {
            grouped[index].1 += 1;
        } else {
            grouped.push((item.clone(), 1));
        }
    }

    grouped
        .into_iter()
        .map(|(item, quantity)| {
            let title = content_title(&item, catalog);
            if quantity == 1 {
                format!("  - {title}")
            } else {
                format!("  - {quantity} × {title}")
            }
        })
        .collect()
}

fn character_inventory_lines(
    character: &CharacterAggregate,
    state: &GameState,
    catalog: &storyforge_core::RulesetCatalog,
) -> Vec<String> {
    let mut lines = if character.inventory.is_empty() {
        Vec::new()
    } else {
        inventory_lines(&character.inventory, catalog)
    };
    for (item, quantity) in state.inventory.stacks() {
        let title = content_title(item, catalog);
        lines.push(if *quantity == 1 {
            format!("  - {title}")
        } else {
            format!("  - {quantity} × {title}")
        });
    }
    for instance in state.inventory.unique_items().values() {
        let title = instance
            .custom_name
            .clone()
            .unwrap_or_else(|| content_title(&instance.definition_id, catalog));
        let equipped_slot = if state
            .equipment
            .equipped_in(storyforge_core::EquipmentSlot::OffhandWeapon)
            == Some(instance.instance_id)
        {
            Some(storyforge_core::EquipmentSlot::OffhandWeapon)
        } else {
            catalog
                .items
                .iter()
                .find(|item| item.id == instance.definition_id)
                .and_then(|item| item.inventory.as_ref())
                .and_then(|profile| profile.equipment_slot)
                .filter(|slot| state.equipment.equipped_in(*slot) == Some(instance.instance_id))
        };
        let mut details = Vec::new();
        if let Some(slot) = equipped_slot {
            details.push(format!("equipped: {}", equipment_slot_title(slot)));
        }
        if state
            .equipment
            .attuned_items()
            .contains(&instance.instance_id)
        {
            details.push("attuned".to_owned());
        }
        lines.push(if details.is_empty() {
            format!("  - {title}")
        } else {
            format!("  - {title} ({})", details.join(", "))
        });
    }
    if lines.is_empty() {
        lines.push("  None recorded.".to_owned());
    }
    lines
}

fn appearance_display(
    character: &CharacterAggregate,
    catalog: &storyforge_core::RulesetCatalog,
    state: &GameState,
) -> String {
    let mut appearance = character
        .transformed_appearance
        .clone()
        .unwrap_or_else(|| "Original".to_owned());
    for (condition, description) in state.appearance_conditions(catalog) {
        let title = catalog
            .conditions
            .iter()
            .find(|entry| entry.id == condition)
            .map_or(condition.as_str(), |entry| entry.title.as_str());
        appearance.push_str(" · ");
        appearance.push_str(description.as_deref().unwrap_or(title));
    }
    appearance
}

fn resolve_source(
    source: &str,
    character: &CharacterAggregate,
    derived: &DerivedCharacter,
    catalog: &storyforge_core::RulesetCatalog,
    state: &GameState,
) -> String {
    if source == "identity.name" {
        return character.identity.name.clone();
    }
    if source == "identity.pronouns" {
        return character.identity.pronouns.clone();
    }
    if source == "identity.age" {
        return character
            .age
            .current_years(catalog.aging_year_days)
            .map_or_else(
                || {
                    if character.age.temporary_years() == 0 {
                        "Unknown".into()
                    } else {
                        format!(
                            "Unknown + {} magical years",
                            character.age.temporary_years()
                        )
                    }
                },
                |years| years.to_string(),
            );
    }
    if source == "identity.appearance" {
        return appearance_display(character, catalog, state);
    }
    if source == "identity.size" {
        return format!("{:?}", derived.size);
    }
    if source == "capacity.carry" || source == "capacity.push_drag_lift" {
        return derived.carrying.map_or_else(
            || "Not configured".to_owned(),
            |limits| {
                let half_pounds = if source == "capacity.carry" {
                    limits.carry_half_pounds
                } else {
                    limits.push_drag_lift_half_pounds
                };
                if half_pounds % 2 == 0 {
                    format!("{} lb", half_pounds / 2)
                } else {
                    format!("{}.5 lb", half_pounds / 2)
                }
            },
        );
    }
    if source == "knowledge.north_and_daylight" {
        return direction_knowledge_display(derived.direction_knowledge);
    }
    if source == "movement.swimming_speed" {
        return derived
            .swimming_speed
            .map_or_else(|| "None".to_owned(), |speed| format!("{speed} ft"));
    }
    if source == "progression.experience" {
        let next_threshold = character
            .total_level()
            .checked_add(1)
            .and_then(|level| catalog.experience.threshold_for_level(level));
        return next_threshold.map_or_else(
            || format!("{} XP", character.experience),
            |threshold| format!("{} / {threshold} XP", character.experience),
        );
    }
    if let Some(category) = source.strip_prefix("choices.") {
        let Ok(category) = storyforge_core::ContentId::new(category) else {
            return "-".to_owned();
        };
        return character
            .selections
            .get(&category)
            .map(|values| {
                values
                    .iter()
                    .map(|value| content_title(value, catalog))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "-".to_owned());
    }
    if let Some(key) = source.strip_prefix("extensions.") {
        return character
            .extensions
            .get(key)
            .map_or_else(|| "-".to_owned(), format_rule_value);
    }
    if let Some(key) = source.strip_prefix("derived.")
        && let Ok(id) = storyforge_core::ContentId::new(key)
    {
        return derived
            .values
            .get(&id)
            .map_or_else(|| "-".to_owned(), ToString::to_string);
    }
    "-".to_owned()
}

fn direction_knowledge_display(knowledge: Option<storyforge_core::DirectionKnowledge>) -> String {
    knowledge.map_or_else(
        || "-".to_owned(),
        |knowledge| {
            let timing = knowledge.next_solar_event.map_or_else(
                || "solar times not configured".to_owned(),
                |timing| {
                    let event = match timing.event {
                        storyforge_core::SolarEvent::Sunrise => "sunrise",
                        storyforge_core::SolarEvent::Sunset => "sunset",
                    };
                    format!(
                        "{}h {:02}m until {event}",
                        timing.minutes_until / 60,
                        timing.minutes_until % 60
                    )
                },
            );
            format!("North known, {timing}")
        },
    )
}

fn id(value: &str) -> storyforge_core::ContentId {
    storyforge_core::ContentId::new(value).expect("built-in derived ID should be valid")
}

fn derived_value(derived: &DerivedCharacter, value: &str) -> i32 {
    derived.values.get(&id(value)).copied().unwrap_or(0)
}

fn content_title(
    id: &storyforge_core::ContentId,
    catalog: &storyforge_core::RulesetCatalog,
) -> String {
    catalog
        .items
        .iter()
        .find(|item| &item.id == id)
        .map(|item| item.title.clone())
        .or_else(|| {
            catalog
                .options
                .iter()
                .find(|option| &option.id == id)
                .map(|option| option.title.clone())
        })
        .or_else(|| {
            catalog
                .features
                .iter()
                .find(|feature| &feature.id == id)
                .map(|feature| feature.title.clone())
        })
        .or_else(|| {
            catalog
                .classes
                .iter()
                .find(|class| &class.id == id)
                .map(|class| class.title.clone())
        })
        .unwrap_or_else(|| id.to_string())
}

fn proficiency_title(
    domain: ProficiencyDomain,
    id: &storyforge_core::ContentId,
    catalog: &storyforge_core::RulesetCatalog,
) -> String {
    if domain == ProficiencyDomain::Language {
        let language = id.as_str().rsplit('.').next().unwrap_or(id.as_str());
        return language
            .split('-')
            .map(|word| {
                let mut characters = word.chars();
                characters.next().map_or_else(String::new, |first| {
                    format!(
                        "{}{}",
                        first.to_uppercase().collect::<String>(),
                        characters.as_str()
                    )
                })
            })
            .collect::<Vec<_>>()
            .join(" ");
    }
    if domain == ProficiencyDomain::Tool {
        return catalog
            .items
            .iter()
            .find(|item| &item.id == id)
            .map_or_else(|| id.to_string(), |item| item.title.clone());
    }
    let grants_proficiency = |effects: &[storyforge_core::AtomicEffect]| {
        effects.iter().any(|effect| {
            matches!(effect, storyforge_core::AtomicEffect::GrantProficiency { domain: effect_domain, id: effect_id } if *effect_domain == domain && effect_id == id)
        })
    };
    catalog
        .features
        .iter()
        .find(|feature| grants_proficiency(&feature.effects))
        .map(|feature| feature.title.clone())
        .or_else(|| {
            catalog
                .options
                .iter()
                .find(|option| grants_proficiency(&option.effects))
                .map(|option| option.title.clone())
        })
        .unwrap_or_else(|| id.to_string())
}

fn format_rule_value(value: &storyforge_core::RuleValue) -> String {
    match value {
        storyforge_core::RuleValue::Text(value) => value.clone(),
        storyforge_core::RuleValue::Integer(value) => value.to_string(),
        storyforge_core::RuleValue::Boolean(value) => value.to_string(),
        storyforge_core::RuleValue::Id(value) => value.to_string(),
        storyforge_core::RuleValue::List(values) => values
            .iter()
            .map(format_rule_value)
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// Quest tracker pane.
fn render_quest_panel(frame: &mut Frame, area: Rect, app: &App) {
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
fn render_log_panel(frame: &mut Frame, area: Rect, app: &App) {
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

/// Converts a core event into a short player-facing log entry.
pub(crate) fn game_event_line(
    event: &GameEvent,
    condition_definitions: &[storyforge_core::ConditionDefinition],
) -> String {
    match event {
        GameEvent::DisguiseInspected {
            name,
            dc,
            roll,
            recognized,
            ..
        } => {
            format!(
                "{name} inspects your disguise. Investigation {} against DC {dc}. {}",
                roll.total,
                if *recognized {
                    "Disguise recognized."
                } else {
                    "Disguise goes unrecognized."
                }
            )
        }
        GameEvent::MagicalAgingResolved { effect, roll } => {
            magical_aging_text(effect, roll.as_deref())
        }
        GameEvent::SubstanceInteractionResolved {
            interaction,
            reaction,
            ..
        } => substance_interaction_text(*interaction, *reaction).into(),
        GameEvent::ResidenceInvitationGranted { .. } => {
            "An occupant invited you into the residence.".into()
        }
        GameEvent::VisualObservationResolved { observation } => {
            visual_observation_text(observation)
        }
        GameEvent::MagicSenseStarted { sense } => magic_sense_text(sense),
        GameEvent::MagicAuraInspected { source } => format!("Magic aura inspected: {source}"),
        GameEvent::MagicSenseEnded => "Magic sense ended.".into(),
        _ => game_event_line_inner(event, condition_definitions),
    }
}

pub(crate) fn magical_aging_text(
    effect: &storyforge_core::MagicalAging,
    roll: Option<&storyforge_core::DiceRoll>,
) -> String {
    roll.map_or_else(
        || "Your age remains unchanged.".into(),
        |roll| {
            format!(
                "Magical aging adds {} years for {} minutes. {}",
                roll.total,
                effect.minutes,
                roll.summary()
            )
        },
    )
}

pub(crate) fn substance_interaction_text(
    interaction: storyforge_core::SubstanceInteraction,
    reaction: storyforge_core::SubstanceReaction,
) -> &'static str {
    use storyforge_core::{SubstanceInteraction, SubstanceReaction};
    match (interaction, reaction) {
        (_, SubstanceReaction::Repelled) => "The smell repels you.",
        (SubstanceInteraction::Touch, SubstanceReaction::IntensePain) => {
            "Touching it causes intense pain."
        }
        (SubstanceInteraction::Eat, SubstanceReaction::IntensePain) => {
            "Eating it causes intense pain."
        }
        (SubstanceInteraction::Smell, SubstanceReaction::IntensePain) => "It causes intense pain.",
        (SubstanceInteraction::Smell, SubstanceReaction::Unaffected) => "You smell it.",
        (SubstanceInteraction::Touch, SubstanceReaction::Unaffected) => "You touch it.",
        (SubstanceInteraction::Eat, SubstanceReaction::Unaffected) => "You eat it.",
    }
}

fn game_event_line_inner(
    event: &GameEvent,
    condition_definitions: &[storyforge_core::ConditionDefinition],
) -> String {
    match event {
        GameEvent::ForesightCombatRollUsed { roll, .. } => format!("Foresight roll: {}", roll.total),
        GameEvent::ForesightSpellRollUsed { roll, .. } => format!("Foresight spell roll: {}", roll.total),
        GameEvent::ForesightAdjustedSpellCastChosen { .. }
        | GameEvent::ForesightSpellCastChosen { .. }
        | GameEvent::ForesightCombatActionChosen { .. }
        | GameEvent::ForesightOpponentCheckChosen { .. } => String::new(),
        GameEvent::ForesightRefreshed { rolls } => format!("Foresight recorded: {rolls:?}"),
        GameEvent::ForesightRollUsed { value, .. } => format!("Foresight used: {value}"),
        GameEvent::Companion(event) => companion_event_line(event),
        GameEvent::SceneChoiceResolved { choice_id } => format!("Choice: {choice_id}"),
        GameEvent::HuntedCreatureTrackingStarted { tracking } => hunted_tracking_text(tracking),
        GameEvent::CreatureTracksStudied { tracks, mark_hunted, .. } => format!(
            "Tracks identified: {} ({:?}, {:?}, {} ft). {}",
            tracks.name, tracks.kind, tracks.size, tracks.speed_feet,
            if *mark_hunted { "Marked Hunted." } else { "Hunted mark cleared." }
        ),
        GameEvent::CipherDiscovered { .. }
        | GameEvent::CipherAccessGranted { .. }
        | GameEvent::CipherSpellCast { .. }
        | GameEvent::CipherDeciphered { .. }
        | GameEvent::CipherWritten { .. } => cipher_event_line(event),
        GameEvent::ExperienceAwarded(award) => format!(
            "Gained {} XP ({} total)",
            award.current.saturating_sub(award.previous),
            award.current
        ),
        GameEvent::FlagChanged { key, value } => format!("Flag {key} = {value}"),
        GameEvent::PassiveAbilityCheckResolved(result) => format!(
            "Passive {} check: {} vs DC {} ({})",
            ability_title(result.ability),
            result.total,
            result.dc,
            if result.success { "success" } else { "failure" }
        ),
        GameEvent::AbilityCheckRolled {
            ability,
            total,
            dc,
            success,
            ..
        } => format!(
            "{} check: {} vs DC {} ({})",
            ability_title(*ability),
            total,
            dc,
            if *success { "success" } else { "failure" }
        ),
        GameEvent::StealthOpeningResolved { approach_total, detection_total, outcome } => {
            format!("Stealth: {approach_total} vs detection {detection_total} ({outcome:?})")
        }
        GameEvent::SceneEntered { to, .. } => format!("Entered {to}"),
        GameEvent::QuestSchool(event) => school_event_line(event),
        GameEvent::TargetedSpellCast(cast) => {
            spell_held_object_knockback_event_line(&cast.applications)
                .or_else(|| spell_condition_event_line(&cast.applications, condition_definitions))
                .unwrap_or_default()
        }
        GameEvent::CombatHostileSpellCast(cast) => cast
            .applications
            .iter()
            .find_map(|application| match application {
                SpellEffectApplication::SpellAttackWardPrevented {
                    spell_level,
                    proficiency_bonus,
                    ..
                } => Some((*spell_level, *proficiency_bonus)),
                _ => None,
            })
            .map_or_else(
                || {
                    cast.casting_save
                        .as_ref()
                        .filter(|save| !save.success)
                        .map_or_else(
                            || format!("Opponent cast {}", cast.action.spell),
                            |save| {
                                format!(
                                    "Opponent failed the {} save to cast a verbal spell; spell wasted",
                                    ability_title(save.ability)
                                )
                            },
                        )
                },
                |(spell_level, proficiency_bonus)| {
                    format!(
                        "Spell ward stopped opponent's {} (level {}; threshold {})",
                        cast.action.spell,
                        spell_level,
                        proficiency_bonus / 2
                    )
                },
            ),
        GameEvent::CombatHostileSpellDeflected(deflection) => {
            format!("Deflected {}", deflection.action.spell)
        }
        GameEvent::Item(item) => item_event_line(item),
        _ => combat_event_line(event),
    }
}

fn item_event_line(event: &storyforge_core::ItemEvent) -> String {
    if let storyforge_core::ItemEvent::ItemUsed(resolution) = event {
        let gain = resolution.current_hp - resolution.previous_hp.max(0);
        format!("Used {} (+{gain} HP)", resolution.title)
    } else if let storyforge_core::ItemEvent::ItemStabilized(resolution) = event {
        format!("Used {} to stabilize a creature", resolution.title)
    } else if let storyforge_core::ItemEvent::ItemTimedConditionApplied(resolution) = event {
        if resolution.removed.is_empty() {
            format!("Used {} ({})", resolution.title, resolution.condition_title)
        } else {
            format!(
                "Used {} and removed {} conditions",
                resolution.title,
                resolution.removed.len()
            )
        }
    } else if let storyforge_core::ItemEvent::ItemConditionRemoved(resolution) = event {
        format!("Used {} to remove a magical condition", resolution.title)
    } else {
        String::new()
    }
}

fn companion_event_line(event: &storyforge_core::CompanionEvent) -> String {
    let storyforge_core::CompanionEvent::TurnResolved(turn) = event else {
        return String::new();
    };
    match turn.action {
        storyforge_core::CompanionAction::Strike => {
            let label = if matches!(
                turn.command.as_ref(),
                storyforge_core::CompanionCommand::WithForesight { .. }
            ) {
                "Foresight companion strike"
            } else {
                "Companion strike"
            };
            match (&turn.attack, turn.target_ac) {
                (Some(roll), Some(ac)) => format!("{label}: {} vs AC {ac}", roll.total),
                _ => String::new(),
            }
        }
        storyforge_core::CompanionAction::Aid => {
            format!(
                "Companion aid: {} HP restored",
                turn.current_hp - turn.previous_hp
            )
        }
        storyforge_core::CompanionAction::MoveToward => {
            "Companion moved toward the opponent".into()
        }
        storyforge_core::CompanionAction::MoveToObjective => {
            "Companion moved toward the objective".into()
        }
        storyforge_core::CompanionAction::Interact(index) => {
            format!(
                "Companion used battlefield interaction {}",
                u32::from(index) + 1
            )
        }
    }
}

fn school_event_line(event: &storyforge_core::QuestSchoolEvent) -> String {
    match event {
        storyforge_core::QuestSchoolEvent::ClassChanged {
            session,
            current,
            training,
            ..
        } => {
            let learned = training
                .iter()
                .filter_map(|change| change.learned_feature.as_ref())
                .fold(String::new(), |mut text, feature| {
                    text.push_str(" Learned ");
                    text.push_str(feature.as_str());
                    text.push('.');
                    text
                });
            format!(
                "Class {session}: {}{learned}",
                class_status_title(current.status)
            )
        }
        storyforge_core::QuestSchoolEvent::ProgressChanged { .. } => String::new(),
    }
}

fn cipher_event_line(event: &GameEvent) -> String {
    match event {
        GameEvent::CipherDiscovered { cipher } => format!("Discovered cipher: {}", cipher.title),
        GameEvent::CipherAccessGranted { cipher, method } => {
            format!("Cipher {cipher} deciphered ({method:?})")
        }
        GameEvent::CipherSpellCast { cipher, .. } => format!("Spell revealed cipher: {cipher}"),
        GameEvent::CipherDeciphered { roll, success, .. } => format!(
            "Cipher check: {} ({})",
            roll.total,
            if *success { "success" } else { "failure" }
        ),
        GameEvent::CipherWritten { cipher } => format!("Wrote cipher: {}", cipher.title),
        _ => String::new(),
    }
}

fn spell_condition_event_line(
    applications: &[SpellEffectApplication],
    condition_definitions: &[storyforge_core::ConditionDefinition],
) -> Option<String> {
    for application in applications {
        match application {
            SpellEffectApplication::ConditionsChanged {
                target,
                condition,
                previous,
                current,
                temporary_exhaustion,
                ..
            } => {
                let Some(active) = current
                    .iter()
                    .find(|active| active.target == *target && active.condition == *condition)
                else {
                    continue;
                };
                let previous_rounds = previous
                    .iter()
                    .find(|active| active.target == *target && active.condition == *condition)
                    .map(|active| active.rounds_remaining);
                if active.rounds_remaining == 0 || previous_rounds == Some(active.rounds_remaining)
                {
                    continue;
                }
                let definition = condition_definitions
                    .iter()
                    .find(|definition| definition.id == *condition);
                let title =
                    definition.map_or(condition.as_str(), |definition| definition.title.as_str());
                let target = match target {
                    CombatTarget::Player => "You",
                    CombatTarget::Enemy => "Opponent",
                };
                if is_persistent_form(definition) {
                    return Some(format!("{target} gained {title} (until restored)"));
                }
                let unit = if active.rounds_remaining == 1 {
                    "round"
                } else {
                    "rounds"
                };
                let exhaustion = temporary_exhaustion
                    .as_ref()
                    .map_or_else(String::new, |temporary| {
                        format!("; exhaustion at least {}", temporary.imposed_levels)
                    });
                return Some(format!(
                    "{target} gained {title} ({} {unit}{exhaustion})",
                    active.rounds_remaining,
                ));
            }
            SpellEffectApplication::RangedSpellAttack { on_hit, .. }
            | SpellEffectApplication::SavingThrow {
                effects: on_hit, ..
            }
            | SpellEffectApplication::SavingThrowAutomaticallySucceeded {
                effects: on_hit, ..
            } => {
                if let Some(line) = spell_condition_event_line(on_hit, condition_definitions) {
                    return Some(line);
                }
            }
            SpellEffectApplication::Area { targets, .. } => {
                for target in targets {
                    if let Some(line) =
                        spell_condition_event_line(&target.effects, condition_definitions)
                    {
                        return Some(line);
                    }
                }
            }
            SpellEffectApplication::HitPointBudgetArea { targets, .. } => {
                for target in targets {
                    if let Some(application) = target.condition_application.as_deref()
                        && let Some(line) = spell_condition_event_line(
                            std::slice::from_ref(application),
                            condition_definitions,
                        )
                    {
                        return Some(line);
                    }
                }
            }
            _ => {}
        }
    }
    None
}

fn spell_held_object_knockback_event_line(
    applications: &[SpellEffectApplication],
) -> Option<String> {
    for application in applications {
        match application {
            SpellEffectApplication::PullResolved { pulled_feet, .. } => {
                return Some(format!(
                    "Carpe Retractum pulled the caster and target {pulled_feet} ft closer."
                ));
            }
            SpellEffectApplication::ContestedKnockbackResolved {
                caster_check,
                target_check,
                success,
                pushed_feet,
                ..
            } => {
                return Some(if *success {
                    format!(
                        "Depulso pushed the opponent {pushed_feet} ft ({} vs. {}).",
                        caster_check.total, target_check.total
                    )
                } else {
                    format!(
                        "Depulso failed; the opponent stayed in place ({} vs. {}).",
                        caster_check.total, target_check.total
                    )
                });
            }
            SpellEffectApplication::HeldObjectKnockbackResolved {
                object,
                caster_check,
                holder_check,
                success,
                distance_feet,
                ..
            } => {
                return Some(if *success {
                    format!(
                        "Depulso threw {} {distance_feet} ft away ({} vs. {}).",
                        object.title, caster_check.total, holder_check.total
                    )
                } else {
                    format!(
                        "Depulso failed; {} remained held ({} vs. {}).",
                        object.title, caster_check.total, holder_check.total
                    )
                });
            }
            SpellEffectApplication::RangedSpellAttack { on_hit, .. }
            | SpellEffectApplication::SavingThrow {
                effects: on_hit, ..
            }
            | SpellEffectApplication::SavingThrowAutomaticallySucceeded {
                effects: on_hit, ..
            } => {
                if let Some(line) = spell_held_object_knockback_event_line(on_hit) {
                    return Some(line);
                }
            }
            SpellEffectApplication::Area { targets, .. } => {
                for target in targets {
                    if let Some(line) = spell_held_object_knockback_event_line(&target.effects) {
                        return Some(line);
                    }
                }
            }
            _ => {}
        }
    }
    None
}

fn combat_action_event_label(action: CombatAction) -> &'static str {
    match action {
        CombatAction::PrepareCounter { .. } => "Prepared counter",
        CombatAction::RespondToSurrender { .. } => "Responded to surrender",
        CombatAction::RespondToSurrenderDemand { .. } => "Responded to surrender demand",
        CombatAction::UseInteractable { .. } => "Used battlefield interaction",
        CombatAction::CallSummon { .. } => "Called a helper",
        CombatAction::Intimidate => "Attempted intimidation",
        CombatAction::DismissSummon { .. } => "Dismissed a helper",
        CombatAction::UseSummon { .. } => "Directed a helper",
        CombatAction::Grapple => "Attempted grapple",
        CombatAction::MartialGrapple => "Attempted bonus-action grapple",
        CombatAction::MartialPin => "Attempted Pin",
        CombatAction::MartialTakedown => "Attempted Takedown",
        CombatAction::ReleaseGrapple => "Released grapple",
        CombatAction::Disarm { .. } => "Attempted disarm",
        CombatAction::MartialDisarm { .. } => "Attempted Martial Artist Disarm",
        CombatAction::UnarmedStrike => "Attempted unarmed strike",
        CombatAction::UseCharmAction => "Used charm feature",
        CombatAction::CalmBeast => "Used Beast Whisperer",
        CombatAction::UseClassHealing { .. } => "Used healing feature",
        CombatAction::UseMetamorphMagic => "Used Metamorph Magic",
        CombatAction::SenseHitPoints => "Sensed hit points",
        CombatAction::WeaponStrike => "Attempted weapon strike",
        CombatAction::WeaponStrikeRerollLowDamage => "Attempted weapon strike with damage rerolls",
        CombatAction::WeaponStrikeWithOffhand => "Attempted two-weapon fighting",
        CombatAction::CastCantrip => "Cast cantrip",
        CombatAction::CastLeveledSpell => "Cast leveled spell",
        CombatAction::EndTurn => "Ended turn",
        CombatAction::CompleteDelayedSpell => "Completed delayed spell",
        CombatAction::UseItem => "Used healing item",
        CombatAction::AttemptEscape => "Attempted escape",
        CombatAction::AttemptStabilization => "Attempted Medicine stabilization",
        CombatAction::UseSustainedSpell => "Used sustained spell",
        CombatAction::MaintainDedication => "Maintained dedication",
        CombatAction::ReleaseConcentration => "Released concentration/dedication",
        CombatAction::MoveCloser => "Moved closer",
        CombatAction::MoveAway => "Moved away",
        CombatAction::MoveThroughOpponent => "Moved through the opponent's space",
        CombatAction::StandUp => "Stood up",
        CombatAction::RemoveActionRemovableCondition { .. } => "Removed a condition",
        CombatAction::DismissBonusCondition { .. } => "Dismissed a condition as a bonus action",
    }
}

fn dedication_event_label(prefix: &str, spells: &[storyforge_core::ContentId]) -> String {
    let spells = spells
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    format!("{prefix}: {spells}")
}

fn combat_movement_event_line(
    actor: CombatActor,
    previous_distance_feet: u16,
    current_distance_feet: u16,
    movement_spent_feet: Option<u16>,
) -> String {
    if previous_distance_feet == current_distance_feet
        && let Some(spent) = movement_spent_feet.filter(|spent| *spent > 0)
    {
        return format!(
            "{} spent {spent} ft dancing in place.",
            if actor == CombatActor::Player {
                "You"
            } else {
                "Opponent"
            },
        );
    }
    format!(
        "{} moved. Separation: {previous_distance_feet} → {current_distance_feet} ft.",
        if actor == CombatActor::Player {
            "You"
        } else {
            "Opponent"
        },
    )
}

#[expect(
    clippy::too_many_lines,
    reason = "the combat log keeps all replayable combat events in one readable mapping"
)]
fn combat_event_line(event: &GameEvent) -> String {
    match event {
        GameEvent::CombatHostileSpellCastingChecked {
            action,
            roll,
            delayed,
            ..
        } => {
            format!(
                "{}: casting delay roll {} — {}",
                action.spell,
                roll.total,
                if *delayed {
                    "enemy spell delayed"
                } else {
                    "casts normally"
                }
            )
        }
        GameEvent::CombatSpellCastingChecked {
            spell,
            roll,
            delayed,
        } => {
            format!(
                "{spell}: casting delay roll {} — {}",
                roll.total,
                if delayed.is_some() {
                    "complete on your next turn"
                } else {
                    "cast normally"
                }
            )
        }
        GameEvent::CombatDelayedSpellCompleted { .. } => "Delayed spell takes effect.".to_owned(),
        GameEvent::RestInterrupted { setup } => {
            if setup
                .rest_interruption
                .is_some_and(|rest| rest.player_kept_watch)
            {
                "The long rest was interrupted while you kept watch.".to_owned()
            } else {
                "The long rest was interrupted without you keeping watch.".to_owned()
            }
        }
        GameEvent::CombatStarted { combat } => {
            format!("Duel started: {}", combat.setup.enemy_name)
        }
        GameEvent::CombatOpeningSurpriseResolved { prevented } => {
            if *prevented {
                "You sensed the danger and can act first.".to_owned()
            } else {
                "Surprised, you lose your first turn.".to_owned()
            }
        }
        GameEvent::CombatActionDeclared { action } => combat_action_event_label(*action).to_owned(),
        GameEvent::CombatOffhandAttackStarted => {
            "Spent a bonus action on the offhand attack".to_owned()
        }
        GameEvent::DedicationMaintained { spells } => {
            dedication_event_label("Maintained dedication", spells)
        }
        GameEvent::DedicationEnded { spells } => dedication_event_label("Dedication ended", spells),
        GameEvent::CombatAttackResolved {
            attacker,
            total,
            target_ac,
            hit,
        } => format!(
            "{} attack {} vs AC {} ({})",
            match attacker {
                CombatActor::Player => "Player",
                CombatActor::Enemy => "Enemy",
            },
            total,
            target_ac,
            if *hit { "hit" } else { "miss" }
        ),
        GameEvent::CombatReactionOffered { pending } => combat_reaction_event_line(pending),
        GameEvent::CombatHostileSpellCast(cast) => cast
            .casting_save
            .as_ref()
            .filter(|save| !save.success)
            .map_or_else(
                || format!("Opponent cast {}", cast.action.spell),
                |save| {
                    format!(
                        "Opponent failed the {} save to cast a verbal spell; spell wasted",
                        ability_title(save.ability)
                    )
                },
            ),
        GameEvent::CombatHostileSpellDeflected(deflection) => format!(
            "Deflected {}{}",
            deflection.action.spell,
            deflection.redirect_target.map_or_else(
                || " without redirection".to_owned(),
                |target| format!(" toward {target:?}"),
            )
        ),
        GameEvent::CombatReactionDeclined => "Reaction declined".to_owned(),
        GameEvent::CombatReactionChosen { .. } => "Combat reaction chosen".to_owned(),
        GameEvent::CombatMoraleChanged { current, .. } => format!("Opponent morale: {current}"),
        GameEvent::CombatMoraleObjectiveLost {
            objective, current, ..
        } => {
            format!("Opponent morale fell to {current} after {objective}")
        }
        GameEvent::CombatIntimidationResolved { success, morale } => {
            format!(
                "Intimidation {}. Opponent morale: {morale}",
                if *success { "succeeded" } else { "failed" }
            )
        }
        GameEvent::CombatSurrenderOffered => "The opponent offered surrender".to_owned(),
        GameEvent::CombatSurrenderTermsRequested { terms } => format!("Surrender terms: {terms}"),
        GameEvent::CombatSurrenderResolved { response } => {
            format!("Surrender response: {response:?}")
        }
        GameEvent::CombatPlayerSurrenderDemanded => {
            "The opponent demands your surrender".to_owned()
        }
        GameEvent::CombatPlayerSurrenderResponded { accepted } => if *accepted {
            "You surrendered"
        } else {
            "You refused to surrender"
        }
        .to_owned(),
        GameEvent::CombatAiDecision { decision } => {
            decision.scores.get(decision.winning_index).map_or_else(
                || "Opponent decision".to_owned(),
                |score| format!("Opponent chose {:?}", score.action),
            )
        }
        GameEvent::CombatCounterPrepared { counter } => format!("Prepared counter {counter}"),
        GameEvent::CombatCounterResolved { spell, success, .. } => format!(
            "Counter against {spell} {}",
            if *success { "succeeded" } else { "failed" }
        ),
        GameEvent::CombatBossPhaseChanged { current, .. } => {
            format!("Opponent entered phase {current}")
        }
        GameEvent::CombatBossHealed {
            phase, current_hp, ..
        } => {
            format!("Phase {phase} restored the opponent to {current_hp} HP")
        }
        GameEvent::CombatBossConditionCleared { phase, condition } => {
            format!("Phase {phase} cleared {condition} from the opponent")
        }
        GameEvent::CombatBossConditionApplied { phase, condition } => {
            format!(
                "Phase {phase} applied {} to the opponent for {} rounds",
                condition.condition, condition.rounds_remaining
            )
        }
        GameEvent::CombatHazardActivated { hazard, saved, .. } => format!(
            "Hazard {hazard} activated (save {})",
            if *saved { "passed" } else { "failed" }
        ),
        GameEvent::CombatHazardConditionApplied { hazard } => {
            format!("{hazard} applied a condition")
        }
        GameEvent::CombatHazardConditionResisted { pending, .. } => {
            format!("Resisted {} from {}", pending.condition, pending.hazard)
        }
        GameEvent::CombatHazardConditionDeclined { hazard } => {
            format!("Left the condition from {hazard} in place")
        }
        GameEvent::CombatInteractableUsed { interactable } => format!("Used {interactable}"),
        GameEvent::CombatOpponentDisabledTarget { target } => {
            format!("The opponent disabled {target}")
        }
        GameEvent::CombatSummonCalled { summon, .. } => format!("Called {summon}"),
        GameEvent::CombatSummonExpired { summon } => format!("{summon} expired"),
        GameEvent::CombatSummonDismissed { summon } => format!("Dismissed {summon}"),
        GameEvent::CombatSummonInteraction {
            summon,
            interactable,
        } => {
            format!("{summon} used {interactable}")
        }
        GameEvent::CombatThreatAdvanced { threat, step } => {
            format!("{threat} advanced to step {step}")
        }
        GameEvent::CombatObjectiveCompleted { objective } => {
            format!("Objective completed: {objective}")
        }
        GameEvent::CombatMoved {
            actor,
            previous_distance_feet,
            current_distance_feet,
            movement_spent_feet,
        } => combat_movement_event_line(
            *actor,
            *previous_distance_feet,
            *current_distance_feet,
            *movement_spent_feet,
        ),
        GameEvent::CombatSunlightDamageApplied { amount, .. } => {
            format!("Direct sunlight deals {amount} damage to the player")
        }
        GameEvent::CombatDamageApplied { target, amount, .. } if *target == CombatTarget::Enemy => {
            format!("Enemy took {amount} damage")
        }
        GameEvent::CombatDamageApplied {
            target,
            amount,
            remaining_hp,
            ..
        } => format!(
            "{} took {} damage ({} HP left)",
            match target {
                CombatTarget::Player => "Player",
                CombatTarget::Enemy => "Enemy",
            },
            amount,
            remaining_hp
        ),
        GameEvent::CombatItemConsumed => "Healing item consumed".to_owned(),
        GameEvent::CombatSpellSlotSpent { level } => format!("Level {level} slot spent"),
        GameEvent::CombatPlayerHealed { hp } => format!("Player healed to {hp} HP"),
        GameEvent::CombatHitPointsSensed { hit_points } => {
            format!("Hit point reading: {hit_points} HP")
        }
        GameEvent::MagicalAdrenalineUsed { .. } => magical_adrenaline_event_line(event),
        GameEvent::ClassHealingUsed {
            feature_title,
            previous_hp,
            current_hp,
            roll,
            ..
        } => format!(
            "{feature_title} healed {} HP ({})",
            current_hp.saturating_sub(*previous_hp),
            roll.summary()
        ),
        GameEvent::CombatEscapeResolved { total, dc, success } => format!(
            "Escape {} vs DC {} ({})",
            total,
            dc,
            if *success { "success" } else { "failure" }
        ),
        GameEvent::CombatGrappleResolved {
            player_total,
            opponent_total,
            success,
            ..
        } => format!(
            "Grapple contest {player_total} vs {opponent_total} ({})",
            if *success { "success" } else { "failure" }
        ),
        GameEvent::CombatDisarmResolved {
            object,
            player_total,
            opponent_total,
            success,
            ..
        } => format!(
            "Disarm {} vs {}: {} ({})",
            player_total,
            opponent_total,
            object.title,
            if *success { "dropped" } else { "kept" }
        ),
        GameEvent::GrappleEscapeContestResolved {
            opponent_check,
            player_check,
            success,
            ..
        } => format!(
            "Grapple escape {} vs {} ({})",
            opponent_check.total,
            player_check.total,
            if *success { "success" } else { "failure" }
        ),
        GameEvent::SustainedSpellActionResolved {
            save, dc, success, ..
        } => format!(
            "Sustained spell save {} vs DC {dc} ({})",
            save.total,
            if *success {
                "half damage"
            } else {
                "full damage"
            }
        ),
        GameEvent::CombatConditionEscapeResolved {
            check, dc, success, ..
        } => format!(
            "Opponent escape check {} vs DC {dc} ({})",
            check.total,
            if *success {
                "broke free"
            } else {
                "still restrained"
            }
        ),
        GameEvent::CombatConditionRemovedByAction {
            target,
            condition_title,
            ..
        } => match target {
            CombatTarget::Enemy => format!("Opponent spent its action to remove {condition_title}"),
            CombatTarget::Player => format!("You spent your action to remove {condition_title}"),
        },
        GameEvent::CombatEnded { outcome, .. } => format!(
            "Duel ended: {}",
            match outcome {
                CombatOutcome::Victory => "victory",
                CombatOutcome::Escaped => "escaped",
                CombatOutcome::Defeat => "defeat",
                CombatOutcome::OpponentEscaped => "opponent escaped",
            }
        ),
        _ => String::new(),
    }
}

fn combat_reaction_event_line(pending: &storyforge_core::PendingEnemyAttack) -> String {
    format!(
        "Incoming hit paused: {} vs AC {}. Reaction available.",
        pending.roll.total, pending.target_ac
    )
}

fn magical_adrenaline_event_line(event: &GameEvent) -> String {
    let GameEvent::MagicalAdrenalineUsed {
        previous_hp,
        current_hp,
        roll,
        current_hit_dice,
        current_uses,
        ..
    } = event
    else {
        return String::new();
    };
    format!(
        "Magical Adrenaline healed {} HP ({}, {} Hit Dice and {} uses remain)",
        current_hp.saturating_sub(*previous_hp),
        roll.summary(),
        current_hit_dice.current,
        current_uses.current
    )
}

/// Renders one compact tab based on the current selection.
fn render_selected_tab(frame: &mut Frame, area: Rect, app: &App) {
    match app.selected_tab % 4 {
        0 => render_actions_panel(frame, area, app),
        1 => render_character_panel(frame, area, app),
        2 => render_quest_panel(frame, area, app),
        _ => render_log_panel(frame, area, app),
    }
}

/// Shared helper for drawing a bordered pane with optional focus highlight and
/// vertical scrolling.
///
/// Text is wrapped at the pane border so it never overflows horizontally. If
/// the wrapped content is taller than the pane, `scroll_offset` selects which
/// lines are visible and is clamped to the actual content height.
fn render_pane(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    content: impl Into<Text<'static>>,
    theme: Theme,
    focused: bool,
    scroll_offset: u16,
) {
    render_pane_with_selected_line(
        frame,
        area,
        title,
        content,
        PaneRenderOptions {
            theme,
            focused,
            scroll_offset,
            selected_line: None,
        },
    );
}

/// Renders a pane while keeping a selected logical line inside the viewport.
fn render_pane_with_selected_line(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    content: impl Into<Text<'static>>,
    options: PaneRenderOptions,
) {
    let PaneRenderOptions {
        theme,
        focused,
        scroll_offset,
        selected_line,
    } = options;
    // Use the full palette when this panel is focused. Dim every color when it
    // is not, so the focused panel stands out.
    let theme = if focused { theme } else { theme.dim() };
    let border_color = if focused { theme.focus } else { theme.accent };

    let block = Block::default()
        .title(title)
        .title_style(Style::default().fg(border_color))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let text: Text<'static> = content.into();
    let inner_width = area.width.saturating_sub(2);
    let inner_height = area.height.saturating_sub(2);
    let content_lines = wrapped_line_count(&text, inner_width);
    let max_scroll = content_lines.saturating_sub(inner_height);
    let mut scroll = scroll_offset.min(max_scroll);
    if let Some(selected_line) = selected_line {
        let selected_row = wrapped_line_offset(&text, selected_line, inner_width);
        scroll = keep_selected_line_visible(scroll, selected_row, inner_height, max_scroll);
    }

    let paragraph = Paragraph::new(text)
        .style(Style::default().fg(theme.text).bg(theme.background))
        .block(block)
        .wrap(Wrap { trim: true })
        .scroll((scroll, 0));

    frame.render_widget(paragraph, area);
    let mut scrollbar_state = ScrollbarState::new(usize::from(content_lines.max(inner_height)))
        .position(usize::from(scroll));
    frame.render_stateful_widget(
        Scrollbar::default().orientation(ScrollbarOrientation::VerticalRight),
        area,
        &mut scrollbar_state,
    );
}

#[derive(Clone, Copy)]
struct PaneRenderOptions {
    theme: Theme,
    focused: bool,
    scroll_offset: u16,
    selected_line: Option<usize>,
}

/// Counts how many lines `text` occupies after wrapping to `width`.
///
/// Styled spans are flattened to their plain text before wrapping so the count
/// matches the wrapped rendering as closely as possible. Each explicit newline
/// starts a new line, and long lines are further wrapped using `textwrap`.
fn wrapped_line_count(text: &Text, width: u16) -> u16 {
    let width = usize::from(width);
    if width == 0 {
        return 0;
    }

    let count = text
        .lines
        .iter()
        .map(|line| wrapped_line_count_at_width(line, width))
        .sum::<usize>();

    u16::try_from(count).unwrap_or(u16::MAX)
}

/// Counts the wrapped rows in one logical line using the pane's text width.
fn wrapped_line_count_at_width(line: &Line, width: usize) -> usize {
    let line_text: String = line
        .spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect();
    textwrap::wrap(&line_text, width).len().max(1)
}

/// Returns the wrapped row at which a logical text line begins.
fn wrapped_line_offset(text: &Text, line_index: usize, width: u16) -> u16 {
    let width = usize::from(width);
    if width == 0 {
        return 0;
    }
    let offset = text
        .lines
        .iter()
        .take(line_index)
        .map(|line| wrapped_line_count_at_width(line, width))
        .sum::<usize>();
    u16::try_from(offset).unwrap_or(u16::MAX)
}

/// Adjusts the viewport only when its selected row would be clipped.
fn keep_selected_line_visible(
    current_scroll: u16,
    selected_row: u16,
    viewport_height: u16,
    max_scroll: u16,
) -> u16 {
    if viewport_height == 0 {
        return current_scroll.min(max_scroll);
    }
    let visible_end = current_scroll.saturating_add(viewport_height);
    let adjusted = if selected_row < current_scroll {
        selected_row
    } else if selected_row >= visible_end {
        selected_row
            .saturating_add(1)
            .saturating_sub(viewport_height)
    } else {
        current_scroll
    };
    adjusted.min(max_scroll)
}

#[cfg(test)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend, buffer::Buffer, layout::Rect};
    use storyforge_core::{
        Ability, CharacterAggregate, CharacterSheetDefinition, CombatActor, CombatCondition,
        CombatTarget, ConditionDefinition, ContentId, CreationStage, DiceGroup, DiceRoll,
        DiceRollRequest, DuelHostileSpellAction, EquipmentSlot, ExhaustionPenalty,
        ExhaustionPenaltyEffect, ExhaustionRules, GameEvent, GameState, HostileSpellCast,
        HostileSpellcastingSave, Inventory, InventoryItemRules, InventoryRules, ItemDefinition,
        ItemKind, ItemQuality, RollMode, RolledDie, RuleFormula, RulesetCatalog,
        SpellEffectApplication,
    };

    use super::{
        DerivedCharacter, SHEET_CANVAS_HEIGHT, armor_class_badge, combat_event_line,
        combat_player_role_label, crafting_duration_line, crafting_outcome_lines,
        creation_option_status, footer_spell_slots, game_event_line, inventory_lines,
        keep_selected_line_visible, render_crafting_actions, render_crafting_preview,
        render_sheet_canvas, selected_action_line, spell_condition_event_line,
    };
    use crate::app::{App, Focus, Screen};
    use crate::theme::Theme;

    #[test]
    fn opponent_health_display_hides_exact_hit_points_until_sensed() {
        assert_eq!(super::opponent_hp_bar(7, 12), "HP [########......]");
        let reading = GameEvent::CombatHitPointsSensed { hit_points: 7 };
        assert_eq!(game_event_line(&reading, &[]), "Hit point reading: 7 HP");
    }

    #[test]
    fn accessibility_layout_snapshots() {
        use crate::accessibility::{AccessibilitySettings, BorderMode, ColorMode};

        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let pack = root.join("../../campaigns/arc-demo");
        let snapshot_dir = root.join("tests/snapshots");
        let cases = [
            (
                "compact-unicode",
                80,
                24,
                BorderMode::Unicode,
                ColorMode::TrueColor,
                false,
            ),
            (
                "compact-ascii",
                80,
                24,
                BorderMode::Ascii,
                ColorMode::NoColor,
                false,
            ),
            (
                "standard-color",
                120,
                36,
                BorderMode::Unicode,
                ColorMode::TrueColor,
                false,
            ),
            (
                "standard-no-color",
                120,
                36,
                BorderMode::Unicode,
                ColorMode::NoColor,
                false,
            ),
            (
                "reduced-motion",
                120,
                36,
                BorderMode::Unicode,
                ColorMode::Ansi16,
                true,
            ),
            (
                "too-small",
                40,
                12,
                BorderMode::Ascii,
                ColorMode::NoColor,
                true,
            ),
        ];
        for (name, width, height, border_mode, color_mode, reduced_motion) in cases {
            let mut app = App::load_new_pack(&pack).expect("load public fixture");
            app.screen = Screen::Story;
            app.settings = AccessibilitySettings {
                color_mode,
                border_mode,
                reduced_motion,
                ..AccessibilitySettings::default()
            };
            if reduced_motion {
                app.art_frame = Some(2);
            }
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal.draw(|frame| super::render(frame, &app)).unwrap();
            let buffer = terminal.backend().buffer();
            if border_mode == BorderMode::Ascii {
                assert!(buffer.content.iter().all(|cell| cell.symbol().is_ascii()));
            }
            if color_mode == ColorMode::NoColor {
                assert!(buffer.content.iter().all(|cell| {
                    cell.fg == ratatui::style::Color::Reset
                        && cell.bg == ratatui::style::Color::Reset
                }));
            }
            let rendered = (0..height)
                .map(|row| {
                    (0..width)
                        .map(|column| buffer[(column, row)].symbol())
                        .collect::<String>()
                        .trim_end()
                        .to_owned()
                })
                .collect::<Vec<_>>()
                .join("\n");
            let snapshot = snapshot_dir.join(format!("{name}.txt"));
            if std::env::var_os("UPDATE_STORYFORGE_SNAPSHOTS").is_some() {
                std::fs::create_dir_all(&snapshot_dir).unwrap();
                std::fs::write(&snapshot, format!("{rendered}\n")).unwrap();
            }
            let expected = std::fs::read_to_string(&snapshot).expect("read reviewed snapshot");
            assert_eq!(rendered, expected.trim_end_matches(['\r', '\n']), "{name}");
        }
    }

    #[test]
    fn content_preferences_use_authored_alternatives() {
        use crate::accessibility::ContentPreference;

        let pack =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/arc-demo");
        let mut app = App::load_new_pack(&pack).unwrap();
        let mut scene = app.active_scene().unwrap().clone();
        let tag = ContentId::new("test.tag.fear").unwrap();
        scene.content_tags = vec![tag.clone()];
        scene.reduced_body = Some(vec!["A quiet alternative.".into()]);
        scene.skip_choice = Some("train".into());
        let original = app.scene_body(&scene);
        app.settings
            .content
            .insert(tag.to_string(), ContentPreference::Reduce);
        assert_eq!(app.scene_body(&scene), "A quiet alternative.");
        app.settings
            .content
            .insert(tag.to_string(), ContentPreference::Skip);
        assert!(app.scene_body(&scene).contains("skip action"));
        scene.skip_choice = None;
        scene.reduced_body = None;
        assert_eq!(app.scene_body(&scene), original);
    }

    #[test]
    fn quest_clock_and_remaining_time_use_world_days() {
        assert_eq!(
            super::quest_clock_display(1_440 + 18 * 60),
            "Day 2 at 18:00"
        );
        assert_eq!(
            super::quest_time_remaining(1_440 + 4 * 60 + 1),
            "1 day, 4 hours, 1 minute"
        );
        assert_eq!(super::quest_time_remaining(0), "0 minutes");
    }

    #[test]
    fn selected_action_remains_visible_when_panel_content_overflows() {
        assert_eq!(keep_selected_line_visible(0, 7, 4, 8), 4);
        assert_eq!(keep_selected_line_visible(4, 7, 4, 8), 4);
        assert_eq!(keep_selected_line_visible(4, 1, 4, 8), 1);
        assert_eq!(keep_selected_line_visible(4, 5, 4, 8), 4);
    }

    #[test]
    fn exhaustion_four_displays_the_halved_maximum_hit_points() {
        let rules = ExhaustionRules {
            maximum_level: 6,
            death_level: 6,
            long_rest_recovery_levels: 1,
            long_rest_requires_food_and_drink: true,
            penalties: vec![ExhaustionPenalty {
                minimum_level: 4,
                effect: ExhaustionPenaltyEffect::HalveMaximumHitPoints,
            }],
        };

        let hit_points = super::current_hit_points(
            &std::collections::BTreeMap::new(),
            123,
            Some(70),
            Some(&rules),
            4,
        );

        assert_eq!(hit_points, (61, 61));
    }

    #[test]
    fn combat_role_label_uses_the_ruleset_class_title() {
        let fighter_id = ContentId::new("test.class.fighter").unwrap();
        let mut character = CharacterAggregate::new(
            ContentId::new("test.ruleset").unwrap(),
            "test-fingerprint".to_owned(),
        );
        character.classes.push(storyforge_core::ClassLevel {
            class_id: fighter_id.clone(),
            level: 5,
            hit_die: 10,
        });
        let mut catalog = RulesetCatalog::default();
        catalog.classes.push(storyforge_core::ClassDefinition {
            id: fighter_id,
            title: "Fighter".to_owned(),
            hit_die: 10,
            hit_point_ability: None,
            prerequisites: Vec::new(),
            multiclass_prerequisites: Vec::new(),
        });

        assert_eq!(
            combat_player_role_label(Some(&character), Some(&catalog)),
            "PLAYER // FIGHTER"
        );
        assert_eq!(combat_player_role_label(None, None), "PLAYER // CASTER");
        character.classes.push(storyforge_core::ClassLevel {
            class_id: ContentId::new("test.class.wizard").unwrap(),
            level: 1,
            hit_die: 6,
        });
        assert_eq!(
            combat_player_role_label(Some(&character), Some(&catalog)),
            "PLAYER // MULTICLASS"
        );
    }

    #[test]
    fn selected_creation_option_is_kept_visible_when_the_list_overflows() {
        let app = App {
            screen: Screen::Creation,
            ..App::default()
        };
        let content = (1..=26)
            .map(|option| {
                if option == 26 {
                    format!("> {option}. Episkey")
                } else {
                    format!("  {option}. Spell")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");

        let selected_line = selected_action_line(&app, &content, true).unwrap();
        assert_eq!(selected_line, 25);

        let viewport_height = 9;
        let max_scroll = u16::try_from(content.lines().count() - viewport_height).unwrap();
        let scroll = keep_selected_line_visible(
            0,
            u16::try_from(selected_line).unwrap(),
            u16::try_from(viewport_height).unwrap(),
            max_scroll,
        );

        assert_eq!(scroll, 17);
        assert_eq!(selected_action_line(&app, &content, false), None);
    }

    #[test]
    fn spell_condition_log_uses_ruleset_title_and_round_duration() {
        let condition_id = ContentId::new("ww.condition.slug-vomiting").unwrap();
        let definitions = [ConditionDefinition {
            id: condition_id.clone(),
            title: "Slug-vomiting".to_owned(),
            description: String::new(),
            prevents_actions: false,
            prevents_hostile_actions: false,
            ends_when_harmed_by_player: false,
            attack_rolls_against: None,
            attack_rolls_by: None,
            auto_fail_saves: Vec::new(),
            disadvantage_on_saves: Vec::new(),
            saving_throw_damage_adjustment: None,
            tags: Vec::new(),
            saving_throw_advantage_against: Vec::new(),
            sustained_action: None,
            movement_restriction: None,
            armor_class_modifier: None,
            saving_throw_modifiers: std::collections::BTreeMap::new(),
            movement_trigger: None,
            action_escape_ability: None,
            stabilization_check: None,
        }];
        let current = vec![CombatCondition {
            appearance_description: None,
            target: CombatTarget::Enemy,
            condition: condition_id.clone(),
            source_spell: None,
            source_spell_level: None,
            concentration_slot_level: None,
            rounds_remaining: 1,
            ends_on_save: None,
            save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        }];
        let applications = [SpellEffectApplication::ConditionsChanged {
            target: CombatTarget::Enemy,
            condition: condition_id,
            source_spell: None,
            source_spell_level: None,
            previous: Vec::new(),
            current,
            temporary_exhaustion: None,
        }];

        assert_eq!(
            spell_condition_event_line(&applications, &definitions).as_deref(),
            Some("Opponent gained Slug-vomiting (1 round)")
        );
    }

    #[test]
    fn combat_log_describes_movement_spent_dancing_in_place() {
        let line = combat_event_line(&GameEvent::CombatMoved {
            actor: CombatActor::Enemy,
            previous_distance_feet: 60,
            current_distance_feet: 60,
            movement_spent_feet: Some(30),
        });

        assert_eq!(line, "Opponent spent 30 ft dancing in place.");
    }

    #[test]
    fn combat_log_describes_a_spell_attack_stopped_by_a_ward() {
        let line = game_event_line(
            &GameEvent::CombatHostileSpellCast(Box::new(HostileSpellCast {
                action: DuelHostileSpellAction {
                    spell: ContentId::new("ww.spell.expelliarmus").unwrap(),
                    cast_level: 1,
                    caster_level: 3,
                    save_dc: 12,
                    spell_attack_bonus: Some(4),
                    spellcasting_ability_modifier: Some(2),
                    directly_targeted: vec![CombatTarget::Player],
                    area_targets: Vec::new(),
                },
                casting_save: None,
                applications: vec![SpellEffectApplication::SpellAttackWardPrevented {
                    target: CombatTarget::Player,
                    condition: ContentId::new("ww.condition.protego").unwrap(),
                    spell_level: 1,
                    proficiency_bonus: 2,
                }],
                condition_resistance: None,
            })),
            &[],
        );

        assert_eq!(
            line,
            "Spell ward stopped opponent's ww.spell.expelliarmus (level 1; threshold 1)"
        );
    }

    #[test]
    fn combat_log_reports_a_cantis_spellcasting_failure() {
        let line = game_event_line(
            &GameEvent::CombatHostileSpellCast(Box::new(HostileSpellCast {
                action: DuelHostileSpellAction {
                    spell: ContentId::new("ww.spell.expelliarmus").unwrap(),
                    cast_level: 1,
                    caster_level: 3,
                    save_dc: 12,
                    spell_attack_bonus: Some(4),
                    spellcasting_ability_modifier: Some(2),
                    directly_targeted: vec![CombatTarget::Player],
                    area_targets: Vec::new(),
                },
                casting_save: Some(HostileSpellcastingSave {
                    condition: ContentId::new("ww.condition.cantis").unwrap(),
                    ability: Ability::Intelligence,
                    roll: DiceRoll {
                        request: DiceRollRequest {
                            label: "Cantis Intelligence save".to_owned(),
                            dice: vec![DiceGroup {
                                count: 1,
                                sides: 20,
                            }],
                            modifier: 0,
                            mode: RollMode::Normal,
                            drop_lowest: 0,
                            drop_highest: 0,
                            d20_floor: None,
                        },
                        dice: vec![RolledDie {
                            sides: 20,
                            value: 3,
                            kept: true,
                        }],
                        total: 3,
                    },
                    dc: 14,
                    penalty_condition: None,
                    penalty_roll: None,
                    success: false,
                }),
                applications: Vec::new(),
                condition_resistance: None,
            })),
            &[],
        );

        assert_eq!(
            line,
            "Opponent failed the INT save to cast a verbal spell; spell wasted"
        );
    }

    #[test]
    fn combat_log_describes_boss_condition_clearing() {
        let line = combat_event_line(&GameEvent::CombatBossConditionCleared {
            phase: ContentId::new("test.boss.clear").unwrap(),
            condition: ContentId::new("test.condition.poisoned").unwrap(),
        });
        assert_eq!(
            line,
            "Phase test.boss.clear cleared test.condition.poisoned from the opponent"
        );
    }

    #[test]
    fn combat_log_describes_action_removing_a_condition() {
        let line = combat_event_line(&GameEvent::CombatConditionRemovedByAction {
            target: CombatTarget::Enemy,
            condition: ContentId::new("ww.condition.obscuro").unwrap(),
            condition_title: "Obscuro Blindfold".to_owned(),
            previous_conditions: Vec::new(),
            remaining_conditions: Vec::new(),
        });

        assert_eq!(
            line,
            "Opponent spent its action to remove Obscuro Blindfold"
        );

        let player_line = combat_event_line(&GameEvent::CombatConditionRemovedByAction {
            target: CombatTarget::Player,
            condition: ContentId::new("ww.condition.obscuro").unwrap(),
            condition_title: "Obscuro Blindfold".to_owned(),
            previous_conditions: Vec::new(),
            remaining_conditions: Vec::new(),
        });
        assert_eq!(
            player_line,
            "You spent your action to remove Obscuro Blindfold"
        );
    }

    #[test]
    fn footer_spell_slots_use_ruleset_derived_remaining_values() {
        let mut derived = DerivedCharacter::default();
        derived.spell_slots.insert(
            1,
            storyforge_core::CharacterResource {
                current: 0,
                maximum: 2,
            },
        );
        derived.spell_slots.insert(
            2,
            storyforge_core::CharacterResource {
                current: 0,
                maximum: 1,
            },
        );

        assert_eq!(
            footer_spell_slots(Some(&derived), None),
            vec![(1, 0, 2), (2, 0, 1)]
        );
    }

    #[test]
    fn selected_trait_exposes_its_selection_order() {
        let mut app = App::default();
        let trait_id = ContentId::new("academy.trait.brave").expect("valid test ID");
        app.creation.stage = CreationStage::Traits;
        app.creation.draft.traits.push(trait_id.clone());

        let status = creation_option_status(&app, 0, &trait_id, 0, 0);

        assert_eq!(status, " [selected 1/2]");
    }

    #[test]
    fn crafting_screen_explains_when_no_recipe_is_known() {
        let app = App::default();

        assert!(render_crafting_actions(&app).contains("No recipes have been learned"));
        assert!(render_crafting_preview(&app).contains("No known recipes are available"));
    }

    #[test]
    fn crafting_preview_explains_the_no_check_standard_result() {
        let preview = storyforge_core::CraftingPreview {
            recipe: storyforge_core::ContentId::new("test.recipe.no-check")
                .expect("test recipe ID is valid"),
            check: None,
            check_modifier: None,
            ingredients: Vec::new(),
            duration_minutes: 0,
            current_minute: Some(0),
            completion_minute: Some(0),
            due_schedules: Vec::new(),
            blocked_reason: None,
            ingredient_quality: None,
            quality_outcome: None,
        };

        assert_eq!(
            crafting_outcome_lines(&App::default(), &preview),
            [
                "Check: None (crafting uses no roll).".to_owned(),
                "Result: standard outcome.".to_owned(),
            ]
        );
        assert_eq!(crafting_duration_line(0), "Duration: Instant");
    }

    #[test]
    fn crafting_preview_explains_the_assessed_quality_matrix_result() {
        let preview = storyforge_core::CraftingPreview {
            recipe: storyforge_core::ContentId::new("test.recipe.potion")
                .expect("test recipe ID is valid"),
            check: None,
            check_modifier: None,
            ingredients: Vec::new(),
            duration_minutes: 0,
            current_minute: None,
            completion_minute: None,
            due_schedules: Vec::new(),
            blocked_reason: None,
            ingredient_quality: Some(storyforge_core::IngredientQuality::Superior),
            quality_outcome: Some(storyforge_core::CraftOutcome::Exceptional),
        };

        assert_eq!(
            crafting_outcome_lines(&App::default(), &preview),
            [
                "Input grade: Superior (DM-assessed).".to_owned(),
                "Result: Exceptional (quality matrix; no roll).".to_owned(),
            ]
        );
    }

    #[test]
    fn cipher_screen_shows_saved_text_and_scroll_controls() {
        let mut state = GameState::new(ContentId::new("test.scene").unwrap());
        let cipher: storyforge_core::WrittenCipher = ron::from_str(
            r#"(id: 1, title: "Gate note", ciphertext: "Encoded", difficulty: 15, plaintext: "Meet at dusk")"#,
        ).unwrap();
        state.ciphers.insert(cipher.id, cipher);
        let app = App {
            engine: storyforge_core::GameEngine::new(state, 0),
            screen: Screen::Ciphers,
            ..App::default()
        };
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|frame| super::render(frame, &app)).unwrap();
        let buffer = terminal.backend().buffer();
        let rendered = (0..buffer.area.height)
            .map(|row| {
                (0..buffer.area.width)
                    .map(|column| buffer[(column, row)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(rendered.contains("Gate note"), "{rendered}");
        assert!(rendered.contains("Decipher DC: 15"), "{rendered}");
        assert!(rendered.contains("Original: Meet at dusk"), "{rendered}");
        assert!(rendered.contains("scroll details"), "{rendered}");
    }

    #[test]
    fn inventory_screen_renders_its_empty_state_and_controls() {
        let app = App {
            screen: Screen::Inventory,
            ..App::default()
        };
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).expect("test terminal should build");

        terminal
            .draw(|frame| super::render(frame, &app))
            .expect("inventory frame should render");
        let buffer = terminal.backend().buffer();
        let area = buffer.area;
        let rendered = (0..area.height)
            .map(|row| {
                (0..area.width)
                    .map(|column| buffer[(column, row)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        assert!(rendered.contains("Starting Kit & Inventory"));
        assert!(rendered.contains("No starting or carried items."));
        assert!(rendered.contains("Enter"));
        assert!(rendered.contains("unattune"));
    }

    #[test]
    fn shop_screen_renders_location_empty_state_and_controls() {
        let app = App {
            screen: Screen::Shop,
            ..App::default()
        };
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).expect("test terminal should build");

        terminal
            .draw(|frame| super::render(frame, &app))
            .expect("shop frame should render");
        let buffer = terminal.backend().buffer();
        let area = buffer.area;
        let rendered = (0..area.height)
            .map(|row| {
                (0..area.width)
                    .map(|column| buffer[(column, row)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        assert!(rendered.contains("Shop - Buy"));
        assert!(rendered.contains("World location is unavailable."));
        assert!(rendered.contains("Tab"));
        assert!(rendered.contains("trade"));
    }

    #[test]
    fn spellbook_screen_renders_empty_state_and_navigation_controls() {
        let app = App {
            screen: Screen::Spellbook,
            ..App::default()
        };
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).expect("test terminal should build");

        terminal
            .draw(|frame| super::render(frame, &app))
            .expect("spellbook frame should render");
        let buffer = terminal.backend().buffer();
        let area = buffer.area;
        let rendered = (0..area.height)
            .map(|row| {
                (0..area.width)
                    .map(|column| buffer[(column, row)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        assert!(rendered.contains("Known Spells"));
        assert!(rendered.contains("Create a character"));
        assert!(rendered.contains("select"));
        assert!(rendered.contains("return"));
        assert!(!rendered.contains("prepare/unprepare"));
    }

    #[test]
    fn level_up_screen_shows_why_progression_is_unavailable() {
        let app = App {
            screen: Screen::LevelUp,
            level_up_message: Some("Level 3 adds a Metamagic choice.".to_owned()),
            ..App::default()
        };
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).expect("test terminal should build");

        terminal
            .draw(|frame| super::render(frame, &app))
            .expect("level-up frame should render");
        let buffer = terminal.backend().buffer();
        let area = buffer.area;
        let rendered = (0..area.height)
            .map(|row| {
                (0..area.width)
                    .map(|column| buffer[(column, row)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        assert!(rendered.contains("Level-up Unavailable"));
        assert!(rendered.contains("Metamagic"));
        assert!(rendered.contains("Esc"));
    }

    #[test]
    fn armor_class_badge_should_emphasize_the_shield_and_value() {
        let badge = armor_class_badge(17);

        assert!(badge[1].contains("⛨ AC"));
        assert!(badge[2].contains("17"));
        assert_eq!(badge[0].chars().count(), badge[3].chars().count());
    }

    #[test]
    fn equipment_panel_should_resolve_item_names_and_quantities() {
        let parchment = ContentId::new("academy.item.parchment").expect("valid test ID");
        let quill = ContentId::new("academy.item.quill").expect("valid test ID");
        let catalog = RulesetCatalog {
            items: vec![
                ItemDefinition {
                    id: parchment.clone(),
                    title: "Parchment Roll".to_owned(),
                    kind: ItemKind::Equipment,
                    description: String::new(),
                    tags: std::collections::BTreeSet::new(),
                    modifiers: std::collections::BTreeMap::new(),
                    use_effects: std::collections::BTreeMap::new(),
                    inventory: None,
                    armor_proficiency: None,
                    armor_strength_requirement: None,
                    equipped_skill_disadvantage: None,
                    weapon_profile: None,
                },
                ItemDefinition {
                    id: quill.clone(),
                    title: "Quill".to_owned(),
                    kind: ItemKind::Tool,
                    description: String::new(),
                    tags: std::collections::BTreeSet::new(),
                    modifiers: std::collections::BTreeMap::new(),
                    use_effects: std::collections::BTreeMap::new(),
                    inventory: None,
                    armor_proficiency: None,
                    armor_strength_requirement: None,
                    equipped_skill_disadvantage: None,
                    weapon_profile: None,
                },
            ],
            ..RulesetCatalog::default()
        };

        let lines = inventory_lines(&[parchment.clone(), quill, parchment], &catalog);

        assert_eq!(lines, ["  - 2 × Parchment Roll", "  - Quill"]);
    }

    #[test]
    fn configured_sheet_shows_carried_and_equipped_runtime_items() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/dnd-5e-2014-srd");
        let ruleset = storyforge_content::load_ruleset(&root).unwrap();
        let rules = ruleset.inventory_rules().unwrap();
        let mut character =
            CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
        character
            .inventory
            .push(ContentId::new("srd2014.item.spellbook").unwrap());
        let mut state = GameState::new(ContentId::new("test.scene.start").unwrap());
        state.inventory = Inventory::new(8);
        state.money = storyforge_core::Money::new(15).unwrap();
        state
            .inventory
            .add_stack(ContentId::new("core.item.rations").unwrap(), 2, &rules)
            .unwrap();
        let armor = state
            .inventory
            .add_unique_item(
                ContentId::new("srd2014.item.leather-armor").unwrap(),
                None,
                ItemQuality::Standard,
                Some("Fitted Armor".to_owned()),
                &rules,
            )
            .unwrap();
        state
            .equipment
            .equip(&state.inventory, armor, &rules)
            .unwrap();
        let field = ruleset
            .sheet
            .sections
            .iter()
            .flat_map(|section| &section.fields)
            .find(|field| field.kind == storyforge_core::SheetFieldKind::Inventory)
            .unwrap();
        let lines = super::dynamic_field_lines(
            field,
            &character,
            &DerivedCharacter::default(),
            &ruleset.catalog,
            &state,
        );
        assert!(lines.contains(&"  - Spellbook".to_owned()));
        assert!(lines.contains(&"  Wallet: 15 base units".to_owned()));
        assert!(lines.contains(&"  - 2 × Rations".to_owned()));
        assert!(lines.contains(&"  - Fitted Armor (equipped: Robe)".to_owned()));
        state.equipment.unequip(armor).unwrap();
        let lines = super::character_inventory_lines(&character, &state, &ruleset.catalog);
        assert!(lines.contains(&"  - Fitted Armor".to_owned()));
        assert!(!lines.iter().any(|line| line.contains("equipped:")));
        let sword = ContentId::new("srd2014.item.shortsword").unwrap();
        let first = state
            .inventory
            .add_unique_item(sword.clone(), None, ItemQuality::Standard, None, &rules)
            .unwrap();
        let second = state
            .inventory
            .add_unique_item(sword, None, ItemQuality::Standard, None, &rules)
            .unwrap();
        state
            .equipment
            .equip(&state.inventory, first, &rules)
            .unwrap();
        state
            .equipment
            .equip_offhand_with_character(&state.inventory, second, &rules, None)
            .unwrap();
        let lines = super::character_inventory_lines(&character, &state, &ruleset.catalog);
        assert!(lines.contains(&"  - Shortsword (equipped: Weapon)".to_owned()));
        assert!(lines.contains(&"  - Shortsword (equipped: Off hand)".to_owned()));
        state.money = storyforge_core::Money::new(4).unwrap();
        let saved = ron::ser::to_string(&state).unwrap();
        let resumed: GameState = ron::from_str(&saved).unwrap();
        let lines = super::dynamic_field_lines(
            field,
            &character,
            &DerivedCharacter::default(),
            &ruleset.catalog,
            &resumed,
        );
        assert!(lines.contains(&"  Wallet: 4 base units".to_owned()));
    }

    #[test]
    fn character_sheet_should_include_equipped_item_modifiers() {
        let item_id = ContentId::new("test.item.protective-wand").expect("valid item ID");
        let armor_class = ContentId::new("core.derived.armor_class").expect("valid derived ID");
        let profile = InventoryItemRules {
            slot_cost: 1,
            stack_limit: None,
            quest_item: false,
            equipment_slot: Some(EquipmentSlot::Wand),
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: std::collections::BTreeSet::new(),
        };
        let mut modifiers = std::collections::BTreeMap::new();
        modifiers.insert(armor_class, vec![RuleFormula::Constant(2)]);
        let catalog = RulesetCatalog {
            items: vec![ItemDefinition {
                id: item_id.clone(),
                title: "Protective Wand".to_owned(),
                kind: ItemKind::Equipment,
                description: String::new(),
                tags: std::collections::BTreeSet::new(),
                modifiers,
                use_effects: std::collections::BTreeMap::new(),
                inventory: Some(profile.clone()),
                armor_proficiency: None,
                armor_strength_requirement: None,
                equipped_skill_disadvantage: None,
                weapon_profile: None,
            }],
            ..RulesetCatalog::default()
        };
        let mut character = CharacterAggregate::new(
            ContentId::new("test.ruleset").expect("valid ruleset ID"),
            "test-fingerprint".to_owned(),
        );
        character.abilities.insert(
            ContentId::new("core.ability.dexterity").expect("valid ability ID"),
            14,
        );
        let mut inventory_rules = InventoryRules::new();
        inventory_rules
            .insert(item_id.clone(), profile)
            .expect("item profile is valid");
        let mut state = GameState::new(ContentId::new("test.scene.start").expect("valid scene ID"));
        state.inventory = Inventory::new(2);
        let instance = state
            .inventory
            .add_unique_item(item_id, None, ItemQuality::Standard, None, &inventory_rules)
            .expect("wand fits");
        state
            .equipment
            .equip(&state.inventory, instance, &inventory_rules)
            .expect("wand equips");

        let mut canvas = Buffer::empty(Rect::new(0, 0, 80, SHEET_CANVAS_HEIGHT));
        render_sheet_canvas(
            &mut canvas,
            80,
            &character,
            &CharacterSheetDefinition {
                title: "Test Sheet".to_owned(),
                sections: Vec::new(),
            },
            &catalog,
            &state,
            Theme::default(),
        );
        let rendered = canvas
            .content
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect::<String>();

        assert!(rendered.contains("14"));
    }

    #[test]
    fn configured_languages_field_shows_typed_language_proficiencies() {
        let ruleset_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../campaigns/academy-demo/ruleset");
        let ruleset = storyforge_content::load_ruleset(&ruleset_path)
            .expect("the Academy W&W ruleset should load");
        let mut character =
            CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
        let feat = ruleset
            .catalog
            .options
            .iter()
            .find(|option| option.id.as_str() == "ww.feat.goblin-cunning")
            .expect("the House feat choice should define Goblin Cunning");
        storyforge_core::apply_option(&mut character, feat, &ruleset.catalog)
            .expect("the feat should grant its typed proficiency");
        let state = GameState::new(ContentId::new("test.scene.start").unwrap());
        let mut canvas = Buffer::empty(Rect::new(0, 0, 80, SHEET_CANVAS_HEIGHT));
        render_sheet_canvas(
            &mut canvas,
            80,
            &character,
            &ruleset.sheet,
            &ruleset.catalog,
            &state,
            Theme::default(),
        );
        let rendered = canvas
            .content
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect::<String>();

        assert!(rendered.contains("Languages"));
        let language_panel = rendered
            .split("Languages:")
            .nth(1)
            .and_then(|content| content.split("Spell Slots").next())
            .expect("the configured language panel should render");
        assert!(language_panel.contains("Gobbledegook"));
        assert!(!language_panel.contains("Goblin Cunning"));
        assert_eq!(
            super::proficiency_title(
                storyforge_core::ProficiencyDomain::Language,
                &ContentId::new("ww.language.parseltongue").unwrap(),
                &ruleset.catalog,
            ),
            "Parseltongue"
        );
    }

    #[test]
    fn character_sheet_shows_typed_tool_proficiencies_by_catalog_name() {
        let ruleset_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../campaigns/academy-demo/ruleset");
        let ruleset = storyforge_content::load_ruleset(&ruleset_path)
            .expect("the Academy W&W ruleset should load");
        let mut character =
            CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
        let potioneer = ruleset
            .catalog
            .options
            .iter()
            .find(|option| option.id.as_str() == "ww.background.potioneer")
            .expect("the W&W background should define Potioneer");
        storyforge_core::apply_option(&mut character, potioneer, &ruleset.catalog)
            .expect("Potioneer should grant its typed tool proficiency");
        let state = GameState::new(ContentId::new("test.scene.start").unwrap());
        let mut canvas = Buffer::empty(Rect::new(0, 0, 80, SHEET_CANVAS_HEIGHT));
        render_sheet_canvas(
            &mut canvas,
            80,
            &character,
            &ruleset.sheet,
            &ruleset.catalog,
            &state,
            Theme::default(),
        );
        let rendered = canvas
            .content
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect::<String>();

        let field = ruleset
            .sheet
            .sections
            .iter()
            .flat_map(|section| &section.fields)
            .find(|field| field.kind == storyforge_core::SheetFieldKind::ToolProficiencies)
            .expect("the configured sheet should expose tool proficiencies");
        let derived = storyforge_core::derive_character(&character, &ruleset.catalog).unwrap();
        let lines =
            super::dynamic_field_lines(field, &character, &derived, &ruleset.catalog, &state);
        assert!(lines.iter().any(|line| line.contains("Potioneer's Kit")));
        assert!(rendered.contains("Tool Proficiencies"));
        assert!(rendered.contains("Potioneer's Kit"));
        assert!(!rendered.contains("ww.item.potioneers-kit"));
    }

    #[test]
    fn character_sheet_shows_ruleset_named_world_conditions_and_duration() {
        let ruleset_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../campaigns/academy-demo/ruleset");
        let ruleset = storyforge_content::load_ruleset(&ruleset_path)
            .expect("the Academy W&W ruleset should load");
        let condition = ruleset
            .catalog
            .conditions
            .iter()
            .find(|definition| definition.stabilization_check.is_some())
            .expect("the ruleset should define its Ferula stabilization condition");
        let character =
            CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
        let mut state = GameState::new(ContentId::new("test.scene.start").unwrap());
        let mut world = storyforge_core::WorldState::new(
            ContentId::new("test.location.start").unwrap(),
            true,
            Vec::new(),
        );
        world.timed_conditions.push(CombatCondition {
            appearance_description: None,
            target: CombatTarget::Player,
            condition: condition.id.clone(),
            source_spell: Some(ContentId::new("ww.spell.ferula").unwrap()),
            source_spell_level: Some(1),
            concentration_slot_level: None,
            rounds_remaining: 100,
            ends_on_save: None,
            save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        });
        state.world = Some(world);

        let mut canvas = Buffer::empty(Rect::new(0, 0, 80, SHEET_CANVAS_HEIGHT));
        render_sheet_canvas(
            &mut canvas,
            80,
            &character,
            &ruleset.sheet,
            &ruleset.catalog,
            &state,
            Theme::default(),
        );
        let rendered = canvas
            .content
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect::<String>();

        assert!(rendered.contains(&condition.title));
        assert!(rendered.contains("100 rounds"));
    }

    #[test]
    fn world_condition_menu_uses_catalog_title_and_marks_the_selection() {
        let pack =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let campaign = storyforge_content::load_campaign(&pack)
            .expect("the Academy campaign and W&W catalog should load");
        let condition = campaign
            .ruleset
            .catalog
            .conditions
            .iter()
            .find(|definition| definition.id.as_str() == "ww.condition.novum-spirare")
            .expect("the W&W catalog should define Novum Spirare");
        let title = condition.title.clone();
        let mut world = storyforge_core::WorldState::new(
            campaign.world.locations[0].id.clone(),
            campaign.world.locations[0].can_rest,
            Vec::new(),
        );
        world.timed_conditions.push(CombatCondition {
            appearance_description: None,
            target: CombatTarget::Player,
            condition: condition.id.clone(),
            source_spell: Some(ContentId::new("ww.spell.novum-spirare").unwrap()),
            source_spell_level: Some(3),
            concentration_slot_level: None,
            rounds_remaining: 14_400,
            ends_on_save: None,
            save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        });
        let mut state = GameState::new(campaign.manifest.entry_scene.clone());
        state.world = Some(world);
        let app = App {
            engine: storyforge_core::GameEngine::new_with_ruleset(
                state,
                42,
                InventoryRules::default(),
                campaign.ruleset.catalog.clone(),
            ),
            campaign: Some(campaign),
            screen: Screen::WorldConditions,
            focus: Focus::Actions,
            ..App::default()
        };

        let actions = super::render_world_conditions_actions(&app);

        assert!(actions.contains(&format!("Dismiss {title} with an action")));
        assert!(actions.contains("[Enter] Dismiss"));
        assert_eq!(super::selected_action_line(&app, &actions, true), Some(1));
    }
}
