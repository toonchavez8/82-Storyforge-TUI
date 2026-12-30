//! Render combat actions, movement, and reactions.

use super::other::magical_adrenaline_event_line;
use super::{CombatAction, CombatActor, CombatOutcome, CombatTarget, GameEvent, ability_title};

pub(in crate::ui) fn combat_action_event_label(action: CombatAction) -> &'static str {
    match action {
        CombatAction::PrepareCounter { .. } => "Prepared counter",
        CombatAction::RespondToSurrender { .. } => "Responded to surrender",
        CombatAction::RespondToSurrenderDemand { .. } => "Responded to surrender demand",
        CombatAction::UseInteractable { .. } => "Used battlefield interaction",
        CombatAction::CallSummon { .. } => "Called a helper",
        CombatAction::Intimidate => "Attempted intimidation",
        CombatAction::DismissSummon { .. } => "Dismissed a helper",
        CombatAction::UseSummon { .. } => "Directed a helper",
        CombatAction::Grapple => "Attempted grapple",
        CombatAction::MartialGrapple => "Attempted bonus-action grapple",
        CombatAction::MartialPin => "Attempted Pin",
        CombatAction::MartialTakedown => "Attempted Takedown",
        CombatAction::ReleaseGrapple => "Released grapple",
        CombatAction::Disarm { .. } => "Attempted disarm",
        CombatAction::MartialDisarm { .. } => "Attempted Martial Artist Disarm",
        CombatAction::UnarmedStrike => "Attempted unarmed strike",
        CombatAction::UseCharmAction => "Used charm feature",
        CombatAction::CalmBeast => "Used Beast Whisperer",
        CombatAction::UseClassHealing { .. } => "Used healing feature",
        CombatAction::UseMetamorphMagic => "Used Metamorph Magic",
        CombatAction::SenseHitPoints => "Sensed hit points",
        CombatAction::WeaponStrike => "Attempted weapon strike",
        CombatAction::WeaponStrikeRerollLowDamage => "Attempted weapon strike with damage rerolls",
        CombatAction::WeaponStrikeRerollSelectedLowDamage { .. } => {
            "Attempted weapon strike with selected damage rerolls"
        }
        CombatAction::WeaponStrikeVersatileTwoHanded => {
            "Attempted versatile weapon strike with two hands"
        }
        CombatAction::WeaponStrikeWithOffhand => "Attempted an offhand Light weapon attack",
        CombatAction::CleaveExtraAttack => "Attempted Cleave extra attack",
        CombatAction::WeaponThrow => "Threw a weapon",
        CombatAction::RecoverThrownWeapon { .. } => "Picked up a thrown weapon",
        CombatAction::CastCantrip => "Cast cantrip",
        CombatAction::CastLeveledSpell => "Cast leveled spell",
        CombatAction::EndTurn => "Ended turn",
        CombatAction::CompleteDelayedSpell => "Completed delayed spell",
        CombatAction::UseItem => "Used healing item",
        CombatAction::AttemptEscape => "Attempted escape",
        CombatAction::AttemptStabilization => "Attempted Medicine stabilization",
        CombatAction::UseSustainedSpell => "Used sustained spell",
        CombatAction::MaintainDedication => "Maintained dedication",
        CombatAction::ReleaseConcentration => "Released concentration/dedication",
        CombatAction::MoveCloser => "Moved closer",
        CombatAction::MoveAway => "Moved away",
        CombatAction::MoveThroughOpponent => "Moved through the opponent's space",
        CombatAction::StandUp => "Stood up",
        CombatAction::RemoveActionRemovableCondition { .. } => "Removed a condition",
        CombatAction::DismissBonusCondition { .. } => "Dismissed a condition as a bonus action",
    }
}

pub(in crate::ui) fn dedication_event_label(
    prefix: &str,
    spells: &[storyforge_core::ContentId],
) -> String {
    let spells = spells
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    format!("{prefix}: {spells}")
}

pub(in crate::ui) fn combat_movement_event_line(
    actor: CombatActor,
    previous_distance_feet: u16,
    current_distance_feet: u16,
    movement_spent_feet: Option<u16>,
) -> String {
    if previous_distance_feet == current_distance_feet
        && let Some(spent) = movement_spent_feet.filter(|spent| *spent > 0)
    {
        return format!(
            "{} spent {spent} ft dancing in place.",
            if actor == CombatActor::Player {
                "You"
            } else {
                "Opponent"
            },
        );
    }
    format!(
        "{} moved. Separation: {previous_distance_feet} → {current_distance_feet} ft.",
        if actor == CombatActor::Player {
            "You"
        } else {
            "Opponent"
        },
    )
}

#[expect(
    clippy::too_many_lines,
    reason = "the combat log keeps all replayable combat events in one readable mapping"
)]
pub(in crate::ui) fn combat_event_line(event: &GameEvent) -> String {
    match event {
        GameEvent::CombatHostileSpellCastingChecked {
            action,
            roll,
            delayed,
            ..
        } => {
            format!(
                "{}: casting delay roll {} — {}",
                action.spell,
                roll.total,
                if *delayed {
                    "enemy spell delayed"
                } else {
                    "casts normally"
                }
            )
        }
        GameEvent::CombatSpellCastingChecked {
            spell,
            roll,
            delayed,
        } => {
            format!(
                "{spell}: casting delay roll {} — {}",
                roll.total,
                if delayed.is_some() {
                    "complete on your next turn"
                } else {
                    "cast normally"
                }
            )
        }
        GameEvent::CombatDelayedSpellCompleted { .. } => "Delayed spell takes effect.".to_owned(),
        GameEvent::RestInterrupted { setup } => {
            if setup
                .rest_interruption
                .is_some_and(|rest| rest.player_kept_watch)
            {
                "The long rest was interrupted while you kept watch.".to_owned()
            } else {
                "The long rest was interrupted without you keeping watch.".to_owned()
            }
        }
        GameEvent::CombatStarted { combat } => {
            format!("Duel started: {}", combat.setup.enemy_name)
        }
        GameEvent::CombatOpeningSurpriseResolved { prevented } => {
            if *prevented {
                "You sensed the danger and can act first.".to_owned()
            } else {
                "Surprised, you lose your first turn.".to_owned()
            }
        }
        GameEvent::CombatActionDeclared { action } => combat_action_event_label(*action).to_owned(),
        GameEvent::CombatOffhandAttackStarted => "Made an offhand Light weapon attack".to_owned(),
        GameEvent::CombatCleaveAttackOffered { .. } => {
            "Cleave extra attack is available".to_owned()
        }
        GameEvent::CombatCleaveAttackStarted { .. } => "Made a Cleave extra attack".to_owned(),
        GameEvent::CombatCleaveAttackDeclined => {
            "Ended the turn without the Cleave extra attack".to_owned()
        }
        GameEvent::CombatWeaponThrown { object } => {
            format!("Threw {}", object.object.title)
        }
        GameEvent::CombatThrownWeaponRecovered { object, .. } => {
            format!("Picked up {}", object.object.title)
        }
        GameEvent::CombatOffhandAttackOffered => "Offhand bonus attack is available".to_owned(),
        GameEvent::CombatOffhandAttackDeclined => {
            "Ended the turn without the offhand bonus attack".to_owned()
        }
        GameEvent::CombatWeaponMasteryPushApplied { pushed_feet, .. } => {
            format!("Push moved the opponent {pushed_feet} feet away.")
        }
        GameEvent::DedicationMaintained { spells } => {
            dedication_event_label("Maintained dedication", spells)
        }
        GameEvent::DedicationEnded { spells } => dedication_event_label("Dedication ended", spells),
        GameEvent::CombatAttackResolved {
            attacker,
            total,
            target_ac,
            hit,
            ..
        } => format!(
            "{} attack {} vs AC {} ({})",
            match attacker {
                CombatActor::Player => "Player",
                CombatActor::Enemy => "Enemy",
            },
            total,
            target_ac,
            if *hit { "hit" } else { "miss" }
        ),
        GameEvent::CombatOpponentAttackResolved {
            attacker,
            total,
            target_ac,
            hit,
        } => format!(
            "Opponent {} attack {} vs AC {} ({})",
            attacker.0,
            total,
            target_ac,
            if *hit { "hit" } else { "miss" }
        ),
        GameEvent::CombatReactionOffered { pending } => combat_reaction_event_line(pending),
        GameEvent::CombatProtectionReactionOffered { pending } => format!(
            "Protection reaction offered before the attack against {:?}",
            pending.target
        ),
        GameEvent::CombatProtectionReactionUsed { target } => {
            format!("Protection imposed disadvantage against {target:?}")
        }
        GameEvent::CombatHostileSpellCast(cast) => cast
            .casting_save
            .as_ref()
            .filter(|save| !save.success)
            .map_or_else(
                || format!("Opponent cast {}", cast.action.spell),
                |save| {
                    format!(
                        "Opponent failed the {} save to cast a verbal spell; spell wasted",
                        ability_title(save.ability)
                    )
                },
            ),
        GameEvent::CombatHostileSpellDeflected(deflection) => format!(
            "Deflected {}{}",
            deflection.action.spell,
            deflection.redirect_target.map_or_else(
                || " without redirection".to_owned(),
                |target| format!(" toward {target:?}"),
            )
        ),
        GameEvent::CombatReactionDeclined => "Reaction declined".to_owned(),
        GameEvent::CombatReactionChosen { .. } => "Combat reaction chosen".to_owned(),
        GameEvent::CombatMoraleChanged { current, .. } => format!("Opponent morale: {current}"),
        GameEvent::CombatMoraleObjectiveLost {
            objective, current, ..
        } => {
            format!("Opponent morale fell to {current} after {objective}")
        }
        GameEvent::CombatIntimidationResolved { success, morale } => {
            format!(
                "Intimidation {}. Opponent morale: {morale}",
                if *success { "succeeded" } else { "failed" }
            )
        }
        GameEvent::CombatSurrenderOffered => "The opponent offered surrender".to_owned(),
        GameEvent::CombatSurrenderTermsRequested { terms } => format!("Surrender terms: {terms}"),
        GameEvent::CombatSurrenderResolved { response } => {
            format!("Surrender response: {response:?}")
        }
        GameEvent::CombatPlayerSurrenderDemanded => {
            "The opponent demands your surrender".to_owned()
        }
        GameEvent::CombatPlayerSurrenderResponded { accepted } => if *accepted {
            "You surrendered"
        } else {
            "You refused to surrender"
        }
        .to_owned(),
        GameEvent::CombatAiDecision { decision } => {
            decision.scores.get(decision.winning_index).map_or_else(
                || "Opponent decision".to_owned(),
                |score| format!("Opponent chose {:?}", score.action),
            )
        }
        GameEvent::CombatCounterPrepared { counter } => format!("Prepared counter {counter}"),
        GameEvent::CombatCounterResolved { spell, success, .. } => format!(
            "Counter against {spell} {}",
            if *success { "succeeded" } else { "failed" }
        ),
        GameEvent::CombatBossPhaseChanged { current, .. } => {
            format!("Opponent entered phase {current}")
        }
        GameEvent::CombatBossHealed {
            phase, current_hp, ..
        } => {
            format!("Phase {phase} restored the opponent to {current_hp} HP")
        }
        GameEvent::CombatBossConditionCleared { phase, condition } => {
            format!("Phase {phase} cleared {condition} from the opponent")
        }
        GameEvent::CombatBossConditionApplied { phase, condition } => {
            format!(
                "Phase {phase} applied {} to the opponent for {} rounds",
                condition.condition, condition.rounds_remaining
            )
        }
        GameEvent::CombatHazardActivated { hazard, saved, .. } => format!(
            "Hazard {hazard} activated (save {})",
            if *saved { "passed" } else { "failed" }
        ),
        GameEvent::CombatHazardConditionApplied { hazard } => {
            format!("{hazard} applied a condition")
        }
        GameEvent::CombatHazardConditionResisted { pending, .. } => {
            format!("Resisted {} from {}", pending.condition, pending.hazard)
        }
        GameEvent::CombatHazardConditionDeclined { hazard } => {
            format!("Left the condition from {hazard} in place")
        }
        GameEvent::CombatInteractableUsed { interactable } => format!("Used {interactable}"),
        GameEvent::CombatOpponentDisabledTarget { target } => {
            format!("The opponent disabled {target}")
        }
        GameEvent::CombatSummonCalled { summon, .. } => format!("Called {summon}"),
        GameEvent::CombatSummonExpired { summon } => format!("{summon} expired"),
        GameEvent::CombatSummonDismissed { summon } => format!("Dismissed {summon}"),
        GameEvent::CombatSummonInteraction {
            summon,
            interactable,
        } => {
            format!("{summon} used {interactable}")
        }
        GameEvent::CombatThreatAdvanced { threat, step } => {
            format!("{threat} advanced to step {step}")
        }
        GameEvent::CombatObjectiveCompleted { objective } => {
            format!("Objective completed: {objective}")
        }
        GameEvent::CombatMoved {
            actor,
            previous_distance_feet,
            current_distance_feet,
            movement_spent_feet,
        } => combat_movement_event_line(
            *actor,
            *previous_distance_feet,
            *current_distance_feet,
            *movement_spent_feet,
        ),
        GameEvent::CombatSunlightDamageApplied { amount, .. } => {
            format!("Direct sunlight deals {amount} damage to the player")
        }
        GameEvent::CombatDamageApplied { target, amount, .. } if *target == CombatTarget::Enemy => {
            format!("Enemy took {amount} damage")
        }
        GameEvent::CombatDamageApplied {
            target,
            amount,
            remaining_hp,
            ..
        } => format!(
            "{} took {} damage ({} HP left)",
            match target {
                CombatTarget::Player => "Player".to_owned(),
                CombatTarget::Enemy => "Enemy".to_owned(),
                CombatTarget::AdditionalOpponent(id) => format!("Opponent {}", id.0),
                CombatTarget::Ally(id) => format!("Ally {}", id.0),
            },
            amount,
            remaining_hp
        ),
        GameEvent::CombatItemConsumed => "Healing item consumed".to_owned(),
        GameEvent::CombatSpellSlotSpent { level } => format!("Level {level} slot spent"),
        GameEvent::CombatPlayerHealed { hp } => format!("Player healed to {hp} HP"),
        GameEvent::CombatHitPointsSensed { hit_points } => {
            format!("Hit point reading: {hit_points} HP")
        }
        GameEvent::MagicalAdrenalineUsed { .. } => magical_adrenaline_event_line(event),
        GameEvent::ClassHealingUsed {
            feature_title,
            previous_hp,
            current_hp,
            roll,
            tactical_shift_movement_feet,
            ..
        } => {
            let healing = format!(
                "{feature_title} healed {} HP ({})",
                current_hp.saturating_sub(*previous_hp),
                roll.summary()
            );
            if *tactical_shift_movement_feet > 0 {
                format!(
                    "{healing}; Tactical Shift grants up to {tactical_shift_movement_feet} feet of extra movement"
                )
            } else {
                healing
            }
        }
        GameEvent::CombatEscapeResolved { total, dc, success } => format!(
            "Escape {} vs DC {} ({})",
            total,
            dc,
            if *success { "success" } else { "failure" }
        ),
        GameEvent::CombatGrappleResolved {
            player_total,
            opponent_total,
            success,
            ..
        } => format!(
            "Grapple contest {player_total} vs {opponent_total} ({})",
            if *success { "success" } else { "failure" }
        ),
        GameEvent::CombatDisarmResolved {
            object,
            player_total,
            opponent_total,
            success,
            ..
        } => format!(
            "Disarm {} vs {}: {} ({})",
            player_total,
            opponent_total,
            object.title,
            if *success { "dropped" } else { "kept" }
        ),
        GameEvent::GrappleEscapeContestResolved {
            opponent_check,
            player_check,
            success,
            ..
        } => format!(
            "Grapple escape {} vs {} ({})",
            opponent_check.total,
            player_check.total,
            if *success { "success" } else { "failure" }
        ),
        GameEvent::SustainedSpellActionResolved {
            save, dc, success, ..
        } => format!(
            "Sustained spell save {} vs DC {dc} ({})",
            save.total,
            if *success {
                "half damage"
            } else {
                "full damage"
            }
        ),
        GameEvent::CombatConditionEscapeResolved {
            check, dc, success, ..
        } => format!(
            "Opponent escape check {} vs DC {dc} ({})",
            check.total,
            if *success {
                "broke free"
            } else {
                "still restrained"
            }
        ),
        GameEvent::CombatConditionRemovedByAction {
            target,
            condition_title,
            ..
        } => match target {
            CombatTarget::Enemy => format!("Opponent spent its action to remove {condition_title}"),
            CombatTarget::Player => format!("You spent your action to remove {condition_title}"),
            CombatTarget::AdditionalOpponent(id) => format!(
                "Opponent {} spent its action to remove {condition_title}",
                id.0
            ),
            CombatTarget::Ally(id) => format!("Ally {} removed {condition_title}", id.0),
        },
        GameEvent::CombatEnded { outcome, .. } => format!(
            "Duel ended: {}",
            match outcome {
                CombatOutcome::Victory => "victory",
                CombatOutcome::Escaped => "escaped",
                CombatOutcome::Defeat => "defeat",
                CombatOutcome::OpponentEscaped => "opponent escaped",
            }
        ),
        _ => String::new(),
    }
}

pub(in crate::ui) fn combat_reaction_event_line(
    pending: &storyforge_core::PendingEnemyAttack,
) -> String {
    let attacker = pending
        .attacker_opponent
        .map_or_else(|| "Opponent".to_owned(), |id| format!("Opponent {}", id.0));
    format!(
        "Incoming hit from {attacker} paused: {} vs AC {}. Reaction available.",
        pending.roll.total, pending.target_ac
    )
}
