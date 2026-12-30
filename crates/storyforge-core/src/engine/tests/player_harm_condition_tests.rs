//! Conditions that end when player damage is applied, including spell replay.

use super::*;

const SPELL_ID: &str = "test.spell.fire-bolt";
const CHARMED_ID: &str = "test.condition.charmed";
const FIRE_DAMAGE_ID: &str = "core.damage.fire";

fn fire_bolt_engine(seed: u64, immune_to_fire: bool) -> GameEngine {
    let spell_id = ContentId::new(SPELL_ID).expect("spell ID is valid");
    let fire_damage = ContentId::new(FIRE_DAMAGE_ID).expect("damage type ID is valid");
    let charmed = ContentId::new(CHARMED_ID).expect("condition ID is valid");
    let mut ruleset = super::spell_catalog(spell_id.clone());
    ruleset.spells[0].title = "Fire Bolt".to_owned();
    ruleset.spells[0].level = 0;
    ruleset.spells[0].casting.targets = crate::SpellTargets::VisibleCreatureWithin { feet: 120 };
    ruleset.spells[0].effects = vec![SpellEffect::RangedSpellAttack {
        on_hit: vec![SpellEffect::Damage {
            dice: vec![DiceGroup {
                count: 1,
                sides: 10,
            }],
            damage_type: fire_damage.clone(),
            double_damage_to_magic_resistance: false,
        }],
        on_miss: Vec::new(),
        half_damage_on_miss: false,
        merge_upcast_damage_with_base: false,
        on_hit_cantrip_scaling: Vec::new(),
        on_hit_upcast: Vec::new(),
        on_miss_upcast: Vec::new(),
        additional_attacks_upcast: Vec::new(),
    }];
    ruleset.conditions.push(
        ron::from_str::<crate::ConditionDefinition>(
            r#"(id: "test.condition.charmed", title: "Charmed", description: "Ends when the player harms the target.", ends_when_harmed_by_player: true)"#,
        )
        .expect("the Charmed definition is valid"),
    );

    let character =
        super::character_with_known_spell(spell_id).expect("the test character is valid");
    let mut setup = super::duel_setup();
    setup.enemy_hp = 1_000;
    setup.enemy_ac = 0;
    setup.enemy_attack_bonus = -20;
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
    if immune_to_fire {
        setup.enemy_damage_immunities.push(fire_damage);
    }
    let mut state = GameState::new(ContentId::new("test.scene.duel").unwrap());
    state.character = Some(character);
    state.player_character = Some(super::combat_character(100, 0));
    let mut combat = CombatState::from_setup(setup);
    combat.conditions.push(crate::CombatCondition {
        appearance_description: None,
        target: CombatTarget::Enemy,
        condition: charmed,
        source_spell: None,
        source_spell_level: None,
        concentration_slot_level: None,
        rounds_remaining: 600,
        ends_on_save: None,
        save_timing: crate::ConditionSaveTiming::EndOfTurn,
        save_dc: None,
        pending_damage: None,
        sustained_cast: None,
    });
    state.combat = Some(combat);
    GameEngine::new_with_magic_rules(
        state,
        seed,
        InventoryRules::default(),
        ruleset,
        LootRules::default(),
        MagicRules::new(9, SpellPreparation::KnownSpells).expect("test magic rules are valid"),
    )
}

fn cast_fire_bolt(engine: &mut GameEngine) -> Vec<GameEvent> {
    engine.dispatch(GameCommand::CastSpellAtTarget {
        spell: ContentId::new(SPELL_ID).unwrap(),
        slot_level: None,
        character_level: 1,
        target: CombatTarget::Enemy,
    })
}

#[test]
fn positive_spell_damage_ends_charm_and_replays() {
    let mut engine = fire_bolt_engine(17, false);
    let before = engine.state().clone();
    let events = cast_fire_bolt(&mut engine);
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::TargetedSpellCast(cast)
            if cast.applications.iter().any(|application| matches!(
                application,
                SpellEffectApplication::RangedSpellAttack {
                    hit: true,
                    on_hit,
                    ..
                } if matches!(on_hit.as_slice(), [SpellEffectApplication::Damage {
                    current_hit_points,
                    previous_hit_points,
                    ..
                }] if current_hit_points < previous_hit_points)
            ))
    )));
    assert!(
        !engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .conditions
            .iter()
            .any(|active| {
                active.condition.as_str() == CHARMED_ID && active.target == CombatTarget::Enemy
            })
    );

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
}

#[test]
fn immune_spell_damage_does_not_end_charm_and_replays() {
    let mut engine = fire_bolt_engine(17, true);
    let before = engine.state().clone();
    let events = cast_fire_bolt(&mut engine);
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::TargetedSpellCast(cast)
            if cast.applications.iter().any(|application| matches!(
                application,
                SpellEffectApplication::RangedSpellAttack {
                    hit: true,
                    on_hit,
                    ..
                } if matches!(on_hit.as_slice(), [SpellEffectApplication::Damage {
                    damage_immune: true,
                    previous_hit_points,
                    current_hit_points,
                    ..
                }] if current_hit_points == previous_hit_points)
            ))
    )));
    assert!(
        engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .conditions
            .iter()
            .any(|active| {
                active.condition.as_str() == CHARMED_ID && active.target == CombatTarget::Enemy
            })
    );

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
}
