//! Barrier targeting, slot thresholds, Omnifracto removal, and save replay.

use super::*;

fn barrier_area(source_spell: &str, center: i32, radius: u16, level_ceiling: u8) -> CombatArea {
    CombatArea {
        kind: CombatAreaKind::SpellBarrier,
        source_spell: ContentId::new(source_spell).expect("valid barrier source ID"),
        center_feet_from_player: center,
        radius_feet: radius,
        rounds_remaining: 10,
        requires_concentration: true,
        disperses_at_wind_speed_mph: None,
        blocks_spell_levels_through: Some(level_ceiling),
    }
}

fn protego_spell() -> SpellDefinition {
    SpellDefinition {
        id: ContentId::new("test.spell.protego-totalum").expect("valid spell ID"),
        title: "Protego Totalum".to_owned(),
        level: 6,
        school: "Healing".to_owned(),
        tags: vec![crate::SpellTag::Defensive],
        description: "A concentration-bound barrier.".to_owned(),
        ritual: false,
        effects: vec![SpellEffect::CreateCombatArea {
            kind: CombatAreaKind::SpellBarrier,
            radius_feet: 10,
            radius_feet_per_slot_above: 0,
            duration_rounds: 10,
            disperses_at_wind_speed_mph: None,
            range_feet: 0,
            allow_unattended_object_target: false,
            dispel_light_up_to_spell_level: None,
            blocks_spell_levels_through: Some(5),
            blocks_spell_levels_per_slot_above_base: Some(1),
        }],
        casting: crate::SpellCasting {
            concentration: true,
            targets: crate::SpellTargets::SelfOnly,
            ..crate::SpellCasting::default()
        },
        cantrip_scaling: Vec::new(),
        upcast: Vec::new(),
    }
}

fn spell(
    id: &str,
    title: &str,
    level: u8,
    targets: crate::SpellTargets,
    effects: Vec<SpellEffect>,
) -> SpellDefinition {
    SpellDefinition {
        id: ContentId::new(id).expect("valid spell ID"),
        title: title.to_owned(),
        level,
        school: "Charms".to_owned(),
        tags: Vec::new(),
        description: "A deterministic test spell.".to_owned(),
        ritual: false,
        effects,
        casting: crate::SpellCasting {
            targets,
            ..crate::SpellCasting::default()
        },
        cantrip_scaling: Vec::new(),
        upcast: Vec::new(),
    }
}

fn duel_at_distance(distance_feet: u16) -> CombatState {
    let mut setup = super::duel_setup();
    setup.enemy_hp = 1_000;
    setup.enemy_attack_bonus = -20;
    setup.opponent = Some(crate::DuelOpponent {
        visible: true,
        hostile: true,
        attracted_to_character: false,
        kind: crate::DuelCreatureKind::Living,
        distance_feet,
        magical_resistance: false,
        size: None,
        on_ground: None,
        wearing_shoes: None,
    });
    CombatState::from_setup(setup)
}

fn engine_with_spells(
    spells: Vec<SpellDefinition>,
    known_spells: &[&str],
    slot_levels: &[u8],
    combat: CombatState,
) -> GameEngine {
    let mut character = CharacterAggregate::new(
        ContentId::new("test.ruleset").expect("valid ruleset ID"),
        "test-fingerprint".to_owned(),
    );
    character.spellcasting.known_spells = known_spells
        .iter()
        .map(|spell| ContentId::new(*spell).expect("valid spell ID"))
        .collect();
    let mut player = super::combat_character(100, 0);
    for level in slot_levels {
        character.spellcasting.slots.insert(
            *level,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        player.spellcasting.slots[usize::from(*level - 1)] = crate::SpellSlotState {
            remaining: 1,
            maximum: 1,
        };
    }

    let mut state =
        GameState::new(ContentId::new("test.scene.protego-totalum").expect("valid scene ID"));
    state.character = Some(character);
    state.player_character = Some(player);
    state.combat = Some(combat);
    GameEngine::new_with_magic_rules(
        state,
        913,
        InventoryRules::default(),
        RulesetCatalog {
            spells,
            ..RulesetCatalog::default()
        },
        LootRules::default(),
        crate::MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fixture magic rules are valid"),
    )
}

fn cast_targeted(spell: &str, slot_level: u8, target: CombatTarget) -> GameCommand {
    GameCommand::CastSpellAtTarget {
        spell: ContentId::new(spell).expect("valid spell ID"),
        slot_level: Some(slot_level),
        character_level: 17,
        target,
    }
}

#[test]
fn barrier_blocks_outside_attacks_and_base_level_spells_only_inside_its_radius() {
    let mut combat = duel_at_distance(30);
    combat
        .areas
        .push(barrier_area("test.spell.protego-totalum", 0, 10, 5));

    assert!(combat.barrier_blocks_effect_from(CombatTarget::Enemy, CombatTarget::Player, None));
    assert!(combat.barrier_blocks_effect_from(CombatTarget::Enemy, CombatTarget::Player, Some(5)));
    assert!(!combat.barrier_blocks_effect_from(CombatTarget::Enemy, CombatTarget::Player, Some(6)));
    assert!(!combat.barrier_blocks_effect_from(CombatTarget::Player, CombatTarget::Enemy, Some(1)));

    let mut opposite_barrier = duel_at_distance(10);
    opposite_barrier
        .areas
        .push(barrier_area("test.spell.protego-totalum", 10, 5, 5));
    assert!(opposite_barrier.barrier_blocks_effect_from(
        CombatTarget::Player,
        CombatTarget::Enemy,
        None
    ));
    assert!(opposite_barrier.barrier_blocks_effect_from(
        CombatTarget::Player,
        CombatTarget::Enemy,
        Some(1)
    ));
    assert!(!opposite_barrier.barrier_blocks_effect_from(
        CombatTarget::Player,
        CombatTarget::Enemy,
        Some(6)
    ));
}

#[test]
fn protego_cast_scales_its_level_ceiling_and_replays_after_save_round_trip() {
    for (slot_level, expected_ceiling) in [(6, 5), (7, 6)] {
        let spell = protego_spell();
        let spell_id = spell.id.to_string();
        let engine = engine_with_spells(
            vec![spell],
            &[&spell_id],
            &[slot_level],
            duel_at_distance(30),
        );
        let initial = engine.state().clone();
        let mut engine = engine;
        let events = engine.dispatch(cast_targeted(&spell_id, slot_level, CombatTarget::Player));

        assert!(
            !events
                .iter()
                .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
        );
        let area = engine
            .state()
            .combat
            .as_ref()
            .and_then(|combat| combat.areas.first())
            .expect("Protego Totalum creates a persistent barrier");
        assert_eq!(area.kind, CombatAreaKind::SpellBarrier);
        assert_eq!(area.center_feet_from_player, 0);
        assert_eq!(area.radius_feet, 10);
        // The cast resolves the enemy turn, so one combat round has elapsed.
        assert_eq!(area.rounds_remaining, 9);
        assert!(area.requires_concentration);
        assert_eq!(area.blocks_spell_levels_through, Some(expected_ceiling));

        let mut replayed = initial;
        super::apply_events_with_magic_rules(
            &mut replayed,
            &events,
            &InventoryRules::default(),
            &LootRules::default(),
            &engine.ruleset_catalog,
            &engine.magic_rules,
        );
        assert_eq!(replayed.combat, engine.state().combat);
        let saved = ron::to_string(engine.state()).expect("barrier state serializes");
        let restored: GameState = ron::from_str(&saved).expect("barrier state restores");
        assert_eq!(restored.combat, engine.state().combat);
    }
}

#[test]
fn an_upcast_low_level_spell_is_blocked_while_a_sixth_level_spell_passes() {
    let defensive_dispel = || SpellEffect::DispelSpellsByConditionTag {
        tag: crate::ConditionTag::DefensiveMagic,
    };
    let low_spell = spell(
        "test.spell.low-level",
        "Low Level Dispel",
        1,
        crate::SpellTargets::CreatureWithin { feet: 60 },
        vec![defensive_dispel()],
    );
    let high_spell = spell(
        "test.spell.high-level",
        "High Level Dispel",
        6,
        crate::SpellTargets::CreatureWithin { feet: 60 },
        vec![defensive_dispel()],
    );
    let mut combat = duel_at_distance(10);
    combat
        .areas
        .push(barrier_area("test.spell.protego-totalum", 10, 5, 5));
    let mut engine = engine_with_spells(
        vec![low_spell, high_spell],
        &["test.spell.low-level", "test.spell.high-level"],
        &[6, 7],
        combat,
    );

    let blocked = engine.dispatch(cast_targeted(
        "test.spell.low-level",
        7,
        CombatTarget::Enemy,
    ));
    assert!(blocked.iter().any(|event| matches!(
        event,
        GameEvent::CommandRejected { reason }
            if reason.contains("spell barrier")
    )));
    assert_eq!(
        engine
            .state()
            .character
            .as_ref()
            .and_then(|character| character.spellcasting.slots.get(&7))
            .map(|slot| slot.current),
        Some(1),
        "the blocked low-level spell does not spend its upcast slot"
    );

    let allowed = engine.dispatch(cast_targeted(
        "test.spell.high-level",
        6,
        CombatTarget::Enemy,
    ));
    assert!(
        !allowed
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
    );
    assert!(
        allowed
            .iter()
            .any(|event| matches!(event, GameEvent::TargetedSpellCast(_)))
    );
}

#[test]
fn omnifracto_removes_a_tagged_barrier_and_replays_without_removing_other_areas() {
    let omnifracto = spell(
        "test.spell.omnifracto",
        "Omnifracto",
        5,
        crate::SpellTargets::CreatureWithin { feet: 90 },
        vec![
            SpellEffect::DispelSpellsByConditionTag {
                tag: crate::ConditionTag::DefensiveMagic,
            },
            SpellEffect::DispelCombatAreasBySpellTag {
                tag: crate::SpellTag::Defensive,
            },
        ],
    );
    let grease = spell(
        "test.spell.grease",
        "Grease",
        1,
        crate::SpellTargets::PointWithin { feet: 60 },
        Vec::new(),
    );
    let mut combat = duel_at_distance(30);
    combat
        .areas
        .push(barrier_area("test.spell.protego-totalum", 0, 10, 5));
    combat.areas.push(CombatArea {
        kind: CombatAreaKind::DifficultTerrain,
        source_spell: ContentId::new("test.spell.grease").unwrap(),
        center_feet_from_player: 0,
        radius_feet: 5,
        rounds_remaining: 10,
        requires_concentration: false,
        disperses_at_wind_speed_mph: None,
        blocks_spell_levels_through: None,
    });
    let mut engine = engine_with_spells(
        vec![
            SpellDefinition {
                tags: vec![crate::SpellTag::Defensive],
                ..protego_spell()
            },
            omnifracto,
            grease,
        ],
        &["test.spell.omnifracto"],
        &[5],
        combat,
    );
    let initial = engine.state().clone();
    let events = engine.dispatch(cast_targeted(
        "test.spell.omnifracto",
        5,
        CombatTarget::Player,
    ));

    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
    );
    let areas = &engine
        .state()
        .combat
        .as_ref()
        .expect("the duel remains active")
        .areas;
    assert_eq!(areas.len(), 1);
    assert_eq!(areas[0].source_spell.as_str(), "test.spell.grease");
    let mut replayed = initial;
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
fn an_area_spell_excludes_creatures_inside_a_barrier_from_outside() {
    let fire_damage = SpellEffect::Damage {
        dice: vec![DiceGroup { count: 1, sides: 4 }],
        damage_type: ContentId::new("test.damage.force").unwrap(),
        double_damage_to_magic_resistance: false,
    };
    let fireball = spell(
        "test.spell.area-burst",
        "Area Burst",
        3,
        crate::SpellTargets::PointWithin { feet: 60 },
        vec![SpellEffect::Area {
            radius_feet: 5,
            radius_feet_per_slot_above: 0,
            push_non_center_on_failure_feet: None,
            effects: vec![SpellEffect::SavingThrow {
                ability: ContentId::new("core.ability.dexterity").unwrap(),
                on_success: vec![fire_damage.clone()],
                on_failure: vec![fire_damage],
                half_damage_on_success: true,
                upcast: Vec::new(),
            }],
        }],
    );
    let ruleset = RulesetCatalog {
        spells: vec![protego_spell(), fireball],
        abilities: vec![AbilityDefinition {
            id: ContentId::new("core.ability.dexterity").unwrap(),
            title: "Dexterity".to_owned(),
            abbreviation: "DEX".to_owned(),
            minimum: 3,
            maximum: 20,
        }],
        ..RulesetCatalog::default()
    };
    let mut combat = duel_at_distance(10);
    combat
        .areas
        .push(barrier_area("test.spell.protego-totalum", 10, 5, 5));
    let mut character = CharacterAggregate::new(
        ContentId::new("test.ruleset").unwrap(),
        "test-fingerprint".to_owned(),
    );
    character
        .spellcasting
        .known_spells
        .push(ContentId::new("test.spell.area-burst").unwrap());
    character.spellcasting.slots.insert(
        3,
        CharacterResource {
            current: 1,
            maximum: 1,
        },
    );
    let mut player = super::combat_character(100, 0);
    player.spellcasting.slots[2] = crate::SpellSlotState {
        remaining: 1,
        maximum: 1,
    };
    let mut state = GameState::new(ContentId::new("test.scene.barrier-area").unwrap());
    state.character = Some(character);
    state.player_character = Some(player);
    state.combat = Some(combat);
    let mut engine = GameEngine::new_with_magic_rules(
        state,
        919,
        InventoryRules::default(),
        ruleset,
        LootRules::default(),
        crate::MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fixture magic rules are valid"),
    );

    let events = engine.dispatch(GameCommand::CastSpellAtAreaPoint {
        spell: ContentId::new("test.spell.area-burst").unwrap(),
        slot_level: Some(3),
        free_cast_resource: None,
        character_level: 17,
        target: CombatTarget::Player,
        center_feet_from_player: 10,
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
            .any(|event| matches!(event, GameEvent::CommandRejected { .. })),
        "area spell should resolve with the barrier-filtered target list: {events:#?}"
    );
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::TargetedSpellCast(cast)
            if matches!(cast.applications.as_slice(), [SpellEffectApplication::Area {
                targets,
                ..
            }] if targets.is_empty())
    )));
}

#[test]
fn old_saved_areas_decode_without_the_optional_barrier_threshold() {
    let old_save = r#"(kind: DifficultTerrain, source_spell: "test.spell.grease", center_feet_from_player: 0, radius_feet: 5, rounds_remaining: 10, requires_concentration: false, disperses_at_wind_speed_mph: None)"#;

    let area: CombatArea = ron::from_str(old_save).expect("legacy combat area remains readable");

    assert_eq!(area.blocks_spell_levels_through, None);
}
