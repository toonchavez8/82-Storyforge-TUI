//! Serializable gameplay events and their recorded snapshots.

use std::collections::BTreeMap;

use super::{CheckResult, StealthOpeningOutcome};
use crate::{
    Ability, CharacterAggregate, CombatAction, CombatActor, CombatCondition, CombatOutcome,
    CombatState, CombatTarget, ContentId, CraftingEvent, DiceRoll, DuelSetup, EquipmentSlot,
    FlexibleCastingResolution, ItemEvent, JourneyState, MagicEvent, Money, PlayerCharacter,
    ScheduleHookSetup, TargetedSpellCast, TimedConditionEndTrigger, TravelEventSetup, WorldState,
};
use serde::{Deserialize, Serialize};

fn legacy_beast_whisperer_target() -> CombatTarget {
    CombatTarget::Enemy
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
    /// A stored result was chosen for an added opponent's pending attack.
    ForesightAdditionalOpponentAttackChosen {
        /// Stable identity of the opponent whose attack is being replaced.
        attacker: crate::OpponentId,
        /// Position in the current Foresight pool.
        roll_index: usize,
    },
    /// A stored Foresight result was chosen for an added opponent's condition save.
    ForesightAdditionalOpponentConditionSaveChosen {
        /// Stable identity of the opponent whose save is being replaced.
        attacker: crate::OpponentId,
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

    /// Creation currency was added to the campaign wallet.
    CharacterStartingMoneyGranted {
        /// Currency supplied by the installed character aggregate.
        amount: Money,
        /// Wallet balance before applying the grant.
        previous: Money,
        /// Wallet balance after applying the grant.
        current: Money,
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

    /// Tactical Mind added its die to a failed ability check.
    TacticalMindApplied {
        /// Feature that grants Tactical Mind.
        feature: ContentId,
        /// Second Wind resource associated with the feature.
        resource: ContentId,
        /// Resource value before this check adjustment.
        previous_resource: crate::CharacterResource,
        /// Resource value after this check adjustment.
        current_resource: crate::CharacterResource,
        /// Failed check before adding the die.
        previous_check: crate::CheckResult,
        /// Check after adding the die.
        current_check: crate::CheckResult,
        /// Tactical Mind's 1d10 result.
        roll: Box<DiceRoll>,
    },

    /// Action Surge spent one rest-recovered use and opened the player's turn.
    ActionSurgeUsed {
        /// Feature that grants Action Surge.
        feature: ContentId,
        /// Resource spent to activate the feature.
        resource: ContentId,
        /// Resource value before activation.
        previous_resource: crate::CharacterResource,
        /// Resource value after activation.
        current_resource: crate::CharacterResource,
        /// Player turn in which the feature was activated.
        round: u32,
    },
    /// The normal action resolved and Action Surge's additional action is ready.
    ActionSurgeAdditionalActionReady {
        /// Player turn retained by Action Surge.
        round: u32,
    },
    /// Action Surge was activated, then the player ended the turn before acting.
    ActionSurgeMainActionDeclined {
        /// Player turn in which the unused action window closed.
        round: u32,
    },
    /// The additional action was used or declined, closing the Action Surge turn.
    ActionSurgeAdditionalActionResolved {
        /// Player turn retained by Action Surge.
        round: u32,
        /// Whether the additional action resolved instead of being declined.
        used: bool,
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
    /// The player made the Light-property extra attack with the offhand weapon.
    CombatOffhandAttackStarted,
    /// The player threw an equipped weapon and it landed by the opponent.
    CombatWeaponThrown {
        /// Dropped object snapshot, including the exact owned instance.
        object: crate::DroppedDuelObject,
    },
    /// The player recovered a thrown weapon from the duel floor.
    CombatThrownWeaponRecovered {
        /// Index of the object that was recovered.
        object_index: u16,
        /// Exact dropped object snapshot before pickup.
        object: crate::DroppedDuelObject,
    },
    /// A Light-weapon Attack action opened the optional offhand attack prompt.
    CombatOffhandAttackOffered,
    /// The player ended the turn without using the offered offhand attack.
    CombatOffhandAttackDeclined,
    /// A mastered Cleave weapon hit an opponent and opened its extra-attack choice.
    CombatCleaveAttackOffered {
        /// Stable target identity of the opponent hit by the triggering strike.
        source_target: crate::CombatTarget,
        /// Selected mastered weapon whose hit opened the choice.
        weapon: ContentId,
        /// Equipment slot used for the triggering strike.
        slot: crate::EquipmentSlot,
    },
    /// The player started the offered Cleave attack against a stable target.
    CombatCleaveAttackStarted {
        /// Opponent hit by the triggering strike.
        source_target: crate::CombatTarget,
        /// Distinct opponent selected for the extra attack.
        target: crate::CombatTarget,
        /// Selected mastered weapon used for the extra attack.
        weapon: ContentId,
        /// Equipment slot that held the selected weapon.
        slot: crate::EquipmentSlot,
    },
    /// The player ended the turn without using the offered Cleave attack.
    CombatCleaveAttackDeclined,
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
        /// Combatant whose defense was tested. Older logs leave this absent;
        /// callers infer the legacy target from the attacker.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<CombatTarget>,
        /// Final attack total.
        total: i16,
        /// Defense that was tested.
        target_ac: u8,
        /// Whether the attack hit.
        hit: bool,
    },
    /// An additional opponent resolved a basic attack against the player.
    CombatOpponentAttackResolved {
        /// Stable encounter-local identity of the attacker.
        attacker: crate::OpponentId,
        /// Final attack total.
        total: i16,
        /// Defense that was tested.
        target_ac: u8,
        /// Whether the attack hit.
        hit: bool,
    },
    /// A mastered Sap weapon imposed disadvantage on the opponent's next attack.
    CombatWeaponMasterySapApplied {
        /// Equipment slot used for the attack.
        slot: EquipmentSlot,
        /// Weapon whose selected Sap mastery resolved.
        weapon: ContentId,
        /// Replayable condition snapshot for the opponent.
        condition: CombatCondition,
    },
    /// A mastered Slow weapon reduced the opponent's Speed after damage.
    CombatWeaponMasterySlowApplied {
        /// Equipment slot used for the attack.
        slot: EquipmentSlot,
        /// Weapon whose selected Slow mastery resolved.
        weapon: ContentId,
        /// Replayable movement-restriction condition for the opponent.
        condition: CombatCondition,
    },
    /// A mastered Vex weapon granted Advantage on the player's next attack.
    CombatWeaponMasteryVexApplied {
        /// Equipment slot used for the damaging attack.
        slot: EquipmentSlot,
        /// Weapon whose selected Vex mastery resolved.
        weapon: ContentId,
        /// Opponent damaged to trigger Vex; absent in legacy primary-target events.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        attack_target: Option<CombatTarget>,
        /// Replayable one-attack condition for the player.
        condition: CombatCondition,
    },
    /// A mastered Topple weapon resolved the target's Constitution save.
    CombatWeaponMasteryToppleResolved {
        /// Equipment slot used for the attack.
        slot: EquipmentSlot,
        /// Weapon whose selected Topple mastery resolved.
        weapon: ContentId,
        /// Opponent whose save was rolled; absent in legacy primary-target events.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<CombatTarget>,
        /// Opponent's Constitution saving throw.
        roll: Box<DiceRoll>,
        /// Save DC from the attack ability modifier and proficiency bonus.
        dc: u8,
        /// Whether the opponent succeeded on the save.
        success: bool,
        /// Prone condition snapshot after a failed save.
        condition: Option<CombatCondition>,
        /// One-use save penalty consumed by this save, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        penalty_condition: Option<ContentId>,
        /// Roll for the consumed save penalty, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        penalty_roll: Option<Box<DiceRoll>>,
    },
    /// A mastered Push weapon moved a known Large-or-smaller opponent away.
    CombatWeaponMasteryPushApplied {
        /// Equipment slot used for the attack.
        slot: EquipmentSlot,
        /// Weapon whose selected Push mastery resolved.
        weapon: ContentId,
        /// Opponent moved by Push; absent in legacy primary-target events.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<CombatTarget>,
        /// Opponent separation before the forced movement.
        previous_distance_feet: u16,
        /// Separation added by Push, up to ten feet.
        pushed_feet: u16,
        /// Opponent separation after the forced movement.
        current_distance_feet: u16,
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
        /// Stable encounter member selected for the check.
        ///
        /// Older events targeted the primary opponent and omit this field.
        #[serde(default = "legacy_beast_whisperer_target")]
        target: CombatTarget,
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
    /// Beast Whisperer calm ended after a party companion damaged a beast.
    ///
    /// The event keeps the stable target and attacker so replay can prove the
    /// calm ended on that beast or an explicitly linked identical beast.
    CombatConditionsEndedByCompanionDamage {
        /// Companion whose strike dealt positive damage.
        companion: ContentId,
        /// Stable encounter member that took damage.
        target: CombatTarget,
        /// Hit points removed by the companion's resolved strike.
        damage: i32,
        /// Conditions before the calm ended.
        previous_conditions: Vec<crate::CombatCondition>,
        /// Conditions after the calm ended.
        current_conditions: Vec<crate::CombatCondition>,
    },
    /// An item's temporary indifference overlay ended on a recorded combat trigger.
    TimedConditionEndedByTrigger {
        /// The secondary timed condition that ended.
        condition: ContentId,
        /// Source-defined occurrence that ended the temporary indifference.
        trigger: TimedConditionEndTrigger,
        /// The exact combat event that caused the early ending.
        cause: Box<GameEvent>,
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
    /// An added opponent paused before attacking so the player can choose Foresight.
    CombatAdditionalOpponentForesightOffered {
        /// Attack facts retained until the player chooses a stored d20 or rolls normally.
        pending: Box<crate::PendingAdditionalOpponentForesight>,
    },
    /// An added opponent paused before a condition save so the player can choose Foresight.
    CombatAdditionalOpponentConditionForesightOffered {
        /// Saved condition and timing facts for the pending d20.
        pending: Box<crate::PendingAdditionalOpponentConditionForesight>,
    },
    /// An enemy attack paused before rolling for the Protection choice.
    CombatProtectionReactionOffered {
        /// Attack facts retained until the player uses or declines Protection.
        pending: Box<crate::PendingProtectionAttack>,
    },
    /// The player spent their reaction to impose disadvantage through Protection.
    CombatProtectionReactionUsed {
        /// Ally whose attack roll was hindered.
        target: crate::CombatTarget,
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
        /// Additional movement granted by Tactical Shift, when active.
        #[serde(default)]
        tactical_shift_movement_feet: u16,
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
    /// An additional opponent changed its position on the saved battlefield.
    ///
    /// Absolute coordinates and the stable encounter-local ID keep replay
    /// independent of the opponent's current roster index.
    CombatOpponentMoved {
        /// Stable identity of the additional opponent that moved.
        opponent: crate::OpponentId,
        /// Saved battlefield position before this movement.
        previous_position_feet: i32,
        /// Saved battlefield position after this movement.
        current_position_feet: i32,
    },
    /// The paused movement finished resolving all of its condition triggers.
    CombatAdditionalOpponentMovementEffectsCompleted {
        /// Stable identity of the opponent whose movement effects completed.
        opponent: crate::OpponentId,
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
    /// Begins a replay-checked long rest that replaces one mastery choice.
    LongRestMasteryExchange {
        /// Prepared spells after the exchange, when applicable.
        spells: Option<Vec<ContentId>>,
        /// The mastered spell or weapon-kind exchange.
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

impl GameEvent {
    /// Returns the target of an attack record, including inference for old logs.
    #[must_use]
    pub fn combat_attack_target(&self) -> Option<CombatTarget> {
        if matches!(self, Self::CombatOpponentAttackResolved { .. }) {
            return Some(CombatTarget::Player);
        }
        let Self::CombatAttackResolved {
            attacker, target, ..
        } = self
        else {
            return None;
        };
        Some(target.unwrap_or(match attacker {
            CombatActor::Player => CombatTarget::Enemy,
            CombatActor::Enemy => CombatTarget::Player,
        }))
    }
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
