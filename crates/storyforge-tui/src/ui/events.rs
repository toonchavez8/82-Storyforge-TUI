//! Events rendering and presentation.

use super::{
    CombatAction, CombatActor, CombatOutcome, CombatTarget, GameEvent, SpellEffectApplication,
    ability_title, class_status_title, hunted_tracking_text, is_persistent_form, magic_sense_text,
    visual_observation_text,
};

/// Converts a core event into a short player-facing log entry.
pub(crate) fn game_event_line(
    event: &GameEvent,
    condition_definitions: &[storyforge_core::ConditionDefinition],
) -> String {
    match event {
        GameEvent::DisguiseInspected {
            name,
            dc,
            roll,
            recognized,
            ..
        } => {
            format!(
                "{name} inspects your disguise. Investigation {} against DC {dc}. {}",
                roll.total,
                if *recognized {
                    "Disguise recognized."
                } else {
                    "Disguise goes unrecognized."
                }
            )
        }
        GameEvent::MagicalAgingResolved { effect, roll } => {
            magical_aging_text(effect, roll.as_deref())
        }
        GameEvent::SubstanceInteractionResolved {
            interaction,
            reaction,
            ..
        } => substance_interaction_text(*interaction, *reaction).into(),
        GameEvent::ResidenceInvitationGranted { .. } => {
            "An occupant invited you into the residence.".into()
        }
        GameEvent::VisualObservationResolved { observation } => {
            visual_observation_text(observation)
        }
        GameEvent::MagicSenseStarted { sense } => magic_sense_text(sense),
        GameEvent::MagicAuraInspected { source } => format!("Magic aura inspected: {source}"),
        GameEvent::MagicSenseEnded => "Magic sense ended.".into(),
        _ => game_event_line_inner(event, condition_definitions),
    }
}

pub(crate) fn magical_aging_text(
    effect: &storyforge_core::MagicalAging,
    roll: Option<&storyforge_core::DiceRoll>,
) -> String {
    roll.map_or_else(
        || "Your age remains unchanged.".into(),
        |roll| {
            format!(
                "Magical aging adds {} years for {} minutes. {}",
                roll.total,
                effect.minutes,
                roll.summary()
            )
        },
    )
}

pub(crate) fn substance_interaction_text(
    interaction: storyforge_core::SubstanceInteraction,
    reaction: storyforge_core::SubstanceReaction,
) -> &'static str {
    use storyforge_core::{SubstanceInteraction, SubstanceReaction};
    match (interaction, reaction) {
        (_, SubstanceReaction::Repelled) => "The smell repels you.",
        (SubstanceInteraction::Touch, SubstanceReaction::IntensePain) => {
            "Touching it causes intense pain."
        }
        (SubstanceInteraction::Eat, SubstanceReaction::IntensePain) => {
            "Eating it causes intense pain."
        }
        (SubstanceInteraction::Smell, SubstanceReaction::IntensePain) => "It causes intense pain.",
        (SubstanceInteraction::Smell, SubstanceReaction::Unaffected) => "You smell it.",
        (SubstanceInteraction::Touch, SubstanceReaction::Unaffected) => "You touch it.",
        (SubstanceInteraction::Eat, SubstanceReaction::Unaffected) => "You eat it.",
    }
}

pub(super) fn game_event_line_inner(
    event: &GameEvent,
    condition_definitions: &[storyforge_core::ConditionDefinition],
) -> String {
    match event {
        GameEvent::ForesightCombatRollUsed { roll, .. } => format!("Foresight roll: {}", roll.total),
        GameEvent::ForesightSpellRollUsed { roll, .. } => format!("Foresight spell roll: {}", roll.total),
        GameEvent::ForesightAdjustedSpellCastChosen { .. }
        | GameEvent::ForesightSpellCastChosen { .. }
        | GameEvent::ForesightCombatActionChosen { .. }
        | GameEvent::ForesightOpponentCheckChosen { .. } => String::new(),
        GameEvent::ForesightRefreshed { rolls } => format!("Foresight recorded: {rolls:?}"),
        GameEvent::ForesightRollUsed { value, .. } => format!("Foresight used: {value}"),
        GameEvent::Companion(event) => companion_event_line(event),
        GameEvent::SceneChoiceResolved { choice_id } => format!("Choice: {choice_id}"),
        GameEvent::HuntedCreatureTrackingStarted { tracking } => hunted_tracking_text(tracking),
        GameEvent::CreatureTracksStudied { tracks, mark_hunted, .. } => format!(
            "Tracks identified: {} ({:?}, {:?}, {} ft). {}",
            tracks.name, tracks.kind, tracks.size, tracks.speed_feet,
            if *mark_hunted { "Marked Hunted." } else { "Hunted mark cleared." }
        ),
        GameEvent::CipherDiscovered { .. }
        | GameEvent::CipherAccessGranted { .. }
        | GameEvent::CipherSpellCast { .. }
        | GameEvent::CipherDeciphered { .. }
        | GameEvent::CipherWritten { .. } => cipher_event_line(event),
        GameEvent::ExperienceAwarded(award) => format!(
            "Gained {} XP ({} total)",
            award.current.saturating_sub(award.previous),
            award.current
        ),
        GameEvent::FlagChanged { key, value } => format!("Flag {key} = {value}"),
        GameEvent::PassiveAbilityCheckResolved(result) => format!(
            "Passive {} check: {} vs DC {} ({})",
            ability_title(result.ability),
            result.total,
            result.dc,
            if result.success { "success" } else { "failure" }
        ),
        GameEvent::AbilityCheckRolled {
            ability,
            total,
            dc,
            success,
            ..
        } => format!(
            "{} check: {} vs DC {} ({})",
            ability_title(*ability),
            total,
            dc,
            if *success { "success" } else { "failure" }
        ),
        GameEvent::StealthOpeningResolved { approach_total, detection_total, outcome } => {
            format!("Stealth: {approach_total} vs detection {detection_total} ({outcome:?})")
        }
        GameEvent::SceneEntered { to, .. } => format!("Entered {to}"),
        GameEvent::QuestSchool(event) => school_event_line(event),
        GameEvent::TargetedSpellCast(cast) => {
            spell_held_object_knockback_event_line(&cast.applications)
                .or_else(|| spell_condition_event_line(&cast.applications, condition_definitions))
                .unwrap_or_default()
        }
        GameEvent::CombatHostileSpellCast(cast) => cast
            .applications
            .iter()
            .find_map(|application| match application {
                SpellEffectApplication::SpellAttackWardPrevented {
                    spell_level,
                    proficiency_bonus,
                    ..
                } => Some((*spell_level, *proficiency_bonus)),
                _ => None,
            })
            .map_or_else(
                || {
                    cast.casting_save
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
                        )
                },
                |(spell_level, proficiency_bonus)| {
                    format!(
                        "Spell ward stopped opponent's {} (level {}; threshold {})",
                        cast.action.spell,
                        spell_level,
                        proficiency_bonus / 2
                    )
                },
            ),
        GameEvent::CombatHostileSpellDeflected(deflection) => {
            format!("Deflected {}", deflection.action.spell)
        }
        GameEvent::Item(item) => item_event_line(item),
        _ => combat_event_line(event),
    }
}

pub(super) fn item_event_line(event: &storyforge_core::ItemEvent) -> String {
    if let storyforge_core::ItemEvent::ItemUsed(resolution) = event {
        let gain = resolution.current_hp - resolution.previous_hp.max(0);
        format!("Used {} (+{gain} HP)", resolution.title)
    } else if let storyforge_core::ItemEvent::ItemStabilized(resolution) = event {
        format!("Used {} to stabilize a creature", resolution.title)
    } else if let storyforge_core::ItemEvent::ItemTimedConditionApplied(resolution) = event {
        if resolution.no_effect {
            format!("Used {}. It had no effect.", resolution.title)
        } else if resolution.removed.is_empty() {
            format!("Used {} ({})", resolution.title, resolution.condition_title)
        } else {
            format!(
                "Used {} and removed {} conditions",
                resolution.title,
                resolution.removed.len()
            )
        }
    } else if let storyforge_core::ItemEvent::ItemConditionRemoved(resolution) = event {
        format!("Used {} to remove a magical condition", resolution.title)
    } else {
        String::new()
    }
}

pub(super) fn companion_event_line(event: &storyforge_core::CompanionEvent) -> String {
    let storyforge_core::CompanionEvent::TurnResolved(turn) = event else {
        return String::new();
    };
    match turn.action {
        storyforge_core::CompanionAction::Strike => {
            let label = if matches!(
                turn.command.as_ref(),
                storyforge_core::CompanionCommand::WithForesight { .. }
            ) {
                "Foresight companion strike"
            } else {
                "Companion strike"
            };
            match (&turn.attack, turn.target_ac) {
                (Some(roll), Some(ac)) => format!("{label}: {} vs AC {ac}", roll.total),
                _ => String::new(),
            }
        }
        storyforge_core::CompanionAction::Aid => {
            format!(
                "Companion aid: {} HP restored",
                turn.current_hp - turn.previous_hp
            )
        }
        storyforge_core::CompanionAction::MoveToward => {
            "Companion moved toward the opponent".into()
        }
        storyforge_core::CompanionAction::MoveToObjective => {
            "Companion moved toward the objective".into()
        }
        storyforge_core::CompanionAction::Interact(index) => {
            format!(
                "Companion used battlefield interaction {}",
                u32::from(index) + 1
            )
        }
    }
}

pub(super) fn school_event_line(event: &storyforge_core::QuestSchoolEvent) -> String {
    match event {
        storyforge_core::QuestSchoolEvent::ClassChanged {
            session,
            current,
            training,
            ..
        } => {
            let learned = training
                .iter()
                .filter_map(|change| change.learned_feature.as_ref())
                .fold(String::new(), |mut text, feature| {
                    text.push_str(" Learned ");
                    text.push_str(feature.as_str());
                    text.push('.');
                    text
                });
            format!(
                "Class {session}: {}{learned}",
                class_status_title(current.status)
            )
        }
        storyforge_core::QuestSchoolEvent::ProgressChanged { .. } => String::new(),
    }
}

pub(super) fn cipher_event_line(event: &GameEvent) -> String {
    match event {
        GameEvent::CipherDiscovered { cipher } => format!("Discovered cipher: {}", cipher.title),
        GameEvent::CipherAccessGranted { cipher, method } => {
            format!("Cipher {cipher} deciphered ({method:?})")
        }
        GameEvent::CipherSpellCast { cipher, .. } => format!("Spell revealed cipher: {cipher}"),
        GameEvent::CipherDeciphered { roll, success, .. } => format!(
            "Cipher check: {} ({})",
            roll.total,
            if *success { "success" } else { "failure" }
        ),
        GameEvent::CipherWritten { cipher } => format!("Wrote cipher: {}", cipher.title),
        _ => String::new(),
    }
}

pub(super) fn spell_condition_event_line(
    applications: &[SpellEffectApplication],
    condition_definitions: &[storyforge_core::ConditionDefinition],
) -> Option<String> {
    for application in applications {
        match application {
            SpellEffectApplication::ConditionsChanged {
                target,
                condition,
                previous,
                current,
                temporary_exhaustion,
                ..
            } => {
                let Some(active) = current
                    .iter()
                    .find(|active| active.target == *target && active.condition == *condition)
                else {
                    continue;
                };
                let previous_rounds = previous
                    .iter()
                    .find(|active| active.target == *target && active.condition == *condition)
                    .map(|active| active.rounds_remaining);
                if active.rounds_remaining == 0 || previous_rounds == Some(active.rounds_remaining)
                {
                    continue;
                }
                let definition = condition_definitions
                    .iter()
                    .find(|definition| definition.id == *condition);
                let title =
                    definition.map_or(condition.as_str(), |definition| definition.title.as_str());
                let target = match target {
                    CombatTarget::Player => "You",
                    CombatTarget::Enemy => "Opponent",
                };
                if is_persistent_form(definition) {
                    return Some(format!("{target} gained {title} (until restored)"));
                }
                let unit = if active.rounds_remaining == 1 {
                    "round"
                } else {
                    "rounds"
                };
                let exhaustion = temporary_exhaustion
                    .as_ref()
                    .map_or_else(String::new, |temporary| {
                        format!("; exhaustion at least {}", temporary.imposed_levels)
                    });
                return Some(format!(
                    "{target} gained {title} ({} {unit}{exhaustion})",
                    active.rounds_remaining,
                ));
            }
            SpellEffectApplication::RangedSpellAttack { on_hit, .. }
            | SpellEffectApplication::SavingThrow {
                effects: on_hit, ..
            }
            | SpellEffectApplication::SavingThrowAutomaticallySucceeded {
                effects: on_hit, ..
            } => {
                if let Some(line) = spell_condition_event_line(on_hit, condition_definitions) {
                    return Some(line);
                }
            }
            SpellEffectApplication::Area { targets, .. } => {
                for target in targets {
                    if let Some(line) =
                        spell_condition_event_line(&target.effects, condition_definitions)
                    {
                        return Some(line);
                    }
                }
            }
            SpellEffectApplication::HitPointBudgetArea { targets, .. } => {
                for target in targets {
                    if let Some(application) = target.condition_application.as_deref()
                        && let Some(line) = spell_condition_event_line(
                            std::slice::from_ref(application),
                            condition_definitions,
                        )
                    {
                        return Some(line);
                    }
                }
            }
            _ => {}
        }
    }
    None
}

pub(super) fn spell_held_object_knockback_event_line(
    applications: &[SpellEffectApplication],
) -> Option<String> {
    for application in applications {
        match application {
            SpellEffectApplication::PullResolved { pulled_feet, .. } => {
                return Some(format!(
                    "Carpe Retractum pulled the caster and target {pulled_feet} ft closer."
                ));
            }
            SpellEffectApplication::ContestedKnockbackResolved {
                caster_check,
                target_check,
                success,
                pushed_feet,
                ..
            } => {
                return Some(if *success {
                    format!(
                        "Depulso pushed the opponent {pushed_feet} ft ({} vs. {}).",
                        caster_check.total, target_check.total
                    )
                } else {
                    format!(
                        "Depulso failed; the opponent stayed in place ({} vs. {}).",
                        caster_check.total, target_check.total
                    )
                });
            }
            SpellEffectApplication::HeldObjectKnockbackResolved {
                object,
                caster_check,
                holder_check,
                success,
                distance_feet,
                ..
            } => {
                return Some(if *success {
                    format!(
                        "Depulso threw {} {distance_feet} ft away ({} vs. {}).",
                        object.title, caster_check.total, holder_check.total
                    )
                } else {
                    format!(
                        "Depulso failed; {} remained held ({} vs. {}).",
                        object.title, caster_check.total, holder_check.total
                    )
                });
            }
            SpellEffectApplication::RangedSpellAttack { on_hit, .. }
            | SpellEffectApplication::SavingThrow {
                effects: on_hit, ..
            }
            | SpellEffectApplication::SavingThrowAutomaticallySucceeded {
                effects: on_hit, ..
            } => {
                if let Some(line) = spell_held_object_knockback_event_line(on_hit) {
                    return Some(line);
                }
            }
            SpellEffectApplication::Area { targets, .. } => {
                for target in targets {
                    if let Some(line) = spell_held_object_knockback_event_line(&target.effects) {
                        return Some(line);
                    }
                }
            }
            _ => {}
        }
    }
    None
}

pub(super) fn combat_action_event_label(action: CombatAction) -> &'static str {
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
        CombatAction::WeaponStrikeWithOffhand => "Attempted two-weapon fighting",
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

pub(super) fn dedication_event_label(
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

pub(super) fn combat_movement_event_line(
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
pub(super) fn combat_event_line(event: &GameEvent) -> String {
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
        GameEvent::CombatOffhandAttackStarted => {
            "Spent a bonus action on the offhand attack".to_owned()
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
        GameEvent::CombatReactionOffered { pending } => combat_reaction_event_line(pending),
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
                CombatTarget::Player => "Player",
                CombatTarget::Enemy => "Enemy",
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
            ..
        } => format!(
            "{feature_title} healed {} HP ({})",
            current_hp.saturating_sub(*previous_hp),
            roll.summary()
        ),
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

pub(super) fn combat_reaction_event_line(pending: &storyforge_core::PendingEnemyAttack) -> String {
    format!(
        "Incoming hit paused: {} vs AC {}. Reaction available.",
        pending.roll.total, pending.target_ac
    )
}

pub(super) fn magical_adrenaline_event_line(event: &GameEvent) -> String {
    let GameEvent::MagicalAdrenalineUsed {
        previous_hp,
        current_hp,
        roll,
        current_hit_dice,
        current_uses,
        ..
    } = event
    else {
        return String::new();
    };
    format!(
        "Magical Adrenaline healed {} HP ({}, {} Hit Dice and {} uses remain)",
        current_hp.saturating_sub(*previous_hp),
        roll.summary(),
        current_hit_dice.current,
        current_uses.current
    )
}
