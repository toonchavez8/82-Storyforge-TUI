use rand::RngCore;

use super::{
    ChaCha8Rng, CombatAction, CombatState, CombatTarget, GameEvent, GameState, RulesetCatalog,
    SpellEffect, duel_cover, hostile_spell_was_used_in_current_duel,
};
use crate::{
    AiAction, AiCandidate, AiObservedAction, AiProfile, AiView, CombatActor, Cover, SpellTargets,
    choose_ai_action_with_goals,
};

// The player is the opposing living character. Size, footwear, and grounding
// are unknown to this view, so spells requiring those facts are not candidates.
fn can_target_player(targets: SpellTargets, distance: u16, slot: u8) -> bool {
    match targets {
        SpellTargets::AnyActor => true,
        SpellTargets::VisibleLivingWithin { feet }
        | SpellTargets::VisibleBeingWithin { feet }
        | SpellTargets::VisibleCreatureWithin { feet }
        | SpellTargets::VisibleOpponentWithin { feet }
        | SpellTargets::CreatureWithin { feet }
        | SpellTargets::VisibleCreatureExceptUndeadWithin { feet }
        | SpellTargets::OpponentWithin { feet }
        | SpellTargets::BeingOrBeastWithin { feet, .. } => distance <= feet,
        SpellTargets::VisibleCreatureWithinRangeBySlot {
            base_feet,
            base_slot_level,
            feet_per_slot_above_base,
        } => {
            u32::from(distance)
                <= u32::from(base_feet)
                    + u32::from(feet_per_slot_above_base)
                        * u32::from(slot.saturating_sub(base_slot_level))
        }
        SpellTargets::PointWithin { .. }
        | SpellTargets::SelfOnly
        | SpellTargets::VisibleHumanoidWithin { .. }
        | SpellTargets::VisibleCreatureKindWithin { .. }
        | SpellTargets::VisibleCreatureWearingShoesWithin { .. }
        | SpellTargets::VisibleCreatureWithinSizeBySlot { .. }
        | SpellTargets::VisibleGroundedOpponentAtMostSizeWithin { .. } => false,
    }
}

fn observed_action(events: &[GameEvent], state: &GameState) -> AiObservedAction {
    for event in events.iter().rev().chain(state.event_log.iter().rev()) {
        match event {
            GameEvent::CombatStarted { .. } => break,
            GameEvent::TargetedSpellCast(_) => return AiObservedAction::Spell,
            GameEvent::CombatActionDeclared { action } => {
                return match action {
                    CombatAction::CastCantrip | CombatAction::CastLeveledSpell => {
                        AiObservedAction::Spell
                    }
                    CombatAction::MoveCloser
                    | CombatAction::MoveAway
                    | CombatAction::MoveThroughOpponent => AiObservedAction::Movement,
                    CombatAction::UnarmedStrike
                    | CombatAction::WeaponStrike
                    | CombatAction::WeaponStrikeRerollLowDamage
                    | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. }
                    | CombatAction::WeaponStrikeVersatileTwoHanded
                    | CombatAction::WeaponThrow => AiObservedAction::Attack,
                    _ => AiObservedAction::Other,
                };
            }
            _ => {}
        }
    }
    AiObservedAction::Other
}

fn view(events: &[GameEvent], state: &GameState, combat: &CombatState) -> AiView {
    AiView {
        own_hp: combat.enemy_hp,
        own_max_hp: combat.setup.enemy_hp,
        distance_feet: combat
            .setup
            .opponent
            .map_or(5, |opponent| opponent.distance_feet),
        cover: duel_cover(combat, CombatTarget::Enemy),
        objective_active: combat.next_threat_step().is_some(),
        observed: observed_action(events, state),
    }
}

pub(super) fn controls_zone_movement(
    events: &[GameEvent],
    state: &GameState,
    combat: &CombatState,
) -> bool {
    let Some(tactics) = combat
        .setup
        .battlefield
        .as_ref()
        .and_then(|field| field.tactics.as_ref())
    else {
        return false;
    };
    if tactics.ai.is_none() {
        return false;
    }
    let view = view(events, state, combat);
    tactics.ai_goals.iter().any(|goal| {
        matches!(
            goal.kind,
            crate::AiGoalKind::ReachZone
                | crate::AiGoalKind::ControlZone
                | crate::AiGoalKind::Escape
        ) && goal.is_active(view)
    })
}

fn surrender_demand_available(combat: &CombatState) -> bool {
    combat.surrender_demand_status().is_none()
        && combat.boss_allows(crate::BossAction::DemandSurrender)
        && combat.setup.opponent.is_some_and(|opponent| {
            opponent.visible && opponent.hostile && opponent.distance_feet <= 30
        })
        && duel_cover(combat, CombatTarget::Player) != Cover::Full
        && duel_cover(combat, CombatTarget::Enemy) != Cover::Full
        && !combat.area_blocks_sight_between(CombatTarget::Enemy, CombatTarget::Player)
}

pub(super) fn demand_is_legal(
    events: &[GameEvent],
    state: &GameState,
    combat: &CombatState,
) -> bool {
    let Some(tactics) = combat
        .setup
        .battlefield
        .as_ref()
        .and_then(|field| field.tactics.as_ref())
    else {
        return false;
    };
    let view = view(events, state, combat);
    tactics.ai.is_some()
        && surrender_demand_available(combat)
        && tactics
            .ai_goals
            .iter()
            .any(|goal| goal.kind == crate::AiGoalKind::ForceSurrender && goal.is_active(view))
}

pub(super) fn disable_is_legal(
    events: &[GameEvent],
    state: &GameState,
    combat: &CombatState,
    target: &crate::ContentId,
) -> bool {
    let Some(field) = combat.battlefield.as_ref() else {
        return false;
    };
    let Some(tactics) = combat
        .setup
        .battlefield
        .as_ref()
        .and_then(|f| f.tactics.as_ref())
    else {
        return false;
    };
    let Some(position) = field.positions.get(&crate::BattlefieldActor::Opponent) else {
        return false;
    };
    let view = view(events, state, combat);
    combat.boss_allows(crate::BossAction::DisableTarget)
        && !field.opponent_disabled_targets.contains(target)
        && tactics.ai.is_some()
        && tactics.ai_goals.iter().any(|goal| {
            goal.kind == crate::AiGoalKind::DisableTarget
                && goal.target.as_ref() == Some(target)
                && goal.is_active(view)
        })
        && tactics.objectives.iter().any(|objective| {
            matches!(&objective.kind, crate::CombatObjectiveKind::ProtectInteractable { interactable, .. }
                if interactable == target)
                && !field.completed_objectives.contains(&objective.id)
        })
        && tactics.interactables.iter().any(|item| {
            item.id == *target && position.abs_diff(item.position) <= u32::from(item.range_feet)
        })
}

pub(super) fn disable_target_required(combat: &CombatState, target: &crate::ContentId) -> bool {
    combat.setup.battlefield.as_ref()
        .and_then(|field| field.tactics.as_ref())
        .is_some_and(|tactics| tactics.objectives.iter().any(|objective| {
            objective.required && matches!(
                &objective.kind,
                crate::CombatObjectiveKind::ProtectInteractable { interactable, .. } if interactable == target
            )
        }))
}

fn disable_candidates(
    events: &[GameEvent],
    state: &GameState,
    combat: &CombatState,
    goals: &[crate::AiGoalDefinition],
) -> Vec<AiCandidate> {
    let mut targets = std::collections::BTreeSet::new();
    goals
        .iter()
        .filter_map(|goal| {
            let target = goal.target.as_ref()?;
            (goal.kind == crate::AiGoalKind::DisableTarget
                && targets.insert(target)
                && disable_is_legal(events, state, combat, target))
            .then(|| AiCandidate {
                action: AiAction::DisableTarget(target.clone()),
                objective: 10,
                zone_control: None,
                damage: 0,
                support: 0,
                resource_cost: 0,
            })
        })
        .collect()
}

// Estimate only the opponent's authored spell effects. Player resources and
// unobserved spells never enter the decision view.
fn spell_values(effects: &[SpellEffect]) -> (u8, u8) {
    let mut damage = 0_u8;
    let mut support = 0_u8;
    for effect in effects {
        let (d, s) = match effect {
            SpellEffect::Damage { .. } | SpellEffect::CastingAbilityDamage { .. } => (2, 0),
            SpellEffect::RangedSpellAttack { on_hit, .. } => spell_values(on_hit),
            SpellEffect::SavingThrow {
                on_success,
                on_failure,
                ..
            } => {
                let (a, b) = spell_values(on_success);
                let (c, d) = spell_values(on_failure);
                (a.max(c), b.max(d))
            }
            SpellEffect::Area { effects, .. } => spell_values(effects),
            SpellEffect::Healing { .. }
            | SpellEffect::CastingAbilityHealing { .. }
            | SpellEffect::ApplyCondition { .. }
            | SpellEffect::RemoveCondition { .. }
            | SpellEffect::RemoveOneCondition { .. } => (0, 2),
            _ => (0, 0),
        };
        damage = damage.saturating_add(d).min(10);
        support = support.saturating_add(s).min(10);
    }
    (damage, support)
}

fn zone_candidates(
    state: &GameState,
    combat: &CombatState,
    catalog: &RulesetCatalog,
    goals: &[crate::AiGoalDefinition],
    view: AiView,
) -> Vec<AiCandidate> {
    let mut zones = std::collections::BTreeSet::new();
    let mut exits = std::collections::BTreeSet::new();
    let player_zone = combat
        .zone_for(&crate::BattlefieldActor::Player)
        .map(|zone| &zone.id);
    let opponent_zone = combat
        .zone_for(&crate::BattlefieldActor::Opponent)
        .map(|zone| &zone.id);
    goals
        .iter()
        .filter(|goal| {
            matches!(
                goal.kind,
                crate::AiGoalKind::ReachZone
                    | crate::AiGoalKind::ControlZone
                    | crate::AiGoalKind::Escape
            ) && goal.is_active(view)
        })
        .filter_map(|goal| {
            let zone = goal.target.as_ref()?;
            if goal.kind == crate::AiGoalKind::ControlZone && player_zone == Some(zone) {
                return None;
            }
            if goal.kind == crate::AiGoalKind::Escape {
                if !combat.boss_allows(crate::BossAction::Escape) {
                    return None;
                }
                if opponent_zone == Some(zone) {
                    return exits.insert(zone).then(|| AiCandidate {
                        action: AiAction::Escape(zone.clone()),
                        objective: 10,
                        zone_control: None,
                        damage: 0,
                        support: 0,
                        resource_cost: 0,
                    });
                }
            }
            (zones.insert(zone) && super::enemy_zone_move(state, combat, catalog, zone).is_some())
                .then(|| AiCandidate {
                    action: AiAction::MoveToZone(zone.clone()),
                    objective: 10,
                    zone_control: (player_zone != Some(zone)).then(|| zone.clone()),
                    damage: 0,
                    support: 0,
                    resource_cost: 0,
                })
        })
        .collect()
}

fn assign_zone_control(combat: &CombatState, candidates: &mut [AiCandidate]) {
    let player_zone = combat
        .zone_for(&crate::BattlefieldActor::Player)
        .map(|zone| &zone.id);
    let controlled = combat
        .zone_for(&crate::BattlefieldActor::Opponent)
        .filter(|zone| Some(&zone.id) != player_zone)
        .map(|zone| zone.id.clone());
    for candidate in candidates {
        if !matches!(candidate.action, AiAction::MoveToZone(_)) {
            candidate.zone_control.clone_from(&controlled);
        }
    }
}

/// Selects only actions the duel resolver can currently attempt.
pub(super) fn select(
    profile: AiProfile,
    events: &mut Vec<GameEvent>,
    state: &GameState,
    combat: &CombatState,
    catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<AiAction, String> {
    let player_cover = duel_cover(combat, CombatTarget::Player);
    let view = view(events, state, combat);
    let distance = view.distance_feet;
    let goals = combat
        .setup
        .battlefield
        .as_ref()
        .and_then(|field| field.tactics.as_ref())
        .map_or(&[][..], |tactics| tactics.ai_goals.as_slice());
    let mut candidates = Vec::new();
    if demand_is_legal(events, state, combat) {
        candidates.push(AiCandidate {
            action: AiAction::DemandSurrender,
            objective: 10,
            zone_control: None,
            damage: 0,
            support: 0,
            resource_cost: 0,
        });
    }
    candidates.extend(disable_candidates(events, state, combat, goals));
    if combat.next_threat_step().is_some()
        && combat.boss_allows(crate::BossAction::AdvanceObjective)
    {
        candidates.push(AiCandidate {
            action: AiAction::AdvanceObjective,
            objective: 10,
            zone_control: None,
            damage: 0,
            support: 0,
            resource_cost: 0,
        });
    }
    candidates.extend(zone_candidates(state, combat, catalog, goals, view));
    if combat.boss_allows(crate::BossAction::BasicAttack)
        && player_cover != Cover::Full
        && super::within_basic_duel_range(combat, CombatActor::Enemy)
        && !combat.area_blocks_sight_between(CombatTarget::Enemy, CombatTarget::Player)
    {
        candidates.push(AiCandidate {
            action: AiAction::BasicAttack,
            objective: 0,
            zone_control: None,
            damage: 2,
            support: 0,
            resource_cost: 0,
        });
    }
    if combat.boss_allows(crate::BossAction::CastSpell)
        && let Some(action) = combat.setup.enemy_spell_action.as_deref()
        && !hostile_spell_was_used_in_current_duel(state)
        && (player_cover != Cover::Full || action.area_targets.contains(&CombatTarget::Player))
        && (!combat.area_blocks_sight_between(CombatTarget::Enemy, CombatTarget::Player)
            || action.area_targets.contains(&CombatTarget::Player))
        && let Some(spell) = catalog.spells.iter().find(|spell| spell.id == action.spell)
        && can_target_player(spell.casting.targets, distance, action.cast_level)
    {
        let (damage, support) = spell_values(&spell.effects);
        candidates.push(AiCandidate {
            action: AiAction::CastSpell,
            objective: 0,
            zone_control: None,
            damage,
            support,
            resource_cost: u8::from(spell.level > 0),
        });
    }
    if candidates.is_empty() {
        candidates.push(AiCandidate {
            action: AiAction::Wait,
            objective: 0,
            zone_control: None,
            damage: 0,
            support: 0,
            resource_cost: 0,
        });
    }
    assign_zone_control(combat, &mut candidates);
    let decision =
        choose_ai_action_with_goals(profile, view, &candidates, goals, || rng.next_u32())
            .ok_or_else(|| "the opponent's AI profile is invalid".to_owned())?;
    let action = decision.scores[decision.winning_index].action.clone();
    log::debug!(
        "combat AI: {:?}, scores {:?}, totals {:?}, selected {:?}",
        profile.personality,
        decision.scores,
        decision
            .scores
            .iter()
            .map(crate::AiActionScore::total)
            .collect::<Vec<_>>(),
        action
    );
    if decision.tie_break.is_some() {
        events.push(GameEvent::RandomValuesConsumed { count: 1 });
    }
    events.push(GameEvent::CombatAiDecision { decision });
    Ok(action)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targeting_respects_range_and_omits_unknown_private_facts() {
        assert!(can_target_player(
            SpellTargets::VisibleCreatureWithin { feet: 30 },
            30,
            0
        ));
        assert!(!can_target_player(
            SpellTargets::VisibleCreatureWithin { feet: 30 },
            31,
            0
        ));
        assert!(can_target_player(
            SpellTargets::VisibleCreatureWithinRangeBySlot {
                base_feet: 30,
                base_slot_level: 1,
                feet_per_slot_above_base: 10,
            },
            50,
            3
        ));
        assert!(!can_target_player(
            SpellTargets::VisibleCreatureWearingShoesWithin { feet: 60 },
            5,
            1
        ));
        assert!(!can_target_player(SpellTargets::SelfOnly, 5, 1));
    }
}
