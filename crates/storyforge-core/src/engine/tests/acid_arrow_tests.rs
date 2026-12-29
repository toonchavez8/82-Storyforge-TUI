//! Source-shaped Acid Arrow combat and replay coverage.

use super::*;

fn acid_arrow_engine(seed: u64, enemy_ac: u8) -> GameEngine {
    let spell_id = ContentId::new("test.spell.acid-arrow").unwrap();
    let acid = ContentId::new("test.damage.acid").unwrap();
    let condition = ContentId::new("test.condition.acid-arrow").unwrap();
    let mut ruleset = super::spell_catalog(spell_id.clone());
    ruleset.spells[0].title = "Acid Arrow".to_owned();
    ruleset.spells[0].level = 2;
    ruleset.spells[0].casting.targets = crate::SpellTargets::VisibleCreatureWithin { feet: 90 };
    let damage = |count| SpellEffect::Damage {
        dice: vec![DiceGroup { count, sides: 4 }],
        damage_type: acid.clone(),
        double_damage_to_magic_resistance: false,
    };
    let upcast = || {
        (3..=9)
            .map(|slot_level| crate::SpellUpcastStep {
                slot_level,
                additional_effects: vec![damage(1)],
            })
            .collect()
    };
    ruleset.spells[0].effects = vec![SpellEffect::RangedSpellAttack {
        on_hit: vec![
            damage(4),
            SpellEffect::ApplyCondition {
                condition,
                rounds: 1,
                ends_on_save: None,
                save_timing: crate::ConditionSaveTiming::EndOfTurn,
                damage_at_target_turn_end: Some(crate::SpellDelayedDamage {
                    dice: vec![DiceGroup { count: 2, sides: 4 }],
                    extra_die_per_slot: Some(4),
                    damage_type: acid.clone(),
                }),
                target_duration_overrides: Vec::new(),
            },
        ],
        on_miss: vec![damage(4)],
        half_damage_on_miss: true,
        merge_upcast_damage_with_base: true,
        on_hit_cantrip_scaling: Vec::new(),
        on_hit_upcast: upcast(),
        on_miss_upcast: upcast(),
        additional_attacks_upcast: Vec::new(),
    }];
    ruleset.conditions.push(
        ron::from_str(
            r#"(id: "test.condition.acid-arrow", title: "Acid Arrow", description: "Takes acid damage at the end of the next turn.")"#,
        )
        .expect("the internal delayed damage condition is valid"),
    );

    let mut character = super::character_with_known_spell(spell_id).unwrap();
    character.spellcasting.slots.insert(
        3,
        CharacterResource {
            current: 1,
            maximum: 1,
        },
    );
    let mut player = super::combat_character(100, 0);
    player.spellcasting.slots[2] = SpellSlotState {
        remaining: 1,
        maximum: 1,
    };

    let mut setup = super::duel_setup();
    setup.enemy_hp = 1_000;
    setup.enemy_ac = enemy_ac;
    setup.enemy_attack_bonus = -20;
    setup.victory_target = None;
    setup.opponent = Some(crate::DuelOpponent {
        kind: crate::DuelCreatureKind::Living,
        distance_feet: 60,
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

fn cast_acid_arrow(engine: &mut GameEngine) -> Vec<GameEvent> {
    engine.dispatch(GameCommand::CastSpellAtTarget {
        spell: ContentId::new("test.spell.acid-arrow").unwrap(),
        slot_level: Some(3),
        character_level: 3,
        target: CombatTarget::Enemy,
    })
}

#[test]
fn acid_arrow_hit_scales_delayed_damage_and_replays() {
    let mut engine = acid_arrow_engine(17, 1);
    let before = engine.state().clone();
    let events = cast_acid_arrow(&mut engine);
    let cast = events
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast) => Some(cast),
            _ => None,
        })
        .expect("Acid Arrow records its targeted cast");
    let [
        SpellEffectApplication::RangedSpellAttack {
            hit: true,
            on_hit,
            on_miss,
            ..
        },
    ] = cast.applications.as_slice()
    else {
        panic!("the low-AC target should be hit")
    };
    assert!(on_miss.is_empty());
    let [
        SpellEffectApplication::Damage { roll, .. },
        SpellEffectApplication::ConditionsChanged { current, .. },
    ] = on_hit.as_slice()
    else {
        panic!("the hit records immediate damage and one delayed damage condition")
    };
    assert_eq!(roll.request.dice, [DiceGroup { count: 5, sides: 4 }]);
    let pending = current
        .iter()
        .find(|active| active.condition.as_str() == "test.condition.acid-arrow")
        .and_then(|active| active.pending_damage.as_ref())
        .expect("the hit stores delayed damage on the target condition");
    assert_eq!(pending.damage.dice, [DiceGroup { count: 3, sides: 4 }]);
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::DiceRolled { roll }
            if roll.request.label == "Acid Arrow: next-turn damage"
                && roll.request.dice == [DiceGroup { count: 3, sides: 4 }]
    )));

    let mut replayed = before;
    apply_events_with_magic_rules(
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

#[test]
fn acid_arrow_miss_halves_only_initial_damage_and_replays() {
    let miss = (0..128)
        .find_map(|seed| {
            let mut engine = acid_arrow_engine(seed, u8::MAX);
            let before = engine.state().clone();
            let events = cast_acid_arrow(&mut engine);
            let hit = events.iter().find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => match cast.applications.first() {
                    Some(SpellEffectApplication::RangedSpellAttack { hit, on_miss, .. }) => Some((
                        *hit,
                        matches!(
                            on_miss.as_slice(),
                            [SpellEffectApplication::Damage { roll, .. }] if roll.total % 2 == 1
                        ),
                    )),
                    _ => None,
                },
                _ => None,
            });
            (hit == Some((false, true))).then_some((before, events, engine))
        })
        .expect("one of the seeded attacks should miss the maximum-AC target");
    let (before, events, engine) = miss;
    let cast = events
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast) => Some(cast),
            _ => None,
        })
        .expect("the miss still records the targeted cast");
    let [
        SpellEffectApplication::RangedSpellAttack {
            hit: false,
            on_hit,
            on_miss,
            ..
        },
    ] = cast.applications.as_slice()
    else {
        panic!("the selected cast should record its miss branch")
    };
    assert!(on_hit.is_empty());
    let [
        SpellEffectApplication::Damage {
            roll,
            half_damage: true,
            previous_hit_points,
            current_hit_points,
            ..
        },
    ] = on_miss.as_slice()
    else {
        panic!("a miss should record only half of the initial damage")
    };
    assert_eq!(roll.request.dice, [DiceGroup { count: 5, sides: 4 }]);
    assert_eq!(roll.total % 2, 1, "the odd damage total checks round-down");
    assert_eq!(
        *previous_hit_points - *current_hit_points,
        i32::from(roll.total) / 2
    );
    assert!(!events.iter().any(|event| matches!(
        event,
        GameEvent::DiceRolled { roll }
            if roll.request.label == "Acid Arrow: next-turn damage"
    )));

    let mut replayed = before.clone();
    apply_events_with_magic_rules(
        &mut replayed,
        &events,
        &InventoryRules::default(),
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert_eq!(replayed.combat, engine.state().combat);
    assert_eq!(replayed.rng_counter, engine.state().rng_counter);

    assert_forged_acid_arrow_miss_is_rejected(&before, &events, &engine);
}

fn assert_forged_acid_arrow_miss_is_rejected(
    before: &GameState,
    events: &[GameEvent],
    engine: &GameEngine,
) {
    let mut forged = events.to_vec();
    let cast = forged
        .iter_mut()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast) => Some(cast),
            _ => None,
        })
        .expect("the target cast can be forged for replay validation");
    let SpellEffectApplication::RangedSpellAttack { on_miss, .. } = &mut cast.applications[0]
    else {
        unreachable!("the test already verified the miss snapshot")
    };
    let SpellEffectApplication::Damage {
        current_hit_points, ..
    } = &mut on_miss[0]
    else {
        unreachable!("the miss branch records damage")
    };
    *current_hit_points += 1;
    let initial_combat = before.combat.clone();
    let mut rejected = before.clone();
    apply_events_with_magic_rules(
        &mut rejected,
        &forged,
        &InventoryRules::default(),
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert_eq!(rejected.combat, initial_combat);
    assert_eq!(rejected.rng_counter, 0);
}
