//! Error type for the Walabot configuration reader.
//!
//! The reader treats the vendor databases as **data, not law**: a missing
//! table, a missing key, or an unparseable value is an error that names exactly
//! what was missing or wrong — never a [`panic!`], never a silently-made-up
//! default.

use std::fmt;
use std::path::PathBuf;

/// Every failure reading a Walabot settings folder is one of these.
#[derive(Debug)]
pub enum ConfigError {
    /// The folder did not contain `globals.db` (neither directly nor under a
    /// `DB/` child), so there is no registry to read.
    RegistryNotFound {
        /// The path that was opened.
        dir: PathBuf,
    },
    /// A required key was absent from a `globals.db` registry table.
    RegistryKeyMissing { table: String, key: String },
    /// The registry lists a board but its `<board>.db` file is missing.
    BoardDbMissing { board: String, path: PathBuf },
    /// A table the schema expects did not exist in a per-board database.
    MissingTable { board: String, table: String },
    /// A required key was absent from a table in a per-board database.
    MissingKey {
        board: String,
        table: String,
        key: String,
    },
    /// A value expected to be an integer could not be parsed as one.
    UnparsableInt { key: String, value: String },
    /// A value expected to be a float could not be parsed as one.
    UnparsableFloat { key: String, value: String },
    /// `VIDPIDList` was not parseable as `VID:PID;VID:PID;...` hex pairs.
    UnparsableVidPid { raw: String },
    /// An I/O error while touching a file.
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// An underlying SQLite engine error.
    Database { source: rusqlite::Error },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::RegistryNotFound { dir } => {
                write!(
                    f,
                    "no registry: {} contains neither globals.db nor DB/globals.db",
                    dir.display()
                )
            }
            ConfigError::RegistryKeyMissing { table, key } => {
                write!(f, "registry table `{table}` is missing key `{key}`")
            }
            ConfigError::BoardDbMissing { board, path } => {
                write!(
                    f,
                    "registry lists board `{board}` but its database is missing (expected {})",
                    path.display()
                )
            }
            ConfigError::MissingTable { board, table } => {
                write!(f, "board `{board}` is missing table `{table}`")
            }
            ConfigError::MissingKey { board, table, key } => {
                write!(f, "board `{board}` table `{table}` is missing key `{key}`")
            }
            ConfigError::UnparsableInt { key, value } => {
                write!(f, "key `{key}` value `{value}` is not an integer")
            }
            ConfigError::UnparsableFloat { key, value } => {
                write!(f, "key `{key}` value `{value}` is not a number")
            }
            ConfigError::UnparsableVidPid { raw } => {
                write!(f, "VIDPIDList `{raw}` is not a list of VID:PID pairs")
            }
            ConfigError::Io { path, source } => {
                write!(f, "i/o error on {}: {source}", path.display())
            }
            ConfigError::Database { source } => {
                write!(f, "database error: {source}")
            }
        }
    }
}

impl std::error::Error for ConfigError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ConfigError::Io { source, .. } => Some(source),
            ConfigError::Database { source } => Some(source),
            _ => None,
        }
    }
}

impl From<rusqlite::Error> for ConfigError {
    fn from(source: rusqlite::Error) -> Self {
        ConfigError::Database { source }
    }
}

/// Wrap an I/O error while naming the path it happened on.
pub(crate) fn io(path: impl Into<PathBuf>, source: std::io::Error) -> ConfigError {
    ConfigError::Io {
        path: path.into(),
        source,
    }
}
