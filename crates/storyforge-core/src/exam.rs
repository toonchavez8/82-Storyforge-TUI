use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{AbilityCheckDefinition, CheckResult, ClassStatus, ContentId, GameState, QuestRules};

/// Points available for attending a particular class.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExamAttendance {
    /// Scheduled class whose attendance is counted.
    pub session: ContentId,
    /// Points awarded for attendance or late attendance.
    pub points: u16,
}

/// Points available for a learned set of notes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExamNotes {
    /// Story flag set to one when the notes have been learned.
    pub flag: String,
    /// Player-facing name for the notes.
    pub title: String,
    /// Points awarded when the flag is set.
    pub points: u16,
}

/// A preparation or assistance choice for an exam.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExamOption {
    /// Stable identifier within the choice list.
    pub id: ContentId,
    /// Player-facing choice name.
    pub title: String,
    /// Signed contribution to the final score.
    pub points: i16,
    /// Optional story flag that must be set to one.
    #[serde(default)]
    pub required_flag: Option<String>,
    /// Optional flag set to one when this choice is taken.
    #[serde(default)]
    pub consequence_flag: Option<String>,
    /// Player-facing explanation shown before taking a consequential option.
    #[serde(default)]
    pub consequence_text: Option<String>,
}

/// An authored exam with an explicit integer score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExamDefinition {
    /// Stable campaign identifier.
    pub id: ContentId,
    /// Player-facing exam name.
    pub title: String,
    /// Location where preparation and the exam take place.
    pub location: ContentId,
    /// Earliest world minute when the final check may be taken.
    #[serde(default)]
    pub available_at: u64,
    /// Classes that contribute attendance points.
    #[serde(default)]
    pub attendance: Vec<ExamAttendance>,
    /// Learned notes that contribute points.
    #[serde(default)]
    pub notes: Vec<ExamNotes>,
    /// Exactly one preparation choice must be made.
    pub preparations: Vec<ExamOption>,
    /// Optional assistance choices, including any authored consequences.
    #[serde(default)]
    pub assistance: Vec<ExamOption>,
    /// Final ability check. Scene destinations must be absent.
    pub check: AbilityCheckDefinition,
    /// Points awarded for a successful final check.
    pub check_success_points: i16,
    /// Points awarded for a failed final check.
    pub check_failure_points: i16,
    /// Minimum total for a passing result.
    pub passing_score: i32,
}

impl ExamDefinition {
    /// Validates the exam's internal structure.
    ///
    /// # Errors
    /// Returns a description of invalid weights, choices, flags, or check.
    pub fn validate(&self) -> Result<(), String> {
        let unique =
            |ids: Vec<&ContentId>| ids.iter().copied().collect::<BTreeSet<_>>().len() == ids.len();
        let valid_options = |options: &[ExamOption]| {
            unique(options.iter().map(|option| &option.id).collect())
                && options.iter().all(|option| {
                    !option.title.trim().is_empty()
                        && option
                            .required_flag
                            .as_ref()
                            .is_none_or(|flag| !flag.trim().is_empty())
                        && option
                            .consequence_flag
                            .as_ref()
                            .is_none_or(|flag| !flag.trim().is_empty())
                        && option.consequence_flag.is_some() == option.consequence_text.is_some()
                        && option
                            .consequence_text
                            .as_ref()
                            .is_none_or(|text| !text.trim().is_empty())
                })
        };
        let note_flags = self
            .notes
            .iter()
            .map(|note| &note.flag)
            .collect::<BTreeSet<_>>();
        let max_score = self
            .attendance
            .iter()
            .map(|entry| i32::from(entry.points))
            .sum::<i32>()
            + self
                .notes
                .iter()
                .map(|entry| i32::from(entry.points))
                .sum::<i32>()
            + self
                .preparations
                .iter()
                .map(|entry| i32::from(entry.points))
                .max()
                .unwrap_or(0)
            + i32::from(self.check_success_points.max(self.check_failure_points))
            + self
                .assistance
                .iter()
                .map(|entry| i32::from(entry.points))
                .max()
                .unwrap_or(0)
                .max(0);
        if self.title.trim().is_empty()
            || self.preparations.is_empty()
            || self.attendance.len() > 32
            || self.notes.len() > 32
            || self.preparations.len() > 32
            || self.assistance.len() > 32
            || !unique(self.attendance.iter().map(|entry| &entry.session).collect())
            || self.attendance.iter().any(|entry| entry.points == 0)
            || note_flags.len() != self.notes.len()
            || self.notes.iter().any(|note| {
                note.flag.trim().is_empty() || note.title.trim().is_empty() || note.points == 0
            })
            || !valid_options(&self.preparations)
            || !valid_options(&self.assistance)
            || !(1..=30).contains(&self.check.dc)
            || self.check.success_target.is_some()
            || self.check.failure_target.is_some()
            || self.passing_score <= 0
            || self.passing_score > max_score
        {
            return Err(format!(
                "exam `{}` has invalid weights, choices, flags, or check",
                self.id
            ));
        }
        Ok(())
    }
}

/// The integer components of a completed exam.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExamScore {
    /// Points from attended classes.
    pub attendance: i32,
    /// Points from learned notes.
    pub notes: i32,
    /// Points from the selected preparation.
    pub preparation: i32,
    /// Points from the final check.
    pub check: i32,
    /// Points from the optional assistance.
    pub assistance: i32,
    /// Sum of all components.
    pub total: i32,
    /// Whether the total meets the passing score.
    pub passed: bool,
}

/// The recorded result of one final exam attempt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExamResult {
    /// Optional assistance selected for the final check.
    pub assistance: Option<ContentId>,
    /// Resolved ruleset-aware ability check.
    pub check: CheckResult,
    /// Score at the time the exam was taken.
    pub score: ExamScore,
}

/// Saved preparation and final result for an exam.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExamProgress {
    /// The single preparation choice made for this attempt.
    pub preparation: ContentId,
    /// The final result, absent until the exam is taken.
    pub result: Option<ExamResult>,
}

/// Actions for a single exam attempt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExamCommand {
    /// Select the preparation once.
    Prepare {
        /// Exam to prepare for.
        exam: ContentId,
        /// Preparation choice.
        option: ContentId,
    },
    /// Take the final check, optionally using assistance.
    Take {
        /// Exam to take.
        exam: ContentId,
        /// Optional authored assistance.
        assistance: Option<ContentId>,
    },
    /// Take the final check using a stored Foresight result.
    TakeWithForesight {
        /// Exam to take.
        exam: ContentId,
        /// Optional authored assistance.
        assistance: Option<ContentId>,
        /// Position in the current Foresight pool.
        roll_index: usize,
    },
}

impl ExamCommand {
    /// Returns the exam addressed by the command.
    #[must_use]
    pub const fn exam(&self) -> &ContentId {
        match self {
            Self::Prepare { exam, .. }
            | Self::Take { exam, .. }
            | Self::TakeWithForesight { exam, .. } => exam,
        }
    }
}

/// A replay-checked exam action and its consequences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExamTransition {
    /// Command that produced the transition.
    pub command: ExamCommand,
    /// Previous saved progress, if any.
    pub previous: Option<ExamProgress>,
    /// New saved progress.
    pub current: ExamProgress,
    /// Story flag set to one by the selected option.
    pub consequence_flag: Option<String>,
}

/// Checks the action before any final-check randomness is consumed.
pub(crate) fn validate_action<'a>(
    state: &GameState,
    rules: &'a QuestRules,
    command: &ExamCommand,
) -> Result<&'a ExamDefinition, String> {
    let definition = rules
        .exam(command.exam())
        .ok_or_else(|| "unknown exam".to_owned())?;
    let world = state
        .world
        .as_ref()
        .ok_or_else(|| "exams require a world location".to_owned())?;
    if state.character.is_none()
        || state.combat.is_some()
        || world.journey.is_some()
        || world.current_location != definition.location
    {
        return Err(
            "exams are available only at their location outside travel or a duel".to_owned(),
        );
    }
    let progress = state.exams.get(&definition.id);
    let find_option = |options: &'a [ExamOption], id: &ContentId| {
        options
            .iter()
            .find(|option| &option.id == id)
            .ok_or_else(|| "unknown exam choice".to_owned())
    };
    let check_flag = |option: &ExamOption| {
        if option
            .required_flag
            .as_ref()
            .is_some_and(|flag| state.flags.get(flag) != Some(&1))
        {
            Err("the exam choice requirements are not met".to_owned())
        } else {
            Ok(())
        }
    };
    match command {
        ExamCommand::Prepare { option, .. } => {
            if progress.is_some() {
                return Err("a preparation has already been selected".to_owned());
            }
            check_flag(find_option(&definition.preparations, option)?)?;
        }
        ExamCommand::Take { assistance, .. }
        | ExamCommand::TakeWithForesight { assistance, .. } => {
            let progress = progress.ok_or_else(|| "select a preparation first".to_owned())?;
            if progress.result.is_some() {
                return Err("this exam has already been taken".to_owned());
            }
            if !definition
                .preparations
                .iter()
                .any(|option| option.id == progress.preparation)
            {
                return Err("saved exam preparation does not match its definition".to_owned());
            }
            if world.clock.total_minutes < definition.available_at {
                return Err("the final exam is not available yet".to_owned());
            }
            if let Some(id) = assistance {
                check_flag(find_option(&definition.assistance, id)?)?;
            }
        }
    }
    Ok(definition)
}

/// Builds the transition after a validated action and, for a final exam, a check.
pub(crate) fn transition(
    state: &GameState,
    definition: &ExamDefinition,
    command: &ExamCommand,
    check: Option<CheckResult>,
) -> Result<ExamTransition, String> {
    let previous = state.exams.get(&definition.id).cloned();
    let (current, consequence_flag) = match command {
        ExamCommand::Prepare { option, .. } => {
            let selected = definition
                .preparations
                .iter()
                .find(|entry| &entry.id == option)
                .ok_or_else(|| "unknown preparation".to_owned())?;
            (
                ExamProgress {
                    preparation: option.clone(),
                    result: None,
                },
                selected.consequence_flag.clone(),
            )
        }
        ExamCommand::Take { assistance, .. }
        | ExamCommand::TakeWithForesight { assistance, .. } => {
            let mut progress = previous
                .clone()
                .ok_or_else(|| "select a preparation first".to_owned())?;
            let check = check.ok_or_else(|| "missing final check".to_owned())?;
            let prep = definition
                .preparations
                .iter()
                .find(|entry| entry.id == progress.preparation)
                .ok_or_else(|| "unknown preparation".to_owned())?;
            let aid = assistance
                .as_ref()
                .and_then(|id| definition.assistance.iter().find(|entry| &entry.id == id));
            let attendance = definition
                .attendance
                .iter()
                .filter(|entry| {
                    state
                        .class_sessions
                        .get(&entry.session)
                        .is_some_and(|progress| {
                            matches!(progress.status, ClassStatus::Attended | ClassStatus::Late)
                        })
                })
                .map(|entry| i32::from(entry.points))
                .sum::<i32>();
            let notes = definition
                .notes
                .iter()
                .filter(|note| state.flags.get(&note.flag) == Some(&1))
                .map(|note| i32::from(note.points))
                .sum::<i32>();
            let preparation = i32::from(prep.points);
            let check_points = i32::from(if check.success {
                definition.check_success_points
            } else {
                definition.check_failure_points
            });
            let assistance_points = aid.map_or(0, |entry| i32::from(entry.points));
            let total = attendance + notes + preparation + check_points + assistance_points;
            progress.result = Some(ExamResult {
                assistance: assistance.clone(),
                check,
                score: ExamScore {
                    attendance,
                    notes,
                    preparation,
                    check: check_points,
                    assistance: assistance_points,
                    total,
                    passed: total >= definition.passing_score,
                },
            });
            (
                progress,
                aid.and_then(|entry| entry.consequence_flag.clone()),
            )
        }
    };
    Ok(ExamTransition {
        command: command.clone(),
        previous,
        current,
        consequence_flag,
    })
}

#[cfg(test)]
mod tests {
    use crate::{
        Ability, AbilityCheckDefinition, CharacterAggregate, ClassSessionDefinition, ContentId,
        ExamAttendance, ExamCommand, ExamDefinition, ExamNotes, ExamOption, GameCommand,
        GameEngine, GameEvent, GameState, QuestRules, QuestSchoolCommand, RollMode, WorldState,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn inspiration_catalog() -> (crate::RulesetCatalog, ContentId, ContentId) {
        use crate::{AtomicEffect, FeatureDefinition, RuleFormula, RulesetCatalog};

        let feature = id("test.feature.inspiration");
        let resource = id("test.resource.inspiration");
        let mut catalog = RulesetCatalog::default();
        catalog.features.push(FeatureDefinition {
            id: feature.clone(),
            title: "Inspiration".into(),
            description: String::new(),
            prerequisites: vec![],
            effects: vec![
                AtomicEffect::GrantResource {
                    resource: resource.clone(),
                    maximum: RuleFormula::Constant(1),
                },
                AtomicEffect::HeroicInspiration {
                    resource: resource.clone(),
                },
            ],
        });
        (catalog, feature, resource)
    }

    #[test]
    fn exam_inspiration_recalculates_scores_and_validates_replay() {
        use crate::CharacterResource;

        let (catalog, feature, resource) = inspiration_catalog();
        let mut outcomes = [false; 2];
        for seed in 0..32 {
            let (initial, rules, exam) = fixture(seed);
            let mut state = initial.state().clone();
            state.world.as_mut().unwrap().clock.total_minutes = 30;
            state.flags.insert("notes".into(), 1);
            let character = state.character.as_mut().unwrap();
            character.features.insert(feature.clone());
            character.resources.insert(
                resource.clone(),
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            );
            let mut engine = GameEngine::new_with_ruleset(
                state,
                seed,
                crate::InventoryRules::default(),
                catalog.clone(),
            )
            .with_quest_rules(rules.clone());
            let prepare = ExamCommand::Prepare {
                exam: exam.clone(),
                option: id("test.exam-option.review"),
            };
            assert!(engine.exam_inspiration_preview(&prepare).is_none());
            engine.dispatch(GameCommand::Exam(Box::new(prepare)));
            let take = ExamCommand::Take {
                exam: exam.clone(),
                assistance: Some(id("test.exam-option.forbidden")),
            };
            let before = engine.state().clone();
            assert_eq!(
                engine.exam_inspiration_preview(&take).unwrap().0.dice.len(),
                1
            );
            let invalid = engine.dispatch(GameCommand::ExamWithHeroicInspiration {
                command: Box::new(take.clone()),
                die_index: 1,
            });
            assert!(matches!(
                invalid.as_slice(),
                [GameEvent::CommandRejected { .. }]
            ));
            assert_eq!(engine.state().rng_counter, before.rng_counter);
            assert_eq!(engine.state().character, before.character);
            let events = engine.dispatch(GameCommand::ExamWithHeroicInspiration {
                command: Box::new(take),
                die_index: 0,
            });
            let [
                GameEvent::ExamHeroicInspirationChosen { .. },
                GameEvent::DiceRolled { .. },
                GameEvent::ExamChanged(transition),
            ] = events.as_slice()
            else {
                panic!("unexpected exam events")
            };
            let result = transition.current.result.as_ref().unwrap();
            outcomes[usize::from(result.check.success)] = true;
            assert_eq!(result.score.assistance, 3);
            assert_eq!(result.score.check, if result.check.success { 4 } else { 1 });
            assert_eq!(engine.state().rng_counter, before.rng_counter + 2);
            assert_eq!(engine.state().flags.get("misconduct"), Some(&1));
            let replay = |target: &mut GameState, events: &[GameEvent]| {
                crate::apply_events_with_social_rules(
                    target,
                    events,
                    &crate::InventoryRules::default(),
                    &crate::LootRules::default(),
                    &catalog,
                    &crate::MagicRules::default(),
                    &crate::CraftingRules::default(),
                    None,
                    &rules,
                    &crate::SocialRules::default(),
                );
            };
            let mut restored = before.clone();
            replay(&mut restored, &events);
            assert_eq!(restored.exams, engine.state().exams);
            assert_eq!(restored.character, engine.state().character);
            assert_eq!(restored.last_check, engine.state().last_check);
            assert_eq!(restored.rng_counter, engine.state().rng_counter);
            let mut forged = events.clone();
            let GameEvent::ExamChanged(transition) = &mut forged[2] else {
                unreachable!()
            };
            transition.current.result.as_mut().unwrap().score.total += 1;
            let mut rejected = before.clone();
            replay(&mut rejected, &forged);
            assert_eq!(rejected, before);
            replay(&mut rejected, &events[..2]);
            assert_eq!(rejected, before);
        }
        assert_eq!(outcomes, [true, true]);
    }

    #[test]
    fn passive_exams_and_preparation_cannot_spend_inspiration() {
        let (catalog, feature, resource) = inspiration_catalog();
        let (initial, rules, exam) = fixture_with_passive(42, true);
        let mut state = initial.state().clone();
        state.world.as_mut().unwrap().clock.total_minutes = 30;
        state.flags.insert("notes".into(), 1);
        let character = state.character.as_mut().unwrap();
        character.features.insert(feature);
        character.resources.insert(
            resource,
            crate::CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        let mut engine =
            GameEngine::new_with_ruleset(state, 42, crate::InventoryRules::default(), catalog)
                .with_quest_rules(rules);
        let prepare = ExamCommand::Prepare {
            exam: exam.clone(),
            option: id("test.exam-option.review"),
        };
        let take = ExamCommand::Take {
            exam,
            assistance: None,
        };
        for command in [prepare.clone(), take] {
            let before = engine.state().clone();
            assert!(engine.exam_inspiration_preview(&command).is_none());
            let events = engine.dispatch(GameCommand::ExamWithHeroicInspiration {
                command: Box::new(command.clone()),
                die_index: 0,
            });
            assert!(matches!(
                events.as_slice(),
                [GameEvent::CommandRejected { .. }]
            ));
            assert_eq!(engine.state().character, before.character);
            assert_eq!(engine.state().rng_counter, before.rng_counter);
            if command == prepare {
                engine.dispatch(GameCommand::Exam(Box::new(prepare.clone())));
            }
        }
    }

    fn fixture(seed: u64) -> (GameEngine, QuestRules, ContentId) {
        fixture_with_passive(seed, false)
    }

    fn fixture_with_passive(seed: u64, passive: bool) -> (GameEngine, QuestRules, ContentId) {
        let exam = id("test.exam.charms");
        let location = id("test.location.school");
        let session = id("test.class.charms");
        let class = ClassSessionDefinition {
            id: session.clone(),
            course: id("test.course.charms"),
            title: "Charms".to_owned(),
            start_minute: 0,
            duration_minutes: 30,
            late_grace_minutes: 5,
            location: location.clone(),
            scene: id("test.scene.class"),
            attendance_effects: Vec::new(),
            absence_effects: Vec::new(),
            attendance_points: Vec::new(),
            absence_points: Vec::new(),
            training_awards: Vec::new(),
            excuse_flag: None,
            allow_overlap: false,
        };
        let definition = ExamDefinition {
            id: exam.clone(),
            title: "Charms assessment".to_owned(),
            location: location.clone(),
            available_at: 30,
            attendance: vec![ExamAttendance { session, points: 4 }],
            notes: vec![ExamNotes {
                flag: "notes".to_owned(),
                title: "Notes".to_owned(),
                points: 3,
            }],
            preparations: vec![ExamOption {
                id: id("test.exam-option.review"),
                title: "Review".to_owned(),
                points: 2,
                required_flag: Some("notes".to_owned()),
                consequence_flag: None,
                consequence_text: None,
            }],
            assistance: vec![ExamOption {
                id: id("test.exam-option.forbidden"),
                title: "Forbidden note".to_owned(),
                points: 3,
                required_flag: None,
                consequence_flag: Some("misconduct".to_owned()),
                consequence_text: Some("The school records misconduct.".to_owned()),
            }],
            check: AbilityCheckDefinition {
                ability: Ability::Intelligence,
                skill: None,
                tags: if passive {
                    vec![crate::AbilityCheckTag::Passive]
                } else {
                    Vec::new()
                },
                dc: 12,
                stealth: None,
                mode: RollMode::Normal,
                modifier: 0,
                success_target: None,
                failure_target: None,
            },
            check_success_points: 4,
            check_failure_points: 1,
            passing_score: 12,
        };
        let rules = QuestRules::default()
            .with_classes([class])
            .unwrap()
            .with_exams([definition])
            .unwrap();
        let mut state = GameState::new(id("test.scene.start"));
        state.character = Some(CharacterAggregate::new(
            id("test.ruleset"),
            "test".to_owned(),
        ));
        state.world = Some(WorldState::new(location, true, Vec::new()));
        let engine = GameEngine::new(state, seed).with_quest_rules(rules.clone());
        (engine, rules, exam)
    }

    #[test]
    fn exam_scores_replay_and_resume_with_one_final_check() {
        let mut observed = [false; 2];
        for seed in 1..=32 {
            let (mut engine, rules, exam) = fixture(seed);
            let session = id("test.class.charms");
            engine.dispatch(GameCommand::QuestSchool(Box::new(
                QuestSchoolCommand::UpdateClasses,
            )));
            engine.dispatch(GameCommand::QuestSchool(Box::new(
                QuestSchoolCommand::AttendClass { session },
            )));
            let mut state = engine.state().clone();
            state.flags.insert("notes".to_owned(), 1);
            engine = GameEngine::new(state, seed).with_quest_rules(rules.clone());
            let initial = engine.state().clone();
            let prepare = ExamCommand::Prepare {
                exam: exam.clone(),
                option: id("test.exam-option.review"),
            };
            let mut events = engine.dispatch(GameCommand::Exam(Box::new(prepare)));
            let saved: GameState = ron::from_str(&ron::to_string(engine.state()).unwrap()).unwrap();
            let mut independent =
                GameEngine::new(saved.clone(), seed).with_quest_rules(rules.clone());
            independent.dispatch(GameCommand::Exam(Box::new(ExamCommand::Take {
                exam: exam.clone(),
                assistance: None,
            })));
            let independent_result = independent.state().exams[&exam].result.as_ref().unwrap();
            assert_eq!(
                independent_result.score.total,
                9 + independent_result.score.check
            );
            assert_eq!(
                independent_result.score.passed,
                independent_result.check.success
            );
            assert!(!independent.state().flags.contains_key("misconduct"));
            engine = GameEngine::new(saved, seed).with_quest_rules(rules.clone());
            events.extend(
                engine.dispatch(GameCommand::Exam(Box::new(ExamCommand::Take {
                    exam: exam.clone(),
                    assistance: Some(id("test.exam-option.forbidden")),
                }))),
            );
            let result = engine.state().exams[&exam].result.as_ref().unwrap();
            assert_eq!(result.score.attendance, 4);
            assert_eq!(result.score.notes, 3);
            assert_eq!(result.score.preparation, 2);
            assert_eq!(result.score.assistance, 3);
            assert_eq!(result.score.total, 12 + result.score.check);
            assert!(result.score.passed);
            assert_eq!(engine.state().flags["misconduct"], 1);
            assert_eq!(engine.state().rng_counter, initial.rng_counter + 1);
            observed[usize::from(result.check.success)] = true;

            let mut replay = initial.clone();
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
            assert_eq!(replay.exams, engine.state().exams);
            assert_eq!(replay.flags, engine.state().flags);
            assert_eq!(replay.rng_counter, engine.state().rng_counter);
            let mut forged = events[1].clone();
            if let GameEvent::ExamChanged(transition) = &mut forged {
                transition.current.result.as_mut().unwrap().score.total += 1;
            } else {
                panic!("expected exam result");
            }
            let mut rejected = initial;
            crate::apply_events_with_crafting_and_quest_rules(
                &mut rejected,
                &[events[0].clone(), forged],
                &crate::InventoryRules::default(),
                &crate::LootRules::default(),
                &crate::RulesetCatalog::default(),
                &crate::MagicRules::default(),
                &crate::CraftingRules::default(),
                &rules,
            );
            assert!(rejected.exams[&exam].result.is_none());
            assert!(!rejected.flags.contains_key("misconduct"));
            if observed == [true, true] {
                break;
            }
        }
        assert_eq!(observed, [true, true]);
    }

    #[test]
    fn unavailable_exam_actions_do_not_roll_or_change_progress() {
        let (mut engine, _, exam) = fixture(17);
        let send = |engine: &mut GameEngine, command| {
            engine.dispatch(GameCommand::Exam(Box::new(command)))
        };
        for command in [
            ExamCommand::Take {
                exam: exam.clone(),
                assistance: None,
            },
            ExamCommand::Prepare {
                exam: exam.clone(),
                option: id("test.exam-option.review"),
            },
        ] {
            let before = engine.state().clone();
            assert!(matches!(
                send(&mut engine, command).as_slice(),
                [GameEvent::CommandRejected { .. }]
            ));
            assert_eq!(engine.state().exams, before.exams);
            assert_eq!(engine.state().rng_counter, before.rng_counter);
            assert_eq!(engine.state().flags, before.flags);
        }
        let mut state = engine.state().clone();
        state.flags.insert("notes".to_owned(), 1);
        let rules = fixture(17).1;
        engine = GameEngine::new(state, 17).with_quest_rules(rules);
        send(
            &mut engine,
            ExamCommand::Prepare {
                exam: exam.clone(),
                option: id("test.exam-option.review"),
            },
        );
        let before = engine.state().clone();
        assert!(matches!(
            send(
                &mut engine,
                ExamCommand::Take {
                    exam,
                    assistance: None
                }
            )
            .as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_eq!(engine.state().exams, before.exams);
        assert_eq!(engine.state().rng_counter, before.rng_counter);
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the test covers exam outcomes and replay integrity"
    )]
    fn exam_foresight_preserves_randomness_and_rejects_forged_replay() {
        use crate::{AtomicEffect, ClassLevel, FeatureDefinition, RulesetCatalog};

        let class = id("test.class.diviner");
        let feature = id("test.feature.foresight");
        let mut catalog = RulesetCatalog::default();
        catalog.features.push(FeatureDefinition {
            id: feature.clone(),
            title: "Foresight".into(),
            description: String::new(),
            prerequisites: vec![],
            effects: vec![AtomicEffect::GrantForesight {
                classes: vec![class.clone()],
                rolls: 2,
                improved_at_level: 10,
                improved_rolls: 3,
            }],
        });
        for (passive, index, value, success) in [
            (false, 0, 20, true),
            (false, 1, 1, false),
            (true, 0, 20, false),
        ] {
            let (initial, rules, exam) = fixture_with_passive(42, passive);
            let mut state = initial.state().clone();
            state.world.as_mut().unwrap().clock.total_minutes = 30;
            state.flags.insert("notes".into(), 1);
            let character = state.character.as_mut().unwrap();
            character.classes.push(ClassLevel {
                class_id: class.clone(),
                level: 1,
                hit_die: 6,
            });
            character.features.insert(feature.clone());
            state.foresight_rolls = vec![20, 1];
            let mut engine = GameEngine::new_with_ruleset(
                state,
                42,
                crate::InventoryRules::default(),
                catalog.clone(),
            )
            .with_quest_rules(rules.clone());
            let prepare = ExamCommand::Prepare {
                exam: exam.clone(),
                option: id("test.exam-option.review"),
            };
            assert!(!engine.can_use_exam_foresight(&prepare));
            let preparation = engine.dispatch(GameCommand::Exam(Box::new(prepare)));
            let take = ExamCommand::Take {
                exam: exam.clone(),
                assistance: None,
            };
            assert_eq!(engine.can_use_exam_foresight(&take), !passive);
            let before = engine.state().clone();
            let invalid = engine.dispatch(GameCommand::Exam(Box::new(
                ExamCommand::TakeWithForesight {
                    exam: exam.clone(),
                    assistance: None,
                    roll_index: 9,
                },
            )));
            assert!(matches!(
                invalid.as_slice(),
                [GameEvent::CommandRejected { .. }]
            ));
            assert_eq!(engine.state().foresight_rolls, before.foresight_rolls);
            let events = engine.dispatch(GameCommand::Exam(Box::new(
                ExamCommand::TakeWithForesight {
                    exam: exam.clone(),
                    assistance: None,
                    roll_index: index,
                },
            )));
            if passive {
                assert!(matches!(
                    events.as_slice(),
                    [GameEvent::CommandRejected { .. }]
                ));
                assert_eq!(engine.state().exams, before.exams);
                assert_eq!(engine.state().foresight_rolls, before.foresight_rolls);
                continue;
            }
            let result = engine.state().exams[&exam].result.as_ref().unwrap();
            assert_eq!(result.check.roll, value);
            assert_eq!(result.check.success, success);
            assert_eq!(engine.state().rng_counter, before.rng_counter);
            assert_eq!(engine.state().foresight_rolls.len(), 1);
            let replay = |target: &mut GameState, events: &[GameEvent]| {
                crate::apply_events_with_crafting_and_quest_rules(
                    target,
                    events,
                    &crate::InventoryRules::default(),
                    &crate::LootRules::default(),
                    &catalog,
                    &crate::MagicRules::default(),
                    &crate::CraftingRules::default(),
                    &rules,
                );
            };
            let mut restored = before.clone();
            replay(&mut restored, &events);
            assert_eq!(restored.exams, engine.state().exams);
            assert_eq!(restored.foresight_rolls, engine.state().foresight_rolls);
            assert_eq!(restored.rng_counter, before.rng_counter);
            let mut forged = events;
            let GameEvent::ExamChanged(transition) = &mut forged[0] else {
                unreachable!()
            };
            transition.current.result.as_mut().unwrap().score.total += 1;
            let mut rejected = before.clone();
            replay(&mut rejected, &forged);
            assert_eq!(rejected, before);
            assert!(matches!(
                preparation.as_slice(),
                [GameEvent::ExamChanged(_)]
            ));
        }
    }
}
