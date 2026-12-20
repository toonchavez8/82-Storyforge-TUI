use std::{io, path::PathBuf};

/// Errors that can occur while loading or validating campaign content.
///
/// The goal is to provide enough context for developers and content authors
/// to quickly identify which file caused the problem and why.
#[derive(Debug, thiserror::Error)]
pub enum ContentError {
    /// A new pack file or directory could not be created.
    #[error("could not create `{path}`: {source}")]
    Create {
        /// Destination that could not be created.
        path: PathBuf,
        /// Original filesystem error.
        #[source]
        source: io::Error,
    },
    /// A mod manifest or its requested changes are invalid.
    #[error("invalid mod `{path}`: {reason}")]
    InvalidMod {
        /// Mod directory or manifest.
        path: PathBuf,
        /// Validation failure.
        reason: String,
    },
    /// A manifest path is unsafe or resolves outside its pack.
    #[error("invalid pack path `{path}`: {reason}")]
    InvalidPackPath {
        /// Path as supplied by the pack.
        path: PathBuf,
        /// Reason the path was rejected.
        reason: &'static str,
    },
    /// A pack exceeded a loader resource limit.
    #[error("pack limit exceeded at `{path}`: {reason}")]
    PackLimit {
        /// File or directory that exceeded the limit.
        path: PathBuf,
        /// Limit that was exceeded.
        reason: &'static str,
    },
    /// An art catalog or its referenced files failed validation.
    #[error("invalid art at `{path}`: {reason}")]
    InvalidArt {
        /// Metadata or asset path.
        path: PathBuf,
        /// Explanation of the problem.
        reason: String,
    },
    /// A campaign progression catalog contains invalid RON data.
    #[error("invalid campaign progression catalog `{path}`: {source}")]
    CampaignData {
        /// Catalog file that failed to parse.
        path: PathBuf,
        /// Detailed parser error.
        #[source]
        source: Box<ron::error::SpannedError>,
    },
    /// A campaign secret catalog contains invalid RON syntax or schema data.
    #[error("invalid secret catalog `{path}`: {source}")]
    SecretData {
        /// Secret catalog file that could not be parsed.
        path: PathBuf,
        /// Detailed parser error.
        #[source]
        source: Box<ron::error::SpannedError>,
    },
    /// A campaign companion catalog contains invalid RON syntax or schema data.
    #[error("invalid companion catalog `{path}`: {source}")]
    CompanionData {
        /// Companion catalog file that could not be parsed.
        path: PathBuf,
        /// Detailed parser error.
        #[source]
        source: Box<ron::error::SpannedError>,
    },
    /// A campaign faction catalog contains invalid RON data.
    #[error("invalid faction catalog `{path}`: {source}")]
    FactionData {
        /// Faction catalog file that failed to parse.
        path: PathBuf,
        /// Detailed parser error.
        #[source]
        source: Box<ron::error::SpannedError>,
    },
    /// A campaign relationship catalog contains invalid RON data.
    #[error("invalid relationship catalog `{path}`: {source}")]
    RelationshipData {
        /// Relationship catalog file that failed to parse.
        path: PathBuf,
        /// Detailed parser error.
        #[source]
        source: Box<ron::error::SpannedError>,
    },
    /// A campaign exam catalog contains invalid RON data.
    #[error("invalid exam catalog `{path}`: {source}")]
    ExamData {
        /// Exam catalog file that failed to parse.
        path: PathBuf,
        /// Detailed parser error.
        #[source]
        source: Box<ron::error::SpannedError>,
    },
    /// A campaign puzzle catalog contains invalid RON data.
    #[error("invalid puzzle catalog `{path}`: {source}")]
    PuzzleData {
        /// Puzzle catalog file that failed to parse.
        path: PathBuf,
        /// Detailed parser error.
        #[source]
        source: Box<ron::error::SpannedError>,
    },
    /// A campaign school catalog contains invalid RON or schema data.
    #[error("invalid school catalog `{path}`: {source}")]
    SchoolData {
        /// School catalog file that failed to parse.
        path: PathBuf,
        /// Detailed parser error.
        #[source]
        source: Box<ron::error::SpannedError>,
    },
    /// A file could not be read from disk.
    /// This usually indicates a missing file or a filesystem permission issue.
    #[error("could not read `{path}`: {source}")]
    Read {
        /// File that failed to load.
        path: PathBuf,

        /// Original I/O error returned by the standard library.
        #[source]
        source: io::Error,
    },

    /// The campaign manifest exists but contains invalid TOML.
    #[error("invalid campaign manifest `{path}`: {source}")]
    Manifest {
        /// Manifest file that failed to parse.
        path: PathBuf,

        /// Parsing error reported by the TOML parser.
        #[source]
        source: toml::de::Error,
    },

    /// A ruleset manifest contains invalid RON syntax or schema data.
    #[error("invalid ruleset manifest `{path}`: {source}")]
    RulesetManifest {
        /// Ruleset manifest that failed to parse.
        path: PathBuf,
        /// Detailed parser error.
        #[source]
        source: Box<ron::error::SpannedError>,
    },

    /// A ruleset catalog or sheet contains invalid RON data.
    #[error("invalid ruleset data `{path}`: {source}")]
    RulesetData {
        /// Ruleset data file that failed to parse.
        path: PathBuf,
        /// Detailed parser error.
        #[source]
        source: Box<ron::error::SpannedError>,
    },

    /// A scene file contains invalid RON syntax or does not match
    /// the expected schema.
    #[error("invalid scene `{path}`: {source}")]
    Scene {
        /// Scene file that could not be parsed.
        path: PathBuf,

        /// Detailed parsing error, including location information.
        #[source]
        source: Box<ron::error::SpannedError>,
    },

    /// A discovered RON file could not be inspected while walking a content
    /// directory.
    #[error("could not inspect campaign entry `{path}`: {source}")]
    Walk {
        /// Directory entry that failed to be inspected.
        path: PathBuf,

        /// Original directory-walking error.
        #[source]
        source: walkdir::Error,
    },

    /// A creation market file contains invalid RON syntax or schema data.
    #[error("invalid creation market `{path}`: {source}")]
    Market {
        /// Market file that could not be parsed.
        path: PathBuf,

        /// Detailed parser error.
        #[source]
        source: Box<ron::error::SpannedError>,
    },

    /// A campaign loot catalog contains invalid RON syntax or schema data.
    #[error("invalid loot catalog `{path}`: {source}")]
    LootData {
        /// Loot catalog file that could not be parsed.
        path: PathBuf,
        /// Detailed parser error.
        #[source]
        source: Box<ron::error::SpannedError>,
    },

    /// A campaign shop catalog contains invalid RON syntax or schema data.
    #[error("invalid shop catalog `{path}`: {source}")]
    ShopData {
        /// Shop catalog file that could not be parsed.
        path: PathBuf,
        /// Detailed parser error.
        #[source]
        source: Box<ron::error::SpannedError>,
    },

    /// A campaign recipe catalog contains invalid RON syntax or schema data.
    #[error("invalid recipe catalog `{path}`: {source}")]
    RecipeData {
        /// Recipe catalog file that could not be parsed.
        path: PathBuf,
        /// Detailed parser error.
        #[source]
        source: Box<ron::error::SpannedError>,
    },

    /// A campaign quest catalog contains invalid RON syntax or schema data.
    #[error("invalid quest catalog `{path}`: {source}")]
    QuestData {
        /// Quest catalog file that could not be parsed.
        path: PathBuf,
        /// Detailed parser error.
        #[source]
        source: Box<ron::error::SpannedError>,
    },

    /// One or more validation rules failed after the campaign
    /// was successfully loaded.
    #[error("campaign validation failed with {0} error(s)")]
    Validation(usize),
}

/// A single validation message produced while checking campaign content.
///
/// Diagnostics are collected instead of immediately failing so authors
/// can fix multiple issues in a single pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// Indicates whether this is a warning or an error.
    pub severity: Severity,

    /// Stable identifier that tools can use for filtering or documentation.
    pub code: &'static str,

    /// Human-readable explanation of the issue.
    pub message: String,

    /// File associated with the diagnostic, when applicable.
    pub path: Option<PathBuf>,
}

/// Describes how serious a diagnostic is.
///
/// Warnings highlight potential issues that do not prevent the campaign
/// from running, while errors indicate problems that must be fixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// Something looks suspicious but is not fatal.
    Warning,

    /// A problem that prevents the content from being considered valid.
    Error,
}
