//! Errors shared by calendar, restock, and boundary calculations.
/// Errors in authored times or a forward simulation request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SimulationError {
    /// A minute or duration is invalid.
    #[error("invalid calendar minute or interval")]
    InvalidTime,
    /// An absolute date cannot be represented.
    #[error("calendar date overflow")]
    DateOverflow,
    /// Time cannot move backward.
    #[error("simulation cannot move backward")]
    BackwardTime,
    /// A request crossed more boundaries than allowed.
    #[error("simulation boundary limit exceeded")]
    BoundaryLimit,
}
