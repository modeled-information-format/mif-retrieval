//! Opening the index file.

use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, OpenFlags};

use crate::StoreError;
use crate::schema::{SCHEMA_VERSION, is_ours, migrate, version};

/// How long a connection waits for another process's write to finish.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// An open index file.
#[derive(Debug)]
pub struct Index {
    conn: Connection,
    version: i64,
}

impl Index {
    /// Opens the index at `path` for writing, creating it when there is none
    /// and applying pending migrations (Requirement 3.1).
    ///
    /// A file that cannot be written is opened as it is, without migrating
    /// (Requirement 3.2); [`Index::schema_version`] then tells what it holds.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let error = |source| open_error(path, source);
        let mut conn = Connection::open(path).map_err(error)?;
        conn.busy_timeout(BUSY_TIMEOUT).map_err(error)?;
        refuse_unreadable(path, &conn)?;
        match prepare(&mut conn) {
            Err(source) if is_read_only(&source) => {},
            result => result.map_err(error)?,
        }
        Self::opened(path, conn)
    }

    /// Opens the index at `path` for reading only: nothing is created,
    /// migrated, or written, whatever a later statement asks.
    pub fn open_read_only(path: &Path) -> Result<Self, StoreError> {
        let error = |source| open_error(path, source);
        let conn =
            Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(error)?;
        conn.busy_timeout(BUSY_TIMEOUT).map_err(error)?;
        conn.pragma_update(None, "query_only", true)
            .map_err(error)?;
        refuse_unreadable(path, &conn)?;
        Self::opened(path, conn)
    }

    fn opened(path: &Path, conn: Connection) -> Result<Self, StoreError> {
        let version = version(&conn).map_err(|source| open_error(path, source))?;
        if version == 0 {
            return Err(StoreError::NotAnIndex {
                path: path.display().to_string(),
            });
        }
        Ok(Self { conn, version })
    }

    /// The file's schema version, which is below [`SCHEMA_VERSION`] only for an
    /// older file that cannot be written or was opened for reading.
    pub const fn schema_version(&self) -> i64 {
        self.version
    }

    /// Checks the file's structure, and that the full-text tables match the
    /// rows they index (Requirement 2.6). Needs an index opened for writing.
    pub fn check(&self) -> Result<(), StoreError> {
        let state: String = self
            .conn
            .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
        if state != "ok" {
            return Err(StoreError::Damaged(state));
        }
        for table in ["passage_fts", "alias_fts"] {
            // A rank of 1 compares the index with the content table as well.
            let sql = format!("INSERT INTO {table} ({table}, rank) VALUES ('integrity-check', 1)");
            match self.conn.execute(&sql, []) {
                Err(e) if e.sqlite_error_code() == Some(ErrorCode::DatabaseCorrupt) => {
                    return Err(StoreError::Damaged(format!("{table} is out of step")));
                },
                result => result?,
            };
        }
        Ok(())
    }
}

/// Switches to write-ahead logging, so that readers and the indexer do not
/// block each other, and migrates.
fn prepare(conn: &mut Connection) -> rusqlite::Result<()> {
    if version(conn)? < SCHEMA_VERSION {
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
    }
    migrate(conn)
}

/// Refuses another program's database, and a version newer than this release
/// knows (Requirement 3.3).
fn refuse_unreadable(path: &Path, conn: &Connection) -> Result<(), StoreError> {
    let error = |source| open_error(path, source);
    if !is_ours(conn).map_err(error)? {
        return Err(StoreError::NotAnIndex {
            path: path.display().to_string(),
        });
    }
    let found = version(conn).map_err(error)?;
    if found > SCHEMA_VERSION {
        return Err(StoreError::SchemaTooNew {
            path: path.display().to_string(),
            found,
            supported: SCHEMA_VERSION,
        });
    }
    Ok(())
}

fn open_error(path: &Path, source: rusqlite::Error) -> StoreError {
    let path = path.display().to_string();
    if source.sqlite_error_code() == Some(ErrorCode::NotADatabase) {
        return StoreError::NotAnIndex { path };
    }
    StoreError::Open { path, source }
}

fn is_read_only(error: &rusqlite::Error) -> bool {
    error.sqlite_error_code() == Some(ErrorCode::ReadOnly)
}
