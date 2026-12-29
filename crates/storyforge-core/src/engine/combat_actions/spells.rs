//! Resolve basic duel spell attacks.

use super::{
    AttackContext, CombatAction, CombatActor, CombatTarget, DiceGroup, DiceRollRequest, GameEvent,
    append_enemy_turn, attack_hits, combat_attack_roll_mode, duel_armor_class, foresight_combat,
    rejected_command, roll_dice,
};

#[expect(
    clippy::too_many_lines,
    reason = "the action and its event order are reviewed together"
)]
pub(super) fn resolve(context: AttackContext<'_>) -> Vec<crate::GameEvent> {
    let AttackContext {
        state,
        combat,
        action,
        ruleset_catalog,
        rng,
        mut foresight,
        character,
        mut events,
        casting_modifier,
        attack_modifier,
        player_hp,
        player_ac,
        ..
    } = context;
    match action {
        CombatAction::CastCantrip | CombatAction::CastLeveledSpell => {
            let (damage_dice, slot_level) = match action {
                CombatAction::CastCantrip => (
                    DiceRollRequest {
                        label: "Cantrip damage".to_owned(),
                        dice: vec![DiceGroup { count: 1, sides: 8 }],
                        modifier: casting_modifier,
                        mode: crate::RollMode::Normal,
                        drop_lowest: 0,
                        drop_highest: 0,
                        d20_floor: None,
                    },
                    None,
                ),
                CombatAction::CastLeveledSpell => {
                    if character
                        .spellcasting
                        .slots
                        .first()
                        .is_none_or(|slot| slot.remaining == 0)
                    {
                        return vec![GameEvent::CommandRejected {
                            reason: "no first-level spell slot remains".to_owned(),
                        }];
                    }
                    (
                        DiceRollRequest {
                            label: "Leveled spell damage".to_owned(),
                            dice: vec![DiceGroup {
                                count: 2,
                                sides: 10,
                            }],
                            modifier: casting_modifier,
                            mode: crate::RollMode::Normal,
                            drop_lowest: 0,
                            drop_highest: 0,
                            d20_floor: None,
                        },
                        Some(1),
                    )
                }
                CombatAction::EndTurn
                | CombatAction::CompleteDelayedSpell
                | CombatAction::UseItem
                | CombatAction::RespondToSurrender { .. }
                | CombatAction::PrepareCounter { .. }
                | CombatAction::UseInteractable { .. }
                | CombatAction::CallSummon { .. }
                | CombatAction::DismissSummon { .. }
                | CombatAction::Intimidate
                | CombatAction::SenseHitPoints
                | CombatAction::RespondToSurrenderDemand { .. }
                | CombatAction::UseSummon { .. }
                | CombatAction::AttemptEscape
                | CombatAction::AttemptStabilization
                | CombatAction::MaintainDedication
                | CombatAction::UseSustainedSpell
                | CombatAction::ReleaseConcentration
                | CombatAction::MoveCloser
                | CombatAction::MoveAway
                | CombatAction::MoveThroughOpponent
                | CombatAction::UnarmedStrike
                | CombatAction::WeaponStrike
                | CombatAction::WeaponStrikeRerollLowDamage
                | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. }
                | CombatAction::WeaponStrikeVersatileTwoHanded
                | CombatAction::WeaponStrikeWithOffhand
                | CombatAction::CleaveExtraAttack
                | CombatAction::WeaponThrow
                | CombatAction::RecoverThrownWeapon { .. }
                | CombatAction::Grapple
                | CombatAction::MartialGrapple
                | CombatAction::MartialPin
                | CombatAction::MartialTakedown
                | CombatAction::ReleaseGrapple
                | CombatAction::Disarm { .. }
                | CombatAction::MartialDisarm { .. }
                | CombatAction::UseCharmAction
                | CombatAction::CalmBeast
                | CombatAction::UseMetamorphMagic
                | CombatAction::UseClassHealing { .. }
                | CombatAction::StandUp
                | CombatAction::DismissBonusCondition { .. }
                | CombatAction::RemoveActionRemovableCondition { .. } => unreachable!(),
            };
            if let Some(level) = slot_level {
                events.push(GameEvent::CombatSpellSlotSpent { level });
            }
            let attack_mode = combat_attack_roll_mode(
                state,
                Some(combat),
                CombatTarget::Player,
                CombatTarget::Enemy,
                ruleset_catalog,
            );
            let attack = foresight_combat::roll(
                rng,
                &format!("{} attack", combat.setup.enemy_name),
                attack_modifier,
                attack_mode,
                foresight.take(),
            );
            let Some((attack, attack_event)) = attack else {
                return vec![GameEvent::CommandRejected {
                    reason: "the attack dice could not be rolled".to_owned(),
                }];
            };
            let enemy_ac = match duel_armor_class(
                combat.setup.enemy_ac,
                combat,
                ruleset_catalog,
                CombatTarget::Enemy,
            ) {
                Ok(armor_class) => armor_class,
                Err(reason) => return rejected_command(reason),
            };
            let hit = attack_hits(&attack, enemy_ac);
            events.push(attack_event);
            events.push(GameEvent::CombatAttackResolved {
                attacker: CombatActor::Player,
                target: Some(CombatTarget::Enemy),
                total: attack.total,
                target_ac: enemy_ac,
                hit,
            });
            if hit {
                let Some(damage) = roll_dice(rng, &damage_dice) else {
                    return vec![GameEvent::CommandRejected {
                        reason: "the damage dice could not be rolled".to_owned(),
                    }];
                };
                let amount = i32::from(damage.total.max(0)).min(combat.enemy_hp);
                let remaining_hp = combat.enemy_hp - amount;
                events.push(GameEvent::DiceRolled {
                    roll: Box::new(damage),
                });
                events.push(GameEvent::CombatDamageApplied {
                    target: CombatTarget::Enemy,
                    amount,
                    remaining_hp,
                    concentration_save: None,
                    damage_adjustment: None,
                });
                if remaining_hp <= 0 {
                    return events;
                }
            }
        }
        _ => unreachable!("action dispatched to the wrong resolver"),
    }

    append_enemy_turn(
        events,
        state,
        combat,
        player_hp,
        i16::from(player_ac),
        ruleset_catalog,
        rng,
    )
}
