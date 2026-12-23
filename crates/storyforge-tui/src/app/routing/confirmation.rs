//! Confirm selections and resolve remaining dashboard actions.

use super::{App, Focus, QuestSchoolCommand, Screen, UiAction};

impl App {
    #[expect(
        clippy::too_many_lines,
        reason = "ordered action guards keep this screen group's navigation together"
    )]
    pub(in crate::app) fn route_confirmation(&mut self, action: UiAction) -> bool {
        match action {
            UiAction::UseForesight(index)
                if self.screen == Screen::Story && self.focus == Focus::Actions =>
            {
                self.confirm_story_choice_with_foresight(Some(usize::from(index)), false);
            }
            UiAction::UseOpponentForesight(index)
                if self.screen == Screen::Story && self.focus == Focus::Actions =>
            {
                self.confirm_story_choice_with_foresight(Some(usize::from(index)), true);
            }
            UiAction::Confirm if self.screen == Screen::Story && self.focus == Focus::Actions => {
                self.confirm_story_choice();
            }
            UiAction::Confirm if self.screen == Screen::Map && self.focus == Focus::Actions => {
                self.start_selected_travel();
            }
            UiAction::Confirm
                if self.screen == Screen::Crafting && self.focus == Focus::Actions =>
            {
                self.confirm_crafting_recipe();
            }
            UiAction::Confirm if self.screen == Screen::Inventory => {
                self.activate_inventory_selection();
            }
            UiAction::Confirm if self.screen == Screen::Shop => {
                self.confirm_shop_selection();
            }
            UiAction::Confirm if self.screen == Screen::Spellbook => {
                if self.spellbook_metamagic_selection_open {
                    self.toggle_spellbook_metamagic_choice();
                } else if self.flexible_casting_draft.is_some() {
                    self.confirm_flexible_casting();
                } else if self.spellbook_cast_pending {
                    self.confirm_spellbook_cast();
                } else {
                    self.explain_spell_preparation();
                }
            }
            UiAction::Confirm if self.screen == Screen::LevelUp => {
                self.confirm_level_up_selection();
            }
            UiAction::RemoveSelection if self.screen == Screen::LevelUp => {
                self.remove_level_up_selection();
            }
            UiAction::Confirm if self.screen == Screen::RecipeChoices => {
                self.confirm_deferred_recipe();
            }
            UiAction::Confirm if self.screen == Screen::Ciphers => {
                self.confirm_cipher();
            }
            UiAction::Confirm if self.screen == Screen::MetamorphMagic => {
                self.confirm_metamorph_magic();
            }
            UiAction::Confirm if self.screen == Screen::ConditionAppearance => {
                if self.appearance_editor.editing {
                    self.save_condition_appearance();
                } else {
                    self.edit_condition_appearance();
                }
            }
            UiAction::Confirm if self.screen == Screen::WorldConditions => {
                self.dismiss_selected_world_condition();
            }
            UiAction::Confirm if self.screen == Screen::School => {
                if let Some(session) = self.selected_class_id() {
                    self.dispatch_class_command(QuestSchoolCommand::AttendClass { session }, true);
                }
            }
            UiAction::Confirm if self.screen == Screen::Puzzles => self.confirm_puzzle_action(),
            UiAction::Confirm if self.screen == Screen::Relationships => {
                self.confirm_relationship_action();
            }
            UiAction::Confirm if self.screen == Screen::Factions => self.confirm_faction_action(),
            UiAction::Confirm if self.screen == Screen::Regions => self.confirm_regional_action(),
            UiAction::Confirm if self.screen == Screen::CompanionPlanner => {
                self.confirm_companion_world();
            }
            UiAction::Confirm if self.screen == Screen::Companions => {
                self.confirm_companion_action();
            }
            UiAction::Confirm if self.screen == Screen::Campaign => self.confirm_campaign_action(),
            UiAction::Confirm if self.screen == Screen::Investigations => {
                self.confirm_investigation(None);
            }
            UiAction::Confirm if self.screen == Screen::Exams => self.confirm_exam_action(None),
            UiAction::Confirm if self.screen == Screen::Wait => self.confirm_wait(),
            UiAction::Confirm if self.screen == Screen::Resources => {
                self.gather_selected_resource();
            }
            UiAction::ExcuseClass if self.screen == Screen::School => {
                if let Some(session) = self.selected_class_id() {
                    self.dispatch_class_command(QuestSchoolCommand::ExcuseClass { session }, false);
                }
            }
            UiAction::ContextAction if self.screen == Screen::School => {
                if let Some(session) = self.selected_class_id() {
                    self.dispatch_class_command(QuestSchoolCommand::SkipClass { session }, false);
                }
            }
            UiAction::ContextAction if self.screen == Screen::Shop => self.preview_shop_opening(),
            UiAction::ContextAction
                if self.screen == Screen::Map
                    && self.travel_pace_rules().is_some()
                    && self
                        .engine
                        .state()
                        .world
                        .as_ref()
                        .is_some_and(|world| world.journey.is_none()) =>
            {
                self.travel_pace = self.travel_pace.next();
            }
            UiAction::ContextAction if self.screen == Screen::Crafting => {
                self.crafting_deconstruction = !self.crafting_deconstruction;
                self.crafting_selected = 0;
                self.creation_message = None;
            }
            UiAction::ContextAction if self.screen == Screen::Inventory => {
                self.unattune_inventory_selection();
            }
            UiAction::EquipOffhandWeapon if self.screen == Screen::Inventory => {
                self.equip_inventory_offhand();
            }
            UiAction::IdentifyMagicItem if self.screen == Screen::Inventory => {
                self.stage_magic_item_identification();
            }
            UiAction::ContextAction if self.screen == Screen::Story => {
                self.open_world_conditions();
            }

            // j/k move focus around the dashboard ring. Left/right fall back to
            // the same focus motion when the focused panel has no horizontal
            // layout, so these arms intentionally share a body.
            UiAction::FocusNext | UiAction::MoveRight => {
                let next = self.next_focus();
                self.select_focus(next);
            }
            UiAction::FocusPrevious | UiAction::MoveLeft => {
                let previous = self.previous_focus();
                self.select_focus(previous);
            }

            // i opens the inventory sidebar and focuses it. Pressing i again
            // closes it and returns focus to the Actions panel.
            UiAction::ToggleInventory if self.screen == Screen::Creation => {
                self.character_open = false;
                self.creation_details_open = !self.creation_details_open;
            }

            UiAction::ToggleInventory => {
                self.character_open = false;
                self.inventory_open = !self.inventory_open;
                if self.inventory_open {
                    self.select_focus(Focus::Inventory);
                } else {
                    self.select_focus(Focus::Actions);
                }
            }

            // Any unhandled movement or confirm/none action does nothing for now.
            // Story scrolling, character sheet paging, and log scrolling now live
            // in `scroll_up`/`scroll_down`.
            UiAction::MoveUp => self.scroll_up(),
            UiAction::MoveDown => self.scroll_down(),
            UiAction::Confirm if self.screen == Screen::Creation => self.confirm_creation(),
            UiAction::Wait
            | UiAction::OpenSchool
            | UiAction::OpenPlanner
            | UiAction::OpenResources
            | UiAction::OpenPuzzles
            | UiAction::OpenExams
            | UiAction::OpenCohorts
            | UiAction::OpenRelationships
            | UiAction::OpenFactions
            | UiAction::OpenRegions
            | UiAction::OpenCompanions
            | UiAction::OpenCompanionPlanner
            | UiAction::OpenCampaign
            | UiAction::OpenInvestigations
            | UiAction::ExcuseClass
            | UiAction::OpenCrafting
            | UiAction::OpenMetamorphMagic
            | UiAction::OpenConditionAppearance
            | UiAction::OpenCiphers
            | UiAction::OpenDeferredRecipes
            | UiAction::Confirm
            | UiAction::OpenInventory
            | UiAction::IdentifyMagicItem
            | UiAction::OpenShop
            | UiAction::OpenSpellbook
            | UiAction::CastSpell
            | UiAction::CastRitual
            | UiAction::FlexibleCasting
            | UiAction::OpenMetamagicSelection
            | UiAction::CycleFierceSpellIncrease
            | UiAction::CycleAreaCenter
            | UiAction::CycleConditionCurePrevious
            | UiAction::CycleConditionCureNext
            | UiAction::OpenLevelUp
            | UiAction::CycleSelectionMode
            | UiAction::RemoveSelection
            | UiAction::ContextAction
            | UiAction::EquipOffhandWeapon
            | UiAction::UseForesight(_)
            | UiAction::UseOpponentForesight(_)
            | UiAction::None => {}
            _ => return false,
        }
        true
    }
}
