//! Line-oriented interaction and scene presentation.

use super::{
    AbilityGenerationMethod, App, BorderMode, CreationStepKind, Event, FmtWrite, Focus, KeyCode,
    LongRestMode, Result, SceneDefinition, Screen, ShortRestMode, UiAction,
};

impl App {
    /// Applies a numbered choice in the line-oriented interface.
    pub(crate) fn transcript_select(&mut self, index: usize) -> bool {
        if self.content_notice.is_some() {
            if index == 0 {
                self.content_notice = None;
                return true;
            }
            return false;
        }
        if self.pending_inspiration.is_some() || self.pending_weapon_damage_rerolls.is_some() {
            return self.transcript_select_modal(index);
        }
        match self.screen {
            Screen::Creation => {
                self.creation_selected = index;
                if self.creation_step_is(CreationStepKind::AbilityScores)
                    && self.creation.draft.ability_generation
                        == Some(AbilityGenerationMethod::PointBuy)
                    && self.creation.draft.ability_scores.is_none()
                    && index < 6
                {
                    return true;
                }
                self.confirm_creation();
            }
            Screen::Story => {
                self.select_focus(Focus::Actions);
                let count = if self.engine.state().combat.is_some() {
                    self.combat_action_choice_count()
                } else {
                    self.visible_choice_count()
                };
                if index >= count {
                    return false;
                }
                let current = self.engine.state().selected_choice % count;
                let action = if index >= current {
                    UiAction::MoveDown
                } else {
                    UiAction::MoveUp
                };
                for _ in 0..index.abs_diff(current) {
                    self.update(action);
                }
                self.update(UiAction::Confirm);
            }
            Screen::Ciphers => {
                if self.cipher_editing.is_some() || index >= self.cipher_options().len() {
                    return false;
                }
                self.cipher_selected = index;
                self.confirm_cipher();
            }
            Screen::Campaign => {
                self.campaign_progress_selected = index;
                self.confirm_campaign_action();
            }
            Screen::Relationships => {
                self.relationship_selected = index;
                self.confirm_relationship_action();
            }
            Screen::Investigations => {
                if index >= self.investigation_sources().len() {
                    return false;
                }
                self.secret_selected = index;
                self.confirm_investigation(None);
            }
            Screen::Map => {
                return self.transcript_select_route(index);
            }
            Screen::Regions => {
                self.region_selected = index;
                self.confirm_regional_action();
            }
            Screen::Companions => {
                if index >= self.companion_options().len() {
                    return false;
                }
                self.companion_action_selected = index;
                self.confirm_companion_action();
            }
            Screen::CompanionPlanner => {
                self.companion_world_selected = index;
                self.confirm_companion_world();
            }
            Screen::LevelUp => {
                if let Some(workflow) = self.level_up.as_mut() {
                    workflow.selected = index;
                } else {
                    return false;
                }
                self.confirm_level_up_selection();
            }
            Screen::ShortRest => {
                return self.transcript_select_short_rest(index);
            }
            Screen::LongRest => return self.transcript_select_long_rest(index),
            _ => return false,
        }
        true
    }

    fn transcript_select_modal(&mut self, index: usize) -> bool {
        if self.pending_inspiration.is_some() {
            self.transcript_select_inspiration(index)
        } else {
            self.transcript_select_weapon_damage_reroll(index)
        }
    }

    pub(in crate::app) fn transcript_select_inspiration(&mut self, index: usize) -> bool {
        let Some(pending) = &self.pending_inspiration else {
            return false;
        };
        let dice_count = pending.roll.dice.len();
        let action = if index == 0 {
            UiAction::Confirm
        } else if index <= dice_count {
            let Ok(die) = u8::try_from(index - 1) else {
                return false;
            };
            UiAction::UseForesight(die)
        } else if index == dice_count + 1 {
            UiAction::Back
        } else {
            return false;
        };
        self.update(action);
        true
    }

    pub(in crate::app) fn transcript_select_route(&mut self, index: usize) -> bool {
        if self
            .engine
            .state()
            .world
            .as_ref()
            .is_some_and(|world| world.journey.is_some())
            || index >= self.available_routes().len()
        {
            return false;
        }
        self.world_route_selected = index;
        self.start_selected_travel();
        true
    }

    pub(in crate::app) fn transcript_select_short_rest(&mut self, index: usize) -> bool {
        let rows = if self
            .short_rest
            .as_ref()
            .is_some_and(|draft| draft.mode != ShortRestMode::Rest)
        {
            self.short_rest_exchange_spells().len()
        } else {
            self.engine.short_rest_hit_dice_choices().len()
                + self
                    .engine
                    .short_rest_slot_recovery_options()
                    .map_or(0, |options| options.available.len())
                + usize::from(!self.engine.short_rest_spell_exchanges().is_empty())
        };
        if index >= rows {
            return false;
        }
        let Some(draft) = self.short_rest.as_mut() else {
            return false;
        };
        draft.selected = index;
        self.update(UiAction::Confirm);
        true
    }

    pub(in crate::app) fn transcript_select_long_rest(&mut self, index: usize) -> bool {
        if index >= self.long_rest_transcript_actions().len() {
            return false;
        }
        let Some(draft) = &self.long_rest else {
            return false;
        };
        if draft.mode == LongRestMode::Preparation {
            let spells = self.long_rest_spell_options().len();
            let cantrip = self.long_rest_cantrip_available();
            let mastery = self.long_rest_mastery_available() && draft.mastery_exchange.is_none();
            let clear = draft.exchange.is_some() || draft.mastery_exchange.is_some();
            let mut cursor = spells;
            let action = if index < spells {
                self.long_rest.as_mut().unwrap().selected = index;
                UiAction::Confirm
            } else if cantrip && index == cursor {
                UiAction::ContextAction
            } else {
                cursor += usize::from(cantrip);
                if mastery && index == cursor {
                    UiAction::CastRitual
                } else {
                    cursor += usize::from(mastery);
                    if clear && index == cursor {
                        UiAction::RemoveSelection
                    } else {
                        UiAction::Rest
                    }
                }
            };
            self.update(action);
            true
        } else {
            let Some(draft) = self.long_rest.as_mut() else {
                return false;
            };
            draft.selected = index;
            self.update(UiAction::Confirm);
            true
        }
    }

    /// Sends a terminal key through the same input handler as the TUI.
    pub(crate) fn transcript_key(&mut self, code: KeyCode) {
        let key = crossterm::event::KeyEvent::new(code, crossterm::event::KeyModifiers::NONE);
        self.handle_event(&Event::Key(key));
    }

    /// Confirms the current action, focusing story choices when needed.
    pub(crate) fn transcript_confirm(&mut self) {
        if self.recovery_message.is_some() {
            self.should_quit = true;
            return;
        }
        if self.content_notice.is_some() {
            self.content_notice = None;
            return;
        }
        if self.screen == Screen::Story {
            self.select_focus(Focus::Actions);
        }
        self.update(UiAction::Confirm);
    }

    /// Persists the same autosave used by the interactive interface.
    pub(crate) fn transcript_save(&self) -> Result<()> {
        if self.content_warning_declined
            || self.content_notice.is_some()
            || self.recovery_message.is_some()
        {
            Ok(())
        } else {
            self.persist_save()
        }
    }

    /// Returns the currently visible portion of a scene's prose.
    pub(crate) fn visible_scene_text(&self, scene: &SceneDefinition) -> String {
        let text = self.scene_body(scene);
        let mut text = self.text_reveal.as_ref().map_or(text.clone(), |reveal| {
            text.chars().take(reveal.visible()).collect()
        });
        let auras = self.engine.visible_auras();
        if !auras.is_empty() {
            text.push_str("\n\nAuras");
            for aura in auras {
                let _ = write!(text, "\n{} · {:?}", aura.name, aura.disposition);
            }
        }
        text
    }

    /// Returns the scene's complete art, using the authored ASCII fallback when requested.
    pub(crate) fn scene_art(
        &self,
        scene: &SceneDefinition,
    ) -> Option<&storyforge_content::ArtAsset> {
        let campaign = self.campaign.as_ref()?;
        let art = campaign.art.get(scene.art.as_ref()?)?;
        if self.settings.border_mode == BorderMode::Ascii {
            art.ascii_fallback
                .as_ref()
                .and_then(|id| campaign.art.get(id))
                .or(Some(art))
        } else {
            Some(art)
        }
    }
}
