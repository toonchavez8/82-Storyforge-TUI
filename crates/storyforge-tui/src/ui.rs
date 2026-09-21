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
    CombatActor, CombatOutcome, CombatTarget, CreationStage, CreationStepKind, DerivedCharacter,
    GameEvent, OptionDetailBlock, ProficiencyDomain, SheetFieldDefinition, SheetFieldKind,
    derive_character,
};

// file imports using crate
use crate::{
    app::{App, Focus, Screen, StartMenuPage},
    layout::{LayoutMode, mode_for},
    theme::Theme,
};

/// Height of the top bar and bottom bar in both compact and standard layouts.
const BAR_HEIGHT: u16 = 3;
/// Minimum height left for the body after the header and footer are drawn.
const MIN_BODY_HEIGHT: u16 = 10;

/// Draws a frame with the start-menu placeholder or the active campaign UI.
pub(crate) fn render(frame: &mut Frame, app: &App) {
    if app.screen == Screen::StartMenu {
        render_start_menu(frame, app);
        return;
    }
    // Choose the layout mode from the live terminal size. Caching the mode or
    // any rectangles inside `App` would make them stale after a resize.
    match mode_for(frame.area()) {
        LayoutMode::TooSmall => render_size_warning(frame, app.theme),
        LayoutMode::Compact => render_compact(frame, app),
        LayoutMode::Standard => render_standard(frame, app),
    }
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
        Span::styled("c/l/m/?", Style::default().fg(theme.focus)),
        Span::styled(" screens  ", Style::default().fg(theme.muted)),
        Span::styled("i", Style::default().fg(theme.focus)),
        Span::styled(" inv  ", Style::default().fg(theme.muted)),
        Span::styled("v", Style::default().fg(theme.focus)),
        Span::styled(" dice  ", Style::default().fg(theme.muted)),
        Span::styled("j/k", Style::default().fg(theme.focus)),
        Span::styled(" focus  ", Style::default().fg(theme.muted)),
        Span::styled("t", Style::default().fg(theme.focus)),
        Span::styled(" theme", Style::default().fg(theme.muted)),
    ]);

    let title = if app.creation.draft.name.trim().is_empty() {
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

    if let Some(character) = &app.character {
        spans.push(Span::styled("HP ", Style::default().fg(theme.muted)));
        spans.push(Span::styled(
            format!("{}/{}", character.hp, character.hp),
            Style::default().fg(theme.success),
        ));
        spans.push(Span::styled(" | SLOTS ", Style::default().fg(theme.muted)));
        for (level, slot) in character.spellcasting.slots.iter().enumerate() {
            if slot.maximum == 0 {
                continue;
            }
            spans.push(Span::styled(
                format!("{}:{}/{}  ", level + 1, slot.remaining, slot.maximum),
                Style::default().fg(if slot.remaining == 0 {
                    theme.danger
                } else {
                    theme.text
                }),
            ));
        }
    } else {
        spans.push(Span::styled(
            "HP --/--  |  SLOTS --",
            Style::default().fg(theme.muted),
        ));
    }

    // Add a short control reminder after the spell resources.
    spans.push(Span::styled(" | ", Style::default().fg(theme.muted)));
    spans.push(Span::styled("j/k", Style::default().fg(theme.focus)));
    spans.push(Span::styled(" focus  ", Style::default().fg(theme.muted)));
    spans.push(Span::styled("w/a/s/d", Style::default().fg(theme.focus)));
    spans.push(Span::styled(" move  ", Style::default().fg(theme.muted)));
    spans.push(Span::styled("t", Style::default().fg(theme.focus)));
    spans.push(Span::styled(" theme", Style::default().fg(theme.muted)));

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent));

    let footer = Paragraph::new(Line::from(spans))
        .style(Style::default().fg(theme.text).bg(theme.background))
        .block(block);

    frame.render_widget(footer, area);
}

/// Compact body: story on top, then the currently selected tab.
///
/// A small actions preview is rendered between them unless the selected tab
/// itself is already showing Actions, so the same content never appears twice.
fn render_compact_body(frame: &mut Frame, area: Rect, app: &App) {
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

    let mut lines = vec![String::new()];
    for (index, item) in app.inventory_items.iter().enumerate() {
        let marker = if index == app.inventory_selected {
            ">"
        } else {
            " "
        };
        lines.push(format!("{marker} {item}"));
    }
    lines.push(String::new());
    lines.push("[w/a/s/d] Move  [i] Close".to_owned());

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
    if let Some(character) = app.engine.state().character.as_ref()
        && let Some(campaign) = app.campaign.as_ref()
    {
        render_character_sheet(
            frame,
            area,
            app,
            character,
            &campaign.ruleset.sheet,
            &campaign.ruleset.catalog,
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
fn render_story_panel(frame: &mut Frame, area: Rect, app: &App) {
    let theme = app.theme;
    let focused = app.focus == Focus::Story;

    let text = match app.screen {
        Screen::Story => app.engine.state().combat.as_ref().map_or_else(
            || {
                app.active_scene().map_or_else(
                    || "No active scene loaded.".to_owned(),
                    |scene| {
                        let mut text = scene.body.join("\n\n");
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
            |combat| render_combat_battle(app, combat, area.width.saturating_sub(2)),
        ),
        Screen::Journal => "Journal entries will appear here.".to_owned(),
        Screen::Map => render_world_map(app),
        Screen::Help => "Help text will appear here.".to_owned(),
        Screen::StartMenu => "Choose a campaign to load.".to_owned(),
        Screen::Creation => render_creation_story(app),
    };

    let title = if app.engine.state().combat.is_some() {
        "Battle"
    } else {
        "Story"
    };
    render_pane(frame, area, title, text, theme, focused, app.scroll.story);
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
        if let Some(event) = &world.last_travel_event {
            lines.push(format!("Event: {}", event.title));
            lines.push(event.description.clone());
        }
    } else {
        lines.push("Journey: none".to_owned());
    }
    lines.push(String::new());
    lines.push("Select a route or inspect the actions panel.".to_owned());
    lines.join("\n")
}

/// Builds the static ASCII battle board used while combat is active.
fn render_combat_battle(app: &App, combat: &storyforge_core::CombatState, width: u16) -> String {
    let state = app.engine.state();
    let (player_name, player_hp, player_max_hp) =
        state
            .player_character
            .as_ref()
            .map_or(("You".to_owned(), 0, 1), |character| {
                let max_hp = i32::from(
                    8 + storyforge_core::ability_modifier(character.abilities.constitution),
                )
                .max(1);
                (character.name.clone(), character.hp, max_hp)
            });
    let player = [
        "PLAYER // CASTER".to_owned(),
        player_name,
        hp_bar(player_hp, player_max_hp),
        String::new(),
        "          /\\".to_owned(),
        "         /  \\".to_owned(),
        "        /_/\\_\\".to_owned(),
        "          ||".to_owned(),
        "      .---||---.".to_owned(),
        "     /    ||    \\".to_owned(),
        "          /\\".to_owned(),
        "         /__\\".to_owned(),
    ];
    let enemy = [
        "ENEMY 01 / 01 // WRAITH".to_owned(),
        combat.setup.enemy_name.clone(),
        hp_bar(combat.enemy_hp, combat.setup.enemy_hp),
        String::new(),
        "       .-~~~~-.".to_owned(),
        "     .'  .--.  '.".to_owned(),
        "    /   (o  o)   \\".to_owned(),
        "   |      /\\      |".to_owned(),
        "   |   .-____-.   |".to_owned(),
        "    \\  \\_||||_/  /".to_owned(),
        "     '._/||||\\_.'".to_owned(),
        "        /_||_\\".to_owned(),
    ];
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

/// Returns the last two meaningful exchanges in chronological order.
fn recent_combat_updates(state: &storyforge_core::GameState, enemy_name: &str) -> Vec<String> {
    let mut updates = state
        .event_log
        .iter()
        .rev()
        .filter_map(|event| match event {
            GameEvent::CombatDamageApplied {
                target,
                amount,
                remaining_hp,
            } => Some(format!(
                "{} takes {} damage. {} HP remains.",
                match target {
                    storyforge_core::CombatTarget::Player => "You",
                    storyforge_core::CombatTarget::Enemy => enemy_name,
                },
                amount,
                remaining_hp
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
            GameEvent::CombatEnded { outcome, .. } => Some(
                match outcome {
                    storyforge_core::CombatOutcome::Victory => "Victory. The ring falls silent.",
                    storyforge_core::CombatOutcome::Escaped => "You escape the ring.",
                    storyforge_core::CombatOutcome::Defeat => "Defeat. The rain closes in.",
                }
                .to_owned(),
            ),
            _ => None,
        })
        .take(2)
        .collect::<Vec<_>>();
    updates.reverse();
    updates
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
                    lines.push("Type directly. Tab switches fields. Enter continues.".to_owned());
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
            lines.push("Type directly. Tab switches fields. Enter continues.".to_owned());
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
    } else if app.screen == Screen::Map {
        if let Some(world) = &app.engine.state().world {
            if world.journey.is_some() {
                "\nJourney active.\n[n] Advance one hour\n[r] Rest is unavailable while traveling"
                    .to_owned()
            } else {
                let routes = app.available_routes();
                let mut lines = vec![String::new()];
                for (index, route) in routes.iter().enumerate() {
                    let marker = if index == app.world_route_selected {
                        ">"
                    } else {
                        " "
                    };
                    lines.push(format!(
                        "{marker} {}  ({}h)",
                        app.location_title(&route.to),
                        route.distance
                    ));
                }
                lines.push(String::new());
                lines.push("[Up/Down] Choose  [Enter] Travel".to_owned());
                lines.push("[r] Rest at current location".to_owned());
                lines.join("\n")
            }
        } else {
            "\nNo world map loaded.".to_owned()
        }
    } else if app.screen == Screen::Story {
        if let Some(combat) = &app.engine.state().combat {
            render_combat_actions(app, combat)
        } else if app.active_scene().is_some() {
            let selected = app.engine.state().selected_choice;
            let mut lines = Vec::new();
            lines.push(String::new());
            for (index, choice) in app.visible_choices().iter().enumerate() {
                let marker = if index == selected { ">" } else { " " };
                let check = choice.check.as_ref().map_or(String::new(), |check| {
                    let mode = match check.mode {
                        storyforge_core::RollMode::Normal => "",
                        storyforge_core::RollMode::Advantage => " ADV",
                        storyforge_core::RollMode::Disadvantage => " DIS",
                    };
                    format!(
                        " [{} DC {}{}]",
                        ability_title(check.ability),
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
            lines.push(String::new());
            lines.push("[Up/Down] Choose  [Enter] Confirm".to_owned());
            lines.join("\n")
        } else {
            "\nNo choices loaded.".to_owned()
        }
    } else {
        "\n[c] Character\n[l] Journal\n[m] Map\n[?] Help\n[Esc] Back/Quit".to_owned()
    };

    render_pane(
        frame,
        area,
        "Actions",
        text,
        theme,
        focused,
        app.scroll.actions,
    );
}

/// Renders the four actions available during a one-versus-one duel.
fn render_combat_actions(app: &App, combat: &storyforge_core::CombatState) -> String {
    let actions = [
        CombatAction::CastCantrip,
        CombatAction::CastLeveledSpell,
        CombatAction::UseItem,
        CombatAction::AttemptEscape,
    ];
    let selected = app.engine.state().selected_choice % actions.len();
    let mut lines = vec![
        String::new(),
        format!(
            "DUEL: {}  HP {}/{}",
            combat.setup.enemy_name, combat.enemy_hp, combat.setup.enemy_hp
        ),
        format!("Round {}", combat.round),
        String::new(),
    ];
    for (index, action) in actions.iter().enumerate() {
        let marker = if index == selected { ">" } else { " " };
        let label = match action {
            CombatAction::CastCantrip => "Cast cantrip".to_owned(),
            CombatAction::CastLeveledSpell => "Cast leveled spell".to_owned(),
            CombatAction::UseItem => format!("Use {}", combat.setup.item_name),
            CombatAction::AttemptEscape => "Attempt escape".to_owned(),
        };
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
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Resolve".to_owned(),
    ]);
    lines.join("\n")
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
    let Ok(derived) = derive_character(character, catalog) else {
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
    let statuses = if character.features.is_empty() {
        "None".to_owned()
    } else {
        format!("{} features", character.features.len())
    };
    let money = character
        .extensions
        .iter()
        .find(|(key, _)| key.ends_with("money") || key.ends_with("gold"))
        .map_or_else(|| "-".to_owned(), |(_, value)| format_rule_value(value));
    let dashboard_block = Block::bordered()
        .title("At a glance")
        .border_style(Style::default().fg(theme.accent));
    let dashboard_area = dashboard_block.inner(area);
    frame.render_widget(dashboard_block, area);
    let [gauge_area, details_area] =
        Layout::vertical([Constraint::Length(2), Constraint::Min(4)]).areas(dashboard_area);
    render_health_gauge(frame, gauge_area, theme, &character.resources, hp);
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
) {
    let focused = app.focus == Focus::Character;
    let theme = if focused { app.theme } else { app.theme.dim() };
    if derive_character(character, catalog).is_err() {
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
        theme,
        focused,
    );
}

/// Renders current hit points as a native Ratatui gauge.
fn render_health_gauge(
    frame: &mut Frame,
    area: Rect,
    theme: Theme,
    resources: &std::collections::BTreeMap<
        storyforge_core::ContentId,
        storyforge_core::CharacterResource,
    >,
    derived_maximum: i32,
) {
    let (current, maximum) = current_hit_points(resources, derived_maximum);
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

/// Resolves current and maximum hit points from the aggregate resource map.
fn current_hit_points(
    resources: &std::collections::BTreeMap<
        storyforge_core::ContentId,
        storyforge_core::CharacterResource,
    >,
    derived_maximum: i32,
) -> (i32, i32) {
    let hit_points = resources
        .iter()
        .find(|(id, _)| id.as_str().ends_with("hit_points") || id.as_str().ends_with("hp"))
        .map(|(_, resource)| resource);
    let maximum = hit_points.map_or(derived_maximum.max(1), |resource| resource.maximum.max(1));
    let current = hit_points.map_or(maximum, |resource| resource.current.clamp(0, maximum));
    (current, maximum)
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
    let content_height =
        render_sheet_canvas(&mut canvas, inner.width, character, sheet, catalog, theme);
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

fn render_sheet_canvas(
    canvas: &mut Buffer,
    width: u16,
    character: &CharacterAggregate,
    sheet: &CharacterSheetDefinition,
    catalog: &storyforge_core::RulesetCatalog,
    theme: Theme,
) -> u16 {
    let Ok(derived) = derive_character(character, catalog) else {
        Paragraph::new("Unable to derive this character from the active ruleset.")
            .render(Rect::new(0, 0, width, 3), canvas);
        return 3;
    };
    let context = SheetRenderContext {
        width,
        character,
        sheet,
        catalog,
        derived: &derived,
        theme,
    };
    let mut y = 0;
    y = render_identity_subpanel(canvas, y, &context);
    y = render_equipment_subpanel(canvas, y, &context);
    y = render_abilities_subpanel(canvas, y, &context);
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
                    dynamic_field_lines(field, context.character, context.derived, context.catalog)
                })
                .collect::<Vec<_>>()
        });
    let (current_hp, maximum_hp) = current_hit_points(
        &context.character.resources,
        derived_value(context.derived, "core.derived.max_hit_points"),
    );
    let left = [
        format!(
            "⛨ AC {}",
            derived_value(context.derived, "core.derived.armor_class")
        ),
        format!("★ LEVEL {}", context.character.total_level()),
        format!("HP {current_hp}/{maximum_hp}"),
    ];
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

fn render_equipment_subpanel(canvas: &mut Buffer, y: u16, context: &SheetRenderContext<'_>) -> u16 {
    render_field_subpanel(canvas, y, "Equipment", SheetPanel::Equipment, context)
}

#[expect(
    clippy::too_many_lines,
    reason = "The abilities panel keeps its three related Ratatui tables together."
)]
fn render_abilities_subpanel(canvas: &mut Buffer, y: u16, context: &SheetRenderContext<'_>) -> u16 {
    let outer_height = 22;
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
    Background,
    SchoolLife,
}

fn field_belongs_to_panel(field: &SheetFieldDefinition, panel: SheetPanel) -> bool {
    if matches!(
        field.kind,
        SheetFieldKind::Abilities | SheetFieldKind::SavingThrows | SheetFieldKind::Skills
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
) -> Vec<String> {
    let mut lines = Vec::new();
    match field.kind {
        SheetFieldKind::Abilities => {
            lines.push(format!("{}:", field.label));
            for ability in &catalog.abilities {
                let score = character.abilities.get(&ability.id).copied().unwrap_or(0);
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
                    .map(|class| format!("{} {}", class.class_id, class.level))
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
            let value = resolve_source(&field.source, character, derived, catalog);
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
        | SheetFieldKind::Schedule
        | SheetFieldKind::Inventory => {
            let value = resolve_source(&field.source, character, derived, catalog);
            let value = if field.kind == SheetFieldKind::Inventory {
                if character.inventory.is_empty() {
                    "-".to_owned()
                } else {
                    character
                        .inventory
                        .iter()
                        .map(|item| content_title(item, catalog))
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            } else {
                value
            };
            lines.push(format!("{}: {}", field.label, value));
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

fn resolve_source(
    source: &str,
    character: &CharacterAggregate,
    derived: &DerivedCharacter,
    catalog: &storyforge_core::RulesetCatalog,
) -> String {
    if source == "identity.name" {
        return character.identity.name.clone();
    }
    if source == "identity.pronouns" {
        return character.identity.pronouns.clone();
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
        .options
        .iter()
        .find(|option| &option.id == id)
        .map(|option| option.title.clone())
        .or_else(|| {
            catalog
                .features
                .iter()
                .find(|feature| &feature.id == id)
                .map(|feature| feature.title.clone())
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
        "\n- Attend orientation\n- Meet your mentor\n- Explore the grounds".to_owned()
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
        let lines = app
            .engine
            .state()
            .event_log
            .iter()
            .rev()
            .map(game_event_line)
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
fn game_event_line(event: &GameEvent) -> String {
    match event {
        GameEvent::SceneChoiceResolved { choice_id } => format!("Choice: {choice_id}"),
        GameEvent::FlagChanged { key, value } => format!("Flag {key} = {value}"),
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
        GameEvent::SceneEntered { to, .. } => format!("Entered {to}"),
        GameEvent::CombatStarted { combat } => {
            format!(
                "Duel started: {} ({} HP)",
                combat.setup.enemy_name, combat.enemy_hp
            )
        }
        GameEvent::CombatActionDeclared { action } => match action {
            CombatAction::CastCantrip => "Cast cantrip".to_owned(),
            CombatAction::CastLeveledSpell => "Cast leveled spell".to_owned(),
            CombatAction::UseItem => "Used healing item".to_owned(),
            CombatAction::AttemptEscape => "Attempted escape".to_owned(),
        },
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
        GameEvent::CombatDamageApplied {
            target,
            amount,
            remaining_hp,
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
        GameEvent::CombatEscapeResolved { total, dc, success } => format!(
            "Escape {} vs DC {} ({})",
            total,
            dc,
            if *success { "success" } else { "failure" }
        ),
        GameEvent::CombatEnded { outcome, .. } => format!(
            "Duel ended: {}",
            match outcome {
                CombatOutcome::Victory => "victory",
                CombatOutcome::Escaped => "escaped",
                CombatOutcome::Defeat => "defeat",
            }
        ),
        _ => String::new(),
    }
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
    let scroll = scroll_offset.min(max_scroll);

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

/// Counts how many lines `text` occupies after wrapping to `width`.
///
/// Styled spans are flattened to their plain text before wrapping so the count
/// matches the wrapped rendering as closely as possible. Each explicit newline
/// starts a new line, and long lines are further wrapped using `textwrap`.
fn wrapped_line_count(text: &Text, width: u16) -> u16 {
    let width = width as usize;
    if width == 0 {
        return 0;
    }

    let count = text
        .lines
        .iter()
        .map(|line| {
            let line_text: String = line
                .spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect();
            textwrap::wrap(&line_text, width).len().max(1)
        })
        .sum::<usize>();

    u16::try_from(count).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
    use storyforge_core::{ContentId, CreationStage};

    use super::creation_option_status;
    use crate::app::App;

    #[test]
    fn selected_trait_exposes_its_selection_order() {
        let mut app = App::default();
        let trait_id = ContentId::new("academy.trait.brave").expect("valid test ID");
        app.creation.stage = CreationStage::Traits;
        app.creation.draft.traits.push(trait_id.clone());

        let status = creation_option_status(&app, 0, &trait_id, 0, 0);

        assert_eq!(status, " [selected 1/2]");
    }
}
