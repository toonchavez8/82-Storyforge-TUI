use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    Ability, CharacterAggregate, CombatAction, CombatActor, CombatCondition, CombatOutcome,
    CombatState, CombatTarget, ContentId, CraftingEvent, DiceRoll, DuelSetup, Equipment,
    FlexibleCastingResolution, Inventory, ItemEvent, JourneyState, MagicEvent, Money,
    PlayerCharacter, RollMode, ScheduleHookSetup, Shop, TargetedSpellCast, TravelEventSetup,
    WorldState,
};

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes fields by reference"
)]
const fn is_zero_u64(value: &u64) -> bool {
    *value == 0
}

/// Represents the current state of an active game session.
///
/// This structure contains the gameplay state needed to resume or save a run,
/// including character aggregates, inventory, equipment, combat, and world time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    /// Unspent Foresight rolls, in the order recorded at the last long rest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub foresight_rolls: Vec<u8>,
    /// Hit Dice already spent during the current short rest, while it awaits completion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_rest_hit_dice_spent: Option<u8>,
    /// Persistent companion goals and downtime assignments.
    #[serde(default, skip_serializing_if = "crate::CompanionWorldState::is_empty")]
    pub companion_world: crate::CompanionWorldState,
    /// Persistent regional influence, income and travel assets.
    #[serde(default, skip_serializing_if = "crate::RegionalState::is_empty")]
    pub regions: crate::RegionalState,
    /// Optional living-world progress, omitted for campaigns without it.
    #[serde(
        default,
        skip_serializing_if = "crate::simulation::LivingWorldState::is_empty"
    )]
    pub living_world: crate::simulation::LivingWorldState,
    /// Identifier of the scene currently being shown to the player.
    pub active_scene: ContentId,

    /// Index of the currently highlighted choice within the active scene.
    ///
    /// The UI updates this as the player navigates the available options.
    pub selected_choice: usize,

    /// Number of turns that have elapsed since the game started.
    ///
    /// This can be used for gameplay logic, scripting, or analytics.
    pub turn: u64,

    /// Chronological record of gameplay events that have occurred.
    ///
    /// This is useful for debugging, replay systems, or displaying a history
    /// to the player.
    pub event_log: Vec<GameEvent>,

    /// Finished player character installed after creation confirmation.
    pub player_character: Option<PlayerCharacter>,

    /// Ruleset-aware source character aggregate.
    #[serde(default)]
    pub character: Option<CharacterAggregate>,

    /// Seed used by the gameplay random stream.
    #[serde(default)]
    pub rng_seed: u64,

    /// Number of random values already consumed from the gameplay stream.
    #[serde(default)]
    pub rng_counter: u64,

    /// Story flags set by resolved scene effects.
    #[serde(default)]
    pub flags: BTreeMap<String, i32>,

    /// Optional arc progress for campaigns that define progression rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign: Option<Box<crate::CampaignProgress>>,

    /// Scenes entered in order, including the starting scene.
    #[serde(default)]
    pub scene_history: Vec<ContentId>,

    /// Most recent visible ability-check result.
    #[serde(default)]
    pub last_check: Option<CheckResult>,

    /// Active or most recently completed duel state.
    #[serde(default)]
    pub combat: Option<CombatState>,

    /// Last issued reaction ID. Older saves begin at zero.
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub combat_reaction_sequence: u64,

    /// Stack and unique-item inventory owned during gameplay.
    #[serde(default)]
    pub inventory: Inventory,

    /// Equipped unique-item instances.
    #[serde(default)]
    pub equipment: Equipment,

    /// Currency balance in the active campaign's smallest unit.
    #[serde(default)]
    pub money: Money,

    /// Campaign shops and their persistent stock revisions.
    #[serde(default)]
    pub shops: BTreeMap<ContentId, Shop>,

    /// One-time loot containers already collected in this save.
    #[serde(default)]
    pub claimed_loot_containers: BTreeSet<ContentId>,

    /// Named XP rewards already granted during the campaign.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub claimed_experience_awards: BTreeSet<ContentId>,

    /// Persistent quest and objective progress keyed by stable quest ID.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub quests: BTreeMap<ContentId, crate::QuestProgress>,

    /// Scheduled class invitations and attendance results.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub class_sessions: BTreeMap<ContentId, crate::ClassProgress>,

    /// Immutable changes to school cohort scores.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cohort_points: Vec<crate::PointEntry>,

    /// Progress toward school training features.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub training: BTreeMap<ContentId, crate::TrainingProgress>,

    /// Saved puzzle instances, including their generated solutions.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub puzzles: BTreeMap<ContentId, crate::PuzzleProgress>,

    /// Saved preparation choices and completed exam results.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub exams: BTreeMap<ContentId, crate::ExamProgress>,

    /// Persistent NPC relationships and memory occurrences. Older saves start empty.
    #[serde(default, skip_serializing_if = "crate::RelationshipState::is_empty")]
    pub relationships: crate::RelationshipState,

    /// Invitations granted by occupants, keyed by residence. Older saves have none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub residence_invitations: BTreeMap<ContentId, ContentId>,

    /// Persistent faction reputation and leadership. Older saves start with no history.
    #[serde(default, skip_serializing_if = "crate::FactionState::is_empty")]
    pub factions: crate::FactionState,

    /// Party membership and companion resources. Older saves start empty.
    #[serde(default, skip_serializing_if = "crate::CompanionState::is_empty")]
    pub companions: crate::CompanionState,
    /// Investigations and source-specific testimony. Older saves start empty.
    #[serde(default, skip_serializing_if = "crate::SecretState::is_empty")]
    pub secrets: crate::SecretState,

    /// Authored ciphers found during play. Older saves start with none.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub discovered_ciphers: BTreeMap<ContentId, crate::DiscoveredCipher>,

    /// Written ciphers created during this run. Older saves start with none.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub ciphers: BTreeMap<u64, crate::WrittenCipher>,

    /// Recipes the character has learned through campaign content.
    #[serde(default)]
    pub known_recipes: BTreeSet<ContentId>,

    /// Identified item instances. Older saves begin with no identified items.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub identified_magic_items: BTreeSet<crate::ItemInstanceId>,

    /// Conditions that expire on the next scene entry.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scene_conditions: BTreeMap<ContentId, String>,

    /// The creature currently marked as Hunted, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hunted_creature: Option<crate::CreatureTracks>,

    /// Active tracking observation, cleared when another choice or scene is entered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hunted_tracking: Option<crate::HuntedTracking>,

    /// Active scene-local magic sense maintained through concentration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magic_sense: Option<crate::MagicSenseState>,

    /// Last scene-local visual observation, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual_observation: Option<crate::VisualObservation>,

    /// Serializable world, clock, and journey aggregate.
    #[serde(default)]
    pub world: Option<WorldState>,
}

impl GameState {
    /// Creates a new game state starting at the given scene.
    ///
    /// # Parameters
    ///
    /// * `active_scene` - The first scene that should become active.
    ///
    /// # Returns
    ///
    /// A fresh `GameState` where:
    /// - the supplied scene becomes the active scene
    /// - the first choice is selected (`0`)
    /// - the turn counter starts at `0`
    /// - the event log is empty
    /// - inventory and equipment are empty
    #[must_use]
    #[allow(clippy::needless_pass_by_value)]
    pub fn new(active_scene: ContentId) -> Self {
        let scene_history = vec![active_scene.clone()];
        Self {
            foresight_rolls: Vec::new(),
            short_rest_hit_dice_spent: None,
            companion_world: crate::CompanionWorldState::default(),
            regions: crate::RegionalState::default(),
            living_world: crate::simulation::LivingWorldState::default(),
            active_scene,

            // Start by highlighting the first available choice.
            // Should always be valid index into the scene's choice list.
            selected_choice: 0,

            // No turns have elapsed yet.
            // should never decrease
            turn: 0,

            // No gameplay events have occurred yet.
            // Should be ordered chronologically.
            event_log: Vec::new(),

            player_character: None,
            character: None,
            rng_seed: 0,
            rng_counter: 0,
            flags: BTreeMap::new(),
            campaign: None,
            scene_history,
            last_check: None,
            combat: None,
            combat_reaction_sequence: 0,
            inventory: Inventory::default(),
            equipment: Equipment::default(),
            money: Money::ZERO,
            shops: BTreeMap::new(),
            claimed_loot_containers: BTreeSet::new(),
            claimed_experience_awards: BTreeSet::new(),
            quests: BTreeMap::new(),
            class_sessions: BTreeMap::new(),
            cohort_points: Vec::new(),
            training: BTreeMap::new(),
            puzzles: BTreeMap::new(),
            exams: BTreeMap::new(),
            relationships: crate::RelationshipState::default(),
            residence_invitations: BTreeMap::new(),
            factions: crate::FactionState::default(),
            companions: crate::CompanionState::default(),
            secrets: crate::SecretState::default(),
            discovered_ciphers: BTreeMap::new(),
            ciphers: BTreeMap::new(),
            known_recipes: BTreeSet::new(),
            identified_magic_items: BTreeSet::new(),
            scene_conditions: BTreeMap::new(),
            hunted_creature: None,
            hunted_tracking: None,
            magic_sense: None,
            visual_observation: None,
            world: None,
        }
    }

    /// Cumulative XP on the installed character, using the legacy sheet as a fallback.
    #[must_use]
    pub fn total_experience(&self) -> Option<u32> {
        self.character
            .as_ref()
            .map(|character| character.experience)
            .or_else(|| {
                self.player_character
                    .as_ref()
                    .map(|character| character.experience)
            })
    }
}

/// An XP award projected from a named pack reward and the prior total.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExperienceAward {
    /// Stable content identifier used to prevent claiming the same reward twice.
    pub reward: ContentId,
    /// Cumulative XP before the award.
    pub previous: u32,
    /// Cumulative XP after the award.
    pub current: u32,
}

/// Represents an action or notable occurrence during gameplay.
///
/// Events provide a history of what happened and can be used for debugging,
/// replay functionality, achievements, or analytics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameEvent {
    /// An adjusted targeted spell was chosen with a stored Foresight result.
    ForesightAdjustedSpellCastChosen {
        /// Original targeted cast, including its adjustments.
        cast: Box<crate::GameCommand>,
        /// Position in the current Foresight pool.
        roll_index: usize,
    },
    /// A targeted spell was chosen with a stored Foresight result.
    ForesightSpellCastChosen {
        /// Spell to cast.
        spell: ContentId,
        /// Selected slot level, or `None` for a cantrip.
        slot_level: Option<u8>,
        /// Current total character level.
        character_level: u8,
        /// Spell target.
        target: CombatTarget,
        /// Position in the current Foresight pool.
        roll_index: usize,
    },
    /// A stored result replaced a targeted spell attack or saving throw.
    ForesightSpellRollUsed {
        /// Position in the current Foresight pool.
        index: usize,
        /// Resolved d20 roll.
        roll: Box<DiceRoll>,
    },
    /// A player chose a duel attack using a recorded Foresight roll.
    ForesightCombatActionChosen {
        /// Attack action to resolve.
        action: CombatAction,
        /// Position in the current Foresight pool.
        roll_index: usize,
    },
    /// A player chose a visible opponent's check or save for Foresight.
    ForesightOpponentCheckChosen {
        /// Duel action to resolve.
        action: CombatAction,
        /// Position in the current Foresight pool.
        roll_index: usize,
    },
    /// A stored Foresight result replaced a duel attack or check roll.
    ForesightCombatRollUsed {
        /// Position in the current Foresight pool.
        index: usize,
        /// Resolved d20 roll with its normal modifier.
        roll: Box<DiceRoll>,
    },
    /// A long rest recorded new Foresight rolls.
    ForesightRefreshed {
        /// Recorded d20 faces.
        rolls: Vec<u8>,
    },
    /// A recorded Foresight roll replaced an ability check roll.
    ForesightRollUsed {
        /// Position in the current pool.
        index: usize,
        /// Recorded d20 face used for the check.
        value: u8,
    },
    /// A validated action was chosen by the Headmaster during a transformation.
    HeadmasterActionChosen {
        /// The action the Headmaster chose for the transformed character.
        command: Box<crate::GameCommand>,
    },
    /// A validated companion goal or downtime transition.
    CompanionWorld(Box<crate::CompanionWorldEvent>),
    /// A validated regional transition.
    Region(Box<crate::RegionEvent>),
    /// A replayable change driven by the living-world clock.
    LivingWorld(crate::simulation::LivingWorldEvent),
    /// A validated campaign command changed progression state.
    Campaign(Box<crate::CampaignEvent>),
    /// An authored investigation recorded its result.
    Secret(Box<crate::SecretEvent>),
    /// A validated companion transition.
    Companion(Box<crate::CompanionEvent>),
    /// A validated reputation or leadership change.
    Faction(Box<crate::FactionEvent>),
    /// A validated relationship interaction or memory discussion.
    Relationship(Box<crate::RelationshipEvent>),
    /// A transformation feature changed the character's presentation or movement.
    CharacterMetamorphosed {
        /// Validated transformation to apply.
        change: crate::MetamorphChange,
    },
    /// The player described an active appearance-changing condition.
    ConditionAppearanceDescribed {
        /// Condition on the player that owns the description.
        condition: ContentId,
        /// Player-authored appearance text.
        description: String,
    },
    /// An authored observer spent an action inspecting a drastic magical disguise.
    DisguiseInspected {
        /// Condition producing the disguise.
        condition: ContentId,
        /// Identity of the observer.
        observer: ContentId,
        /// Display name of the observer.
        name: String,
        /// Caster's spell save DC.
        dc: u8,
        /// Observer's Investigation roll.
        roll: Box<crate::DiceRoll>,
        /// Whether the observer recognized the disguise.
        recognized: bool,
    },
    /// The player moved the cursor to a different choice.
    ///
    /// Stores the previously selected choice index.
    ChoiceSelectionChanged {
        /// Choice index before the selection changed.
        previous: usize,
        /// Choice index after the selection changed.
        current: usize,
    },

    /// The player attempted an action that could not be completed.
    ///
    /// The reason is intended for logging or developer diagnostics.
    CommandRejected {
        /// Human-readable explanation of why the command failed.
        reason: String,
    },

    /// The game's turn counter advanced.
    TurnAdvanced {
        /// The new current turn number.
        turn: u64,
    },

    /// The finished character entered the playable game aggregate.
    CharacterInstalled {
        /// Character now owned by the game state.
        character: Box<PlayerCharacter>,
    },

    /// Ruleset-aware character aggregate entered the game state.
    CharacterAggregateInstalled {
        /// Generic character aggregate.
        character: Box<CharacterAggregate>,
    },

    /// One class level and its choices were applied atomically.
    CharacterLeveledUp {
        /// Requested spell choices, including the source class.
        selection: Box<crate::LevelUpSelection>,
        /// Class level before this event.
        previous_level: u8,
        /// Class level after this event.
        current_level: u8,
        /// Replay-checked spell learning and slot recalculation events.
        magic_events: Vec<MagicEvent>,
        /// The recorded hit die roll when the player chose to roll.
        #[serde(default)]
        hit_point_roll: Option<Box<DiceRoll>>,
    },

    /// A deferred recipe choice was recorded on the character.
    CharacterRecipeChoiceSelected {
        /// Category that authorized this selection.
        category: ContentId,
        /// Selected ruleset option.
        option: ContentId,
        /// Recipe granted by the selected option.
        recipe: ContentId,
    },

    /// A missing class-feature choice was recorded on the character.
    CharacterFeatureChoiceSelected {
        /// Category authorized by the character's class progression.
        category: ContentId,
        /// Selected ruleset option.
        option: ContentId,
    },

    /// Campaign world data entered the game aggregate.
    WorldInstalled {
        /// Initial world aggregate.
        world: Box<WorldState>,
    },

    /// Begins a replay-checked scene check using Heroic Inspiration.
    SceneHeroicInspirationChosen {
        /// Content choice resolved after the reroll.
        choice: Box<crate::SceneChoiceSelection>,
        /// Original die selected for the reroll.
        die_index: usize,
        /// Resource used for the reroll.
        resource: ContentId,
        /// Resource before spending the use.
        previous_resource: crate::CharacterResource,
        /// Resource after spending the use.
        current_resource: crate::CharacterResource,
    },
    /// Begins a replay-checked investigation using Heroic Inspiration.
    InvestigationHeroicInspirationChosen {
        /// Investigation source being consulted.
        source: ContentId,
        /// Original die selected for the reroll.
        die_index: usize,
        /// Resource used for the reroll.
        resource: ContentId,
        /// Resource before spending the use.
        previous_resource: crate::CharacterResource,
        /// Resource after spending the use.
        current_resource: crate::CharacterResource,
    },
    /// Begins a replay-checked cipher check using Heroic Inspiration.
    CipherHeroicInspirationChosen {
        /// Discovered cipher being read.
        cipher: ContentId,
        /// Original die selected for the reroll.
        die_index: usize,
        /// Resource used for the reroll.
        resource: ContentId,
        /// Resource before spending the use.
        previous_resource: crate::CharacterResource,
        /// Resource after spending the use.
        current_resource: crate::CharacterResource,
    },
    /// Begins a replay-checked final exam using Heroic Inspiration.
    ExamHeroicInspirationChosen {
        /// Final exam action and selected assistance.
        command: Box<crate::ExamCommand>,
        /// Original die selected for the reroll.
        die_index: usize,
        /// Resource used for the reroll.
        resource: ContentId,
        /// Resource before spending the use.
        previous_resource: crate::CharacterResource,
        /// Resource after spending the use.
        current_resource: crate::CharacterResource,
    },
    /// Begins a replay-checked crafting roll using Heroic Inspiration.
    CraftHeroicInspirationChosen {
        /// Recipe being completed.
        recipe: ContentId,
        /// Original die selected for the reroll.
        die_index: usize,
        /// Resource used for the reroll.
        resource: ContentId,
        /// Resource before spending the use.
        previous_resource: crate::CharacterResource,
        /// Resource after spending the use.
        current_resource: crate::CharacterResource,
    },
    /// Begins a replay-checked potion analysis using Heroic Inspiration.
    PotionHeroicInspirationChosen {
        /// Unique potion instance being analyzed.
        item: crate::ItemInstanceId,
        /// Spell slot selected for the analysis.
        slot_level: u8,
        /// Original die selected for the reroll.
        die_index: usize,
        /// Resource used for the reroll.
        resource: ContentId,
        /// Resource before spending the use.
        previous_resource: crate::CharacterResource,
        /// Resource after spending the use.
        current_resource: crate::CharacterResource,
    },
    /// A visible scene choice was resolved.
    SceneChoiceResolved {
        /// Stable choice identifier.
        choice_id: String,
    },

    /// An occupant invited the character into a residence.
    ResidenceInvitationGranted {
        /// Residence and its authorized occupants at the time of invitation.
        residence: Box<crate::ResidenceDefinition>,
        /// Occupant who extended the invitation.
        occupant: ContentId,
    },

    /// A magical aging effect was applied or resisted.
    MagicalAgingResolved {
        /// Authored effect and duration.
        effect: Box<crate::MagicalAging>,
        /// The years rolled, absent when the character cannot age.
        roll: Option<Box<crate::DiceRoll>>,
    },

    /// An authored interaction with a substance was resolved.
    SubstanceInteractionResolved {
        /// Item representing the substance.
        substance: ContentId,
        /// How the character encountered it.
        interaction: crate::SubstanceInteraction,
        /// Result of the character's active features.
        reaction: crate::SubstanceReaction,
    },

    /// Ten minutes of track study revealed a creature's facts.
    CreatureTracksStudied {
        /// Facts revealed by the tracks.
        tracks: Box<crate::CreatureTracks>,
        /// Previously Hunted creature, if any.
        previous_hunted: Option<ContentId>,
        /// Whether the character chose to mark this creature as Hunted.
        mark_hunted: bool,
    },

    /// Active tracking revealed a location when the creature was within range.
    HuntedCreatureTrackingStarted {
        /// The tracking activity and its permitted observation.
        tracking: Box<crate::HuntedTracking>,
    },

    /// Concentration established a scene-local sense of magic.
    MagicSenseStarted {
        /// Sources that passed the range and barrier checks.
        sense: Box<crate::MagicSenseState>,
    },
    /// An action revealed the aura of a visible sensed source.
    MagicAuraInspected {
        /// Source whose aura was inspected.
        source: ContentId,
    },
    /// The player ended concentration on the magic sense.
    MagicSenseEnded,
    /// Looking at a scene subject resolved its light and visibility.
    VisualObservationResolved {
        /// The visible result, or an obscured observation without subject details.
        observation: Box<crate::VisualObservation>,
    },

    /// A story flag was changed by a scene effect.
    FlagChanged {
        /// Flag key.
        key: String,
        /// New flag value.
        value: i32,
    },

    /// A recipe was learned from a campaign effect.
    RecipeLearned {
        /// Recipe now known by the player character.
        recipe: ContentId,
    },
    /// Granted a campaign's named XP reward.
    ExperienceAwarded(ExperienceAward),

    /// A scene ability check was rolled and resolved.
    AbilityCheckRolled {
        /// Ability used by the check.
        ability: Ability,
        /// Difficulty class.
        dc: u8,
        /// Selected d20 face retained for compatibility with earlier save logs.
        roll: u8,
        /// Combined ability and check modifier.
        modifier: i8,
        /// Final check total.
        total: i16,
        /// Whether the check met the DC.
        success: bool,
        /// Complete d20 dice result for the tray.
        #[serde(default)]
        dice: Option<Box<DiceRoll>>,
    },

    /// A passive scene check used a fixed base of ten.
    PassiveAbilityCheckResolved(CheckResult),

    /// An opposed stealth approach selected one of the three opening routes.
    StealthOpeningResolved {
        /// The approaching character's check total.
        approach_total: i16,
        /// The observer's detection roll total.
        detection_total: i16,
        /// The resulting opening advantage.
        outcome: StealthOpeningOutcome,
    },

    /// The active scene changed after a resolved choice.
    SceneEntered {
        /// Previous scene.
        from: ContentId,
        /// New scene.
        to: ContentId,
    },

    /// A scene revealed an authored cipher.
    CipherDiscovered {
        /// Authored cipher definition.
        cipher: Box<crate::CipherDefinition>,
    },
    /// A scene taught or magically deciphered a known cipher.
    CipherAccessGranted {
        /// Discovered cipher.
        cipher: ContentId,
        /// Authored access method.
        method: crate::CipherAccess,
    },

    /// A spell was cast to reveal a particular discovered inscription.
    CipherSpellCast {
        /// Inscription revealed by the cast.
        cipher: ContentId,
        /// Validated spellcasting events, including any slot expenditure.
        magic_events: Vec<crate::MagicEvent>,
    },
    /// An Intelligence check attempted to decipher a discovered cipher.
    CipherDeciphered {
        /// Discovered cipher.
        cipher: ContentId,
        /// Check result.
        roll: Box<DiceRoll>,
        /// Position of the stored Foresight result, when used.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        foresight_index: Option<usize>,
        /// Whether the check met the author's difficulty.
        success: bool,
    },

    /// A written cipher was created using an active feature.
    CipherWritten {
        /// Complete cipher, including its creation-time difficulty.
        cipher: Box<crate::WrittenCipher>,
    },

    /// A generic dice request resolved through the gameplay stream.
    DiceRolled {
        /// Complete dice result for the tray and replay log.
        roll: Box<DiceRoll>,
    },

    /// An authored threat interrupted a long rest before recovery.
    RestInterrupted {
        /// Encounter and watch context used to resolve the interruption.
        setup: Box<crate::DuelSetup>,
    },
    /// A duel became active.
    CombatStarted {
        /// Installed combat state.
        combat: Box<CombatState>,
    },
    /// A player action was selected in combat.
    CombatActionDeclared {
        /// Selected action.
        action: CombatAction,
    },
    /// The player spent a bonus action on the second light melee weapon.
    CombatOffhandAttackStarted,
    /// A successful unarmed strike offered the Martial Artist bonus grapple.
    CombatMartialGrappleOffered,
    /// The player used or declined the offered bonus-action grapple.
    CombatMartialGrappleClosed {
        /// Whether the bonus action was spent on the grapple.
        used: bool,
    },
    /// The player released the named grapple without spending an action.
    CombatGrappleReleased {
        /// Grappled condition removed from the opponent.
        condition: ContentId,
    },
    /// A successful Takedown contest knocked the held opponent prone.
    CombatTakedownKnockedProne {
        /// Ruleset condition applied to the opponent.
        condition: ContentId,
    },
    /// A successful Martial Artist Disarm transferred the dropped item to inventory.
    CombatMartialDisarmTaken {
        /// Encounter object whose inventory definition was added.
        object: crate::HeldDuelObject,
    },
    /// The condition's d20 determined whether an action spell was delayed.
    CombatSpellCastingChecked {
        /// Spell being cast.
        spell: ContentId,
        /// Recorded casting-delay roll.
        roll: Box<DiceRoll>,
        /// Paid cast awaiting completion when the roll delayed it.
        delayed: Option<Box<crate::PendingDelayedSpell>>,
    },
    /// The player spent an action completing a previously paid spell.
    CombatDelayedSpellCompleted {
        /// Effects resolved on the completion turn.
        applications: Vec<crate::SpellEffectApplication>,
    },
    /// An enemy's condition determined whether its action spell was delayed.
    CombatHostileSpellCastingChecked {
        /// Encounter spell being cast.
        action: crate::DuelHostileSpellAction,
        /// Casting-delay d20 result.
        roll: Box<DiceRoll>,
        /// Verbal casting save resolved before this check, if required.
        casting_save: Option<crate::HostileSpellcastingSave>,
        /// Whether the spell must be completed on the next enemy turn.
        delayed: bool,
    },
    /// A targeted spell and its effects resolved as one replay-checked event.
    TargetedSpellCast(Box<TargetedSpellCast>),
    /// One content-authored enemy spell action resolved against the duel.
    CombatHostileSpellCast(Box<crate::HostileSpellCast>),
    /// The player deflected a pending hostile spell as a reaction.
    CombatHostileSpellDeflected(Box<crate::HostileSpellDeflection>),
    /// The player spent a long-rest use to resist one condition from a hostile spell.
    CombatConditionResisted {
        /// Spell that applied the resisted condition.
        source_spell: ContentId,
        /// Condition removed from the player.
        condition: ContentId,
        /// Once-per-long-rest resource consumed by the reaction.
        resource: ContentId,
        /// Resource value before the reaction.
        previous_resource: crate::CharacterResource,
        /// Resource value after the reaction.
        current_resource: crate::CharacterResource,
        /// Combat conditions before resistance.
        previous_conditions: Vec<crate::CombatCondition>,
        /// Combat conditions after resistance.
        current_conditions: Vec<crate::CombatCondition>,
    },
    /// A failed hazard save imposed an authored magical condition.
    CombatHazardConditionApplied {
        /// Hazard that imposed the condition.
        hazard: ContentId,
    },
    /// The player spent a reaction to resist a magical hazard condition.
    CombatHazardConditionResisted {
        /// Exact pending hazard reaction.
        pending: crate::PendingHazardResistance,
        /// Resource value before the reaction.
        previous_resource: crate::CharacterResource,
        /// Resource value after the reaction.
        current_resource: crate::CharacterResource,
    },
    /// The player declined one magical hazard reaction.
    CombatHazardConditionDeclined {
        /// Hazard whose condition remains active.
        hazard: ContentId,
    },
    /// An attack roll resolved against an armor class.
    CombatAttackResolved {
        /// Attacking combatant.
        attacker: CombatActor,
        /// Final attack total.
        total: i16,
        /// Defense that was tested.
        target_ac: u8,
        /// Whether the attack hit.
        hit: bool,
    },
    /// A player grapple contest resolved against the duel opponent.
    ///
    /// The enclosing combat command replay verifies the rolls, totals, and
    /// resulting condition snapshot against the ruleset and saved RNG stream.
    CombatGrappleResolved {
        /// Player's Strength (Athletics) check total.
        player_total: i16,
        /// Opponent's chosen Strength (Athletics) or Dexterity (Acrobatics) total.
        opponent_total: i16,
        /// Ability selected for the opponent's contest.
        opponent_ability: ContentId,
        /// Whether the player won the contest; ties keep the current state.
        success: bool,
        /// Conditions before the grapple attempt.
        previous_conditions: Vec<crate::CombatCondition>,
        /// Conditions after the grapple attempt.
        current_conditions: Vec<crate::CombatCondition>,
    },
    /// A ruleset-defined creature charm action resolved against the duel opponent.
    ///
    /// Replay verifies the feature, resource snapshots, save, and resulting
    /// condition list against the active ruleset and saved random stream.
    CombatCharmResolved {
        /// Feature whose typed charm action was used.
        feature: ContentId,
        /// Long-rest resource consumed by the action.
        resource: ContentId,
        /// Resource amount before the action.
        previous_resource: crate::CharacterResource,
        /// Resource amount after the action.
        current_resource: crate::CharacterResource,
        /// Opponent's saving throw.
        roll: Box<DiceRoll>,
        /// Saving throw DC from the feature's formula.
        dc: u8,
        /// Whether the opponent succeeded on the save.
        success: bool,
        /// Combat conditions before the save result was applied.
        previous_conditions: Vec<crate::CombatCondition>,
        /// Combat conditions after the save result was applied.
        current_conditions: Vec<crate::CombatCondition>,
    },
    /// A beast-calming check spent a resource and optionally imposed calm.
    CombatBeastCalmed {
        /// Feature used for the attempt.
        feature: ContentId,
        /// Resource spent on the attempt.
        resource: ContentId,
        /// Resource before the attempt.
        previous_resource: crate::CharacterResource,
        /// Resource after the attempt.
        current_resource: crate::CharacterResource,
        /// Wisdom (Magical Creatures) check.
        roll: Box<DiceRoll>,
        /// Difficulty of the check.
        dc: u8,
        /// Whether the check succeeded.
        success: bool,
        /// Conditions before the attempt.
        previous_conditions: Vec<crate::CombatCondition>,
        /// Conditions after the attempt.
        current_conditions: Vec<crate::CombatCondition>,
    },
    /// Conditions that end when a player-caused damage event harms the opponent.
    CombatConditionsEndedByDamage {
        /// Conditions before damage ended the matching effects.
        previous_conditions: Vec<crate::CombatCondition>,
        /// Conditions after ending effects whose rules say harm breaks them.
        current_conditions: Vec<crate::CombatCondition>,
    },
    /// A player disarm contest resolved against one opponent-held object.
    ///
    /// Replay recomputes the player and opponent checks, then verifies the
    /// held-object and dropped-object snapshots before changing combat state.
    CombatDisarmResolved {
        /// Object selected from the opponent's held-object list.
        object: crate::HeldDuelObject,
        /// Player's Strength (Athletics) check total.
        player_total: i16,
        /// Opponent's chosen Strength or Dexterity check total.
        opponent_total: i16,
        /// Ability selected for the opponent's defense check.
        opponent_ability: ContentId,
        /// Roll mode applied to the opponent's defense check.
        #[serde(default)]
        opponent_mode: crate::RollMode,
        /// Whether the player won the contest; ties keep the object.
        success: bool,
        /// Opponent-held objects before the contest.
        previous_held_objects: Vec<crate::HeldDuelObject>,
        /// Opponent-held objects after the contest.
        current_held_objects: Vec<crate::HeldDuelObject>,
        /// Duel objects on the ground before the contest.
        previous_dropped_objects: Vec<crate::DroppedDuelObject>,
        /// Duel objects on the ground after the contest.
        current_dropped_objects: Vec<crate::DroppedDuelObject>,
    },
    /// A player resolved a pack-configured skill check to stabilize a downed
    /// combatant carrying the named condition.
    CombatStabilizationCheckResolved {
        /// Active condition that granted the check.
        condition: ContentId,
        /// Check total after ability, proficiency, and skill modifiers.
        total: i16,
        /// Difficulty class configured by the ruleset.
        dc: u8,
        /// Whether the check succeeded.
        success: bool,
        /// Target hit points before resolving the check.
        previous_hit_points: i32,
        /// Target hit points after resolving the check.
        current_hit_points: i32,
    },
    /// A grappled opponent and the player rolled a new escape contest.
    GrappleEscapeContestResolved {
        /// Grappled condition being tested.
        condition: ContentId,
        /// Ability chosen by the opponent for its escape check.
        opponent_ability: ContentId,
        /// Opponent's Strength (Athletics) or Dexterity (Acrobatics) check.
        opponent_check: Box<DiceRoll>,
        /// Grappler's Strength (Athletics) check.
        player_check: Box<DiceRoll>,
        /// Whether the opponent beat the player's check and escaped.
        success: bool,
    },
    /// An attack hit and is paused while the player can use a reaction.
    CombatReactionOffered {
        /// Saved attack data and currently available reaction spells.
        pending: Box<crate::PendingEnemyAttack>,
    },
    /// A hostile spell was paused for a possible spell reaction.
    CombatHostileSpellReactionOffered {
        /// Spell cast facts and the original targeted/area combatants.
        pending: Box<crate::PendingEnemySpell>,
    },
    /// The player declined the current combat reaction window.
    CombatReactionDeclined,
    /// A specific reaction prompt was answered.
    CombatReactionChosen {
        /// ID of the answered prompt.
        prompt: u64,
        /// The validated reaction command.
        command: Box<crate::GameCommand>,
    },
    /// A potentially surprised player either resisted surprise or skipped the opening turn.
    CombatOpeningSurpriseResolved {
        /// Whether a conscious character's feature prevented surprise.
        prevented: bool,
    },
    /// A battlefield hazard affected the player at its initiative entry.
    CombatHazardActivated {
        /// Authored hazard ID.
        hazard: ContentId,
        /// Whether the saving throw succeeded.
        saved: bool,
        /// One-use saving throw penalty consumed by this hazard, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        penalty_condition: Option<ContentId>,
        /// Roll for the consumed saving throw penalty, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        penalty_roll: Option<Box<DiceRoll>>,
    },
    /// The opponent selected a legal action using its authored policy.
    CombatAiDecision {
        /// Scores, selected index, and any random tie break.
        decision: crate::AiDecision,
    },
    /// The opponent entered the next authored boss phase.
    CombatBossPhaseChanged {
        /// Previously active phase, if any.
        previous: Option<ContentId>,
        /// Newly active phase.
        current: ContentId,
    },
    /// An explicit boss phase entry effect restored hit points.
    CombatBossHealed {
        /// Phase that supplied the effect.
        phase: ContentId,
        /// Hit points before entry healing.
        previous_hp: i32,
        /// Hit points after entry healing.
        current_hp: i32,
    },
    /// A boss phase cleared an authored condition from the opponent.
    CombatBossConditionCleared {
        /// Phase that supplied the effect.
        phase: ContentId,
        /// Condition removed from the opponent, if present.
        condition: ContentId,
    },
    /// A boss phase applied a timed condition to the opponent.
    CombatBossConditionApplied {
        /// Phase that supplied the effect.
        phase: ContentId,
        /// Complete condition snapshot from the authored effect.
        condition: CombatCondition,
    },
    /// The player prepared a counter with an action.
    CombatCounterPrepared {
        /// Authored counter tag.
        counter: ContentId,
    },
    /// A prepared counter was used against a hostile cast.
    CombatCounterResolved {
        /// Authored counter tag.
        counter: ContentId,
        /// Spell that triggered the reaction.
        spell: ContentId,
        /// Ability check roll.
        roll: Box<DiceRoll>,
        /// Whether the spell was interrupted.
        success: bool,
    },
    /// Damage changed the opponent's morale.
    CombatMoraleChanged {
        /// Previous morale.
        previous: u16,
        /// Current morale.
        current: u16,
        /// Opponent hit points used for this evaluation.
        hit_points: i32,
    },
    /// Completing an authored objective reduced the opponent's morale.
    CombatMoraleObjectiveLost {
        /// Completed objective that caused the loss.
        objective: ContentId,
        /// Previous morale.
        previous: u16,
        /// Morale after the loss.
        current: u16,
    },
    /// An intimidation attempt was resolved.
    CombatIntimidationResolved {
        /// Whether the check succeeded.
        success: bool,
        /// Opponent morale after the attempt.
        morale: u16,
    },
    /// The opponent offered to surrender.
    CombatSurrenderOffered,
    /// The player requested the opponent's terms.
    CombatSurrenderTermsRequested {
        /// Authored terms.
        terms: String,
    },
    /// The player accepted or refused the offer.
    CombatSurrenderResolved {
        /// The player's response.
        response: crate::SurrenderResponse,
    },
    /// The opponent demanded that the player surrender.
    CombatPlayerSurrenderDemanded,
    /// The player responded to the opponent's demand.
    CombatPlayerSurrenderResponded {
        /// Whether the player accepted the demand.
        accepted: bool,
    },
    /// The player disabled a nearby interaction.
    CombatInteractableUsed {
        /// Authored interaction ID.
        interactable: ContentId,
    },
    /// The opponent disabled a protected interaction.
    CombatOpponentDisabledTarget {
        /// Authored interaction ID.
        target: ContentId,
    },
    /// A temporary helper was called.
    CombatSummonCalled {
        /// Authored helper identifier.
        summon: ContentId,
        /// Position and expiry at the time of the call.
        ally: crate::SummonedAlly,
    },
    /// A temporary helper's duration ended.
    CombatSummonExpired {
        /// Authored helper identifier.
        summon: ContentId,
    },
    /// The player dismissed a temporary helper.
    CombatSummonDismissed {
        /// Authored helper identifier.
        summon: ContentId,
    },
    /// A called helper operated a nearby interaction.
    CombatSummonInteraction {
        /// Authored helper identifier.
        summon: ContentId,
        /// Interaction operated by the helper.
        interactable: ContentId,
    },
    /// An encounter objective was completed.
    CombatObjectiveCompleted {
        /// Authored objective ID.
        objective: ContentId,
    },
    /// The opposing timed objective advanced one step.
    CombatThreatAdvanced {
        /// Authored threat identifier.
        threat: ContentId,
        /// Completed steps.
        step: u16,
    },
    /// Direct sunlight damaged the player at the start of their turn.
    CombatSunlightDamageApplied {
        /// Round in which the turn began.
        round: u32,
        /// Damage after limiting it to the player's remaining hit points.
        amount: i32,
        /// Player hit points after the damage.
        remaining_hp: i32,
        /// Save to retain concentration after nonlethal damage.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        concentration_save: Option<Box<crate::ConcentrationSave>>,
    },
    /// Damage was applied to a combatant.
    CombatDamageApplied {
        /// Damaged combatant.
        target: CombatTarget,
        /// Damage after the roll.
        amount: i32,
        /// Remaining hit points.
        remaining_hp: i32,
        /// Save to retain concentration after nonlethal damage to the caster.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        concentration_save: Option<Box<crate::ConcentrationSave>>,
        /// Typed adjustment used for an enemy basic attack, when present.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        damage_adjustment: Option<Box<CombatDamageAdjustment>>,
    },
    /// The player's one-use item was consumed.
    CombatItemConsumed,
    /// A first-level spell slot was spent.
    CombatSpellSlotSpent {
        /// Slot level spent.
        level: u8,
    },
    /// The player recovered hit points from an item.
    CombatPlayerHealed {
        /// New player hit points.
        hp: i32,
    },
    /// A feature revealed the opponent's hit points at the time of the action.
    CombatHitPointsSensed {
        /// Current hit points of the observed opponent.
        hit_points: i32,
    },
    /// The player spent a Hit Die and a Magical Adrenaline use to heal.
    MagicalAdrenalineUsed {
        /// Hit Die result, including the Constitution modifier.
        roll: Box<crate::DiceRoll>,
        /// Hit Die pool before the use.
        previous_hit_dice: crate::CharacterResource,
        /// Hit Die pool after the use.
        current_hit_dice: crate::CharacterResource,
        /// Magical Adrenaline uses before the use.
        previous_uses: crate::CharacterResource,
        /// Magical Adrenaline uses after the use.
        current_uses: crate::CharacterResource,
        /// Player hit points before healing.
        previous_hp: i32,
        /// Player hit points after healing.
        current_hp: i32,
    },
    /// A class feature restored hit points as a bonus action.
    ClassHealingUsed {
        /// Feature that supplied the healing.
        feature: ContentId,
        /// Display name of the feature.
        feature_title: String,
        /// Healing die and class-level bonus.
        roll: Box<crate::DiceRoll>,
        /// Resource before spending a use.
        previous_resource: crate::CharacterResource,
        /// Resource after spending a use.
        current_resource: crate::CharacterResource,
        /// Hit points before healing.
        previous_hp: i32,
        /// Hit points after healing.
        current_hp: i32,
    },
    /// An escape check resolved.
    CombatEscapeResolved {
        /// Final escape total.
        total: i16,
        /// Escape DC.
        dc: u8,
        /// Whether the escape succeeded.
        success: bool,
    },
    /// A combat round completed.
    CombatRoundAdvanced {
        /// New round number.
        round: u32,
    },
    /// The player spent an action maintaining the listed dedicated spells.
    DedicationMaintained {
        /// Active dedicated spells that remain in force.
        spells: Vec<ContentId>,
    },
    /// The listed dedicated spells ended when their upkeep action was skipped.
    DedicationEnded {
        /// Dedicated spell sources whose conditions were removed.
        spells: Vec<ContentId>,
    },
    /// A combatant made a turn-timed save against an active condition.
    CombatConditionSaveResolved {
        /// Combatant that made the save.
        target: CombatTarget,
        /// Condition being tested.
        condition: ContentId,
        /// Recorded save roll.
        roll: Box<DiceRoll>,
        /// DC captured when the condition was applied.
        dc: u8,
        /// Turn timing of the recorded save.
        #[serde(default)]
        timing: crate::ConditionSaveTiming,
        /// Condition whose one-use penalty was consumed by this save, when any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        penalty_condition: Option<ContentId>,
        /// One-use penalty die rolled from another active condition, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        penalty_roll: Option<Box<DiceRoll>>,
        /// Whether the condition ended on this save.
        success: bool,
    },
    /// A combatant resolved a condition's save triggered by moving.
    CombatConditionMovementSaveResolved {
        /// Combatant that moved and made the save.
        target: CombatTarget,
        /// Active condition that triggered the save.
        condition: ContentId,
        /// Recorded Dexterity or other authored saving throw.
        roll: Box<DiceRoll>,
        /// DC captured when the condition was applied.
        dc: u8,
        /// Condition whose one-use penalty was consumed by this save, when any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        penalty_condition: Option<ContentId>,
        /// One-use penalty die rolled from another active condition, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        penalty_roll: Option<Box<DiceRoll>>,
        /// Whether the combatant succeeded on the save.
        success: bool,
    },
    /// The caster used the damage action granted by a sustained spell.
    SustainedSpellActionResolved {
        /// Source condition providing the action.
        condition: ContentId,
        /// Opponent's damage saving throw.
        save: Box<DiceRoll>,
        /// DC carried from the original cast.
        dc: u8,
        /// Whether the damage is halved.
        success: bool,
        /// Type of damage dealt.
        damage_type: ContentId,
    },
    /// The opponent spent its turn trying to escape a sustained condition.
    CombatConditionEscapeResolved {
        /// Condition the opponent attempted to escape.
        condition: ContentId,
        /// Strength or other authored ability check.
        check: Box<DiceRoll>,
        /// DC carried from the original cast.
        dc: u8,
        /// Whether the opponent broke free.
        success: bool,
    },
    /// The opponent spent its action to remove a condition that allows action removal.
    CombatConditionRemovedByAction {
        /// Combatant whose condition was removed.
        target: CombatTarget,
        /// Condition removed by spending the action.
        condition: ContentId,
        /// Condition title shown in the combat log.
        condition_title: String,
        /// Conditions before the action.
        previous_conditions: Vec<CombatCondition>,
        /// Conditions after removing the selected condition.
        remaining_conditions: Vec<CombatCondition>,
    },
    /// The player released concentration or dedication without using an action.
    ConcentrationReleased,
    /// A participant changed separation using voluntary movement.
    CombatMoved {
        /// Participant that moved.
        actor: CombatActor,
        /// Separation before moving.
        previous_distance_feet: u16,
        /// Separation after moving.
        current_distance_feet: u16,
        /// Movement spent by the participant, when recorded by this runtime.
        ///
        /// Older event logs omit this value; replay treats those moves as
        /// having spent the participant's full available movement.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        movement_spent_feet: Option<u16>,
    },
    /// A combatant spent movement to end Prone without moving to another position.
    CombatStoodUp {
        /// Participant that stood.
        actor: CombatActor,
        /// Movement charged for standing.
        movement_spent_feet: u16,
    },
    /// The duel reached a terminal result.
    CombatEnded {
        /// Terminal outcome.
        outcome: CombatOutcome,
        /// Setup is retained in the event for replay and diagnostics.
        setup: Box<DuelSetup>,
    },

    /// Raw RNG values consumed while selecting journey events.
    RandomValuesConsumed {
        /// Number of random values consumed.
        count: u64,
    },
    /// The world clock advanced, refreshing daily resources at day boundaries.
    ClockAdvanced {
        /// Elapsed minutes.
        minutes: u32,
    },
    /// One minute passed while the player cast a ritual spell.
    ///
    /// The embedded clock events are replay-checked and applied before the
    /// spell effect. Keeping them in one event prevents a ritual from resolving
    /// without its time cost.
    RitualCastingTimeElapsed {
        /// Ritual spell being cast.
        spell: ContentId,
        /// World minute before the ritual time passed.
        previous_minute: u64,
        /// World minute after the ritual time passed.
        current_minute: u64,
        /// Clock and schedule events caused by the minute.
        clock_events: Vec<GameEvent>,
    },
    /// The player ended one finite world condition with an action.
    WorldConditionDismissed {
        /// Condition selected by the player.
        condition: ContentId,
        /// World conditions before dismissal.
        previous_conditions: Vec<CombatCondition>,
        /// World conditions after dismissal.
        current_conditions: Vec<CombatCondition>,
    },
    /// A journey was installed in the world state.
    JourneyStarted {
        /// Runtime journey with saved event selections.
        journey: Box<JourneyState>,
    },
    /// One journey segment completed.
    JourneyAdvanced {
        /// Completed segments.
        progress: u32,
        /// Total route segments.
        distance: u32,
    },
    /// A selected travel event fired.
    TravelEventTriggered {
        /// Segment that produced the event.
        segment: u32,
        /// Authored travel event.
        event: TravelEventSetup,
    },
    /// A clock-based story hook fired.
    ScheduleHookTriggered {
        /// Authored schedule hook.
        hook: ScheduleHookSetup,
    },
    /// The player arrived at a destination.
    TravelCompleted {
        /// Destination location.
        location: ContentId,
        /// Destination rest permission.
        can_rest: bool,
    },
    /// Begins a replay-checked batch of long-rest and spell-preparation events.
    LongRestPreparation {
        /// The prepared spell list selected for this rest.
        spells: Vec<ContentId>,
    },
    /// Begins a replay-checked long rest with a class cantrip exchange.
    LongRestCantripExchange {
        /// Prepared spells, when the class uses preparation.
        spells: Option<Vec<ContentId>>,
        /// The requested class cantrip exchange.
        exchange: crate::LongRestCantripExchange,
    },
    /// Begins a replay-checked long rest that replaces a mastered spell.
    LongRestMasteryExchange {
        /// Prepared spells after the exchange, when applicable.
        spells: Option<Vec<ContentId>>,
        /// The mastered spell exchange.
        exchange: crate::LongRestMasteryExchange,
        /// An independently permitted class cantrip exchange.
        cantrip: Option<crate::LongRestCantripExchange>,
    },
    /// The player completed a rest action.
    Rested {
        /// Recovered player hit points.
        hp: i32,
        /// Exhaustion levels before the rest, when the active ruleset models them.
        #[serde(default)]
        previous_exhaustion_levels: Option<u8>,
        /// Exhaustion levels after the rest, when recovery conditions were met.
        #[serde(default)]
        exhaustion_levels: Option<u8>,
        /// Food and drink stack quantities consumed during the rest.
        #[serde(default)]
        provisions: BTreeMap<ContentId, (u32, u32)>,
        /// Long-rest resources restored from the active ruleset.
        #[serde(default)]
        resources: BTreeMap<ContentId, crate::CharacterResource>,
        /// Spell slots restored by the rest.
        #[serde(default)]
        spell_slots: BTreeMap<u8, crate::CharacterResource>,
        /// Temporary slots remaining after the long-rest expiry rule.
        #[serde(default)]
        temporary_spell_slots: BTreeMap<u8, u8>,
    },
    /// The player completed a one-hour short rest.
    ShortRested {
        /// Short-rest resources restored from the active ruleset.
        #[serde(default)]
        resources: BTreeMap<ContentId, crate::CharacterResource>,
    },
    /// A short rest spent Hit Dice to heal.
    ShortRestHitDice {
        /// Requested spell-slot recovery during the same rest.
        slots: BTreeMap<u8, u8>,
        /// Individual Hit Die healing rolls.
        rolls: Vec<crate::DiceRoll>,
        /// Optional replacement rolls for eligible original dice.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        rerolls: Vec<crate::HitDieReroll>,
        /// Hit Dice before the rest.
        previous_hit_dice: crate::CharacterResource,
        /// Hit Dice after the rest.
        current_hit_dice: crate::CharacterResource,
        /// Hit points before the rest.
        previous_hp: i32,
        /// Hit points after the rest.
        current_hp: i32,
    },
    /// One Hit Die was committed during an unfinished short rest.
    ShortRestHitDieSpent {
        /// The individual healing roll.
        roll: Box<crate::DiceRoll>,
        /// Optional replacement for this die.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        rerolls: Vec<crate::HitDieReroll>,
        /// Hit Dice before spending this die.
        previous_hit_dice: crate::CharacterResource,
        /// Hit Dice after spending this die.
        current_hit_dice: crate::CharacterResource,
        /// Hit points before healing.
        previous_hp: i32,
        /// Hit points after healing.
        current_hp: i32,
    },
    /// Begins a replay-checked short rest with a prepared-spell exchange.
    ShortRestSpellExchange {
        /// The requested spell exchange.
        exchange: crate::ShortRestSpellExchange,
        /// Number of Hit Dice spent during the same rest.
        hit_dice: u8,
        /// Spell-slot recovery during the same rest.
        slots: BTreeMap<u8, u8>,
    },
    /// Begins a replay-checked short rest and records the slot recovery.
    ShortRestSlotRecovery {
        /// Number of slots recovered at each level.
        slots: BTreeMap<u8, u8>,
        /// Single-use recovery resource.
        resource: ContentId,
        /// Resource before recovery.
        previous_resource: crate::CharacterResource,
        /// Resource after recovery.
        current_resource: crate::CharacterResource,
        /// Permanent slots before recovery.
        previous_slots: BTreeMap<u8, crate::CharacterResource>,
        /// Permanent slots after recovery.
        current_slots: BTreeMap<u8, crate::CharacterResource>,
    },

    /// A stack inventory command was resolved or rejected.
    Item(Box<ItemEvent>),

    /// A spellcasting command was resolved or rejected.
    Magic(Box<Vec<MagicEvent>>),

    /// Flexible Casting changed Sorcery Points and spell-slot availability.
    FlexibleCastingResolved {
        /// Replay-checked resource and slot snapshots.
        resolution: Box<FlexibleCastingResolution>,
    },

    /// A recipe was completed or rejected by the crafting rules.
    Crafting(Box<CraftingEvent>),

    /// A potion was destroyed and its recipe may have been learned.
    PotionDeconstructed(Box<crate::PotionDeconstructionResolution>),

    /// A carried magic item was identified by the accompanying spell cast.
    MagicItemIdentified {
        /// Identified instance.
        item: crate::ItemInstanceId,
        /// Spell slot used to identify it.
        slot_level: u8,
        /// Definition revealed to the character, retained after the item leaves inventory.
        /// Older events can recover this from a still-carried instance.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        definition: Option<ContentId>,
    },

    /// A puzzle action changed its instance and any associated costs or flags.
    PuzzleChanged(Box<crate::PuzzleTransition>),
    /// A verified exam preparation or final result.
    ExamChanged(Box<crate::ExamTransition>),

    /// Quest progress changed through a replay-checked root command.
    QuestSchool(Box<crate::QuestSchoolEvent>),
}

/// Resistance facts recorded when a typed basic attack damages a duel combatant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatDamageAdjustment {
    /// Damage type used by the attack.
    pub damage_type: crate::ContentId,
    /// Rolled damage before resistance.
    pub rolled_damage: i32,
    /// Whether the target's active resistance rules reduced this damage type.
    pub resisted: bool,
    /// Whether one active vulnerability doubled this damage type.
    #[serde(default)]
    pub vulnerable: bool,
    /// Whether an active immunity prevented this damage type.
    #[serde(default)]
    pub immune: bool,
}

/// Condition that controls whether a choice is available.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SceneCondition {
    /// Entry is permitted under the residence's invitation rule.
    ResidenceEntryAllowed(Box<crate::ResidenceDefinition>),
    /// A visible magical source has been sensed in this scene.
    MagicSensed(ContentId),
    /// The player is concentrating on a scene-local magic sense.
    MagicSenseActive,
    /// Requires an authored time or calendar condition.
    Time(crate::simulation::DialogueTimeCondition),
    /// Requires an active journey at the selected pace.
    TravelPaceIs(crate::TravelPace),
    /// Requires a remembered action, optionally discussed.
    HasMemory {
        /// Actor holding the memory.
        actor: ContentId,
        /// Memory meaning.
        memory: ContentId,
        /// When true, at least one occurrence must have been discussed.
        discussed: bool,
    },
    /// Requires a number of occurrences of a remembered action.
    MemoryCountAtLeast {
        /// Actor holding the memories.
        actor: ContentId,
        /// Memory meaning to count.
        memory: ContentId,
        /// Minimum number of occurrences, including discussed memories.
        minimum: u16,
    },
    /// Requires a remembered action with the given emotional context.
    MemoryEmotion {
        /// Actor holding the memory.
        actor: ContentId,
        /// Emotional context to match.
        emotion: crate::MemoryEmotion,
    },
    /// Requires the actor's derived attitude to meet an inclusive band.
    AttitudeAtLeast {
        /// Actor whose attitude is evaluated.
        actor: ContentId,
        /// Lowest acceptable attitude.
        band: crate::AttitudeBand,
    },
    /// Requires a faction's public reputation to meet an inclusive threshold.
    FactionReputationAtLeast {
        /// Faction to inspect.
        faction: ContentId,
        /// Required reputation.
        minimum: i16,
    },
    /// Requires a subgroup to hold an explicitly selected leadership position.
    FactionLeader {
        /// Parent faction.
        faction: ContentId,
        /// Required leadership group.
        group: ContentId,
    },
    /// Requires the character to have an active ruleset feature.
    HasFeature(ContentId),
    /// Requires this individual creature to be marked as Hunted.
    HuntedCreature(ContentId),
    /// Requires the character to speak a ruleset-defined language.
    SpeaksLanguage(ContentId),
    /// Requires a named condition on the player.
    ConditionActive(ContentId),
    /// Requires a story flag to equal a value.
    FlagEquals {
        /// Flag key.
        key: String,
        /// Required value.
        value: i32,
    },
}

/// State change caused by a resolved scene choice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SceneEffect {
    /// An observer uses an action to inspect a drastic, described magical change.
    InspectDrasticDisguise {
        /// Active appearance-changing condition to inspect.
        condition: ContentId,
        /// Observer performing the action.
        observer: ContentId,
        /// Display name of the observer.
        name: String,
        /// Observer's Intelligence (Investigation) modifier.
        investigation_modifier: i16,
    },
    /// Apply a temporary increase to the character’s age.
    MagicalAging {
        /// Authored source, dice, and duration.
        effect: Box<crate::MagicalAging>,
    },
    /// Interact with a substance. A repelled approach stays in the current scene.
    InteractWithSubstance {
        /// Item representing the substance.
        substance: ContentId,
        /// How the character encounters it.
        interaction: crate::SubstanceInteraction,
    },
    /// An occupant extends an invitation in a standalone scene choice.
    InviteToResidence {
        /// Residence that may be entered.
        residence: Box<crate::ResidenceDefinition>,
        /// Occupant extending the invitation.
        occupant: ContentId,
    },
    /// Look at an authored subject under the given ambient light.
    ObserveInLight {
        /// Light at the subject's position.
        light: crate::AmbientLight,
        /// Distance from the observer.
        distance_feet: u16,
        /// Subject whose details are revealed when visible.
        subject: Box<crate::VisualSubject>,
    },
    /// Sense the authored magical sources in this scene.
    SenseMagic {
        /// Magical sources and their positions relative to the player.
        sources: Vec<crate::MagicSource>,
    },
    /// Use an action to inspect a visible sensed source.
    InspectMagic {
        /// Source whose aura is inspected.
        source: ContentId,
    },
    /// End concentration on the current magic sense.
    EndMagicSense,
    /// Study a beast or dark being's tracks for ten minutes.
    StudyCreatureTracks {
        /// Authored facts about the individual creature.
        tracks: Box<crate::CreatureTracks>,
        /// Whether to mark this creature as Hunted after studying.
        mark_hunted: bool,
    },
    /// Begin tracking a Hunted creature at an authored scene-relative location.
    TrackHuntedCreature {
        /// Individual creature being followed.
        creature: ContentId,
        /// Its current position relative to the observer.
        location: crate::CreatureLocation,
    },
    /// Sets a story flag.
    SetFlag {
        /// Flag key.
        key: String,
        /// New value.
        value: i32,
    },
    /// Adds a delta to a story flag.
    AddFlag {
        /// Flag key.
        key: String,
        /// Value delta.
        amount: i32,
    },
    /// Reveal an authored cipher's encoded text.
    DiscoverCipher {
        /// Cipher written by a character in the campaign.
        cipher: Box<crate::CipherDefinition>,
    },
    /// Grant access after an authored lesson.
    GrantCipherAccess {
        /// Previously discovered cipher.
        cipher: ContentId,
        /// Taught. Checks and magic use their respective commands.
        method: crate::CipherAccess,
    },
    /// Adds a campaign recipe to the character's known recipes.
    LearnRecipe {
        /// Recipe to learn.
        recipe: ContentId,
    },
    /// Grants a named XP reward from the active ruleset's experience catalog.
    AwardExperience {
        /// Reward to grant once in this run.
        reward: ContentId,
    },
}

/// Situations that may be named on an authored ability check.
///
/// Tags let passive rules apply to checks with matching narrative intent
/// without relying on choice text or other UI presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AbilityCheckTag {
    /// Resolve the check using a passive score instead of rolling a d20.
    Passive,
    /// The check searches for the presence of a secret door.
    DetectSecretDoor,
    /// The check is made to soothe or reduce someone's pain.
    EasePain,
    /// The check is made to help someone stay composed.
    MaintainComposure,
    /// The check is made to track a creature marked as Hunted.
    TrackHuntedCreature,
    /// The check is made to recall information about a creature marked as Hunted.
    RecallHuntedCreature,
    /// The check is made to detect Dark magic.
    DetectDarkMagic,
    /// The check is made to detect a Dark wizard.
    DetectDarkWizard,
    /// The check is made to grapple a creature.
    Grapple,
    /// The check is made to disarm a creature.
    Disarm,
    /// The check relies on the sense of smell.
    Smell,
    /// A sight-based Perception check under authored ambient light.
    SightInLight {
        /// Light at the subject's position.
        light: crate::AmbientLight,
        /// Distance to the subject in feet.
        distance_feet: u16,
    },
    /// The observer is standing in direct sunlight during a sight-based check.
    ObserverInDirectSunlight,
    /// The character is trying to pass as another person.
    Impersonation,
    /// The character is trying to intimidate an opponent.
    Intimidation,
    /// The check is made to calm a hostile beast.
    CalmBeast,
}

/// Additional data for a scene check opposed by an observer's detection roll.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StealthOpeningDefinition {
    /// Scene entered when the approach meets detection by fewer than five points.
    pub partial_target: ContentId,
}

/// The outcome of an opposed stealth opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StealthOpeningOutcome {
    /// The approach exceeds detection by at least five.
    Undetected,
    /// The approach meets detection by zero to four.
    Partial,
    /// The observer detects the approach.
    Detected,
}

impl StealthOpeningOutcome {
    /// Determines the opening from the two rolled totals.
    #[must_use]
    pub fn from_totals(approach: i16, detection: i16) -> Self {
        match i32::from(approach) - i32::from(detection) {
            5.. => Self::Undetected,
            0..=4 => Self::Partial,
            _ => Self::Detected,
        }
    }
}

/// Definition of a visible ability check in content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbilityCheckDefinition {
    /// Ability used for the roll.
    pub ability: Ability,
    /// Optional skill that qualifies the check for proficiency-based effects.
    #[serde(default)]
    pub skill: Option<ContentId>,
    /// Narrative situations used by passive ability-check effects.
    #[serde(default)]
    pub tags: Vec<AbilityCheckTag>,
    /// Difficulty class, or the observer's passive detection score for a stealth opening.
    pub dc: u8,
    /// Optional opposed stealth opening for a scene choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stealth: Option<StealthOpeningDefinition>,
    /// Advantage or disadvantage applied to the d20.
    #[serde(default)]
    pub mode: RollMode,
    /// Additional check modifier before the DC comparison.
    #[serde(default)]
    pub modifier: i16,
    /// Scene entered on success.
    pub success_target: Option<ContentId>,
    /// Scene entered on failure.
    pub failure_target: Option<ContentId>,
}

/// The last resolved ability check shown by the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckResult {
    /// Ability used for the roll.
    pub ability: Ability,
    /// Difficulty class.
    pub dc: u8,
    /// Complete d20 dice result.
    #[serde(default)]
    pub dice: Option<DiceRoll>,
    /// Selected d20 face retained for compatibility with earlier save logs.
    pub roll: u8,
    /// Combined ability and check modifier.
    pub modifier: i8,
    /// Final check total.
    pub total: i16,
    /// Whether the check succeeded.
    pub success: bool,
}

#[cfg(test)]
mod tests {
    use super::{AbilityCheckDefinition, GameEvent};
    use crate::CombatActor;

    #[test]
    fn old_ability_check_payload_defaults_to_no_named_skill() {
        let check: AbilityCheckDefinition = ron::from_str(
            "(ability: Intelligence, dc: 12, success_target: None, failure_target: None)",
        )
        .expect("older scene checks omit the optional skill");

        assert_eq!(check.skill, None);
        assert!(check.tags.is_empty());
        assert!(check.stealth.is_none());
    }

    #[test]
    fn stealth_opening_margins_include_both_boundaries() {
        use super::StealthOpeningOutcome::{Detected, Partial, Undetected};
        assert_eq!(super::StealthOpeningOutcome::from_totals(9, 10), Detected);
        assert_eq!(super::StealthOpeningOutcome::from_totals(10, 10), Partial);
        assert_eq!(super::StealthOpeningOutcome::from_totals(14, 10), Partial);
        assert_eq!(
            super::StealthOpeningOutcome::from_totals(15, 10),
            Undetected
        );
        assert_eq!(
            super::StealthOpeningOutcome::from_totals(i16::MAX, i16::MIN),
            Undetected
        );
    }

    #[test]
    fn old_movement_events_default_to_legacy_full_turn_movement() {
        let event: GameEvent = ron::from_str(
            "CombatMoved(actor: Player, previous_distance_feet: 15, current_distance_feet: 45)",
        )
        .expect("older movement events omit their spent movement value");

        assert!(matches!(
            event,
            GameEvent::CombatMoved {
                actor: CombatActor::Player,
                movement_spent_feet: None,
                ..
            }
        ));
    }

    #[test]
    fn old_rest_event_defaults_to_no_exhaustion_and_no_provisions() {
        let event: GameEvent = ron::from_str(
            "Rested(hp: 8, resources: {}, spell_slots: {}, temporary_spell_slots: {})",
        )
        .expect("older rest events omit exhaustion and provision snapshots");

        assert!(matches!(
            event,
            GameEvent::Rested {
                previous_exhaustion_levels: None,
                exhaustion_levels: None,
                provisions,
                ..
            } if provisions.is_empty()
        ));
    }
}
