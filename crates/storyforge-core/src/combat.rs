//! Public combat models and tactical rule modules.

mod action;
mod ai;
mod allies;
mod area;
mod battlefield;
mod boss;
mod counter;
mod hostile_spells;
mod morale;
mod objective;
mod opponents;
mod reaction;
mod setup;
mod state;
mod zones;
pub use action::CombatAction;
pub use ai::{
    AiAction, AiActionScore, AiCandidate, AiDecision, AiGoalCondition, AiGoalDefinition,
    AiGoalKind, AiGoalScore, AiObservedAction, AiPersonality, AiProfile, AiView, AiWeights,
    choose_ai_action, choose_ai_action_with_goals,
};
pub use allies::{AllyId, DuelAllyDefinition, DuelAllyState};
pub use battlefield::{
    BattlefieldActor, BattlefieldDefinition, BattlefieldState, CombatantSnapshot, Cover, CoverArea,
    CoverRules,
};
pub use boss::{
    BossAction, BossActionChanges, BossDefinition, BossEntryEffect, BossPhaseDefinition,
    BossPhaseTrigger,
};
pub(crate) use boss::{advance_boss, append_boss_entry_effects};
pub use counter::CounterDefinition;
pub use hostile_spells::{
    hostile_spell_effects_need_attack_bonus, hostile_spell_effects_need_casting_ability_modifier,
    hostile_spell_effects_supported, hostile_spell_effects_supported_with_attack_bonus,
    hostile_spell_effects_supported_with_caster_stats,
};
pub(crate) use morale::advance_morale;
pub use morale::{
    MoraleDefinition, MoraleIntimidation, MoraleState, SurrenderDemandStatus, SurrenderResponse,
    SurrenderStatus,
};
pub use objective::{
    CombatObjectiveDefinition, CombatObjectiveKind, HazardDefinition, InteractableDefinition,
    MagicalHazardCondition, TacticalDefinition,
};
pub use opponents::{
    AdditionalOpponentState, DuelOpponentAttack, DuelOpponentDefinition, OpponentId,
};
pub(crate) use reaction::reaction_accepts;
pub use reaction::{CombatReactionPrompt, CombatReactionTrigger};
pub use zones::{SummonDefinition, SummonedAlly, TacticalZone, TimedThreat, ZoneVisibility};

pub use area::{CombatArea, CombatAreaKind};
pub use setup::{
    CombatActor, CombatLifeState, CombatOutcome, CombatTarget, CreatureSize, DroppedDuelObject,
    DuelCreatureKind, DuelHostileSpellAction, DuelMovement, DuelMovementEnvironment,
    DuelObjectDirection, DuelOpponent, DuelSetup, HeldDuelObject, RestInterruption,
};
pub use state::{
    ActionSurgePhase, CombatCondition, CombatState, ConcentrationSave, HostileSpellCast,
    HostileSpellDeflection, HostileSpellcastingSave, PendingAdditionalOpponentConditionForesight,
    PendingAdditionalOpponentForesight, PendingCleaveAttack, PendingCombatDamage,
    PendingConditionResistance, PendingDelayedSpell, PendingEnemyAttack, PendingEnemySpell,
    PendingHazardResistance, PendingHostileDelayedSpell, PendingProtectionAttack, SustainedCast,
    TemporaryExhaustionState,
};

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::{ContentId, DiceRollRequest, GameEvent, GameState, RulesetCatalog, apply_events};

    use super::*;

    #[test]
    fn old_held_object_save_defaults_to_no_disarm_protection() {
        let previous = r#"(id: "test.object.practice-wand", title: "Practice Wand")"#;
        let object: HeldDuelObject =
            ron::from_str(previous).expect("old held-object saves should remain readable");

        assert_eq!(object.disarm_advantage_expires_after_round, None);
        let serialized = ron::ser::to_string(&object).expect("held object should serialize");
        assert!(!serialized.contains("disarm_advantage_expires_after_round"));
    }

    #[test]
    fn old_dropped_object_save_defaults_to_no_opaque_covering() {
        let object = DroppedDuelObject {
            object: HeldDuelObject {
                id: ContentId::new("test.object.covered-lantern").expect("valid object ID"),
                title: "Covered lantern".to_owned(),
                inventory_item: None,
                disarm_advantage_expires_after_round: None,
            },
            distance_from_enemy_feet: 0,
            direction: DuelObjectDirection::AtFeet,
            blocked_by_opaque_covering: true,
            player_item: None,
        };
        let current = ron::ser::to_string(&object).expect("dropped object should serialize");
        let legacy = current.replace(",blocked_by_opaque_covering:true", "");
        assert_ne!(
            legacy, current,
            "the new field is omitted from the legacy save"
        );
        let restored: DroppedDuelObject =
            ron::from_str(&legacy).expect("older dropped-object saves remain readable");

        assert!(!restored.blocked_by_opaque_covering);
    }

    #[test]
    fn persistent_area_tracks_player_motion_and_checks_obscured_segments() {
        let mut area = CombatArea {
            kind: CombatAreaKind::HeavyObscurement,
            source_spell: ContentId::new("test.spell.nebulus").expect("valid spell ID"),
            center_feet_from_player: 30,
            radius_feet: 20,
            rounds_remaining: 10,
            requires_concentration: true,
            disperses_at_wind_speed_mph: Some(10),
            blocks_spell_levels_through: None,
        };

        assert!(area.contains_combatant(CombatTarget::Enemy, 45));
        assert!(area.intersects_sight_segment(0, 60));
        assert!(!area.intersects_sight_segment(0, 5));
        assert!(area.intersects_sight_segment(60, 0));

        area.follow_player_distance_change(60, 45);
        assert_eq!(area.center_feet_from_player, 15);
        area.follow_player_distance_change(45, 60);
        assert_eq!(area.center_feet_from_player, 30);

        area.rounds_remaining = 0;
        assert!(!area.contains_combatant(CombatTarget::Enemy, 45));
        assert!(!area.intersects_sight_segment(0, 60));
    }

    #[test]
    fn previous_duel_opponent_content_defaults_target_facts_to_unknown() {
        let previous =
            r"(kind: Undead, distance_feet: 30, visible: true, magical_resistance: false)";
        let opponent: DuelOpponent =
            ron::from_str(previous).expect("previous opponent content should remain readable");

        assert_eq!(opponent.size, None);
        assert_eq!(opponent.on_ground, None);
    }

    #[test]
    fn hostile_spell_support_matches_the_enemy_casting_data() {
        let damage = crate::SpellEffect::Damage {
            dice: vec![crate::DiceGroup { count: 1, sides: 6 }],
            damage_type: ContentId::new("core.damage.force").expect("valid damage ID"),
            double_damage_to_magic_resistance: false,
        };
        let save = crate::SpellEffect::SavingThrow {
            ability: ContentId::new("core.ability.dexterity").expect("valid ability ID"),
            on_success: vec![damage.clone()],
            on_failure: vec![damage.clone()],
            half_damage_on_success: true,
            upcast: Vec::new(),
        };
        assert!(hostile_spell_effects_supported(std::slice::from_ref(&save)));
        let attack = crate::SpellEffect::RangedSpellAttack {
            on_hit: vec![damage],
            on_miss: Vec::new(),
            half_damage_on_miss: false,
            merge_upcast_damage_with_base: false,
            on_miss_upcast: Vec::new(),
            on_hit_cantrip_scaling: Vec::new(),
            on_hit_upcast: Vec::new(),
            additional_attacks_upcast: Vec::new(),
        };
        assert!(!hostile_spell_effects_supported(std::slice::from_ref(
            &attack
        )));
        assert!(hostile_spell_effects_supported_with_attack_bonus(
            std::slice::from_ref(&attack),
            Some(5)
        ));
        let ability_damage_attack = crate::SpellEffect::RangedSpellAttack {
            on_hit: vec![crate::SpellEffect::CastingAbilityDamage {
                dice: vec![crate::DiceGroup { count: 1, sides: 6 }],
                damage_type: ContentId::new("core.damage.force").expect("valid damage ID"),
                ability_modifier_multiplier: 1,
                double_damage_to_magic_resistance: false,
            }],
            on_miss: Vec::new(),
            half_damage_on_miss: false,
            merge_upcast_damage_with_base: false,
            on_miss_upcast: Vec::new(),
            on_hit_cantrip_scaling: Vec::new(),
            on_hit_upcast: Vec::new(),
            additional_attacks_upcast: Vec::new(),
        };
        assert!(hostile_spell_effects_need_casting_ability_modifier(
            std::slice::from_ref(&ability_damage_attack)
        ));
        assert!(!hostile_spell_effects_supported_with_attack_bonus(
            std::slice::from_ref(&ability_damage_attack),
            Some(5)
        ));
        assert!(hostile_spell_effects_supported_with_caster_stats(
            std::slice::from_ref(&ability_damage_attack),
            Some(5),
            Some(3)
        ));
        let knockback_save = crate::SpellEffect::SavingThrow {
            ability: ContentId::new("core.ability.strength").expect("valid ability ID"),
            on_success: vec![crate::SpellEffect::Knockback {
                base_feet: 5,
                casting_modifier_multiplier: 1,
                feet_per_spell_level_above_base: 0,
                allow_held_object_target: false,
                contest_strength_modifier: None,
            }],
            on_failure: Vec::new(),
            half_damage_on_success: false,
            upcast: Vec::new(),
        };
        assert!(hostile_spell_effects_need_casting_ability_modifier(
            std::slice::from_ref(&knockback_save)
        ));
        assert!(hostile_spell_effects_supported_with_caster_stats(
            std::slice::from_ref(&knockback_save),
            None,
            Some(3)
        ));
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the compatibility test covers all serialized combat fields and legacy defaults"
    )]
    #[test]
    fn pre_bonus_action_combat_payload_defaults_to_unused() {
        let setup = DuelSetup {
            rest_interruption: None,
            enemy_aura: None,
            player_surprised: false,
            battlefield: None,
            encounter_id: ContentId::new("test.encounter").expect("valid encounter ID"),
            enemy_name: "Training Shade".to_owned(),
            enemy_hp: 4,
            enemy_ac: 12,
            enemy_attack_bonus: 2,
            enemy_saving_throw_modifiers: BTreeMap::new(),
            enemy_damage_resistances: Vec::new(),
            enemy_damage_immunities: Vec::new(),
            enemy_damage_vulnerabilities: Vec::new(),
            enemy_basic_attack_damage_type: None,
            enemy_basic_attack_magical: false,
            enemy_ability_check_modifiers: std::collections::BTreeMap::new(),
            movement: None,
            enemy_spell_action: None,
            enemy_damage: DiceRollRequest {
                label: "shade damage".to_owned(),
                dice: Vec::new(),
                modifier: 0,
                mode: crate::RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
            escape_dc: 12,
            victory_target: None,
            escape_target: None,
            defeat_target: None,
            item_name: "Tonic".to_owned(),
            additional_opponents: Vec::new(),
            opponent: None,
            enemy_relationship_actor: None,
            enemy_held_objects: Vec::new(),
            initial_dropped_objects: Vec::new(),
            item_heal: 4,
        };
        let mut current = CombatState::from_setup(setup);
        current.player_movement_used = true;
        current.player_movement_spent_feet = 15;
        let serialized = ron::ser::to_string(&current).expect("combat state should serialize");
        let legacy = serialized
            .replace("bonus_action_used:false,", "")
            .replace("bonus_spell_limits_action:false,", "")
            .replace("enemy_exhaustion_levels:0,", "")
            .replace("player_reaction_used:false,", "")
            .replace("dedication_upkeep_due:false,", "")
            .replace("player_life_state:Some(Conscious),", "")
            .replace("enemy_life_state:Some(Conscious),", "")
            .replace("player_movement_spent_feet:15,", "")
            .replace("enemy_saving_throw_modifiers:{},", "")
            .replace("enemy_held_objects:[],", "")
            .replace("dropped_objects:[],", "")
            .replace("areas:[],", "")
            .replace("opponent:None,", "");
        assert_ne!(
            serialized, legacy,
            "the new field should be present in current saves"
        );

        let restored: CombatState =
            ron::from_str(&legacy).expect("legacy combat payload should deserialize");
        assert!(!restored.bonus_action_used);
        assert!(!restored.bonus_spell_limits_action);
        assert_eq!(restored.enemy_exhaustion_levels, 0);
        assert!(restored.player_movement_used);
        assert_eq!(restored.player_movement_spent_feet, 0);
        assert!(restored.dedication_upkeep_due);
        assert!(restored.pending_enemy_attack.is_none());
        assert!(restored.pending_additional_opponent_foresight.is_none());
        assert!(
            restored
                .pending_additional_opponent_condition_foresight
                .is_none()
        );
        assert!(restored.pending_enemy_spell.is_none());
        assert!(restored.pending_condition_resistance.is_none());
        assert!(!restored.player_reaction_used);
        assert!(restored.setup.enemy_saving_throw_modifiers.is_empty());
        assert!(restored.setup.enemy_damage_resistances.is_empty());
        assert!(restored.setup.enemy_damage_immunities.is_empty());
        assert!(restored.setup.enemy_basic_attack_damage_type.is_none());
        assert!(restored.setup.enemy_spell_action.is_none());
        assert!(restored.setup.opponent.is_none());
        assert!(restored.setup.additional_opponents.is_empty());
        assert!(restored.additional_opponents.is_empty());
        assert!(restored.setup.enemy_held_objects.is_empty());
        assert!(restored.enemy_held_objects.is_empty());
        assert!(restored.dropped_objects.is_empty());
        assert!(restored.areas.is_empty());
        assert_eq!(
            restored.life_state(CombatTarget::Enemy, 10),
            CombatLifeState::Conscious
        );

        let mut paused = restored;
        paused.pending_enemy_attack = Some(PendingEnemyAttack {
            roll: crate::DiceRoll {
                request: DiceRollRequest {
                    label: "Training Shade attack".to_owned(),
                    dice: vec![crate::DiceGroup {
                        count: 1,
                        sides: 20,
                    }],
                    modifier: 2,
                    mode: crate::RollMode::Normal,
                    drop_lowest: 0,
                    drop_highest: 0,
                    d20_floor: None,
                },
                dice: vec![crate::RolledDie {
                    sides: 20,
                    value: 12,
                    kept: true,
                }],
                total: 14,
            },
            target_ac: 12,
            available_spells: vec![ContentId::new("test.spell.protego").expect("valid spell ID")],
            attacker_opponent: None,
        });
        let paused_save = ron::ser::to_string(&paused).expect("paused combat should serialize");
        let paused_restored: CombatState =
            ron::from_str(&paused_save).expect("paused combat should deserialize");
        assert_eq!(
            paused_restored.pending_enemy_attack,
            paused.pending_enemy_attack
        );

        paused.pending_enemy_attack = None;
        paused.pending_condition_resistance = Some(PendingConditionResistance {
            source_spell: ContentId::new("test.spell.binding").expect("valid spell ID"),
            resource: ContentId::new("test.resource.condition-resistance")
                .expect("valid resource ID"),
            conditions: vec![ContentId::new("test.condition.bound").expect("valid condition ID")],
        });
        paused.player_reaction_used = true;
        let reaction_save =
            ron::ser::to_string(&paused).expect("condition reaction should serialize");
        let reaction_restored: CombatState =
            ron::from_str(&reaction_save).expect("condition reaction should deserialize");
        assert_eq!(
            reaction_restored.pending_condition_resistance,
            paused.pending_condition_resistance
        );
        assert!(reaction_restored.player_reaction_used);

        let legacy_downed = legacy.replace("enemy_hp:4,", "enemy_hp:0,");
        let restored_downed: CombatState =
            ron::from_str(&legacy_downed).expect("legacy zero-HP combat should deserialize");
        assert_eq!(
            restored_downed.life_state(CombatTarget::Enemy, 10),
            CombatLifeState::Downed
        );

        let mut inconsistent = restored_downed;
        inconsistent.enemy_life_state = Some(CombatLifeState::Conscious);
        assert_eq!(
            inconsistent.life_state(CombatTarget::Enemy, 10),
            CombatLifeState::Downed,
            "zero hit points cannot be conscious even if a save says otherwise"
        );
        inconsistent.enemy_life_state = Some(CombatLifeState::Stable);
        assert_eq!(
            inconsistent.life_state(CombatTarget::Enemy, 10),
            CombatLifeState::Stable
        );
        inconsistent.enemy_hp = 1;
        assert_eq!(
            inconsistent.life_state(CombatTarget::Enemy, 10),
            CombatLifeState::Conscious,
            "positive hit points restore consciousness"
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the test follows one roster fixture through save, resume, and targeted damage replay"
    )]
    fn combat_state_preserves_additional_opponent_identity_order_and_positions() {
        let setup = DuelSetup {
            rest_interruption: None,
            enemy_aura: None,
            player_surprised: false,
            battlefield: None,
            encounter_id: ContentId::new("test.encounter.multiple-opponents")
                .expect("valid encounter ID"),
            enemy_name: "Primary shade".to_owned(),
            enemy_hp: 20,
            enemy_ac: 12,
            enemy_attack_bonus: 2,
            enemy_saving_throw_modifiers: BTreeMap::new(),
            enemy_damage_resistances: Vec::new(),
            enemy_damage_immunities: Vec::new(),
            enemy_damage_vulnerabilities: Vec::new(),
            enemy_ability_check_modifiers: BTreeMap::new(),
            enemy_damage: DiceRollRequest {
                label: "primary shade damage".to_owned(),
                dice: Vec::new(),
                modifier: 1,
                mode: crate::RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
            enemy_basic_attack_damage_type: None,
            enemy_basic_attack_magical: false,
            opponent: Some(DuelOpponent {
                kind: DuelCreatureKind::Humanoid,
                distance_feet: 15,
                visible: true,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size: Some(CreatureSize::Medium),
                on_ground: Some(true),
                wearing_shoes: None,
            }),
            enemy_relationship_actor: None,
            additional_opponents: vec![additional_opponent(9, 10), additional_opponent(2, 20)],
            enemy_held_objects: Vec::new(),
            initial_dropped_objects: Vec::new(),
            movement: None,
            enemy_spell_action: None,
            escape_dc: 12,
            victory_target: None,
            escape_target: None,
            defeat_target: None,
            item_name: "Tonic".to_owned(),
            item_heal: 4,
        };
        assert!(setup.has_valid_additional_opponents());
        let ally = DuelAllyDefinition {
            id: AllyId(1),
            name: "Courtyard partner".to_owned(),
            hit_points: 8,
            armor_class: 12,
            position_feet: 5,
        };
        let mut setup = setup;
        setup.opponent.as_mut().unwrap().kind = DuelCreatureKind::Beast;
        setup.additional_opponents[0].targeting.kind = DuelCreatureKind::Beast;
        setup.additional_opponents[0].identical_to = Some(CombatTarget::Enemy);
        setup.additional_opponents[1].targeting.kind = DuelCreatureKind::Beast;
        setup.additional_opponents[1].identical_to =
            Some(CombatTarget::AdditionalOpponent(OpponentId(9)));
        assert!(setup.has_valid_identical_beast_groups());
        assert!(setup.are_identical_beasts(
            CombatTarget::Enemy,
            CombatTarget::AdditionalOpponent(OpponentId(2)),
        ));
        let mut invalid_group = setup.clone();
        invalid_group.additional_opponents[1].identical_to =
            Some(CombatTarget::AdditionalOpponent(OpponentId(2)));
        assert!(!invalid_group.has_valid_identical_beast_groups());
        setup.battlefield = Some(BattlefieldDefinition {
            allies: vec![ally.clone()],
            ..BattlefieldDefinition::default()
        });

        let mut combat = CombatState::from_setup(setup);
        assert_eq!(combat.allies, [DuelAllyState::from_definition(&ally)]);
        combat.allies[0].hit_points = 4;
        combat
            .battlefield
            .as_mut()
            .expect("the ally needs a saved position")
            .positions
            .insert(BattlefieldActor::Ally(ally.id), 10);
        assert_eq!(
            combat
                .additional_opponents
                .iter()
                .map(|opponent| opponent.id)
                .collect::<Vec<_>>(),
            [OpponentId(9), OpponentId(2)]
        );
        assert!(combat.additional_opponents.iter().all(|opponent| {
            opponent.hit_points == 12 && opponent.life_state == Some(CombatLifeState::Conscious)
        }));
        let positions = &combat
            .battlefield
            .as_ref()
            .expect("additional opponents need saved positions")
            .positions;
        assert_eq!(
            positions[&BattlefieldActor::AdditionalOpponent(OpponentId(9))],
            10
        );
        assert_eq!(
            positions[&BattlefieldActor::AdditionalOpponent(OpponentId(2))],
            20
        );
        let saved = ron::ser::to_string(&combat).expect("multi-opponent combat should save");
        let restored: CombatState =
            ron::from_str(&saved).expect("multi-opponent combat should resume");
        assert_eq!(restored, combat);
        assert_eq!(restored.allies[0].hit_points, 4);
        assert_eq!(
            restored.battlefield.as_ref().unwrap().positions[&BattlefieldActor::Ally(ally.id)],
            10
        );

        let target = CombatTarget::AdditionalOpponent(OpponentId(2));
        let ruleset = RulesetCatalog::default();
        let mut state = GameState::new(ContentId::new("test.scene.duel").expect("valid scene"));
        state.combat = Some(restored);
        assert!(state.combatant_snapshots().iter().any(|snapshot| {
            snapshot.actor == BattlefieldActor::Ally(ally.id)
                && snapshot.hit_points == Some(4)
                && snapshot.position_feet == Some(10)
        }));
        assert_eq!(
            crate::engine::target_hit_points(&state, &ruleset, target),
            Ok((12, 12))
        );
        apply_events(
            &mut state,
            &[GameEvent::CombatDamageApplied {
                target,
                amount: 4,
                remaining_hp: 8,
                concentration_save: None,
                damage_adjustment: None,
            }],
        );
        let combat = state.combat.as_ref().expect("combat stays active");
        assert_eq!(
            crate::engine::target_hit_points(&state, &ruleset, target),
            Ok((8, 12))
        );
        assert_eq!(
            combat.life_state(target, 0),
            CombatLifeState::Conscious,
            "replayed damage updates the stable target without changing the primary opponent"
        );
        assert_eq!(combat.enemy_hp, 20);
        apply_events(
            &mut state,
            &[GameEvent::CombatDamageApplied {
                target,
                amount: 8,
                remaining_hp: 0,
                concentration_save: None,
                damage_adjustment: None,
            }],
        );
        let combat = state.combat.as_ref().expect("combat stays active");
        assert_eq!(
            crate::engine::target_hit_points(&state, &ruleset, target),
            Ok((0, 12))
        );
        assert_eq!(combat.life_state(target, 0), CombatLifeState::Downed);
    }

    fn additional_opponent(id: u16, position_feet: i32) -> DuelOpponentDefinition {
        let distance_feet = u16::try_from(position_feet.unsigned_abs()).unwrap();
        DuelOpponentDefinition {
            id: OpponentId(id),
            name: format!("Shade {id}"),
            hit_points: 12,
            armor_class: 13,
            attack: DuelOpponentAttack {
                attack_bonus: 3,
                damage: DiceRollRequest {
                    label: format!("shade {id} damage"),
                    dice: vec![crate::DiceGroup { count: 1, sides: 4 }],
                    modifier: 2,
                    mode: crate::RollMode::Normal,
                    drop_lowest: 0,
                    drop_highest: 0,
                    d20_floor: None,
                },
            },
            movement_speed_feet: 30,
            attack_range_feet: 5,
            position_feet,
            targeting: DuelOpponent {
                kind: DuelCreatureKind::Humanoid,
                distance_feet,
                visible: true,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size: Some(CreatureSize::Medium),
                on_ground: Some(true),
                wearing_shoes: None,
            },
            saving_throw_modifiers: BTreeMap::new(),
            identical_to: None,
        }
    }

    #[test]
    fn old_opponent_and_condition_payloads_default_new_spell_fields() {
        let hostile_action: DuelHostileSpellAction = ron::from_str(
            "(spell: \"test.spell.hostile\", cast_level: 0, save_dc: 14, directly_targeted: [Player])",
        )
        .expect("older hostile actions omit the caster level and area list");
        assert_eq!(hostile_action.caster_level, 1);
        assert_eq!(hostile_action.spell_attack_bonus, None);
        assert_eq!(hostile_action.spellcasting_ability_modifier, None);
        assert!(hostile_action.has_valid_setup());
        let mut invalid_modifier = hostile_action.clone();
        invalid_modifier.spellcasting_ability_modifier = Some(11);
        assert!(!invalid_modifier.has_valid_setup());
        invalid_modifier.spellcasting_ability_modifier = Some(-6);
        assert!(!invalid_modifier.has_valid_setup());
        assert!(hostile_action.area_targets.is_empty());

        let opponent: DuelOpponent =
            ron::from_str("(kind: Living, distance_feet: 30, visible: true)")
                .expect("older opponent records omit optional encounter facts");
        assert!(opponent.hostile);
        assert!(!opponent.attracted_to_character);
        assert!(!opponent.magical_resistance);
        assert_eq!(opponent.wearing_shoes, None);

        let condition: CombatCondition = ron::from_str(
            "(target: Enemy, condition: \"test.condition.blinded\", rounds_remaining: 10)",
        )
        .expect("older conditions omit their save-ending fields");
        assert_eq!(condition.ends_on_save, None);
        assert_eq!(condition.save_dc, None);
        assert_eq!(condition.pending_damage, None);
        assert_eq!(condition.source_spell, None);
        assert_eq!(condition.source_spell_level, None);
        assert_eq!(condition.save_timing, crate::ConditionSaveTiming::EndOfTurn);

        let effect: crate::SpellEffect =
            ron::from_str("ApplyCondition(condition: \"test.condition.wound\", rounds: 1)")
                .expect("older spell effects omit their delayed-damage field");
        assert!(matches!(
            effect,
            crate::SpellEffect::ApplyCondition {
                damage_at_target_turn_end: None,
                save_timing: crate::ConditionSaveTiming::EndOfTurn,
                ..
            }
        ));

        let save_event = crate::GameEvent::CombatConditionSaveResolved {
            target: CombatTarget::Enemy,
            condition: ContentId::new("test.condition.wound")
                .expect("condition ID should be valid"),
            roll: Box::new(crate::DiceRoll {
                request: crate::DiceRollRequest {
                    label: "condition save".to_owned(),
                    dice: vec![crate::DiceGroup {
                        count: 1,
                        sides: 20,
                    }],
                    modifier: 0,
                    mode: crate::RollMode::Normal,
                    drop_lowest: 0,
                    drop_highest: 0,
                    d20_floor: None,
                },
                dice: vec![crate::RolledDie {
                    sides: 20,
                    value: 12,
                    kept: true,
                }],
                total: 12,
            }),
            dc: 13,
            timing: crate::ConditionSaveTiming::StartOfTurn,
            penalty_condition: None,
            penalty_roll: None,
            success: false,
        };
        let serialized = ron::ser::to_string(&save_event).expect("save event should serialize");
        let (prefix, timing_and_rest) = serialized
            .split_once("timing:")
            .expect("current save events include their turn timing");
        let (_, rest) = timing_and_rest
            .split_once(',')
            .expect("save timing precedes the save outcome");
        let legacy = format!("{prefix}{rest}");
        let restored: crate::GameEvent =
            ron::from_str(&legacy).expect("old save events default their timing");
        assert!(matches!(
            restored,
            crate::GameEvent::CombatConditionSaveResolved {
                timing: crate::ConditionSaveTiming::EndOfTurn,
                ..
            }
        ));
    }
}
