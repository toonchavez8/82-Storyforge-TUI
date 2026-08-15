use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{
    AbilityScores, CastingStyle, CharacterError, ContentId, PlayerCharacter, SpellSlotState,
    SpellcastingState, ability_modifier,
};

/// Stages of the character creation prologue.
///
/// The player moves through these stages linearly, collecting choices, until
/// reaching `Review` and finally `Complete`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CreationStage {
    /// Name and pronouns.
    #[default]
    Identity,

    /// Background and personality traits.
    Background,

    /// Willpower, Technique, or Intellect.
    CastingStyle,

    /// Narrative transition to Lantern Row.
    MarketArrival,

    /// Choose the starting equipment package.
    EquipmentShop,

    /// Meet and choose a companion.
    CompanionShop,

    /// Try wands and select one.
    WandShop,

    /// Final validation before confirming.
    Review,

    /// Character creation is finished.
    Complete,
}

impl CreationStage {
    /// Returns the next stage in the prologue, if any.
    #[must_use]
    const fn next(self) -> Option<Self> {
        match self {
            Self::Identity => Some(Self::Background),
            Self::Background => Some(Self::CastingStyle),
            Self::CastingStyle => Some(Self::MarketArrival),
            Self::MarketArrival => Some(Self::EquipmentShop),
            Self::EquipmentShop => Some(Self::CompanionShop),
            Self::CompanionShop => Some(Self::WandShop),
            Self::WandShop => Some(Self::Review),
            Self::Review => Some(Self::Complete),
            Self::Complete => None,
        }
    }

    /// Returns the previous stage in the prologue, if any.
    #[must_use]
    const fn previous(self) -> Option<Self> {
        match self {
            Self::Identity => None,
            Self::Background => Some(Self::Identity),
            Self::CastingStyle => Some(Self::Background),
            Self::MarketArrival => Some(Self::CastingStyle),
            Self::EquipmentShop => Some(Self::MarketArrival),
            Self::CompanionShop => Some(Self::EquipmentShop),
            Self::WandShop => Some(Self::CompanionShop),
            Self::Review => Some(Self::WandShop),
            Self::Complete => Some(Self::Review),
        }
    }
}

/// Unfinished character choices held during creation.
///
/// Every field is optional because the player fills them in one at a time.
/// Only after the draft passes validation is it turned into a
/// [`PlayerCharacter`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterDraft {
    /// Character name.
    pub name: String,

    /// Character pronouns.
    pub pronouns: String,

    /// Selected background content ID.
    pub background: Option<ContentId>,

    /// Selected casting style.
    pub casting_style: Option<CastingStyle>,

    /// Field of study content ID.
    pub study_interest: Option<ContentId>,

    /// Affiliation preference content ID.
    pub affiliation: Option<ContentId>,

    /// Equipment package content ID.
    pub equipment_package: Option<ContentId>,

    /// Companion content ID.
    pub companion: Option<ContentId>,

    /// Wand content ID.
    pub wand: Option<ContentId>,

    /// Selected personality traits.
    pub traits: Vec<ContentId>,

    /// Selected skill proficiencies.
    pub skill_proficiencies: Vec<ContentId>,
}

/// State machine that tracks an in-progress character.
///
/// This struct can be serialized so creation can be saved and resumed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterCreationState {
    /// Current stage of the prologue.
    pub stage: CreationStage,

    /// Collected character choices.
    pub draft: CharacterDraft,

    /// Shops the player has already visited.
    pub visited_shops: BTreeSet<ContentId>,

    /// Companions the player has inspected before choosing.
    pub inspected_companions: BTreeSet<ContentId>,

    /// Wands available during the wand trial.
    pub wand_candidates: Vec<ContentId>,

    /// Seed used for deterministic candidate generation.
    pub candidate_seed: u64,
}

impl CharacterCreationState {
    /// Creates a fresh character creation state.
    ///
    /// The `candidate_seed` makes wand candidate generation reproducible.
    #[must_use]
    pub fn new(candidate_seed: u64) -> Self {
        Self {
            stage: CreationStage::Identity,
            draft: CharacterDraft::default(),
            visited_shops: BTreeSet::new(),
            inspected_companions: BTreeSet::new(),
            wand_candidates: Vec::new(),
            candidate_seed,
        }
    }

    /// Returns every problem currently preventing confirmation.
    ///
    /// The list is empty once the draft is complete enough to build a
    /// [`PlayerCharacter`].
    #[must_use]
    pub fn problems(&self) -> Vec<CharacterProblem> {
        let mut problems = Vec::new();
        let visible_name_length = self.draft.name.trim().chars().count();

        if !(1..=32).contains(&visible_name_length) {
            problems.push(CharacterProblem::new(
                "name",
                "Enter a name containing 1 to 32 characters.",
            ));
        }
        if self.draft.pronouns.trim().is_empty() {
            problems.push(CharacterProblem::new(
                "pronouns",
                "Choose or enter the character's pronouns.",
            ));
        }
        if self.draft.background.is_none() {
            problems.push(CharacterProblem::new("background", "Choose a background."));
        }
        if self.draft.traits.len() != 2 {
            problems.push(CharacterProblem::new(
                "traits",
                "Choose exactly two personality traits.",
            ));
        }
        if self.draft.casting_style.is_none() {
            problems.push(CharacterProblem::new(
                "casting_style",
                "Choose Willpower, Technique, or Intellect.",
            ));
        }
        for (field, value, message) in [
            (
                "study_interest",
                &self.draft.study_interest,
                "Choose a field of study.",
            ),
            (
                "affiliation",
                &self.draft.affiliation,
                "Choose an affiliation preference.",
            ),
            (
                "equipment_package",
                &self.draft.equipment_package,
                "Collect an equipment package.",
            ),
            (
                "companion",
                &self.draft.companion,
                "Choose a pet or familiar.",
            ),
            ("wand", &self.draft.wand, "Complete a wand trial."),
        ] {
            if value.is_none() {
                problems.push(CharacterProblem::new(field, message));
            }
        }

        problems
    }
}

/// Description of one missing or invalid draft field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterProblem {
    /// Stable field identifier.
    pub field: &'static str,

    /// Human-readable explanation.
    pub message: String,
}

impl CharacterProblem {
    /// Creates a new problem.
    #[must_use]
    pub fn new(field: &'static str, message: impl Into<String>) -> Self {
        Self {
            field,
            message: message.into(),
        }
    }
}

/// Result of successfully finishing character creation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreationOutcome {
    /// The finished player character.
    pub character: PlayerCharacter,

    /// Scene where the game should start after creation.
    pub opening_scene: ContentId,
}

/// A player action during character creation.
///
/// Commands represent intent. They are validated and turned into
/// [`CreationEvent`]s before the draft is mutated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CreationCommand {
    /// Set the character name.
    SetName {
        /// Raw name entered by the player.
        name: String,
    },

    /// Set the character pronouns.
    SetPronouns {
        /// Raw pronouns entered by the player.
        pronouns: String,
    },

    /// Choose a background.
    ChooseBackground {
        /// Background content ID.
        background: ContentId,
    },

    /// Choose a casting style.
    ChooseCastingStyle {
        /// Selected casting style.
        style: CastingStyle,
    },

    /// Choose a field of study.
    ChooseStudyInterest {
        /// Study interest content ID.
        interest: ContentId,
    },

    /// Choose an affiliation.
    ChooseAffiliation {
        /// Affiliation content ID.
        affiliation: ContentId,
    },

    /// Choose an equipment package.
    ChooseEquipmentPackage {
        /// Equipment package content ID.
        package: ContentId,
    },

    /// Inspect a companion before choosing.
    InspectCompanion {
        /// Companion content ID.
        companion: ContentId,
    },

    /// Choose a companion.
    ChooseCompanion {
        /// Companion content ID.
        companion: ContentId,
    },

    /// Register the wand candidates available for trial.
    RegisterWandCandidates {
        /// Candidate wand content IDs.
        candidates: Vec<ContentId>,
    },

    /// Choose a wand.
    ChooseWand {
        /// Wand content ID.
        wand: ContentId,
    },

    /// Add a personality trait.
    AddTrait {
        /// Trait content ID.
        trait_id: ContentId,
    },

    /// Remove a personality trait.
    RemoveTrait {
        /// Trait content ID.
        trait_id: ContentId,
    },

    /// Move to the next creation stage.
    AdvanceStage,

    /// Move to the previous creation stage.
    GoBack,

    /// Attempt to finish character creation.
    Confirm,

    /// Confirm the reviewed draft and create the player character.
    ConfirmCharacter,
}

/// A change that occurred during character creation.
///
/// Events are applied to [`CharacterCreationState`] by
/// [`apply_creation_events`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CreationEvent {
    /// Name was accepted.
    NameSet {
        /// Normalized name.
        name: String,
    },

    /// Pronouns were accepted.
    PronounsSet {
        /// Normalized pronouns.
        pronouns: String,
    },

    /// Background was chosen.
    BackgroundChosen {
        /// Background content ID.
        background: ContentId,
    },

    /// Casting style was chosen.
    CastingStyleChosen {
        /// Selected casting style.
        style: CastingStyle,
    },

    /// Field of study was chosen.
    StudyInterestChosen {
        /// Study interest content ID.
        interest: ContentId,
    },

    /// Affiliation was chosen.
    AffiliationChosen {
        /// Affiliation content ID.
        affiliation: ContentId,
    },

    /// Equipment package was chosen.
    EquipmentPackageChosen {
        /// Equipment package content ID.
        package: ContentId,
    },

    /// A companion was inspected.
    CompanionInspected {
        /// Companion content ID.
        companion: ContentId,
    },

    /// A companion was chosen.
    CompanionChosen {
        /// Companion content ID.
        companion: ContentId,
    },

    /// Wand candidates were registered.
    WandCandidatesRegistered {
        /// Candidate wand content IDs.
        candidates: Vec<ContentId>,
    },

    /// A wand was chosen.
    WandChosen {
        /// Wand content ID.
        wand: ContentId,
    },

    /// A personality trait was added.
    TraitAdded {
        /// Trait content ID.
        trait_id: ContentId,
    },

    /// A personality trait was removed.
    TraitRemoved {
        /// Trait content ID.
        trait_id: ContentId,
    },

    /// The prologue advanced to a new stage.
    StageAdvanced {
        /// New stage.
        stage: CreationStage,
    },

    /// The prologue reverted to a previous stage.
    StageReverted {
        /// New stage.
        stage: CreationStage,
    },

    /// The draft passed final validation.
    CreationConfirmed,

    /// A reviewed character was created and the prologue is complete.
    CharacterCreated,

    /// A command could not be processed.
    CreationRejected {
        /// Human-readable reason.
        reason: String,
    },
}

/// Converts a player command into the events that should occur.
///
/// This function contains the creation rules. It never mutates state.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "dispatch functions naturally match every command variant"
)]
pub fn handle_creation_command(
    creation: &CharacterCreationState,
    command: &CreationCommand,
) -> Vec<CreationEvent> {
    match command {
        CreationCommand::SetName { name } => {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                return vec![CreationEvent::CreationRejected {
                    reason: "Name cannot be empty.".to_owned(),
                }];
            }
            if trimmed.chars().count() > 32 {
                return vec![CreationEvent::CreationRejected {
                    reason: "Name must be 32 characters or fewer.".to_owned(),
                }];
            }
            vec![CreationEvent::NameSet {
                name: trimmed.to_owned(),
            }]
        }

        CreationCommand::SetPronouns { pronouns } => {
            let trimmed = pronouns.trim();
            if trimmed.is_empty() {
                return vec![CreationEvent::CreationRejected {
                    reason: "Pronouns cannot be empty.".to_owned(),
                }];
            }
            vec![CreationEvent::PronounsSet {
                pronouns: trimmed.to_owned(),
            }]
        }

        CreationCommand::ChooseBackground { background } => {
            vec![CreationEvent::BackgroundChosen {
                background: background.clone(),
            }]
        }

        CreationCommand::ChooseCastingStyle { style } => {
            vec![CreationEvent::CastingStyleChosen { style: *style }]
        }

        CreationCommand::ChooseStudyInterest { interest } => {
            vec![CreationEvent::StudyInterestChosen {
                interest: interest.clone(),
            }]
        }

        CreationCommand::ChooseAffiliation { affiliation } => {
            vec![CreationEvent::AffiliationChosen {
                affiliation: affiliation.clone(),
            }]
        }

        CreationCommand::ChooseEquipmentPackage { package } => {
            vec![CreationEvent::EquipmentPackageChosen {
                package: package.clone(),
            }]
        }

        CreationCommand::InspectCompanion { companion } => {
            vec![CreationEvent::CompanionInspected {
                companion: companion.clone(),
            }]
        }

        CreationCommand::ChooseCompanion { companion } => {
            if !creation.inspected_companions.contains(companion) {
                return vec![CreationEvent::CreationRejected {
                    reason: "Inspect a companion before adopting it.".to_owned(),
                }];
            }
            vec![CreationEvent::CompanionChosen {
                companion: companion.clone(),
            }]
        }

        CreationCommand::RegisterWandCandidates { candidates } => {
            vec![CreationEvent::WandCandidatesRegistered {
                candidates: candidates.clone(),
            }]
        }

        CreationCommand::ChooseWand { wand } => {
            if !creation.wand_candidates.contains(wand) {
                return vec![CreationEvent::CreationRejected {
                    reason: "That wand was not among the trial candidates.".to_owned(),
                }];
            }
            vec![CreationEvent::WandChosen { wand: wand.clone() }]
        }

        CreationCommand::AddTrait { trait_id } => {
            if creation.draft.traits.contains(trait_id) {
                return vec![CreationEvent::CreationRejected {
                    reason: "Trait already selected.".to_owned(),
                }];
            }
            if creation.draft.traits.len() >= 2 {
                return vec![CreationEvent::CreationRejected {
                    reason: "Only two personality traits may be selected.".to_owned(),
                }];
            }
            vec![CreationEvent::TraitAdded {
                trait_id: trait_id.clone(),
            }]
        }

        CreationCommand::RemoveTrait { trait_id } => {
            if !creation.draft.traits.contains(trait_id) {
                return vec![CreationEvent::CreationRejected {
                    reason: "Trait was not selected.".to_owned(),
                }];
            }
            vec![CreationEvent::TraitRemoved {
                trait_id: trait_id.clone(),
            }]
        }

        CreationCommand::AdvanceStage => match creation.stage.next() {
            Some(next) => vec![CreationEvent::StageAdvanced { stage: next }],
            None => vec![CreationEvent::CreationRejected {
                reason: "Already at the final stage.".to_owned(),
            }],
        },

        CreationCommand::GoBack => match creation.stage.previous() {
            Some(previous) => vec![CreationEvent::StageReverted { stage: previous }],
            None => vec![CreationEvent::CreationRejected {
                reason: "Already at the first stage.".to_owned(),
            }],
        },

        CreationCommand::Confirm | CreationCommand::ConfirmCharacter => {
            if creation.stage != CreationStage::Review {
                return vec![CreationEvent::CreationRejected {
                    reason: "Character can only be confirmed from the review stage.".to_owned(),
                }];
            }
            let problems = creation.problems();
            if problems.is_empty() {
                vec![if matches!(command, CreationCommand::ConfirmCharacter) {
                    CreationEvent::CharacterCreated
                } else {
                    CreationEvent::CreationConfirmed
                }]
            } else {
                vec![CreationEvent::CreationRejected {
                    reason: format!("{} required choices are still missing.", problems.len()),
                }]
            }
        }
    }
}

/// Applies creation events to the state.
///
/// This function is intentionally simple: it only updates state to reflect the
/// supplied events, in order.
pub fn apply_creation_events(state: &mut CharacterCreationState, events: &[CreationEvent]) {
    for event in events {
        match event {
            CreationEvent::NameSet { name } => state.draft.name.clone_from(name),
            CreationEvent::PronounsSet { pronouns } => {
                state.draft.pronouns.clone_from(pronouns);
            }
            CreationEvent::BackgroundChosen { background } => {
                state.draft.background = Some(background.clone());
            }
            CreationEvent::CastingStyleChosen { style } => {
                state.draft.casting_style = Some(*style);
            }
            CreationEvent::StudyInterestChosen { interest } => {
                state.draft.study_interest = Some(interest.clone());
            }
            CreationEvent::AffiliationChosen { affiliation } => {
                state.draft.affiliation = Some(affiliation.clone());
            }
            CreationEvent::EquipmentPackageChosen { package } => {
                state.draft.equipment_package = Some(package.clone());
                state.visited_shops.insert(package.clone());
            }
            CreationEvent::CompanionInspected { companion } => {
                state.inspected_companions.insert(companion.clone());
            }
            CreationEvent::CompanionChosen { companion } => {
                state.draft.companion = Some(companion.clone());
                state.visited_shops.insert(companion.clone());
            }
            CreationEvent::WandCandidatesRegistered { candidates } => {
                state.wand_candidates.clone_from(candidates);
            }
            CreationEvent::WandChosen { wand } => {
                state.draft.wand = Some(wand.clone());
                state.visited_shops.insert(wand.clone());
            }
            CreationEvent::TraitAdded { trait_id } => {
                if !state.draft.traits.contains(trait_id) {
                    state.draft.traits.push(trait_id.clone());
                }
            }
            CreationEvent::TraitRemoved { trait_id } => {
                state.draft.traits.retain(|id| id != trait_id);
            }
            CreationEvent::StageAdvanced { stage } | CreationEvent::StageReverted { stage } => {
                state.stage = *stage;
            }
            CreationEvent::CreationConfirmed | CreationEvent::CharacterCreated => {
                state.stage = CreationStage::Complete;
            }
            CreationEvent::CreationRejected { .. } => {}
        }
    }
}

/// Validates the draft and builds a permanent [`PlayerCharacter`].
///
/// # Errors
///
/// Returns [`CharacterError`] when the draft is incomplete or contains invalid
/// values.
pub fn complete_character(
    state: &CharacterCreationState,
    opening_scene: ContentId,
) -> Result<CreationOutcome, CharacterError> {
    if state.stage != CreationStage::Complete {
        return Err(CharacterError::MissingField("creation not confirmed"));
    }

    let problems = state.problems();
    if !problems.is_empty() {
        return Err(CharacterError::MissingField("draft has problems"));
    }

    let casting_style = state
        .draft
        .casting_style
        .ok_or(CharacterError::MissingField("casting_style"))?;
    let casting_ability = casting_style.casting_ability();

    let abilities = starting_ability_scores(casting_style);
    abilities.validate()?;

    let constitution_modifier = ability_modifier(abilities.constitution);
    let hp = i32::from(8 + constitution_modifier);

    let mut slots = [SpellSlotState {
        remaining: 0,
        maximum: 0,
    }; 9];
    slots[0] = SpellSlotState {
        remaining: 2,
        maximum: 2,
    };

    let character = PlayerCharacter {
        name: state.draft.name.clone(),
        pronouns: state.draft.pronouns.clone(),
        level: 1,
        experience: 0,
        abilities,
        background: state
            .draft
            .background
            .clone()
            .ok_or(CharacterError::MissingField("background"))?,
        casting_style,
        study_interest: state
            .draft
            .study_interest
            .clone()
            .ok_or(CharacterError::MissingField("study_interest"))?,
        affiliation: state
            .draft
            .affiliation
            .clone()
            .ok_or(CharacterError::MissingField("affiliation"))?,
        equipment_package: state
            .draft
            .equipment_package
            .clone()
            .ok_or(CharacterError::MissingField("equipment_package"))?,
        wand: state
            .draft
            .wand
            .clone()
            .ok_or(CharacterError::MissingField("wand"))?,
        companion: state
            .draft
            .companion
            .clone()
            .ok_or(CharacterError::MissingField("companion"))?,
        traits: state.draft.traits.clone(),
        skill_proficiencies: state.draft.skill_proficiencies.clone(),
        hp,
        spellcasting: SpellcastingState {
            casting_ability,
            known_cantrips: Vec::new(),
            known_spells: Vec::new(),
            prepared_spells: Vec::new(),
            slots,
        },
    };

    Ok(CreationOutcome {
        character,
        opening_scene,
    })
}

/// Builds level-one ability scores shaped by the casting style.
///
/// This is a temporary stand-in until point-buy or rolled scores are added.
#[must_use]
fn starting_ability_scores(casting_style: CastingStyle) -> AbilityScores {
    match casting_style {
        CastingStyle::Willpower => AbilityScores {
            strength: 10,
            dexterity: 10,
            constitution: 12,
            intelligence: 10,
            wisdom: 10,
            charisma: 15,
        },
        CastingStyle::Technique => AbilityScores {
            strength: 10,
            dexterity: 10,
            constitution: 12,
            intelligence: 10,
            wisdom: 15,
            charisma: 10,
        },
        CastingStyle::Intellect => AbilityScores {
            strength: 10,
            dexterity: 10,
            constitution: 12,
            intelligence: 15,
            wisdom: 10,
            charisma: 10,
        },
    }
}

/// Engine that owns a [`CharacterCreationState`] and processes commands.
///
/// Mirrors the design of [`crate::GameEngine`]: commands become events, and
/// events are applied to state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreationEngine {
    state: CharacterCreationState,
}

impl CreationEngine {
    /// Creates a new creation engine with the given seed.
    #[must_use]
    pub fn new(candidate_seed: u64) -> Self {
        Self {
            state: CharacterCreationState::new(candidate_seed),
        }
    }

    /// Returns an immutable reference to the creation state.
    #[must_use]
    pub fn state(&self) -> &CharacterCreationState {
        &self.state
    }

    /// Executes a creation command.
    ///
    /// # Returns
    ///
    /// The events produced while handling the command.
    #[allow(clippy::needless_pass_by_value)]
    pub fn dispatch(&mut self, command: CreationCommand) -> Vec<CreationEvent> {
        let events = handle_creation_command(&self.state, &command);
        apply_creation_events(&mut self.state, &events);
        events
    }

    /// Finishes character creation and returns the permanent character.
    ///
    /// # Errors
    ///
    /// Returns [`CharacterError`] when the draft is not ready.
    pub fn complete(&self, opening_scene: ContentId) -> Result<CreationOutcome, CharacterError> {
        complete_character(&self.state, opening_scene)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CastingStyle, CharacterCreationState, CreationCommand, CreationEngine, CreationEvent,
        CreationStage, complete_character,
    };
    use crate::ContentId;

    fn id(value: &str) -> ContentId {
        ContentId::new(value).expect("test IDs should be valid")
    }

    fn complete_draft(engine: &mut CreationEngine) {
        engine.dispatch(CreationCommand::SetName {
            name: "Iren".to_owned(),
        });
        engine.dispatch(CreationCommand::SetPronouns {
            pronouns: "she/her".to_owned(),
        });
        engine.dispatch(CreationCommand::ChooseBackground {
            background: id("background.academy"),
        });
        engine.dispatch(CreationCommand::AddTrait {
            trait_id: id("trait.curious"),
        });
        engine.dispatch(CreationCommand::AddTrait {
            trait_id: id("trait.stubborn"),
        });
        engine.dispatch(CreationCommand::ChooseCastingStyle {
            style: CastingStyle::Intellect,
        });
        engine.dispatch(CreationCommand::ChooseStudyInterest {
            interest: id("study.enchantment"),
        });
        engine.dispatch(CreationCommand::ChooseAffiliation {
            affiliation: id("faction.scholars"),
        });
        engine.dispatch(CreationCommand::ChooseEquipmentPackage {
            package: id("equipment.scholar"),
        });
        engine.dispatch(CreationCommand::InspectCompanion {
            companion: id("companion.owl"),
        });
        engine.dispatch(CreationCommand::ChooseCompanion {
            companion: id("companion.owl"),
        });
        engine.dispatch(CreationCommand::RegisterWandCandidates {
            candidates: vec![id("wand.rowan")],
        });
        engine.dispatch(CreationCommand::ChooseWand {
            wand: id("wand.rowan"),
        });
    }

    #[test]
    fn empty_draft_should_report_problems() {
        let state = CharacterCreationState::new(0);
        let problems = state.problems();

        assert!(!problems.is_empty());
    }

    #[test]
    fn setting_name_should_trim_and_normalize() {
        let mut engine = CreationEngine::new(0);

        let events = engine.dispatch(CreationCommand::SetName {
            name: "  Iren  ".to_owned(),
        });

        assert_eq!(
            events,
            vec![CreationEvent::NameSet {
                name: "Iren".to_owned()
            }]
        );
        assert_eq!(engine.state().draft.name, "Iren");
    }

    #[test]
    fn advancing_stage_should_move_forward() {
        let mut engine = CreationEngine::new(0);

        let events = engine.dispatch(CreationCommand::AdvanceStage);

        assert_eq!(
            events,
            vec![CreationEvent::StageAdvanced {
                stage: CreationStage::Background
            }]
        );
        assert_eq!(engine.state().stage, CreationStage::Background);
    }

    #[test]
    fn confirm_before_review_should_be_rejected() {
        let mut engine = CreationEngine::new(0);

        let events = engine.dispatch(CreationCommand::Confirm);

        assert!(matches!(
            events.as_slice(),
            [CreationEvent::CreationRejected { .. }]
        ));
    }

    #[test]
    fn complete_draft_should_confirm_at_review() {
        let mut engine = CreationEngine::new(0);
        complete_draft(&mut engine);
        // Advance through Background, CastingStyle, MarketArrival, EquipmentShop,
        // CompanionShop, WandShop, and finally into Review.
        for _ in 0..7 {
            engine.dispatch(CreationCommand::AdvanceStage);
        }

        let events = engine.dispatch(CreationCommand::Confirm);

        assert_eq!(events, vec![CreationEvent::CreationConfirmed]);
        assert_eq!(engine.state().stage, CreationStage::Complete);
    }

    #[test]
    fn complete_character_should_produce_level_one_caster() {
        let mut engine = CreationEngine::new(0);
        complete_draft(&mut engine);
        for _ in 0..7 {
            engine.dispatch(CreationCommand::AdvanceStage);
        }
        engine.dispatch(CreationCommand::Confirm);

        let outcome = engine
            .complete(id("scene.opening"))
            .expect("should complete");

        assert_eq!(outcome.character.name, "Iren");
        assert_eq!(outcome.character.level, 1);
        assert_eq!(outcome.character.spellcasting.slots[0].maximum, 2);
    }

    #[test]
    fn choosing_wand_outside_candidates_should_be_rejected() {
        let mut engine = CreationEngine::new(0);
        engine.dispatch(CreationCommand::RegisterWandCandidates {
            candidates: vec![id("wand.ash")],
        });

        let events = engine.dispatch(CreationCommand::ChooseWand {
            wand: id("wand.rowan"),
        });

        assert!(matches!(
            events.as_slice(),
            [CreationEvent::CreationRejected { .. }]
        ));
    }

    #[test]
    fn add_trait_beyond_limit_should_be_rejected() {
        let mut engine = CreationEngine::new(0);
        engine.dispatch(CreationCommand::AddTrait {
            trait_id: id("trait.curious"),
        });
        engine.dispatch(CreationCommand::AddTrait {
            trait_id: id("trait.stubborn"),
        });

        let events = engine.dispatch(CreationCommand::AddTrait {
            trait_id: id("trait.brave"),
        });

        assert!(matches!(
            events.as_slice(),
            [CreationEvent::CreationRejected { .. }]
        ));
    }

    #[test]
    fn complete_character_before_confirmation_should_fail() {
        let engine = CreationEngine::new(0);

        let result = complete_character(engine.state(), id("scene.opening"));

        assert!(result.is_err());
    }
}
