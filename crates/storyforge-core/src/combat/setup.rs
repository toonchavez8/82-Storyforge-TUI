//! Encounter setup, targeting, and movement models.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{AllyId, BattlefieldDefinition, Cover};
use super::{DuelOpponentDefinition, OpponentId};
use crate::{ContentId, DiceRollRequest, ItemInstance};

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
    /// An additional encounter opponent with a stable identity.
    AdditionalOpponent(OpponentId),
    /// An encounter-local ally with a stable identity.
    Ally(AllyId),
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
    /// Whether an encounter-authored opaque covering blocks magic emitted
    /// from this unattended object.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blocked_by_opaque_covering: bool,
    /// Exact player-owned item instance when a thrown weapon is on the ground.
    ///
    /// Older saves and objects dropped by opponents omit this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_item: Option<ItemInstance>,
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
    /// Campaign actor represented by the primary opponent, when this duel can
    /// end an active social Veela Charm through player or companion harm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enemy_relationship_actor: Option<ContentId>,
    /// Additional opponents in authored response order.
    ///
    /// Older encounters omit this roster and keep their primary opponent in
    /// the legacy fields above.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional_opponents: Vec<DuelOpponentDefinition>,
    /// Objects the opponent holds when the duel begins.
    #[serde(default)]
    pub enemy_held_objects: Vec<HeldDuelObject>,
    /// Unattended objects already on the duel axis when combat begins.
    ///
    /// Their direction can be projected onto the one-dimensional duel axis;
    /// `AtFeet` and `AwayFromPlayer` are the supported Darkness positions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub initial_dropped_objects: Vec<DroppedDuelObject>,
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
    /// Checks that unattended object IDs are unique and have a readable title.
    #[must_use]
    pub fn has_valid_initial_dropped_objects(&self) -> bool {
        let mut ids = std::collections::BTreeSet::new();
        self.initial_dropped_objects.iter().all(|dropped| {
            let object = &dropped.object;
            !object.title.trim().is_empty()
                && !self
                    .enemy_held_objects
                    .iter()
                    .any(|held| held.id == object.id)
                && ids.insert(object.id.clone())
        })
    }

    /// Checks additional opponent identity, profile, and initial position data.
    #[must_use]
    pub fn has_valid_additional_opponents(&self) -> bool {
        if self.additional_opponents.is_empty() {
            return true;
        }
        if self.opponent.is_none() {
            return false;
        }
        let mut seen = std::collections::BTreeSet::new();
        self.additional_opponents
            .iter()
            .all(|opponent| opponent.is_valid() && seen.insert(opponent.id))
    }

    /// Checks that each identical-beast link points to the primary or an earlier beast.
    #[must_use]
    pub fn has_valid_identical_beast_groups(&self) -> bool {
        self.additional_opponents
            .iter()
            .enumerate()
            .all(|(index, opponent)| {
                let Some(parent) = opponent.identical_to else {
                    return true;
                };
                opponent.targeting.kind == crate::DuelCreatureKind::Beast
                    && match parent {
                        CombatTarget::Enemy => self
                            .opponent
                            .is_some_and(|primary| primary.kind == crate::DuelCreatureKind::Beast),
                        CombatTarget::AdditionalOpponent(id) => {
                            id != opponent.id
                                && self.additional_opponents[..index].iter().any(|previous| {
                                    previous.id == id
                                        && previous.targeting.kind == crate::DuelCreatureKind::Beast
                                })
                        }
                        CombatTarget::Player | CombatTarget::Ally(_) => false,
                    }
            })
    }

    /// Whether two stable encounter targets identify the same beast individual or group.
    #[must_use]
    pub fn are_identical_beasts(&self, left: CombatTarget, right: CombatTarget) -> bool {
        let left_identity = self.beast_identity_anchor(left);
        left_identity.is_some() && left_identity == self.beast_identity_anchor(right)
    }

    fn beast_identity_anchor(&self, target: CombatTarget) -> Option<CombatTarget> {
        let mut current = target;
        let mut visited = Vec::new();
        loop {
            if visited.contains(&current) {
                return None;
            }
            visited.push(current);
            match current {
                CombatTarget::Enemy => {
                    return self
                        .opponent
                        .is_some_and(|opponent| opponent.kind == crate::DuelCreatureKind::Beast)
                        .then_some(CombatTarget::Enemy);
                }
                CombatTarget::AdditionalOpponent(id) => {
                    let opponent = self
                        .additional_opponents
                        .iter()
                        .find(|opponent| opponent.id == id)?;
                    if opponent.targeting.kind != crate::DuelCreatureKind::Beast {
                        return None;
                    }
                    match opponent.identical_to {
                        Some(parent) => current = parent,
                        None => return Some(current),
                    }
                }
                CombatTarget::Player | CombatTarget::Ally(_) => return None,
            }
        }
    }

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
