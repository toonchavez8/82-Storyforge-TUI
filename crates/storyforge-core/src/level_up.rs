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

#[expect(
    clippy::too_many_lines,
    reason = "level-up validation checks progression rows and choices against one consistent before-and-after state"
)]
fn validate_level_up_context<'a>(
    state: &'a GameState,
    ruleset: &'a RulesetCatalog,
    selection: &LevelUpSelection,
) -> Result<ValidatedLevelUp<'a>, String> {
    let Some(current_character) = state.character.as_ref() else {
        return Err("level-up requires an installed ruleset-aware character".to_owned());
    };
    let current_class = current_character
        .classes
        .iter()
        .find(|class| class.class_id == selection.class_id);
    let new_class = current_class.is_none();
    if new_class {
        ruleset.prepare_multiclass_entry(current_character, &selection.class_id)?;
    }
    ruleset
        .magic_rules_for_character(current_character)
        .map_err(|error| error.to_string())?;
    let next_total_level = current_character
        .total_level()
        .checked_add(1)
        .ok_or_else(|| "character level cannot exceed 255".to_owned())?;
    if ruleset
        .runtime_capabilities
        .as_ref()
        .is_some_and(|capabilities| next_total_level > capabilities.maximum_level)
    {
        return Err("the character has reached the ruleset's maximum level".to_owned());
    }
    let profile = ruleset
        .magic_profiles
        .iter()
        .find(|profile| profile.class_id == selection.class_id)
        .ok_or_else(|| format!("class `{}` has no magic profile", selection.class_id))?;
    if profile.class_progression.is_empty() {
        return Err(format!(
            "class `{}` has no complete level-up progression",
            selection.class_id
        ));
    }

    let previous_level = current_class.map_or(0, |class| class.level);
    let current_level = previous_level
        .checked_add(1)
        .ok_or_else(|| "class level cannot exceed 255".to_owned())?;
    let empty_row = ClassMagicProgression::default();
    let previous_row = if new_class {
        &empty_row
    } else {
        profile.progression_at(previous_level).ok_or_else(|| {
            format!(
                "class `{}` has no progression row for level {previous_level}",
                selection.class_id
            )
        })?
    };
    let current_row = profile.progression_at(current_level).ok_or_else(|| {
        format!(
            "class `{}` has no progression row for level {current_level}",
            selection.class_id
        )
    })?;
    ruleset
        .experience
        .validate_level_up(current_character.experience, next_total_level)?;

    if profile.has_spellcasting() && !new_class {
        let (known_cantrips, known_spells) =
            count_known_spells(&current_character.spellcasting, &ruleset.spells)?;
        if known_cantrips != usize::from(previous_row.cantrips_known)
            || known_spells != usize::from(previous_row.spells_known)
        {
            return Err(format!(
                "known spell counts do not match class `{}` level {previous_level}",
                selection.class_id
            ));
        }
    }

    let new_cantrip_count = usize::from(
        current_row
            .cantrips_known
            .checked_sub(previous_row.cantrips_known)
            .ok_or_else(|| "class cantrip progression cannot decrease".to_owned())?,
    );
    let new_spell_count = usize::from(
        current_row
            .spells_known
            .checked_sub(previous_row.spells_known)
            .ok_or_else(|| "class known-spell progression cannot decrease".to_owned())?,
    );
    if selection.new_cantrips.len() != new_cantrip_count {
        return Err(format!(
            "level {current_level} requires {new_cantrip_count} new cantrip(s)"
        ));
    }
    if selection.new_spells.len() != new_spell_count {
        return Err(format!(
            "level {current_level} requires {new_spell_count} new leveled spell(s)"
        ));
    }
    if selection.replacements.len() > usize::from(current_row.spell_replacements_on_level_up) {
        return Err(format!(
            "level {current_level} allows at most {} spell replacement(s)",
            current_row.spell_replacements_on_level_up
        ));
    }
    validate_level_up_choices(
        current_character,
        profile,
        ruleset,
        previous_row,
        current_row,
        selection,
    )?;

    let maximum_spell_level =
        highest_slot_spell_level(current_row).min(profile.maximum_spell_level);

    Ok(ValidatedLevelUp {
        character: current_character,
        profile,
        previous_level,
        current_level,
        new_class,
        maximum_spell_level,
        feature_grants: &current_row.feature_grants,
        feature_choices: &current_row.feature_choices,
    })
}

fn highest_slot_spell_level(row: &crate::ClassMagicProgression) -> u8 {
    row.slot_maxima
        .iter()
        .rposition(|maximum| *maximum > 0)
        .map_or(0, |index| u8::try_from(index + 1).unwrap_or_default())
}

fn validate_level_up_choices(
    character: &CharacterAggregate,
    profile: &ClassMagicProfile,
    ruleset: &RulesetCatalog,
    previous_row: &crate::ClassMagicProgression,
    current_row: &crate::ClassMagicProgression,
    selection: &LevelUpSelection,
) -> Result<(), String> {
    validate_metamagic_selection(
        character,
        profile,
        ruleset,
        previous_row.metamagic_options,
        current_row.metamagic_options,
        &selection.new_metamagic,
    )?;
    // Feature choices may use spells learned during this same level-up.
    // The spell-learning step independently validates these selections.
    let mut choice_character = character.clone();
    choice_character
        .spellcasting
        .known_spells
        .extend(selection.new_spells.iter().cloned());
    validate_feature_choice_selection(
        &choice_character,
        &profile.class_id,
        current_row.class_level,
        &current_row.feature_choices,
        &selection.new_feature_choices,
        ruleset,
    )
}

fn apply_level_up_spells(
    context: &ValidatedLevelUp<'_>,
    character: &CharacterAggregate,
    ruleset: &RulesetCatalog,
    selection: &LevelUpSelection,
) -> Result<(CharacterSpellcasting, Vec<MagicEvent>), String> {
    if !context.profile.has_spellcasting() {
        return Ok((character.spellcasting.clone(), Vec::new()));
    }
    let mut magic = ruleset
        .magic_rules_for_character(character)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "the character has no casting profile".to_owned())?;
    magic.set_learning_window_open(true);
    let mut spellcasting = character.spellcasting.clone();
    let mut magic_events = Vec::new();

    for replacement in &selection.replacements {
        validate_replacement_levels(
            context.profile,
            replacement,
            &ruleset.spells,
            context.maximum_spell_level,
        )?;
        apply_magic_command(
            &magic,
            &mut spellcasting,
            &MagicCommand::ReplaceSpell {
                previous: replacement.previous.clone(),
                replacement: replacement.replacement.clone(),
                source: selection.class_id.clone(),
            },
            &ruleset.spells,
            &mut magic_events,
        )?;
    }
    for spell in &selection.new_cantrips {
        require_spell_level(spell, 0, &ruleset.spells)?;
        apply_magic_command(
            &magic,
            &mut spellcasting,
            &MagicCommand::LearnSpell {
                spell: spell.clone(),
                source: selection.class_id.clone(),
            },
            &ruleset.spells,
            &mut magic_events,
        )?;
    }
    for spell in &selection.new_spells {
        require_spell_level_at_least_one(spell, &ruleset.spells)?;
        let definition = find_spell(spell, &ruleset.spells)?;
        if definition.level > context.maximum_spell_level {
            return Err(format!(
                "spell `{spell}` exceeds the maximum spell level {} available at class level {}",
                context.maximum_spell_level, context.current_level
            ));
        }
        apply_magic_command(
            &magic,
            &mut spellcasting,
            &MagicCommand::LearnSpell {
                spell: spell.clone(),
                source: selection.class_id.clone(),
            },
            &ruleset.spells,
            &mut magic_events,
        )?;
    }
    apply_magic_command(
        &magic,
        &mut spellcasting,
        &MagicCommand::RecalculateSlots {
            character_level: context.current_level,
        },
        &ruleset.spells,
        &mut magic_events,
    )?;
    magic.set_learning_window_open(false);

    let known = spellcasting
        .known_spells
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>();
    spellcasting
        .prepared_spells
        .retain(|spell| known.contains(spell));

    Ok((spellcasting, magic_events))
}

fn plan_level_up(
    state: &GameState,
    ruleset: &RulesetCatalog,
    selection: &LevelUpSelection,
    rng: Option<&mut ChaCha8Rng>,
) -> Result<LevelUpPlan, String> {
    let context = validate_level_up_context(state, ruleset, selection)?;
    let mut character = if context.new_class {
        ruleset.prepare_multiclass_entry(context.character, &selection.class_id)?
    } else {
        let mut character = context.character.clone();
        let class = character
            .classes
            .iter_mut()
            .find(|class| class.class_id == selection.class_id)
            .ok_or_else(|| "the selected class is missing".to_owned())?;
        class.level = context.current_level;
        character
    };
    let (spellcasting, mut magic_events) =
        apply_level_up_spells(&context, &character, ruleset, selection)?;
    character.spellcasting = spellcasting;
    if !context.new_class {
        for feature in context.feature_grants {
            character.features.insert(feature.clone());
            character
                .provenance
                .entry(feature.as_str().to_owned())
                .or_default()
                .push(selection.class_id.clone());
        }
    }
    if !selection.new_metamagic.is_empty()
        && let Some(category) = &context.profile.metamagic_category
    {
        character
            .selections
            .entry(category.clone())
            .or_default()
            .extend(selection.new_metamagic.iter().cloned());
    }
    apply_level_up_feature_choices(
        &mut character,
        context.feature_choices,
        &selection.new_feature_choices,
        ruleset,
    )?;
    apply_eligible_bonus_spell_grants(&mut character, ruleset, &mut magic_events)?;
    let spellcasting = character.spellcasting.clone();
    let hit_die = ruleset.level_up_hit_die(&selection.class_id);
    let hit_point_roll = if selection.roll_hit_points {
        let roll = roll_level_up_hit_die(hit_die, rng)?;
        let result = u8::try_from(roll.total).map_err(|_| "invalid hit die roll".to_owned())?;
        character
            .hit_point_rolls
            .entry(selection.class_id.clone())
            .or_default()
            .insert(context.current_level, result);
        Some(roll)
    } else {
        None
    };
    apply_level_up_resources(context.character, &mut character, ruleset)?;
    let mut player_character = state
        .player_character
        .as_ref()
        .map(|legacy| {
            project_legacy_level_up(
                legacy,
                context.character.total_level(),
                context.character.total_level().saturating_add(1),
                &spellcasting,
                &ruleset.spells,
            )
        })
        .transpose()?;
    if hit_die.is_some() {
        apply_level_up_hit_points(state, &mut character, player_character.as_mut(), ruleset)?;
    }

    Ok(LevelUpPlan {
        previous_level: context.previous_level,
        current_level: context.current_level,
        magic_events,
        hit_point_roll,
        character,
        player_character,
    })
}

fn roll_level_up_hit_die(
    hit_die: Option<u8>,
    rng: Option<&mut ChaCha8Rng>,
) -> Result<DiceRoll, String> {
    let sides = hit_die.ok_or_else(|| "this class does not use hit point rolls".to_owned())?;
    let rng = rng.ok_or_else(|| "level-up hit die requires a gameplay dice stream".to_owned())?;
    roll_dice(
        rng,
        &DiceRollRequest {
            label: "Level-up hit die".to_owned(),
            dice: vec![DiceGroup { count: 1, sides }],
            modifier: 0,
            mode: crate::RollMode::Normal,
            drop_lowest: 0,
            drop_highest: 0,
            d20_floor: None,
        },
    )
    .ok_or_else(|| "the level-up hit die could not be rolled".to_owned())
}

fn apply_level_up_hit_points(
    state: &GameState,
    character: &mut CharacterAggregate,
    player: Option<&mut PlayerCharacter>,
    ruleset: &RulesetCatalog,
) -> Result<(), String> {
    let previous = state
        .character
        .as_ref()
        .ok_or_else(|| "no character to level up".to_owned())?;
    let hp_id = ContentId::new("core.resource.hit_points").map_err(|error| error.to_string())?;
    let hp = |character| {
        derive_character_with_equipment(character, ruleset, &state.inventory, &state.equipment)
            .map_err(|error| error.to_string())?
            .resources
            .get(&hp_id)
            .copied()
            .ok_or_else(|| "class hit point progression requires the hit point resource".to_owned())
    };
    let previous_hp = hp(previous)?;
    let maximum = hp(character)?.maximum;
    let current = player
        .as_ref()
        .map_or(previous_hp.current, |player| player.hp);
    // Carry the existing damage forward. A defeated character still needs healing.
    let current = if current <= 0 {
        0
    } else {
        let missing = previous_hp.maximum.saturating_sub(current).max(0);
        maximum.saturating_sub(missing).max(0)
    };
    if let Some(player) = player {
        player.hp = current;
    }
    character
        .resources
        .insert(hp_id, CharacterResource { current, maximum });
    Ok(())
}

fn validate_feature_choice_selection(
    character: &CharacterAggregate,
    class_id: &ContentId,
    current_level: u8,
    grants: &[LevelUpChoiceGrant],
    selections: &std::collections::BTreeMap<ContentId, Vec<ContentId>>,
    ruleset: &RulesetCatalog,
) -> Result<(), String> {
    let mut categories = BTreeSet::new();
    let mut simulated = character.clone();
    if let Some(class) = simulated
        .classes
        .iter_mut()
        .find(|class| &class.class_id == class_id)
    {
        class.level = current_level;
    } else {
        let class = ruleset
            .classes
            .iter()
            .find(|class| &class.id == class_id)
            .ok_or_else(|| format!("class `{class_id}` is missing"))?;
        simulated.classes.push(crate::ClassLevel {
            class_id: class_id.clone(),
            level: current_level,
            hit_die: class.hit_die,
        });
    }
    for grant in grants {
        if !categories.insert(&grant.category) {
            return Err(format!(
                "level-up repeats feature-choice category `{}`",
                grant.category
            ));
        }
        if grant.minimum > grant.maximum || grant.maximum == 0 {
            return Err(format!(
                "level-up has an invalid feature-choice range for `{}`",
                grant.category
            ));
        }
        if grant
            .spell_level
            .is_some_and(|level| !(1..=9).contains(&level))
        {
            return Err(format!(
                "level-up has an invalid spell level for feature-choice category `{}`",
                grant.category
            ));
        }
    }
    if let Some(category) = selections
        .keys()
        .find(|category| !categories.contains(category))
    {
        return Err(format!(
            "level-up supplied undeclared feature-choice category `{category}`"
        ));
    }

    for grant in grants {
        let selected = selections
            .get(&grant.category)
            .map_or(&[][..], Vec::as_slice);
        validate_and_apply_feature_choice_grant(&mut simulated, grant, selected, ruleset)?;
    }
    Ok(())
}

fn validate_and_apply_feature_choice_grant(
    simulated: &mut CharacterAggregate,
    grant: &LevelUpChoiceGrant,
    selected: &[ContentId],
    ruleset: &RulesetCatalog,
) -> Result<(), String> {
    let active = grant
        .prerequisites
        .iter()
        .all(|prerequisite| simulated.satisfies(prerequisite));
    if !active {
        if selected.is_empty() {
            return Ok(());
        }
        return Err(format!(
            "feature-choice category `{}` has unmet prerequisites",
            grant.category
        ));
    }
    let minimum = grant
        .required_when
        .as_ref()
        .filter(|required_when| !simulated.satisfies(required_when))
        .map_or(grant.minimum, |_| 0);
    let category = ruleset
        .creation_categories
        .iter()
        .find(|category| category.id == grant.category)
        .ok_or_else(|| format!("feature-choice category `{}` is missing", grant.category))?;
    if category.kind == CharacterChoiceKind::Metamagic {
        return Err(format!(
            "Metamagic category `{}` must use the class Metamagic progression",
            category.id
        ));
    }
    if grant.spell_level.is_some() && category.kind != CharacterChoiceKind::Spell {
        return Err(format!(
            "spell-choice category `{}` must have kind Spell",
            category.id
        ));
    }
    let available = category.options.iter().collect::<BTreeSet<_>>();
    let known = simulated
        .selections
        .get(&grant.category)
        .cloned()
        .unwrap_or_default();
    let mut unique_known = BTreeSet::new();
    for option_id in &known {
        if !unique_known.insert(option_id) || !available.contains(&option_id) {
            return Err(format!(
                "known feature choice `{option_id}` is duplicated or unavailable from `{}`",
                grant.category
            ));
        }
    }

    if selected.len() < usize::from(minimum) || selected.len() > usize::from(grant.maximum) {
        return Err(format!(
            "level-up requires {} to {} choice(s) from `{}`",
            minimum, grant.maximum, grant.category
        ));
    }
    let mut unique_selected = BTreeSet::new();
    for option_id in selected {
        if !unique_selected.insert(option_id) {
            return Err(format!(
                "feature choice `{option_id}` was selected more than once"
            ));
        }
        if known.contains(option_id) {
            return Err(format!("feature choice `{option_id}` is already selected"));
        }
        let Some(option) = ruleset
            .options
            .iter()
            .find(|option| option.id == *option_id && option.category == grant.category)
        else {
            return Err(format!(
                "feature choice `{option_id}` is not available from `{}`",
                grant.category
            ));
        };
        if let Some(spell_level) = grant.spell_level {
            if !simulated.spellcasting.known_spells.contains(option_id) {
                return Err(format!("spell choice `{option_id}` is not a known spell"));
            }
            if !ruleset
                .spells
                .iter()
                .any(|spell| spell.id == *option_id && spell.level == spell_level)
            {
                return Err(format!(
                    "spell choice `{option_id}` must be a level-{spell_level} spell"
                ));
            }
        }
        apply_option(simulated, option, ruleset).map_err(|error| error.to_string())?;
    }
    if usize::from(grant.maximum) > available.len() {
        return Err(format!(
            "feature-choice category `{}` has fewer options than its progression grant",
            grant.category
        ));
    }
    Ok(())
}

fn apply_level_up_feature_choices(
    character: &mut CharacterAggregate,
    grants: &[LevelUpChoiceGrant],
    selections: &std::collections::BTreeMap<ContentId, Vec<ContentId>>,
    ruleset: &RulesetCatalog,
) -> Result<(), String> {
    for grant in grants {
        for option_id in selections.get(&grant.category).into_iter().flatten() {
            let option = ruleset
                .options
                .iter()
                .find(|option| option.id == *option_id && option.category == grant.category)
                .ok_or_else(|| {
                    format!(
                        "feature choice `{option_id}` is not available from `{}`",
                        grant.category
                    )
                })?;
            apply_option(character, option, ruleset).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn validate_metamagic_selection(
    character: &CharacterAggregate,
    profile: &ClassMagicProfile,
    ruleset: &RulesetCatalog,
    previous_count: u8,
    current_count: u8,
    selections: &[ContentId],
) -> Result<(), String> {
    let new_count = current_count
        .checked_sub(previous_count)
        .ok_or_else(|| "Metamagic progression cannot decrease".to_owned())?;
    if selections.len() != usize::from(new_count) {
        return Err(format!(
            "this level requires {new_count} new Metamagic option(s)"
        ));
    }

    let Some(category_id) = &profile.metamagic_category else {
        if previous_count == 0 && current_count == 0 {
            return Ok(());
        }
        return Err(format!(
            "class `{}` has Metamagic progression but no selectable option category",
            profile.class_id
        ));
    };
    let category = ruleset
        .creation_categories
        .iter()
        .find(|category| &category.id == category_id)
        .ok_or_else(|| format!("Metamagic category `{category_id}` is missing"))?;
    if category.kind != CharacterChoiceKind::Metamagic {
        return Err(format!(
            "category `{category_id}` is not a Metamagic option category"
        ));
    }

    let known = character
        .selections
        .get(category_id)
        .map_or(&[][..], Vec::as_slice);
    if known.len() != usize::from(previous_count) {
        return Err(format!(
            "known Metamagic option count does not match class `{}` level {}",
            profile.class_id,
            character
                .classes
                .iter()
                .find(|class| class.class_id == profile.class_id)
                .map_or(0, |class| class.level)
        ));
    }
    let mut unique_known = BTreeSet::new();
    for option_id in known {
        if !unique_known.insert(option_id) {
            return Err(format!(
                "Metamagic option `{option_id}` appears more than once"
            ));
        }
        if !category.options.contains(option_id)
            || !ruleset
                .options
                .iter()
                .any(|option| &option.id == option_id && &option.category == category_id)
        {
            return Err(format!(
                "known Metamagic option `{option_id}` is not in category `{category_id}`"
            ));
        }
    }

    let mut unique_new = BTreeSet::new();
    for option_id in selections {
        if !unique_new.insert(option_id) {
            return Err(format!("Metamagic option `{option_id}` was selected twice"));
        }
        if known.contains(option_id) {
            return Err(format!("Metamagic option `{option_id}` is already known"));
        }
        if !category.options.contains(option_id)
            || !ruleset
                .options
                .iter()
                .any(|option| &option.id == option_id && &option.category == category_id)
        {
            return Err(format!(
                "Metamagic option `{option_id}` is not available from category `{category_id}`"
            ));
        }
    }
    Ok(())
}

fn apply_level_up_resources(
    previous: &CharacterAggregate,
    next: &mut CharacterAggregate,
    ruleset: &RulesetCatalog,
) -> Result<(), String> {
    let previous_derived =
        derive_character(previous, ruleset).map_err(|error| error.to_string())?;
    let next_derived = derive_character(next, ruleset).map_err(|error| error.to_string())?;

    for definition in &ruleset.resources {
        let Some(previous_resource) = previous_derived.resources.get(&definition.id) else {
            continue;
        };
        let Some(next_resource) = next_derived.resources.get(&definition.id) else {
            continue;
        };
        let spent = previous_resource
            .maximum
            .saturating_sub(previous_resource.current);
        let current = next_resource
            .maximum
            .saturating_sub(spent)
            .clamp(0, next_resource.maximum);
        if previous_resource.maximum != next_resource.maximum
            || previous.resources.contains_key(&definition.id)
        {
            next.resources.insert(
                definition.id.clone(),
                CharacterResource {
                    current,
                    maximum: next_resource.maximum,
                },
            );
        }
    }
    Ok(())
}

fn count_known_spells(
    spellcasting: &CharacterSpellcasting,
    spells: &[SpellDefinition],
) -> Result<(usize, usize), String> {
    let mut seen = BTreeSet::new();
    let mut bonus_seen = BTreeSet::new();
    for spell_id in &spellcasting.bonus_spells {
        if !bonus_seen.insert(spell_id) || !spellcasting.known_spells.contains(spell_id) {
            return Err(format!(
                "bonus spell `{spell_id}` is duplicated or is not known"
            ));
        }
    }
    let mut cantrips = 0;
    let mut leveled = 0;
    for spell_id in &spellcasting.known_spells {
        if !seen.insert(spell_id) {
            return Err(format!("known spell `{spell_id}` appears more than once"));
        }
        let definition = find_spell(spell_id, spells)?;
        if bonus_seen.contains(spell_id) {
            continue;
        }
        if definition.level == 0 {
            cantrips += 1;
        } else {
            leveled += 1;
        }
    }
    Ok((cantrips, leveled))
}

fn apply_eligible_bonus_spell_grants(
    character: &mut CharacterAggregate,
    ruleset: &RulesetCatalog,
    magic_events: &mut Vec<MagicEvent>,
) -> Result<(), String> {
    let grants = eligible_bonus_spells(character, ruleset);
    if grants.is_empty() {
        return Ok(());
    }

    let mut magic = ruleset
        .magic_rules_for_character(character)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "the character has no casting profile".to_owned())?;
    magic.set_learning_window_open(true);
    for (source, spell) in grants {
        // A legacy save cannot identify whether an already-known spell was
        // chosen normally or granted automatically. Preserve that choice's
        // old progression and replacement behavior.
        if character.spellcasting.known_spells.contains(&spell) {
            continue;
        }
        magic.grant_bonus_spells(source.clone(), [spell.clone()]);
        let events = magic.handle(
            &character.spellcasting,
            &MagicCommand::LearnSpell {
                spell: spell.clone(),
                source,
            },
            &ruleset.spells,
        );
        if let [MagicEvent::MagicCommandRejected { reason }] = events.as_slice() {
            return Err(reason.clone());
        }
        magic
            .apply_events(&mut character.spellcasting, &events, &ruleset.spells)
            .map_err(|error| error.to_string())?;
        magic_events.extend(events);
    }
    Ok(())
}

fn validate_replacement_levels(
    profile: &ClassMagicProfile,
    replacement: &LevelUpSpellReplacement,
    spells: &[SpellDefinition],
    maximum_spell_level: u8,
) -> Result<(), String> {
    let previous = find_spell(&replacement.previous, spells)?;
    let replacement_spell = find_spell(&replacement.replacement, spells)?;
    if profile.allows_replacement_levels(
        previous.level,
        replacement_spell.level,
        maximum_spell_level,
    ) {
        return Ok(());
    }
    if (previous.level == 0) != (replacement_spell.level == 0) {
        return Err(
            "exchange a cantrip for a cantrip or a leveled spell for a leveled spell".to_owned(),
        );
    }
    if replacement_spell.level > maximum_spell_level {
        return Err(format!(
            "replacement spell `{}` exceeds the maximum spell level {maximum_spell_level} available at this class level",
            replacement.replacement
        ));
    }
    Err("this class does not allow cantrip exchanges at level-up".to_owned())
}

fn require_spell_level(
    spell_id: &ContentId,
    expected_level: u8,
    spells: &[SpellDefinition],
) -> Result<(), String> {
    let spell = find_spell(spell_id, spells)?;
    if spell.level != expected_level {
        return Err(format!(
            "spell `{spell_id}` is level {}, expected level {expected_level}",
            spell.level
        ));
    }
    Ok(())
}

fn require_spell_level_at_least_one(
    spell_id: &ContentId,
    spells: &[SpellDefinition],
) -> Result<(), String> {
    let spell = find_spell(spell_id, spells)?;
    if spell.level == 0 {
        return Err(format!(
            "spell `{spell_id}` is a cantrip, not a leveled spell"
        ));
    }
    Ok(())
}

fn find_spell<'a>(
    spell_id: &ContentId,
    spells: &'a [SpellDefinition],
) -> Result<&'a SpellDefinition, String> {
    spells
        .iter()
        .find(|spell| &spell.id == spell_id)
        .ok_or_else(|| format!("spell `{spell_id}` is missing from the active ruleset"))
}

fn apply_magic_command(
    rules: &MagicRules,
    spellcasting: &mut CharacterSpellcasting,
    command: &MagicCommand,
    spells: &[SpellDefinition],
    events: &mut Vec<MagicEvent>,
) -> Result<(), String> {
    let generated = rules.handle(spellcasting, command, spells);
    if let [MagicEvent::MagicCommandRejected { reason }] = generated.as_slice() {
        return Err(reason.clone());
    }
    rules
        .apply_events(spellcasting, &generated, spells)
        .map_err(|error| error.to_string())?;
    events.extend(generated);
    Ok(())
}

fn project_legacy_level_up(
    legacy: &PlayerCharacter,
    previous_level: u8,
    current_level: u8,
    spellcasting: &CharacterSpellcasting,
    spells: &[SpellDefinition],
) -> Result<PlayerCharacter, String> {
    if legacy.level != previous_level {
        return Err("legacy and ruleset character levels do not match".to_owned());
    }
    let mut projected = legacy.clone();
    projected.level = current_level;
    if let Some(ability) = spellcasting
        .casting_ability
        .as_ref()
        .and_then(|id| match id.as_str() {
            "core.ability.strength" => Some(crate::Ability::Strength),
            "core.ability.dexterity" => Some(crate::Ability::Dexterity),
            "core.ability.constitution" => Some(crate::Ability::Constitution),
            "core.ability.intelligence" => Some(crate::Ability::Intelligence),
            "core.ability.wisdom" => Some(crate::Ability::Wisdom),
            "core.ability.charisma" => Some(crate::Ability::Charisma),
            _ => None,
        })
    {
        projected.spellcasting.casting_ability = ability;
        if projected.casting_style == crate::CastingStyle::Configured(None) {
            projected.casting_style = crate::CastingStyle::Configured(Some(ability));
        }
    }
    projected.spellcasting.known_cantrips.clear();
    projected.spellcasting.known_spells.clear();
    for spell_id in &spellcasting.known_spells {
        if find_spell(spell_id, spells)?.level == 0 {
            projected.spellcasting.known_cantrips.push(spell_id.clone());
        } else {
            projected.spellcasting.known_spells.push(spell_id.clone());
        }
    }
    projected
        .spellcasting
        .prepared_spells
        .clone_from(&spellcasting.prepared_spells);
    for (index, slot) in projected.spellcasting.slots.iter_mut().enumerate() {
        let level = u8::try_from(index + 1)
            .map_err(|_| "spell slot index exceeds the supported level range".to_owned())?;
        if let Some(resource) = spellcasting.slots.get(&level) {
            slot.maximum = u8::try_from(resource.maximum)
                .map_err(|_| format!("spell slot level {level} has an invalid maximum"))?;
            slot.remaining = u8::try_from(resource.current)
                .map_err(|_| format!("spell slot level {level} has an invalid current value"))?;
        } else {
            *slot = SpellSlotState {
                remaining: 0,
                maximum: 0,
            };
        }
    }
    Ok(projected)
}
