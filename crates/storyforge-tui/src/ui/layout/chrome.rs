//! Header, footer, and status rendering for the main application frame.

use super::super::{
    Alignment, App, Block, BorderType, Borders, DerivedCharacter, Frame, Line, Paragraph,
    PlayerCharacter, Rect, Screen, Span, SpellPreparation, Style, Theme, current_hit_points,
    derive_character_in_state, derived_value,
};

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

pub(in crate::ui) fn derived_player(app: &App) -> Option<DerivedCharacter> {
    let state = app.engine.state();
    let character = state.character.as_ref()?;
    let campaign = app.campaign.as_ref()?;
    derive_character_in_state(character, &campaign.ruleset.catalog, state).ok()
}

/// Prefers ruleset-derived slots, falling back to the legacy character shape.
pub(in crate::ui) fn footer_spell_slots(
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
