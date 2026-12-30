//! Darkness area light removal, replay, and saved encounter coverage.

use super::*;

fn light_condition(
    target: CombatTarget,
    condition: &str,
    spell: &str,
    spell_level: u8,
) -> CombatCondition {
    CombatCondition {
        appearance_description: None,
        target,
        condition: ContentId::new(condition).unwrap(),
        source_spell: Some(ContentId::new(spell).unwrap()),
        source_spell_level: Some(spell_level),
        concentration_slot_level: None,
        rounds_remaining: 40,
        ends_on_save: None,
        save_timing: crate::ConditionSaveTiming::EndOfTurn,
        save_dc: None,
        pending_damage: None,
        sustained_cast: None,
    }
}

fn darkness_catalog(
    darkness: &ContentId,
    low_light: &ContentId,
    high_light: &ContentId,
) -> RulesetCatalog {
    let mut ruleset = super::spell_catalog(darkness.clone());
    ruleset.spells[0].title = "Darkness".to_owned();
    ruleset.spells[0].level = 2;
    ruleset.spells[0].casting.targets = crate::SpellTargets::PointWithin { feet: 60 };
    ruleset.spells[0].casting.concentration = true;
    ruleset.spells[0].effects = vec![SpellEffect::CreateCombatArea {
        kind: CombatAreaKind::HeavyObscurement,
        radius_feet: 15,
        radius_feet_per_slot_above: 0,
        duration_rounds: 100,
        disperses_at_wind_speed_mph: None,
        range_feet: 60,
        allow_unattended_object_target: true,
        dispel_light_up_to_spell_level: Some(2),
        blocks_spell_levels_through: None,
        blocks_spell_levels_per_slot_above_base: None,
    }];
    ruleset.spells.extend([
        SpellDefinition {
            id: low_light.clone(),
            title: "Lumos".to_owned(),
            level: 0,
            school: "Charms".to_owned(),
            tags: Vec::new(),
            description: "A wand light for the fixture.".to_owned(),
            ritual: false,
            effects: Vec::new(),
            casting: crate::SpellCasting::default(),
            cantrip_scaling: Vec::new(),
            upcast: Vec::new(),
        },
        SpellDefinition {
            id: high_light.clone(),
            title: "Bright Sphere".to_owned(),
            level: 3,
            school: "Evocation".to_owned(),
            tags: Vec::new(),
            description: "A higher-level magical light for the fixture.".to_owned(),
            ritual: false,
            effects: Vec::new(),
            casting: crate::SpellCasting::default(),
            cantrip_scaling: Vec::new(),
            upcast: Vec::new(),
        },
    ]);
    ruleset.conditions.extend([
        ron::from_str::<crate::ConditionDefinition>(
            r#"(id: "test.condition.lumos", title: "Lumos", description: "Wand light.", tags: [emits_light(bright_cone_feet: 15, dim_extension_feet: 15)])"#,
        )
        .unwrap(),
        ron::from_str::<crate::ConditionDefinition>(
            r#"(id: "test.condition.bright-sphere", title: "Bright Sphere", description: "A higher-level light.", tags: [emits_light_radius(bright_radius_feet: 20, dim_extension_feet: 20)])"#,
        )
        .unwrap(),
    ]);
    ruleset
}

fn darkness_state(
    darkness: ContentId,
    low_light: &ContentId,
    high_light: &ContentId,
    enemy_distance_feet: u16,
) -> GameState {
    let mut character = super::character_with_known_spell(darkness).unwrap();
    character.spellcasting.slots.insert(
        2,
        CharacterResource {
            current: 1,
            maximum: 1,
        },
    );
    let mut player = super::combat_character(100, 1);
    player.spellcasting.slots[1] = crate::SpellSlotState {
        remaining: 1,
        maximum: 1,
    };
    let mut setup = super::duel_setup();
    setup.enemy_hp = 100;
    setup.enemy_attack_bonus = i8::MIN;
    setup.opponent = Some(crate::DuelOpponent {
        visible: true,
        hostile: true,
        attracted_to_character: false,
        kind: crate::DuelCreatureKind::Living,
        distance_feet: enemy_distance_feet,
        magical_resistance: false,
        size: None,
        on_ground: None,
        wearing_shoes: None,
    });

    let mut state = GameState::new(ContentId::new("test.scene.darkness").unwrap());
    state.character = Some(character);
    state.player_character = Some(player);
    state.combat = Some(CombatState::from_setup(setup));
    state.combat.as_mut().unwrap().conditions = vec![
        light_condition(
            CombatTarget::Player,
            "test.condition.lumos",
            low_light.as_str(),
            0,
        ),
        light_condition(
            CombatTarget::Player,
            "test.condition.bright-sphere",
            high_light.as_str(),
            3,
        ),
        light_condition(
            CombatTarget::Enemy,
            "test.condition.lumos",
            low_light.as_str(),
            0,
        ),
    ];

    state
}

fn darkness_engine() -> GameEngine {
    darkness_engine_at_distance(40)
}

fn darkness_engine_at_distance(enemy_distance_feet: u16) -> GameEngine {
    let darkness = ContentId::new("test.spell.darkness").unwrap();
    let low_light = ContentId::new("test.spell.low-light").unwrap();
    let high_light = ContentId::new("test.spell.high-light").unwrap();
    let state = darkness_state(
        darkness.clone(),
        &low_light,
        &high_light,
        enemy_distance_feet,
    );
    let ruleset = darkness_catalog(&darkness, &low_light, &high_light);
    GameEngine::new_with_magic_rules(
        state,
        913,
        InventoryRules::default(),
        ruleset,
        LootRules::default(),
        crate::MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fixture magic rules are valid"),
    )
}

fn darkness_engine_with_unattended_object(covered: bool) -> GameEngine {
    let darkness = ContentId::new("test.spell.darkness").unwrap();
    let low_light = ContentId::new("test.spell.low-light").unwrap();
    let high_light = ContentId::new("test.spell.high-light").unwrap();
    let mut state = darkness_state(darkness.clone(), &low_light, &high_light, 40);
    state
        .combat
        .as_mut()
        .expect("the fixture has a duel")
        .dropped_objects
        .push(crate::DroppedDuelObject {
            object: crate::HeldDuelObject {
                id: ContentId::new("test.object.unattended-lantern").unwrap(),
                title: "Unattended lantern".to_owned(),
                inventory_item: None,
                disarm_advantage_expires_after_round: None,
            },
            distance_from_enemy_feet: 0,
            direction: crate::DuelObjectDirection::AtFeet,
            blocked_by_opaque_covering: covered,
            player_item: None,
        });
    GameEngine::new_with_magic_rules(
        state,
        913,
        InventoryRules::default(),
        darkness_catalog(&darkness, &low_light, &high_light),
        LootRules::default(),
        crate::MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fixture magic rules are valid"),
    )
}

fn cast_darkness_on_unattended_object() -> GameCommand {
    GameCommand::CastSpellAtAreaPoint {
        spell: ContentId::new("test.spell.darkness").unwrap(),
        slot_level: Some(2),
        free_cast_resource: None,
        character_level: 1,
        target: CombatTarget::Player,
        center_feet_from_player: 40,
        metamagic_options: Vec::new(),
        fierce_spell_level_increase: 0,
        resistant_spell_level_increase: 0,
        condition_to_remove: None,
        held_object_target: Some(ContentId::new("test.object.unattended-lantern").unwrap()),
        object_drop_direction: None,
    }
}

#[test]
fn darkness_centers_on_an_uncovered_unattended_object_and_replays() {
    let mut engine = darkness_engine_with_unattended_object(false);
    let before = engine.state().clone();
    let events = engine.dispatch(cast_darkness_on_unattended_object());

    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
    );
    let cast = events
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast) => Some(cast),
            _ => None,
        })
        .expect("object-centered Darkness records a cast");
    assert_eq!(
        cast.held_object_target.as_ref().map(ContentId::as_str),
        Some("test.object.unattended-lantern")
    );
    assert!(matches!(
        cast.applications.as_slice(),
        [SpellEffectApplication::CombatAreaCreated { area, .. }]
            if area.center_feet_from_player == 40
    ));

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
}

#[test]
fn opaque_covering_blocks_object_centered_darkness_before_spending_a_slot() {
    let mut engine = darkness_engine_with_unattended_object(true);
    let events = engine.dispatch(cast_darkness_on_unattended_object());

    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CommandRejected { reason }
            if reason.contains("opaque covering")
    )));
    assert!(
        engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.areas.is_empty())
    );
    assert_eq!(
        engine
            .state()
            .character
            .as_ref()
            .and_then(|character| character.spellcasting.slots.get(&2))
            .map(|slot| slot.current),
        Some(1)
    );
}

#[test]
fn darkness_dispels_low_level_light_when_its_emission_overlaps_and_replays() {
    let mut engine = darkness_engine();
    let before = engine.state().clone();
    let events = engine.dispatch(GameCommand::CastSpellAtAreaPoint {
        spell: ContentId::new("test.spell.darkness").unwrap(),
        slot_level: Some(2),
        free_cast_resource: None,
        character_level: 1,
        target: CombatTarget::Player,
        center_feet_from_player: 0,
        metamagic_options: Vec::new(),
        fierce_spell_level_increase: 0,
        resistant_spell_level_increase: 0,
        condition_to_remove: None,
        held_object_target: None,
        object_drop_direction: None,
    });

    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
    );
    let cast = events
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast) => Some(cast),
            _ => None,
        })
        .expect("the Darkness cast is recorded");
    assert!(matches!(
        cast.applications.as_slice(),
        [SpellEffectApplication::CombatAreaCreated {
            dispelled_conditions,
            ..
        }] if dispelled_conditions.len() == 2
            && dispelled_conditions.iter().any(|condition| condition.target == CombatTarget::Player)
            && dispelled_conditions.iter().any(|condition| condition.target == CombatTarget::Enemy)
            && dispelled_conditions.iter().all(|condition| condition.source_spell.as_ref().is_some_and(|spell| spell.as_str() == "test.spell.low-light"))
    ));

    let combat = engine.state().combat.as_ref().unwrap();
    assert_eq!(combat.areas.len(), 1);
    assert_eq!(
        combat
            .conditions
            .iter()
            .filter(|condition| condition
                .source_spell
                .as_ref()
                .is_some_and(|spell| { spell.as_str() == "test.spell.low-light" }))
            .map(|condition| condition.target)
            .collect::<Vec<_>>(),
        [],
        "both the in-area source and the outside source whose light reaches Darkness are dispelled"
    );
    assert!(combat.conditions.iter().any(|condition| {
        condition
            .source_spell
            .as_ref()
            .is_some_and(|spell| spell.as_str() == "test.spell.high-light")
    }));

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
    let serialized = ron::to_string(engine.state()).expect("Darkness encounter serializes");
    let restored: GameState = ron::from_str(&serialized).expect("Darkness encounter restores");
    assert_eq!(restored.combat, engine.state().combat);
}

#[test]
fn darkness_preserves_low_level_light_when_its_emission_does_not_overlap() {
    let mut engine = darkness_engine_at_distance(50);
    let events = engine.dispatch(GameCommand::CastSpellAtAreaPoint {
        spell: ContentId::new("test.spell.darkness").unwrap(),
        slot_level: Some(2),
        free_cast_resource: None,
        character_level: 1,
        target: CombatTarget::Player,
        center_feet_from_player: 0,
        metamagic_options: Vec::new(),
        fierce_spell_level_increase: 0,
        resistant_spell_level_increase: 0,
        condition_to_remove: None,
        held_object_target: None,
        object_drop_direction: None,
    });

    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
    );
    assert!(engine.state().combat.as_ref().is_some_and(|combat| {
        combat.conditions.iter().any(|condition| {
            condition.target == CombatTarget::Enemy
                && condition
                    .source_spell
                    .as_ref()
                    .is_some_and(|spell| spell.as_str() == "test.spell.low-light")
        })
    }));
}
