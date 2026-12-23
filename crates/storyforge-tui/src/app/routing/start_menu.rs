//! Handle start-menu selection.

use super::{App, CampaignLaunchMode, Screen, StartMenuPage, UiAction};

impl App {
    pub(in crate::app) fn route_start_menu(&mut self, action: UiAction) -> bool {
        match action {
            UiAction::MoveUp
                if self.screen == Screen::StartMenu
                    && self.start_menu_page == StartMenuPage::Home =>
            {
                self.start_menu_selected = self.start_menu_selected.saturating_sub(1);
            }
            UiAction::MoveDown
                if self.screen == Screen::StartMenu
                    && self.start_menu_page == StartMenuPage::Home =>
            {
                self.start_menu_selected = self.start_menu_selected.saturating_add(1).min(2);
            }
            UiAction::MoveUp
                if self.screen == Screen::StartMenu
                    && matches!(self.start_menu_page, StartMenuPage::Campaigns(_)) =>
            {
                self.campaign_selected = self.campaign_selected.saturating_sub(1);
            }
            UiAction::MoveDown
                if self.screen == Screen::StartMenu
                    && matches!(self.start_menu_page, StartMenuPage::Campaigns(_)) =>
            {
                self.campaign_selected = self
                    .campaign_selected
                    .saturating_add(1)
                    .min(self.campaign_choices.len().saturating_sub(1));
            }
            UiAction::Confirm
                if self.screen == Screen::StartMenu
                    && self.start_menu_page == StartMenuPage::Home =>
            {
                match self.start_menu_selected {
                    0 => self.start_menu_page = StartMenuPage::Campaigns(CampaignLaunchMode::New),
                    1 => self.start_menu_page = StartMenuPage::Campaigns(CampaignLaunchMode::Load),
                    _ => self.should_quit = true,
                }
                self.campaign_selected = 0;
                self.creation_message = None;
            }
            UiAction::Confirm
                if self.screen == Screen::StartMenu
                    && let StartMenuPage::Campaigns(mode) = self.start_menu_page =>
            {
                self.confirm_campaign_selection(mode);
            }
            UiAction::Back
                if self.screen == Screen::StartMenu
                    && self.start_menu_page == StartMenuPage::Home =>
            {
                self.should_quit = true;
            }
            UiAction::Back
                if self.screen == Screen::StartMenu
                    && matches!(self.start_menu_page, StartMenuPage::Campaigns(_)) =>
            {
                self.start_menu_page = StartMenuPage::Home;
                self.campaign_selected = 0;
                self.creation_message = None;
            }
            UiAction::Back if self.dice_tray.open => {
                self.dice_tray.open = false;
            }
            _ => return false,
        }
        true
    }
}
