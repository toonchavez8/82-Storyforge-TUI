//! Terminal events and focused input handling.

use super::{
    AbilityGenerationMethod, AbilityScores, App, CreationCommand, CreationStepKind, Event,
    IdentityField, InspirationAction, KeyCode, KeyEventKind, Screen, UiAction,
};

impl App {
    /// Handles a single terminal event.
    ///
    /// Only keyboard events are currently processed. Mouse events, window
    /// resize notifications, and focus events are ignored.
    ///
    /// Window resizing still works because Ratatui provides the current frame
    /// dimensions every time `render()` is called.
    pub(in crate::app) fn handle_event(&mut self, event: &Event) {
        let Event::Key(key) = event else {
            return;
        };

        // Repeated terminal key events must not mutate the draft twice.
        if key.kind != KeyEventKind::Press {
            return;
        }
        if self.handle_notice_key(key.code) {
            return;
        }

        if self.screen == Screen::Ciphers
            && let Some(field) = self.cipher_editing
        {
            self.handle_cipher_key(key.code, key.modifiers, field);
            return;
        }

        if self.screen == Screen::MetamorphMagic && self.metamorph_editing {
            match key.code {
                KeyCode::Char(character)
                    if !key
                        .modifiers
                        .contains(crossterm::event::KeyModifiers::CONTROL)
                        && !character.is_control()
                        && self.metamorph_input.chars().count() < 160 =>
                {
                    self.metamorph_input.push(character);
                }
                KeyCode::Backspace => {
                    self.metamorph_input.pop();
                }
                KeyCode::Esc => {
                    self.metamorph_editing = false;
                }
                KeyCode::Enter => {
                    let appearance = self.metamorph_input.trim().to_owned();
                    self.apply_metamorph_magic(storyforge_core::MetamorphChange::Appearance(Some(
                        appearance,
                    )));
                }
                _ => {}
            }
            return;
        }

        if self.screen == Screen::ConditionAppearance && self.appearance_editor.editing {
            match key.code {
                KeyCode::Char(character)
                    if !key
                        .modifiers
                        .contains(crossterm::event::KeyModifiers::CONTROL)
                        && !character.is_control()
                        && self.appearance_editor.input.chars().count() < 160 =>
                {
                    self.appearance_editor.input.push(character);
                }
                KeyCode::Backspace => {
                    self.appearance_editor.input.pop();
                }
                KeyCode::Esc => {
                    self.appearance_editor.editing = false;
                }
                KeyCode::Enter => self.save_condition_appearance(),
                _ => {}
            }
            return;
        }

        if self.screen == Screen::Creation
            && self.creation_step_is(CreationStepKind::Identity)
            && self.handle_identity_key(key.code)
        {
            return;
        }

        if self.screen == Screen::Creation
            && self.creation_step_is(CreationStepKind::AbilityScores)
            && matches!(key.code, KeyCode::Char('r' | 'R'))
        {
            self.reroll_selected_score();
            return;
        }

        self.update(UiAction::from(*key));
    }

    pub(in crate::app) fn handle_identity_key(&mut self, code: KeyCode) -> bool {
        if code == KeyCode::F(2) {
            self.identity_field = if self.identity_field == IdentityField::Age {
                IdentityField::Name
            } else {
                IdentityField::Age
            };
            return true;
        }
        match self.identity_field {
            IdentityField::Name => match code {
                KeyCode::Char(character) => {
                    if self.creation.draft.name.chars().count() < 32 {
                        let mut name = self.creation.draft.name.clone();
                        name.push(character);
                        self.dispatch_creation(CreationCommand::EditName { name });
                    }
                    return true;
                }
                KeyCode::Backspace => {
                    if self.creation.draft.name.is_empty() {
                        self.dispatch_creation(CreationCommand::ClearName);
                    } else {
                        let mut name = self.creation.draft.name.clone();
                        name.pop();
                        if name.is_empty() {
                            self.dispatch_creation(CreationCommand::ClearName);
                        } else {
                            self.dispatch_creation(CreationCommand::EditName { name });
                        }
                    }
                    return true;
                }
                KeyCode::Tab => {
                    self.identity_field = IdentityField::Pronouns;
                    return true;
                }
                _ => {}
            },
            IdentityField::Age => match code {
                KeyCode::Char(digit) if digit.is_ascii_digit() => {
                    let Some(digit) = digit
                        .to_digit(10)
                        .and_then(|value| u16::try_from(value).ok())
                    else {
                        return true;
                    };
                    let value = self.creation.draft.age_years.unwrap_or(0);
                    if let Some(years) = value
                        .checked_mul(10)
                        .and_then(|value| value.checked_add(digit))
                        .filter(|years| *years > 0)
                    {
                        self.dispatch_creation(CreationCommand::SetAge { years: Some(years) });
                    }
                    return true;
                }
                KeyCode::Backspace => {
                    let years = self
                        .creation
                        .draft
                        .age_years
                        .map(|years| years / 10)
                        .filter(|years| *years > 0);
                    self.dispatch_creation(CreationCommand::SetAge { years });
                    return true;
                }
                KeyCode::Tab | KeyCode::Esc => {
                    self.identity_field = IdentityField::Name;
                    return true;
                }
                _ => {}
            },
            IdentityField::Pronouns => match code {
                KeyCode::Up => {
                    self.pronoun_selected = self.pronoun_selected.saturating_sub(1);
                    return true;
                }
                KeyCode::Down => {
                    self.pronoun_selected = (self.pronoun_selected + 1).min(2);
                    return true;
                }
                KeyCode::Tab => {
                    self.identity_field = IdentityField::Name;
                    return true;
                }
                _ => {}
            },
        }
        false
    }

    pub(in crate::app) fn handle_notice_key(&mut self, code: KeyCode) -> bool {
        if self.recovery_message.is_some() {
            if matches!(code, KeyCode::Enter | KeyCode::Esc | KeyCode::Char('q')) {
                self.should_quit = true;
            }
            return true;
        }
        if self.content_notice.is_some() {
            match code {
                KeyCode::Enter => self.content_notice = None,
                KeyCode::Esc | KeyCode::Char('q') => {
                    self.content_warning_declined = true;
                    self.should_quit = true;
                }
                _ => {}
            }
            return true;
        }
        false
    }

    /// Moves the selected inventory entry up one row.
    pub(in crate::app) fn move_inventory_up(&mut self) {
        self.inventory_selected = self.inventory_selected.saturating_sub(1);
    }

    /// Moves the selected inventory entry down one row.
    pub(in crate::app) fn move_inventory_down(&mut self) {
        self.inventory_selected = self
            .inventory_selected
            .saturating_add(1)
            .min(self.inventory_entries().len().saturating_sub(1));
    }

    /// Moves the highlighted generated score while assigning digital rolls.
    pub(in crate::app) fn move_ability_pool(&mut self, direction: isize) {
        if self.creation.draft.ability_generation != Some(AbilityGenerationMethod::DigitalRoll) {
            if self.creation.draft.ability_generation == Some(AbilityGenerationMethod::PointBuy)
                && let Some(ability) = AbilityScores::abilities().get(self.creation_selected)
            {
                self.dispatch_creation(CreationCommand::AdjustPointBuy {
                    ability: *ability,
                    delta: i8::try_from(direction).unwrap_or_default(),
                });
            }
            return;
        }
        let count = self.creation.ability_rolls.len();
        if count == 0 {
            return;
        }
        self.ability_pool_selected = self
            .ability_pool_selected
            .saturating_add_signed(direction)
            .min(count - 1);
    }

    /// Rerolls the selected digital score only while it is below 8.
    pub(in crate::app) fn reroll_selected_score(&mut self) {
        if self.creation.draft.ability_generation != Some(AbilityGenerationMethod::DigitalRoll) {
            return;
        }
        self.dispatch_creation(CreationCommand::RerollLowScore {
            roll_index: self.ability_pool_selected,
        });
    }

    /// Scrolls the focused text panel up by one line.
    pub(in crate::app) fn scroll_up(&mut self) {
        if let Some(offset) = self.scroll.offset_for(self.focus) {
            *offset = offset.saturating_sub(1);
        }
    }

    /// Scrolls the focused text panel down by one line.
    pub(in crate::app) fn scroll_down(&mut self) {
        if let Some(offset) = self.scroll.offset_for(self.focus) {
            *offset = offset.saturating_add(1);
        }
    }

    pub(in crate::app) fn resolve_inspiration_action(&mut self, action: UiAction) {
        if action == UiAction::Back {
            self.pending_inspiration = None;
            return;
        }
        let Some(pending) = self.pending_inspiration.as_ref() else {
            return;
        };
        let die = match action {
            UiAction::Confirm => None,
            UiAction::UseForesight(index) if usize::from(index) < pending.roll.dice.len() => {
                Some(usize::from(index))
            }
            _ => return,
        };
        let pending = self.pending_inspiration.take().unwrap();
        let investigation = matches!(pending.action, InspirationAction::Investigation(_));
        let cipher = matches!(pending.action, InspirationAction::Cipher(_));
        let exam = matches!(pending.action, InspirationAction::Exam(_));
        let craft = matches!(pending.action, InspirationAction::Craft(_));
        let potion = matches!(pending.action, InspirationAction::Potion(..));
        let command = pending.into_command(die);
        if investigation {
            self.finish_investigation(command);
        } else if cipher {
            self.finish_cipher_check(command);
        } else if exam {
            self.finish_exam_command(command);
        } else if craft {
            self.finish_crafting_command(command);
        } else if potion {
            self.finish_potion_deconstruction(command);
        } else {
            self.finish_story_choice(command);
        }
    }
}
