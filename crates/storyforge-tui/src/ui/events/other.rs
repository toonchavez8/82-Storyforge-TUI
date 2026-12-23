//! Render item, companion, school, cipher, and resource events.

use super::{GameEvent, class_status_title};

pub(in crate::ui) fn item_event_line(event: &storyforge_core::ItemEvent) -> String {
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

pub(in crate::ui) fn companion_event_line(event: &storyforge_core::CompanionEvent) -> String {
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

pub(in crate::ui) fn school_event_line(event: &storyforge_core::QuestSchoolEvent) -> String {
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

pub(in crate::ui) fn cipher_event_line(event: &GameEvent) -> String {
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

pub(in crate::ui) fn magical_adrenaline_event_line(event: &GameEvent) -> String {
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
