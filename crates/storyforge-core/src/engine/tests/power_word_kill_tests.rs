//! Power Word Kill threshold selection and event replay.

use super::*;

const SPELL_ID: &str = "test.spell.power-word-kill";

fn power_word_kill_engine(target_hit_points: i32) -> GameEngine {
    let spell_id = ContentId::new(SPELL_ID).expect("spell ID is valid");
    let mut ruleset = spell_catalog(spell_id.clone());
    ruleset.spells[0].title = "Power Word Kill".to_owned();
    ruleset.spells[0].level = 9;
    ruleset.spells[0].school = "Enchantment".to_owned();
    ruleset.spells[0].casting.targets = crate::SpellTargets::VisibleCreatureWithin { feet: 60 };
    ruleset.spells[0].effects = vec![SpellEffect::ConditionalByTargetHitPoints {
        target_hit_points_at_most: 100,
        at_or_below: Box::new(SpellEffect::KillTarget),
        above: Box::new(SpellEffect::Damage {
            dice: vec![crate::DiceGroup {
                count: 12,
                sides: 12,
            }],
            damage_type: ContentId::new("test.damage.psychic").expect("damage ID is valid"),
            double_damage_to_magic_resistance: false,
        }),
    }];

    let mut character = character_with_known_spell(spell_id).expect("test character is valid");
    character.spellcasting.slots.insert(
        9,
        crate::CharacterResource {
            current: 1,
            maximum: 1,
        },
    );
    let mut player = combat_character(100, 0);
    player.level = 17;
    let mut setup = duel_setup();
    setup.enemy_hp = target_hit_points;
    setup.enemy_ac = 0;
    setup.enemy_attack_bonus = i8::MIN;
    setup.victory_target = None;
    setup.opponent = Some(crate::DuelOpponent {
        kind: crate::DuelCreatureKind::Living,
        distance_feet: 30,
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
        31,
        InventoryRules::default(),
        ruleset,
        LootRules::default(),
        crate::MagicRules::new(9, crate::SpellPreparation::KnownSpells).unwrap(),
    )
}

#[test]
fn power_word_kill_kills_at_100_hp_and_damages_above_the_threshold() {
    let mut kill_engine = power_word_kill_engine(100);
    let kill_before = kill_engine.state().clone();
    let kill_events = kill_engine.dispatch(GameCommand::CastSpellAtTarget {
        spell: ContentId::new(SPELL_ID).unwrap(),
        slot_level: Some(9),
        character_level: 17,
        target: CombatTarget::Enemy,
    });
    let kill_cast = kill_events
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast) => Some(cast),
            _ => None,
        })
        .expect("the kill cast is recorded");
    assert!(matches!(
        kill_cast.applications.as_slice(),
        [SpellEffectApplication::ConditionalByTargetHitPoints {
            target_hit_points: 100,
            threshold: 100,
            at_or_below: true,
            application,
            ..
        }] if matches!(application.as_ref(), SpellEffectApplication::TargetKilled {
            target: CombatTarget::Enemy,
            previous_hit_points: 100,
        })
    ));
    assert_eq!(kill_engine.state().combat.as_ref().unwrap().enemy_hp, 0);

    let mut kill_replay = kill_before;
    apply_events_with_magic_rules(
        &mut kill_replay,
        &kill_events,
        &InventoryRules::default(),
        &LootRules::default(),
        &kill_engine.ruleset_catalog,
        &kill_engine.magic_rules,
    );
    assert_eq!(kill_replay.combat, kill_engine.state().combat);
    assert_eq!(
        kill_replay.character.as_ref().unwrap().spellcasting.slots[&9].current,
        0
    );

    let mut damage_engine = power_word_kill_engine(101);
    let damage_before = damage_engine.state().clone();
    let damage_events = damage_engine.dispatch(GameCommand::CastSpellAtTarget {
        spell: ContentId::new(SPELL_ID).unwrap(),
        slot_level: Some(9),
        character_level: 17,
        target: CombatTarget::Enemy,
    });
    let damage_cast = damage_events
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast) => Some(cast),
            _ => None,
        })
        .expect("the damage cast is recorded");
    assert!(matches!(
        damage_cast.applications.as_slice(),
        [SpellEffectApplication::ConditionalByTargetHitPoints {
            target_hit_points: 101,
            threshold: 100,
            at_or_below: false,
            application,
            ..
        }] if matches!(application.as_ref(), SpellEffectApplication::Damage {
            target: CombatTarget::Enemy,
            damage_type,
            previous_hit_points: 101,
            ..
        } if damage_type.as_str() == "test.damage.psychic")
    ));
    assert!(damage_engine.state().combat.as_ref().unwrap().enemy_hp < 101);
    assert!(damage_engine.state().combat.as_ref().unwrap().enemy_hp >= 0);

    let mut damage_replay = damage_before;
    apply_events_with_magic_rules(
        &mut damage_replay,
        &damage_events,
        &InventoryRules::default(),
        &LootRules::default(),
        &damage_engine.ruleset_catalog,
        &damage_engine.magic_rules,
    );
    assert_eq!(damage_replay.combat, damage_engine.state().combat);
}

#[test]
fn power_word_kill_rejects_a_forged_hit_point_snapshot_without_spending_the_slot() {
    let mut engine = power_word_kill_engine(100);
    let before = engine.state().clone();
    let mut events = engine.dispatch(GameCommand::CastSpellAtTarget {
        spell: ContentId::new(SPELL_ID).unwrap(),
        slot_level: Some(9),
        character_level: 17,
        target: CombatTarget::Enemy,
    });
    let cast = events
        .iter_mut()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast) => Some(cast),
            _ => None,
        })
        .expect("the kill cast is recorded");
    let [
        SpellEffectApplication::ConditionalByTargetHitPoints {
            target_hit_points, ..
        },
    ] = cast.applications.as_mut_slice()
    else {
        panic!("the cast stores its HP branch snapshot");
    };
    *target_hit_points = 99;

    let mut rejected = before;
    apply_events_with_magic_rules(
        &mut rejected,
        &events,
        &InventoryRules::default(),
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert_eq!(rejected.combat.as_ref().unwrap().enemy_hp, 100);
    assert_eq!(
        rejected.character.as_ref().unwrap().spellcasting.slots[&9].current,
        1
    );
}

#[test]
fn power_word_kill_rejects_player_target_without_spending_the_slot() {
    let mut engine = power_word_kill_engine(100);
    let before = engine.state().clone();
    let events = engine.dispatch(GameCommand::CastSpellAtTarget {
        spell: ContentId::new(SPELL_ID).unwrap(),
        slot_level: Some(9),
        character_level: 17,
        target: CombatTarget::Player,
    });

    assert!(events.iter().any(|event| {
        matches!(event, GameEvent::CommandRejected { reason }
            if reason.contains("primary duel opponent"))
    }));
    assert_eq!(engine.state().combat, before.combat);
    assert_eq!(
        engine
            .state()
            .character
            .as_ref()
            .unwrap()
            .spellcasting
            .slots[&9]
            .current,
        1
    );
}
