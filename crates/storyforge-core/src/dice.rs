use rand::RngCore;
use serde::{Deserialize, Serialize};

/// How a d20 result should select a die when two dice are rolled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RollMode {
    /// Roll once and keep the result.
    #[default]
    Normal,
    /// Roll twice and keep the higher result.
    Advantage,
    /// Roll twice and keep the lower result.
    Disadvantage,
}

/// One homogeneous group in a dice expression, such as `3d6`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiceGroup {
    /// Number of dice in this group.
    pub count: u8,
    /// Number of sides on each die.
    pub sides: u8,
}

/// A request to roll one or more dice groups.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiceRollRequest {
    /// Player-facing reason for the roll.
    pub label: String,
    /// Dice groups in the expression.
    pub dice: Vec<DiceGroup>,
    /// Flat modifier added after kept dice are summed.
    #[serde(default)]
    pub modifier: i16,
    /// Advantage or disadvantage selection for a d20 request.
    #[serde(default)]
    pub mode: RollMode,
    /// Lowest dice to drop after rolling.
    #[serde(default)]
    pub drop_lowest: u8,
    /// Highest dice to drop after rolling.
    #[serde(default)]
    pub drop_highest: u8,
    /// Optional minimum face applied to each d20 before advantage or
    /// disadvantage selects a result.
    #[serde(default)]
    pub d20_floor: Option<u8>,
}

impl DiceRollRequest {
    /// Returns whether the request can be rolled safely.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        !self.dice.is_empty()
            && self
                .dice
                .iter()
                .all(|group| group.count > 0 && group.sides > 0)
            && self.d20_floor.is_none_or(|floor| {
                (1..=20).contains(&floor) && self.dice.iter().any(|group| group.sides == 20)
            })
            && self
                .dice
                .iter()
                .try_fold(0_i32, |total, group| {
                    total.checked_add(i32::from(group.count) * i32::from(group.sides))
                })
                .is_some_and(|maximum| {
                    maximum <= i32::from(i16::MAX)
                        && maximum + i32::from(self.modifier) <= i32::from(i16::MAX)
                })
    }
}

/// The value of one die, including whether it contributed to the total.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RolledDie {
    /// Number of sides on the die.
    pub sides: u8,
    /// Face that landed.
    pub value: u8,
    /// Whether this die contributes to the total.
    pub kept: bool,
}

/// A complete, replayable dice result for the tray and event log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiceRoll {
    /// Original request, retained for readable replay output.
    pub request: DiceRollRequest,
    /// Every die rolled, including discarded advantage and dropped dice.
    pub dice: Vec<RolledDie>,
    /// Final total after kept dice and the modifier are combined.
    pub total: i16,
}

impl DiceRoll {
    /// Formats the request as a compact dice expression.
    #[must_use]
    pub fn notation(&self) -> String {
        let groups = self
            .request
            .dice
            .iter()
            .map(|group| format!("{}d{}", group.count, group.sides))
            .collect::<Vec<_>>()
            .join(" + ");
        let groups = if groups.is_empty() {
            "ability modifier".to_owned()
        } else {
            groups
        };
        let notation = match self.request.mode {
            RollMode::Normal => groups,
            RollMode::Advantage => format!("{groups} advantage"),
            RollMode::Disadvantage => format!("{groups} disadvantage"),
        };
        match self.request.d20_floor {
            Some(floor) => format!("{notation} (d20 floor {floor})"),
            None => notation,
        }
    }

    /// Formats all rolled faces, modifier, and final total for the dice log.
    #[must_use]
    pub fn summary(&self) -> String {
        let values = self
            .dice
            .iter()
            .map(|die| {
                if die.kept {
                    die.value.to_string()
                } else {
                    format!("{}x", die.value)
                }
            })
            .collect::<Vec<_>>()
            .join(" + ");
        let modifier = match self.request.modifier.cmp(&0) {
            std::cmp::Ordering::Less => format!(" - {}", self.request.modifier.unsigned_abs()),
            std::cmp::Ordering::Equal => String::new(),
            std::cmp::Ordering::Greater => format!(" + {}", self.request.modifier),
        };
        if self.request.dice.is_empty() {
            format!(
                "{}: {} {} = {}",
                self.request.label,
                self.notation(),
                if modifier.is_empty() {
                    "0"
                } else {
                    modifier.trim()
                },
                self.total
            )
        } else {
            format!(
                "{}: {}: {}{} = {}",
                self.request.label,
                self.notation(),
                values,
                modifier,
                self.total
            )
        }
    }
}

/// Rolls a validated dice request from the supplied deterministic stream.
#[must_use]
pub fn roll_dice<R: RngCore>(rng: &mut R, request: &DiceRollRequest) -> Option<DiceRoll> {
    if !request.is_valid() {
        return None;
    }

    let mut dice = Vec::new();
    for (group_index, group) in request.dice.iter().enumerate() {
        for _ in 0..group.count {
            let mut value = u8::try_from(rng.next_u32() % u32::from(group.sides) + 1).ok()?;
            if group.sides == 20 {
                value = value.max(request.d20_floor.unwrap_or(1));
            }
            dice.push(RolledDie {
                sides: group.sides,
                value,
                kept: true,
            });
            // Advantage applies to the leading check d20 before any bonus dice.
            if group_index == 0
                && group.count == 1
                && group.sides == 20
                && request.mode != RollMode::Normal
            {
                let second = u8::try_from(rng.next_u32() % 20 + 1)
                    .ok()?
                    .max(request.d20_floor.unwrap_or(1));
                let keep_first = match request.mode {
                    RollMode::Advantage => value >= second,
                    RollMode::Disadvantage => value <= second,
                    RollMode::Normal => true,
                };
                dice[0].kept = keep_first;
                dice.push(RolledDie {
                    sides: 20,
                    value: second,
                    kept: !keep_first,
                });
            }
        }
    }

    let mut candidates = dice
        .iter()
        .enumerate()
        .filter(|(_, die)| die.kept)
        .map(|(index, die)| (index, die.value))
        .collect::<Vec<_>>();
    candidates.sort_by_key(|(_, value)| *value);
    for (index, _) in candidates.iter().take(usize::from(request.drop_lowest)) {
        dice[*index].kept = false;
    }
    candidates = dice
        .iter()
        .enumerate()
        .filter(|(_, die)| die.kept)
        .map(|(index, die)| (index, die.value))
        .collect();
    candidates.sort_by_key(|(_, value)| std::cmp::Reverse(*value));
    for (index, _) in candidates.iter().take(usize::from(request.drop_highest)) {
        dice[*index].kept = false;
    }

    let total = dice
        .iter()
        .filter(|die| die.kept)
        .map(|die| i16::from(die.value))
        .sum::<i16>()
        + request.modifier;
    Some(DiceRoll {
        request: request.clone(),
        dice,
        total,
    })
}

#[cfg(test)]
mod tests {
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    use super::{DiceGroup, DiceRoll, DiceRollRequest, RollMode, roll_dice};

    #[test]
    fn four_d6_drop_lowest_keeps_three_faces() {
        let mut rng = ChaCha8Rng::seed_from_u64(42);
        let roll = roll_dice(
            &mut rng,
            &DiceRollRequest {
                label: "ability".to_owned(),
                dice: vec![DiceGroup { count: 4, sides: 6 }],
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 1,
                drop_highest: 0,
                d20_floor: None,
            },
        )
        .expect("request is valid");

        assert_eq!(roll.dice.iter().filter(|die| die.kept).count(), 3);
        assert_eq!(roll.dice.len(), 4);
    }

    #[test]
    fn flat_modifier_roll_has_readable_notation_and_summary() {
        let roll = DiceRoll {
            request: DiceRollRequest {
                label: "Ferula healing".to_owned(),
                dice: Vec::new(),
                modifier: 6,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
            dice: Vec::new(),
            total: 6,
        };

        assert_eq!(roll.notation(), "ability modifier");
        assert_eq!(roll.summary(), "Ferula healing: ability modifier + 6 = 6");
    }

    #[test]
    fn advantage_keeps_the_higher_d20_and_applies_modifier() {
        let mut rng = ChaCha8Rng::seed_from_u64(42);
        let roll = roll_dice(
            &mut rng,
            &DiceRollRequest {
                label: "check".to_owned(),
                dice: vec![DiceGroup {
                    count: 1,
                    sides: 20,
                }],
                modifier: 2,
                mode: RollMode::Advantage,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
        )
        .expect("request is valid");

        assert_eq!(roll.dice.len(), 2);
        assert_eq!(
            roll.total,
            i16::from(roll.dice.iter().map(|die| die.value).max().unwrap()) + 2
        );
    }

    #[test]
    fn d20_floor_applies_before_advantage_selection() {
        let unfloored_request = DiceRollRequest {
            label: "seed search".to_owned(),
            dice: vec![DiceGroup {
                count: 1,
                sides: 20,
            }],
            modifier: 0,
            mode: RollMode::Normal,
            drop_lowest: 0,
            drop_highest: 0,
            d20_floor: None,
        };
        let seed = (0..1024)
            .find(|seed| {
                let mut probe = ChaCha8Rng::seed_from_u64(*seed);
                roll_dice(&mut probe, &unfloored_request)
                    .is_some_and(|roll| roll.dice[0].value <= 5)
            })
            .expect("the deterministic seed search should find a low d20");
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let roll = roll_dice(
            &mut rng,
            &DiceRollRequest {
                label: "Ravenclaw check".to_owned(),
                dice: vec![DiceGroup {
                    count: 1,
                    sides: 20,
                }],
                modifier: 2,
                mode: RollMode::Advantage,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: Some(6),
            },
        )
        .expect("valid floored d20 request");

        assert_eq!(roll.dice[0].value, 6);
        assert!(roll.dice.iter().all(|die| die.value >= 6));
        assert_eq!(roll.dice.iter().filter(|die| die.kept).count(), 1);
        assert_eq!(
            roll.total,
            i16::from(roll.dice.iter().map(|die| die.value).max().unwrap()) + 2
        );
        assert_eq!(roll.notation(), "1d20 advantage (d20 floor 6)");
        assert!(roll.summary().contains(&format!("= {}", roll.total)));
    }

    #[test]
    fn d20_floor_rejects_invalid_bounds_and_non_d20_requests() {
        for d20_floor in [Some(0), Some(21)] {
            let request = DiceRollRequest {
                label: "invalid floor".to_owned(),
                dice: vec![DiceGroup {
                    count: 1,
                    sides: 20,
                }],
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor,
            };
            assert!(!request.is_valid());
        }
        let request = DiceRollRequest {
            label: "not a d20".to_owned(),
            dice: vec![DiceGroup { count: 1, sides: 6 }],
            modifier: 0,
            mode: RollMode::Normal,
            drop_lowest: 0,
            drop_highest: 0,
            d20_floor: Some(6),
        };
        assert!(!request.is_valid());
    }

    #[test]
    fn old_dice_roll_payload_defaults_to_no_d20_floor() {
        let roll: DiceRoll = ron::from_str(
            "(request: (label: \"legacy\", dice: [(count: 1, sides: 20)], modifier: 0, mode: Normal, drop_lowest: 0, drop_highest: 0), dice: [(sides: 20, value: 5, kept: true)], total: 5)",
        )
        .expect("older dice-roll payloads omit the optional d20 floor");

        assert_eq!(roll.request.d20_floor, None);
        assert_eq!(roll.total, 5);
    }
}

/// One replacement roll for a low Hit Die during a short rest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HitDieReroll {
    /// Zero-based index of the original Hit Die in the rest.
    pub die_index: u8,
    /// Replacement roll, including its healing modifier.
    pub roll: DiceRoll,
}
