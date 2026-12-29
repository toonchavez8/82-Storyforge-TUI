//! Shared command adapters and campaign gates for the game engine.
//!
//! The command wrapper reconstructs the deterministic random stream, gathers
//! validated runtime rules, and rejects campaign or shop actions before their
//! events are committed. Replay uses this same path to check recorded commands.

use std::collections::BTreeMap;

use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::command_routing::handle_command_inner;
use super::{
    CraftingRules, GameCommand, GameEvent, GameState, InventoryRules, LootRules, MagicRules,
    QuestRules, RulesetCatalog, append_sunlight_turn_start, plan_foresight_refresh,
    rejected_command,
};

/// Borrowed rule catalogs used during one command dispatch.
pub(super) struct RuntimeRules<'a> {
    pub(super) inventory: &'a InventoryRules,
    pub(super) ruleset: &'a RulesetCatalog,
    pub(super) loot: &'a LootRules,
    pub(super) magic: &'a MagicRules,
    pub(super) crafting: &'a CraftingRules,
    pub(super) quests: &'a QuestRules,
    pub(super) social: &'a crate::SocialRules,
    pub(super) campaign: &'a crate::CampaignRules,
    pub(super) living_world: Option<&'a crate::simulation::LivingWorldDefinition>,
    pub(super) shop_locations: Option<&'a BTreeMap<crate::ContentId, crate::ContentId>>,
}

/// Converts a command into a list of game events.
///
/// This function contains the game's rules. It examines the current state
/// and decides which events should occur, but it does **not** mutate the
/// state itself.
///
/// Keeping event generation separate from event application makes the logic
/// easier to test and replay.
#[must_use]
pub fn handle_command(state: &GameState, command: &GameCommand) -> Vec<GameEvent> {
    handle_command_with_inventory_rules(state, command, &InventoryRules::default())
}

/// Converts a command into events using the active pack's inventory rules.
#[must_use]
pub fn handle_command_with_inventory_rules(
    state: &GameState,
    command: &GameCommand,
    inventory_rules: &InventoryRules,
) -> Vec<GameEvent> {
    let mut rng = ChaCha8Rng::seed_from_u64(state.rng_seed);
    for _ in 0..state.rng_counter {
        let _ = rng.next_u32();
    }
    handle_command_with_rng(
        state,
        command,
        &RuntimeRules {
            inventory: inventory_rules,
            ruleset: &RulesetCatalog::default(),
            loot: &LootRules::default(),
            magic: &MagicRules::default(),
            crafting: &CraftingRules::default(),
            quests: &QuestRules::default(),
            social: &crate::SocialRules::default(),
            campaign: &crate::CampaignRules::default(),
            living_world: None,
            shop_locations: None,
        },
        &mut rng,
    )
}

pub(super) fn headmaster_alignment<'a>(
    state: &GameState,
    ruleset: &'a RulesetCatalog,
) -> Option<&'a str> {
    crate::lunar_transformation_alignment(state.character.as_ref()?, ruleset, state.world.as_ref())
}

pub(super) fn configure_carrying_weights(
    inventory: &mut InventoryRules,
    state: &GameState,
    ruleset: &RulesetCatalog,
) {
    let weights = &ruleset.inventory_weights_half_pounds;
    let limit = if weights.is_empty() {
        None
    } else {
        state.character.as_ref().map(|character| {
            crate::physical::character_size(character, ruleset)
                .and_then(|size| crate::physical::carrying_limits(character, ruleset, size))
                .ok()
                .flatten()
                .map_or(0, |limits| limits.carry_half_pounds)
        })
    };
    inventory.set_carrying_weights(weights, limit);
}

pub(super) fn validate_headmaster_control(
    state: &GameState,
    ruleset: &RulesetCatalog,
    command: &GameCommand,
) -> Result<(), String> {
    let autonomous_companion = matches!(command, GameCommand::Companion(command)
        if matches!(command.as_ref(), crate::CompanionCommand::ActAutonomous { .. }));
    if headmaster_alignment(state, ruleset).is_some()
        && !autonomous_companion
        && !matches!(
            command,
            GameCommand::HeadmasterAction(_)
                | GameCommand::SelectNextChoice { .. }
                | GameCommand::SelectPreviousChoice { .. }
        )
    {
        return Err("the transformed character is under Headmaster control".into());
    }
    Ok(())
}

/// Converts a command into events while enforcing campaign pack access.
pub(super) fn handle_command_with_rng(
    state: &GameState,
    command: &GameCommand,
    runtime_rules: &RuntimeRules<'_>,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    if state.short_rest_hit_dice_spent.is_some()
        && !matches!(
            command,
            GameCommand::SpendShortRestHitDie
                | GameCommand::SpendShortRestHitDieOf { .. }
                | GameCommand::ShortRest
                | GameCommand::ShortRestWithSlotRecovery { .. }
                | GameCommand::ShortRestWithSpellExchange { hit_dice: 0, .. }
        )
    {
        return rejected_command("finish the current short rest first".to_owned());
    }
    if let GameCommand::StartTravel { journey } | GameCommand::StartTravelAtPace { journey, .. } =
        command
        && !runtime_rules.campaign.content_available(state, &journey.to)
    {
        return rejected_command("the destination's campaign pack is locked".into());
    }
    let mut candidate_rng = rng.clone();
    let mut events = handle_command_inner(state, command, runtime_rules, &mut candidate_rng);
    if let Err(reason) =
        append_sunlight_turn_start(&mut events, state, runtime_rules, &mut candidate_rng)
    {
        return rejected_command(reason);
    }
    if events
        .iter()
        .any(|event| matches!(event, GameEvent::Rested { .. }))
        && !events
            .iter()
            .any(|event| matches!(event, GameEvent::ForesightRefreshed { .. }))
        && let Some(refresh) =
            plan_foresight_refresh(state, runtime_rules.ruleset, &mut candidate_rng)
    {
        events.push(refresh);
    }
    let transitioning = matches!(command, GameCommand::Campaign(command)
        if matches!(command.as_ref(), crate::CampaignCommand::ConfirmTransition));
    if !transitioning
        && events.iter().any(|event| {
            let destination = match event {
                GameEvent::SceneEntered { to, .. } => Some(to),
                GameEvent::TravelCompleted { location, .. } => Some(location),
                _ => None,
            };
            destination.is_some_and(|id| !runtime_rules.campaign.content_available(state, id))
        })
    {
        return rejected_command("the destination's campaign pack is locked".into());
    }
    if !matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
        *rng = candidate_rng;
    }
    events
}

pub(super) fn shop_location_rejection(
    state: &GameState,
    shop_id: &crate::ContentId,
    locations: Option<&BTreeMap<crate::ContentId, crate::ContentId>>,
) -> Option<String> {
    if let Some(shop) = state.shops.get(shop_id)
        && !shop.opening_hours().is_empty()
    {
        let Some(world) = state.world.as_ref() else {
            return Some("shop transactions require an initialized world".to_owned());
        };
        if !shop.is_open(world.clock) {
            let next = shop
                .next_open(world.clock)
                .map_or_else(|| "unknown".to_owned(), crate::WorldClock::display);
            return Some(format!("shop `{shop_id}` is closed; next opening: {next}"));
        }
    }
    let locations = locations?;
    let Some(required_location) = locations.get(shop_id) else {
        return Some(format!(
            "shop `{shop_id}` is not defined by the active campaign"
        ));
    };
    let Some(world) = state.world.as_ref() else {
        return Some("shop transactions require an initialized world".to_owned());
    };
    if world.journey.is_some() {
        return Some("shop transactions are unavailable during travel".to_owned());
    }
    if &world.current_location != required_location {
        return Some(format!(
            "shop `{shop_id}` is only available at location `{required_location}`"
        ));
    }
    None
}

#[cfg(test)]
mod shop_hours_tests {
    use super::shop_location_rejection;
    use crate::{
        ContentId, GameState, Shop, WorldClock, WorldState,
        simulation::{Weekday, WeeklyHours},
    };

    #[test]
    fn transactions_are_rejected_outside_opening_hours() {
        let id = |value| ContentId::new(value).unwrap();
        let shop_id = id("test.shop");
        let mut state = GameState::new(id("test.scene"));
        state.world = Some(WorldState::new(id("test.hall"), true, vec![]));
        state.shops.insert(
            shop_id.clone(),
            Shop::new(shop_id.clone()).with_opening_hours(vec![WeeklyHours {
                weekdays: vec![Weekday::Monday],
                opens: 480,
                closes: 1080,
            }]),
        );
        assert!(shop_location_rejection(&state, &shop_id, None).is_some());
        state.world.as_mut().unwrap().clock = WorldClock { total_minutes: 480 };
        assert!(shop_location_rejection(&state, &shop_id, None).is_none());
    }
}
