//! Authored scene conditions, effects, and check definitions.

use crate::{Ability, ContentId, DiceRoll, RollMode};
use serde::{Deserialize, Serialize};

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
