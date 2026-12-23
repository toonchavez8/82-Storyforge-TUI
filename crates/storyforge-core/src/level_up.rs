//! Transactional level-up planning and replay.

use std::collections::BTreeSet;

use rand_chacha::ChaCha8Rng;

use crate::{
    CharacterAggregate, CharacterChoiceKind, CharacterResource, CharacterSpellcasting,
    ClassMagicProfile, ClassMagicProgression, ContentId, DiceGroup, DiceRoll, DiceRollRequest,
    GameEvent, GameState, LevelUpChoiceGrant, LevelUpSelection, LevelUpSpellReplacement,
    MagicCommand, MagicEvent, MagicRules, PlayerCharacter, RulesetCatalog, SpellDefinition,
    SpellSlotState, apply_option, derive_character, derive_character_with_equipment,
    eligible_bonus_spells, roll_dice,
};

mod character;
mod features;
mod planning;
mod spells;
mod validation;

use character::{apply_level_up_hit_points, project_legacy_level_up, roll_level_up_hit_die};
use features::{
    apply_level_up_feature_choices, apply_level_up_resources, validate_feature_choice_selection,
    validate_metamagic_selection,
};
use planning::plan_level_up;
use spells::{
    apply_eligible_bonus_spell_grants, apply_level_up_spells, count_known_spells, find_spell,
};
use validation::validate_level_up_context;

struct LevelUpPlan {
    previous_level: u8,
    current_level: u8,
    magic_events: Vec<MagicEvent>,
    hit_point_roll: Option<DiceRoll>,
    character: CharacterAggregate,
    player_character: Option<PlayerCharacter>,
}

struct ValidatedLevelUp<'a> {
    character: &'a CharacterAggregate,
    profile: &'a ClassMagicProfile,
    previous_level: u8,
    current_level: u8,
    new_class: bool,
    maximum_spell_level: u8,
    feature_grants: &'a [ContentId],
    feature_choices: &'a [LevelUpChoiceGrant],
}

impl RulesetCatalog {
    /// Builds a candidate character with the first level and multiclass grants.
    ///
    /// # Errors
    ///
    /// Returns an error for missing entry data, unmet prerequisites, unsupported
    /// combined spellcasting, or invalid grants. The original character is unchanged.
    pub fn prepare_multiclass_entry(
        &self,
        character: &CharacterAggregate,
        class_id: &ContentId,
    ) -> Result<CharacterAggregate, String> {
        if character.classes.is_empty() {
            return Err("multiclass entry requires an existing class".to_owned());
        }
        if character
            .classes
            .iter()
            .any(|class| &class.class_id == class_id)
        {
            return Err("the character already has this class".to_owned());
        }
        let capabilities = self
            .runtime_capabilities
            .as_ref()
            .ok_or_else(|| "the ruleset has no runtime capabilities".to_owned())?;
        let class = self
            .classes
            .iter()
            .find(|class| &class.id == class_id)
            .ok_or_else(|| format!("class `{class_id}` is missing"))?;
        let entry = self
            .multiclass_entries
            .iter()
            .find(|entry| &entry.class_id == class_id)
            .ok_or_else(|| format!("class `{class_id}` has no multiclass entry grants"))?;
        let row = self
            .magic_profiles
            .iter()
            .find(|profile| &profile.class_id == class_id)
            .and_then(|profile| profile.progression_at(1))
            .ok_or_else(|| format!("class `{class_id}` has no first-level progression"))?;
        let mut candidate = character.clone();
        candidate
            .add_class_level(class, capabilities, self)
            .map_err(|error| error.to_string())?;
        self.magic_rules_for_character(&candidate)
            .map_err(|error| error.to_string())?;
        crate::character_model::apply_multiclass_grants(
            &mut candidate,
            class_id,
            &entry.effects,
            &row.feature_grants,
            self,
        )
        .map_err(|error| error.to_string())?;
        Ok(candidate)
    }
}

impl LevelUpPlan {
    fn event(self, selection: &LevelUpSelection) -> GameEvent {
        GameEvent::CharacterLeveledUp {
            selection: Box::new(selection.clone()),
            previous_level: self.previous_level,
            current_level: self.current_level,
            magic_events: self.magic_events,
            hit_point_roll: self.hit_point_roll.map(Box::new),
        }
    }
}

/// Produces the event for one ruleset-validated level-up.
pub(crate) fn handle_level_up(
    state: &GameState,
    ruleset: &RulesetCatalog,
    selection: &LevelUpSelection,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let mut candidate_rng = rng.clone();
    match plan_level_up(state, ruleset, selection, Some(&mut candidate_rng)) {
        Ok(plan) => {
            *rng = candidate_rng;
            vec![plan.event(selection)]
        }
        Err(reason) => vec![GameEvent::CommandRejected { reason }],
    }
}

/// Recomputes a recorded level-up before applying it to a game state.
pub(crate) fn apply_level_up_event(
    state: &mut GameState,
    event: &GameEvent,
    ruleset: &RulesetCatalog,
) -> bool {
    let GameEvent::CharacterLeveledUp {
        selection,
        previous_level,
        current_level,
        magic_events,
        hit_point_roll,
    } = event
    else {
        return false;
    };

    let mut rng = selection
        .roll_hit_points
        .then(|| crate::engine::rng_from_state(state));
    let Ok(plan) = plan_level_up(state, ruleset, selection, rng.as_mut()) else {
        return false;
    };
    if plan.previous_level != *previous_level
        || plan.current_level != *current_level
        || plan.magic_events != *magic_events
        || plan.hit_point_roll.as_ref() != hit_point_roll.as_deref()
    {
        return false;
    }

    state.character = Some(plan.character);
    state.player_character = plan.player_character;
    if hit_point_roll.is_some() {
        state.rng_counter = state.rng_counter.saturating_add(1);
    }
    true
}
