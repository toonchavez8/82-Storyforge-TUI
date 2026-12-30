use super::{
    ChaCha8Rng, GameEvent, GameState, RulesetCatalog, append_combat_end,
    armor_class_with_conditions, attack_hits, cover_bonus, target_hit_points,
};
use crate::{
    BattlefieldActor, CombatAreaKind, CombatOutcome, CombatState, CombatTarget, CompanionAction,
    CompanionCommand, CompanionControl, CompanionEvent, CompanionProposal, CompanionRules,
    CompanionStatus, CompanionTactic, CompanionTurn, ContentId, RollMode, roll_dice,
};

pub(super) fn can_use_foresight(
    state: &GameState,
    catalog: &RulesetCatalog,
    actor: &ContentId,
) -> bool {
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    super::foresight_pool_size(state, catalog).is_some()
        && !state.foresight_rolls.is_empty()
        && combat.outcome.is_none()
        && combat.foresight_used_round != Some(combat.round)
        && combat.pending_enemy_attack.is_none()
        && combat.pending_enemy_spell.is_none()
        && combat.pending_condition_resistance.is_none()
        && state
            .player_character
            .as_ref()
            .is_some_and(|player| player.hp > 0)
        && state
            .companions
            .records
            .get(actor)
            .is_some_and(|record| record.status == CompanionStatus::Active)
        && !super::player_has_condition_tag(combat, catalog, crate::ConditionTag::Blinded)
        && !combat.actor_sight_blocked(
            &BattlefieldActor::Player,
            &BattlefieldActor::Companion(actor.clone()),
        )
}

fn positions(combat: &CombatState, actor: &ContentId) -> Option<(i32, i32)> {
    let field = combat.battlefield.as_ref()?;
    Some((
        *field
            .positions
            .get(&BattlefieldActor::Companion(actor.clone()))?,
        *field.positions.get(&BattlefieldActor::Opponent)?,
    ))
}

fn cover(combat: &CombatState, actor: &ContentId) -> crate::Cover {
    if positions(combat, actor).is_some() {
        combat.cover_between_actors(
            &BattlefieldActor::Companion(actor.clone()),
            &BattlefieldActor::Opponent,
        )
    } else {
        combat.cover_against(CombatTarget::Enemy)
    }
}

fn sight_blocked(combat: &CombatState, actor: &ContentId) -> bool {
    if let Some((from, to)) = positions(combat, actor)
        && let Some(player) = combat
            .battlefield
            .as_ref()
            .and_then(|field| field.positions.get(&BattlefieldActor::Player))
    {
        combat.areas.iter().any(|area| {
            area.kind == CombatAreaKind::HeavyObscurement
                && area.intersects_sight_segment(
                    from.saturating_sub(*player),
                    to.saturating_sub(*player),
                )
        })
    } else {
        combat.area_blocks_sight_between(CombatTarget::Player, CombatTarget::Enemy)
    }
}

fn movement(combat: &CombatState, actor: &ContentId, speed: u16) -> Option<(i32, i32)> {
    let (_, to) = positions(combat, actor)?;
    if combat
        .active_boss_phase()
        .is_some_and(|phase| phase.cover == Some(crate::Cover::Full))
    {
        return None;
    }
    movement_to(combat, actor, speed, to, 5)
}

fn movement_to(
    combat: &CombatState,
    actor: &ContentId,
    speed: u16,
    to: i32,
    reach: u16,
) -> Option<(i32, i32)> {
    let (from, _) = positions(combat, actor)?;
    if speed == 0 || from.abs_diff(to) <= u32::from(reach) {
        return None;
    }
    let field = combat.battlefield.as_ref()?;
    let player = *field.positions.get(&BattlefieldActor::Player)?;
    let opponent = *field.positions.get(&BattlefieldActor::Opponent)?;
    let axis = if player > opponent { -1 } else { 1 };
    let direction = if from < to { 1 } else { -1 };
    let maximum =
        u16::try_from(from.abs_diff(to).saturating_sub(u32::from(reach))).unwrap_or(u16::MAX);
    let destination = from.saturating_add(i32::from(maximum.min(speed)) * direction);
    // Areas use the player-relative axis, which reverses after crossing.
    let relative = |position: i32| position.saturating_sub(player).saturating_mul(axis);
    let step = super::duel_distance_with_budget(
        combat,
        relative(from),
        relative(destination),
        speed,
        1,
        true,
    );
    (step > 0).then(|| (from, from.saturating_add(i32::from(step) * direction)))
}

fn can_retrieve(
    combat: &CombatState,
    interaction: &ContentId,
    record: &crate::CompanionRecord,
    inventory: &crate::InventoryRules,
) -> bool {
    let Some(item) = combat.retrieval_item(interaction) else {
        return true;
    };
    let mut carried = record.inventory.clone();
    carried
        .add_stack(item.clone(), 1, &inventory.for_companion())
        .is_ok()
}

fn companion_interactions(
    combat: &CombatState,
    actor: &ContentId,
    record: &crate::CompanionRecord,
    inventory: &crate::InventoryRules,
) -> Vec<u16> {
    let Some((position, _)) = positions(combat, actor) else {
        return Vec::new();
    };
    combat
        .interactables_at(position)
        .into_iter()
        .filter(|(_, item)| can_retrieve(combat, &item.id, record, inventory))
        .map(|(index, _)| index)
        .collect()
}

fn required_interactions<'a>(
    combat: &'a CombatState,
    record: &crate::CompanionRecord,
    inventory: &crate::InventoryRules,
) -> Vec<&'a crate::InteractableDefinition> {
    let Some(field) = combat.battlefield.as_ref() else {
        return Vec::new();
    };
    let Some(tactics) = combat
        .setup
        .battlefield
        .as_ref()
        .and_then(|map| map.tactics.as_ref())
    else {
        return Vec::new();
    };
    tactics
        .objectives
        .iter()
        .filter(|objective| {
            objective.required && !field.completed_objectives.contains(&objective.id)
        })
        .filter_map(|objective| match &objective.kind {
            crate::CombatObjectiveKind::DisableInteractable(id)
            | crate::CombatObjectiveKind::RetrieveItem {
                interactable: id, ..
            } => Some(id),
            crate::CombatObjectiveKind::CompleteRitual { steps } => steps
                .iter()
                .find(|step| !field.disabled_interactables.contains(*step)),
            _ => None,
        })
        .filter(|id| {
            !field.disabled_interactables.contains(*id)
                && combat.ritual_step_ready(id)
                && can_retrieve(combat, id, record, inventory)
                && !tactics.objectives.iter().any(|objective| {
                    matches!(
                        &objective.kind,
                        crate::CombatObjectiveKind::ProtectInteractable { interactable, .. }
                            if interactable == *id
                    )
                })
        })
        .filter_map(|id| tactics.interactables.iter().find(|item| item.id == *id))
        .collect()
}

fn objective_movement(
    combat: &CombatState,
    actor: &ContentId,
    speed: u16,
    record: &crate::CompanionRecord,
    inventory: &crate::InventoryRules,
) -> Option<(i32, i32)> {
    let (position, _) = positions(combat, actor)?;
    let next = required_interactions(combat, record, inventory)
        .into_iter()
        .min_by_key(|item| (position.abs_diff(item.position), &item.id))?;
    movement_to(combat, actor, speed, next.position, next.range_feet)
}

pub(super) fn available(
    state: &GameState,
    rules: &CompanionRules,
    catalog: &RulesetCatalog,
    inventory: &crate::InventoryRules,
    actor: &ContentId,
) -> Result<Vec<CompanionAction>, String> {
    let combat = state
        .combat
        .as_ref()
        .filter(|combat| combat.outcome.is_none())
        .ok_or("there is no active duel")?;
    if combat.pending_enemy_attack.is_some()
        || combat.pending_enemy_spell.is_some()
        || combat.pending_condition_resistance.is_some()
    {
        return Err("resolve the pending reaction first".into());
    }
    let record = state
        .companions
        .records
        .get(actor)
        .filter(|record| record.status == CompanionStatus::Active)
        .ok_or("the companion is not active")?;
    if state.companions.acted.contains(actor) {
        return Err("the companion has already acted this round".into());
    }
    let definition = rules.definition(actor).ok_or("unknown companion")?;
    let (hp, maximum) = target_hit_points(state, catalog, CombatTarget::Player)?;
    if hp <= 0 || combat.enemy_hp <= 0 {
        return Err("a conscious player and opponent are required".into());
    }
    let mut actions = Vec::new();
    if definition.strike.as_ref().is_some_and(|strike| {
        combat.setup.opponent.is_some_and(|opponent| {
            let distance = positions(combat, actor)
                .map_or(u32::from(opponent.distance_feet), |(from, to)| {
                    from.abs_diff(to)
                });
            opponent.visible && distance <= u32::from(strike.range_feet)
        })
    }) && cover(combat, actor) != crate::Cover::Full
        && !sight_blocked(combat, actor)
        && !(record.tactic == CompanionTactic::AvoidLethalForce && combat.enemy_hp <= 1)
    {
        actions.push(CompanionAction::Strike);
    }
    if definition.strike.is_some() && movement(combat, actor, definition.movement_feet).is_some() {
        actions.push(CompanionAction::MoveToward);
    }
    if objective_movement(combat, actor, definition.movement_feet, record, inventory).is_some() {
        actions.push(CompanionAction::MoveToObjective);
    }
    actions.extend(
        companion_interactions(combat, actor, record, inventory)
            .into_iter()
            .map(CompanionAction::Interact),
    );
    if definition.aid.as_ref().is_some_and(|aid| {
        aid.slot_level.is_none_or(|level| {
            record
                .spellcasting
                .slots
                .get(&level)
                .is_some_and(|slot| slot.current > 0)
        })
    }) && hp < maximum
    {
        actions.push(CompanionAction::Aid);
    }
    if actions.is_empty() {
        return Err("the companion has no legal action".into());
    }
    Ok(actions)
}

pub(super) fn proposal(
    state: &GameState,
    rules: &CompanionRules,
    catalog: &RulesetCatalog,
    inventory: &crate::InventoryRules,
    actor: &ContentId,
) -> Result<CompanionProposal, String> {
    let actions = available(state, rules, catalog, inventory, actor)?;
    let record = &state.companions.records[actor];
    let (hp, maximum) = target_hit_points(state, catalog, CombatTarget::Player)?;
    let conserve_last_slot = record.tactic == CompanionTactic::ProtectPlayer
        && rules
            .definition(actor)
            .and_then(|definition| definition.aid.as_ref())
            .and_then(|aid| aid.slot_level)
            .and_then(|level| record.spellcasting.slots.get(&level))
            .is_some_and(|slot| slot.current == 1)
        && i64::from(hp) * 2 > i64::from(maximum);
    let combat = state.combat.as_ref().ok_or("there is no active duel")?;
    let required = required_interactions(combat, record, inventory);
    let interactions = combat
        .setup
        .battlefield
        .as_ref()
        .and_then(|map| map.tactics.as_ref());
    let score = |action: CompanionAction| match (record.tactic, action) {
        (CompanionTactic::ConserveSpellSlots, CompanionAction::Aid)
            if i64::from(hp) * 2 <= i64::from(maximum) =>
        {
            4
        }
        (CompanionTactic::PursueObjective, CompanionAction::Interact(index))
            if interactions
                .and_then(|tactics| tactics.interactables.get(usize::from(index)))
                .is_some_and(|item| required.iter().any(|next| next.id == item.id)) =>
        {
            5
        }
        (CompanionTactic::ConserveSpellSlots, CompanionAction::Strike)
        | (CompanionTactic::PursueObjective, CompanionAction::MoveToObjective) => 3,
        (CompanionTactic::ProtectPlayer, CompanionAction::Strike) if conserve_last_slot => 3,
        (CompanionTactic::ConserveSpellSlots, CompanionAction::MoveToward)
        | (CompanionTactic::ProtectPlayer | CompanionTactic::Support, CompanionAction::Aid)
        | (
            CompanionTactic::FocusTarget
            | CompanionTactic::AvoidLethalForce
            | CompanionTactic::PursueObjective,
            CompanionAction::Strike,
        ) => 2,
        (_, CompanionAction::MoveToward | CompanionAction::MoveToObjective) => 0,
        _ => 1,
    };
    let action = actions
        .into_iter()
        .max_by_key(|action| (score(*action), std::cmp::Reverse(*action)))
        .ok_or("the companion has no legal action")?;
    let reason = match action {
        CompanionAction::MoveToward if record.tactic == CompanionTactic::ConserveSpellSlots => {
            "Move toward the opponent while saving the healing slot."
        }
        CompanionAction::MoveToward => "Move within range of the opponent.",
        CompanionAction::MoveToObjective => "Move toward the next required interaction.",
        CompanionAction::Interact(_) => "Use a reachable battlefield interaction.",
        CompanionAction::Aid if record.tactic == CompanionTactic::ConserveSpellSlots => {
            "Spend a slot when healing is urgent or no strike or approach is available."
        }
        CompanionAction::Aid => "Restore the injured player.",
        CompanionAction::Strike if record.tactic == CompanionTactic::AvoidLethalForce => {
            "Keep the opponent conscious while applying pressure."
        }
        CompanionAction::Strike if record.tactic == CompanionTactic::ConserveSpellSlots => {
            "Press the opponent while saving the healing slot."
        }
        CompanionAction::Strike => "Press the duel opponent.",
    };
    Ok(CompanionProposal {
        actor: actor.clone(),
        encounter: combat.setup.encounter_id.clone(),
        round: combat.round,
        action,
        reason: reason.into(),
    })
}

#[expect(
    clippy::too_many_lines,
    reason = "duel actions validate intent and resolve their effects together"
)]
pub(super) fn handle(
    state: &GameState,
    rules: &CompanionRules,
    catalog: &RulesetCatalog,
    inventory: &crate::InventoryRules,
    command: &CompanionCommand,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let (action_command, foresight_index) = match command {
        CompanionCommand::WithForesight {
            command,
            roll_index,
        } => (command.as_ref(), Some(*roll_index)),
        _ => (command, None),
    };
    let resolve = || -> Result<(ContentId, CompanionAction), String> {
        match action_command {
            CompanionCommand::ActDirect { actor, action } => {
                let record = state
                    .companions
                    .records
                    .get(actor)
                    .ok_or("unknown companion")?;
                if record.control != CompanionControl::Direct
                    || !available(state, rules, catalog, inventory, actor)?.contains(action)
                {
                    return Err("the direct action is unavailable".into());
                }
                Ok((actor.clone(), *action))
            }
            CompanionCommand::ConfirmSuggested { proposal: offered } => {
                let current = proposal(state, rules, catalog, inventory, &offered.actor)?;
                if state.companions.records[&offered.actor].control != CompanionControl::Suggested
                    || current != *offered
                {
                    return Err("the suggested action has changed or is unavailable".into());
                }
                Ok((current.actor, current.action))
            }
            CompanionCommand::ActAutonomous { actor } => {
                let current = proposal(state, rules, catalog, inventory, actor)?;
                if state.companions.records[actor].control != CompanionControl::Autonomous {
                    return Err("the companion is not in autonomous mode".into());
                }
                Ok((actor.clone(), current.action))
            }
            _ => Err("a duel action is required".into()),
        }
    };
    let (actor, action) = match resolve() {
        Ok(result) => result,
        Err(reason) => return super::rejected_command(reason),
    };
    let foresight = if let Some(index) = foresight_index {
        if action != CompanionAction::Strike || !can_use_foresight(state, catalog, &actor) {
            return super::rejected_command(
                "Foresight is unavailable for this companion action".into(),
            );
        }
        let Some(value) = state
            .foresight_rolls
            .get(index)
            .copied()
            .filter(|value| (1..=20).contains(value))
        else {
            return super::rejected_command("that Foresight roll is unavailable".into());
        };
        Some((index, value))
    } else {
        None
    };
    let Some(combat) = state.combat.as_ref() else {
        return super::rejected_command("there is no active duel".into());
    };
    let Some(definition) = rules.definition(&actor) else {
        return super::rejected_command("unknown companion".into());
    };
    let mut candidate = rng.clone();
    let (attack, target_ac, effect, previous_hp, current_hp) = match action {
        CompanionAction::Strike => {
            let Some(strike) = definition.strike.as_ref() else {
                return super::rejected_command("no strike available".into());
            };
            let ac = match armor_class_with_conditions(
                combat.setup.enemy_ac,
                &combat.conditions,
                catalog,
                CombatTarget::Enemy,
            ) {
                Ok(ac) => ac,
                Err(reason) => return super::rejected_command(reason),
            };
            let ac = {
                let bonus = match cover_bonus(cover(combat, &actor), catalog) {
                    Ok(bonus) => bonus,
                    Err(reason) => return super::rejected_command(reason),
                };
                let Some(ac) = ac.checked_add(bonus) else {
                    return super::rejected_command("cover exceeds armor class range".into());
                };
                ac
            };
            let Some((attack, _)) = super::foresight_combat::roll(
                &mut candidate,
                "Companion attack",
                strike.attack_bonus,
                RollMode::Normal,
                foresight,
            ) else {
                return super::rejected_command("invalid attack roll".into());
            };
            let mut effect = None;
            if attack_hits(&attack, ac) {
                let mut damage = strike.damage.clone();
                if attack.dice.iter().any(|die| die.kept && die.value == 20) {
                    damage.dice.extend_from_within(..);
                }
                effect = roll_dice(&mut candidate, &damage);
                if effect.is_none() {
                    return super::rejected_command("invalid damage roll".into());
                }
            }
            let damage = effect
                .as_ref()
                .map_or(0, |roll| i32::from(roll.total.max(0)));
            let minimum = i32::from(
                state.companions.records[&actor].tactic == CompanionTactic::AvoidLethalForce,
            );
            (
                Some(attack),
                Some(ac),
                effect,
                combat.enemy_hp,
                combat.enemy_hp.saturating_sub(damage).max(minimum),
            )
        }
        CompanionAction::Aid => {
            let Some(aid) = definition.aid.as_ref() else {
                return super::rejected_command("no aid available".into());
            };
            let (hp, maximum) = match target_hit_points(state, catalog, CombatTarget::Player) {
                Ok(values) => values,
                Err(reason) => return super::rejected_command(reason),
            };
            let Some(healing) = roll_dice(&mut candidate, &aid.healing) else {
                return super::rejected_command("invalid healing roll".into());
            };
            let current = hp
                .saturating_add(i32::from(healing.total.max(0)))
                .min(maximum);
            (None, None, Some(healing), hp, current)
        }
        CompanionAction::MoveToward
        | CompanionAction::MoveToObjective
        | CompanionAction::Interact(_) => (None, None, None, 0, 0),
    };
    let movement = match action {
        CompanionAction::MoveToward => movement(combat, &actor, definition.movement_feet),
        CompanionAction::MoveToObjective => objective_movement(
            combat,
            &actor,
            definition.movement_feet,
            &state.companions.records[&actor],
            inventory,
        ),
        _ => None,
    };
    let turn = CompanionTurn {
        command: Box::new(command.clone()),
        actor,
        action,
        attack,
        target_ac,
        effect,
        previous_hp,
        current_hp,
        spent_slot: if action == CompanionAction::Aid {
            definition.aid.as_ref().and_then(|aid| aid.slot_level)
        } else {
            None
        },
        movement,
    };
    *rng = candidate;
    let mut events = vec![GameEvent::Companion(Box::new(
        CompanionEvent::TurnResolved(Box::new(turn)),
    ))];
    if let CompanionAction::Interact(index) = action {
        let mut projected = combat.clone();
        if let Some(item) = projected
            .setup
            .battlefield
            .as_ref()
            .and_then(|map| map.tactics.as_ref())
            .and_then(|tactics| tactics.interactables.get(usize::from(index)))
            .map(|item| item.id.clone())
            && let Some(field) = projected.battlefield.as_mut()
        {
            field.disabled_interactables.insert(item);
        }
        if let Some(outcome) = super::append_tactical_objectives(&mut events, &mut projected) {
            return super::append_combat_end(events, &projected, outcome, state);
        }
    }
    if action == CompanionAction::Strike && current_hp == 0 {
        return append_combat_end(events, combat, CombatOutcome::Victory, state);
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ActorDefinition, AttitudeBand, AttitudeProfile, AttitudeThreshold, AttitudeWeight,
        CompanionAid, CompanionApproval, CompanionDefinition, DeparturePolicy, DiceGroup,
        DiceRollRequest, DuelCreatureKind, DuelOpponent, Equipment, GameCommand, GameEngine,
        GameEvent, GameState, Inventory, MemoryDefinition, MemoryEmotion, MemoryRepeat,
        RelationshipAction, RelationshipAxis, RelationshipRules, RulesetCatalog, SocialRules,
        apply_events_with_social_rules,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the fixture defines the complete social catalog"
    )]
    fn social() -> SocialRules {
        let actors =
            ["test.actor.one", "test.actor.two", "test.actor.three"].map(|name| ActorDefinition {
                id: id(name),
                name: name.into(),
                pronouns: "they/them".into(),
                relationship: std::collections::BTreeMap::default(),
                attitude: AttitudeProfile {
                    weights: vec![AttitudeWeight {
                        axis: RelationshipAxis::Trust,
                        weight: 1,
                    }],
                    thresholds: vec![AttitudeThreshold {
                        minimum: -5,
                        band: AttitudeBand::Cold,
                    }],
                },
            });
        let memories = [
            "test.memory.kept",
            "test.memory.broken",
            "test.memory.neglected",
        ]
        .map(|name| MemoryDefinition {
            id: id(name),
            summary: name.into(),
            emotion: MemoryEmotion::Concern,
            arc: id("test.arc"),
            repeat: MemoryRepeat::Once,
            expires_after_minutes: None,
        });
        let actions = ["kept", "broken", "neglected"].map(|name| RelationshipAction {
            id: id(&format!("test.action.{name}")),
            actor: id("test.actor.one"),
            scene: id("test.scene"),
            label: name.into(),
            axis: RelationshipAxis::Trust,
            amount: if name == "kept" { 2 } else { -2 },
            memory: id(&format!("test.memory.{name}")),
        });
        let relationships =
            RelationshipRules::new(actors.to_vec(), memories.to_vec(), actions.to_vec()).unwrap();
        let dice = DiceRollRequest {
            label: "effect".into(),
            dice: vec![DiceGroup { count: 1, sides: 4 }],
            modifier: 0,
            mode: RollMode::Normal,
            drop_lowest: 0,
            drop_highest: 0,
            d20_floor: None,
        };
        let definitions = ["test.actor.one", "test.actor.two", "test.actor.three"].map(|actor| {
            CompanionDefinition {
                actor: id(actor),
                recruit_scene: id("test.scene"),
                recruit_when: vec![],
                personal_quest: None,
                departure: Some(DeparturePolicy {
                    loyalty_at_most: -2,
                    stress_at_least: Some(50),
                    required_memory: Some(id("test.memory.broken")),
                    required_quest: None,
                    when: vec![],
                    scene: id("test.farewell"),
                }),
                loyalty: 1,
                stress: 0,
                control: CompanionControl::Suggested,
                tactic: CompanionTactic::ProtectPlayer,
                movement_feet: 0,
                tactics: [
                    CompanionTactic::ProtectPlayer,
                    CompanionTactic::FocusTarget,
                    CompanionTactic::AvoidLethalForce,
                ]
                .into_iter()
                .collect(),
                strike: Some(crate::CompanionStrike {
                    attack_bonus: 100,
                    range_feet: 60,
                    damage: dice.clone(),
                }),
                aid: Some(CompanionAid {
                    healing: dice.clone(),
                    slot_level: None,
                }),
                inventory: Inventory::new(10),
                equipment: Equipment::default(),
                spellcasting: crate::CharacterSpellcasting::default(),
            }
        });
        let approvals = [("kept", 1, -10), ("broken", -4, 70), ("neglected", -3, 15)].map(
            |(name, loyalty, stress)| CompanionApproval {
                action: id(&format!("test.action.{name}")),
                loyalty,
                stress,
            },
        );
        let companions =
            CompanionRules::new(definitions.to_vec(), approvals.to_vec(), &relationships).unwrap();
        SocialRules {
            relationships,
            companions,
            ..SocialRules::default()
        }
    }

    fn engine() -> GameEngine {
        let mut state = GameState::new(id("test.scene"));
        state.player_character = Some(super::super::tests::combat_character(5, 1));
        GameEngine::new(state, 42).with_social_rules(social())
    }

    fn command(engine: &mut GameEngine, command: CompanionCommand) -> Vec<GameEvent> {
        engine.dispatch(GameCommand::Companion(Box::new(command)))
    }

    fn transition_rules() -> (SocialRules, crate::CampaignRules) {
        let mut social = social();
        social.companions = social
            .companions
            .with_conversations(vec![crate::CompanionConversation {
                id: id("test.conversation.arc"),
                actor: id("test.actor.one"),
                scene: id("test.conversation.scene"),
                trigger: crate::ConversationTrigger::BeforeArcTransition {
                    arc: id("test.arc.next"),
                },
            }])
            .unwrap();
        let arcs = [
            ("test.arc", 1, "test.scene"),
            ("test.arc.next", 2, "test.scene.next"),
        ]
        .into_iter()
        .map(|(arc, level, scene)| crate::CampaignArc {
            id: id(arc),
            title: arc.into(),
            minimum_level: level,
            maximum_level: level,
            entry_scene: id(scene),
            world_phase: id(arc),
            location_packs: vec![],
            safe_scenes: vec![id(scene)],
            complete_when: if level == 1 {
                vec![crate::CampaignCondition::ConversationStarted(id(
                    "test.conversation.arc",
                ))]
            } else {
                vec![]
            },
            enter_when: vec![],
            faction_variants: vec![],
        })
        .collect();
        let campaign = crate::CampaignRules::new(crate::CampaignDefinition {
            arcs,
            ..crate::CampaignDefinition::default()
        })
        .unwrap();
        (social, campaign)
    }

    #[test]
    fn arc_conversation_requires_a_current_preview_and_replays_after_resume() {
        let (social, campaign) = transition_rules();
        let mut initial = GameState::new(id("test.scene"));
        initial.player_character = Some(super::super::tests::combat_character(5, 1));
        let mut engine = GameEngine::new(initial.clone(), 42)
            .with_social_rules(social.clone())
            .with_campaign_rules(campaign.clone());
        initial = engine.state().clone();
        let mut events = command(
            &mut engine,
            CompanionCommand::Recruit {
                actor: id("test.actor.one"),
            },
        );
        assert!(engine.state().companions.conversations.is_empty());
        let campaign_command = |command| GameCommand::Campaign(Box::new(command));
        events.extend(engine.dispatch(campaign_command(crate::CampaignCommand::BeginTransition)));
        assert!(
            engine
                .state()
                .companions
                .conversations
                .contains_key(&id("test.conversation.arc"))
        );
        events.extend(engine.dispatch(campaign_command(crate::CampaignCommand::CancelTransition)));
        assert!(
            social
                .companions
                .available_conversations(engine.state(), &id("test.actor.one"))
                .next()
                .is_none()
        );
        events.extend(engine.dispatch(campaign_command(crate::CampaignCommand::BeginTransition)));
        let saved: GameState = ron::from_str(&ron::to_string(engine.state()).unwrap()).unwrap();
        let mut resumed = GameEngine::new(saved, 42)
            .with_social_rules(social.clone())
            .with_campaign_rules(campaign.clone());
        let start = CompanionCommand::StartConversation {
            conversation: id("test.conversation.arc"),
        };
        let started = command(&mut resumed, start.clone());
        assert!(started.iter().any(|event| matches!(event, GameEvent::SceneEntered { to, .. } if to == &id("test.conversation.scene"))));
        assert!(matches!(
            command(&mut resumed, start).as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        events.extend(started);
        let mut replayed = initial;
        crate::apply_events_with_campaign_rules(
            &mut replayed,
            &events,
            &crate::InventoryRules::default(),
            &crate::LootRules::default(),
            &RulesetCatalog::default(),
            &crate::MagicRules::default(),
            &crate::CraftingRules::default(),
            None,
            &crate::QuestRules::default(),
            &social,
            &campaign,
        );
        let mut expected = resumed.state().clone();
        expected.event_log.clear();
        assert_eq!(replayed, expected);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the test exercises the complete offer and resume lifecycle"
    )]
    fn conversation_windows_are_replayable_and_safe_rest_offers_expire() {
        let mut rules = social();
        rules.companions = rules
            .companions
            .with_conversations(vec![
                crate::CompanionConversation {
                    id: id("test.conversation.hub"),
                    actor: id("test.actor.one"),
                    scene: id("test.conversation.scene"),
                    trigger: crate::ConversationTrigger::Hub {
                        scene: id("test.scene"),
                    },
                },
                crate::CompanionConversation {
                    id: id("test.conversation.rest"),
                    actor: id("test.actor.one"),
                    scene: id("test.conversation.scene"),
                    trigger: crate::ConversationTrigger::SafeShortRest,
                },
                crate::CompanionConversation {
                    id: id("test.conversation.after"),
                    actor: id("test.actor.one"),
                    scene: id("test.conversation.scene"),
                    trigger: crate::ConversationTrigger::AfterScene {
                        scene: id("test.scene.away"),
                    },
                },
            ])
            .unwrap();
        let mut initial = GameState::new(id("test.scene"));
        initial.player_character = Some(super::super::tests::combat_character(5, 1));
        initial.world = Some(crate::WorldState::new(id("test.location"), true, vec![]));
        let mut engine = GameEngine::new(initial.clone(), 42).with_social_rules(rules.clone());
        let recruit = command(
            &mut engine,
            CompanionCommand::Recruit {
                actor: id("test.actor.one"),
            },
        );
        assert!(recruit.iter().any(|event| matches!(event, GameEvent::Companion(event)
            if matches!(event.as_ref(), crate::CompanionEvent::ConversationOffered { conversation, .. } if conversation == &id("test.conversation.hub")))));
        let mut replayed = initial.clone();
        let replay = |state: &mut GameState, events: &[GameEvent]| {
            apply_events_with_social_rules(
                state,
                events,
                &crate::InventoryRules::default(),
                &crate::LootRules::default(),
                &crate::RulesetCatalog::default(),
                &crate::MagicRules::default(),
                &crate::CraftingRules::default(),
                None,
                &crate::QuestRules::default(),
                &rules,
            );
        };
        replay(&mut replayed, &recruit);
        assert_eq!(replayed.companions, engine.state().companions);
        let rest = engine.dispatch(GameCommand::ShortRest);
        assert!(rest.iter().any(|event| matches!(event, GameEvent::Companion(event)
            if matches!(event.as_ref(), crate::CompanionEvent::ConversationOffered { conversation, .. } if conversation == &id("test.conversation.rest")))));
        let encoded = ron::to_string(engine.state()).unwrap();
        let mut restored: GameState = ron::from_str(&encoded).unwrap();
        assert!(
            rules
                .companions
                .available_conversations(&restored, &id("test.actor.one"))
                .any(|id| id == &crate::ContentId::new("test.conversation.rest").unwrap())
        );
        restored.world.as_mut().unwrap().clock.total_minutes += 1;
        assert!(
            rules
                .companions
                .plan(
                    &restored,
                    &rules.relationships,
                    &CompanionCommand::StartConversation {
                        conversation: id("test.conversation.rest")
                    }
                )
                .is_err()
        );
        let started = command(
            &mut engine,
            CompanionCommand::StartConversation {
                conversation: id("test.conversation.rest"),
            },
        );
        assert!(started.iter().any(|event| matches!(event, GameEvent::SceneEntered { to, .. } if to == &id("test.conversation.scene"))));
        assert!(
            engine
                .state()
                .companions
                .started_conversations
                .contains(&id("test.conversation.rest"))
        );
        assert!(matches!(
            command(
                &mut engine,
                CompanionCommand::StartConversation {
                    conversation: id("test.conversation.rest")
                }
            )
            .as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        let forged = GameEvent::Companion(Box::new(crate::CompanionEvent::ConversationOffered {
            conversation: id("test.conversation.after"),
            offer: crate::ConversationOffer {
                scene: id("test.scene"),
                minute: 0,
            },
        }));
        let mut unchanged = initial.clone();
        replay(&mut unchanged, &[forged]);
        assert_eq!(unchanged, initial);
    }

    fn assert_rejection_preserves_gameplay(engine: &GameEngine, before: &GameState) {
        let mut after = engine.state().clone();
        assert!(matches!(
            after.event_log.pop(),
            Some(GameEvent::CommandRejected { .. })
        ));
        assert_eq!(&after, before);
    }

    fn duel() -> crate::DuelSetup {
        let mut setup = super::super::tests::duel_setup();
        setup.enemy_hp = 100;
        setup.opponent = Some(DuelOpponent {
            kind: DuelCreatureKind::Construct,
            distance_feet: 30,
            visible: true,
            hostile: true,
            attracted_to_character: false,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        setup
    }

    fn replay(state: &mut GameState, events: &[GameEvent], social: &SocialRules) {
        apply_events_with_social_rules(
            state,
            events,
            &crate::InventoryRules::default(),
            &crate::LootRules::default(),
            &RulesetCatalog::default(),
            &crate::MagicRules::default(),
            &crate::CraftingRules::default(),
            None,
            &crate::QuestRules::default(),
            social,
        );
    }

    #[test]
    fn party_capacity_reserve_and_departure_preserve_state() {
        let mut engine = engine();
        for actor in ["test.actor.one", "test.actor.two"] {
            assert!(matches!(
                command(&mut engine, CompanionCommand::Recruit { actor: id(actor) }).first(),
                Some(GameEvent::Companion(_))
            ));
        }
        let before = engine.state().clone();
        assert!(matches!(
            command(
                &mut engine,
                CompanionCommand::Recruit {
                    actor: id("test.actor.three")
                }
            )
            .first(),
            Some(GameEvent::CommandRejected { .. })
        ));
        assert_rejection_preserves_gameplay(&engine, &before);
        command(
            &mut engine,
            CompanionCommand::Approve {
                action: id("test.action.kept"),
            },
        );
        let record = engine.state().companions.records[&id("test.actor.one")].clone();
        command(
            &mut engine,
            CompanionCommand::Reserve {
                actor: id("test.actor.one"),
            },
        );
        command(
            &mut engine,
            CompanionCommand::Recruit {
                actor: id("test.actor.three"),
            },
        );
        command(
            &mut engine,
            CompanionCommand::Reserve {
                actor: id("test.actor.three"),
            },
        );
        command(
            &mut engine,
            CompanionCommand::Recruit {
                actor: id("test.actor.one"),
            },
        );
        assert_eq!(
            engine.state().companions.records[&id("test.actor.one")],
            record
        );
        command(
            &mut engine,
            CompanionCommand::Approve {
                action: id("test.action.broken"),
            },
        );
        let before = engine.state().clone();
        let events = command(
            &mut engine,
            CompanionCommand::EvaluateDeparture {
                actor: id("test.actor.one"),
            },
        );
        assert!(matches!(
            events.as_slice(),
            [GameEvent::Companion(_), GameEvent::SceneEntered { .. }]
        ));
        assert_eq!(
            engine.state().companions.records[&id("test.actor.one")].status,
            CompanionStatus::Departed
        );
        let mut replayed = before;
        replay(&mut replayed, &events, engine.social_rules());
        assert_eq!(replayed.companions, engine.state().companions);
        assert_eq!(replayed.active_scene, engine.state().active_scene);
        assert!(matches!(
            command(
                &mut engine,
                CompanionCommand::Recruit {
                    actor: id("test.actor.one")
                }
            )
            .first(),
            Some(GameEvent::CommandRejected { .. })
        ));
    }

    #[test]
    fn suggestions_are_confirmed_once_and_forged_turns_do_not_replay() {
        let mut engine = engine();
        let actor = id("test.actor.one");
        command(
            &mut engine,
            CompanionCommand::Recruit {
                actor: actor.clone(),
            },
        );
        engine.dispatch(GameCommand::StartDuel {
            setup: Box::new(duel()),
        });
        let proposal = engine.companion_proposal(&actor).unwrap();
        assert_eq!(proposal.action, CompanionAction::Aid);
        let before = engine.state().clone();
        let events = command(
            &mut engine,
            CompanionCommand::ConfirmSuggested {
                proposal: proposal.clone(),
            },
        );
        assert!(
            matches!(events.first(), Some(GameEvent::Companion(event)) if matches!(event.as_ref(), CompanionEvent::TurnResolved(_)))
        );
        assert!(engine.state().player_character.as_ref().unwrap().hp > 5);
        let mut replayed = before.clone();
        replay(&mut replayed, &events, engine.social_rules());
        assert_eq!(replayed.companions, engine.state().companions);
        assert_eq!(replayed.player_character, engine.state().player_character);
        assert_eq!(replayed.rng_counter, engine.state().rng_counter);
        let mut forged = events.clone();
        if let GameEvent::Companion(event) = &mut forged[0]
            && let CompanionEvent::TurnResolved(turn) = event.as_mut()
        {
            turn.current_hp += 1;
        }
        let mut unchanged = before.clone();
        replay(&mut unchanged, &forged, engine.social_rules());
        assert_eq!(unchanged, before);
        let before = engine.state().clone();
        assert!(matches!(
            command(&mut engine, CompanionCommand::ConfirmSuggested { proposal }).first(),
            Some(GameEvent::CommandRejected { .. })
        ));
        assert_rejection_preserves_gameplay(&engine, &before);
    }

    #[test]
    fn autonomous_control_acts_at_duel_start_and_after_a_round() {
        let mut engine = engine();
        let actor = id("test.actor.one");
        command(
            &mut engine,
            CompanionCommand::Recruit {
                actor: actor.clone(),
            },
        );
        command(
            &mut engine,
            CompanionCommand::SetControl {
                actor: actor.clone(),
                control: CompanionControl::Autonomous,
            },
        );
        let before = engine.state().clone();
        let events = engine.dispatch(GameCommand::StartDuel {
            setup: Box::new(duel()),
        });
        assert!(events.iter().any(|event| matches!(event, GameEvent::Companion(event) if matches!(event.as_ref(), CompanionEvent::TurnResolved(_)))));
        assert!(engine.state().companions.acted.contains(&actor));
        let mut replayed = before;
        replay(&mut replayed, &events, engine.social_rules());
        assert_eq!(replayed.companions, engine.state().companions);
        assert_eq!(replayed.rng_counter, engine.state().rng_counter);
        let events = engine.dispatch(GameCommand::CombatAction {
            action: crate::CombatAction::UseItem,
        });
        assert!(
            events
                .iter()
                .any(|event| matches!(event, GameEvent::CombatRoundAdvanced { .. }))
        );
        assert!(events.iter().any(|event| matches!(event, GameEvent::Companion(event) if matches!(event.as_ref(), CompanionEvent::TurnResolved(_)))));
        assert!(engine.state().companions.acted.contains(&actor));
    }

    #[test]
    fn direct_and_autonomous_aid_share_the_same_resolution() {
        let actor = id("test.actor.one");
        let mut direct = engine();
        let mut autonomous = engine();
        for (engine, control) in [
            (&mut direct, CompanionControl::Direct),
            (&mut autonomous, CompanionControl::Autonomous),
        ] {
            command(
                engine,
                CompanionCommand::Recruit {
                    actor: actor.clone(),
                },
            );
            command(
                engine,
                CompanionCommand::SetControl {
                    actor: actor.clone(),
                    control,
                },
            );
            engine.dispatch(GameCommand::StartDuel {
                setup: Box::new(duel()),
            });
        }
        assert_eq!(
            direct.companion_actions(&actor).unwrap(),
            vec![CompanionAction::Strike, CompanionAction::Aid]
        );
        command(
            &mut direct,
            CompanionCommand::ActDirect {
                actor,
                action: CompanionAction::Aid,
            },
        );
        assert_eq!(
            direct.state().player_character,
            autonomous.state().player_character
        );
        assert_eq!(direct.state().combat, autonomous.state().combat);
        assert_eq!(direct.state().rng_counter, autonomous.state().rng_counter);
        assert_eq!(
            direct.state().companions.acted,
            autonomous.state().companions.acted
        );
    }

    fn foresight_companion_engine() -> GameEngine {
        let mut engine = engine();
        let class = id("test.class.diviner");
        let feature = id("test.feature.foresight");
        let mut character = crate::CharacterAggregate::new(id("test.ruleset"), "test".into());
        character.classes.push(crate::ClassLevel {
            class_id: class.clone(),
            level: 6,
            hit_die: 6,
        });
        character.features.insert(feature.clone());
        engine.state.character = Some(character);
        engine.state.foresight_rolls = vec![20, 1];
        engine
            .ruleset_catalog
            .features
            .push(crate::FeatureDefinition {
                id: feature,
                title: "Foresight".into(),
                description: String::new(),
                prerequisites: Vec::new(),
                effects: vec![crate::AtomicEffect::GrantForesight {
                    classes: vec![class],
                    rolls: 2,
                    improved_at_level: 10,
                    improved_rolls: 3,
                }],
            });
        for actor in [id("test.actor.one"), id("test.actor.two")] {
            command(
                &mut engine,
                CompanionCommand::Recruit {
                    actor: actor.clone(),
                },
            );
            command(
                &mut engine,
                CompanionCommand::SetControl {
                    actor,
                    control: CompanionControl::Direct,
                },
            );
        }
        let mut setup = duel();
        setup.battlefield = Some(crate::BattlefieldDefinition::default());
        setup.movement = Some(crate::DuelMovement {
            environment: crate::DuelMovementEnvironment::Ground,
            retreat_limit_feet: 60,
            enemy_speed_feet: 0,
            enemy_attack_range_feet: 5,
            player_basic_range_feet: 60,
        });
        let events = engine.dispatch(GameCommand::StartDuel {
            setup: Box::new(setup),
        });
        assert!(engine.state().combat.is_some(), "{events:?}");
        engine
    }

    #[test]
    fn foresight_companion_strike_checks_sight_and_replays() {
        let actor = id("test.actor.one");
        let mut engine = foresight_companion_engine();
        let action = |actor| CompanionCommand::WithForesight {
            command: Box::new(CompanionCommand::ActDirect {
                actor,
                action: CompanionAction::Strike,
            }),
            roll_index: 0,
        };
        let combat = engine.state.combat.as_mut().unwrap();
        combat
            .battlefield
            .as_mut()
            .unwrap()
            .positions
            .insert(BattlefieldActor::Companion(actor.clone()), 20);
        combat.areas.push(crate::CombatArea {
            kind: crate::CombatAreaKind::HeavyObscurement,
            source_spell: id("test.spell.obscurement"),
            center_feet_from_player: 10,
            radius_feet: 1,
            rounds_remaining: 3,
            requires_concentration: false,
            disperses_at_wind_speed_mph: None,
            blocks_spell_levels_through: None,
        });
        assert!(!engine.can_use_companion_foresight(&actor));
        let hidden = engine.state().clone();
        assert!(matches!(
            command(&mut engine, action(actor.clone())).as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_rejection_preserves_gameplay(&engine, &hidden);
        engine.state.combat.as_mut().unwrap().areas.clear();
        assert!(engine.can_use_companion_foresight(&actor));
        let before = engine.state().clone();
        let events = command(&mut engine, action(actor));
        let turn = events
            .iter()
            .find_map(|event| match event {
                GameEvent::Companion(event) => match event.as_ref() {
                    CompanionEvent::TurnResolved(turn) => Some(turn),
                    _ => None,
                },
                _ => None,
            })
            .expect("the companion strike should resolve");
        assert_eq!(turn.attack.as_ref().unwrap().dice[0].value, 20);
        assert_eq!(engine.state().foresight_rolls, [1]);
        assert_eq!(
            engine.state().rng_counter,
            before.rng_counter + u64::try_from(turn.effect.as_ref().unwrap().dice.len()).unwrap()
        );
        let mut replayed = before.clone();
        let replay = |state: &mut GameState, events: &[GameEvent]| {
            apply_events_with_social_rules(
                state,
                events,
                &crate::InventoryRules::default(),
                &crate::LootRules::default(),
                &engine.ruleset_catalog,
                &crate::MagicRules::default(),
                &crate::CraftingRules::default(),
                None,
                &crate::QuestRules::default(),
                engine.social_rules(),
            );
        };
        replay(&mut replayed, &events);
        assert_eq!(replayed.combat, engine.state().combat);
        assert_eq!(replayed.companions, engine.state().companions);
        assert_eq!(replayed.foresight_rolls, engine.state().foresight_rolls);
        assert_eq!(replayed.rng_counter, engine.state().rng_counter);
        let mut forged = events;
        let Some(GameEvent::Companion(event)) = forged.first_mut() else {
            unreachable!()
        };
        let CompanionEvent::TurnResolved(turn) = event.as_mut() else {
            unreachable!()
        };
        turn.attack.as_mut().unwrap().dice[0].value = 19;
        let mut rejected = before.clone();
        replay(&mut rejected, &forged);
        assert_eq!(rejected, before);
        let second = id("test.actor.two");
        assert!(!engine.can_use_companion_foresight(&second));
        let used = engine.state().clone();
        assert!(matches!(
            command(&mut engine, action(second)).as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_rejection_preserves_gameplay(&engine, &used);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the calm, companion strike, replay, and save assertions form one event sequence"
    )]
    fn companion_damage_ends_calm_on_an_identical_beast_and_replays() {
        let actor = id("test.actor.one");
        let mut engine =
            super::super::tests::beast_whisperer_engine(1, DuelCreatureKind::Beast, true);
        let additional_id = crate::OpponentId(91);
        let target = crate::CombatTarget::AdditionalOpponent(additional_id);
        super::super::tests::add_test_beast(
            &mut engine,
            additional_id,
            Some(crate::CombatTarget::Enemy),
        );

        let mut social = social();
        let mut definition = social
            .companions
            .definition(&actor)
            .expect("the test companion is authored")
            .clone();
        definition.recruit_scene = engine.state.active_scene.clone();
        definition.control = CompanionControl::Direct;
        definition.tactic = CompanionTactic::FocusTarget;
        social.companions =
            CompanionRules::new(vec![definition], vec![], &social.relationships).unwrap();
        engine = engine.with_social_rules(social.clone());
        engine.state.companions.records.insert(
            actor.clone(),
            crate::CompanionRecord {
                status: crate::CompanionStatus::Active,
                loyalty: 1,
                stress: 0,
                control: CompanionControl::Direct,
                tactic: CompanionTactic::FocusTarget,
                inventory: Inventory::new(10),
                equipment: Equipment::default(),
                spellcasting: crate::CharacterSpellcasting::default(),
                warned: false,
            },
        );
        let before = engine.state().clone();

        let mut events = Vec::new();
        let calm = engine.dispatch(GameCommand::CombatActionAtTarget {
            action: crate::CombatAction::CalmBeast,
            target,
        });
        assert!(calm.iter().any(|event| matches!(
            event,
            GameEvent::CombatBeastCalmed {
                target: calmed,
                success: true,
                ..
            } if *calmed == target
        )));
        events.extend(calm);
        assert!(
            engine
                .state()
                .combat
                .as_ref()
                .unwrap()
                .conditions
                .iter()
                .any(|active| active.target == target),
            "the selected identical beast must still be calm before the strike: {:#?}",
            engine.state().combat.as_ref().unwrap().conditions
        );

        let strike = command(
            &mut engine,
            CompanionCommand::ActDirect {
                actor: actor.clone(),
                action: CompanionAction::Strike,
            },
        );
        assert!(
            strike.iter().any(|event| matches!(
                event,
                GameEvent::Companion(companion_event)
                    if matches!(companion_event.as_ref(), CompanionEvent::TurnResolved(turn) if turn.action == CompanionAction::Strike && turn.current_hp < turn.previous_hp)
            )),
            "the companion must deal positive damage: {strike:#?}"
        );
        assert!(
            strike.iter().any(|event| matches!(
                event,
                GameEvent::CombatConditionsEndedByCompanionDamage {
                    companion,
                    target: crate::CombatTarget::Enemy,
                    damage,
                    ..
                } if companion == &actor && *damage > 0
            )),
            "missing party-damage transition: {strike:#?}"
        );
        events.extend(strike.clone());
        assert!(
            engine
                .state()
                .combat
                .as_ref()
                .unwrap()
                .conditions
                .iter()
                .all(|active| active.condition != engine.ruleset_catalog.conditions[0].id)
        );

        let mut replayed = before;
        apply_events_with_social_rules(
            &mut replayed,
            &events,
            &crate::InventoryRules::default(),
            &crate::LootRules::default(),
            &engine.ruleset_catalog,
            &crate::MagicRules::default(),
            &crate::CraftingRules::default(),
            None,
            &crate::QuestRules::default(),
            &social,
        );
        assert_eq!(replayed.combat, engine.state().combat);
        assert_eq!(replayed.companions, engine.state().companions);
        let serialized = ron::ser::to_string(engine.state()).unwrap();
        let resumed: GameState = ron::from_str(&serialized).unwrap();
        assert_eq!(&resumed, engine.state());

        let state_before_forgery = engine.state().clone();
        let mut forged = strike;
        for event in &mut forged {
            if let GameEvent::CombatConditionsEndedByCompanionDamage { damage, .. } = event {
                *damage = 0;
            }
        }
        let mut rejected = state_before_forgery.clone();
        apply_events_with_social_rules(
            &mut rejected,
            &forged,
            &crate::InventoryRules::default(),
            &crate::LootRules::default(),
            &engine.ruleset_catalog,
            &crate::MagicRules::default(),
            &crate::CraftingRules::default(),
            None,
            &crate::QuestRules::default(),
            &social,
        );
        assert_eq!(rejected, state_before_forgery);
    }

    #[test]
    fn companion_movement_is_independent_and_replays_after_save() {
        let actor = id("test.actor.one");
        let mut rules = social();
        let mut definition = rules.companions.definition(&actor).unwrap().clone();
        definition.movement_feet = 35;
        definition.strike.as_mut().unwrap().range_feet = 5;
        rules.companions =
            CompanionRules::new(vec![definition], vec![], &rules.relationships).unwrap();
        let mut engine = engine().with_social_rules(rules.clone());
        command(
            &mut engine,
            CompanionCommand::Recruit {
                actor: actor.clone(),
            },
        );
        command(
            &mut engine,
            CompanionCommand::SetControl {
                actor: actor.clone(),
                control: CompanionControl::Direct,
            },
        );
        let mut setup = duel();
        setup.battlefield = Some(crate::BattlefieldDefinition::default());
        setup.movement = Some(crate::DuelMovement {
            environment: crate::DuelMovementEnvironment::Ground,
            retreat_limit_feet: 60,
            enemy_speed_feet: 0,
            enemy_attack_range_feet: 5,
            player_basic_range_feet: 60,
        });
        engine.dispatch(GameCommand::StartDuel {
            setup: Box::new(setup),
        });
        let combat = engine.state.combat.as_mut().unwrap();
        combat.areas.push(crate::CombatArea {
            kind: crate::CombatAreaKind::DifficultTerrain,
            source_spell: id("test.spell.ice-storm"),
            center_feet_from_player: 10,
            radius_feet: 5,
            rounds_remaining: 2,
            requires_concentration: false,
            disperses_at_wind_speed_mph: None,
            blocks_spell_levels_through: None,
        });
        assert_eq!(movement(combat, &actor, 30), Some((0, 20)));
        let mut mirrored = combat.clone();
        let positions = &mut mirrored.battlefield.as_mut().unwrap().positions;
        positions.insert(BattlefieldActor::Player, 100);
        positions.insert(BattlefieldActor::Opponent, 70);
        positions.insert(BattlefieldActor::Companion(actor.clone()), 100);
        assert_eq!(movement(&mirrored, &actor, 30), Some((100, 80)));
        assert!(
            engine
                .companion_actions(&actor)
                .unwrap()
                .contains(&CompanionAction::MoveToward)
        );
        let before = engine.state().clone();
        let events = command(
            &mut engine,
            CompanionCommand::ActDirect {
                actor: actor.clone(),
                action: CompanionAction::MoveToward,
            },
        );
        let mut replayed = before;
        replay(&mut replayed, &events, &rules);
        assert_eq!(replayed.combat, engine.state().combat);
        assert_eq!(replayed.companions, engine.state().companions);
        let encoded = ron::to_string(&replayed).unwrap();
        let mut restored: GameState = ron::from_str(&encoded).unwrap();
        let snapshots = restored.combatant_snapshots();
        assert_eq!(snapshots[0].position_feet, Some(0));
        assert_eq!(snapshots[1].position_feet, Some(30));
        assert_eq!(snapshots[2].position_feet, Some(25));
        assert_eq!(snapshots[2].acted, Some(true));
        restored.companions.acted.clear();
        let resumed = GameEngine::new(restored.clone(), restored.rng_seed).with_social_rules(rules);
        assert!(
            resumed
                .companion_actions(&actor)
                .unwrap()
                .contains(&CompanionAction::Strike)
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the playthrough checks movement, ordered interactions, replay, and resume"
    )]
    fn companion_pursues_required_ritual_steps_and_resumes() {
        let actor = id("test.actor.one");
        let mut rules = social();
        let mut definition = rules.companions.definition(&actor).unwrap().clone();
        definition.movement_feet = 10;
        definition.tactics.insert(CompanionTactic::PursueObjective);
        rules.companions =
            CompanionRules::new(vec![definition], vec![], &rules.relationships).unwrap();
        let mut engine = engine().with_social_rules(rules.clone());
        command(
            &mut engine,
            CompanionCommand::Recruit {
                actor: actor.clone(),
            },
        );
        command(
            &mut engine,
            CompanionCommand::SetTactic {
                actor: actor.clone(),
                tactic: CompanionTactic::PursueObjective,
            },
        );
        let first = id("test.interaction.first");
        let second = id("test.interaction.second");
        let optional = id("test.interaction.optional");
        let mut setup = duel();
        setup.enemy_attack_bonus = -100;
        setup.movement = Some(crate::DuelMovement {
            environment: crate::DuelMovementEnvironment::Ground,
            retreat_limit_feet: 60,
            enemy_speed_feet: 0,
            enemy_attack_range_feet: 5,
            player_basic_range_feet: 60,
        });
        setup.battlefield = Some(crate::BattlefieldDefinition {
            tactics: Some(crate::TacticalDefinition {
                interactables: vec![
                    crate::InteractableDefinition {
                        id: first.clone(),
                        title: "First".into(),
                        position: 10,
                        range_feet: 5,
                    },
                    crate::InteractableDefinition {
                        id: second.clone(),
                        title: "Second".into(),
                        position: 20,
                        range_feet: 5,
                    },
                    crate::InteractableDefinition {
                        id: optional.clone(),
                        title: "Optional".into(),
                        position: 0,
                        range_feet: 5,
                    },
                ],
                objectives: vec![
                    crate::CombatObjectiveDefinition {
                        id: id("test.objective.ritual"),
                        title: "Ritual".into(),
                        kind: crate::CombatObjectiveKind::CompleteRitual {
                            steps: vec![first, second],
                        },
                        required: true,
                    },
                    crate::CombatObjectiveDefinition {
                        id: id("test.objective.retrieve"),
                        title: "Retrieve".into(),
                        kind: crate::CombatObjectiveKind::RetrieveItem {
                            interactable: optional,
                            item: id("test.item"),
                        },
                        required: false,
                    },
                ],
                ..crate::TacticalDefinition::default()
            }),
            ..crate::BattlefieldDefinition::default()
        });
        engine.dispatch(GameCommand::StartDuel {
            setup: Box::new(setup),
        });
        assert!(
            !engine
                .companion_actions(&actor)
                .unwrap()
                .contains(&CompanionAction::Interact(1))
        );
        assert!(
            !engine
                .companion_actions(&actor)
                .unwrap()
                .contains(&CompanionAction::Interact(2))
        );
        let before = engine.state().clone();
        let mut forged = engine.companion_proposal(&actor).unwrap();
        forged.action = CompanionAction::Interact(1);
        let rejected = command(
            &mut engine,
            CompanionCommand::ConfirmSuggested { proposal: forged },
        );
        assert!(matches!(
            rejected.first(),
            Some(GameEvent::CommandRejected { .. })
        ));
        assert_rejection_preserves_gameplay(&engine, &before);
        for expected in [
            CompanionAction::MoveToObjective,
            CompanionAction::Interact(0),
            CompanionAction::MoveToObjective,
            CompanionAction::Interact(1),
        ] {
            let proposal = engine.companion_proposal(&actor).unwrap();
            assert_eq!(proposal.action, expected);
            let mut replayed = engine.state().clone();
            let events = command(&mut engine, CompanionCommand::ConfirmSuggested { proposal });
            replay(&mut replayed, &events, &rules);
            assert_eq!(replayed.combat, engine.state().combat);
            assert_eq!(replayed.companions, engine.state().companions);
            assert_eq!(replayed.rng_counter, engine.state().rng_counter);
            if expected == CompanionAction::Interact(1) {
                assert!(
                    events
                        .iter()
                        .any(|event| matches!(event, GameEvent::CombatObjectiveCompleted { .. }))
                );
                assert!(events.iter().any(|event| matches!(
                    event,
                    GameEvent::CombatEnded {
                        outcome: CombatOutcome::Victory,
                        ..
                    }
                )));
                break;
            }
            if expected == CompanionAction::Interact(0) {
                let saved: GameState =
                    ron::from_str(&ron::to_string(engine.state()).unwrap()).unwrap();
                let seed = saved.rng_seed;
                engine = GameEngine::new(saved, seed).with_social_rules(rules.clone());
                assert!(engine.companion_actions(&actor).is_err());
            }
            let advanced = engine.dispatch(GameCommand::CombatAction {
                action: crate::CombatAction::CastCantrip,
            });
            assert!(
                advanced
                    .iter()
                    .any(|event| matches!(event, GameEvent::CombatRoundAdvanced { .. }))
            );
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the retrieval playthrough verifies capacity, movement, replay, and resume"
    )]
    fn companion_retrieves_into_its_own_inventory() {
        let actor = id("test.actor.one");
        let item = id("test.item.supplies");
        let interaction = id("test.interaction.cache");
        let mut social = social();
        let mut definition = social.companions.definition(&actor).unwrap().clone();
        definition.movement_feet = 10;
        definition.inventory = Inventory::new(0);
        definition.tactics.insert(CompanionTactic::PursueObjective);
        social.companions =
            CompanionRules::new(vec![definition], vec![], &social.relationships).unwrap();
        let mut inventory = crate::InventoryRules::default();
        inventory
            .insert(
                item.clone(),
                crate::InventoryItemRules {
                    slot_cost: 1,
                    stack_limit: Some(2),
                    quest_item: false,
                    equipment_slot: None,
                    equipment_requirements: vec![],
                    requires_attunement: false,
                    attunement_requirements: vec![],
                    incompatible_equipment_tags: std::collections::BTreeSet::new(),
                },
            )
            .unwrap();
        let mut engine =
            GameEngine::new_with_inventory_rules(engine().state().clone(), 42, inventory.clone())
                .with_social_rules(social.clone());
        command(
            &mut engine,
            CompanionCommand::Recruit {
                actor: actor.clone(),
            },
        );
        command(
            &mut engine,
            CompanionCommand::SetTactic {
                actor: actor.clone(),
                tactic: CompanionTactic::PursueObjective,
            },
        );
        let mut setup = duel();
        setup.enemy_attack_bonus = -100;
        setup.movement = Some(crate::DuelMovement {
            environment: crate::DuelMovementEnvironment::Ground,
            retreat_limit_feet: 60,
            enemy_speed_feet: 0,
            enemy_attack_range_feet: 5,
            player_basic_range_feet: 60,
        });
        setup.battlefield = Some(crate::BattlefieldDefinition {
            tactics: Some(crate::TacticalDefinition {
                interactables: vec![crate::InteractableDefinition {
                    id: interaction.clone(),
                    title: "Supplies".into(),
                    position: 10,
                    range_feet: 5,
                }],
                objectives: vec![crate::CombatObjectiveDefinition {
                    id: id("test.objective.cache"),
                    title: "Recover supplies".into(),
                    kind: crate::CombatObjectiveKind::RetrieveItem {
                        interactable: interaction,
                        item: item.clone(),
                    },
                    required: true,
                }],
                ..crate::TacticalDefinition::default()
            }),
            ..crate::BattlefieldDefinition::default()
        });
        engine.dispatch(GameCommand::StartDuel {
            setup: Box::new(setup),
        });
        assert!(
            !engine
                .companion_actions(&actor)
                .unwrap()
                .contains(&CompanionAction::MoveToObjective)
        );
        command(
            &mut engine,
            CompanionCommand::SetControl {
                actor: actor.clone(),
                control: CompanionControl::Direct,
            },
        );
        let rejected = command(
            &mut engine,
            CompanionCommand::ActDirect {
                actor: actor.clone(),
                action: CompanionAction::Interact(0),
            },
        );
        assert!(matches!(
            rejected.first(),
            Some(GameEvent::CommandRejected { .. })
        ));
        command(
            &mut engine,
            CompanionCommand::SetControl {
                actor: actor.clone(),
                control: CompanionControl::Suggested,
            },
        );
        engine
            .state
            .companions
            .records
            .get_mut(&actor)
            .unwrap()
            .inventory
            .ensure_capacity(1);
        let proposal = engine.companion_proposal(&actor).unwrap();
        assert_eq!(proposal.action, CompanionAction::MoveToObjective);
        command(&mut engine, CompanionCommand::ConfirmSuggested { proposal });
        engine.dispatch(GameCommand::CombatAction {
            action: crate::CombatAction::CastCantrip,
        });
        let saved: GameState = ron::from_str(&ron::to_string(engine.state()).unwrap()).unwrap();
        let mut resumed = GameEngine::new_with_inventory_rules(saved, 42, inventory.clone())
            .with_social_rules(social.clone());
        let before = resumed.state().clone();
        let proposal = resumed.companion_proposal(&actor).unwrap();
        assert_eq!(proposal.action, CompanionAction::Interact(0));
        let events = command(
            &mut resumed,
            CompanionCommand::ConfirmSuggested { proposal },
        );
        assert!(events.iter().any(|event| matches!(
            event,
            GameEvent::CombatEnded {
                outcome: CombatOutcome::Victory,
                ..
            }
        )));
        assert_eq!(
            resumed.state().companions.records[&actor]
                .inventory
                .stacks()
                .get(&item),
            Some(&1)
        );
        assert!(!resumed.state().inventory.stacks().contains_key(&item));
        let mut replayed = before.clone();
        apply_events_with_social_rules(
            &mut replayed,
            &events,
            &inventory,
            &crate::LootRules::default(),
            &RulesetCatalog::default(),
            &crate::MagicRules::default(),
            &crate::CraftingRules::default(),
            None,
            &crate::QuestRules::default(),
            &social,
        );
        assert_eq!(replayed.companions, resumed.state().companions);
        assert_eq!(replayed.combat, resumed.state().combat);
        let restored: GameState = ron::from_str(&ron::to_string(&replayed).unwrap()).unwrap();
        assert_eq!(restored.companions, replayed.companions);
        let mut forged = events;
        forged.pop();
        let mut unchanged = before.clone();
        apply_events_with_social_rules(
            &mut unchanged,
            &forged,
            &inventory,
            &crate::LootRules::default(),
            &RulesetCatalog::default(),
            &crate::MagicRules::default(),
            &crate::CraftingRules::default(),
            None,
            &crate::QuestRules::default(),
            &social,
        );
        assert_eq!(unchanged.companions, before.companions);
        assert_eq!(unchanged.combat, before.combat);
    }

    #[test]
    fn conserve_spell_slots_prefers_free_actions_until_healing_is_urgent() {
        let actor = id("test.actor.one");
        let mut rules = social();
        let mut definition = rules.companions.definition(&actor).unwrap().clone();
        definition
            .tactics
            .insert(CompanionTactic::ConserveSpellSlots);
        assert!(
            CompanionRules::new(vec![definition.clone()], vec![], &rules.relationships).is_err()
        );
        definition.aid.as_mut().unwrap().slot_level = Some(1);
        definition.spellcasting.slots.insert(
            1,
            crate::CharacterResource {
                current: 2,
                maximum: 2,
            },
        );
        rules.companions =
            CompanionRules::new(vec![definition], vec![], &rules.relationships).unwrap();
        let mut engine = engine().with_social_rules(rules.clone());
        command(
            &mut engine,
            CompanionCommand::Recruit {
                actor: actor.clone(),
            },
        );
        let before_tactic = engine.state().clone();
        let changed = command(
            &mut engine,
            CompanionCommand::SetTactic {
                actor: actor.clone(),
                tactic: CompanionTactic::ConserveSpellSlots,
            },
        );
        let mut replayed = before_tactic;
        replay(&mut replayed, &changed, &rules);
        assert_eq!(replayed.companions, engine.state().companions);
        engine.dispatch(GameCommand::StartDuel {
            setup: Box::new(duel()),
        });
        engine.state.player_character.as_mut().unwrap().hp = 5;
        assert_eq!(
            engine.companion_proposal(&actor).unwrap().action,
            CompanionAction::Strike
        );
        engine.state.player_character.as_mut().unwrap().hp = 4;
        assert_eq!(
            engine.companion_proposal(&actor).unwrap().action,
            CompanionAction::Aid
        );
        let saved: GameState = ron::from_str(&ron::to_string(engine.state()).unwrap()).unwrap();
        let mut resumed =
            GameEngine::new(saved.clone(), saved.rng_seed).with_social_rules(rules.clone());
        let proposal = resumed.companion_proposal(&actor).unwrap();
        let events = command(
            &mut resumed,
            CompanionCommand::ConfirmSuggested { proposal },
        );
        assert_eq!(
            resumed.state().companions.records[&actor]
                .spellcasting
                .slots[&1]
                .current,
            1
        );
        let mut replayed = saved;
        replay(&mut replayed, &events, &rules);
        assert_eq!(replayed.companions, resumed.state().companions);
        assert_eq!(replayed.player_character, resumed.state().player_character);
        assert_eq!(replayed.rng_counter, resumed.state().rng_counter);
        resumed.state.companions.acted.clear();
        resumed
            .state
            .companions
            .records
            .get_mut(&actor)
            .unwrap()
            .spellcasting
            .slots
            .get_mut(&1)
            .unwrap()
            .current = 0;
        resumed.state.player_character.as_mut().unwrap().hp = 1;
        assert_eq!(
            resumed.companion_proposal(&actor).unwrap().action,
            CompanionAction::Strike
        );
    }

    #[test]
    fn conserve_spell_slots_approaches_when_striking_is_out_of_range() {
        let actor = id("test.actor.one");
        let mut rules = social();
        let mut definition = rules.companions.definition(&actor).unwrap().clone();
        definition
            .tactics
            .insert(CompanionTactic::ConserveSpellSlots);
        definition.movement_feet = 30;
        definition.strike.as_mut().unwrap().range_feet = 5;
        definition.aid.as_mut().unwrap().slot_level = Some(1);
        definition.spellcasting.slots.insert(
            1,
            crate::CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        rules.companions =
            CompanionRules::new(vec![definition], vec![], &rules.relationships).unwrap();
        let mut engine = engine().with_social_rules(rules);
        command(
            &mut engine,
            CompanionCommand::Recruit {
                actor: actor.clone(),
            },
        );
        command(
            &mut engine,
            CompanionCommand::SetTactic {
                actor: actor.clone(),
                tactic: CompanionTactic::ConserveSpellSlots,
            },
        );
        let mut setup = duel();
        setup.movement = Some(crate::DuelMovement {
            environment: crate::DuelMovementEnvironment::Ground,
            retreat_limit_feet: 60,
            enemy_speed_feet: 0,
            enemy_attack_range_feet: 5,
            player_basic_range_feet: 60,
        });
        setup.battlefield = Some(crate::BattlefieldDefinition {
            cover_areas: vec![],
            allies: Vec::new(),
            enemy_attack_target: None,
            tactics: None,
        });
        engine.dispatch(GameCommand::StartDuel {
            setup: Box::new(setup),
        });
        engine.state.player_character.as_mut().unwrap().hp = 5;
        assert_eq!(
            engine.companion_proposal(&actor).unwrap().action,
            CompanionAction::MoveToward
        );
        engine.state.player_character.as_mut().unwrap().hp = 4;
        assert_eq!(
            engine.companion_proposal(&actor).unwrap().action,
            CompanionAction::Aid
        );
        engine.state.player_character.as_mut().unwrap().hp = 5;
        engine.state.combat.as_mut().unwrap().battlefield = None;
        assert_eq!(
            engine.companion_proposal(&actor).unwrap().action,
            CompanionAction::Aid
        );
    }

    #[test]
    fn companion_aid_spends_slots_and_protects_the_last_until_needed() {
        let actor = id("test.actor.one");
        let mut rules = social();
        let mut definition = rules.companions.definition(&actor).unwrap().clone();
        definition.aid.as_mut().unwrap().slot_level = Some(1);
        definition.spellcasting.slots.insert(
            1,
            crate::CharacterResource {
                current: 2,
                maximum: 2,
            },
        );
        rules.companions =
            CompanionRules::new(vec![definition], vec![], &rules.relationships).unwrap();
        let mut engine = engine().with_social_rules(rules.clone());
        command(
            &mut engine,
            CompanionCommand::Recruit {
                actor: actor.clone(),
            },
        );
        command(
            &mut engine,
            CompanionCommand::SetControl {
                actor: actor.clone(),
                control: CompanionControl::Direct,
            },
        );
        engine.dispatch(GameCommand::StartDuel {
            setup: Box::new(duel()),
        });
        let before = engine.state().clone();
        let events = command(
            &mut engine,
            CompanionCommand::ActDirect {
                actor: actor.clone(),
                action: CompanionAction::Aid,
            },
        );
        assert_eq!(
            engine.state().companions.records[&actor].spellcasting.slots[&1].current,
            1
        );
        let mut replayed = before;
        replay(&mut replayed, &events, &rules);
        assert_eq!(replayed.companions, engine.state().companions);
        assert_eq!(replayed.player_character, engine.state().player_character);
        replayed.companions.acted.clear();
        replayed.player_character.as_mut().unwrap().hp = 5;
        let mut resumed =
            GameEngine::new(replayed.clone(), replayed.rng_seed).with_social_rules(rules.clone());
        assert_eq!(
            resumed.companion_proposal(&actor).unwrap().action,
            CompanionAction::Strike
        );
        resumed.state.player_character.as_mut().unwrap().hp = 1;
        assert_eq!(
            resumed.companion_proposal(&actor).unwrap().action,
            CompanionAction::Aid
        );
        command(
            &mut resumed,
            CompanionCommand::ActDirect {
                actor: actor.clone(),
                action: CompanionAction::Aid,
            },
        );
        assert_eq!(
            resumed.state().companions.records[&actor]
                .spellcasting
                .slots[&1]
                .current,
            0
        );
        resumed.state.companions.acted.clear();
        resumed.state.player_character.as_mut().unwrap().hp = 1;
        assert!(
            !resumed
                .companion_actions(&actor)
                .unwrap()
                .contains(&CompanionAction::Aid)
        );
        resumed.state.combat = None;
        resumed.state.world = Some(crate::WorldState::new(id("test.location"), true, vec![]));
        let rest = resumed.dispatch(GameCommand::Rest);
        assert!(
            rest.iter()
                .any(|event| matches!(event, GameEvent::Rested { .. }))
        );
        assert_eq!(
            resumed.state().companions.records[&actor]
                .spellcasting
                .slots[&1]
                .current,
            2
        );
    }

    #[test]
    fn investigations_preserve_confidence_and_reject_forged_replay() {
        use crate::{
            Ability, AbilityCheckDefinition, SecretConfidence, SecretDefinition, SecretKnowledge,
            SecretRules, SecretSource, SecretTestimony,
        };
        let mut social = social();
        let source = SecretSource {
            id: id("test.source.one"),
            secret: id("test.secret.route"),
            actor: id("test.actor.one"),
            scene: id("test.scene"),
            label: "Ask about the route".into(),
            knowledge: SecretKnowledge::Suspects,
            confidence: SecretConfidence::Partial,
            testimony: "A route may close.".into(),
            when: vec![],
            check: Some(AbilityCheckDefinition {
                ability: Ability::Wisdom,
                skill: None,
                tags: vec![],
                dc: 30,
                stealth: None,
                mode: RollMode::Normal,
                modifier: 0,
                success_target: None,
                failure_target: None,
            }),
            failure: Some(SecretTestimony {
                confidence: SecretConfidence::Rumor,
                testimony: "A rumor of a closure.".into(),
            }),
        };
        let definition = SecretDefinition {
            id: source.secret.clone(),
            title: "The route".into(),
        };
        social.secrets = SecretRules::new(
            vec![definition.clone()],
            vec![source.clone()],
            &social.relationships,
        )
        .unwrap();
        let mut invalid = source.clone();
        invalid.confidence = SecretConfidence::Confirmed;
        assert!(SecretRules::new(vec![definition], vec![invalid], &social.relationships).is_err());
        let mut state = GameState::new(id("test.scene"));
        state.player_character = Some(super::super::tests::combat_character(8, 1));
        let mut engine = GameEngine::new(state, 42).with_social_rules(social);
        let before = engine.state().clone();
        let events = engine.dispatch(GameCommand::InvestigateSecret {
            source: source.id.clone(),
        });
        assert_eq!(
            engine.state().secrets.entries[0].confidence,
            SecretConfidence::Rumor
        );
        assert!(engine.state().rng_counter > before.rng_counter);
        let mut replayed = before.clone();
        replay(&mut replayed, &events, engine.social_rules());
        assert_eq!(replayed.secrets, engine.state().secrets);
        assert_eq!(replayed.rng_counter, engine.state().rng_counter);
        let mut forged = events.clone();
        if let GameEvent::Secret(event) = &mut forged[0] {
            event.entry.as_mut().unwrap().confidence = SecretConfidence::Confirmed;
        }
        let mut unchanged = before.clone();
        replay(&mut unchanged, &forged, engine.social_rules());
        assert_eq!(unchanged, before);
        let before = engine.state().clone();
        let rejected = engine.dispatch(GameCommand::InvestigateSecret { source: source.id });
        assert!(matches!(
            rejected.first(),
            Some(GameEvent::CommandRejected { .. })
        ));
        assert_rejection_preserves_gameplay(&engine, &before);
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the test covers investigation outcomes and replay integrity"
    )]
    fn investigation_foresight_preserves_randomness_and_rejects_forged_replay() {
        use crate::{
            Ability, AbilityCheckDefinition, AbilityCheckTag, AtomicEffect, CharacterAggregate,
            ClassLevel, FeatureDefinition, SecretConfidence, SecretDefinition, SecretKnowledge,
            SecretRules, SecretSource,
        };
        let mut social = social();
        let source = SecretSource {
            id: id("test.source.foresight"),
            secret: id("test.secret.route"),
            actor: id("test.actor.one"),
            scene: id("test.scene"),
            label: "Ask about the route".into(),
            knowledge: SecretKnowledge::Knows,
            confidence: SecretConfidence::Confirmed,
            testimony: "The route is open.".into(),
            when: vec![],
            check: Some(AbilityCheckDefinition {
                ability: Ability::Wisdom,
                skill: None,
                tags: vec![],
                dc: 15,
                stealth: None,
                mode: RollMode::Advantage,
                modifier: 0,
                success_target: None,
                failure_target: None,
            }),
            failure: None,
        };
        let mut passive = source.clone();
        passive.id = id("test.source.passive");
        passive
            .check
            .as_mut()
            .unwrap()
            .tags
            .push(AbilityCheckTag::Passive);
        let mut automatic = source.clone();
        automatic.id = id("test.source.automatic");
        automatic.check = None;
        social.secrets = SecretRules::new(
            vec![SecretDefinition {
                id: source.secret.clone(),
                title: "The route".into(),
            }],
            vec![source.clone(), passive.clone(), automatic.clone()],
            &social.relationships,
        )
        .unwrap();
        let class = id("test.class.diviner");
        let feature = id("test.feature.foresight");
        let mut catalog = RulesetCatalog::default();
        catalog.features.push(FeatureDefinition {
            id: feature.clone(),
            title: "Foresight".into(),
            description: String::new(),
            prerequisites: vec![],
            effects: vec![AtomicEffect::GrantForesight {
                classes: vec![class.clone()],
                rolls: 2,
                improved_at_level: 10,
                improved_rolls: 3,
            }],
        });
        let mut state = GameState::new(id("test.scene"));
        let mut character = CharacterAggregate::new(id("test.rules"), String::new());
        character.classes.push(ClassLevel {
            class_id: class,
            level: 1,
            hit_die: 6,
        });
        character.features.insert(feature);
        state.character = Some(character);
        state.foresight_rolls = vec![20, 1];
        for (index, value, success) in [(0, 20, true), (1, 1, false)] {
            let mut engine = GameEngine::new_with_ruleset(
                state.clone(),
                42,
                crate::InventoryRules::default(),
                catalog.clone(),
            )
            .with_social_rules(social.clone());
            assert!(engine.can_use_investigation_foresight(&source.id));
            assert!(!engine.can_use_investigation_foresight(&passive.id));
            assert!(!engine.can_use_investigation_foresight(&automatic.id));
            for (id, roll_index) in [
                (passive.id.clone(), 0),
                (automatic.id.clone(), 0),
                (source.id.clone(), 9),
            ] {
                let events = engine.dispatch(GameCommand::InvestigateSecretWithForesight {
                    source: id,
                    roll_index,
                });
                assert!(matches!(
                    events.as_slice(),
                    [GameEvent::CommandRejected { .. }]
                ));
                assert_eq!(engine.state().foresight_rolls, state.foresight_rolls);
                assert_eq!(engine.state().rng_counter, state.rng_counter);
                assert_eq!(engine.state().secrets, state.secrets);
            }
            let events = engine.dispatch(GameCommand::InvestigateSecretWithForesight {
                source: source.id.clone(),
                roll_index: index,
            });
            assert!(matches!(events.as_slice(), [GameEvent::Secret(event)]
                if event.foresight_index == Some(index) && event.success == success
                    && event.roll.as_ref().unwrap().dice[0].value == value
                    && event.roll.as_ref().unwrap().request.mode == RollMode::Normal));
            assert_eq!(engine.state().foresight_rolls.len(), 1);
            assert_eq!(engine.state().rng_counter, state.rng_counter);
            let replay = |target: &mut GameState, events: &[GameEvent]| {
                apply_events_with_social_rules(
                    target,
                    events,
                    &crate::InventoryRules::default(),
                    &crate::LootRules::default(),
                    &catalog,
                    &crate::MagicRules::default(),
                    &crate::CraftingRules::default(),
                    None,
                    &crate::QuestRules::default(),
                    &social,
                );
            };
            let mut restored = state.clone();
            replay(&mut restored, &events);
            assert_eq!(restored.secrets, engine.state().secrets);
            assert_eq!(restored.foresight_rolls, engine.state().foresight_rolls);
            assert_eq!(restored.rng_counter, engine.state().rng_counter);
            let mut forged = events;
            let GameEvent::Secret(event) = &mut forged[0] else {
                unreachable!()
            };
            event.roll.as_mut().unwrap().dice[0].value = 19;
            let mut rejected = state.clone();
            replay(&mut rejected, &forged);
            assert_eq!(rejected, state);
        }
    }
}
