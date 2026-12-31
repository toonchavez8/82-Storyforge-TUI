//! Long-rest preparation and exchange workflows.

use super::super::{
    App, ContentId, GameCommand, GameEvent, LongRestCantripExchange, LongRestMasteryExchange,
    Screen, SpellDefinition, SpellPreparation, UiAction,
};

/// Unsaved spell, mastery, and recovery selections for a long rest.
#[derive(Debug, Clone)]
pub(crate) struct LongRestDraft {
    return_to: Screen,
    pub(crate) selected: usize,
    pub(crate) spells: Vec<ContentId>,
    pub(crate) mode: LongRestMode,
    pub(crate) exchange: Option<LongRestCantripExchange>,
    pub(crate) mastery_exchange: Option<LongRestMasteryExchange>,
    // Spell exchanges update prepared spells; weapon exchanges only update selections.
    mastery_exchange_is_spell: bool,
    mastery_replacement_was_prepared: bool,
    previous_cantrip: Option<ContentId>,
    previous_mastery: Option<(ContentId, ContentId)>,
    prepares_spells: bool,
}

/// The active step in long-rest preparation or a replacement choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LongRestMode {
    /// Choose spells to prepare for the coming day.
    Preparation,
    /// Choose a known cantrip to replace.
    PreviousCantrip,
    /// Choose the replacement cantrip.
    ReplacementCantrip,
    /// Choose a weapon mastery or spell mastery to replace.
    PreviousMastery,
    /// Choose the replacement mastery.
    ReplacementMastery,
}

/// Choice text shown by the shared long-rest spell and weapon mastery flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LongRestMasteryOption {
    pub(crate) id: ContentId,
    pub(crate) title: String,
    pub(crate) description: String,
}

impl App {
    pub(crate) fn long_rest_spell_options(&self) -> Vec<&SpellDefinition> {
        if self
            .long_rest
            .as_ref()
            .is_some_and(|draft| !draft.prepares_spells)
        {
            return Vec::new();
        }
        self.spellbook_entries()
            .into_iter()
            .filter(|spell| spell.level > 0)
            .collect()
    }

    pub(crate) fn long_rest_spell_title(&self, id: &ContentId) -> String {
        self.campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| &spell.id == id)
            })
            .map_or_else(|| id.to_string(), |spell| spell.title.clone())
    }

    pub(crate) fn long_rest_mastery_title(&self, id: &ContentId) -> String {
        self.campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .options
                    .iter()
                    .find(|option| &option.id == id)
            })
            .map_or_else(
                || self.long_rest_spell_title(id),
                |option| option.title.clone(),
            )
    }

    pub(crate) fn long_rest_cantrip_options(&self) -> Vec<&SpellDefinition> {
        let Some(draft) = &self.long_rest else {
            return Vec::new();
        };
        let Some(campaign) = &self.campaign else {
            return Vec::new();
        };
        let exchanges = self.engine.long_rest_cantrip_exchanges();
        campaign
            .ruleset
            .catalog
            .spells
            .iter()
            .filter(|spell| match draft.mode {
                LongRestMode::PreviousCantrip => exchanges
                    .iter()
                    .any(|exchange| exchange.previous == spell.id),
                LongRestMode::ReplacementCantrip => exchanges.iter().any(|exchange| {
                    Some(&exchange.previous) == draft.previous_cantrip.as_ref()
                        && exchange.replacement == spell.id
                }),
                LongRestMode::Preparation
                | LongRestMode::PreviousMastery
                | LongRestMode::ReplacementMastery => false,
            })
            .collect()
    }

    pub(crate) fn long_rest_cantrip_available(&self) -> bool {
        !self.engine.long_rest_cantrip_exchanges().is_empty()
    }

    pub(crate) fn long_rest_mastery_options(&self) -> Vec<LongRestMasteryOption> {
        let Some(draft) = &self.long_rest else {
            return Vec::new();
        };
        let Some(campaign) = &self.campaign else {
            return Vec::new();
        };
        let exchanges = self.engine.long_rest_mastery_exchanges();
        campaign
            .ruleset
            .catalog
            .options
            .iter()
            .filter(|option| {
                exchanges.iter().any(|exchange| match draft.mode {
                    LongRestMode::PreviousMastery => exchange.previous == option.id,
                    LongRestMode::ReplacementMastery => {
                        draft
                            .previous_mastery
                            .as_ref()
                            .is_some_and(|(category, previous)| {
                                category == &exchange.category && previous == &exchange.previous
                            })
                            && exchange.replacement == option.id
                    }
                    _ => false,
                })
            })
            .map(|option| LongRestMasteryOption {
                id: option.id.clone(),
                title: option.title.clone(),
                description: option.description.clone(),
            })
            .collect()
    }

    pub(crate) fn long_rest_mastery_available(&self) -> bool {
        !self.engine.long_rest_mastery_exchanges().is_empty()
    }

    pub(crate) fn long_rest_preparation_count(&self) -> usize {
        let Some(draft) = &self.long_rest else {
            return 0;
        };
        let Some(character) = self.engine.state().character.as_ref() else {
            return 0;
        };
        let Some(campaign) = &self.campaign else {
            return 0;
        };
        draft
            .spells
            .iter()
            .filter(|spell| {
                if let Some(exchange) = &draft.mastery_exchange {
                    if **spell == exchange.replacement {
                        return false;
                    }
                    if **spell == exchange.previous {
                        return true;
                    }
                }
                !campaign
                    .ruleset
                    .catalog
                    .is_always_prepared_spell(character, spell)
            })
            .count()
    }

    pub(crate) fn long_rest_transcript_actions(&self) -> Vec<String> {
        let Some(draft) = &self.long_rest else {
            return Vec::new();
        };
        if draft.mode != LongRestMode::Preparation {
            if matches!(
                draft.mode,
                LongRestMode::PreviousMastery | LongRestMode::ReplacementMastery
            ) {
                return self
                    .long_rest_mastery_options()
                    .iter()
                    .map(|option| option.title.clone())
                    .collect();
            }
            return self
                .long_rest_cantrip_options()
                .iter()
                .map(|spell| spell.title.clone())
                .collect();
        }
        let mut actions: Vec<_> = self
            .long_rest_spell_options()
            .iter()
            .map(|spell| {
                let status = if draft.spells.contains(&spell.id) {
                    "prepared"
                } else {
                    "unprepared"
                };
                format!("{} ({status})", spell.title)
            })
            .collect();
        if self.long_rest_cantrip_available() {
            actions.push("Exchange one cantrip".into());
        }
        if self.long_rest_mastery_available() && draft.mastery_exchange.is_none() {
            actions.push("Exchange one mastery choice".into());
        }
        if draft.exchange.is_some() || draft.mastery_exchange.is_some() {
            actions.push("Clear exchanges".into());
        }
        actions.push("Finish long rest".into());
        actions
    }

    pub(in crate::app) fn begin_long_rest(&mut self) {
        let prepares_spells = matches!(
            self.spellbook_preparation_policy(),
            Ok(Some(SpellPreparation::Prepared { .. }))
        );
        if !prepares_spells
            && !self.long_rest_cantrip_available()
            && !self.long_rest_mastery_available()
        {
            self.dispatch_world_command(GameCommand::Rest);
            return;
        }
        let Some(character) = self.engine.state().character.as_ref() else {
            return;
        };
        let spells = character.spellcasting.prepared_spells.clone();
        self.creation_message = if prepares_spells {
            self.engine.preview_long_rest_preparation(&spells).err()
        } else {
            None
        };
        self.long_rest = Some(LongRestDraft {
            return_to: self.screen,
            selected: 0,
            spells,
            mode: LongRestMode::Preparation,
            exchange: None,
            mastery_exchange: None,
            mastery_exchange_is_spell: false,
            mastery_replacement_was_prepared: false,
            previous_cantrip: None,
            previous_mastery: None,
            prepares_spells,
        });
        self.screen = Screen::LongRest;
    }

    pub(in crate::app) fn update_long_rest(&mut self, action: UiAction) {
        if self.long_rest.as_ref().is_some_and(|draft| {
            matches!(
                draft.mode,
                LongRestMode::PreviousMastery | LongRestMode::ReplacementMastery
            )
        }) {
            self.update_long_rest_mastery(action);
            return;
        }
        if self
            .long_rest
            .as_ref()
            .is_some_and(|draft| draft.mode != LongRestMode::Preparation)
        {
            self.update_long_rest_cantrips(action);
            return;
        }
        let option_count = self.long_rest_spell_options().len();
        let can_exchange = self.long_rest_cantrip_available();
        let can_master = self.long_rest_mastery_available();
        let Some(draft) = self.long_rest.as_mut() else {
            return;
        };
        match action {
            UiAction::MoveUp => draft.selected = draft.selected.saturating_sub(1),
            UiAction::MoveDown => {
                draft.selected = (draft.selected + 1).min(option_count.saturating_sub(1));
            }
            UiAction::Confirm => self.toggle_long_rest_spell(),
            UiAction::Rest => self.finish_long_rest(),
            UiAction::ContextAction if can_exchange => {
                draft.mode = LongRestMode::PreviousCantrip;
                draft.selected = 0;
            }
            UiAction::CastRitual if can_master => {
                if draft.mastery_exchange.is_some() {
                    self.creation_message =
                        Some("Clear the staged exchange before choosing another.".to_owned());
                } else {
                    draft.mode = LongRestMode::PreviousMastery;
                    draft.selected = 0;
                }
            }
            UiAction::RemoveSelection => {
                draft.exchange = None;
                draft.previous_cantrip = None;
                Self::clear_long_rest_mastery(draft);
                self.creation_message = None;
            }
            UiAction::Back => {
                self.screen = draft.return_to;
                self.long_rest = None;
                self.creation_message = None;
            }
            UiAction::Quit => self.should_quit = true,
            _ => {}
        }
    }

    pub(in crate::app) fn clear_long_rest_mastery(draft: &mut LongRestDraft) {
        if let Some(exchange) = draft.mastery_exchange.take() {
            if draft.mastery_exchange_is_spell {
                if !draft.mastery_replacement_was_prepared {
                    draft.spells.retain(|spell| spell != &exchange.replacement);
                }
                if !draft.spells.contains(&exchange.previous) {
                    draft.spells.push(exchange.previous);
                }
            }
            draft.mastery_replacement_was_prepared = false;
            draft.mastery_exchange_is_spell = false;
        }
        draft.previous_mastery = None;
    }

    pub(in crate::app) fn update_long_rest_mastery(&mut self, action: UiAction) {
        let options: Vec<_> = self
            .long_rest_mastery_options()
            .into_iter()
            .map(|option| option.id)
            .collect();
        let exchanges = self.engine.long_rest_mastery_exchanges();
        let Some(draft) = self.long_rest.as_mut() else {
            return;
        };
        match action {
            UiAction::MoveUp => draft.selected = draft.selected.saturating_sub(1),
            UiAction::MoveDown => {
                draft.selected = (draft.selected + 1).min(options.len().saturating_sub(1));
            }
            UiAction::Back => {
                draft.mode = LongRestMode::Preparation;
                draft.selected = 0;
                draft.previous_mastery = None;
            }
            UiAction::Confirm => {
                let Some(selected) = options.get(draft.selected).cloned() else {
                    return;
                };
                if draft.mode == LongRestMode::PreviousMastery {
                    if let Some(exchange) = exchanges
                        .iter()
                        .find(|exchange| exchange.previous == selected)
                    {
                        draft.previous_mastery = Some((exchange.category.clone(), selected));
                        draft.mode = LongRestMode::ReplacementMastery;
                    }
                } else if let Some((category, previous)) = draft.previous_mastery.take() {
                    if let Some(exchange) = exchanges.into_iter().find(|exchange| {
                        exchange.category == category
                            && exchange.previous == previous
                            && exchange.replacement == selected
                    }) {
                        let is_spell = self
                            .campaign
                            .as_ref()
                            .and_then(|campaign| {
                                campaign
                                    .ruleset
                                    .catalog
                                    .creation_categories
                                    .iter()
                                    .find(|definition| definition.id == exchange.category)
                            })
                            .is_some_and(|definition| {
                                definition.kind == storyforge_core::CharacterChoiceKind::Spell
                            });
                        if is_spell {
                            draft.mastery_replacement_was_prepared =
                                draft.spells.contains(&exchange.replacement);
                            draft.spells.retain(|spell| spell != &exchange.previous);
                            if !draft.spells.contains(&exchange.replacement) {
                                draft.spells.push(exchange.replacement.clone());
                            }
                        }
                        draft.mastery_exchange_is_spell = is_spell;
                        draft.mastery_exchange = Some(exchange);
                    }
                    draft.mode = LongRestMode::Preparation;
                }
                draft.selected = 0;
            }
            UiAction::Quit => self.should_quit = true,
            _ => {}
        }
    }

    pub(in crate::app) fn update_long_rest_cantrips(&mut self, action: UiAction) {
        let options: Vec<_> = self
            .long_rest_cantrip_options()
            .into_iter()
            .map(|spell| spell.id.clone())
            .collect();
        let Some(draft) = self.long_rest.as_mut() else {
            return;
        };
        match action {
            UiAction::MoveUp => draft.selected = draft.selected.saturating_sub(1),
            UiAction::MoveDown => {
                draft.selected = (draft.selected + 1).min(options.len().saturating_sub(1));
            }
            UiAction::Back => {
                draft.mode = LongRestMode::Preparation;
                draft.selected = 0;
                draft.previous_cantrip = None;
            }
            UiAction::Confirm => {
                let Some(selected) = options.get(draft.selected).cloned() else {
                    return;
                };
                match draft.mode {
                    LongRestMode::PreviousCantrip => {
                        draft.previous_cantrip = Some(selected);
                        draft.mode = LongRestMode::ReplacementCantrip;
                    }
                    LongRestMode::ReplacementCantrip => {
                        if let Some(previous) = draft.previous_cantrip.take() {
                            draft.exchange = Some(LongRestCantripExchange {
                                previous,
                                replacement: selected,
                            });
                        }
                        draft.mode = LongRestMode::Preparation;
                    }
                    LongRestMode::Preparation
                    | LongRestMode::PreviousMastery
                    | LongRestMode::ReplacementMastery => {}
                }
                draft.selected = 0;
            }
            UiAction::Quit => self.should_quit = true,
            _ => {}
        }
    }

    pub(in crate::app) fn toggle_long_rest_spell(&mut self) {
        let Some(draft) = self.long_rest.as_ref() else {
            return;
        };
        let Some(spell) = self
            .long_rest_spell_options()
            .get(draft.selected)
            .map(|spell| spell.id.clone())
        else {
            return;
        };
        let mastery = draft.mastery_exchange.as_ref();
        if mastery.is_some_and(|exchange| exchange.replacement == spell)
            || (self
                .engine
                .state()
                .character
                .as_ref()
                .is_some_and(|character| {
                    self.campaign.as_ref().is_some_and(|campaign| {
                        campaign
                            .ruleset
                            .catalog
                            .is_always_prepared_spell(character, &spell)
                    })
                })
                && mastery.is_none_or(|exchange| exchange.previous != spell))
        {
            self.creation_message = Some("This spell is always prepared.".to_owned());
            return;
        }
        let mut spells = draft.spells.clone();
        if spells.contains(&spell) {
            spells.retain(|id| id != &spell);
        } else {
            spells.push(spell);
        }
        self.creation_message = if let Some(exchange) = mastery {
            self.engine
                .preview_long_rest_mastery_exchange(
                    Some(&spells),
                    exchange,
                    draft.exchange.as_ref(),
                )
                .err()
        } else {
            self.engine.preview_long_rest_preparation(&spells).err()
        };
        if let Some(draft) = self.long_rest.as_mut() {
            draft.spells = spells;
        }
    }

    pub(in crate::app) fn finish_long_rest(&mut self) {
        let Some(draft) = self.long_rest.as_ref() else {
            return;
        };
        let command = if let Some(exchange) = &draft.mastery_exchange {
            GameCommand::RestWithMasteryExchange {
                spells: draft.prepares_spells.then(|| draft.spells.clone()),
                exchange: exchange.clone(),
                cantrip: draft.exchange.clone(),
            }
        } else {
            match (&draft.exchange, draft.prepares_spells) {
                (Some(exchange), prepares) => GameCommand::RestWithCantripExchange {
                    spells: prepares.then(|| draft.spells.clone()),
                    exchange: exchange.clone(),
                },
                (None, true) => GameCommand::RestWithPreparation {
                    spells: draft.spells.clone(),
                },
                (None, false) => GameCommand::Rest,
            }
        };
        let events = self.engine.dispatch_interactive(command);
        if let [GameEvent::CommandRejected { reason }] = events.as_slice() {
            self.creation_message = Some(reason.clone());
            return;
        }
        self.screen = draft.return_to;
        self.long_rest = None;
        self.sync_character_from_engine();
        self.creation_message = self.persist_save().err().map(|error| error.to_string());
    }
}
