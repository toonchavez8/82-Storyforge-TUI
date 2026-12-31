//! Cipher-specific Heroic Inspiration planning and replay.

use super::{
    ChaCha8Rng, CharacterResource, ContentId, DiceRoll, GameEvent, GameState, RulesetCatalog,
    RuntimeRules, apply_events_with_magic_rules_and_shop_locations, available_resource,
    rejected_command, reroll_die, rng_from_state, roll_dice,
};
pub(in crate::engine) fn cipher_preview(
    state: &GameState,
    catalog: &RulesetCatalog,
    cipher: &ContentId,
    rng: &mut ChaCha8Rng,
) -> Option<(DiceRoll, i16)> {
    available_resource(state, catalog)?;
    let (request, difficulty) = crate::cipher::decipher_request(state, catalog, cipher).ok()?;
    Some((roll_dice(rng, &request)?, difficulty))
}

pub(in crate::engine) fn plan_cipher(
    state: &GameState,
    catalog: &RulesetCatalog,
    cipher: &ContentId,
    die_index: usize,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let Some((resource, previous_resource)) = available_resource(state, catalog) else {
        return rejected_command("Heroic Inspiration is unavailable".into());
    };
    let mut candidate = rng.clone();
    let Some((mut roll, difficulty)) = cipher_preview(state, catalog, cipher, &mut candidate)
    else {
        return rejected_command("this cipher check is unavailable".into());
    };
    if die_index >= roll.dice.len() {
        return rejected_command("that die is unavailable for Heroic Inspiration".into());
    }
    let Some(replacement) = reroll_die(&mut roll, die_index, &mut candidate) else {
        return rejected_command("the inspiration die could not be rolled".into());
    };
    let success = roll.total >= difficulty;
    *rng = candidate;
    vec![
        GameEvent::CipherHeroicInspirationChosen {
            cipher: cipher.clone(),
            die_index,
            resource,
            previous_resource,
            current_resource: CharacterResource {
                current: 0,
                maximum: 1,
            },
        },
        GameEvent::DiceRolled {
            roll: Box::new(replacement),
        },
        GameEvent::CipherDeciphered {
            cipher: cipher.clone(),
            roll: Box::new(roll),
            foresight_index: None,
            success,
        },
    ]
}

pub(in crate::engine) fn replay_cipher(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    rules: &RuntimeRules<'_>,
) -> Option<usize> {
    let GameEvent::CipherHeroicInspirationChosen {
        cipher,
        die_index,
        resource,
        current_resource,
        ..
    } = events.get(index)?
    else {
        return None;
    };
    let expected = plan_cipher(
        state,
        rules.ruleset,
        cipher,
        *die_index,
        &mut rng_from_state(state),
    );
    let end = index.checked_add(expected.len())?;
    if expected.len() != 3 || events.get(index..end) != Some(expected.as_slice()) {
        return None;
    }
    let [
        _,
        replacement,
        GameEvent::CipherDeciphered { roll, success, .. },
    ] = expected.as_slice()
    else {
        return None;
    };
    let mut projected = state.clone();
    projected
        .character
        .as_mut()?
        .resources
        .insert(resource.clone(), *current_resource);
    apply_events_with_magic_rules_and_shop_locations(
        &mut projected,
        std::slice::from_ref(replacement),
        rules.inventory,
        rules.loot,
        rules.ruleset,
        rules.magic,
        rules.shop_locations,
        rules.quests,
        &rules.social.regions,
    );
    projected.rng_counter = projected
        .rng_counter
        .saturating_add(u64::try_from(roll.dice.len()).ok()?);
    if *success {
        projected
            .discovered_ciphers
            .get_mut(cipher)?
            .grant(crate::CipherAccess::IntelligenceCheck);
    }
    *state = projected;
    Some(expected.len())
}
