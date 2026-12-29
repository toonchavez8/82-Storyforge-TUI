//! Longstrider application, movement, and replay coverage.

use super::*;

fn longstrider_engine(seed: u64) -> GameEngine {
    let spell_id = ContentId::new("test.spell.longstrider").unwrap();
    let condition_id = ContentId::new("test.condition.longstrider").unwrap();
    let mut ruleset = super::spell_catalog(spell_id.clone());
    ruleset.spells[0].title = "Longstrider".to_owned();
    ruleset.spells[0].school = "Transmutation".to_owned();
    ruleset.spells[0].casting.targets = crate::SpellTargets::CreatureWithin { feet: 5 };
    ruleset.spells[0].effects = vec![SpellEffect::ApplyCondition {
        condition: condition_id,
        rounds: 600,
        ends_on_save: None,
        save_timing: crate::ConditionSaveTiming::EndOfTurn,
        damage_at_target_turn_end: None,
        target_duration_overrides: Vec::new(),
    }];
    ruleset.conditions.push(
        ron::from_str(
            r#"(id: "test.condition.longstrider", title: "Longstrider", description: "Speed increases by 10 feet for one hour.", movement_restriction: Some(IncreasedBy(10)))"#,
        )
        .expect("Longstrider's movement modifier is valid"),
    );

    let mut character = super::character_with_known_spell(spell_id).unwrap();
    character.spellcasting.slots.insert(
        1,
        crate::CharacterResource {
            current: 1,
            maximum: 1,
        },
    );
    let mut player = super::combat_character(100, 0);
    player.spellcasting.slots[0] = crate::SpellSlotState {
        remaining: 1,
        maximum: 1,
    };
    let mut setup = super::duel_setup();
    setup.enemy_hp = 1_000;
    setup.enemy_attack_bonus = -20;
    setup.victory_target = None;
    setup.opponent = Some(crate::DuelOpponent {
        kind: crate::DuelCreatureKind::Living,
        distance_feet: 5,
        visible: true,
        hostile: true,
        attracted_to_character: false,
        magical_resistance: false,
        size: None,
        on_ground: None,
        wearing_shoes: None,
    });
    let mut state = GameState::new(ContentId::new("test.scene.duel").unwrap());
    state.character = Some(character);
    state.player_character = Some(player);
    state.combat = Some(CombatState::from_setup(setup));
    GameEngine::new_with_magic_rules(
        state,
        seed,
        InventoryRules::default(),
        ruleset,
        LootRules::default(),
        crate::MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fallback magic rules are valid"),
    )
}

#[test]
fn longstrider_adds_ten_feet_to_self_speed_and_replays() {
    let mut engine = longstrider_engine(89);
    let before = engine.state().clone();
    let events = engine.dispatch(GameCommand::CastSpellAtTarget {
        spell: ContentId::new("test.spell.longstrider").unwrap(),
        slot_level: Some(1),
        character_level: 3,
        target: CombatTarget::Player,
    });

    let combat = engine.state().combat.as_ref().unwrap();
    let longstrider = combat
        .conditions
        .iter()
        .find(|active| active.condition.as_str() == "test.condition.longstrider")
        .expect("the spell applies its timed condition to the player");
    // Resolving the cast advances the duel by one round before inspection.
    assert_eq!(longstrider.rounds_remaining, 599);
    assert_eq!(
        super::super::player_duel_speed(engine.state(), combat, &engine.ruleset_catalog).unwrap(),
        40
    );

    let mut replayed = before;
    super::apply_events_with_magic_rules(
        &mut replayed,
        &events,
        &InventoryRules::default(),
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert_eq!(replayed.combat, engine.state().combat);
    assert_eq!(replayed.rng_counter, engine.state().rng_counter);
}
