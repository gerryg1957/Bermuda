//! Managed move files are named by canonical identity. SQLite can confirm a
//! name but never supplies a component to a filesystem operation.
use crate::{GameRecord, canonical::hash_hex, canonical_hash_hex, move_file};
use anyhow::{Context, Result, ensure};
use rusqlite::Connection;
use std::{
    fs::{self, File},
    io::ErrorKind,
    path::{Path, PathBuf},
};

pub(crate) fn relative_path(hash: &[u8; 32]) -> PathBuf {
    let hex = hash_hex(hash);
    PathBuf::from("games")
        .join(&hex[..2])
        .join(&hex[2..4])
        .join(format!("{hex}.moves"))
}

// Both native spellings have been stored by the importer. Compare exact
// strings: Path equality can silently normalise dots and repeated separators.
fn spellings(relative: &Path) -> [String; 2] {
    let native = relative.to_string_lossy();
    [native.replace('\\', "/"), native.replace('/', "\\")]
}

pub(crate) fn stored_path(hash: &[u8; 32], stored: &str) -> Result<PathBuf> {
    let relative = relative_path(hash);
    if spellings(&relative).iter().any(|s| s == stored) {
        return Ok(relative);
    }
    // The original schema-2 importer used games/<hash>.moves. Preserve
    // reads, but never infer that layout for new files or deferred removal.
    let flat = Path::new("games").join(relative.file_name().unwrap());
    ensure!(
        spellings(&flat).iter().any(|s| s == stored),
        "Unexpected managed move path, expected {}",
        relative.display()
    );
    Ok(flat)
}

pub(crate) fn ensure_unclaimed(db: &Connection, relative: &Path) -> Result<()> {
    ensure!(
        !db.prepare("SELECT 1 FROM games WHERE move_file IN (?1, ?2)")?
            .exists(spellings(relative))?,
        "Another game references {}",
        relative.display()
    );
    Ok(())
}

fn metadata(path: &Path) -> Result<Option<fs::Metadata>> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("Checking {}", path.display())),
    };
    ensure!(
        !meta.is_symlink(),
        "Unexpected symlink at {}",
        path.display()
    );
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        ensure!(
            meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0,
            "Unexpected reparse point at {}",
            path.display()
        );
    }
    Ok(Some(meta))
}

fn directory_exists(path: &Path) -> Result<bool> {
    let Some(meta) = metadata(path)? else {
        return Ok(false);
    };
    ensure!(
        meta.is_dir(),
        "Expected a move directory at {}",
        path.display()
    );
    Ok(true)
}

pub(crate) fn create_directory(path: &Path) -> Result<()> {
    if !directory_exists(path)? {
        fs::create_dir(path)
            .with_context(|| format!("Creating move directory {}", path.display()))?;
    }
    Ok(())
}

// Only called with hash-derived paths. Check at point of use, including
// when a worker consumes a path some time after the catalogue query.
pub(crate) fn read_if_present(root: &Path, path: &Path) -> Result<Option<GameRecord>> {
    let mut parent = root.to_owned();
    for part in path
        .strip_prefix(root)?
        .parent()
        .context("Missing move directory")?
    {
        parent.push(part);
        if !directory_exists(&parent)? {
            return Ok(None);
        }
    }
    read_checked_file(path)
}

fn read_checked_file(path: &Path) -> Result<Option<GameRecord>> {
    let Some(meta) = metadata(path)? else {
        return Ok(None);
    };
    ensure!(
        meta.is_file(),
        "Expected a regular move file at {}",
        path.display()
    );
    let record = move_file::read_move_file(path)
        .with_context(|| format!("Reading managed move file {}", path.display()))?;
    let hex = canonical_hash_hex(&record).context("Checking canonical game identity")?;
    ensure!(
        path.file_stem() == Some(hex.as_ref()),
        "Canonical game identity mismatch at {}",
        path.display()
    );
    Ok(Some(record))
}

pub(crate) fn read(root: &Path, path: &Path) -> Result<GameRecord> {
    read_if_present(root, path)?
        .with_context(|| format!("Missing managed move file {}", path.display()))
}

pub(crate) fn create_or_reuse(root: &Path, relative: &Path, record: &GameRecord) -> Result<()> {
    let path = root.join(relative);
    let mut parent = root.to_owned();
    for part in relative.parent().context("Missing move directory")? {
        parent.push(part);
        create_directory(&parent)?;
    }
    // A pending removal or interrupted import may have left a valid file.
    // Never truncate it, even if it is a hard link.
    if read_checked_file(&path)?.is_some() {
        return Ok(());
    }
    let file = File::create_new(&path).with_context(|| format!("Creating {}", path.display()))?;
    move_file::write_record(file, record).with_context(|| format!("Writing {}", path.display()))
}
