//! Foresight targeting and replay for stable-ID additional opponents.

use super::{assert_forged_foresight_spell_rejected, install_foresight_duel, level_up_fixture};
use crate::{
    CombatState, CombatTarget, ContentId, DiceGroup, DuelCreatureKind, DuelOpponent,
    DuelOpponentAttack, DuelOpponentDefinition, GameCommand, GameEngine, GameEvent, InventoryRules,
    LootRules, MagicRules, OpponentId, RollMode, RulesetCatalog, SpellEffect,
    SpellEffectApplication, apply_events_with_magic_rules,
};

#[test]
fn foresight_replaces_a_visible_additional_opponents_spell_save_and_replays() {
    let (mut engine, ruleset, magic, opponent_id, spell_id) = additional_opponent_save_engine();
    let before = engine.state().clone();
    let events = engine.dispatch(GameCommand::CastSpellAtTargetWithForesight {
        spell: spell_id,
        slot_level: Some(1),
        character_level: 1,
        target: CombatTarget::AdditionalOpponent(opponent_id),
        roll_index: 0,
    });

    let cast = events
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast) => Some(cast),
            _ => None,
        })
        .expect("the targeted spell should resolve");
    assert_eq!(cast.target, CombatTarget::AdditionalOpponent(opponent_id));
    assert!(matches!(
        cast.applications.as_slice(),
        [SpellEffectApplication::SavingThrow {
            roll,
            success: true,
            ..
        }] if roll.dice[0].value == 20
    ));
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::ForesightSpellRollUsed { index: 0, roll } if roll.dice[0].value == 20
    )));
    assert_eq!(engine.state().foresight_rolls, [3]);

    let mut replay = before.clone();
    apply_events_with_magic_rules(
        &mut replay,
        &events,
        &InventoryRules::default(),
        &LootRules::default(),
        &ruleset,
        &magic,
    );
    assert_eq!(replay.combat, engine.state().combat);
    assert_eq!(replay.character, engine.state().character);
    assert_eq!(replay.foresight_rolls, engine.state().foresight_rolls);
    assert_eq!(replay.rng_counter, engine.state().rng_counter);
    assert_forged_foresight_spell_rejected(&before, events, &ruleset, &magic);
}

/// Builds a visible additional opponent and a spell with a targeted save.
fn additional_opponent_save_engine() -> (
    GameEngine,
    RulesetCatalog,
    MagicRules,
    OpponentId,
    ContentId,
) {
    let (mut state, mut ruleset, _) = level_up_fixture().expect("fixture should be valid");
    install_foresight_duel(&mut state, &mut ruleset).expect("the player should know Foresight");
    let ability = ContentId::new("core.ability.strength").expect("valid ability ID");
    let opponent_id = OpponentId(73);
    let mut setup = state
        .combat
        .as_ref()
        .expect("the fixture should have a duel")
        .setup
        .clone();
    setup.additional_opponents.push(DuelOpponentDefinition {
        id: opponent_id,
        name: "Second training shade".to_owned(),
        hit_points: 100,
        armor_class: 10,
        attack: DuelOpponentAttack {
            attack_bonus: 0,
            damage: crate::DiceRollRequest {
                label: "shade damage".to_owned(),
                dice: vec![DiceGroup { count: 1, sides: 4 }],
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
        },
        movement_speed_feet: 5,
        attack_range_feet: 5,
        position_feet: 25,
        targeting: DuelOpponent {
            kind: DuelCreatureKind::Living,
            distance_feet: 25,
            visible: true,
            hostile: true,
            attracted_to_character: false,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        },
        saving_throw_modifiers: [(ability.clone(), 20)].into(),
        identical_to: None,
    });
    state.combat = Some(CombatState::from_setup(setup));

    let spell = &mut ruleset.spells[2];
    let spell_id = spell.id.clone();
    spell.casting.targets = crate::SpellTargets::VisibleCreatureWithin { feet: 60 };
    spell.effects = vec![SpellEffect::SavingThrow {
        ability,
        on_success: vec![SpellEffect::Damage {
            dice: vec![DiceGroup { count: 1, sides: 4 }],
            damage_type: ContentId::new("test.damage.force").expect("valid damage type"),
            double_damage_to_magic_resistance: false,
        }],
        on_failure: Vec::new(),
        half_damage_on_success: false,
        upcast: Vec::new(),
    }];
    let magic = MagicRules::default();
    let engine = GameEngine::new_with_magic_rules(
        state,
        42,
        InventoryRules::default(),
        ruleset.clone(),
        LootRules::default(),
        magic.clone(),
    );
    (engine, ruleset, magic, opponent_id, spell_id)
}
