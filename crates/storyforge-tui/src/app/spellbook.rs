//! Spellbook workflows share application state while keeping casting decisions in core.

mod casting;
mod feedback;
mod flexible_casting;
mod metamagic;
mod multi_target;
mod object_targets;
mod options;

pub(crate) use flexible_casting::{FlexibleCastingDraft, FlexibleCastingMode};
