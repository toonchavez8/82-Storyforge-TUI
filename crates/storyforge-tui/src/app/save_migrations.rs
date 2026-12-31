//! Save migration entrypoints grouped by release gate, creation draft, and state backfill.
//!
//! This facade preserves the application module paths used by decoding and migration tests.

mod backfills;
mod creation;
mod published;

pub(super) use backfills::backfill_signature_spell_resources;
#[cfg(test)]
pub(super) use backfills::{
    backfill_sensing_danger_initiative, backfill_srd_slot_recovery, backfill_tough_feat,
};
#[cfg(test)]
pub(super) use creation::{
    migrate_configured_feat_steps, migrate_linguist_creation_step, migrate_potioneer_creation_step,
    needs_potioneer_creation_migration,
};
pub(super) use published::{is_recent_academy_ruleset, migrate_published_save_if_needed};
