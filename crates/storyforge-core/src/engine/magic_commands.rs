//! Plan cipher casting and resolve configured magic commands.

use super::{
    ContentId, GameEvent, GameState, MagicCommand, MagicRules, RulesetCatalog, magic_rejection,
    magic_rules_for_state, rejected_command, resolve_prior_incantato_history,
    scene_flag_spell_updates, spell_cast_resolution_from_magic_events, validate_casting_components,
    validate_magic_command_free_cast, validate_metamagic_resources,
};

pub(super) fn plan_cipher_spell_cast(
    state: &GameState,
    catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    cipher: &ContentId,
    slot_level: Option<u8>,
) -> Result<GameEvent, String> {
    if state.combat.is_some()
        || state
            .world
            .as_ref()
            .is_some_and(|world| world.journey.is_some())
    {
        return Err("cipher spells are unavailable during combat or travel".into());
    }
    let found = state
        .discovered_ciphers
        .get(cipher)
        .ok_or("the cipher has not been discovered")?;
    if found.access().is_some() || !found.is_valid_for(catalog) {
        return Err("the cipher is already readable or invalid".into());
    }
    let spell = found
        .reveal_spell()
        .ok_or("this cipher has no reveal spell")?;
    let character_level = state
        .character
        .as_ref()
        .ok_or("a character is required")?
        .total_level();
    let command = MagicCommand::CastSpell {
        spell: spell.clone(),
        slot_level,
        character_level,
    };
    let events = handle_game_magic_command(state, catalog, magic_rules, &command);
    match events.as_slice() {
        [GameEvent::Magic(events)] if spell_cast_resolution_from_magic_events(events).is_some() => {
            Ok(GameEvent::CipherSpellCast {
                cipher: cipher.clone(),
                magic_events: (**events).clone(),
            })
        }
        [GameEvent::CommandRejected { reason }] => Err(reason.clone()),
        [GameEvent::Magic(events)] => match events.as_slice() {
            [crate::MagicEvent::MagicCommandRejected { reason }] => Err(reason.clone()),
            _ => Err("the reveal spell did not resolve".into()),
        },
        _ => Err("the reveal spell did not resolve".into()),
    }
}

pub(super) fn handle_game_magic_command(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    command: &MagicCommand,
) -> Vec<GameEvent> {
    if matches!(command, MagicCommand::CastRitual { .. }) {
        return rejected_command(
            "ritual spells must be cast through the time-aware ritual command".to_owned(),
        );
    }
    let Some(character) = state.character.as_ref() else {
        return vec![GameEvent::CommandRejected {
            reason: "spellcasting requires an installed ruleset-aware character".to_owned(),
        }];
    };

    let active_rules = match magic_rules_for_state(magic_rules, ruleset_catalog, state) {
        Ok(rules) => rules,
        Err(error) => {
            return vec![GameEvent::Magic(Box::new(vec![
                crate::MagicEvent::MagicCommandRejected {
                    reason: error.to_string(),
                },
            ]))];
        }
    };
    if matches!(command, MagicCommand::PrepareSpells { .. }) {
        let error = match active_rules.preparation_policy() {
            crate::SpellPreparation::Prepared { .. } => crate::MagicError::PreparationWindowClosed,
            crate::SpellPreparation::KnownSpells => crate::MagicError::PreparationNotSupported,
        };
        return vec![magic_rejection(&error)];
    }
    if let Err(reason) = validate_magic_command_free_cast(character, ruleset_catalog, command) {
        return rejected_command(reason);
    }
    let mut events = active_rules.handle(&character.spellcasting, command, &ruleset_catalog.spells);
    if matches!(
        events.as_slice(),
        [crate::MagicEvent::MagicCommandRejected { .. }]
    ) {
        return vec![GameEvent::Magic(Box::new(events))];
    }
    if let Err(reason) = resolve_prior_incantato_history(&mut events, state, ruleset_catalog) {
        return rejected_command(reason);
    }

    if let Some(resolution) = events.iter().find_map(|event| match event {
        crate::MagicEvent::SpellCastResolved { resolution } => Some(resolution),
        _ => None,
    }) {
        if let Err(reason) = validate_casting_components(state, ruleset_catalog, resolution) {
            return rejected_command(reason);
        }
        if let Err(reason) = validate_metamagic_resources(character, ruleset_catalog, resolution) {
            return rejected_command(reason);
        }
        if state.combat.is_some() {
            return vec![magic_rejection(&crate::MagicError::CombatEncounterActive)];
        }
        if let Err(error) = scene_flag_spell_updates(&state.flags, resolution) {
            return vec![magic_rejection(&error)];
        }
    }

    vec![GameEvent::Magic(Box::new(events))]
}
