use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{ContentId, DiceRollRequest, SpellDelayedDamage};

mod ai;
mod battlefield;
mod boss;
mod counter;
mod morale;
mod objective;
mod reaction;
mod zones;
pub use ai::{
    AiAction, AiActionScore, AiCandidate, AiDecision, AiGoalCondition, AiGoalDefinition,
    AiGoalKind, AiGoalScore, AiObservedAction, AiPersonality, AiProfile, AiView, AiWeights,
    choose_ai_action, choose_ai_action_with_goals,
};
pub use battlefield::{
    BattlefieldActor, BattlefieldDefinition, BattlefieldState, CombatantSnapshot, Cover, CoverArea,
    CoverRules,
};
pub use boss::{
    BossAction, BossActionChanges, BossDefinition, BossEntryEffect, BossPhaseDefinition,
    BossPhaseTrigger,
};
pub(crate) use boss::{advance_boss, append_boss_entry_effects};
pub use counter::CounterDefinition;
pub(crate) use morale::advance_morale;
pub use morale::{
    MoraleDefinition, MoraleIntimidation, MoraleState, SurrenderDemandStatus, SurrenderResponse,
    SurrenderStatus,
};
pub use objective::{
    CombatObjectiveDefinition, CombatObjectiveKind, HazardDefinition, InteractableDefinition,
    MagicalHazardCondition, TacticalDefinition,
};
pub(crate) use reaction::reaction_accepts;
pub use reaction::{CombatReactionPrompt, CombatReactionTrigger};
pub use zones::{SummonDefinition, SummonedAlly, TacticalZone, TimedThreat, ZoneVisibility};

/// A player action available during the minimal duel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatAction {
    /// End the player's turn after using a bonus action.
    EndTurn,
    /// Complete a spell delayed on the previous turn.
    CompleteDelayedSpell,
    /// Call a temporary helper using the player's action.
    CallSummon {
        /// Index into the authored summons.
        index: u16,
    },
    /// Dismiss an active helper without spending the turn.
    DismissSummon {
        /// Index into the authored summons.
        index: u16,
    },
    /// Attempt the encounter's authored intimidation check.
    Intimidate,
    /// Direct a called helper to operate an interaction.
    UseSummon {
        /// Index into the authored summons.
        summon_index: u16,
        /// Index into the authored interactions.
        interaction_index: u16,
    },
    /// Spend an action to prepare the selected counter.
    PrepareCounter {
        /// Index in the encounter's counter list.
        index: u16,
    },
    /// Respond to the opponent's pending surrender offer.
    RespondToSurrender {
        /// The player's response.
        response: SurrenderResponse,
    },
    /// Respond to an opponent's demand that the player surrender.
    RespondToSurrenderDemand {
        /// Accepting ends the encounter through its defeat route.
        accept: bool,
    },
    /// Spend an action to use a nearby battlefield interaction.
    UseInteractable {
        /// Index in the encounter's authored interaction list.
        index: u16,
    },
    /// The action used when a character changes shape through Metamorph Magic.
    UseMetamorphMagic,
    /// Attempt a Strength (Athletics) grapple against the duel opponent.
    Grapple,
    /// Spend the bonus action to grapple after a Martial Artist unarmed hit.
    MartialGrapple,
    /// Spend an action on a Martial Artist's Pin contest while holding the target.
    MartialPin,
    /// Contest a held target, then strike and knock it prone on success.
    MartialTakedown,
    /// Release a grapple without spending an action.
    ReleaseGrapple,
    /// Attempt to disarm one encounter-authored object held by the opponent.
    Disarm {
        /// Index into the opponent's current held-object list.
        object_index: u16,
    },
    /// Contest a held object while grappling, optionally taking it on success.
    MartialDisarm {
        /// Index in the opponent's held-object list.
        object_index: u16,
        /// Take the item into inventory and release the grapple on success.
        take: bool,
    },
    /// Make a melee strike without a weapon against an opponent within reach.
    UnarmedStrike,
    /// Use an active ruleset feature that charms an eligible humanoid.
    UseCharmAction,
    /// Use a ruleset feature to calm a hostile beast.
    CalmBeast,
    /// Use a ruleset-defined class healing feature as a bonus action.
    UseClassHealing {
        /// Index of the feature in the ruleset catalog.
        feature_index: u16,
    },
    /// Sense the visible opponent's hit points after sufficient observation.
    SenseHitPoints,
    /// Attack with the currently equipped, pack-defined weapon.
    WeaponStrike,
    /// Strike and reroll eligible low weapon damage dice once.
    WeaponStrikeRerollLowDamage,
    /// Take the Attack action and spend a bonus action to strike with the offhand.
    WeaponStrikeWithOffhand,
    /// Cast a repeatable low-power spell.
    CastCantrip,
    /// Spend a first-level slot for a stronger spell.
    CastLeveledSpell,
    /// Consume the duel's one healing item.
    UseItem,
    /// Spend the action to remove an active condition selected from the
    /// player's action-removable conditions.
    ///
    RemoveActionRemovableCondition {
        /// Index into [`crate::GameEngine::player_action_removable_conditions`].
        condition_index: u16,
    },
    /// End a condition that can be dismissed with a bonus action.
    DismissBonusCondition {
        /// Index in the available bonus-action conditions.
        condition_index: u16,
    },
    /// Make a Dexterity escape check.
    AttemptEscape,
    /// Use the action granted by an active concentration effect.
    UseSustainedSpell,
    /// Make a pack-configured skill check to stabilize a downed, bandaged opponent.
    AttemptStabilization,
    /// Spend this turn's action maintaining an active dedication.
    MaintainDedication,
    /// End the player's concentration without spending the turn.
    ReleaseConcentration,
    /// Spend movement to close the distance to the opponent.
    MoveCloser,
    /// Spend movement to increase the distance to the opponent.
    MoveAway,
    /// Cross a larger opponent's occupied space using movement.
    MoveThroughOpponent,
    /// Spend half the creature's speed to end Prone.
    StandUp,
}

impl CombatAction {
    /// Returns whether this action makes an attack that can use Foresight.
    #[must_use]
    pub const fn supports_foresight_attack(self) -> bool {
        matches!(
            self,
            Self::WeaponStrike
                | Self::WeaponStrikeRerollLowDamage
                | Self::UnarmedStrike
                | Self::CastCantrip
                | Self::CastLeveledSpell
        )
    }

    /// Returns whether this action makes a player ability check eligible for Foresight.
    #[must_use]
    pub const fn supports_foresight_check(self) -> bool {
        matches!(
            self,
            Self::Grapple
                | Self::MartialGrapple
                | Self::MartialPin
                | Self::MartialTakedown
                | Self::Disarm { .. }
                | Self::MartialDisarm { .. }
                | Self::AttemptEscape
                | Self::AttemptStabilization
                | Self::Intimidate
        )
    }

    /// Returns whether the action can replace a visible opponent's check or save.
    #[must_use]
    pub const fn supports_opponent_foresight(self) -> bool {
        matches!(
            self,
            Self::Grapple
                | Self::MartialGrapple
                | Self::MartialPin
                | Self::MartialTakedown
                | Self::Disarm { .. }
                | Self::MartialDisarm { .. }
                | Self::UseSustainedSpell
        )
    }
}

/// Terminal outcomes of the duel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatOutcome {
    /// The player reduced the enemy to zero hit points.
    Victory,
    /// The player escaped successfully.
    Escaped,
    /// The player fell, surrendered, or failed a required encounter objective.
    Defeat,
    /// The opponent escaped through an authored exit.
    OpponentEscaped,
}

/// Identifies the combatant affected by damage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatTarget {
    /// The player character.
    Player,
    /// The duel opponent.
    Enemy,
}

/// Life state for a duel participant at the current hit-point total.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatLifeState {
    /// The participant has at least 1 hit point and can act.
    Conscious,
    /// The participant has 0 hit points and has not been stabilized.
    Downed,
    /// The participant has 0 hit points and has been stabilized.
    Stable,
}

/// Ordered creature sizes used by rules that constrain their targets.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CreatureSize {
    /// Tiny creatures, such as a small bird.
    Tiny,
    /// Small creatures, such as a house cat.
    Small,
    /// Medium creatures, such as most humanoids.
    #[default]
    Medium,
    /// Large creatures, such as a horse.
    Large,
    /// Huge creatures, such as an elephant.
    Huge,
    /// Gargantuan creatures, larger than Huge.
    Gargantuan,
}

/// Identifies which combatant made an attack roll.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatActor {
    /// The player character.
    Player,
    /// The duel opponent.
    Enemy,
}

/// Creature type used by duel targeting and spell effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DuelCreatureKind {
    /// A creature other than undead or a construct.
    Living,
    /// A humanoid, such as a human or wizard.
    Humanoid,
    /// A beast that can be distinguished from other living targets.
    Beast,
    /// An undead creature.
    Undead,
    /// A construct.
    Construct,
    /// An ooze, distinguished from other living creatures for spell effects.
    Ooze,
    /// A boggart, identified explicitly for boggart-specific magic.
    Boggart,
}

/// Encounter facts used by spells that require a visible target in range.
#[expect(
    clippy::struct_excessive_bools,
    reason = "visibility, hostility, attraction, and magical resistance are independent authored facts"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuelOpponent {
    /// Opponent's creature type.
    pub kind: DuelCreatureKind,
    /// Current distance from the character; spell effects may increase it.
    pub distance_feet: u16,
    /// Whether the character can see the opponent.
    pub visible: bool,
    /// Whether the opponent is hostile to the character.
    ///
    /// Existing duel opponents default to hostile when loading older content.
    #[serde(default = "duel_opponent_hostile_by_default")]
    pub hostile: bool,
    /// Whether the opponent would be attracted to the character.
    #[serde(default)]
    pub attracted_to_character: bool,
    /// Whether this opponent has the source-defined magical resistance trait.
    #[serde(default)]
    pub magical_resistance: bool,
    /// Size, when the encounter authors it for size-restricted effects.
    #[serde(default)]
    pub size: Option<CreatureSize>,
    /// Whether the opponent currently occupies a space on the ground.
    ///
    /// `None` means the encounter does not define this fact.
    #[serde(default)]
    pub on_ground: Option<bool>,
    /// Whether the opponent is wearing shoes, when the encounter defines it.
    ///
    /// `None` means a shoe-targeting spell cannot establish that this target
    /// meets its source requirement.
    #[serde(default)]
    pub wearing_shoes: Option<bool>,
}

const fn duel_opponent_hostile_by_default() -> bool {
    true
}

/// An object that an encounter says a duel opponent is holding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldDuelObject {
    /// Stable identifier within the duel encounter.
    pub id: ContentId,
    /// Name shown when the object is dropped or targeted.
    pub title: String,
    /// Inventory definition received when a successful maneuver takes this object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inventory_item: Option<ContentId>,
    /// Exclusive duel round after which its holder loses Advantage against
    /// nonmagical Disarm attempts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disarm_advantage_expires_after_round: Option<u32>,
}

/// Direction or special position used to place a dropped object in a duel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DuelObjectDirection {
    /// North of the opponent.
    North,
    /// Northeast of the opponent.
    NorthEast,
    /// East of the opponent.
    East,
    /// Southeast of the opponent.
    SouthEast,
    /// South of the opponent.
    South,
    /// Southwest of the opponent.
    SouthWest,
    /// West of the opponent.
    West,
    /// Northwest of the opponent.
    NorthWest,
    /// Directly away from the player who cast a movement spell.
    AwayFromPlayer,
    /// At the opponent's feet after a non-magical disarm.
    AtFeet,
}

/// Location of an object dropped by a duel opponent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DroppedDuelObject {
    /// The object that left the opponent's hand.
    pub object: HeldDuelObject,
    /// Distance from the opponent to the object.
    pub distance_from_enemy_feet: u16,
    /// Direction from the opponent to the object.
    pub direction: DuelObjectDirection,
}

/// Content-authored setup for one one-versus-one duel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuelSetup {
    /// An optional encounter that interrupts a long rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest_interruption: Option<RestInterruption>,
    /// An authored aura for an intelligent opponent. Humanoids without one use
    /// their hostility to distinguish hostile from neutral.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enemy_aura: Option<crate::AuraDisposition>,
    /// Whether the player fails to notice the threat before the duel starts.
    /// The encounter author determines awareness for this opt-in opening.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub player_surprised: bool,
    /// Optional fixed cover and positions for this encounter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battlefield: Option<BattlefieldDefinition>,
    /// Stable encounter identifier.
    pub encounter_id: ContentId,
    /// Enemy name shown in the combat panel.
    pub enemy_name: String,
    /// Enemy starting hit points.
    pub enemy_hp: i32,
    /// Enemy armor class.
    pub enemy_ac: u8,
    /// Enemy d20 attack modifier.
    pub enemy_attack_bonus: i8,
    /// Enemy saving throw modifiers keyed by ruleset ability ID.
    ///
    /// Missing abilities are not assumed to have a zero modifier. Spells that
    /// call for an absent save fail before consuming a slot or random numbers.
    #[serde(default)]
    pub enemy_saving_throw_modifiers: BTreeMap<ContentId, i8>,
    /// Damage types this encounter's opponent resists when a supported effect deals them.
    ///
    /// Resistance halves spell damage after save-based damage adjustments.
    /// The opponent's basic attack has its own optional damage type below.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enemy_damage_resistances: Vec<ContentId>,
    /// Damage types this encounter's opponent is immune to in supported combat paths.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enemy_damage_immunities: Vec<ContentId>,
    /// Damage types this encounter's opponent is vulnerable to in supported combat paths.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enemy_damage_vulnerabilities: Vec<ContentId>,
    /// Enemy ability checks keyed separately from saving throws.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub enemy_ability_check_modifiers: BTreeMap<ContentId, i8>,
    /// Enemy damage expression.
    pub enemy_damage: DiceRollRequest,
    /// Optional damage type for the opponent's basic attack.
    ///
    /// When present, the player's matching `ResistDamageType` feature halves
    /// this damage. Missing values keep older encounter content untyped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enemy_basic_attack_damage_type: Option<Box<ContentId>>,
    /// Whether the opponent's basic attack deals magical damage.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub enemy_basic_attack_magical: bool,
    /// Targeting facts, when authored for the encounter.
    #[serde(default)]
    pub opponent: Option<DuelOpponent>,
    /// Objects the opponent holds when the duel begins.
    #[serde(default)]
    pub enemy_held_objects: Vec<HeldDuelObject>,
    /// Opt-in movement and basic attack ranges for this encounter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub movement: Option<DuelMovement>,
    /// Optional content-authored hostile spell action for the opponent.
    ///
    /// The action records which duel participants were directly targeted and
    /// which were inside its area so reaction rules can distinguish the two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enemy_spell_action: Option<Box<DuelHostileSpellAction>>,
    /// DC used by the player's escape check.
    pub escape_dc: u8,
    /// Scene entered after victory.
    pub victory_target: Option<ContentId>,
    /// Scene entered after escape.
    pub escape_target: Option<ContentId>,
    /// Scene entered after defeat.
    pub defeat_target: Option<ContentId>,
    /// Name of the one healing item available in the duel.
    pub item_name: String,
    /// Hit points restored by the item.
    pub item_heal: i32,
}

/// Authored facts about a threat encountered during a long rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestInterruption {
    /// Minutes of the eight-hour rest completed before the interruption.
    pub minutes: u16,
    /// Whether the player was keeping watch when the interruption occurred.
    pub player_kept_watch: bool,
}

impl RestInterruption {
    /// Whether the interruption occurs before a long rest can finish.
    #[must_use]
    pub const fn is_valid(self) -> bool {
        self.minutes > 0 && self.minutes < 480
    }
}

/// One spell action an opponent may use in the supported two-combatant duel.
///
/// Spell effects come from the loaded ruleset catalog. This record supplies
/// encounter-specific casting facts and the original target membership; it
/// does not contain executable rules or replace the spell's typed effect DSL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuelHostileSpellAction {
    /// Ruleset spell cast by the opponent.
    pub spell: ContentId,
    /// Slot level used for this encounter-authored cast.
    pub cast_level: u8,
    /// Opponent level used to expand any cantrip effects.
    ///
    /// Older saved actions default to level one because no enemy caster level
    /// was recorded before hostile spell execution was modeled.
    #[serde(default = "legacy_hostile_spell_caster_level")]
    pub caster_level: u8,
    /// Opponent's save DC for this spell.
    pub save_dc: u8,
    /// Opponent's attack bonus for ranged spell attacks in this cast.
    ///
    /// Missing values preserve the older encounter format and leave attack
    /// spells unsupported until the encounter authors the caster's bonus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell_attack_bonus: Option<i8>,
    /// Opponent's casting-ability modifier for effects that use it directly.
    ///
    /// Values are optional for older encounters and must be in the standard
    /// D&D ability-modifier range of -5 through +10.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spellcasting_ability_modifier: Option<i8>,
    /// Combatants directly selected as targets.
    #[serde(default)]
    pub directly_targeted: Vec<CombatTarget>,
    /// Combatants included in the resolved area.
    #[serde(default)]
    pub area_targets: Vec<CombatTarget>,
}

impl DuelHostileSpellAction {
    /// Whether the action has a supported cast level, DC, and target list.
    #[must_use]
    pub fn has_valid_setup(&self) -> bool {
        let mut seen = Vec::with_capacity(self.directly_targeted.len() + self.area_targets.len());
        let unique = self
            .directly_targeted
            .iter()
            .chain(&self.area_targets)
            .all(|target| {
                if seen.contains(target) {
                    false
                } else {
                    seen.push(*target);
                    true
                }
            });
        unique
            && seen.contains(&CombatTarget::Player)
            && self.cast_level <= 9
            && (1..=20).contains(&self.caster_level)
            && (1..=30).contains(&self.save_dc)
            && self
                .spellcasting_ability_modifier
                .is_none_or(|modifier| (-5..=10).contains(&modifier))
    }
}

const fn legacy_hostile_spell_caster_level() -> u8 {
    1
}

/// Authored movement limits for a duel that tracks exact separation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuelMovement {
    /// The movement environment for the player in this encounter.
    #[serde(default, skip_serializing_if = "DuelMovementEnvironment::is_ground")]
    pub environment: DuelMovementEnvironment,
    /// Maximum separation the player can reach by moving away.
    pub retreat_limit_feet: u16,
    /// Opponent's walking speed before conditions apply.
    pub enemy_speed_feet: u16,
    /// Maximum distance the opponent's standard attack can reach.
    pub enemy_attack_range_feet: u16,
    /// Range of the player's two basic duel casting actions.
    pub player_basic_range_feet: u16,
}

/// The surface through which the player moves in a duel.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DuelMovementEnvironment {
    /// Ordinary ground movement.
    #[default]
    Ground,
    /// Swimming movement, which costs extra without a swimming speed.
    Water,
    /// Climbing movement, which normally costs one extra foot per foot traveled.
    Climbing,
    /// The player is flying a broomstick throughout this encounter.
    BroomstickFlight,
}

impl DuelMovementEnvironment {
    // Serde's skip predicate requires a borrowed value.
    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn is_ground(&self) -> bool {
        *self == Self::Ground
    }
}

impl DuelSetup {
    /// Checks the optional battlefield against movement and the active ruleset.
    #[must_use]
    pub fn has_valid_battlefield(&self, rules: &crate::RulesetCatalog) -> bool {
        let supports_cover = |cover| {
            matches!(cover, Cover::None | Cover::Full)
                || rules
                    .cover
                    .as_ref()
                    .is_some_and(|rules| rules.is_valid() && rules.bonus_for(cover).is_some())
        };
        self.battlefield.as_ref().is_none_or(|field| {
            field.is_valid()
                && self.movement.is_some()
                && self.opponent.is_some()
                && (field
                    .cover_areas
                    .iter()
                    .all(|area| supports_cover(area.cover)))
                && field.tactics.as_ref().is_none_or(|tactics| {
                    let valid_boss_cover = tactics.boss.as_ref().is_none_or(|boss| {
                        boss.phases.iter().all(|phase| {
                            phase.cover.is_none_or(supports_cover)
                                && phase.entry_effect.as_ref().is_none_or(|effect| {
                                    effect.effects().iter().all(|entry| match entry {
                                        crate::BossEntryEffect::ClearCondition(id)
                                        | crate::BossEntryEffect::ApplyCondition {
                                            condition: id,
                                            ..
                                        } => rules
                                            .conditions
                                            .iter()
                                            .any(|condition| condition.id == *id),
                                        _ => true,
                                    })
                                })
                        })
                    });
                    valid_boss_cover
                        && tactics
                            .visibility
                            .iter()
                            .all(|link| supports_cover(link.cover))
                        && tactics
                            .counters
                            .iter()
                            .all(|counter| counter.valid_for(rules))
                        && tactics
                            .morale
                            .as_ref()
                            .and_then(|morale| morale.intimidation.as_ref())
                            .and_then(|rule| rule.skill.as_ref())
                            .is_none_or(|skill| {
                                rules
                                    .skills
                                    .iter()
                                    .any(|definition| definition.id == *skill)
                            })
                        && tactics.hazards.iter().all(|hazard| {
                            rules
                                .abilities
                                .iter()
                                .any(|ability| ability.id == hazard.save_ability)
                                && hazard.magical_condition.as_ref().is_none_or(|effect| {
                                    rules
                                        .conditions
                                        .iter()
                                        .any(|condition| condition.id == effect.condition)
                                })
                        })
                })
        })
    }
    /// Whether each authored enemy spell-damage resistance appears only once.
    #[must_use]
    pub fn has_unique_enemy_damage_resistances(&self) -> bool {
        let mut seen = std::collections::BTreeSet::new();
        self.enemy_damage_resistances
            .iter()
            .all(|damage_type| seen.insert(damage_type))
    }

    /// Whether each authored enemy damage immunity appears only once.
    #[must_use]
    pub fn has_unique_enemy_damage_immunities(&self) -> bool {
        let mut seen = std::collections::BTreeSet::new();
        self.enemy_damage_immunities
            .iter()
            .all(|damage_type| seen.insert(damage_type))
    }

    /// Whether each authored enemy damage vulnerability appears only once.
    #[must_use]
    pub fn has_unique_enemy_damage_vulnerabilities(&self) -> bool {
        let mut seen = std::collections::BTreeSet::new();
        self.enemy_damage_vulnerabilities
            .iter()
            .all(|damage_type| seen.insert(damage_type))
    }

    /// Whether this setup can start with its authored movement and separation.
    #[must_use]
    pub fn has_valid_movement(&self) -> bool {
        self.movement.is_none_or(|movement| {
            movement.is_valid()
                && self.opponent.is_some_and(|opponent| {
                    (5..=movement.retreat_limit_feet).contains(&opponent.distance_feet)
                })
        })
    }
}

impl DuelMovement {
    /// Whether the authored retreat limit and attack ranges are usable.
    #[must_use]
    pub const fn is_valid(self) -> bool {
        self.retreat_limit_feet >= 5
            && self.enemy_attack_range_feet >= 5
            && self.player_basic_range_feet >= 5
    }
}

/// A persistent spatial effect represented on the duel's one-dimensional axis.
///
/// The player is the moving origin. `center_feet_from_player` is shifted when
/// the player changes separation, keeping the area fixed in encounter space.
/// This supports line-of-sight and membership checks for the current
/// one-opponent duel model; it does not represent a general battle map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatArea {
    /// Kind of spatial rule supplied by the active ruleset spell.
    pub kind: CombatAreaKind,
    /// Spell that created this area.
    pub source_spell: ContentId,
    /// Area center in feet along the duel axis, measured from the player's
    /// current position. Negative values are behind the player.
    pub center_feet_from_player: i32,
    /// Radius of the area in feet.
    pub radius_feet: u16,
    /// Remaining combat rounds before the area expires.
    pub rounds_remaining: u16,
    /// Whether releasing or losing concentration ends this area.
    pub requires_concentration: bool,
    /// Wind speed in miles per hour that disperses the area, if applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disperses_at_wind_speed_mph: Option<u16>,
}

/// Spatial behavior supported by a persistent combat area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatAreaKind {
    /// Blocks sight through the area as heavy obscurement does.
    HeavyObscurement,
    /// Costs one extra foot per foot of ground movement within the area.
    DifficultTerrain,
}

impl CombatArea {
    /// Moves the area's player-relative center after the player changes
    /// separation, while leaving the area fixed relative to the opponent.
    pub fn follow_player_distance_change(
        &mut self,
        previous_distance_feet: u16,
        current_distance_feet: u16,
    ) {
        let distance_change = i32::from(current_distance_feet) - i32::from(previous_distance_feet);
        self.center_feet_from_player = self.center_feet_from_player.saturating_add(distance_change);
    }

    /// Reverses the player-relative axis when crossing to the opponent's far side.
    pub(crate) fn follow_player_crossing(&mut self, previous: u16, clearance: u16) {
        let traveled = i32::from(previous) + i32::from(clearance);
        self.center_feet_from_player = traveled.saturating_sub(self.center_feet_from_player);
    }

    /// Reports whether the area covers a combatant on the duel axis.
    #[must_use]
    pub fn contains_combatant(&self, target: CombatTarget, opponent_distance_feet: u16) -> bool {
        let position = match target {
            CombatTarget::Player => 0,
            CombatTarget::Enemy => i32::from(opponent_distance_feet),
        };
        self.contains_axis_position(position)
    }

    /// Reports whether this area intersects the line segment between two
    /// positions on the duel axis.
    #[must_use]
    pub fn intersects_sight_segment(&self, from_feet: i32, to_feet: i32) -> bool {
        if self.rounds_remaining == 0 {
            return false;
        }
        let segment_start = i64::from(from_feet.min(to_feet));
        let segment_end = i64::from(from_feet.max(to_feet));
        let center = i64::from(self.center_feet_from_player);
        let radius = i64::from(self.radius_feet);
        segment_start <= center + radius && center - radius <= segment_end
    }

    fn contains_axis_position(&self, position_feet: i32) -> bool {
        let distance = (i64::from(position_feet) - i64::from(self.center_feet_from_player)).abs();
        distance <= i64::from(self.radius_feet) && self.rounds_remaining > 0
    }
}

/// Runtime state for an active or just-completed duel.
#[expect(
    clippy::struct_excessive_bools,
    reason = "combat resource flags are independent and may be used together in a turn"
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatState {
    /// Counter prepared for a later spell reaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prepared_counter: Option<ContentId>,
    /// Saved positions for an encounter that uses fixed cover.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battlefield: Option<BattlefieldState>,
    /// Content setup that defines the encounter.
    pub setup: DuelSetup,
    /// Objects still held by the opponent during this duel.
    #[serde(default)]
    pub enemy_held_objects: Vec<HeldDuelObject>,
    /// Objects dropped by duel participants and still on the ground.
    #[serde(default)]
    pub dropped_objects: Vec<DroppedDuelObject>,
    /// Current enemy hit points.
    pub enemy_hp: i32,
    /// Saved life state for the player. Missing values in older saves are
    /// inferred from the player's current hit points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_life_state: Option<CombatLifeState>,
    /// Saved life state for the opponent. Missing values in older saves are
    /// inferred from the opponent's current hit points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enemy_life_state: Option<CombatLifeState>,
    /// Current round number, beginning at one.
    pub round: u32,
    /// Last round in which direct sunlight damaged the player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_sunlight_damage_round: Option<u32>,
    /// Last round in which the player spent Foresight in this duel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foresight_used_round: Option<u32>,
    /// Consecutive complete rounds spent observing the opponent.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub observed_rounds: u16,
    /// Incoming attack waiting for the player to use or decline a reaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_enemy_attack: Option<PendingEnemyAttack>,
    /// Incoming spell waiting for the player to use or decline a reaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_enemy_spell: Option<Box<PendingEnemySpell>>,
    /// An action spell awaiting completion on the player's next turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_delayed_spell: Option<Box<PendingDelayedSpell>>,
    /// An enemy action spell awaiting its next turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_hostile_delayed_spell: Option<Box<PendingHostileDelayedSpell>>,
    /// Magical conditions the player may resist before the enemy turn ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_condition_resistance: Option<PendingConditionResistance>,
    /// Magical hazard conditions awaiting the player's reaction choice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_hazard_resistances: Vec<PendingHazardResistance>,
    /// Whether the player has spent their reaction in the current round.
    #[serde(default)]
    pub player_reaction_used: bool,
    /// Whether the one-use item remains available.
    pub item_available: bool,
    /// Conditions applied to a combatant and their remaining round duration.
    #[serde(default)]
    pub conditions: Vec<CombatCondition>,
    /// Persistent spatial effects such as fog areas.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub areas: Vec<CombatArea>,
    /// Exhaustion levels currently recorded for the duel opponent.
    #[serde(default)]
    pub enemy_exhaustion_levels: u8,
    /// Temporary exhaustion effect currently imposed on the opponent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporary_exhaustion: Option<TemporaryExhaustionState>,
    /// Whether the player has used a bonus action in the current round.
    #[serde(default)]
    pub bonus_action_used: bool,
    /// An unarmed hit is awaiting the player's optional bonus-action grapple.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pending_martial_grapple: bool,
    /// Whether the next spell cast with an action must be a cantrip.
    #[serde(default)]
    pub bonus_spell_limits_action: bool,
    /// Whether the player's movement budget was fully spent this turn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub player_movement_used: bool,
    /// Movement already spent this turn, including any cost to stand or crawl.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub player_movement_spent_feet: u16,
    /// Whether an active dedicated spell must be maintained with this turn's action.
    ///
    /// Older saves default to due so a previously active dedication is never
    /// silently treated as maintained after loading.
    #[serde(default = "legacy_dedication_upkeep_due")]
    pub dedication_upkeep_due: bool,
    /// Terminal outcome, when the duel has ended.
    pub outcome: Option<CombatOutcome>,
}

/// An enemy attack paused before damage while the player can respond.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingEnemyAttack {
    /// The original attack roll, retained so a reaction never rerolls it.
    pub roll: crate::DiceRoll,
    /// Armor class used for the initial hit determination.
    pub target_ac: u8,
    /// Known or prepared reaction spells with a currently available slot.
    pub available_spells: Vec<ContentId>,
}

/// An enemy spell paused while the character may use a spell reaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingEnemySpell {
    /// Encounter-authored spell, cast facts, and original affected combatants.
    pub action: DuelHostileSpellAction,
    /// Successful component save already resolved before this reaction window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub casting_save: Option<HostileSpellcastingSave>,
}

/// A spell whose resources were spent while its effects were delayed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingDelayedSpell {
    /// Original selections and validated spellcasting events. Effects are still unresolved.
    pub cast: crate::TargetedSpellCast,
    /// The only round in which the player can complete this spell.
    pub ready_on_round: u32,
}

/// An encounter spell whose casting check delayed its effects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingHostileDelayedSpell {
    /// The encounter's authored spell action.
    pub action: DuelHostileSpellAction,
    /// The round in which the enemy can complete the action.
    pub ready_on_round: u32,
}

/// Conditions from one hostile spell that a long-rest feature can resist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingConditionResistance {
    /// Spell that applied the conditions.
    pub source_spell: ContentId,
    /// Once-per-long-rest resource consumed by resisting a condition.
    pub resource: ContentId,
    /// Newly applied conditions available for the player to choose from.
    pub conditions: Vec<ContentId>,
}

/// A magical hazard condition the player may resist as a reaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingHazardResistance {
    /// Encounter hazard that imposed the condition.
    pub hazard: ContentId,
    /// Condition to remove if the reaction is used.
    pub condition: ContentId,
    /// Long-rest resource spent by the reaction.
    pub resource: ContentId,
}

/// A target's save to complete a verbal spell while a condition disrupts speech.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostileSpellcastingSave {
    /// Active condition that required the save.
    pub condition: ContentId,
    /// Ability used for the save.
    pub ability: crate::Ability,
    /// Result of the target's d20 save.
    pub roll: crate::DiceRoll,
    /// DC captured when the disrupting condition was applied.
    pub dc: u8,
    /// One-time saving-throw penalty condition consumed by this save, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub penalty_condition: Option<ContentId>,
    /// Roll for the one-time penalty, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub penalty_roll: Option<crate::DiceRoll>,
    /// Whether the target met the DC without being forced to fail.
    pub success: bool,
}

/// Replayable effect applications produced by an encounter-authored enemy cast.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostileSpellCast {
    /// Encounter spell action whose cast plan was resolved.
    pub action: DuelHostileSpellAction,
    /// Save already resolved for any active verbal-spell disruption.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub casting_save: Option<HostileSpellcastingSave>,
    /// Applications in the same order as the expanded spell effect plan.
    pub applications: Vec<crate::SpellEffectApplication>,
    /// Conditions eligible for the player's post-cast resistance reaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition_resistance: Option<PendingConditionResistance>,
}

/// A hostile spell redirected by the player's Spell Deflection reaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostileSpellDeflection {
    /// Encounter spell and original affected-combatant facts.
    pub action: DuelHostileSpellAction,
    /// Save already resolved before this reaction window was offered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub casting_save: Option<HostileSpellcastingSave>,
    /// Sorcery Point resource consumed by the reaction.
    pub resource: ContentId,
    /// Sorcery Point pool before the reaction.
    pub previous_points: crate::CharacterResource,
    /// Sorcery Point pool after the reaction.
    pub current_points: crate::CharacterResource,
    /// Creature selected to receive the redirected spell effect, if any.
    pub redirect_target: Option<CombatTarget>,
    /// Ordered effect applications produced by the deflection.
    pub applications: Vec<crate::SpellEffectApplication>,
}

/// Reports whether the current duel model can resolve an enemy spell plan.
///
/// This compatibility check excludes ranged spell attacks because it has no
/// encounter action from which to read the required spell attack bonus.
#[must_use]
pub fn hostile_spell_effects_supported(effects: &[crate::SpellEffect]) -> bool {
    hostile_spell_effects_supported_with_attack_bonus(effects, None)
}

/// Reports whether a hostile spell plan can resolve with its authored attack bonus.
///
/// Ranged spell attacks need the enemy's explicit bonus. Other effects must
/// fit the duel's existing typed resolver and caster-stat model.
#[must_use]
pub fn hostile_spell_effects_supported_with_attack_bonus(
    effects: &[crate::SpellEffect],
    spell_attack_bonus: Option<i8>,
) -> bool {
    hostile_spell_effects_supported_with_caster_stats(effects, spell_attack_bonus, None)
}

/// Reports whether a hostile spell plan fits the duel and supplied caster stats.
#[must_use]
pub fn hostile_spell_effects_supported_with_caster_stats(
    effects: &[crate::SpellEffect],
    spell_attack_bonus: Option<i8>,
    spellcasting_ability_modifier: Option<i8>,
) -> bool {
    let area_effects = effects
        .iter()
        .filter(|effect| matches!(effect, crate::SpellEffect::Area { .. }))
        .count();
    area_effects <= 1
        && effects.iter().all(|effect| {
            hostile_spell_effect_supported(
                effect,
                spell_attack_bonus.is_some(),
                spellcasting_ability_modifier.is_some(),
            )
        })
}

/// Reports whether the typed hostile-spell plan needs a ranged attack bonus.
#[must_use]
pub fn hostile_spell_effects_need_attack_bonus(effects: &[crate::SpellEffect]) -> bool {
    effects.iter().any(|effect| match effect {
        crate::SpellEffect::RangedSpellAttack { .. } => true,
        crate::SpellEffect::SavingThrow {
            on_success,
            on_failure,
            ..
        } => {
            hostile_spell_effects_need_attack_bonus(on_success)
                || hostile_spell_effects_need_attack_bonus(on_failure)
        }
        crate::SpellEffect::Area { effects, .. } => {
            hostile_spell_effects_need_attack_bonus(effects)
        }
        crate::SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            hostile_spell_effects_need_attack_bonus(std::slice::from_ref(effect.as_ref()))
        }
        _ => false,
    })
}

/// Reports whether the active hostile spell plan needs an authored casting modifier.
#[must_use]
pub fn hostile_spell_effects_need_casting_ability_modifier(effects: &[crate::SpellEffect]) -> bool {
    effects.iter().any(|effect| match effect {
        crate::SpellEffect::CastingAbilityDamage { .. }
        | crate::SpellEffect::CastingAbilityHealing { .. }
        | crate::SpellEffect::Knockback { .. } => true,
        crate::SpellEffect::SavingThrow {
            on_success,
            on_failure,
            ..
        } => {
            hostile_spell_effects_need_casting_ability_modifier(on_success)
                || hostile_spell_effects_need_casting_ability_modifier(on_failure)
        }
        crate::SpellEffect::Area { effects, .. } => {
            hostile_spell_effects_need_casting_ability_modifier(effects)
        }
        crate::SpellEffect::RangedSpellAttack { on_hit, .. } => {
            hostile_spell_effects_need_casting_ability_modifier(on_hit)
        }
        crate::SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            hostile_spell_effects_need_casting_ability_modifier(std::slice::from_ref(
                effect.as_ref(),
            ))
        }
        _ => false,
    })
}

fn hostile_spell_effect_supported(
    effect: &crate::SpellEffect,
    has_attack_bonus: bool,
    has_casting_modifier: bool,
) -> bool {
    match effect {
        crate::SpellEffect::Damage { .. } | crate::SpellEffect::ApplyCondition { .. } => true,
        crate::SpellEffect::SavingThrow {
            on_success,
            on_failure,
            ..
        } => on_success
            .iter()
            .chain(on_failure)
            .all(|effect| hostile_spell_save_branch_effect_supported(effect, has_casting_modifier)),
        crate::SpellEffect::Area {
            radius_feet,
            effects,
            ..
        } => {
            if *radius_feet == 0 {
                return false;
            }
            let [
                crate::SpellEffect::SavingThrow {
                    on_success,
                    on_failure,
                    half_damage_on_success: true,
                    ..
                },
            ] = effects.as_slice()
            else {
                return false;
            };
            let [
                crate::SpellEffect::Damage {
                    dice: success_dice, ..
                },
            ] = on_success.as_slice()
            else {
                return false;
            };
            matches!(
                on_failure.as_slice(),
                [crate::SpellEffect::Damage { dice: failure_dice, .. }]
                    if failure_dice == success_dice
            )
        }
        crate::SpellEffect::RangedSpellAttack { on_hit, .. } => {
            has_attack_bonus
                && on_hit.iter().all(|effect| {
                    hostile_spell_attack_hit_effect_supported(effect, has_casting_modifier)
                })
        }
        crate::SpellEffect::CastingAbilityDamage { .. } | crate::SpellEffect::Knockback { .. }
            if has_casting_modifier =>
        {
            true
        }
        crate::SpellEffect::CastingAbilityDamage { .. }
        | crate::SpellEffect::Healing { .. }
        | crate::SpellEffect::Stabilize
        | crate::SpellEffect::CastingAbilityHealing { .. }
        | crate::SpellEffect::HitPointBudgetAreaCondition { .. }
        | crate::SpellEffect::ApplyConditionOnSaveFailureBy { .. }
        | crate::SpellEffect::ApplyTemporaryExhaustionCondition { .. }
        | crate::SpellEffect::AddExhaustion { .. }
        | crate::SpellEffect::RemoveCondition { .. }
        | crate::SpellEffect::RemoveOneCondition { .. }
        | crate::SpellEffect::DispelSpell { .. }
        | crate::SpellEffect::DispelAllSpells
        | crate::SpellEffect::DispelSpellsByConditionTag { .. }
        | crate::SpellEffect::Knockback { .. }
        | crate::SpellEffect::PullTogether { .. }
        | crate::SpellEffect::DropHeldObject { .. }
        | crate::SpellEffect::ProtectHeldObjectAgainstDisarm { .. }
        | crate::SpellEffect::RestoreResource { .. }
        | crate::SpellEffect::SceneFlag { .. }
        | crate::SpellEffect::CreateCombatArea { .. }
        | crate::SpellEffect::PointWandNorth
        | crate::SpellEffect::InterruptHostileSpell { .. }
        | crate::SpellEffect::PriorIncantato => false,
    }
}

fn hostile_spell_attack_hit_effect_supported(
    effect: &crate::SpellEffect,
    has_casting_modifier: bool,
) -> bool {
    match effect {
        crate::SpellEffect::Damage { .. } | crate::SpellEffect::ApplyCondition { .. } => true,
        crate::SpellEffect::CastingAbilityDamage { .. } | crate::SpellEffect::Knockback { .. } => {
            has_casting_modifier
        }
        crate::SpellEffect::SavingThrow {
            on_success,
            on_failure,
            ..
        } => on_success
            .iter()
            .chain(on_failure)
            .all(|effect| hostile_spell_save_branch_effect_supported(effect, has_casting_modifier)),
        crate::SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            matches!(effect.as_ref(), crate::SpellEffect::ApplyCondition { .. })
        }
        _ => false,
    }
}

fn hostile_spell_save_branch_effect_supported(
    effect: &crate::SpellEffect,
    has_casting_modifier: bool,
) -> bool {
    match effect {
        crate::SpellEffect::Damage { .. } | crate::SpellEffect::ApplyCondition { .. } => true,
        crate::SpellEffect::CastingAbilityDamage { .. } | crate::SpellEffect::Knockback { .. } => {
            has_casting_modifier
        }
        crate::SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            matches!(effect.as_ref(), crate::SpellEffect::ApplyCondition { .. })
        }
        _ => false,
    }
}

const fn legacy_dedication_upkeep_due() -> bool {
    true
}

// Serde's `skip_serializing_if` requires a predicate that borrows the field.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_zero(value: &u16) -> bool {
    *value == 0
}

/// One active, ruleset-named condition on a combatant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatCondition {
    /// Optional player description for a condition that permits appearance edits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance_description: Option<String>,
    /// Combatant affected by the condition.
    pub target: CombatTarget,
    /// Condition identifier supplied by the ruleset.
    pub condition: ContentId,
    /// Spell that created this condition, when it came from a spell cast.
    #[serde(default)]
    pub source_spell: Option<ContentId>,
    /// Effective slot level of the spell that created this condition.
    #[serde(default)]
    pub source_spell_level: Option<u8>,
    /// Actual slot level used for concentration when the effective source
    /// level would change whether the spell requires concentration. `None`
    /// preserves the legacy source-level fallback and covers casts where both
    /// levels produce the same concentration result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concentration_slot_level: Option<u8>,
    /// Remaining duration in combat rounds.
    pub rounds_remaining: u16,
    /// Ability save that can end this condition.
    #[serde(default)]
    pub ends_on_save: Option<ContentId>,
    /// Turn timing for the save that can end this condition.
    #[serde(default)]
    pub save_timing: crate::ConditionSaveTiming,
    /// Save or action-escape DC captured when the condition was applied.
    #[serde(default)]
    pub save_dc: Option<u8>,
    /// One-time damage that resolves at the affected creature's next turn end.
    #[serde(default)]
    pub pending_damage: Option<PendingCombatDamage>,
    /// Original cast values for actions granted by this condition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sustained_cast: Option<SustainedCast>,
}

/// Baseline and imposed exhaustion levels for one temporary condition effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporaryExhaustionState {
    /// Condition that owns this temporary exhaustion effect.
    pub condition: ContentId,
    /// Exhaustion level recorded before this condition imposed its effect.
    pub baseline_levels: u8,
    /// Exhaustion level imposed while this condition remains active.
    pub imposed_levels: u8,
}

/// Values carried from the original spell cast into later turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SustainedCast {
    /// Effective level for damage scaling, independent of dispel resistance.
    pub level: u8,
    /// Caster's spell save DC when the effect was applied.
    pub dc: u8,
}

/// A typed damage trigger stored on an active combat condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingCombatDamage {
    /// Damage rule recorded by the spell effect.
    pub damage: SpellDelayedDamage,
    /// Whether the target's successful initial save halves this damage.
    pub half_damage: bool,
}

/// Constitution save prompted by damage while sustaining a spell in a duel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConcentrationSave {
    /// Spell being sustained when damage is applied.
    pub spell: ContentId,
    /// Constitution saving throw, including any proficiency and roll mode.
    pub roll: crate::DiceRoll,
    /// Higher of ten or half the damage taken, rounded down.
    pub dc: i32,
    /// Whether concentration survived the damage.
    pub success: bool,
}

impl CombatState {
    /// Creates runtime state from content-authored duel setup.
    #[must_use]
    pub fn from_setup(setup: DuelSetup) -> Self {
        let enemy_held_objects = setup.enemy_held_objects.clone();
        let battlefield = setup
            .battlefield
            .as_ref()
            .zip(setup.opponent)
            .map(|(field, opponent)| BattlefieldState::new(field, opponent.distance_feet));
        Self {
            prepared_counter: None,
            battlefield,
            enemy_held_objects,
            dropped_objects: Vec::new(),
            enemy_hp: setup.enemy_hp,
            player_life_state: Some(CombatLifeState::Conscious),
            enemy_life_state: Some(CombatLifeState::Conscious),
            setup,
            round: 1,
            last_sunlight_damage_round: None,
            foresight_used_round: None,
            observed_rounds: 0,
            pending_enemy_attack: None,
            pending_enemy_spell: None,
            pending_delayed_spell: None,
            pending_hostile_delayed_spell: None,
            pending_condition_resistance: None,
            pending_hazard_resistances: Vec::new(),
            player_reaction_used: false,
            item_available: true,
            conditions: Vec::new(),
            areas: Vec::new(),
            enemy_exhaustion_levels: 0,
            temporary_exhaustion: None,
            bonus_action_used: false,
            pending_martial_grapple: false,
            bonus_spell_limits_action: false,
            player_movement_used: false,
            player_movement_spent_feet: 0,
            dedication_upkeep_due: false,
            outcome: None,
        }
    }

    /// Returns the saved life state, or infers it for a save made before life
    /// states were recorded.
    #[must_use]
    pub fn life_state(&self, target: CombatTarget, player_hp: i32) -> CombatLifeState {
        let (saved_state, hit_points) = match target {
            CombatTarget::Player => (self.player_life_state, player_hp),
            CombatTarget::Enemy => (self.enemy_life_state, self.enemy_hp),
        };
        match (hit_points > 0, saved_state) {
            (true, _) => CombatLifeState::Conscious,
            (false, Some(CombatLifeState::Stable)) => CombatLifeState::Stable,
            (false, _) => CombatLifeState::Downed,
        }
    }

    /// Updates the saved life state for one duel participant.
    pub fn set_life_state(&mut self, target: CombatTarget, life_state: CombatLifeState) {
        match target {
            CombatTarget::Player => self.player_life_state = Some(life_state),
            CombatTarget::Enemy => self.enemy_life_state = Some(life_state),
        }
    }

    /// Reports whether terrain or an area blocks sight between battlefield actors.
    pub(crate) fn actor_sight_blocked(
        &self,
        from: &BattlefieldActor,
        to: &BattlefieldActor,
    ) -> bool {
        if self
            .zone_visibility(from, to)
            .is_some_and(|(visible, _)| !visible)
        {
            return true;
        }
        let (player, opponent, source, target) = if let Some(field) = &self.battlefield {
            let position = |actor| field.positions.get(actor).copied();
            let (Some(player), Some(opponent), Some(source), Some(target)) = (
                position(&BattlefieldActor::Player),
                position(&BattlefieldActor::Opponent),
                position(from),
                position(to),
            ) else {
                return true;
            };
            (player, opponent, source, target)
        } else {
            let Some(opponent) = self.setup.opponent else {
                return true;
            };
            let position = |actor: &BattlefieldActor| match actor {
                BattlefieldActor::Player | BattlefieldActor::Companion(_) => Some(0),
                BattlefieldActor::Opponent => Some(i32::from(opponent.distance_feet)),
                BattlefieldActor::Other(_) => None,
            };
            let (Some(source), Some(target)) = (position(from), position(to)) else {
                return true;
            };
            (0, i32::from(opponent.distance_feet), source, target)
        };
        // Area coordinates follow the player toward the opponent on the fixed axis.
        let direction = if opponent < player { -1 } else { 1 };
        let relative = |position: i32| position.saturating_sub(player).saturating_mul(direction);
        self.areas.iter().any(|area| {
            area.kind == CombatAreaKind::HeavyObscurement
                && area.intersects_sight_segment(relative(source), relative(target))
        })
    }

    /// Reports whether an active heavy-obscurement area intersects sight
    /// between two combatants in this duel.
    #[must_use]
    pub fn area_blocks_sight_between(&self, from: CombatTarget, to: CombatTarget) -> bool {
        if self
            .zone_visibility(&from.into(), &to.into())
            .is_some_and(|(visible, _)| !visible)
        {
            return true;
        }
        let Some(opponent) = self.setup.opponent else {
            return false;
        };
        let position = |target| match target {
            CombatTarget::Player => 0,
            CombatTarget::Enemy => i32::from(opponent.distance_feet),
        };
        self.areas.iter().any(|area| {
            area.kind == CombatAreaKind::HeavyObscurement
                && area.intersects_sight_segment(position(from), position(to))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_held_object_save_defaults_to_no_disarm_protection() {
        let previous = r#"(id: "test.object.practice-wand", title: "Practice Wand")"#;
        let object: HeldDuelObject =
            ron::from_str(previous).expect("old held-object saves should remain readable");

        assert_eq!(object.disarm_advantage_expires_after_round, None);
        let serialized = ron::ser::to_string(&object).expect("held object should serialize");
        assert!(!serialized.contains("disarm_advantage_expires_after_round"));
    }

    #[test]
    fn persistent_area_tracks_player_motion_and_checks_obscured_segments() {
        let mut area = CombatArea {
            kind: CombatAreaKind::HeavyObscurement,
            source_spell: ContentId::new("test.spell.nebulus").expect("valid spell ID"),
            center_feet_from_player: 30,
            radius_feet: 20,
            rounds_remaining: 10,
            requires_concentration: true,
            disperses_at_wind_speed_mph: Some(10),
        };

        assert!(area.contains_combatant(CombatTarget::Enemy, 45));
        assert!(area.intersects_sight_segment(0, 60));
        assert!(!area.intersects_sight_segment(0, 5));
        assert!(area.intersects_sight_segment(60, 0));

        area.follow_player_distance_change(60, 45);
        assert_eq!(area.center_feet_from_player, 15);
        area.follow_player_distance_change(45, 60);
        assert_eq!(area.center_feet_from_player, 30);

        area.rounds_remaining = 0;
        assert!(!area.contains_combatant(CombatTarget::Enemy, 45));
        assert!(!area.intersects_sight_segment(0, 60));
    }

    #[test]
    fn previous_duel_opponent_content_defaults_target_facts_to_unknown() {
        let previous =
            r"(kind: Undead, distance_feet: 30, visible: true, magical_resistance: false)";
        let opponent: DuelOpponent =
            ron::from_str(previous).expect("previous opponent content should remain readable");

        assert_eq!(opponent.size, None);
        assert_eq!(opponent.on_ground, None);
    }

    #[test]
    fn hostile_spell_support_matches_the_enemy_casting_data() {
        let damage = crate::SpellEffect::Damage {
            dice: vec![crate::DiceGroup { count: 1, sides: 6 }],
            damage_type: ContentId::new("core.damage.force").expect("valid damage ID"),
            double_damage_to_magic_resistance: false,
        };
        let save = crate::SpellEffect::SavingThrow {
            ability: ContentId::new("core.ability.dexterity").expect("valid ability ID"),
            on_success: vec![damage.clone()],
            on_failure: vec![damage.clone()],
            half_damage_on_success: true,
            upcast: Vec::new(),
        };
        assert!(hostile_spell_effects_supported(std::slice::from_ref(&save)));
        let attack = crate::SpellEffect::RangedSpellAttack {
            on_hit: vec![damage],
            on_hit_cantrip_scaling: Vec::new(),
            on_hit_upcast: Vec::new(),
            additional_attacks_upcast: Vec::new(),
        };
        assert!(!hostile_spell_effects_supported(std::slice::from_ref(
            &attack
        )));
        assert!(hostile_spell_effects_supported_with_attack_bonus(
            std::slice::from_ref(&attack),
            Some(5)
        ));
        let ability_damage_attack = crate::SpellEffect::RangedSpellAttack {
            on_hit: vec![crate::SpellEffect::CastingAbilityDamage {
                dice: vec![crate::DiceGroup { count: 1, sides: 6 }],
                damage_type: ContentId::new("core.damage.force").expect("valid damage ID"),
                ability_modifier_multiplier: 1,
                double_damage_to_magic_resistance: false,
            }],
            on_hit_cantrip_scaling: Vec::new(),
            on_hit_upcast: Vec::new(),
            additional_attacks_upcast: Vec::new(),
        };
        assert!(hostile_spell_effects_need_casting_ability_modifier(
            std::slice::from_ref(&ability_damage_attack)
        ));
        assert!(!hostile_spell_effects_supported_with_attack_bonus(
            std::slice::from_ref(&ability_damage_attack),
            Some(5)
        ));
        assert!(hostile_spell_effects_supported_with_caster_stats(
            std::slice::from_ref(&ability_damage_attack),
            Some(5),
            Some(3)
        ));
        let knockback_save = crate::SpellEffect::SavingThrow {
            ability: ContentId::new("core.ability.strength").expect("valid ability ID"),
            on_success: vec![crate::SpellEffect::Knockback {
                base_feet: 5,
                casting_modifier_multiplier: 1,
                feet_per_spell_level_above_base: 0,
                allow_held_object_target: false,
                contest_strength_modifier: None,
            }],
            on_failure: Vec::new(),
            half_damage_on_success: false,
            upcast: Vec::new(),
        };
        assert!(hostile_spell_effects_need_casting_ability_modifier(
            std::slice::from_ref(&knockback_save)
        ));
        assert!(hostile_spell_effects_supported_with_caster_stats(
            std::slice::from_ref(&knockback_save),
            None,
            Some(3)
        ));
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the compatibility test covers all serialized combat fields and legacy defaults"
    )]
    #[test]
    fn pre_bonus_action_combat_payload_defaults_to_unused() {
        let setup = DuelSetup {
            rest_interruption: None,
            enemy_aura: None,
            player_surprised: false,
            battlefield: None,
            encounter_id: ContentId::new("test.encounter").expect("valid encounter ID"),
            enemy_name: "Training Shade".to_owned(),
            enemy_hp: 4,
            enemy_ac: 12,
            enemy_attack_bonus: 2,
            enemy_saving_throw_modifiers: BTreeMap::new(),
            enemy_damage_resistances: Vec::new(),
            enemy_damage_immunities: Vec::new(),
            enemy_damage_vulnerabilities: Vec::new(),
            enemy_basic_attack_damage_type: None,
            enemy_basic_attack_magical: false,
            enemy_ability_check_modifiers: std::collections::BTreeMap::new(),
            movement: None,
            enemy_spell_action: None,
            enemy_damage: DiceRollRequest {
                label: "shade damage".to_owned(),
                dice: Vec::new(),
                modifier: 0,
                mode: crate::RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
            escape_dc: 12,
            victory_target: None,
            escape_target: None,
            defeat_target: None,
            item_name: "Tonic".to_owned(),
            opponent: None,
            enemy_held_objects: Vec::new(),
            item_heal: 4,
        };
        let mut current = CombatState::from_setup(setup);
        current.player_movement_used = true;
        current.player_movement_spent_feet = 15;
        let serialized = ron::ser::to_string(&current).expect("combat state should serialize");
        let legacy = serialized
            .replace("bonus_action_used:false,", "")
            .replace("bonus_spell_limits_action:false,", "")
            .replace("enemy_exhaustion_levels:0,", "")
            .replace("player_reaction_used:false,", "")
            .replace("dedication_upkeep_due:false,", "")
            .replace("player_life_state:Some(Conscious),", "")
            .replace("enemy_life_state:Some(Conscious),", "")
            .replace("player_movement_spent_feet:15,", "")
            .replace("enemy_saving_throw_modifiers:{},", "")
            .replace("enemy_held_objects:[],", "")
            .replace("dropped_objects:[],", "")
            .replace("areas:[],", "")
            .replace("opponent:None,", "");
        assert_ne!(
            serialized, legacy,
            "the new field should be present in current saves"
        );

        let restored: CombatState =
            ron::from_str(&legacy).expect("legacy combat payload should deserialize");
        assert!(!restored.bonus_action_used);
        assert!(!restored.bonus_spell_limits_action);
        assert_eq!(restored.enemy_exhaustion_levels, 0);
        assert!(restored.player_movement_used);
        assert_eq!(restored.player_movement_spent_feet, 0);
        assert!(restored.dedication_upkeep_due);
        assert!(restored.pending_enemy_attack.is_none());
        assert!(restored.pending_enemy_spell.is_none());
        assert!(restored.pending_condition_resistance.is_none());
        assert!(!restored.player_reaction_used);
        assert!(restored.setup.enemy_saving_throw_modifiers.is_empty());
        assert!(restored.setup.enemy_damage_resistances.is_empty());
        assert!(restored.setup.enemy_damage_immunities.is_empty());
        assert!(restored.setup.enemy_basic_attack_damage_type.is_none());
        assert!(restored.setup.enemy_spell_action.is_none());
        assert!(restored.setup.opponent.is_none());
        assert!(restored.setup.enemy_held_objects.is_empty());
        assert!(restored.enemy_held_objects.is_empty());
        assert!(restored.dropped_objects.is_empty());
        assert!(restored.areas.is_empty());
        assert_eq!(
            restored.life_state(CombatTarget::Enemy, 10),
            CombatLifeState::Conscious
        );

        let mut paused = restored;
        paused.pending_enemy_attack = Some(PendingEnemyAttack {
            roll: crate::DiceRoll {
                request: DiceRollRequest {
                    label: "Training Shade attack".to_owned(),
                    dice: vec![crate::DiceGroup {
                        count: 1,
                        sides: 20,
                    }],
                    modifier: 2,
                    mode: crate::RollMode::Normal,
                    drop_lowest: 0,
                    drop_highest: 0,
                    d20_floor: None,
                },
                dice: vec![crate::RolledDie {
                    sides: 20,
                    value: 12,
                    kept: true,
                }],
                total: 14,
            },
            target_ac: 12,
            available_spells: vec![ContentId::new("test.spell.protego").expect("valid spell ID")],
        });
        let paused_save = ron::ser::to_string(&paused).expect("paused combat should serialize");
        let paused_restored: CombatState =
            ron::from_str(&paused_save).expect("paused combat should deserialize");
        assert_eq!(
            paused_restored.pending_enemy_attack,
            paused.pending_enemy_attack
        );

        paused.pending_enemy_attack = None;
        paused.pending_condition_resistance = Some(PendingConditionResistance {
            source_spell: ContentId::new("test.spell.binding").expect("valid spell ID"),
            resource: ContentId::new("test.resource.condition-resistance")
                .expect("valid resource ID"),
            conditions: vec![ContentId::new("test.condition.bound").expect("valid condition ID")],
        });
        paused.player_reaction_used = true;
        let reaction_save =
            ron::ser::to_string(&paused).expect("condition reaction should serialize");
        let reaction_restored: CombatState =
            ron::from_str(&reaction_save).expect("condition reaction should deserialize");
        assert_eq!(
            reaction_restored.pending_condition_resistance,
            paused.pending_condition_resistance
        );
        assert!(reaction_restored.player_reaction_used);

        let legacy_downed = legacy.replace("enemy_hp:4,", "enemy_hp:0,");
        let restored_downed: CombatState =
            ron::from_str(&legacy_downed).expect("legacy zero-HP combat should deserialize");
        assert_eq!(
            restored_downed.life_state(CombatTarget::Enemy, 10),
            CombatLifeState::Downed
        );

        let mut inconsistent = restored_downed;
        inconsistent.enemy_life_state = Some(CombatLifeState::Conscious);
        assert_eq!(
            inconsistent.life_state(CombatTarget::Enemy, 10),
            CombatLifeState::Downed,
            "zero hit points cannot be conscious even if a save says otherwise"
        );
        inconsistent.enemy_life_state = Some(CombatLifeState::Stable);
        assert_eq!(
            inconsistent.life_state(CombatTarget::Enemy, 10),
            CombatLifeState::Stable
        );
        inconsistent.enemy_hp = 1;
        assert_eq!(
            inconsistent.life_state(CombatTarget::Enemy, 10),
            CombatLifeState::Conscious,
            "positive hit points restore consciousness"
        );
    }

    #[test]
    fn old_opponent_and_condition_payloads_default_new_spell_fields() {
        let hostile_action: DuelHostileSpellAction = ron::from_str(
            "(spell: \"test.spell.hostile\", cast_level: 0, save_dc: 14, directly_targeted: [Player])",
        )
        .expect("older hostile actions omit the caster level and area list");
        assert_eq!(hostile_action.caster_level, 1);
        assert_eq!(hostile_action.spell_attack_bonus, None);
        assert_eq!(hostile_action.spellcasting_ability_modifier, None);
        assert!(hostile_action.has_valid_setup());
        let mut invalid_modifier = hostile_action.clone();
        invalid_modifier.spellcasting_ability_modifier = Some(11);
        assert!(!invalid_modifier.has_valid_setup());
        invalid_modifier.spellcasting_ability_modifier = Some(-6);
        assert!(!invalid_modifier.has_valid_setup());
        assert!(hostile_action.area_targets.is_empty());

        let opponent: DuelOpponent =
            ron::from_str("(kind: Living, distance_feet: 30, visible: true)")
                .expect("older opponent records omit optional encounter facts");
        assert!(opponent.hostile);
        assert!(!opponent.attracted_to_character);
        assert!(!opponent.magical_resistance);
        assert_eq!(opponent.wearing_shoes, None);

        let condition: CombatCondition = ron::from_str(
            "(target: Enemy, condition: \"test.condition.blinded\", rounds_remaining: 10)",
        )
        .expect("older conditions omit their save-ending fields");
        assert_eq!(condition.ends_on_save, None);
        assert_eq!(condition.save_dc, None);
        assert_eq!(condition.pending_damage, None);
        assert_eq!(condition.source_spell, None);
        assert_eq!(condition.source_spell_level, None);
        assert_eq!(condition.save_timing, crate::ConditionSaveTiming::EndOfTurn);

        let effect: crate::SpellEffect =
            ron::from_str("ApplyCondition(condition: \"test.condition.wound\", rounds: 1)")
                .expect("older spell effects omit their delayed-damage field");
        assert!(matches!(
            effect,
            crate::SpellEffect::ApplyCondition {
                damage_at_target_turn_end: None,
                save_timing: crate::ConditionSaveTiming::EndOfTurn,
                ..
            }
        ));

        let save_event = crate::GameEvent::CombatConditionSaveResolved {
            target: CombatTarget::Enemy,
            condition: ContentId::new("test.condition.wound")
                .expect("condition ID should be valid"),
            roll: Box::new(crate::DiceRoll {
                request: crate::DiceRollRequest {
                    label: "condition save".to_owned(),
                    dice: vec![crate::DiceGroup {
                        count: 1,
                        sides: 20,
                    }],
                    modifier: 0,
                    mode: crate::RollMode::Normal,
                    drop_lowest: 0,
                    drop_highest: 0,
                    d20_floor: None,
                },
                dice: vec![crate::RolledDie {
                    sides: 20,
                    value: 12,
                    kept: true,
                }],
                total: 12,
            }),
            dc: 13,
            timing: crate::ConditionSaveTiming::StartOfTurn,
            penalty_condition: None,
            penalty_roll: None,
            success: false,
        };
        let serialized = ron::ser::to_string(&save_event).expect("save event should serialize");
        let (prefix, timing_and_rest) = serialized
            .split_once("timing:")
            .expect("current save events include their turn timing");
        let (_, rest) = timing_and_rest
            .split_once(',')
            .expect("save timing precedes the save outcome");
        let legacy = format!("{prefix}{rest}");
        let restored: crate::GameEvent =
            ron::from_str(&legacy).expect("old save events default their timing");
        assert!(matches!(
            restored,
            crate::GameEvent::CombatConditionSaveResolved {
                timing: crate::ConditionSaveTiming::EndOfTurn,
                ..
            }
        ));
    }
}
