//! Cipher actions and their result handling.

use super::super::{
    App, CipherField, CipherOption, ContentId, Focus, GameCommand, GameEvent, InspirationAction,
    KeyCode, PendingInspiration, Screen, UiAction,
};

impl App {
    /// Lists writing, saved records, and discoveries in stable order.
    pub(crate) fn cipher_options(&self) -> Vec<CipherOption> {
        let mut options = Vec::new();
        if self.engine.can_write_ciphers() {
            options.push(CipherOption::Write);
        }
        options.extend(
            self.engine
                .state()
                .ciphers
                .keys()
                .copied()
                .map(CipherOption::Written),
        );
        options.extend(
            self.engine
                .state()
                .discovered_ciphers
                .keys()
                .cloned()
                .map(CipherOption::Discovered),
        );
        options.extend(
            self.engine
                .state()
                .discovered_ciphers
                .keys()
                .filter(|cipher| self.engine.cipher_reveal_spell(cipher).is_some())
                .cloned()
                .map(CipherOption::RevealWithSpell),
        );
        let recipients = self.engine.cipher_teaching_recipients();
        for (cipher, written) in &self.engine.state().ciphers {
            options.extend(
                recipients
                    .iter()
                    .filter(|(actor, _)| !written.recipients().contains(actor))
                    .map(|(actor, _)| CipherOption::Teach {
                        cipher: *cipher,
                        actor: actor.clone(),
                    }),
            );
        }
        options
    }

    pub(in crate::app) fn open_ciphers(&mut self) {
        if self.cipher_options().is_empty() {
            return;
        }
        self.screen = Screen::Ciphers;
        self.scroll.story = 0;
        self.cipher_selected = 0;
        self.cipher_editing = None;
        self.cipher_input.clear();
        self.cipher_title.clear();
        self.creation_message = None;
        self.select_focus(Focus::Actions);
    }

    pub(in crate::app) fn handle_cipher_key(
        &mut self,
        code: KeyCode,
        modifiers: crossterm::event::KeyModifiers,
        field: CipherField,
    ) {
        let limit = match field {
            CipherField::Title => 64,
            CipherField::Message => 1_000,
        };
        match code {
            KeyCode::Char(character)
                if !modifiers.contains(crossterm::event::KeyModifiers::CONTROL)
                    && !character.is_control()
                    && self.cipher_input.chars().count() < limit =>
            {
                self.cipher_input.push(character);
            }
            KeyCode::Backspace => {
                self.cipher_input.pop();
            }
            KeyCode::Enter => self.update(UiAction::Confirm),
            KeyCode::Esc => self.update(UiAction::Back),
            _ => {}
        }
    }

    pub(in crate::app) fn confirm_cipher(&mut self) {
        match self.cipher_editing {
            Some(CipherField::Title) => {
                let title = self.cipher_input.trim();
                if title.is_empty() {
                    self.creation_message = Some("Enter a cipher title.".into());
                    return;
                }
                self.cipher_title = title.to_owned();
                self.cipher_input.clear();
                self.cipher_editing = Some(CipherField::Message);
                self.creation_message = None;
            }
            Some(CipherField::Message) => {
                let events = self.engine.dispatch_interactive(GameCommand::WriteCipher {
                    title: self.cipher_title.clone(),
                    plaintext: self.cipher_input.clone(),
                });
                if let Some(GameEvent::CommandRejected { reason }) = events.first() {
                    self.creation_message = Some(reason.clone());
                    return;
                }
                self.cipher_editing = None;
                self.cipher_input.clear();
                self.cipher_title.clear();
                self.cipher_selected = self
                    .cipher_options()
                    .iter()
                    .rposition(|option| matches!(option, CipherOption::Written(_)))
                    .unwrap_or_default();
                self.scroll.story = 0;
                self.creation_message = Some("Cipher written.".into());
                if let Err(error) = self.persist_save() {
                    self.creation_message =
                        Some(format!("Cipher written, but saving failed: {error}"));
                }
            }
            None => match self.cipher_options().get(self.cipher_selected).cloned() {
                Some(CipherOption::Write) => {
                    self.cipher_editing = Some(CipherField::Title);
                    self.cipher_input.clear();
                    self.creation_message = None;
                }
                Some(CipherOption::Teach { cipher, actor }) => {
                    self.teach_cipher(cipher, actor);
                }
                Some(CipherOption::RevealWithSpell(cipher)) => {
                    self.reveal_cipher_with_spell(cipher);
                }
                Some(CipherOption::Discovered(cipher))
                    if self
                        .engine
                        .state()
                        .discovered_ciphers
                        .get(&cipher)
                        .is_some_and(|found| found.access().is_none()) =>
                {
                    self.decipher_cipher(cipher, None);
                }
                _ => {}
            },
        }
    }

    pub(in crate::app) fn decipher_cipher(&mut self, cipher: ContentId, foresight: Option<usize>) {
        if foresight.is_none()
            && let Some((roll, dc)) = self.engine.cipher_inspiration_preview(&cipher)
        {
            self.pending_inspiration = Some(PendingInspiration {
                action: InspirationAction::Cipher(cipher),
                roll,
                dc,
            });
            return;
        }
        let command = if let Some(roll_index) = foresight {
            GameCommand::DecipherCipherWithForesight { cipher, roll_index }
        } else {
            GameCommand::DecipherCipher { cipher }
        };
        self.finish_cipher_check(command);
    }

    pub(in crate::app) fn finish_cipher_check(&mut self, command: GameCommand) {
        let events = self.engine.dispatch_interactive(command);
        match events.iter().find(|event| {
            matches!(
                event,
                GameEvent::CipherDeciphered { .. } | GameEvent::CommandRejected { .. }
            )
        }) {
            Some(GameEvent::CipherDeciphered { roll, success, .. }) => {
                self.creation_message = Some(format!(
                    "Intelligence check: {}. {}",
                    roll.total,
                    if *success {
                        "Deciphered."
                    } else {
                        "The code remains unclear."
                    }
                ));
                if let Err(error) = self.persist_save() {
                    self.creation_message =
                        Some(format!("Check resolved, but saving failed: {error}"));
                }
            }
            Some(GameEvent::CommandRejected { reason }) => {
                self.creation_message = Some(reason.clone());
            }
            _ => {}
        }
    }

    pub(in crate::app) fn decipher_cipher_with_foresight(&mut self, index: usize) {
        if let Some(CipherOption::Discovered(cipher)) =
            self.cipher_options().get(self.cipher_selected).cloned()
            && self.engine.can_use_cipher_foresight(&cipher)
        {
            self.decipher_cipher(cipher, Some(index));
        }
    }

    pub(in crate::app) fn reveal_cipher_with_spell(&mut self, cipher: ContentId) {
        let Some(spell) = self.engine.cipher_reveal_spell(&cipher) else {
            return;
        };
        let slot_level = (spell.level > 0).then_some(spell.level);
        let events = self
            .engine
            .dispatch_interactive(GameCommand::DecipherCipherWithSpell { cipher, slot_level });
        match events.first() {
            Some(GameEvent::CipherSpellCast { .. }) => {
                self.creation_message = Some("The inscription is revealed.".into());
                self.cipher_selected = self
                    .cipher_selected
                    .min(self.cipher_options().len().saturating_sub(1));
                if let Err(error) = self.persist_save() {
                    self.creation_message = Some(format!("Spell cast, but saving failed: {error}"));
                }
            }
            Some(GameEvent::CommandRejected { reason }) => {
                self.creation_message = Some(reason.clone());
            }
            _ => {}
        }
    }

    pub(in crate::app) fn teach_cipher(&mut self, cipher: u64, actor: ContentId) {
        let events = self
            .engine
            .dispatch_interactive(GameCommand::Relationship(Box::new(
                storyforge_core::RelationshipCommand::TeachCipher { actor, cipher },
            )));
        match events.first() {
            Some(GameEvent::Relationship(_)) => {
                self.cipher_selected = self
                    .cipher_options()
                    .iter()
                    .position(|option| *option == CipherOption::Written(cipher))
                    .unwrap_or_default();
                self.creation_message = Some("Cipher taught.".into());
                if let Err(error) = self.persist_save() {
                    self.creation_message =
                        Some(format!("Cipher taught, but saving failed: {error}"));
                }
            }
            Some(GameEvent::CommandRejected { reason }) => {
                self.creation_message = Some(reason.clone());
            }
            _ => {}
        }
    }
}
