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
        match self.request.mode {
            RollMode::Normal => groups,
            RollMode::Advantage => format!("{groups} advantage"),
            RollMode::Disadvantage => format!("{groups} disadvantage"),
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
    for group in &request.dice {
        for _ in 0..group.count {
            let value = u8::try_from(rng.next_u32() % u32::from(group.sides) + 1).ok()?;
            dice.push(RolledDie {
                sides: group.sides,
                value,
                kept: true,
            });
        }
    }

    if matches!(request.mode, RollMode::Advantage | RollMode::Disadvantage)
        && dice.len() == 1
        && dice[0].sides == 20
    {
        let first = dice[0].clone();
        dice.push(first);
        let value = u8::try_from(rng.next_u32() % 20 + 1).ok()?;
        dice[1].value = value;
        let keep_first = match request.mode {
            RollMode::Advantage => dice[0].value >= dice[1].value,
            RollMode::Disadvantage => dice[0].value <= dice[1].value,
            RollMode::Normal => true,
        };
        dice[0].kept = keep_first;
        dice[1].kept = !keep_first;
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
            },
        )
        .expect("request is valid");

        assert_eq!(roll.dice.len(), 2);
        assert_eq!(
            roll.total,
            i16::from(roll.dice.iter().map(|die| die.value).max().unwrap()) + 2
        );
    }
}
