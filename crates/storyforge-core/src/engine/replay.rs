//! Applies recorded events in order and validates their state transitions.

use std::collections::BTreeMap;

use super::{
    CraftingRules, GameEvent, GameState, InventoryRules, LootRules, MagicRules, QuestRules,
    RulesetCatalog,
};

mod campaign;
mod crafting;
mod magic;
pub(in crate::engine) mod social_harm;
mod spell_cast;
mod transitions;
pub use campaign::apply_events_with_campaign_rules;
pub(super) use crafting::{
    plan_item_use, replay_craft_completion, replay_craft_inspiration, replay_item_use,
};
pub(super) use magic::{
    apply_combat_condition_resisted_event, apply_foresight_event, apply_hostile_spell_cast_event,
    available_condition_resistance_resource, condition_resistance_for_cast,
};
pub(crate) use spell_cast::rng_from_state;
pub(super) use spell_cast::{
    command_for_delayed_spell_check, consume_free_spell_cast, consume_metamagic_resources,
    player_casting_restrictions, replay_command_batch, replay_targeted_spell_cast,
    validate_casting_components, validate_free_spell_cast_resource_for_resolution,
    validate_magic_command_free_cast, validate_metamagic_resources,
};
pub(super) use transitions::apply_events_with_magic_rules_and_shop_locations;

/// Applies previously generated events to the game state.
///
/// This function is intentionally "dumb." It does not make gameplay decisions;
/// it simply updates the state to reflect the supplied events.
///
/// This compatibility helper uses empty inventory rules. Use
/// [`apply_events_with_inventory_rules`] when applying pack-defined item events.
///
/// # Parameters
///
/// * `state` - Game state to update.
/// * `events` - Events to apply in chronological order.
pub fn apply_events(state: &mut GameState, events: &[GameEvent]) {
    apply_events_with_inventory_rules(state, events, &InventoryRules::default());
}

/// Applies game events using the active content pack's inventory rules.
///
/// # Parameters
///
/// * `state` - Game state to update.
/// * `events` - Events to apply in chronological order.
/// * `inventory_rules` - Validated rules used to check item event replays.
pub fn apply_events_with_inventory_rules(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
) {
    apply_events_with_game_rules(state, events, inventory_rules, &LootRules::default());
}

/// Applies events using the active pack's inventory and loot rules.
///
/// This is the replay counterpart to [`crate::GameEngine::new_with_loot_rules`].
pub fn apply_events_with_game_rules(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
) {
    apply_events_with_magic_rules(
        state,
        events,
        inventory_rules,
        loot_rules,
        &RulesetCatalog::default(),
        &MagicRules::default(),
    );
}

/// Applies events and regenerates crafting completions from the saved random stream.
pub fn apply_events_with_crafting_rules(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    crafting_rules: &CraftingRules,
) {
    apply_events_with_crafting_and_shop_locations(
        state,
        events,
        inventory_rules,
        loot_rules,
        ruleset_catalog,
        magic_rules,
        crafting_rules,
        None,
        &QuestRules::default(),
    );
}

/// Applies a full event batch using the active campaign's crafting and quest rules.
#[expect(
    clippy::too_many_arguments,
    reason = "replay must receive the same validated catalogs as the producing engine"
)]
pub fn apply_events_with_crafting_and_quest_rules(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    crafting_rules: &CraftingRules,
    quest_rules: &QuestRules,
) {
    apply_events_with_crafting_and_shop_locations(
        state,
        events,
        inventory_rules,
        loot_rules,
        ruleset_catalog,
        magic_rules,
        crafting_rules,
        None,
        quest_rules,
    );
}

/// Applies a full event batch using crafting, quest, and campaign shop rules.
#[expect(
    clippy::too_many_arguments,
    reason = "replay must receive the same validated catalogs as the producing engine"
)]
pub fn apply_events_with_crafting_quest_rules_and_shop_locations(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    crafting_rules: &CraftingRules,
    quest_rules: &QuestRules,
    shop_locations: &BTreeMap<crate::ContentId, crate::ContentId>,
) {
    apply_events_with_crafting_and_shop_locations(
        state,
        events,
        inventory_rules,
        loot_rules,
        ruleset_catalog,
        magic_rules,
        crafting_rules,
        Some(shop_locations),
        quest_rules,
    );
}

/// Applies events using campaign shop locations as part of commerce replay.
///
/// Events for purchases or sales are ignored if the shop is not defined by
/// `shop_locations`, the world is unavailable, travel is active, or the player
/// is no longer at the shop's location. Pass the same map used to configure the
/// [`crate::GameEngine`] that produced the event batch.
#[expect(
    clippy::too_many_arguments,
    reason = "shop-aware replay takes the same validated rule catalogs as the producing engine"
)]
pub fn apply_events_with_crafting_rules_and_shop_locations(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    crafting_rules: &CraftingRules,
    shop_locations: &BTreeMap<crate::ContentId, crate::ContentId>,
) {
    apply_events_with_crafting_and_shop_locations(
        state,
        events,
        inventory_rules,
        loot_rules,
        ruleset_catalog,
        magic_rules,
        crafting_rules,
        Some(shop_locations),
        &QuestRules::default(),
    );
}

#[expect(
    clippy::too_many_arguments,
    reason = "replay must receive every catalog needed to regenerate and validate event batches"
)]
fn apply_events_with_crafting_and_shop_locations(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    crafting_rules: &CraftingRules,
    shop_locations: Option<&BTreeMap<crate::ContentId, crate::ContentId>>,
    quest_rules: &QuestRules,
) {
    apply_events_with_social_rules(
        state,
        events,
        inventory_rules,
        loot_rules,
        ruleset_catalog,
        magic_rules,
        crafting_rules,
        shop_locations,
        quest_rules,
        &crate::SocialRules::default(),
    );
}

/// Replays a batch using the same social catalogs as the producing engine.
#[expect(
    clippy::too_many_arguments,
    reason = "replay requires the active campaign catalogs"
)]
pub fn apply_events_with_social_rules(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    crafting_rules: &CraftingRules,
    shop_locations: Option<&BTreeMap<crate::ContentId, crate::ContentId>>,
    quest_rules: &QuestRules,
    social_rules: &crate::SocialRules,
) {
    apply_events_with_campaign_rules(
        state,
        events,
        inventory_rules,
        loot_rules,
        ruleset_catalog,
        magic_rules,
        crafting_rules,
        shop_locations,
        quest_rules,
        social_rules,
        &crate::CampaignRules::default(),
    );
}

/// Applies events and rechecks magic events against the active ruleset and profile.
///
/// This is the replay counterpart to [`crate::GameEngine::new_with_magic_rules`].
pub fn apply_events_with_magic_rules(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
) {
    apply_events_with_crafting_and_shop_locations(
        state,
        events,
        inventory_rules,
        loot_rules,
        ruleset_catalog,
        magic_rules,
        &CraftingRules::default(),
        None,
        &QuestRules::default(),
    );
}
