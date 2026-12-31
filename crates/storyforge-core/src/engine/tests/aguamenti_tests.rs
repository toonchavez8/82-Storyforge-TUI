//! Aguamenti's duel-axis flame dousing and dedication upkeep.

use super::*;

const AGUAMENTI: &str = "ww.spell.aguamenti";
const INCENDIO: &str = "ww.spell.incendio-glacia";
const FLAME_CONDITION: &str = "ww.condition.incendio-glacia";

fn aguamenti_spell() -> SpellDefinition {
    SpellDefinition {
        id: ContentId::new(AGUAMENTI).expect("valid spell ID"),
        title: "Aguamenti".to_owned(),
        level: 0,
        school: "Transfiguration".to_owned(),
        tags: Vec::new(),
        description: "A caster-originating flame-dousing cone.".to_owned(),
        ritual: false,
        effects: vec![SpellEffect::CreateCombatArea {
            kind: CombatAreaKind::FlameDousingCone,
            radius_feet: 30,
            radius_feet_per_slot_above: 0,
            duration_rounds: 10,
            disperses_at_wind_speed_mph: None,
            range_feet: 0,
            allow_unattended_object_target: false,
            dispel_light_up_to_spell_level: None,
            blocks_spell_levels_through: None,
            blocks_spell_levels_per_slot_above_base: None,
        }],
        casting: crate::SpellCasting {
            dedication: true,
            targets: crate::SpellTargets::SelfOnly,
            ..crate::SpellCasting::default()
        },
        cantrip_scaling: Vec::new(),
        upcast: Vec::new(),
    }
}

fn flame_condition(target: CombatTarget) -> CombatCondition {
    CombatCondition {
        appearance_description: None,
        target,
        condition: ContentId::new(FLAME_CONDITION).expect("valid condition ID"),
        source_spell: Some(ContentId::new(INCENDIO).expect("valid source spell ID")),
        source_spell_level: Some(0),
        concentration_slot_level: None,
        rounds_remaining: 600,
        ends_on_save: None,
        save_timing: crate::ConditionSaveTiming::EndOfTurn,
        save_dc: None,
        pending_damage: None,
        sustained_cast: None,
    }
}

fn aguamenti_engine(opponent_distance_feet: u16) -> GameEngine {
    let spell = aguamenti_spell();
    let mut character = super::character_with_known_spell(spell.id.clone())
        .expect("known spell character is valid");
    let constitution = ContentId::new("core.ability.constitution").expect("valid ability ID");
    character.abilities.insert(constitution.clone(), 10);
    let mut player = super::combat_character(20, 0);
    player.spellcasting.known_cantrips.push(spell.id.clone());

    let mut setup = super::duel_setup();
    setup.enemy_hp = 20;
    setup.enemy_attack_bonus = i8::MIN;
    setup.opponent = Some(crate::DuelOpponent {
        visible: true,
        hostile: true,
        attracted_to_character: false,
        kind: crate::DuelCreatureKind::Living,
        distance_feet: opponent_distance_feet,
        magical_resistance: false,
        size: None,
        on_ground: None,
        wearing_shoes: None,
    });

    let flame = ron::from_str::<crate::ConditionDefinition>(
        r#"(id: "ww.condition.incendio-glacia", title: "Blue flame", description: "Exposed flame.", tags: [exposed_flame])"#,
    )
    .expect("flame condition is valid");
    let mut state = GameState::new(ContentId::new("test.scene.aguamenti").unwrap());
    state.character = Some(character);
    state.player_character = Some(player);
    state.combat = Some(CombatState::from_setup(setup));
    state.combat.as_mut().expect("duel exists").conditions = vec![
        flame_condition(CombatTarget::Player),
        flame_condition(CombatTarget::Enemy),
    ];
    let mut ruleset_catalog = RulesetCatalog {
        spells: vec![spell],
        conditions: vec![flame],
        ..RulesetCatalog::default()
    };
    ruleset_catalog.abilities.push(crate::AbilityDefinition {
        id: constitution,
        title: "Constitution".to_owned(),
        abbreviation: "CON".to_owned(),
        minimum: 1,
        maximum: 30,
    });
    GameEngine::new_with_magic_rules(
        state,
        7,
        InventoryRules::default(),
        ruleset_catalog,
        LootRules::default(),
        crate::MagicRules::new(9, SpellPreparation::KnownSpells)
            .expect("fixture magic rules are valid"),
    )
}

fn cast_aguamenti() -> GameCommand {
    GameCommand::CastSpellAtTarget {
        spell: ContentId::new(AGUAMENTI).expect("valid spell ID"),
        slot_level: None,
        character_level: 1,
        target: CombatTarget::Player,
    }
}

#[test]
fn aguamenti_extinguishes_flames_in_its_cone_and_replays_its_dedication() {
    let mut engine = aguamenti_engine(25);
    let before = engine.state().clone();
    let events = engine.dispatch(cast_aguamenti());

    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. })),
        "{events:#?}"
    );
    let cast = events
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast) => Some(cast),
            _ => None,
        })
        .expect("Aguamenti records its cast");
    assert!(matches!(
        cast.applications.as_slice(),
        [SpellEffectApplication::CombatAreaCreated {
            area,
            dispelled_conditions,
        }] if area.kind == CombatAreaKind::FlameDousingCone
            && area.center_feet_from_player == 0
            && area.radius_feet == 30
            && dispelled_conditions.len() == 2
    ));

    let combat = engine.state().combat.as_ref().expect("duel remains active");
    assert!(combat.conditions.is_empty());
    assert_eq!(combat.areas.len(), 1);
    assert_eq!(combat.areas[0].rounds_remaining, 9);
    assert!(combat.dedication_upkeep_due);
    assert_eq!(
        crate::engine::active_dedications(combat, &engine.ruleset_catalog),
        [ContentId::new(AGUAMENTI).unwrap()]
    );

    let mut replayed = before;
    apply_events_with_magic_rules(
        &mut replayed,
        &events,
        &engine.inventory_rules,
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert_eq!(replayed.combat, engine.state().combat);
    let saved = ron::to_string(engine.state()).expect("water area serializes");
    let restored: GameState = ron::from_str(&saved).expect("water area restores");
    assert_eq!(restored.combat, engine.state().combat);

    let maintained = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::MaintainDedication,
    });
    assert!(maintained.iter().any(|event| matches!(
        event,
        GameEvent::DedicationMaintained { spells }
            if spells == &[ContentId::new(AGUAMENTI).unwrap()]
    )));
    assert_eq!(
        engine.state().combat.as_ref().unwrap().areas[0].rounds_remaining,
        8
    );
}

#[test]
fn aguamenti_cone_excludes_flames_beyond_thirty_feet_and_tracks_the_caster() {
    let mut engine = aguamenti_engine(35);
    let events = engine.dispatch(cast_aguamenti());
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. })),
        "{events:#?}"
    );

    let combat = engine.state().combat.as_ref().unwrap();
    assert!(combat.conditions.iter().any(|condition| {
        condition.target == CombatTarget::Enemy && condition.condition.as_str() == FLAME_CONDITION
    }));
    assert!(
        combat
            .conditions
            .iter()
            .all(|condition| { condition.target != CombatTarget::Player })
    );

    let area = &combat.areas[0];
    assert!(!area.contains_axis_position(-1));
    assert!(area.contains_axis_position(0));
    assert!(area.contains_axis_position(30));
    assert!(!area.contains_axis_position(31));
    let mut moving_area = area.clone();
    moving_area.follow_player_distance_change(35, 20);
    assert_eq!(moving_area.center_feet_from_player, 0);
    moving_area.follow_player_crossing(20, 5);
    assert_eq!(moving_area.center_feet_from_player, 0);
}

#[test]
fn skipping_aguamenti_upkeep_ends_the_area_before_the_opponent_responds() {
    let mut engine = aguamenti_engine(25);
    engine.dispatch(cast_aguamenti());
    engine
        .state
        .combat
        .as_mut()
        .expect("duel exists")
        .setup
        .escape_dc = 30;
    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::AttemptEscape,
    });

    assert!(
        events.iter().any(|event| matches!(
            event,
            GameEvent::DedicationEnded { spells }
                if spells == &[ContentId::new(AGUAMENTI).unwrap()]
        )),
        "{events:#?}"
    );
    assert!(engine.state().combat.as_ref().is_none_or(|combat| {
        combat
            .areas
            .iter()
            .all(|area| area.source_spell.as_str() != AGUAMENTI)
    }));
}

#[test]
fn maintained_aguamenti_douses_flames_that_entered_its_area() {
    let mut engine = aguamenti_engine(25);
    let combat = engine.state.combat.as_mut().expect("duel exists");
    combat.areas.push(crate::CombatArea {
        kind: CombatAreaKind::FlameDousingCone,
        source_spell: ContentId::new(AGUAMENTI).expect("valid spell ID"),
        center_feet_from_player: 0,
        radius_feet: 30,
        rounds_remaining: 6,
        requires_concentration: false,
        disperses_at_wind_speed_mph: None,
        blocks_spell_levels_through: None,
    });
    combat.dedication_upkeep_due = true;

    let before = engine.state().clone();
    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::MaintainDedication,
    });
    assert!(
        events.iter().any(|event| matches!(
            event,
            GameEvent::DedicationMaintained { spells }
                if spells == &[ContentId::new(AGUAMENTI).unwrap()]
        )),
        "{events:#?}"
    );
    assert!(
        engine
            .state()
            .combat
            .as_ref()
            .expect("duel remains active")
            .conditions
            .is_empty()
    );

    let mut replayed = before;
    apply_events_with_magic_rules(
        &mut replayed,
        &events,
        &engine.inventory_rules,
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert_eq!(replayed.combat, engine.state().combat);
}
