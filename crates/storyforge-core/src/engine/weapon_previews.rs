//! Non-mutating weapon attack previews for terminal choices.

use super::{CombatAction, GameCommand, GameEngine, GameEvent, RuntimeRules};

impl GameEngine {
    /// Previews a normal weapon strike without advancing gameplay or its RNG.
    ///
    /// The returned events use the same current rules and random position as a
    /// subsequent strike. A caller can inspect the initial damage dice, then
    /// submit a command that selects eligible dice to reroll. An optional
    /// Foresight index replaces the first attack roll in both preview and
    /// resolution.
    #[must_use]
    pub fn preview_weapon_strike(&self, foresight_roll_index: Option<usize>) -> Vec<GameEvent> {
        let action = CombatAction::WeaponStrike;
        let command = foresight_roll_index
            .map_or(GameCommand::CombatAction { action }, |roll_index| {
                GameCommand::CombatActionWithForesight { action, roll_index }
            });
        let mut rng = self.rng.clone();
        let runtime_rules = RuntimeRules {
            inventory: &self.inventory_rules,
            ruleset: &self.ruleset_catalog,
            loot: &self.loot_rules,
            magic: &self.magic_rules,
            crafting: &self.crafting_rules,
            quests: &self.quest_rules,
            social: &self.social_rules,
            campaign: &self.campaign_rules,
            living_world: Some(&self.living_world),
            shop_locations: self.shop_locations.as_ref(),
        };
        match super::validate_headmaster_control(&self.state, &self.ruleset_catalog, &command) {
            Ok(()) => {
                super::handle_command_with_rng(&self.state, &command, &runtime_rules, &mut rng)
            }
            Err(reason) => super::rejected_command(reason),
        }
    }
}
