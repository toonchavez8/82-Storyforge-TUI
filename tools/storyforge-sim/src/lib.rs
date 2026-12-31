//! Deterministic aggregation for development combat simulations.

use std::collections::BTreeMap;

use serde::Serialize;
use thiserror::Error;

/// The outcome of one bounded encounter run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The player completed the encounter.
    Victory,
    /// The player was defeated.
    Defeat,
    /// The player escaped or the encounter otherwise ended.
    Other,
    /// The round limit was reached without a terminal event.
    Stalled,
}

/// Measurements from one run of the real encounter handler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// Terminal classification.
    pub outcome: Outcome,
    /// Number of rounds played.
    pub rounds: u32,
    /// Remaining player hit points.
    pub player_hp: i32,
    /// Spell slots expended, including temporary slots.
    pub slots_spent: u64,
    /// Sorcery points expended.
    pub sorcery_points_spent: u64,
    /// Successful support actions resolved by an authored companion.
    pub companion_actions: u64,
    /// Successful aid actions resolved by an authored companion.
    pub companion_aids: u64,
    /// Companion spell slots expended while providing support.
    pub companion_slots_spent: u64,
    /// Reactions resolved.
    pub reactions: u64,
    /// Objectives completed during the run.
    pub objectives: Vec<String>,
    /// Stable identifier describing the terminal reason.
    pub reason: String,
}

/// Parameters for a repeatable sequence of encounter runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// Authored encounter identifier.
    pub encounter: String,
    /// First seed, incremented by one for each run.
    pub first_seed: u64,
    /// Number of runs.
    pub runs: u32,
    /// Maximum rounds per run.
    pub max_rounds: u32,
    /// Whether the player policy spends its single first-level slot before cantrips.
    pub limited_resources: bool,
    /// Whether objective and hazard behavior is disabled for a damage-race fixture.
    pub combat_only: bool,
    /// Optional authored companion configured to use its support tactic.
    pub support_companion: Option<String>,
}

/// Exact totals for external analysis of a simulation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    /// Authored encounter identifier.
    pub encounter: String,
    /// First seed used.
    pub first_seed: u64,
    /// Number of runs.
    pub runs: u32,
    /// Whether the player policy spends its single first-level slot before cantrips.
    pub limited_resources: bool,
    /// Whether objective and hazard behavior is disabled for a damage-race fixture.
    pub combat_only: bool,
    /// Optional authored companion configured to use its support tactic.
    pub support_companion: Option<String>,
    /// Player victories.
    pub victories: u32,
    /// Player defeats.
    pub defeats: u32,
    /// Other terminal outcomes.
    pub other: u32,
    /// Runs that reached the round limit.
    pub stalled: u32,
    /// Fewest rounds in a run.
    pub minimum_rounds: u32,
    /// Most rounds in a run.
    pub maximum_rounds: u32,
    /// Total rounds played.
    pub total_rounds: u64,
    /// Total player hit points remaining.
    pub total_player_hp: i64,
    /// Total slots spent.
    pub total_slots_spent: u64,
    /// Total sorcery points spent.
    pub total_sorcery_points_spent: u64,
    /// Total successful companion actions.
    pub total_companion_actions: u64,
    /// Total successful companion aid actions.
    pub total_companion_aids: u64,
    /// Total companion spell slots spent while providing support.
    pub total_companion_slots_spent: u64,
    /// Total reactions resolved.
    pub total_reactions: u64,
    /// Number of runs completing each objective.
    pub objectives: BTreeMap<String, u32>,
    /// Count of each terminal reason.
    pub terminal_reasons: BTreeMap<String, u32>,
}

/// Errors from validating or running a simulation.
#[derive(Debug, Error)]
pub enum Error<E> {
    /// The requested range or round limit is invalid.
    #[error("runs and maximum rounds must be positive and the seed range must fit in u64")]
    InvalidRequest,
    /// An encounter run failed.
    #[error("encounter simulation failed")]
    Run(#[source] E),
}

/// Runs consecutive seeds through the supplied encounter handler.
///
/// # Errors
/// Returns an error for an invalid request or a failed encounter run.
pub fn simulate<E>(
    request: &Request,
    mut run: impl FnMut(u64, u32) -> Result<Run, E>,
) -> Result<Report, Error<E>> {
    if request.runs == 0
        || request.max_rounds == 0
        || request
            .first_seed
            .checked_add(u64::from(request.runs - 1))
            .is_none()
    {
        return Err(Error::InvalidRequest);
    }
    let mut report = Report {
        encounter: request.encounter.clone(),
        first_seed: request.first_seed,
        runs: request.runs,
        limited_resources: request.limited_resources,
        combat_only: request.combat_only,
        support_companion: request.support_companion.clone(),
        victories: 0,
        defeats: 0,
        other: 0,
        stalled: 0,
        minimum_rounds: u32::MAX,
        maximum_rounds: 0,
        total_rounds: 0,
        total_player_hp: 0,
        total_slots_spent: 0,
        total_sorcery_points_spent: 0,
        total_companion_actions: 0,
        total_companion_aids: 0,
        total_companion_slots_spent: 0,
        total_reactions: 0,
        objectives: BTreeMap::new(),
        terminal_reasons: BTreeMap::new(),
    };
    for offset in 0..request.runs {
        let result =
            run(request.first_seed + u64::from(offset), request.max_rounds).map_err(Error::Run)?;
        match result.outcome {
            Outcome::Victory => report.victories += 1,
            Outcome::Defeat => report.defeats += 1,
            Outcome::Other => report.other += 1,
            Outcome::Stalled => report.stalled += 1,
        }
        report.minimum_rounds = report.minimum_rounds.min(result.rounds);
        report.maximum_rounds = report.maximum_rounds.max(result.rounds);
        report.total_rounds = report.total_rounds.saturating_add(u64::from(result.rounds));
        report.total_player_hp = report
            .total_player_hp
            .saturating_add(i64::from(result.player_hp));
        report.total_slots_spent = report.total_slots_spent.saturating_add(result.slots_spent);
        report.total_sorcery_points_spent = report
            .total_sorcery_points_spent
            .saturating_add(result.sorcery_points_spent);
        report.total_companion_aids = report
            .total_companion_aids
            .saturating_add(result.companion_aids);
        report.total_companion_actions = report
            .total_companion_actions
            .saturating_add(result.companion_actions);
        report.total_companion_slots_spent = report
            .total_companion_slots_spent
            .saturating_add(result.companion_slots_spent);
        report.total_reactions = report.total_reactions.saturating_add(result.reactions);
        *report.terminal_reasons.entry(result.reason).or_default() += 1;
        for objective in result.objectives {
            *report.objectives.entry(objective).or_default() += 1;
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregates_exact_totals_and_seeds() {
        let request = Request {
            encounter: "test.encounter".into(),
            first_seed: 7,
            runs: 3,
            max_rounds: 10,
            limited_resources: false,
            combat_only: false,
            support_companion: None,
        };
        let report = simulate(&request, |seed, _| -> Result<Run, std::io::Error> {
            Ok(Run {
                outcome: if seed == 8 {
                    Outcome::Defeat
                } else {
                    Outcome::Victory
                },
                rounds: u32::try_from(seed).unwrap(),
                player_hp: 4,
                slots_spent: 1,
                sorcery_points_spent: 0,
                companion_actions: 2,
                companion_aids: 1,
                companion_slots_spent: 0,
                reactions: 2,
                objectives: vec!["test.objective".into()],
                reason: "finished".into(),
            })
        })
        .unwrap();
        assert_eq!(
            (report.victories, report.defeats, report.total_rounds),
            (2, 1, 24)
        );
        assert_eq!(report.objectives["test.objective"], 3);
        assert_eq!(report.total_reactions, 6);
        assert_eq!(report.total_companion_aids, 3);
        assert_eq!(report.total_companion_actions, 6);
    }

    #[test]
    fn rejects_wrapping_seed_ranges() {
        let request = Request {
            encounter: "test.encounter".into(),
            first_seed: u64::MAX,
            runs: 2,
            max_rounds: 1,
            limited_resources: false,
            combat_only: false,
            support_companion: None,
        };
        assert!(matches!(
            simulate(&request, |_, _| -> Result<Run, std::io::Error> {
                unreachable!()
            }),
            Err(Error::InvalidRequest)
        ));
    }
}
