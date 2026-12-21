//! Offline inspection only. Never open a Project or run migrations/recovery.
use super::{IdentityMismatch, metadata, read_if_present, relative_path, stored_path};
use crate::database;
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OpenFlags};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

#[derive(Default, Debug)]
pub struct Audit {
    pub games: usize,
    pub findings: Vec<Finding>,
}

#[derive(Debug)]
pub struct Finding {
    pub game_id: Option<i64>,
    pub path: PathBuf,
    pub problem: Problem,
}

#[derive(Debug)]
pub enum Problem {
    Missing,
    InvalidReference(String),
    CorruptOrUnreadable(String),
    IdentityMismatch,
    DimensionsMismatch,
    Unreferenced,
    PendingRemoval,
    Staged,
}

impl Audit {
    fn report(&mut self, game_id: Option<i64>, path: PathBuf, problem: Problem) {
        self.findings.push(Finding {
            game_id,
            path,
            problem,
        });
    }
}

// Even SQLITE_OPEN_READONLY can create WAL/SHM files. Use an immutable
// connection for a closed catalogue. If there are WAL frames, let SQLite
// read them beside a private copy, never ignoring uncheckpointed commits.
pub(crate) fn catalogue(root: &Path) -> Result<(Connection, Option<tempfile::TempDir>)> {
    let db = database::metadata_path(root);
    ensure!(
        metadata(&db)?.is_some_and(|m| m.is_file()),
        "Expected {}",
        db.display()
    );
    let wal = db.with_extension("sqlite3-wal");
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY;
    if let Some(meta) = metadata(&wal)? {
        ensure!(meta.is_file(), "Expected regular WAL");
        if meta.len() > 0 {
            let temp = tempfile::tempdir()?;
            let copy = database::metadata_path(temp.path());
            fs::copy(db, &copy)?;
            fs::copy(wal, copy.with_extension("sqlite3-wal"))?;
            return Ok((Connection::open_with_flags(copy, flags)?, Some(temp)));
        }
    }
    let mut uri = reqwest::Url::from_file_path(db.canonicalize()?)
        .map_err(|_| anyhow::anyhow!("Invalid database path"))?;
    uri.set_query(Some("immutable=1"));
    Ok((
        Connection::open_with_flags(uri.as_str(), flags | OpenFlags::SQLITE_OPEN_URI)?,
        None,
    ))
}

/// Run with writers stopped so the catalogue and directory scan agree.
pub fn audit_move_files(root: &Path) -> Result<Audit> {
    let (db, _snapshot) = catalogue(root)?;
    let mut audit = Audit::default();
    let mut referenced = HashSet::new();
    let mut stmt = db.prepare(
        "SELECT id, canonical_hash, move_file, board_size, move_count FROM games ORDER BY id",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        audit.games += 1;
        let id = Some(row.get(0)?);
        let reference =
            || -> Result<PathBuf> { stored_path(&row.get(1)?, &row.get::<_, String>(2)?) };
        let path = match reference() {
            Ok(path) => path,
            Err(e) => {
                audit.report(id, PathBuf::new(), Problem::InvalidReference(e.to_string()));
                continue;
            }
        };
        referenced.insert(path.clone());
        let problem = match read_if_present(root, &root.join(&path)) {
            Ok(None) => Problem::Missing,
            Err(e) if e.is::<IdentityMismatch>() => Problem::IdentityMismatch,
            Err(e) => Problem::CorruptOrUnreadable(format!("{e:#}")),
            Ok(Some(record))
                if row.get::<_, i64>(3).ok() != Some(record.board_size.into())
                    || row.get::<_, i64>(4).ok() != Some(record.moves.len() as i64) =>
            {
                Problem::DimensionsMismatch
            }
            Ok(_) => continue,
        };
        audit.report(id, path, problem);
    }

    let mut pending = HashSet::new();
    if db.table_exists(None, "pending_game_removals")? {
        let mut stmt = db.prepare("SELECT hash FROM pending_game_removals")?;
        for hash in stmt.query_map([], |r| r.get::<_, [u8; 32]>(0))? {
            pending.insert(relative_path(&hash?));
        }
    }
    let mut dirs = vec![PathBuf::from("games")];
    while let Some(dir) = dirs.pop() {
        let absolute = root.join(&dir);
        match super::directory_exists(&absolute) {
            Ok(false) => continue,
            Err(e) => {
                audit.report(None, dir, Problem::CorruptOrUnreadable(e.to_string()));
                continue;
            }
            Ok(true) => {}
        }
        for entry in
            fs::read_dir(&absolute).with_context(|| format!("Scanning {}", absolute.display()))?
        {
            let name = entry?.file_name();
            let path = dir.join(&name);
            if referenced.contains(&path) {
                continue;
            }
            let name = name.to_string_lossy();
            if dir.components().count() < 3
                && name.len() == 2
                && name.bytes().all(|b| b.is_ascii_hexdigit())
            {
                dirs.push(path);
            } else if name.starts_with(".bermuda-") && name.ends_with(".moves.tmp") {
                audit.report(None, path, Problem::Staged);
            } else if name.ends_with(".moves") {
                let problem = if pending.contains(&path) {
                    Problem::PendingRemoval
                } else {
                    Problem::Unreferenced
                };
                audit.report(None, path, problem);
            }
        }
    }
    Ok(audit)
}
