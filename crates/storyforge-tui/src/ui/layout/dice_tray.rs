//! Animated dice tray display and roll-face presentation.

use super::super::{
    App, Block, BorderType, Borders, Focus, Frame, Paragraph, Rect, Scrollbar,
    ScrollbarOrientation, ScrollbarState, Style, Text, Wrap,
};
use super::panes::wrapped_line_count;

pub(in crate::ui) fn render_dice_tray(frame: &mut Frame, area: Rect, app: &App) {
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
