//! Multi-opponent area spells keep forced movement tied to the failed target.

use super::*;

#[test]
fn expulso_pushes_a_primary_opponent_toward_the_player_when_center_is_beyond_it()
-> Result<(), crate::IdError> {
    let mut setup = super::duel_setup();
    setup.opponent = Some(crate::DuelOpponent {
        visible: true,
        hostile: true,
        attracted_to_character: false,
        kind: crate::DuelCreatureKind::Living,
        distance_feet: 30,
        magical_resistance: false,
        size: None,
        on_ground: None,
        wearing_shoes: None,
    });
    let mut state = GameState::new(ContentId::new("test.scene.expulso")?);
    state.combat = Some(CombatState::from_setup(setup));

    let push = super::super::spell_areas::area_push_application(
        &state,
        CombatTarget::Enemy,
        CombatTarget::Enemy,
        Some(50),
        10,
    )
    .expect("a target on the near side of the center moves toward the player");
    assert_eq!(
        push,
        crate::AreaPushApplication {
            pushed_feet: 10,
            previous_distance_feet: 30,
            current_distance_feet: 20,
        }
    );
    super::super::apply_area_push(
        &mut state,
        CombatTarget::Enemy,
        CombatTarget::Enemy,
        Some(50),
        push,
    )
    .expect("replay applies the direction-aware push");
    let combat = state.combat.as_ref().unwrap();
    assert_eq!(combat.setup.opponent.unwrap().distance_feet, 20);
    assert_eq!(
        combat.combatant_position_feet(CombatTarget::Enemy),
        Some(20)
    );
    Ok(())
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the area target, replay, and save-resume assertions share one fixture"
)]
fn expulso_pushes_an_additional_opponent_away_from_the_center_and_replays()
-> Result<(), crate::IdError> {
    let spell_id = ContentId::new("test.spell.expulso-area")?;
    let save_ability = ContentId::new("test.ability.constitution")?;
    let damage = SpellEffect::Damage {
        dice: vec![DiceGroup { count: 1, sides: 4 }],
        damage_type: ContentId::new("test.damage.thunder")?,
        double_damage_to_magic_resistance: false,
    };
    let mut ruleset = super::spell_catalog(spell_id.clone());
    ruleset.spells[0].title = "Expulso".to_owned();
    ruleset.spells[0].level = 3;
    ruleset.spells[0].casting.targets = crate::SpellTargets::OpponentWithin { feet: 90 };
    ruleset.spells[0].effects = vec![SpellEffect::Area {
        radius_feet: 10,
        radius_feet_per_slot_above: 0,
        push_non_center_on_failure_feet: Some(10),
        effects: vec![SpellEffect::SavingThrow {
            ability: save_ability.clone(),
            on_success: vec![damage.clone()],
            on_failure: vec![damage],
            half_damage_on_success: true,
            upcast: Vec::new(),
        }],
    }];

    let mut character = super::character_with_known_spell(spell_id.clone())?;
    character.spellcasting.slots.insert(
        3,
        CharacterResource {
            current: 1,
            maximum: 1,
        },
    );
    let mut setup = super::duel_setup();
    setup.enemy_hp = 100;
    setup.victory_target = None;
    setup
        .enemy_saving_throw_modifiers
        .insert(save_ability.clone(), -20);
    setup.opponent = Some(crate::DuelOpponent {
        visible: true,
        hostile: true,
        attracted_to_character: false,
        kind: crate::DuelCreatureKind::Living,
        distance_feet: 30,
        magical_resistance: false,
        size: None,
        on_ground: None,
        wearing_shoes: None,
    });
    let mut state = GameState::new(ContentId::new("test.scene.expulso")?);
    state.character = Some(character);
    state.player_character = Some(super::combat_character(50, 1));
    state.combat = Some(CombatState::from_setup(setup));
    let magic_rules = MagicRules::new(9, SpellPreparation::KnownSpells)
        .expect("fallback spellcasting rules are valid");
    let mut engine = GameEngine::new_with_magic_rules(
        state,
        71,
        InventoryRules::default(),
        ruleset,
        LootRules::default(),
        magic_rules.clone(),
    );
    let opponent_id = crate::OpponentId(73);
    super::add_test_beast(&mut engine, opponent_id, None);
    let additional = &mut engine
        .state
        .combat
        .as_mut()
        .expect("the fixture has an active duel")
        .setup
        .additional_opponents[0];
    additional.position_feet = 25;
    additional.targeting.distance_feet = 25;
    additional.saving_throw_modifiers.insert(save_ability, -20);

    let before = engine.state().clone();
    let events = engine.dispatch(GameCommand::CastSpellAtTarget {
        spell: spell_id,
        slot_level: Some(3),
        character_level: 1,
        target: CombatTarget::Enemy,
    });
    let cast = events
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast) => Some(cast),
            _ => None,
        })
        .expect("Expulso should resolve against the encounter");
    let [SpellEffectApplication::Area { targets, .. }] = cast.applications.as_slice() else {
        panic!("Expulso should record its area targets");
    };
    assert_eq!(
        targets
            .iter()
            .map(|target| target.target)
            .collect::<Vec<_>>(),
        [
            CombatTarget::Enemy,
            CombatTarget::AdditionalOpponent(opponent_id)
        ]
    );
    let additional_application = targets
        .iter()
        .find(|target| target.target == CombatTarget::AdditionalOpponent(opponent_id))
        .expect("the added opponent is inside the radius");
    assert!(matches!(
        additional_application.effects.as_slice(),
        [SpellEffectApplication::SavingThrow { success: false, .. }]
    ));
    assert_eq!(
        additional_application.push,
        Some(crate::AreaPushApplication {
            pushed_feet: 10,
            previous_distance_feet: 25,
            current_distance_feet: 15,
        })
    );
    let combat = engine.state().combat.as_ref().unwrap();
    let additional = &combat.setup.additional_opponents[0];
    assert_eq!(additional.position_feet, 15);
    assert_eq!(additional.targeting.distance_feet, 15);

    let mut replayed = before;
    apply_events_with_magic_rules(
        &mut replayed,
        &events,
        &InventoryRules::default(),
        &LootRules::default(),
        &engine.ruleset_catalog,
        &magic_rules,
    );
    assert_eq!(replayed.combat, engine.state().combat);
    assert_eq!(replayed.rng_counter, engine.state().rng_counter);

    let saved = ron::to_string(engine.state()).expect("the updated duel serializes");
    let resumed: GameState = ron::from_str(&saved).expect("the updated duel resumes");
    let resumed_combat = resumed.combat.expect("the resumed duel remains active");
    assert_eq!(
        resumed_combat.combatant_position_feet(CombatTarget::AdditionalOpponent(opponent_id)),
        Some(15)
    );
    Ok(())
}
