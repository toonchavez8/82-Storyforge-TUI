//! Route choice navigation, inventory, and shop commands.

use super::{
    ChaCha8Rng, GameCommand, GameEvent, GameState, RuntimeRules,
    handle_item_command_with_character, plan_item_use, shop_location_rejection,
};

pub(super) fn handle_choice_navigation(
    state: &GameState,
    command: &GameCommand,
    choice_count: usize,
) -> Vec<GameEvent> {
    if choice_count == 0 {
        return vec![GameEvent::CommandRejected {
            reason: "the active scene has no choices".to_owned(),
        }];
    }

    let previous = state.selected_choice;

    let current = match command {
        GameCommand::SelectNextChoice { .. } => (previous + 1) % choice_count,
        GameCommand::SelectPreviousChoice { .. } => {
            previous.checked_sub(1).unwrap_or(choice_count - 1)
        }
        _ => unreachable!("only navigation commands are passed to this helper"),
    };
    let next_turn = state.turn.saturating_add(1);
    vec![
        GameEvent::ChoiceSelectionChanged { previous, current },
        GameEvent::TurnAdvanced { turn: next_turn },
    ]
}

pub(super) fn handle_game_item_command(
    state: &GameState,
    runtime_rules: &RuntimeRules<'_>,
    rng: &mut ChaCha8Rng,
    command: &crate::ItemCommand,
) -> Vec<GameEvent> {
    if let crate::ItemCommand::UseItem { instance } = command {
        let mut candidate_rng = rng.clone();
        return match plan_item_use(state, runtime_rules, *instance, &mut candidate_rng) {
            Ok((events, _)) => {
                *rng = candidate_rng;
                events
            }
            Err(reason) => vec![GameEvent::Item(Box::new(
                crate::ItemEvent::ItemCommandRejected { reason },
            ))],
        };
    }
    let inventory_rules = runtime_rules.inventory;
    let loot_rules = runtime_rules.loot;
    let shop_id = match command {
        crate::ItemCommand::BuyItem { quote } => Some(quote.shop()),
        crate::ItemCommand::SellStack { quote }
        | crate::ItemCommand::SellUniqueItem { quote, .. } => Some(quote.shop()),
        _ => None,
    };
    if let Some(shop_id) = shop_id
        && let Some(reason) = shop_location_rejection(state, shop_id, runtime_rules.shop_locations)
    {
        return vec![GameEvent::Item(Box::new(
            crate::ItemEvent::ItemCommandRejected { reason },
        ))];
    }

    if let crate::ItemCommand::BuyItem { quote } = command
        && let Some(reason) = crate::commerce::purchase_access_rejection(state, quote)
    {
        return vec![GameEvent::Item(Box::new(
            crate::ItemEvent::ItemCommandRejected { reason },
        ))];
    }
    if let crate::ItemCommand::BuyItem { quote } = command
        && quote.regional_adjustment()
            != runtime_rules
                .social
                .regions
                .shop_adjustment(state, quote.shop())
    {
        return vec![GameEvent::Item(Box::new(
            crate::ItemEvent::ItemCommandRejected {
                reason: "regional shop prices have changed; request a new quote".into(),
            },
        ))];
    }

    let item_events = match command {
        crate::ItemCommand::TakeLoot { container } => vec![crate::loot::handle_loot_claim(
            state,
            inventory_rules,
            loot_rules,
            rng,
            container,
        )],
        crate::ItemCommand::BuyItem { quote } => vec![crate::commerce::handle_buy_item(
            &state.inventory,
            state.money,
            &state.shops,
            inventory_rules,
            quote,
        )],
        crate::ItemCommand::SellStack { quote } => vec![crate::commerce::handle_sell_item(
            &state.inventory,
            &state.equipment,
            state.money,
            &state.shops,
            inventory_rules,
            quote,
            None,
        )],
        crate::ItemCommand::SellUniqueItem { quote, instance } => {
            vec![crate::commerce::handle_sell_item(
                &state.inventory,
                &state.equipment,
                state.money,
                &state.shops,
                inventory_rules,
                quote,
                Some(*instance),
            )]
        }
        _ => handle_item_command_with_character(
            &state.inventory,
            &state.equipment,
            inventory_rules,
            state.character.as_ref(),
            command,
        ),
    };
    item_events
        .into_iter()
        .map(|event| GameEvent::Item(Box::new(event)))
        .collect()
}
