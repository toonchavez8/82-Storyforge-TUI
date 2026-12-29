//! Replay Action Surge resource spending and its deferred action window.

use super::super::super::action_surge;
use super::{ReplayContext, ReplayStep};

pub(super) fn apply(context: &mut ReplayContext<'_>, event: &crate::GameEvent) -> ReplayStep {
    if action_surge::apply(context.state, context.ruleset_catalog, event) {
        ReplayStep::Applied
    } else {
        ReplayStep::Stop
    }
}
