//! Route setup and cipher commands.

use super::{
    ChaCha8Rng, CommandRoute, GameCommand, GameEvent, GameState, RuntimeRules, foresight_combat,
    foresight_pool_size, heroic_inspiration, plan_cipher_spell_cast, rejected_command,
    resolve_metamorph_magic,
};

// Each route receives only commands selected by the parent dispatcher.
pub(super) fn route(
    state: &GameState,
    command: &GameCommand,
    runtime_rules: &RuntimeRules<'_>,
    rng: &mut ChaCha8Rng,
) -> CommandRoute {
    CommandRoute::Continue(match command {
        GameCommand::HeadmasterAction(_) => {
            unreachable!("Headmaster actions are resolved before routing")
        }
        GameCommand::Campaign(command) => match runtime_rules.campaign.plan(state, command) {
            Ok(events) => events,
            Err(reason) => rejected_command(reason),
        },
        GameCommand::DecipherCipher { cipher }
        | GameCommand::DecipherCipherWithForesight { cipher, .. } => {
            let (request, difficulty) =
                match crate::cipher::decipher_request(state, runtime_rules.ruleset, cipher) {
                    Ok(check) => check,
                    Err(reason) => return CommandRoute::Exit(rejected_command(reason)),
                };
            let foresight_index = match command {
                GameCommand::DecipherCipherWithForesight { roll_index, .. } => Some(*roll_index),
                _ => None,
            };
            let foresight = if let Some(index) = foresight_index {
                if foresight_pool_size(state, runtime_rules.ruleset).is_none() {
                    return CommandRoute::Exit(rejected_command(
                        "Foresight is unavailable for this cipher".into(),
                    ));
                }
                let Some(value) = state
                    .foresight_rolls
                    .get(index)
                    .copied()
                    .filter(|v| (1..=20).contains(v))
                else {
                    return CommandRoute::Exit(rejected_command(
                        "that Foresight roll is unavailable".into(),
                    ));
                };
                Some((index, value))
            } else {
                None
            };
            let mut candidate_rng = rng.clone();
            let Some((roll, _)) =
                foresight_combat::roll_check(&mut candidate_rng, &request, foresight)
            else {
                return CommandRoute::Exit(rejected_command(
                    "the cipher check could not be rolled".into(),
                ));
            };
            *rng = candidate_rng;
            vec![GameEvent::CipherDeciphered {
                cipher: cipher.clone(),
                success: roll.total >= difficulty,
                roll: Box::new(roll),
                foresight_index,
            }]
        }
        GameCommand::DecipherCipherWithHeroicInspiration { cipher, die_index } => {
            heroic_inspiration::plan_cipher(state, runtime_rules.ruleset, cipher, *die_index, rng)
        }
        GameCommand::DecipherCipherWithSpell { cipher, slot_level } => {
            match plan_cipher_spell_cast(
                state,
                runtime_rules.ruleset,
                runtime_rules.magic,
                cipher,
                *slot_level,
            ) {
                Ok(event) => vec![event],
                Err(reason) => rejected_command(reason),
            }
        }
        GameCommand::WriteCipher { title, plaintext } => {
            match crate::cipher::plan_write_cipher(state, runtime_rules.ruleset, title, plaintext) {
                Ok(cipher) => vec![GameEvent::CipherWritten {
                    cipher: Box::new(cipher),
                }],
                Err(reason) => rejected_command(reason),
            }
        }
        GameCommand::UseMetamorphMagic { change } => {
            let mut candidate_rng = rng.clone();
            let events =
                resolve_metamorph_magic(state, runtime_rules.ruleset, change, &mut candidate_rng);
            if !matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
                *rng = candidate_rng;
            }
            events
        }
        GameCommand::DescribeConditionAppearance {
            condition,
            description,
        } => {
            match crate::appearance::describe(state, runtime_rules.ruleset, condition, description)
            {
                Ok(event) => vec![event],
                Err(reason) => rejected_command(reason),
            }
        }
        _ => unreachable!("command routed to the wrong handler"),
    })
}
