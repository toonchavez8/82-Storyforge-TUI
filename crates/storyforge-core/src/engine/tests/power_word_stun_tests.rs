//! Conditional HP spell branch selection and replay validation.

use super::*;

fn conditional_condition_engine(target_hit_points: i32) -> GameEngine {
    let spell_id = ContentId::new("test.spell.power-word-stun").unwrap();
    let at_or_below_id = ContentId::new("test.condition.stunned").unwrap();
    let above_id = ContentId::new("test.condition.speed-zero").unwrap();
    let mut ruleset = super::spell_catalog(spell_id.clone());
    ruleset.spells[0].title = "Power Word Stun".to_owned();
    ruleset.spells[0].level = 8;
    ruleset.spells[0].school = "Enchantment".to_owned();
    ruleset.spells[0].casting.targets = crate::SpellTargets::VisibleCreatureWithin { feet: 60 };
    ruleset.spells[0].effects = vec![SpellEffect::ConditionalConditionByTargetHitPoints {
        target_hit_points_at_most: 150,
        at_or_below: Box::new(SpellEffect::ApplyCondition {
            condition: at_or_below_id.clone(),
            rounds: 10,
            ends_on_save: None,
            save_timing: crate::ConditionSaveTiming::EndOfTurn,
            damage_at_target_turn_end: None,
            target_duration_overrides: Vec::new(),
        }),
        above: Box::new(SpellEffect::ApplyCondition {
            condition: above_id,
            rounds: 1,
            ends_on_save: None,
            save_timing: crate::ConditionSaveTiming::EndOfTurn,
            damage_at_target_turn_end: None,
            target_duration_overrides: Vec::new(),
        }),
    }];
    ruleset.conditions.extend([
        ron::from_str(&format!(
            "(id: \"{at_or_below_id}\", title: \"Stunned\", description: \"Cannot act or move.\", prevents_actions: true, movement_restriction: Some(Stopped))"
        ))
        .expect("Stunned condition data is valid"),
        ron::from_str(
            r#"(id: "test.condition.speed-zero", title: "Speed 0", description: "Speed is 0.", movement_restriction: Some(Stopped))"#,
        )
        .expect("Speed 0 condition data is valid"),
    ]);

    let mut character = super::character_with_known_spell(spell_id).unwrap();
    character.spellcasting.slots.insert(
        8,
        crate::CharacterResource {
            current: 1,
            maximum: 1,
        },
    );
    let mut player = super::combat_character(100, 0);
    player.level = 15;
    player.spellcasting.slots[7] = crate::SpellSlotState {
        remaining: 1,
        maximum: 1,
    };
    let mut setup = super::duel_setup();
    setup.enemy_hp = target_hit_points;
    setup.enemy_ac = 0;
    setup.enemy_attack_bonus = -128;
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
fn conditional_hp_branch_replays_and_rejects_a_forged_hp_snapshot() {
    let mut engine = conditional_condition_engine(150);
    let before = engine.state().clone();
    let events = engine.dispatch(GameCommand::CastSpellAtTarget {
        spell: ContentId::new("test.spell.power-word-stun").unwrap(),
        slot_level: Some(8),
        character_level: 15,
        target: CombatTarget::Enemy,
    });
    let cast = events
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast) => Some(cast),
            _ => None,
        })
        .expect("the cast event is recorded");
    assert!(matches!(
        cast.applications.as_slice(),
        [SpellEffectApplication::ConditionalConditionByTargetHitPoints {
            target_hit_points: 150,
            threshold: 150,
            at_or_below: true,
            application,
            ..
        }] if matches!(application.as_ref(), SpellEffectApplication::ConditionsChanged {
            condition,
            ..
        } if condition.as_str() == "test.condition.stunned")
    ));

    let mut replayed = before.clone();
    super::apply_events_with_magic_rules(
        &mut replayed,
        &events,
        &InventoryRules::default(),
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert_eq!(replayed.combat, engine.state().combat);
    assert_eq!(
        replayed.character.as_ref().unwrap().spellcasting.slots[&8],
        engine
            .state()
            .character
            .as_ref()
            .unwrap()
            .spellcasting
            .slots[&8]
    );

    let mut forged = events;
    let cast = forged
        .iter_mut()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast) => Some(cast),
            _ => None,
        })
        .expect("the cast event is recorded");
    let [
        SpellEffectApplication::ConditionalConditionByTargetHitPoints {
            target_hit_points, ..
        },
    ] = cast.applications.as_mut_slice()
    else {
        panic!("the cast event stores its conditional HP snapshot");
    };
    *target_hit_points = 149;

    let mut rejected = before;
    super::apply_events_with_magic_rules(
        &mut rejected,
        &forged,
        &InventoryRules::default(),
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert!(rejected.combat.as_ref().unwrap().conditions.is_empty());
    assert_eq!(
        rejected.character.as_ref().unwrap().spellcasting.slots[&8].current,
        1
    );
}
