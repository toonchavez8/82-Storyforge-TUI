//! Validation and state application for authored world event families.

use super::super::super::{
    GameEvent, GameState, apply_sunlight_damage_event, can_study_creature_tracks,
    valid_hunted_tracking,
};
use super::ReplayContext;

pub(super) enum Step {
    /// No world-event handler owns the current batch entry.
    Unhandled,
    /// The world event was validated and is ready for generic event replay.
    Validated,
    /// This module applied the event directly and consumed one event.
    Applied(usize),
    /// The event matched this module, but the recorded batch was invalid.
    Invalid,
}

/// Routes world observations and living-world events in their original order.
pub(super) fn replay(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    context: &ReplayContext<'_, '_>,
) -> Step {
    match replay_observation_events(state, events, index, context) {
        Step::Unhandled => {}
        result => return result,
    }
    replay_living_world_events(state, events, index, context)
}

/// Validates observations and tracking events authorized by a scene choice.
fn replay_observation_events(
    state: &GameState,
    events: &[GameEvent],
    index: usize,
    context: &ReplayContext<'_, '_>,
) -> Step {
    let ruleset_catalog = context.ruleset_catalog;
    if let Some(event @ GameEvent::DisguiseInspected { .. }) = events.get(index) {
        return if follows_scene_choice(events, index)
            && crate::appearance::valid_disguise_inspection(state, ruleset_catalog, event)
        {
            Step::Validated
        } else {
            Step::Invalid
        };
    }
    if let Some(GameEvent::VisualObservationResolved { observation }) = events.get(index) {
        return if follows_scene_choice(events, index)
            && crate::vision::valid_observation(state, ruleset_catalog, observation)
        {
            Step::Validated
        } else {
            Step::Invalid
        };
    }
    if let Some(
        event @ (GameEvent::MagicSenseStarted { .. }
        | GameEvent::MagicAuraInspected { .. }
        | GameEvent::MagicSenseEnded),
    ) = events.get(index)
    {
        let valid = match event {
            GameEvent::MagicSenseStarted { sense } => {
                crate::magic_sense::valid_start(state, ruleset_catalog, sense)
            }
            GameEvent::MagicAuraInspected { source } => {
                state.magic_sense.as_ref().is_some_and(|sense| {
                    sense.scene == state.active_scene && sense.can_inspect(source)
                })
            }
            GameEvent::MagicSenseEnded => state.magic_sense.is_some(),
            _ => false,
        };
        return if follows_scene_choice(events, index) && valid {
            Step::Validated
        } else {
            Step::Invalid
        };
    }
    if let Some(GameEvent::HuntedCreatureTrackingStarted { tracking }) = events.get(index) {
        return if follows_scene_choice(events, index)
            && valid_hunted_tracking(state, ruleset_catalog, tracking)
        {
            Step::Validated
        } else {
            Step::Invalid
        };
    }
    if let Some(GameEvent::CreatureTracksStudied {
        tracks,
        previous_hunted,
        ..
    }) = events.get(index)
    {
        let has_following_ten_minute_clock = matches!(
            events.get(index + 1),
            Some(GameEvent::ClockAdvanced { minutes: 10 })
        );
        let same_previous_hunted =
            state.hunted_creature.as_ref().map(|entry| &entry.creature) == previous_hunted.as_ref();
        return if follows_scene_choice(events, index)
            && has_following_ten_minute_clock
            && can_study_creature_tracks(state, ruleset_catalog, tracks)
            && same_previous_hunted
        {
            Step::Validated
        } else {
            Step::Invalid
        };
    }
    Step::Unhandled
}

/// Applies aging, substance, residence, sunlight, and additional-opponent events.
fn replay_living_world_events(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    context: &ReplayContext<'_, '_>,
) -> Step {
    let ruleset_catalog = context.ruleset_catalog;
    if let Some(GameEvent::MagicalAgingResolved { effect, roll }) = events.get(index) {
        if !crate::aging::valid_event(state, ruleset_catalog, events, index) {
            return Step::Invalid;
        }
        crate::aging::apply(state, effect, roll.as_deref());
        return Step::Applied(1);
    }
    if matches!(
        events.get(index),
        Some(GameEvent::SubstanceInteractionResolved { .. })
    ) {
        return if crate::substance::valid_event(state, ruleset_catalog, events, index) {
            Step::Applied(1)
        } else {
            Step::Invalid
        };
    }
    if let Some(GameEvent::ResidenceInvitationGranted {
        residence,
        occupant,
    }) = events.get(index)
    {
        if !follows_scene_choice(events, index)
            || !residence.is_valid_for(ruleset_catalog)
            || !residence.occupants.contains(occupant)
        {
            return Step::Invalid;
        }
        state
            .residence_invitations
            .insert(residence.id.clone(), occupant.clone());
        return Step::Applied(1);
    }
    if matches!(
        events.get(index),
        Some(GameEvent::CombatSunlightDamageApplied { .. })
    ) {
        apply_sunlight_damage_event(state, events, index, ruleset_catalog);
        return Step::Applied(1);
    }
    if let Some(GameEvent::CombatOpponentAttackResolved { attacker, .. }) = events.get(index) {
        let attacker_is_active = state.combat.as_ref().is_some_and(|combat| {
            combat
                .additional_opponents
                .iter()
                .any(|opponent| opponent.id == *attacker && opponent.hit_points > 0)
        });
        if !attacker_is_active {
            // Stop before replaying the attack's following damage event.
            return Step::Invalid;
        }
        return Step::Validated;
    }
    Step::Unhandled
}

/// Reports whether an event follows the scene choice that authorized it.
fn follows_scene_choice(events: &[GameEvent], index: usize) -> bool {
    index > 0
        && matches!(
            events.get(index - 1),
            Some(GameEvent::SceneChoiceResolved { .. })
        )
}
