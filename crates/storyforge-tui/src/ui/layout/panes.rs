//! Shared bordered pane rendering, wrapping, and selected-line scrolling.

use super::super::{
    Block, Borders, Frame, Line, Paragraph, Rect, Scrollbar, ScrollbarOrientation, ScrollbarState,
    Style, Text, Theme, Wrap,
};
use super::PaneRenderOptions;

/// Shared helper for drawing a bordered pane with optional focus highlight and
/// vertical scrolling.
///
/// Text is wrapped at the pane border so it never overflows horizontally. If
/// the wrapped content is taller than the pane, `scroll_offset` selects which
/// lines are visible and is clamped to the actual content height.
pub(in crate::ui) fn render_pane(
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
pub(in crate::ui) fn render_pane_with_selected_line(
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

/// Counts how many lines `text` occupies after wrapping to `width`.
///
/// Styled spans are flattened to their plain text before wrapping so the count
/// matches the wrapped rendering as closely as possible. Each explicit newline
/// starts a new line, and long lines are further wrapped using `textwrap`.
pub(in crate::ui) fn wrapped_line_count(text: &Text, width: u16) -> u16 {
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
pub(in crate::ui) fn keep_selected_line_visible(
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
