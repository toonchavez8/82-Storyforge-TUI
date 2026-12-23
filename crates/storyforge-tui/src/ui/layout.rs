//! Layout rendering and presentation.

use super::{
    Alignment, App, BAR_HEIGHT, Block, BorderType, Borders, Constraint, DerivedCharacter,
    Direction, Focus, Frame, Layout, LayoutMode, Line, List, ListItem, ListState, MIN_BODY_HEIGHT,
    Paragraph, PlayerCharacter, Rect, Screen, Scrollbar, ScrollbarOrientation, ScrollbarState,
    Span, SpellPreparation, StartMenuPage, Style, Text, Theme, Wrap, character_split,
    current_hit_points, derive_character_in_state, derived_value, inventory_split, mode_for,
    render_actions_panel, render_character_panel, render_character_sidebar,
    render_creation_details_panel, render_detail_grid, render_focused_screen,
    render_inventory_panel, render_log_panel, render_quest_panel, render_story_panel,
};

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
pub(super) fn render_size_warning(frame: &mut Frame, theme: Theme) {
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
pub(super) fn render_start_menu(frame: &mut Frame, app: &App) {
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
pub(super) fn render_compact(frame: &mut Frame, app: &App) {
    let area = frame.area();

    let [header_area, body_area, footer_area] = vertical_main_layout(area);

    render_header(frame, header_area, app);
    render_compact_body(frame, body_area, app);
    render_footer(frame, footer_area, app);
}

/// Standard layout for full-size terminals: header, body split into a story
/// panel and a four-column detail panel, and footer.
pub(super) fn render_standard(frame: &mut Frame, app: &App) {
    let area = frame.area();

    let [header_area, body_area, footer_area] = vertical_main_layout(area);

    render_header(frame, header_area, app);
    render_standard_body(frame, body_area, app);
    render_footer(frame, footer_area, app);
}

/// Renders the animated reveal followed by the retained, scrollable roll log.
pub(super) fn render_dice_tray(frame: &mut Frame, area: Rect, app: &App) {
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
pub(super) fn animated_dice_lines(roll: &storyforge_core::DiceRoll, phase: u8) -> Vec<String> {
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
pub(super) fn creation_summary(app: &App, id: &storyforge_core::ContentId) -> String {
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
pub(super) fn vertical_main_layout(area: Rect) -> [Rect; 3] {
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
pub(super) fn render_header(frame: &mut Frame, area: Rect, app: &App) {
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
pub(super) fn render_footer(frame: &mut Frame, area: Rect, app: &App) {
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

pub(super) fn render_character_footer(app: &App, theme: Theme) -> Vec<Span<'static>> {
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

pub(super) fn derived_player(app: &App) -> Option<DerivedCharacter> {
    let state = app.engine.state();
    let character = state.character.as_ref()?;
    let campaign = app.campaign.as_ref()?;
    derive_character_in_state(character, &campaign.ruleset.catalog, state).ok()
}

/// Prefers ruleset-derived slots, falling back to the legacy character shape.
pub(super) fn footer_spell_slots(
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

pub(super) fn render_spellbook_footer_controls(spans: &mut Vec<Span>, app: &App, theme: Theme) {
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

pub(super) fn render_level_up_footer_controls(spans: &mut Vec<Span>, app: &App, theme: Theme) {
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
pub(super) fn render_compact_body(frame: &mut Frame, area: Rect, app: &App) {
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
pub(super) fn render_standard_body(frame: &mut Frame, area: Rect, app: &App) {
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

/// Renders one compact tab based on the current selection.
pub(super) fn render_selected_tab(frame: &mut Frame, area: Rect, app: &App) {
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
pub(super) fn render_pane(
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
pub(super) fn render_pane_with_selected_line(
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
pub(super) struct PaneRenderOptions {
    pub(super) theme: Theme,
    pub(super) focused: bool,
    pub(super) scroll_offset: u16,
    pub(super) selected_line: Option<usize>,
}

/// Counts how many lines `text` occupies after wrapping to `width`.
///
/// Styled spans are flattened to their plain text before wrapping so the count
/// matches the wrapped rendering as closely as possible. Each explicit newline
/// starts a new line, and long lines are further wrapped using `textwrap`.
pub(super) fn wrapped_line_count(text: &Text, width: u16) -> u16 {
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
pub(super) fn wrapped_line_count_at_width(line: &Line, width: usize) -> usize {
    let line_text: String = line
        .spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect();
    textwrap::wrap(&line_text, width).len().max(1)
}

/// Returns the wrapped row at which a logical text line begins.
pub(super) fn wrapped_line_offset(text: &Text, line_index: usize, width: u16) -> u16 {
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
pub(super) fn keep_selected_line_visible(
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
