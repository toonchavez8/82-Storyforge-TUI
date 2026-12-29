//! Open spell, inventory, crafting, and rest workflows.

use super::{App, Focus, GameCommand, Screen, ShopMode, Theme, UiAction};

impl App {
    pub(in crate::app) fn route_spell_panels(&mut self, action: UiAction) -> bool {
        match action {
            UiAction::OpenSpellbook
                if self.screen == Screen::Story
                    && self
                        .engine
                        .state()
                        .combat
                        .as_ref()
                        .is_some_and(|combat| combat.pending_protection_attack.is_some()) =>
            {
                self.creation_message =
                    Some("Resolve the Protection reaction before opening the spellbook.".into());
            }

            UiAction::OpenSpellbook if self.screen == Screen::Story => {
                self.screen = Screen::Spellbook;
                self.character_open = false;
                self.inventory_open = false;
                self.spellbook_selected = 0;
                self.spellbook_cast_pending = false;
                self.spellbook_cast_ritual = false;
                self.spellbook_cast_area_center_feet_from_player = None;
                self.spellbook_multi_targets.clear();
                self.spellbook_cast_condition = None;
                self.spellbook_cast_held_object = None;
                self.spellbook_cast_drop_direction = None;
                self.spellbook_cast_free_resource = None;
                self.spellbook_cast_slot = None;
                self.spellbook_cast_metamagic_options.clear();
                self.spellbook_cast_fierce_spell_level_increase = 0;
                self.spellbook_cast_resistant_spell_level_increase = 0;
                self.spellbook_metamagic_selection_open = false;
                self.spellbook_metamagic_cursor = 0;
                self.flexible_casting_draft = None;
                self.creation_message = None;
                self.select_focus(Focus::Actions);
            }

            UiAction::CastSpell if self.screen == Screen::Spellbook => {
                self.begin_spellbook_cast();
            }

            UiAction::CastRitual if self.screen == Screen::Spellbook => {
                self.begin_spellbook_ritual_cast();
            }

            UiAction::ToggleSpellTarget
                if self.screen == Screen::Spellbook && self.spellbook_cast_pending =>
            {
                self.toggle_spellbook_cast_target();
            }

            UiAction::OpenMetamagicSelection if self.screen == Screen::Spellbook => {
                self.toggle_spellbook_metamagic_selection();
            }

            UiAction::CycleFierceSpellIncrease if self.screen == Screen::Spellbook => {
                self.cycle_spellbook_fierce_spell_increase();
            }

            UiAction::CycleAreaCenter if self.screen == Screen::Spellbook => {
                self.cycle_spellbook_area_center();
            }

            UiAction::CycleConditionCurePrevious if self.screen == Screen::Spellbook => {
                self.cycle_spellbook_condition_cure(-1);
            }

            UiAction::CycleConditionCureNext if self.screen == Screen::Spellbook => {
                self.cycle_spellbook_condition_cure(1);
            }

            UiAction::FlexibleCasting if self.screen == Screen::Spellbook => {
                self.begin_flexible_casting();
            }

            UiAction::OpenLevelUp if self.screen == Screen::Story => self.open_level_up(),

            UiAction::CycleSelectionMode if self.screen == Screen::LevelUp => {
                self.cycle_level_up_mode();
            }

            UiAction::CycleSelectionMode
                if self.screen == Screen::Spellbook && self.flexible_casting_draft.is_some() =>
            {
                self.cycle_flexible_casting_mode();
            }

            UiAction::CycleSelectionMode
                if self.screen == Screen::Spellbook
                    && self.spellbook_cast_pending
                    && !self.spellbook_metamagic_selection_open =>
            {
                self.cycle_spellbook_cast_target();
            }

            UiAction::CycleSelectionMode
                if self.screen == Screen::Story
                    && self.selected_combat_action_targets().len() > 1 =>
            {
                self.cycle_combat_action_target();
            }

            UiAction::CycleSelectionMode if self.screen == Screen::Shop => {
                self.shop_mode = match self.shop_mode {
                    ShopMode::Buy => ShopMode::Sell,
                    ShopMode::Sell => ShopMode::Buy,
                };
                self.shop_selected = 0;
                self.shop_quantity = 1;
                self.creation_message = None;
            }

            _ => return self.route_rest_panels(action),
        }
        true
    }

    fn route_rest_panels(&mut self, action: UiAction) -> bool {
        match action {
            UiAction::OpenInventory | UiAction::ToggleInventory
                if self.screen == Screen::Inventory =>
            {
                self.screen = Screen::Story;
                self.select_focus(Focus::Actions);
            }

            UiAction::OpenCrafting if self.screen == Screen::Story => {
                self.screen = Screen::Crafting;
                self.character_open = false;
                self.inventory_open = false;
                self.crafting_selected = 0;
                self.crafting_deconstruction = false;
                self.deconstruction_slot = 1;
                self.creation_message = None;
                self.select_focus(Focus::Actions);
            }

            UiAction::AdvanceJourney | UiAction::Rest | UiAction::ShortRest
                if self.screen == Screen::LevelUp => {}

            UiAction::AdvanceJourney => self.dispatch_world_command(GameCommand::AdvanceJourney),

            UiAction::Wait if self.screen == Screen::Map => {
                self.screen = Screen::Wait;
                self.wait_selected = 3;
                self.wait_custom_minutes = None;
                self.creation_message = None;
                self.select_focus(Focus::Actions);
            }

            UiAction::Rest if self.screen == Screen::Spellbook && self.spellbook_cast_pending => {
                self.cycle_spellbook_resistant_spell_increase();
            }

            UiAction::Rest => self.begin_long_rest(),

            UiAction::ShortRest => self.begin_short_rest(),

            UiAction::UseMagicalAdrenaline => self.dispatch_magical_adrenaline(),

            UiAction::UseTacticalMind => self.dispatch_tactical_mind(),

            UiAction::UseActionSurge => self.dispatch_action_surge(),

            UiAction::OpenHelp => self.screen = Screen::Help,

            UiAction::NextTheme => {
                self.theme_id = self.theme_id.next();
                self.theme = Theme::for_id(self.theme_id);
            }
            _ => return false,
        }
        true
    }
}
