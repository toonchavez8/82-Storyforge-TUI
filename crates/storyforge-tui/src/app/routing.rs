//! Routes UI actions to the active screen and workflow.

mod back;
mod confirmation;
mod creation_navigation;
mod panels;
mod selection;
mod spell_panels;
mod start_menu;
mod world_navigation;

use super::{
    App, CampaignLaunchMode, CreationCommand, CreationStepKind, Focus, GameCommand, GameEvent,
    LevelUpMode, QuestSchoolCommand, Screen, ShopMode, StartMenuPage, Theme, UiAction,
    WAIT_DURATIONS,
};

impl App {
    /// Applies a semantic UI action, preserving the priority of active panels.
    pub(in crate::app) fn update(&mut self, action: UiAction) {
        if self.pending_weapon_damage_rerolls.is_some() {
            self.resolve_weapon_damage_reroll_action(action);
            return;
        }
        if self.pending_inspiration.is_some() {
            self.resolve_inspiration_action(action);
            return;
        }
        if self.pending_combat_foresight.is_some()
            && !matches!(
                action,
                UiAction::Confirm | UiAction::UseForesight(_) | UiAction::UseOpponentForesight(_)
            )
        {
            self.pending_combat_foresight = None;
            self.creation_message = None;
            if action == UiAction::Back {
                return;
            }
        }
        if self.pending_combat_action.is_some() && action != UiAction::Confirm {
            self.pending_combat_action = None;
            self.creation_message = None;
            if action == UiAction::Back {
                return;
            }
        }
        if self.screen == Screen::Inventory
            && let Some(item) = self.identification_pending
        {
            match action {
                UiAction::Back => {
                    self.identification_pending = None;
                    self.creation_message = None;
                }
                UiAction::MoveLeft => {
                    self.identification_slot = self.identification_slot.saturating_sub(1).max(1);
                    self.creation_message = None;
                }
                UiAction::MoveRight => {
                    self.identification_slot = self.identification_slot.saturating_add(1).min(9);
                    self.creation_message = None;
                }
                UiAction::Confirm => self.confirm_magic_item_identification(item),
                _ => {}
            }
            return;
        }
        if self.screen == Screen::Ciphers && self.cipher_editing.is_some() {
            match action {
                UiAction::Confirm => self.confirm_cipher(),
                UiAction::Back => {
                    self.cipher_editing = None;
                    self.cipher_input.clear();
                    self.cipher_title.clear();
                    self.creation_message = None;
                }
                _ => {}
            }
            return;
        }
        if self.screen == Screen::LongRest {
            self.update_long_rest(action);
            return;
        }
        if self.screen == Screen::ShortRest {
            self.update_short_rest(action);
            return;
        }
        if self.route_start_menu(action) {
            return;
        }
        if self.route_panels(action) {
            return;
        }
        if self.route_spell_panels(action) {
            return;
        }
        if self.route_back(action) {
            return;
        }
        if self.route_creation_navigation(action) {
            return;
        }
        if self.route_world_navigation(action) {
            return;
        }
        if self.route_selection(action) {
            return;
        }
        self.route_confirmation(action);
    }
}
