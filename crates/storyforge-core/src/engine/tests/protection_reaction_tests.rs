//! Protection eligibility, pre-roll choice, save/resume, and replay coverage.

use super::{
    AtomicEffect, CombatAction, CombatState, CombatTarget, ContentId, DiceGroup, DiceRollRequest,
    Equipment, EquipmentSlot, FeatureDefinition, GameCommand, GameEngine, GameEvent, Inventory,
    ItemQuality, LootRules, RollMode, apply_events_with_magic_rules, combat_character,
    weapon_strike_engine,
};
use crate::{AllyId, BattlefieldDefinition, DuelAllyDefinition};

const ALLY: AllyId = AllyId(73);

fn protection_engine(
    seed: u64,
    has_style: bool,
    has_shield: bool,
    ally_position_feet: i32,
    attacker_visible: bool,
) -> GameEngine {
    let mut engine = weapon_strike_engine(5, seed, false);
    let style_id = ContentId::new("test.feature.fighting-style-protection").unwrap();
    engine.ruleset_catalog.features.push(FeatureDefinition {
        id: style_id.clone(),
        title: "Protection".to_owned(),
        description: "Use a shield and reaction to protect a nearby ally.".to_owned(),
        prerequisites: Vec::new(),
        effects: vec![AtomicEffect::ProtectionReaction],
    });
    if has_style {
        engine
            .state
            .character
            .as_mut()
            .unwrap()
            .features
            .insert(style_id);
    }
    engine.state.player_character = Some(combat_character(20, 0));

    if has_shield {
        let shield_id = ContentId::new("test.item.protection-shield").unwrap();
        let mut shield = engine.ruleset_catalog.items.last().unwrap().clone();
        shield.id = shield_id.clone();
        shield.weapon_profile = None;
        shield.inventory.as_mut().unwrap().equipment_slot = Some(EquipmentSlot::Shield);
        engine
            .inventory_rules
            .insert(shield_id.clone(), shield.inventory.clone().unwrap())
            .unwrap();
        engine.ruleset_catalog.items.push(shield);
        engine.state.inventory = Inventory::new(2);
        engine.state.equipment = Equipment::default();
        let weapon_id = engine.ruleset_catalog.items[engine.ruleset_catalog.items.len() - 2]
            .id
            .clone();
        let weapon = engine
            .state
            .inventory
            .add_unique_item(
                weapon_id,
                None,
                ItemQuality::Standard,
                None,
                &engine.inventory_rules,
            )
            .unwrap();
        engine
            .state
            .equipment
            .equip(&engine.state.inventory, weapon, &engine.inventory_rules)
            .unwrap();
        let shield = engine
            .state
            .inventory
            .add_unique_item(
                shield_id,
                None,
                ItemQuality::Standard,
                None,
                &engine.inventory_rules,
            )
            .unwrap();
        engine
            .state
            .equipment
            .equip(&engine.state.inventory, shield, &engine.inventory_rules)
            .unwrap();
    }

    let mut setup = engine.state().combat.as_ref().unwrap().setup.clone();
    setup.enemy_attack_bonus = 20;
    setup.enemy_damage = DiceRollRequest {
        label: "Protection test damage".to_owned(),
        dice: vec![DiceGroup { count: 1, sides: 4 }],
        modifier: 0,
        mode: RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    if let Some(opponent) = setup.opponent.as_mut() {
        opponent.visible = attacker_visible;
    }
    setup.battlefield = Some(BattlefieldDefinition {
        allies: vec![DuelAllyDefinition {
            id: ALLY,
            name: "Courtyard partner".to_owned(),
            hit_points: 8,
            armor_class: 12,
            position_feet: ally_position_feet,
        }],
        enemy_attack_target: Some(ALLY),
        ..BattlefieldDefinition::default()
    });
    engine.state.combat = Some(CombatState::from_setup(setup));
    engine.state.combat.as_mut().unwrap().bonus_action_used = true;
    engine
}

fn offer_protection(engine: &mut GameEngine) -> Vec<GameEvent> {
    engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::EndTurn,
    })
}

fn replay(engine: &GameEngine, state: &mut crate::GameState, events: &[GameEvent]) {
    apply_events_with_magic_rules(
        state,
        events,
        &engine.inventory_rules,
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    state.event_log.extend(events.iter().cloned());
}

#[test]
fn protection_pauses_before_the_roll_and_survives_save_resume_and_replay() {
    let mut engine = protection_engine(733, true, true, 5, true);
    let events = offer_protection(&mut engine);

    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CombatProtectionReactionOffered { pending }
            if pending.target == CombatTarget::Ally(ALLY)
    )));
    assert!(!events.iter().any(|event| matches!(
        event,
        GameEvent::DiceRolled { roll } if roll.request.label.ends_with(" attack")
    )));
    assert!(
        engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .pending_protection_attack
            .is_some()
    );

    let saved = ron::ser::to_string(engine.state()).unwrap();
    let restored: crate::GameState = ron::from_str(&saved).unwrap();
    assert_eq!(
        restored.combat.as_ref().unwrap().pending_protection_attack,
        engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .pending_protection_attack
    );
    let mut resumed = GameEngine::new_with_magic_rules(
        restored.clone(),
        733,
        engine.inventory_rules.clone(),
        engine.ruleset_catalog.clone(),
        LootRules::default(),
        engine.magic_rules.clone(),
    );
    let reaction = resumed.dispatch(GameCommand::UseProtectionReaction);
    assert!(reaction.iter().any(|event| matches!(
        event,
        GameEvent::DiceRolled { roll } if roll.request.mode == RollMode::Disadvantage
    )));
    assert!(reaction.contains(&GameEvent::CombatProtectionReactionUsed {
        target: CombatTarget::Ally(ALLY),
    }));
    assert!(
        resumed
            .state()
            .combat
            .as_ref()
            .unwrap()
            .pending_protection_attack
            .is_none()
    );
    assert!(
        resumed
            .state()
            .combat
            .as_ref()
            .unwrap()
            .player_reaction_used
    );

    let mut replayed = restored;
    replay(&resumed, &mut replayed, &reaction);
    assert_eq!(replayed.combat, resumed.state().combat);
    assert_eq!(replayed.player_character, resumed.state().player_character);
}

#[test]
fn declining_protection_resolves_the_original_attack_mode() {
    let mut engine = protection_engine(734, true, true, 5, true);
    let offered = offer_protection(&mut engine);
    assert!(
        offered
            .iter()
            .any(|event| matches!(event, GameEvent::CombatProtectionReactionOffered { .. }))
    );

    let reaction = engine.dispatch(GameCommand::DeclineCombatReaction);

    assert!(reaction.iter().any(|event| matches!(
        event,
        GameEvent::DiceRolled { roll } if roll.request.mode == RollMode::Normal
    )));
    assert!(
        !reaction
            .iter()
            .any(|event| matches!(event, GameEvent::CombatProtectionReactionUsed { .. }))
    );
    assert!(!engine.state().combat.as_ref().unwrap().player_reaction_used);
}

#[test]
fn protection_requires_the_style_shield_visible_attacker_and_five_foot_range() {
    for (style, shield, distance, visible) in [
        (false, true, 5, true),
        (true, false, 5, true),
        (true, true, 10, true),
        (true, true, 5, false),
    ] {
        let mut engine = protection_engine(735, style, shield, distance, visible);
        let events = offer_protection(&mut engine);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, GameEvent::CombatProtectionReactionOffered { .. })),
            "style={style}, shield={shield}, distance={distance}, visible={visible}"
        );
        assert!(events.iter().any(|event| matches!(
            event,
            GameEvent::DiceRolled { roll } if roll.request.label.ends_with(" attack")
        )));
    }

    let mut spent_reaction = protection_engine(736, true, true, 5, true);
    spent_reaction
        .state
        .combat
        .as_mut()
        .unwrap()
        .player_reaction_used = true;
    let events = offer_protection(&mut spent_reaction);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::CombatProtectionReactionOffered { .. }))
    );
}

#[test]
fn protection_cancels_existing_advantage_and_preserves_existing_disadvantage() {
    assert_eq!(
        super::super::protection_roll_mode(RollMode::Advantage),
        RollMode::Normal
    );
    assert_eq!(
        super::super::protection_roll_mode(RollMode::Normal),
        RollMode::Disadvantage
    );
    assert_eq!(
        super::super::protection_roll_mode(RollMode::Disadvantage),
        RollMode::Disadvantage
    );
}
