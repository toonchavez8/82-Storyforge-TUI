//! Spell casting and target selection.

use super::{Deserialize, Serialize};

const fn default_spell_component() -> bool {
    true
}

/// Cast timing and targeting policy for a spell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "these independent casting flags describe separate pack-authored spell rules"
)]
pub struct SpellCasting {
    /// Action cost during a duel.
    #[serde(default)]
    pub time: SpellCastingTime,
    /// Additional restrictions for an actor target.
    #[serde(default)]
    pub targets: SpellTargets,
    /// Additional creatures this spell can target per slot level above its
    /// base spell level. The base cast always targets one creature.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub additional_targets_per_slot_above_base: u8,
    /// Whether the spell's source range is touch. Its normal duel reach is five feet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub touch_range: bool,
    /// Creature kind that makes saving throws against this spell with Disadvantage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_disadvantage_for: Option<crate::DuelCreatureKind>,
    /// Additional creature kinds that roll this spell's saves with Disadvantage.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub save_disadvantage_for_kinds: Vec<crate::DuelCreatureKind>,
    /// Whether an opponent fighting the caster has Advantage on saves against
    /// this spell. Combat targets other than the player are opponents here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub save_advantage_if_target_fighting_caster: bool,
    /// Whether this cantrip may consume a higher-level slot to gain its
    /// configured slot scaling.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cantrip_slot_upcast: bool,
    /// Whether this cast ends the player's prior concentration and its
    /// ongoing conditions persist only while the player concentrates.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub concentration: bool,
    /// Highest spell-slot level that still requires concentration.
    ///
    /// When absent, a concentration spell requires concentration at every
    /// cast level. When set, casts above this level keep their effects without
    /// requiring or ending concentration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concentration_required_through_slot_level: Option<u8>,
    /// Whether the spell requires an action at the start of each turn to keep
    /// its ongoing effects active.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dedication: bool,
    /// Combat trigger that permits this spell to be cast as a reaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reaction_trigger: Option<SpellReactionTrigger>,
    /// Incoming spell that also permits this spell as a reaction when it
    /// directly targets the caster. This supplements `reaction_trigger`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub targeted_spell_reaction: Option<crate::ContentId>,
    /// Whether the spell uses a verbal component.
    #[serde(default = "default_spell_component")]
    pub verbal_component: bool,
    /// Whether the spell uses a somatic component.
    #[serde(default = "default_spell_component")]
    pub somatic_component: bool,
}

impl Default for SpellCasting {
    fn default() -> Self {
        Self {
            time: SpellCastingTime::default(),
            targets: SpellTargets::default(),
            additional_targets_per_slot_above_base: 0,
            touch_range: false,
            save_disadvantage_for: None,
            save_disadvantage_for_kinds: Vec::new(),
            save_advantage_if_target_fighting_caster: false,
            cantrip_slot_upcast: false,
            concentration: false,
            concentration_required_through_slot_level: None,
            dedication: false,
            reaction_trigger: None,
            targeted_spell_reaction: None,
            verbal_component: true,
            somatic_component: true,
        }
    }
}

impl SpellCasting {
    /// Maximum targets for a spell cast at the supplied slot level.
    ///
    /// Content defines the number of extra targets granted by each slot above
    /// the spell's base level. Invalid lower slot levels behave as the base
    /// cast so callers can use this for previews before slot validation.
    #[must_use]
    pub const fn maximum_targets_at_slot_level(&self, base_spell_level: u8, slot_level: u8) -> u8 {
        1_u8.saturating_add(
            slot_level
                .saturating_sub(base_spell_level)
                .saturating_mul(self.additional_targets_per_slot_above_base),
        )
    }
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if callback accepts a reference"
)]
const fn is_zero(value: &u8) -> bool {
    *value == 0
}

/// Event that allows a spell to be cast using the caster's reaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpellReactionTrigger {
    /// The caster is hit by an attack.
    WhenHitByAttack,
    /// The caster sees an opponent attempt a spell within range.
    WhenOpponentCastsSpell,
}

/// Action required to cast a spell in combat.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpellCastingTime {
    /// Resolve the spell and end the player's turn.
    #[default]
    Action,
    /// Spend the player's bonus action and keep the turn open.
    BonusAction {
        /// Apply the ruleset's cantrip-only restriction to the next action.
        action_cantrip_only: bool,
    },
}

/// Which combatants move when a pull effect resolves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PullMode {
    /// Move both combatants, or move the one that remains able to move.
    #[default]
    BothOrAvailable,
    /// Move only the caster, as when the target resists the pull.
    CasterOnly,
}

/// Additional conditions a spell's target must meet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpellTargets {
    /// Use the actors normally available to targeted spells.
    #[default]
    AnyActor,
    /// Require the caster as the target.
    SelfOnly,
    /// Require a visible creature in range, excluding undead and constructs.
    VisibleLivingWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require a visible wizarding being in range; beasts are excluded unless
    /// a character feature explicitly permits that Healing spell target.
    VisibleBeingWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require a visible creature in range without restricting creature kind.
    VisibleCreatureWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require a visible duel opponent in range; the caster is not a valid target.
    VisibleOpponentWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Target a creature within range without requiring sight.
    CreatureWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require a visible opponent of the specified kind in range.
    VisibleCreatureKindWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
        /// Required creature kind.
        kind: crate::DuelCreatureKind,
    },
    /// Require a visible creature in range that is not undead.
    VisibleCreatureExceptUndeadWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require a visible humanoid in range.
    VisibleHumanoidWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require a visible creature in range, adding range for each slot above
    /// the spell's base level.
    VisibleCreatureWithinRangeBySlot {
        /// Maximum distance from the caster at the spell's base level.
        base_feet: u16,
        /// Spell slot level at which the base range applies.
        base_slot_level: u8,
        /// Additional range for each slot level above the spell's base level.
        feet_per_slot_above_base: u16,
    },
    /// Require a visible, shoe-wearing creature in range.
    VisibleCreatureWearingShoesWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require a visible creature in range whose size fits an upcastable space.
    ///
    /// Each slot level above `base_slot_level` raises the maximum creature size
    /// by `size_increases_per_slot_above` categories, up to Gargantuan.
    VisibleCreatureWithinSizeBySlot {
        /// Maximum distance from the caster in feet.
        feet: u16,
        /// Spell slot level at which the base space applies.
        base_slot_level: u8,
        /// Largest creature size that fits the base space.
        base_maximum_size: crate::CreatureSize,
        /// Size categories added for each slot level above the base.
        size_increases_per_slot_above: u8,
    },
    /// Select a five-foot point within range for an area spell.
    PointWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require the selected target to be the duel opponent within range.
    OpponentWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require a visible, grounded duel opponent in range at or below a maximum size.
    VisibleGroundedOpponentAtMostSizeWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
        /// Largest creature size that can be targeted.
        maximum_size: crate::CreatureSize,
    },
    /// Require a being in range; beasts become valid targets at this spell
    /// slot level and above.
    BeingOrBeastWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
        /// Minimum effective spell level at which a beast can be targeted.
        beasts_from_slot: u8,
    },
}

impl SpellTargets {
    /// Whether this target policy can represent a spell whose source range is touch.
    #[must_use]
    pub const fn supports_touch_range(self) -> bool {
        matches!(
            self,
            Self::SelfOnly
                | Self::VisibleLivingWithin { feet: 5 }
                | Self::VisibleBeingWithin { feet: 5 }
                | Self::VisibleCreatureWithin { feet: 5 }
                | Self::VisibleOpponentWithin { feet: 5 }
                | Self::CreatureWithin { feet: 5 }
                | Self::VisibleCreatureKindWithin { feet: 5, .. }
                | Self::VisibleCreatureExceptUndeadWithin { feet: 5 }
                | Self::VisibleHumanoidWithin { feet: 5 }
                | Self::OpponentWithin { feet: 5 }
        )
    }

    /// Extends a spell's range while preserving its target restrictions.
    ///
    /// Touch range becomes 60 feet. Other measured ranges and their slot
    /// scaling double. Self and unspecified ranges remain unchanged. Returns
    /// `None` if a measured range exceeds the supported distance.
    #[must_use]
    pub fn extended_range(self, touch_range: bool) -> Option<Self> {
        if touch_range && !self.supports_touch_range() {
            return None;
        }
        let range = |feet: u16| {
            if touch_range {
                Some(60)
            } else {
                feet.checked_mul(2)
            }
        };
        Some(match self {
            Self::AnyActor | Self::SelfOnly => self,
            Self::VisibleLivingWithin { feet } => Self::VisibleLivingWithin { feet: range(feet)? },
            Self::VisibleBeingWithin { feet } => Self::VisibleBeingWithin { feet: range(feet)? },
            Self::VisibleCreatureWithin { feet } => {
                Self::VisibleCreatureWithin { feet: range(feet)? }
            }
            Self::VisibleOpponentWithin { feet } => {
                Self::VisibleOpponentWithin { feet: range(feet)? }
            }
            Self::CreatureWithin { feet } => Self::CreatureWithin { feet: range(feet)? },
            Self::VisibleCreatureKindWithin { feet, kind } => Self::VisibleCreatureKindWithin {
                feet: range(feet)?,
                kind,
            },
            Self::VisibleCreatureExceptUndeadWithin { feet } => {
                Self::VisibleCreatureExceptUndeadWithin { feet: range(feet)? }
            }
            Self::VisibleHumanoidWithin { feet } => {
                Self::VisibleHumanoidWithin { feet: range(feet)? }
            }
            Self::VisibleCreatureWithinRangeBySlot {
                base_feet,
                base_slot_level,
                feet_per_slot_above_base,
            } => Self::VisibleCreatureWithinRangeBySlot {
                base_feet: range(base_feet)?,
                base_slot_level,
                feet_per_slot_above_base: feet_per_slot_above_base.checked_mul(2)?,
            },
            Self::VisibleCreatureWearingShoesWithin { feet } => {
                Self::VisibleCreatureWearingShoesWithin { feet: range(feet)? }
            }
            Self::VisibleCreatureWithinSizeBySlot {
                feet,
                base_slot_level,
                base_maximum_size,
                size_increases_per_slot_above,
            } => Self::VisibleCreatureWithinSizeBySlot {
                feet: range(feet)?,
                base_slot_level,
                base_maximum_size,
                size_increases_per_slot_above,
            },
            Self::PointWithin { feet } => Self::PointWithin { feet: range(feet)? },
            Self::OpponentWithin { feet } => Self::OpponentWithin { feet: range(feet)? },
            Self::VisibleGroundedOpponentAtMostSizeWithin { feet, maximum_size } => {
                Self::VisibleGroundedOpponentAtMostSizeWithin {
                    feet: range(feet)?,
                    maximum_size,
                }
            }
            Self::BeingOrBeastWithin {
                feet,
                beasts_from_slot,
            } => Self::BeingOrBeastWithin {
                feet: range(feet)?,
                beasts_from_slot,
            },
        })
    }

    /// Whether this target policy requires the caster to see the opponent.
    #[must_use]
    pub const fn requires_visible_opponent(self) -> bool {
        matches!(
            self,
            Self::VisibleLivingWithin { .. }
                | Self::VisibleBeingWithin { .. }
                | Self::VisibleCreatureWithin { .. }
                | Self::VisibleOpponentWithin { .. }
                | Self::VisibleCreatureKindWithin { .. }
                | Self::VisibleCreatureExceptUndeadWithin { .. }
                | Self::VisibleHumanoidWithin { .. }
                | Self::VisibleCreatureWithinRangeBySlot { .. }
                | Self::VisibleCreatureWearingShoesWithin { .. }
                | Self::VisibleCreatureWithinSizeBySlot { .. }
                | Self::VisibleGroundedOpponentAtMostSizeWithin { .. }
        )
    }

    /// Whether an active duel opponent meets the spell's target requirements.
    #[must_use]
    pub fn allows_opponent(self, opponent: Option<crate::DuelOpponent>) -> bool {
        self.allows_opponent_at_level(opponent, 0)
    }

    /// Whether an active duel opponent meets the spell's target requirements
    /// at the effective spell-slot level.
    #[must_use]
    pub fn allows_opponent_at_level(
        self,
        opponent: Option<crate::DuelOpponent>,
        effective_spell_level: u8,
    ) -> bool {
        match self {
            Self::AnyActor => true,
            Self::SelfOnly | Self::PointWithin { .. } => false,
            Self::VisibleLivingWithin { feet } => opponent.is_some_and(|opponent| {
                opponent.visible
                    && opponent.distance_feet <= feet
                    && matches!(
                        opponent.kind,
                        crate::DuelCreatureKind::Living
                            | crate::DuelCreatureKind::Humanoid
                            | crate::DuelCreatureKind::Beast
                            | crate::DuelCreatureKind::Ooze
                            | crate::DuelCreatureKind::Boggart
                    )
            }),
            Self::VisibleBeingWithin { feet } => opponent.is_some_and(|opponent| {
                opponent.visible
                    && opponent.distance_feet <= feet
                    && opponent.kind == crate::DuelCreatureKind::Living
            }),
            Self::VisibleCreatureWithin { feet } => {
                opponent.is_some_and(|opponent| opponent.visible && opponent.distance_feet <= feet)
            }
            Self::VisibleOpponentWithin { feet } => {
                opponent.is_some_and(|opponent| opponent.visible && opponent.distance_feet <= feet)
            }
            Self::CreatureWithin { feet } => {
                opponent.is_some_and(|opponent| opponent.distance_feet <= feet)
            }
            Self::VisibleCreatureKindWithin { feet, kind } => opponent.is_some_and(|opponent| {
                opponent.visible && opponent.distance_feet <= feet && opponent.kind == kind
            }),
            Self::VisibleCreatureExceptUndeadWithin { feet } => opponent.is_some_and(|opponent| {
                opponent.visible
                    && opponent.distance_feet <= feet
                    && opponent.kind != crate::DuelCreatureKind::Undead
            }),
            Self::VisibleHumanoidWithin { feet } => opponent.is_some_and(|opponent| {
                opponent.visible
                    && opponent.distance_feet <= feet
                    && opponent.kind == crate::DuelCreatureKind::Humanoid
            }),
            Self::VisibleCreatureWithinRangeBySlot {
                base_feet,
                base_slot_level,
                feet_per_slot_above_base,
            } => {
                let range = u32::from(base_feet)
                    + u32::from(feet_per_slot_above_base)
                        * u32::from(effective_spell_level.saturating_sub(base_slot_level));
                opponent.is_some_and(|opponent| {
                    opponent.visible && u32::from(opponent.distance_feet) <= range
                })
            }
            Self::VisibleCreatureWearingShoesWithin { feet } => opponent.is_some_and(|opponent| {
                opponent.visible
                    && opponent.distance_feet <= feet
                    && opponent.wearing_shoes == Some(true)
            }),
            Self::VisibleCreatureWithinSizeBySlot { feet, .. } => {
                opponent.is_some_and(|opponent| {
                    opponent.visible
                        && opponent.distance_feet <= feet
                        && opponent.size.is_some_and(|size| {
                            self.maximum_size_at_level(effective_spell_level)
                                .is_some_and(|maximum_size| size <= maximum_size)
                        })
                })
            }
            Self::OpponentWithin { feet } => {
                opponent.is_some_and(|opponent| opponent.distance_feet <= feet)
            }
            Self::VisibleGroundedOpponentAtMostSizeWithin { feet, maximum_size } => opponent
                .is_some_and(|opponent| {
                    opponent.visible
                        && opponent.on_ground == Some(true)
                        && opponent.distance_feet <= feet
                        && opponent.size.is_some_and(|size| size <= maximum_size)
                }),
            Self::BeingOrBeastWithin {
                feet,
                beasts_from_slot,
            } => opponent.is_some_and(|opponent| {
                opponent.distance_feet <= feet
                    && match opponent.kind {
                        crate::DuelCreatureKind::Living | crate::DuelCreatureKind::Humanoid => true,
                        crate::DuelCreatureKind::Beast => effective_spell_level >= beasts_from_slot,
                        crate::DuelCreatureKind::Undead
                        | crate::DuelCreatureKind::Construct
                        | crate::DuelCreatureKind::Ooze
                        | crate::DuelCreatureKind::Boggart => false,
                    }
            }),
        }
    }

    /// Whether this spell's targeting policy allows the player as target.
    #[must_use]
    pub const fn allows_player(self) -> bool {
        !matches!(
            self,
            Self::OpponentWithin { .. }
                | Self::VisibleOpponentWithin { .. }
                | Self::VisibleCreatureKindWithin { .. }
                | Self::VisibleCreatureWearingShoesWithin { .. }
                | Self::VisibleCreatureWithinSizeBySlot { .. }
                | Self::VisibleCreatureWithinRangeBySlot { .. }
                | Self::VisibleGroundedOpponentAtMostSizeWithin { .. }
                | Self::BeingOrBeastWithin { .. }
        )
    }

    /// Maximum creature size allowed by the spell slot, when size-limited.
    #[must_use]
    pub const fn maximum_size_at_level(
        self,
        effective_spell_level: u8,
    ) -> Option<crate::CreatureSize> {
        match self {
            Self::VisibleCreatureWithinSizeBySlot {
                base_slot_level,
                base_maximum_size,
                size_increases_per_slot_above,
                ..
            } => Some(size_at_slot_level(
                base_maximum_size,
                effective_spell_level.saturating_sub(base_slot_level),
                size_increases_per_slot_above,
            )),
            Self::VisibleGroundedOpponentAtMostSizeWithin { maximum_size, .. } => {
                Some(maximum_size)
            }
            Self::AnyActor
            | Self::SelfOnly
            | Self::VisibleLivingWithin { .. }
            | Self::VisibleBeingWithin { .. }
            | Self::VisibleCreatureWithin { .. }
            | Self::CreatureWithin { .. }
            | Self::VisibleCreatureKindWithin { .. }
            | Self::VisibleCreatureExceptUndeadWithin { .. }
            | Self::VisibleHumanoidWithin { .. }
            | Self::VisibleCreatureWithinRangeBySlot { .. }
            | Self::VisibleCreatureWearingShoesWithin { .. }
            | Self::PointWithin { .. }
            | Self::OpponentWithin { .. }
            | Self::VisibleOpponentWithin { .. }
            | Self::BeingOrBeastWithin { .. } => None,
        }
    }

    /// Whether this target's slot-based size policy matches the spell level.
    #[must_use]
    pub const fn has_valid_size_upcast(self, spell_level: u8) -> bool {
        match self {
            Self::VisibleCreatureWithinSizeBySlot {
                base_slot_level,
                size_increases_per_slot_above,
                ..
            } => {
                base_slot_level == spell_level
                    && base_slot_level >= 1
                    && base_slot_level <= 9
                    && size_increases_per_slot_above > 0
            }
            _ => true,
        }
    }

    /// Whether this spell's slot-based target range is valid for its level.
    #[must_use]
    pub fn has_valid_range_upcast(self, spell_level: u8) -> bool {
        match self {
            Self::VisibleCreatureWithinRangeBySlot {
                base_feet,
                base_slot_level,
                feet_per_slot_above_base,
            } => {
                base_feet > 0
                    && feet_per_slot_above_base > 0
                    && base_slot_level == spell_level
                    && base_slot_level <= 9
                    && spell_level <= 9
                    && u16::try_from(
                        u32::from(base_feet)
                            + u32::from(feet_per_slot_above_base)
                                * u32::from(9_u8.saturating_sub(base_slot_level)),
                    )
                    .is_ok()
            }
            _ => true,
        }
    }
}

const fn size_at_slot_level(
    base_size: crate::CreatureSize,
    slot_levels_above_base: u8,
    size_increases_per_slot_above: u8,
) -> crate::CreatureSize {
    let mut size = base_size;
    let mut increases = slot_levels_above_base.saturating_mul(size_increases_per_slot_above);
    while increases > 0 {
        size = match size {
            crate::CreatureSize::Tiny => crate::CreatureSize::Small,
            crate::CreatureSize::Small => crate::CreatureSize::Medium,
            crate::CreatureSize::Medium => crate::CreatureSize::Large,
            crate::CreatureSize::Large => crate::CreatureSize::Huge,
            crate::CreatureSize::Huge | crate::CreatureSize::Gargantuan => {
                crate::CreatureSize::Gargantuan
            }
        };
        increases -= 1;
        if matches!(size, crate::CreatureSize::Gargantuan) {
            break;
        }
    }
    size
}
