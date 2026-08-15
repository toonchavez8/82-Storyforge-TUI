use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::Style,
    text::{Line, Span, Text},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};

use storyforge_core::CreationStage;

// file imports using crate
use crate::{
    app::{App, Focus, Screen},
    layout::{LayoutMode, mode_for},
    theme::Theme,
};

/// Height of the top bar and bottom bar in both compact and standard layouts.
const BAR_HEIGHT: u16 = 3;
/// Minimum height left for the body after the header and footer are drawn.
const MIN_BODY_HEIGHT: u16 = 10;

/// Draws one complete frame from the current application state.
///
/// This function is pure: it reads from `app` and uses ratatui layout math, but
/// it never performs I/O or introduces random values. That makes it safe to
/// render into a `TestBackend` for snapshot tests later.
pub fn render(frame: &mut Frame, app: &App) {
    // Choose the layout mode from the live terminal size. Caching the mode or
    // any rectangles inside `App` would make them stale after a resize.
    match mode_for(frame.area()) {
        LayoutMode::TooSmall => render_size_warning(frame, app.theme),
        LayoutMode::Compact => render_compact(frame, app),
        LayoutMode::Standard => render_standard(frame, app),
    }

    render_overlay(frame, app);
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

/// Reserved hook for future modal overlays.
///
/// Kept as a no-op so the main `render` dispatch does not need to change when
/// overlays are added.
fn render_overlay(_frame: &mut Frame, _app: &App) {}

/// Resolves the long description for the row currently under the creation cursor.
fn creation_detail(app: &App) -> String {
    app.creation_options()
        .get(app.creation_selected)
        .map_or_else(
            || "Choose an entry to read its details.".to_owned(),
            |option| format!("{}\n\n{}", option.title, option.description),
        )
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

    // Build the compact spell-slot summary.
    spans.push(Span::styled("SLOTS ", Style::default().fg(theme.muted)));
    let mut any_slot = false;
    for level in 0..9 {
        let max = app.spell_slots_max[level];
        let temp = app.spell_slots_temp[level];
        if max == 0 && temp == 0 {
            continue;
        }

        any_slot = true;

        let current = app.spell_slots_current[level];
        spans.push(Span::styled(
            format!("{}:{current}/{max}", level + 1),
            Style::default().fg(if current == 0 {
                theme.danger
            } else {
                theme.text
            }),
        ));
        if temp > 0 {
            spans.push(Span::styled(
                format!("(+{temp})"),
                Style::default().fg(theme.success),
            ));
        }
        spans.push(Span::styled("  ", Style::default().fg(theme.muted)));
    }

    if !any_slot {
        spans.push(Span::styled("none", Style::default().fg(theme.muted)));
    }

    // Sorcery points only appear for characters that have the feature.
    if let Some((current, max)) = app.sorcery_points {
        spans.push(Span::styled(" | ", Style::default().fg(theme.muted)));
        spans.push(Span::styled("SP ", Style::default().fg(theme.muted)));
        spans.push(Span::styled(
            format!("{current}/{max}"),
            Style::default().fg(if current == 0 {
                theme.danger
            } else {
                theme.text
            }),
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
    let main_area = if app.screen == Screen::Creation && app.creation_details_open {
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
    if app.screen == Screen::Creation && app.creation_details_open {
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
    let detail = creation_detail(app);
    render_pane(frame, area, "Details [i] Close", detail, app.theme, true, 0);
}

/// Main narrative panel. Shows placeholder text per screen until the story
/// content model is wired in.
fn render_story_panel(frame: &mut Frame, area: Rect, app: &App) {
    let theme = app.theme;
    let focused = app.focus == Focus::Story;

    let text = match app.screen {
        Screen::Story => app.active_scene().map_or_else(
            || "No active scene loaded.".to_owned(),
            |scene| scene.body.join("\n\n"),
        ),
        Screen::Character => "Character sheet will appear here.".to_owned(),
        Screen::Journal => "Journal entries will appear here.".to_owned(),
        Screen::Map => "Map will appear here.".to_owned(),
        Screen::Help => "Help text will appear here.".to_owned(),
        Screen::Creation => render_creation_story(app),
    };

    render_pane(frame, area, "Story", text, theme, focused, app.scroll.story);
}

/// Renders the current creation step and the player-facing state that will be saved.
fn render_creation_story(app: &App) -> String {
    let draft = &app.creation.draft;
    let mut lines = vec![
        format!("Character creation: {:?}", app.creation.stage),
        String::new(),
    ];
    match app.creation.stage {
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
                format!("Background: {:?}", draft.background),
                format!("Traits: {:?}", draft.traits),
                format!(
                    "Casting: {:?}; study: {:?}",
                    draft.casting_style, draft.study_interest
                ),
                format!("Affiliation: {:?}", draft.affiliation),
                format!(
                    "Equipment: {:?}; companion: {:?}",
                    draft.equipment_package, draft.companion
                ),
                format!("Wand: {:?}", draft.wand),
                String::new(),
                "Press Enter to confirm this character.".to_owned(),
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

    let text = if app.screen == Screen::Creation {
        render_creation_actions(app)
    } else if app.screen == Screen::Story {
        if let Some(scene) = app.active_scene() {
            let selected = app.engine.state().selected_choice;
            let mut lines = Vec::new();
            lines.push(String::new());
            for (index, choice) in scene.choices.iter().enumerate() {
                let marker = if index == selected { ">" } else { " " };
                lines.push(format!("{marker} {}", choice.label));
            }
            lines.push(String::new());
            lines.push("[j/k] Choose  [Enter] Confirm".to_owned());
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

/// Renders the selectable rows for the active creation stage.
fn render_creation_actions(app: &App) -> String {
    if app.creation.stage == CreationStage::Identity || app.creation.stage == CreationStage::Review
    {
        return String::new();
    }
    let mut rows = Vec::new();
    let offset = 0;
    for (index, option) in app.creation_options().iter().enumerate() {
        if app.creation.stage == CreationStage::CastingStyle && index == 0 {
            rows.push("Casting style".to_owned());
        }
        if app.creation.stage == CreationStage::CastingStyle && index == 3 {
            rows.push("Study interest".to_owned());
        }
        let cursor = index + offset;
        let marker = if cursor == app.creation_selected {
            ">"
        } else {
            " "
        };
        let selected = if app.creation.draft.traits.contains(&option.id) {
            " [selected]"
        } else if app.creation.inspected_companions.contains(&option.id)
            && app.creation.stage == CreationStage::CompanionShop
        {
            " [inspected]"
        } else {
            ""
        };
        rows.push(format!("{marker} {}{selected}", option.title));
    }
    rows.join("\n")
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
    let lines = vec![
        "".into(),
        "Level 1 caster".into(),
        "HP 22/22".into(),
        "AC 13".into(),
        "".into(),
        spell_resource_line(app, theme),
    ];
    render_pane(
        frame,
        area,
        "Character",
        Text::from(lines),
        theme,
        focused,
        app.scroll.character,
    );
}

/// Quest tracker pane.
fn render_quest_panel(frame: &mut Frame, area: Rect, app: &App) {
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
    } else {
        "\nStoryforge is awake.".to_owned()
    };
    render_pane(frame, area, "Log", text, theme, focused, app.scroll.log);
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

/// Formats the spell-slot summary as discrete counts.
///
/// Used by both the compact footer and the character preview.
fn spell_resource_line(app: &App, theme: Theme) -> Line<'static> {
    let mut spans: Vec<Span> = vec![Span::styled("Slots ", Style::default().fg(theme.muted))];

    for level in 0..9 {
        let max = app.spell_slots_max[level];
        let temp = app.spell_slots_temp[level];
        if max == 0 && temp == 0 {
            continue;
        }

        let current = app.spell_slots_current[level];
        let ordinal = ordinal_name(level + 1);
        spans.push(Span::styled(
            format!("{ordinal} {current}/{max}"),
            Style::default().fg(if current == 0 {
                theme.danger
            } else {
                theme.text
            }),
        ));
        if temp > 0 {
            spans.push(Span::styled(
                format!("(+{temp})"),
                Style::default().fg(theme.success),
            ));
        }
        spans.push(Span::styled("  ", Style::default().fg(theme.muted)));
    }

    if let Some((current, max)) = app.sorcery_points {
        spans.push(Span::styled("SP ", Style::default().fg(theme.muted)));
        spans.push(Span::styled(
            format!("{current}/{max}"),
            Style::default().fg(if current == 0 {
                theme.danger
            } else {
                theme.text
            }),
        ));
    }

    Line::from(spans)
}

/// Short ordinal names for the nine spell-slot levels.
fn ordinal_name(n: usize) -> &'static str {
    match n {
        1 => "1st",
        2 => "2nd",
        3 => "3rd",
        4 => "4th",
        5 => "5th",
        6 => "6th",
        7 => "7th",
        8 => "8th",
        9 => "9th",
        _ => "?",
    }
}
