//! Layout rendering and presentation.

mod chrome;
mod dice_tray;
mod panes;

pub(super) use chrome::derived_player;
#[cfg(test)]
pub(super) use chrome::footer_spell_slots;
use chrome::{render_footer, render_header};
pub(super) use dice_tray::render_dice_tray;
#[cfg(test)]
pub(super) use panes::keep_selected_line_visible;
pub(super) use panes::{render_pane, render_pane_with_selected_line, wrapped_line_count};

use super::{
    Alignment, App, BAR_HEIGHT, Block, Borders, Constraint, Direction, Frame, Layout, LayoutMode,
    Line, List, ListItem, ListState, MIN_BODY_HEIGHT, Paragraph, Rect, Screen, Scrollbar,
    ScrollbarOrientation, ScrollbarState, StartMenuPage, Style, Text, Theme, Wrap, character_split,
    inventory_split, mode_for, render_actions_panel, render_character_panel,
    render_character_sidebar, render_creation_details_panel, render_detail_grid,
    render_focused_screen, render_inventory_panel, render_log_panel, render_quest_panel,
    render_story_panel,
};

/// Options shared by bordered panes that need focused-line scrolling.
#[derive(Clone, Copy)]
pub(super) struct PaneRenderOptions {
    pub(super) theme: Theme,
    pub(super) focused: bool,
    pub(super) scroll_offset: u16,
    pub(super) selected_line: Option<usize>,
}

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
