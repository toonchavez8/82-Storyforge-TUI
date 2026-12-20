use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{ContentId, PuzzleDefinition};

/// An authored prompt and its matching answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzlePair {
    /// Player-facing prompt.
    pub prompt: String,
    /// Matching rune or answer identifier.
    pub answer: ContentId,
}

/// A symbol in a translation alphabet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleTranslation {
    /// Glyph shown to the player.
    pub glyph: String,
    /// Meaning from the puzzle's answer options.
    pub meaning: ContentId,
}

/// A constraint on the order of answers in a logic grid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogicClue {
    /// The answer occupies a zero-based position.
    At {
        /// Zero-based position.
        position: usize,
        /// Answer at that position.
        rune: ContentId,
    },
    /// The answer cannot occupy a zero-based position.
    NotAt {
        /// Excluded zero-based position.
        position: usize,
        /// Answer excluded from the position.
        rune: ContentId,
    },
    /// One answer appears before another.
    Before {
        /// Answer that comes earlier.
        first: ContentId,
        /// Answer that comes later.
        second: ContentId,
    },
    /// Two answers appear next to each other.
    Adjacent {
        /// One answer in the pair.
        first: ContentId,
        /// The neighboring answer.
        second: ContentId,
    },
}

/// The kind of reasoning required by a location-bound puzzle.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PuzzleKind {
    /// Generate a sequence of distinct runes from the game seed.
    #[default]
    Sequence,
    /// Match each prompt to a distinct answer.
    Matching {
        /// Prompts and their unique answers in display order.
        pairs: Vec<PuzzlePair>,
    },
    /// Arrange all answers into rows using the authored clues.
    LogicGrid {
        /// Row labels in position order.
        rows: Vec<String>,
        /// Constraints with exactly one solution.
        clues: Vec<LogicClue>,
    },
    /// Translate an ordered message using the supplied alphabet.
    RuneTranslation {
        /// Glyph meanings shown to the player.
        alphabet: Vec<PuzzleTranslation>,
        /// Glyphs to translate in order.
        message: Vec<String>,
    },
}

impl PuzzleKind {
    pub(crate) fn validate(&self, definition: &PuzzleDefinition) -> bool {
        let options = definition
            .runes
            .iter()
            .map(|rune| &rune.id)
            .collect::<BTreeSet<_>>();
        let valid_texts = |texts: &[String]| {
            texts.iter().all(|text| !text.trim().is_empty())
                && texts.iter().collect::<BTreeSet<_>>().len() == texts.len()
        };
        match self {
            Self::Sequence => definition.length <= options.len(),
            Self::Matching { pairs } => {
                pairs.len() == definition.length
                    && pairs.iter().all(|pair| {
                        !pair.prompt.trim().is_empty() && options.contains(&pair.answer)
                    })
                    && pairs
                        .iter()
                        .map(|pair| &pair.prompt)
                        .collect::<BTreeSet<_>>()
                        .len()
                        == pairs.len()
                    && pairs
                        .iter()
                        .map(|pair| &pair.answer)
                        .collect::<BTreeSet<_>>()
                        .len()
                        == pairs.len()
            }
            Self::LogicGrid { rows, clues } => {
                let valid_clue = |clue: &LogicClue| match clue {
                    LogicClue::At { position, rune } | LogicClue::NotAt { position, rune } => {
                        *position < definition.length && options.contains(rune)
                    }
                    LogicClue::Before { first, second } | LogicClue::Adjacent { first, second } => {
                        first != second && options.contains(first) && options.contains(second)
                    }
                };
                definition.length <= 8
                    && definition.length == options.len()
                    && rows.len() == definition.length
                    && valid_texts(rows)
                    && !clues.is_empty()
                    && clues.len() <= 64
                    && clues.iter().all(valid_clue)
                    && logic_solutions(
                        &definition
                            .runes
                            .iter()
                            .map(|rune| rune.id.clone())
                            .collect::<Vec<_>>(),
                        clues,
                    )
                    .len()
                        == 1
            }
            Self::RuneTranslation { alphabet, message } => {
                let glyphs = alphabet
                    .iter()
                    .map(|entry| &entry.glyph)
                    .collect::<BTreeSet<_>>();
                message.len() == definition.length
                    && !alphabet.is_empty()
                    && alphabet.len() <= 64
                    && glyphs.len() == alphabet.len()
                    && alphabet.iter().all(|entry| {
                        !entry.glyph.trim().is_empty() && options.contains(&entry.meaning)
                    })
                    && message.iter().all(|glyph| glyphs.contains(glyph))
            }
        }
    }

    pub(crate) fn authored_solution(
        &self,
        definition: &PuzzleDefinition,
    ) -> Option<Vec<ContentId>> {
        match self {
            Self::Sequence => None,
            Self::Matching { pairs } => {
                Some(pairs.iter().map(|pair| pair.answer.clone()).collect())
            }
            Self::LogicGrid { clues, .. } => {
                let options = definition
                    .runes
                    .iter()
                    .map(|rune| rune.id.clone())
                    .collect::<Vec<_>>();
                let mut solutions = logic_solutions(&options, clues);
                (solutions.len() == 1).then(|| solutions.remove(0))
            }
            Self::RuneTranslation { alphabet, message } => message
                .iter()
                .map(|glyph| {
                    alphabet
                        .iter()
                        .find(|entry| &entry.glyph == glyph)
                        .map(|entry| entry.meaning.clone())
                })
                .collect(),
        }
    }

    pub(crate) fn matches_authored_solution(
        &self,
        definition: &PuzzleDefinition,
        answers: &[ContentId],
    ) -> bool {
        match self {
            Self::Sequence => false,
            Self::LogicGrid { clues, .. } => {
                let expected = definition
                    .runes
                    .iter()
                    .map(|rune| &rune.id)
                    .collect::<BTreeSet<_>>();
                let actual = answers.iter().collect::<BTreeSet<_>>();
                answers.len() == definition.length
                    && actual == expected
                    && clues.iter().all(|clue| clue_matches(clue, answers))
            }
            _ => self.authored_solution(definition).as_deref() == Some(answers),
        }
    }

    pub(crate) fn prompt(&self, position: usize) -> Option<String> {
        match self {
            Self::Sequence => None,
            Self::Matching { pairs } => pairs.get(position).map(|pair| pair.prompt.clone()),
            Self::LogicGrid { rows, .. } => rows.get(position).cloned(),
            Self::RuneTranslation { message, .. } => message.get(position).cloned(),
        }
    }
}

fn clue_matches(clue: &LogicClue, answers: &[ContentId]) -> bool {
    let position = |rune: &ContentId| answers.iter().position(|answer| answer == rune);
    match clue {
        LogicClue::At {
            position: index,
            rune,
        } => position(rune) == Some(*index),
        LogicClue::NotAt {
            position: index,
            rune,
        } => position(rune).is_some_and(|found| found != *index),
        LogicClue::Before { first, second } => position(first)
            .zip(position(second))
            .is_some_and(|(a, b)| a < b),
        LogicClue::Adjacent { first, second } => position(first)
            .zip(position(second))
            .is_some_and(|(a, b)| a.abs_diff(b) == 1),
    }
}

fn logic_solutions(options: &[ContentId], clues: &[LogicClue]) -> Vec<Vec<ContentId>> {
    fn search(
        options: &[ContentId],
        clues: &[LogicClue],
        current: &mut Vec<ContentId>,
        solutions: &mut Vec<Vec<ContentId>>,
    ) {
        if solutions.len() >= 2 {
            return;
        }
        if current.len() == options.len() {
            if clues.iter().all(|clue| clue_matches(clue, current)) {
                solutions.push(current.clone());
            }
            return;
        }
        for option in options {
            if !current.contains(option) {
                current.push(option.clone());
                search(options, clues, current, solutions);
                current.pop();
            }
        }
    }
    let mut solutions = Vec::new();
    search(options, clues, &mut Vec::new(), &mut solutions);
    solutions
}

impl PuzzleDefinition {
    /// Returns the player-facing prompt for a matching, grid, or translation position.
    #[must_use]
    pub fn prompt_at(&self, position: usize) -> Option<String> {
        self.kind.prompt(position)
    }

    /// Describes the clues or alphabet the player can use to solve the puzzle.
    #[must_use]
    pub fn clue_texts(&self) -> Vec<String> {
        let title = |id: &ContentId| {
            self.runes
                .iter()
                .find(|rune| &rune.id == id)
                .map_or_else(|| id.to_string(), |rune| rune.title.clone())
        };
        match &self.kind {
            PuzzleKind::Sequence | PuzzleKind::Matching { .. } => Vec::new(),
            PuzzleKind::LogicGrid { clues, .. } => clues
                .iter()
                .map(|clue| match clue {
                    LogicClue::At { position, rune } => {
                        format!("{} is at position {}.", title(rune), position + 1)
                    }
                    LogicClue::NotAt { position, rune } => {
                        format!("{} is not at position {}.", title(rune), position + 1)
                    }
                    LogicClue::Before { first, second } => {
                        format!("{} comes before {}.", title(first), title(second))
                    }
                    LogicClue::Adjacent { first, second } => {
                        format!("{} is next to {}.", title(first), title(second))
                    }
                })
                .collect(),
            PuzzleKind::RuneTranslation { alphabet, .. } => alphabet
                .iter()
                .map(|entry| format!("{} = {}", entry.glyph, title(&entry.meaning)))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        CharacterAggregate, ContentId, GameCommand, GameEngine, GameEvent, GameState, LogicClue,
        PuzzleCommand, PuzzleDefinition, PuzzleKind, PuzzlePair, PuzzleRune, PuzzleTranslation,
        QuestRules, WorldState,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn definition(kind: PuzzleKind, length: usize) -> PuzzleDefinition {
        PuzzleDefinition {
            id: id("test.puzzle.kind"),
            title: "Puzzle".to_owned(),
            description: "Solve it".to_owned(),
            location: id("test.location.hall"),
            length,
            kind,
            runes: ["one", "two", "three"]
                .map(|name| PuzzleRune {
                    id: id(&format!("test.rune.{name}")),
                    title: name.to_owned(),
                })
                .into(),
            hints: Vec::new(),
            bypass_cost: None,
            reset_cost: None,
            success_flag: "solved".to_owned(),
            pressure_flag: "pressure".to_owned(),
        }
    }

    fn authored_cases() -> [(PuzzleKind, usize, Vec<ContentId>); 3] {
        [
            (
                PuzzleKind::Matching {
                    pairs: vec![
                        PuzzlePair {
                            prompt: "First".to_owned(),
                            answer: id("test.rune.two"),
                        },
                        PuzzlePair {
                            prompt: "Second".to_owned(),
                            answer: id("test.rune.one"),
                        },
                    ],
                },
                2,
                vec![id("test.rune.two"), id("test.rune.one")],
            ),
            (
                PuzzleKind::LogicGrid {
                    rows: vec!["First".to_owned(), "Second".to_owned(), "Third".to_owned()],
                    clues: vec![
                        LogicClue::At {
                            position: 0,
                            rune: id("test.rune.one"),
                        },
                        LogicClue::Before {
                            first: id("test.rune.two"),
                            second: id("test.rune.three"),
                        },
                        LogicClue::Adjacent {
                            first: id("test.rune.one"),
                            second: id("test.rune.two"),
                        },
                        LogicClue::NotAt {
                            position: 2,
                            rune: id("test.rune.one"),
                        },
                    ],
                },
                3,
                vec![
                    id("test.rune.one"),
                    id("test.rune.two"),
                    id("test.rune.three"),
                ],
            ),
            (
                PuzzleKind::RuneTranslation {
                    alphabet: vec![
                        PuzzleTranslation {
                            glyph: "~".to_owned(),
                            meaning: id("test.rune.two"),
                        },
                        PuzzleTranslation {
                            glyph: "^".to_owned(),
                            meaning: id("test.rune.one"),
                        },
                    ],
                    message: vec![
                        "~".to_owned(),
                        "^".to_owned(),
                        "~".to_owned(),
                        "~".to_owned(),
                    ],
                },
                4,
                vec![
                    id("test.rune.two"),
                    id("test.rune.one"),
                    id("test.rune.two"),
                    id("test.rune.two"),
                ],
            ),
        ]
    }

    #[test]
    fn authored_kinds_solve_and_replay_with_visible_prompts() {
        for (kind, length, answer) in authored_cases() {
            let definition = definition(kind, length);
            definition.validate().unwrap();
            assert!(definition.prompt_at(0).is_some());
            let puzzle = definition.id.clone();
            let rules = QuestRules::default().with_puzzles([definition]).unwrap();
            let mut state = GameState::new(id("test.scene.hall"));
            state.character = Some(CharacterAggregate::new(
                id("test.ruleset"),
                "test".to_owned(),
            ));
            state.world = Some(WorldState::new(id("test.location.hall"), true, Vec::new()));
            let mut engine = GameEngine::new(state, 42).with_quest_rules(rules.clone());
            let initial = engine.state().clone();
            let mut events = engine.dispatch(GameCommand::Puzzle(Box::new(PuzzleCommand::Start {
                puzzle: puzzle.clone(),
            })));
            assert_eq!(engine.state().puzzles[&puzzle].solution, answer);
            events.extend(
                engine.dispatch(GameCommand::Puzzle(Box::new(PuzzleCommand::Submit {
                    puzzle: puzzle.clone(),
                    answer,
                }))),
            );
            assert!(engine.state().puzzles[&puzzle].solved);
            let saved: GameState = ron::from_str(&ron::to_string(engine.state()).unwrap()).unwrap();
            assert_eq!(saved.puzzles, engine.state().puzzles);
            let mut replay = initial;
            crate::apply_events_with_crafting_and_quest_rules(
                &mut replay,
                &events,
                &crate::InventoryRules::default(),
                &crate::LootRules::default(),
                &crate::RulesetCatalog::default(),
                &crate::MagicRules::default(),
                &crate::CraftingRules::default(),
                &rules,
            );
            assert_eq!(replay.puzzles, engine.state().puzzles);
            assert_eq!(replay.flags["solved"], 1);
            assert!(matches!(events.last(), Some(GameEvent::PuzzleChanged(_))));
        }
    }

    #[test]
    fn ambiguous_impossible_and_invalid_kinds_are_rejected() {
        let rows = vec!["First".to_owned(), "Second".to_owned(), "Third".to_owned()];
        for clues in [
            vec![LogicClue::Before {
                first: id("test.rune.one"),
                second: id("test.rune.two"),
            }],
            vec![
                LogicClue::At {
                    position: 0,
                    rune: id("test.rune.one"),
                },
                LogicClue::At {
                    position: 0,
                    rune: id("test.rune.two"),
                },
            ],
            vec![LogicClue::At {
                position: 3,
                rune: id("test.rune.one"),
            }],
        ] {
            assert!(
                definition(
                    PuzzleKind::LogicGrid {
                        rows: rows.clone(),
                        clues
                    },
                    3
                )
                .validate()
                .is_err()
            );
        }
        assert!(
            definition(
                PuzzleKind::RuneTranslation {
                    alphabet: vec![PuzzleTranslation {
                        glyph: "~".to_owned(),
                        meaning: id("test.rune.one")
                    }],
                    message: vec!["?".to_owned()],
                },
                1
            )
            .validate()
            .is_err()
        );
        assert!(
            definition(
                PuzzleKind::Matching {
                    pairs: vec![
                        PuzzlePair {
                            prompt: "First".to_owned(),
                            answer: id("test.rune.one")
                        },
                        PuzzlePair {
                            prompt: "Second".to_owned(),
                            answer: id("test.rune.one")
                        },
                    ]
                },
                2
            )
            .validate()
            .is_err()
        );
    }
}
