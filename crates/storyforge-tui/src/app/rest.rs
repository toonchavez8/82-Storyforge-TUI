//! Short-rest and long-rest selection workflows.

mod long;
mod short;

pub(crate) use long::{LongRestDraft, LongRestMasteryOption, LongRestMode};
pub(crate) use short::{ShortRestDraft, ShortRestMode};
