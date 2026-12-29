//! Events rendering and presentation.

mod combat;
mod other;
mod spells;

use super::{
    CombatAction, CombatActor, CombatOutcome, CombatTarget, GameEvent, SpellEffectApplication,
    ability_title, class_status_title, hunted_tracking_text, is_persistent_form, magic_sense_text,
    visual_observation_text,
};

pub(super) use combat::combat_event_line;
use other::{cipher_event_line, companion_event_line, item_event_line, school_event_line};
pub(super) use spells::spell_condition_event_line;
use spells::spell_held_object_knockback_event_line;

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
        GameEvent::CreatureTracksStudied { tracks, mark_hunted, .. } => {
            creature_tracks_event_line(tracks, *mark_hunted)
        }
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
        GameEvent::TimedConditionEndedByTrigger { trigger, .. } => {
            timed_condition_end_line(*trigger)
        }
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

fn timed_condition_end_line(trigger: storyforge_core::TimedConditionEndTrigger) -> String {
    let cause = match trigger {
        storyforge_core::TimedConditionEndTrigger::Attacked => "you were attacked",
        storyforge_core::TimedConditionEndTrigger::SpellHarm => "you were harmed by a spell",
        storyforge_core::TimedConditionEndTrigger::WitnessedAllyHarmed => {
            "an encounter ally was harmed"
        }
    };
    format!("Draught of Peace indifference ended: {cause}.")
}

fn creature_tracks_event_line(
    tracks: &storyforge_core::CreatureTracks,
    mark_hunted: bool,
) -> String {
    format!(
        "Tracks identified: {} ({:?}, {:?}, {} ft). {}",
        tracks.name,
        tracks.kind,
        tracks.size,
        tracks.speed_feet,
        if mark_hunted {
            "Marked Hunted."
        } else {
            "Hunted mark cleared."
        }
    )
}
