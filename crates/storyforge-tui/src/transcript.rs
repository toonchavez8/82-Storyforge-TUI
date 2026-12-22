//! Line-oriented play for screen readers, redirected output, and scripted tests.

use std::io::{BufRead, Write};

use color_eyre::Result;
use crossterm::event::KeyCode;

use crate::{app::App, ui};

fn visible_event(app: &App, event: &storyforge_core::GameEvent) -> bool {
    use storyforge_core::{GameEvent, simulation::LivingWorldEvent};

    if matches!(event, GameEvent::CipherDiscovered { .. }) {
        return false;
    }
    if let GameEvent::LivingWorld(LivingWorldEvent::Rumor(event)) = event
        && matches!(
            event.as_ref(),
            storyforge_core::simulation::RumorEvent::Seeded { .. }
                | storyforge_core::simulation::RumorEvent::Transmitted { .. }
        )
    {
        return false;
    }
    let GameEvent::LivingWorld(
        LivingWorldEvent::CalendarActivityBegan(occurrence)
        | LivingWorldEvent::CalendarActivityEnded(occurrence),
    ) = event
    else {
        return true;
    };
    app.campaign.as_ref().is_some_and(|campaign| {
        campaign.living_world.calendar.iter().any(|activity| {
            activity.id == occurrence.definition && activity.is_known(app.engine.state())
        })
    })
}

/// A screen's text and available numbered choices.
pub(crate) struct View {
    pub(crate) key: String,
    pub(crate) heading: String,
    pub(crate) body: String,
    pub(crate) actions: Vec<String>,
}

fn send_keys(app: &mut App, keys: &str) -> Result<()> {
    for token in keys.split_whitespace() {
        let code = match token {
            "Enter" => Some(KeyCode::Enter),
            "Esc" => Some(KeyCode::Esc),
            "Tab" => Some(KeyCode::Tab),
            "F2" => Some(KeyCode::F(2)),
            "Up" => Some(KeyCode::Up),
            "Down" => Some(KeyCode::Down),
            "Left" => Some(KeyCode::Left),
            "Right" => Some(KeyCode::Right),
            "Backspace" => Some(KeyCode::Backspace),
            _ => None,
        };
        if let Some(code) = code {
            app.transcript_key(code);
        } else if token.chars().all(|character| character.is_ascii_graphic()) {
            for character in token.chars() {
                app.transcript_key(KeyCode::Char(character));
            }
        } else {
            return Err(color_eyre::eyre::eyre!("invalid key token"));
        }
    }
    Ok(())
}

/// Runs without raw mode, alternate screens, cursor movement, or animation.
pub(crate) fn run(app: &mut App, input: impl BufRead, mut output: impl Write) -> Result<()> {
    let mut input = input.lines();
    let mut last_view = String::new();
    writeln!(output, "Storyforge transcript. Enter a number or :confirm.")?;
    writeln!(output, "Use :type TEXT, :keys G Enter, :back, or :quit.")?;
    while !app.should_quit {
        let view = ui::transcript_view(app);
        if view.key != last_view {
            writeln!(output, "\n{}\n{}", view.heading, view.body)?;
            last_view = view.key;
        }
        for (index, action) in view.actions.iter().enumerate() {
            writeln!(output, "{}. {action}", index + 1)?;
        }
        write!(output, "> ")?;
        output.flush()?;
        let Some(line) = input.next() else { break };
        let line = line?;
        let command = line.trim();
        if command == ":quit" {
            break;
        }
        let event_start = app.engine.state().event_log.len();
        let creation_start = app.creation_log.len();
        if command == ":confirm" || command.is_empty() {
            app.transcript_confirm();
        } else if command == ":back" {
            app.transcript_key(KeyCode::Esc);
        } else if let Some(text) = command.strip_prefix(":type ") {
            for character in text.chars() {
                app.transcript_key(KeyCode::Char(character));
            }
        } else if let Some(keys) = command.strip_prefix(":keys ") {
            send_keys(app, keys)?;
        } else if let Ok(number) = command.parse::<usize>() {
            if number == 0 || number > view.actions.len() || !app.transcript_select(number - 1) {
                writeln!(output, "Choose a listed action.")?;
            }
        } else {
            writeln!(
                output,
                "Unknown command. Use a number, :confirm, :type, :keys, :back, or :quit."
            )?;
        }
        for event in &app.engine.state().event_log[event_start..] {
            if !visible_event(app, event) {
                continue;
            }
            let description = match event {
                storyforge_core::GameEvent::MagicalAgingResolved { effect, roll } => {
                    ui::magical_aging_text(effect, roll.as_deref())
                }
                storyforge_core::GameEvent::SubstanceInteractionResolved {
                    interaction,
                    reaction,
                    ..
                } => ui::substance_interaction_text(*interaction, *reaction).into(),
                storyforge_core::GameEvent::ResidenceInvitationGranted { .. } => {
                    "An occupant invited you into the residence.".into()
                }
                storyforge_core::GameEvent::CombatSunlightDamageApplied { amount, .. } => {
                    format!("Direct sunlight deals {amount} damage to you.")
                }
                storyforge_core::GameEvent::VisualObservationResolved { observation } => {
                    ui::visual_observation_text(observation)
                }
                event @ storyforge_core::GameEvent::DisguiseInspected { .. } => {
                    ui::game_event_line(event, &[])
                }
                event @ storyforge_core::GameEvent::TargetedSpellCast(_) => {
                    let definitions = app.campaign.as_ref().map_or(&[][..], |campaign| {
                        campaign.ruleset.catalog.conditions.as_slice()
                    });
                    let description = ui::game_event_line(event, definitions);
                    if !description.is_empty() {
                        writeln!(output, "Spell effect: {description}")?;
                    }
                    ron::to_string(event)?
                }
                storyforge_core::GameEvent::MagicSenseStarted { sense } => {
                    ui::magic_sense_text(sense)
                }
                storyforge_core::GameEvent::MagicAuraInspected { .. } => app
                    .engine
                    .state()
                    .magic_sense
                    .as_ref()
                    .map_or_else(|| "Magic aura inspected.".into(), ui::magic_sense_text),
                storyforge_core::GameEvent::MagicSenseEnded => "Magic sense ended.".into(),
                _ => ron::to_string(event)?,
            };
            writeln!(output, "Event: {description}")?;
        }
        for message in &app.creation_log[creation_start..] {
            writeln!(output, "{message}")?;
        }
        if let Some(message) = &app.creation_message {
            writeln!(output, "{message}")?;
        }
    }
    app.transcript_save()
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use crate::app::App;

    #[test]
    fn transcript_accepts_redirected_input_without_terminal_controls() {
        let mut app = App::default();
        let mut output = Vec::new();
        super::run(&mut app, Cursor::new(":quit\n"), &mut output).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(output.contains("Storyforge transcript"));
        assert!(!output.contains('\u{1b}'));
    }
}
