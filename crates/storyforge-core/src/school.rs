use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{ContentId, SceneEffect};

/// One scheduled class meeting in campaign world minutes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassSessionDefinition {
    /// Stable session identifier.
    pub id: ContentId,
    /// Course identifier used for grouping.
    pub course: ContentId,
    /// Player-facing course name.
    pub title: String,
    /// Absolute world minute when the session starts.
    pub start_minute: u64,
    /// Total duration in minutes.
    pub duration_minutes: u32,
    /// Minutes after the start during which late arrival is accepted.
    pub late_grace_minutes: u16,
    /// Location required for attendance.
    pub location: ContentId,
    /// Scene entered on attendance.
    pub scene: ContentId,
    /// Effects applied once when the player attends or arrives late.
    #[serde(default)]
    pub attendance_effects: Vec<SceneEffect>,
    /// Effects applied once when the player skips or misses the session.
    #[serde(default)]
    pub absence_effects: Vec<SceneEffect>,
    /// Cohort points recorded on attendance.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attendance_points: Vec<CohortPointAward>,
    /// Cohort points recorded on a skip or missed session.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub absence_points: Vec<CohortPointAward>,
    /// Training awarded on attendance or late arrival.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub training_awards: Vec<TrainingAward>,
    /// A story flag set to one authorizes an excuse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excuse_flag: Option<String>,
    /// Both sessions must opt in to an intentional schedule overlap.
    #[serde(default)]
    pub allow_overlap: bool,
}

/// A named group in the school competition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CohortDefinition {
    /// Stable cohort identifier.
    pub id: ContentId,
    /// Player-facing cohort name.
    pub title: String,
}

/// Authored point change applied when a class is resolved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CohortPointAward {
    /// Cohort receiving the change.
    pub cohort: ContentId,
    /// Signed change in points.
    pub amount: i16,
    /// Player-facing reason for the change.
    pub reason: String,
}

/// One immutable entry in the cohort point ledger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PointEntry {
    /// Cohort receiving the change.
    pub cohort: ContentId,
    /// Signed change in points.
    pub amount: i16,
    /// Authored reason for the change.
    pub reason: String,
    /// Sequence number of the class transition that caused the change.
    pub source_event: u64,
    /// Session responsible for the change.
    pub source_session: ContentId,
    /// One-based day of the transition.
    pub day: u64,
}

/// A cohort's position in the current competition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CohortStanding {
    /// Stable cohort identifier.
    pub cohort: ContentId,
    /// Player-facing cohort name.
    pub title: String,
    /// Total derived from the ledger.
    pub points: i64,
}

/// A subject that unlocks a ruleset feature after enough practice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrainingDefinition {
    /// Stable subject identifier.
    pub id: ContentId,
    /// Player-facing subject name.
    pub title: String,
    /// Points required to learn the feature.
    pub threshold: u16,
    /// Whether points beyond the threshold are retained.
    #[serde(default)]
    pub carry_excess: bool,
    /// Ruleset feature learned when the threshold is reached.
    pub feature: ContentId,
}

/// Practice awarded by a class session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrainingAward {
    /// Subject receiving the practice.
    pub subject: ContentId,
    /// Positive number of points earned.
    pub points: u16,
}

/// Saved progress toward a training feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrainingProgress {
    /// Points toward the threshold, or retained excess after learning.
    pub points: u16,
    /// Whether the feature has been learned.
    pub learned: bool,
}

/// A replay-checked training transition caused by a class.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrainingChange {
    /// Subject whose progress changed.
    pub subject: ContentId,
    /// Progress before the class, if any.
    pub previous: Option<TrainingProgress>,
    /// Progress after the class.
    pub current: TrainingProgress,
    /// Feature learned at this transition, if any.
    pub learned_feature: Option<ContentId>,
}

impl ClassSessionDefinition {
    /// Exclusive end of the attendance window, including the grace period.
    #[must_use]
    pub fn attendance_cutoff(&self) -> u64 {
        self.start_minute
            .saturating_add(u64::from(self.late_grace_minutes) + 1)
            .min(self.end_minute())
    }

    /// Absolute minute when the class ends.
    #[must_use]
    pub fn end_minute(&self) -> u64 {
        self.start_minute
            .saturating_add(u64::from(self.duration_minutes))
    }
}

/// Saved attendance state for one class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClassStatus {
    /// The player can attend, skip, or request an authorized excuse.
    Invited,
    /// The player attended at the scheduled start.
    Attended,
    /// The player attended within the grace period.
    Late,
    /// The player explicitly skipped the class.
    Skipped,
    /// An authorized excuse was used.
    Excused,
    /// The attendance window closed without a decision.
    Missed,
}

/// Persistent result and its world-clock timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassProgress {
    /// Current attendance state.
    pub status: ClassStatus,
    /// World minute of the transition.
    pub at_minute: u64,
}

/// Validated campaign class definitions in stable ID order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SchoolRules {
    sessions: BTreeMap<ContentId, ClassSessionDefinition>,
    cohorts: BTreeMap<ContentId, CohortDefinition>,
    training: BTreeMap<ContentId, TrainingDefinition>,
}

impl SchoolRules {
    /// Validates identifiers, time windows, and intentional overlaps.
    ///
    /// # Errors
    ///
    /// Returns a description of an invalid or duplicate session.
    pub fn new(sessions: impl IntoIterator<Item = ClassSessionDefinition>) -> Result<Self, String> {
        Self::with_cohorts(sessions, [])
    }

    /// Validates sessions and their referenced cohorts.
    ///
    /// # Errors
    ///
    /// Returns a description of invalid sessions, cohorts, or point awards.
    pub fn with_cohorts(
        sessions: impl IntoIterator<Item = ClassSessionDefinition>,
        cohorts: impl IntoIterator<Item = CohortDefinition>,
    ) -> Result<Self, String> {
        Self::with_catalog(sessions, cohorts, [])
    }

    /// Validates sessions, cohorts, and training definitions together.
    ///
    /// # Errors
    ///
    /// Returns a description of invalid or duplicate entries and references.
    pub fn with_catalog(
        sessions: impl IntoIterator<Item = ClassSessionDefinition>,
        cohorts: impl IntoIterator<Item = CohortDefinition>,
        training: impl IntoIterator<Item = TrainingDefinition>,
    ) -> Result<Self, String> {
        let mut rules = Self::default();
        for subject in training {
            if subject.title.trim().is_empty()
                || subject.threshold == 0
                || rules.training.contains_key(&subject.id)
            {
                return Err(format!(
                    "invalid or duplicate training subject `{}`",
                    subject.id
                ));
            }
            rules.training.insert(subject.id.clone(), subject);
        }
        for cohort in cohorts {
            if cohort.title.trim().is_empty() || rules.cohorts.contains_key(&cohort.id) {
                return Err(format!("invalid or duplicate cohort `{}`", cohort.id));
            }
            rules.cohorts.insert(cohort.id.clone(), cohort);
        }
        for session in sessions {
            if rules.sessions.contains_key(&session.id) {
                return Err(format!("duplicate class session `{}`", session.id));
            }
            if session.title.trim().is_empty()
                || session.duration_minutes == 0
                || session
                    .start_minute
                    .checked_add(u64::from(session.duration_minutes))
                    .is_none()
                || u32::from(session.late_grace_minutes) >= session.duration_minutes
                || session
                    .excuse_flag
                    .as_ref()
                    .is_some_and(|flag| flag.trim().is_empty())
            {
                return Err(format!(
                    "invalid class timing or excuse flag for `{}`",
                    session.id
                ));
            }
            for award in session
                .attendance_points
                .iter()
                .chain(&session.absence_points)
            {
                if award.amount == 0
                    || award.reason.trim().is_empty()
                    || !rules.cohorts.contains_key(&award.cohort)
                {
                    return Err(format!("invalid cohort point award in `{}`", session.id));
                }
            }
            let mut subjects = std::collections::BTreeSet::new();
            for award in &session.training_awards {
                if award.points == 0
                    || !rules.training.contains_key(&award.subject)
                    || !subjects.insert(&award.subject)
                {
                    return Err(format!("invalid training award in `{}`", session.id));
                }
            }
            for other in rules.sessions.values() {
                if session.start_minute < other.end_minute()
                    && other.start_minute < session.end_minute()
                    && !(session.allow_overlap && other.allow_overlap)
                {
                    return Err(format!(
                        "classes `{}` and `{}` overlap without permission",
                        session.id, other.id
                    ));
                }
            }
            rules.sessions.insert(session.id.clone(), session);
        }
        Ok(rules)
    }

    /// Looks up one authored session.
    #[must_use]
    pub fn session(&self, id: &ContentId) -> Option<&ClassSessionDefinition> {
        self.sessions.get(id)
    }

    /// Iterates sessions in stable identifier order.
    pub fn iter(&self) -> impl Iterator<Item = &ClassSessionDefinition> {
        self.sessions.values()
    }

    /// Looks up an authored training subject.
    #[must_use]
    pub fn training(&self, id: &ContentId) -> Option<&TrainingDefinition> {
        self.training.get(id)
    }

    /// Iterates training subjects in stable identifier order.
    pub fn training_subjects(&self) -> impl Iterator<Item = &TrainingDefinition> {
        self.training.values()
    }

    /// Derives rankings from the saved ledger, including cohorts with zero points.
    #[must_use]
    pub fn standings(&self, ledger: &[PointEntry]) -> Vec<CohortStanding> {
        let mut standings = self
            .cohorts
            .values()
            .map(|cohort| CohortStanding {
                cohort: cohort.id.clone(),
                title: cohort.title.clone(),
                points: ledger
                    .iter()
                    .filter(|entry| entry.cohort == cohort.id)
                    .fold(0_i64, |total, entry| {
                        total.saturating_add(i64::from(entry.amount))
                    }),
            })
            .collect::<Vec<_>>();
        standings.sort_by(|left, right| {
            right
                .points
                .cmp(&left.points)
                .then_with(|| left.cohort.cmp(&right.cohort))
        });
        standings
    }
}

pub(crate) fn scheduled_class_transition(
    session: &ClassSessionDefinition,
    previous: Option<ClassProgress>,
    now: u64,
) -> Option<ClassProgress> {
    match previous {
        None if now >= session.start_minute => Some(ClassProgress {
            status: ClassStatus::Invited,
            at_minute: session.start_minute,
        }),
        Some(ClassProgress {
            status: ClassStatus::Invited,
            ..
        }) if now >= session.attendance_cutoff() => Some(ClassProgress {
            status: ClassStatus::Missed,
            at_minute: session.attendance_cutoff(),
        }),
        _ => None,
    }
}

pub(crate) fn valid_class_transition(
    session: &ClassSessionDefinition,
    previous: Option<ClassProgress>,
    current: ClassProgress,
    now: u64,
    location: &ContentId,
    flags: &BTreeMap<String, i32>,
) -> bool {
    if matches!(current.status, ClassStatus::Invited | ClassStatus::Missed) {
        return scheduled_class_transition(session, previous, now) == Some(current);
    }
    if !previous.is_some_and(|progress| progress.status == ClassStatus::Invited)
        || now < session.start_minute
        || now >= session.attendance_cutoff()
        || current.at_minute != now
    {
        return false;
    }
    match current.status {
        ClassStatus::Attended => now == session.start_minute && location == &session.location,
        ClassStatus::Late => now > session.start_minute && location == &session.location,
        ClassStatus::Skipped => true,
        ClassStatus::Excused => session
            .excuse_flag
            .as_ref()
            .is_some_and(|flag| flags.get(flag) == Some(&1)),
        ClassStatus::Invited | ClassStatus::Missed => false,
    }
}

pub(crate) fn class_effects(
    session: &ClassSessionDefinition,
    status: ClassStatus,
) -> &[SceneEffect] {
    match status {
        ClassStatus::Attended | ClassStatus::Late => &session.attendance_effects,
        ClassStatus::Skipped | ClassStatus::Missed => &session.absence_effects,
        ClassStatus::Invited | ClassStatus::Excused => &[],
    }
}

pub(crate) fn class_point_entries(
    session: &ClassSessionDefinition,
    progress: ClassProgress,
    source_event: u64,
) -> Vec<PointEntry> {
    let awards = match progress.status {
        ClassStatus::Attended | ClassStatus::Late => &session.attendance_points,
        ClassStatus::Skipped | ClassStatus::Missed => &session.absence_points,
        ClassStatus::Invited | ClassStatus::Excused => return Vec::new(),
    };
    awards
        .iter()
        .map(|award| PointEntry {
            cohort: award.cohort.clone(),
            amount: award.amount,
            reason: award.reason.clone(),
            source_event,
            source_session: session.id.clone(),
            day: progress.at_minute / 1_440 + 1,
        })
        .collect()
}

pub(crate) fn class_training_changes(
    rules: &SchoolRules,
    session: &ClassSessionDefinition,
    status: ClassStatus,
    progress: &BTreeMap<ContentId, TrainingProgress>,
) -> Vec<TrainingChange> {
    if !matches!(status, ClassStatus::Attended | ClassStatus::Late) {
        return Vec::new();
    }
    session
        .training_awards
        .iter()
        .filter_map(|award| {
            let definition = rules.training(&award.subject)?;
            let previous = progress.get(&award.subject).copied();
            if previous.is_some_and(|value| value.learned) {
                return None;
            }
            let total =
                u32::from(previous.map_or(0, |value| value.points)) + u32::from(award.points);
            let threshold = u32::from(definition.threshold);
            let learned = total >= threshold;
            let points = if learned && definition.carry_excess {
                total - threshold
            } else {
                total.min(threshold)
            };
            Some(TrainingChange {
                subject: award.subject.clone(),
                previous,
                current: TrainingProgress {
                    points: u16::try_from(points).ok()?,
                    learned,
                },
                learned_feature: learned.then(|| definition.feature.clone()),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: &str, start: u64) -> ClassSessionDefinition {
        ClassSessionDefinition {
            id: ContentId::new(id).unwrap(),
            course: ContentId::new("test.course.charms").unwrap(),
            title: "Charms".to_owned(),
            start_minute: start,
            duration_minutes: 30,
            late_grace_minutes: 5,
            location: ContentId::new("test.location.classroom").unwrap(),
            scene: ContentId::new("test.scene.classroom").unwrap(),
            attendance_effects: Vec::new(),
            absence_effects: Vec::new(),
            attendance_points: Vec::new(),
            absence_points: Vec::new(),
            training_awards: Vec::new(),
            excuse_flag: Some("excuse".to_owned()),
            allow_overlap: false,
        }
    }

    #[test]
    fn schedule_validates_windows_duplicates_and_intentional_overlaps() {
        let first = session("test.class.first", 60);
        let mut second = session("test.class.second", 80);
        assert!(SchoolRules::new([first.clone(), first.clone()]).is_err());
        assert!(SchoolRules::new([first.clone(), second.clone()]).is_err());
        let mut first = first;
        first.allow_overlap = true;
        second.allow_overlap = true;
        assert!(SchoolRules::new([first.clone(), second]).is_ok());
        first.late_grace_minutes = 30;
        assert!(SchoolRules::new([first]).is_err());
    }

    #[test]
    fn cohort_awards_require_known_cohorts_and_reasons() {
        let mut class = session("test.class.first", 0);
        let cohort = ContentId::new("test.cohort.ember").unwrap();
        class.attendance_points.push(CohortPointAward {
            cohort: cohort.clone(),
            amount: 5,
            reason: "Attended".to_owned(),
        });
        assert!(SchoolRules::new([class.clone()]).is_err());
        let definition = CohortDefinition {
            id: cohort,
            title: "Ember".to_owned(),
        };
        assert!(SchoolRules::with_cohorts([class.clone()], [definition.clone()]).is_ok());
        class.attendance_points[0].reason.clear();
        assert!(SchoolRules::with_cohorts([class], [definition]).is_err());
    }

    #[test]
    fn training_validates_awards_and_respects_excess_policy() {
        let subject = ContentId::new("test.training.charms").unwrap();
        let mut class = session("test.class.first", 0);
        class.training_awards.push(TrainingAward {
            subject: subject.clone(),
            points: 8,
        });
        let mut definition = TrainingDefinition {
            id: subject,
            title: "Charms".to_owned(),
            threshold: 5,
            carry_excess: false,
            feature: ContentId::new("test.feature.charms").unwrap(),
        };
        assert!(SchoolRules::new([class.clone()]).is_err());
        let rules = SchoolRules::with_catalog([class.clone()], [], [definition.clone()]).unwrap();
        let changes =
            class_training_changes(&rules, &class, ClassStatus::Attended, &BTreeMap::new());
        assert_eq!(
            changes[0].current,
            TrainingProgress {
                points: 5,
                learned: true
            }
        );
        definition.carry_excess = true;
        let rules = SchoolRules::with_catalog([class.clone()], [], [definition.clone()]).unwrap();
        assert_eq!(
            class_training_changes(&rules, &class, ClassStatus::Late, &BTreeMap::new())[0]
                .current
                .points,
            3
        );
        assert!(
            class_training_changes(&rules, &class, ClassStatus::Skipped, &BTreeMap::new())
                .is_empty()
        );
        class.training_awards.push(class.training_awards[0].clone());
        assert!(SchoolRules::with_catalog([class], [], [definition]).is_err());
    }

    #[test]
    fn invitation_and_absence_use_exact_grace_boundaries() {
        let session = session("test.class.first", 60);
        assert_eq!(scheduled_class_transition(&session, None, 59), None);
        let invited = scheduled_class_transition(&session, None, 60).unwrap();
        assert_eq!(invited.status, ClassStatus::Invited);
        assert_eq!(
            scheduled_class_transition(&session, Some(invited), 65),
            None
        );
        let missed = scheduled_class_transition(&session, Some(invited), 66).unwrap();
        assert_eq!(
            missed,
            ClassProgress {
                status: ClassStatus::Missed,
                at_minute: 66
            }
        );
        assert_eq!(
            scheduled_class_transition(&session, Some(missed), 100),
            None
        );
    }
}
