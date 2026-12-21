//! Offline comparison against the canonical identities of a closed project.
use crate::{
    Collection, canonical, import_directory, importer, move_audit, parse_collection,
    project::Project,
};
use anyhow::{Context, Result, ensure};
use std::{collections::HashSet, fs, path::Path};
use walkdir::WalkDir;

#[derive(Default, Debug)]
pub struct Summary {
    pub files: usize,
    pub parsed_19: usize,
    pub other_sizes: usize,
    pub invalid: usize,
    pub present: usize,
    pub absent: usize,
}

impl Summary {
    pub fn distinct(&self) -> usize {
        self.present + self.absent
    }

    pub fn duplicates(&self) -> usize {
        self.parsed_19 - self.distinct()
    }
}

#[derive(serde::Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Finding<'a> {
    Absent {
        path: &'a str,
        record: usize,
        canonical_hash: String,
    },
    Invalid {
        path: &'a str,
        record: Option<usize>,
        error: String,
    },
}

fn identities(project: &Project) -> Result<HashSet<[u8; 32]>> {
    let (db, _snapshot) = move_audit::catalogue(&project.database_root())?;
    let mut query = db.prepare("SELECT canonical_hash FROM games")?;
    Ok(query
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

fn identity(collection: &Collection) -> Result<Option<[u8; 32]>> {
    let game = match importer::extract_catalogue_game(collection) {
        Ok(game) => game,
        Err(error) => match error.downcast_ref::<crate::game::GameError>() {
            Some(crate::game::GameError::UnsupportedBoardSize(20..)) => return Ok(None),
            _ => return Err(error),
        },
    };
    if game.board_size != importer::PROFESSIONAL_BOARD_SIZE {
        return Ok(None);
    }
    Ok(Some(canonical::canonical_hash(&game)?))
}

/// Each top-level tree is a record. A file that cannot be parsed counts
/// once as invalid because its record boundaries are unknown.
pub fn run(
    project: &Project,
    directory: &Path,
    progress: impl FnMut(&Summary),
    report: impl FnMut(Finding<'_>) -> Result<()>,
) -> Result<Summary> {
    run_with_inventory(project, directory, progress, report, |_| Ok(()))
}

#[derive(serde::Serialize)]
pub struct InventoryEntry<'a> {
    pub path: &'a str,
    pub record: usize,
    #[serde(serialize_with = "serialize_hash")]
    pub canonical_hash: [u8; 32],
}

fn serialize_hash<S: serde::Serializer>(hash: &[u8; 32], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&canonical::hash_hex(hash))
}

/// Stream every successfully hashed 19×19 occurrence before deduplication.
pub fn run_with_inventory(
    project: &Project,
    directory: &Path,
    mut progress: impl FnMut(&Summary),
    mut report: impl FnMut(Finding<'_>) -> Result<()>,
    mut inventory: impl FnMut(InventoryEntry<'_>) -> Result<()>,
) -> Result<Summary> {
    ensure!(
        directory.is_dir(),
        "Expected SGF directory {}",
        directory.display()
    );
    let target = identities(project).context("reading project game identities")?;
    let mut seen = HashSet::new();
    let mut summary = Summary::default();
    for entry in WalkDir::new(directory).sort_by_file_name() {
        let entry = entry?;
        let file = entry.path();
        if !entry.file_type().is_file() || !import_directory::is_sgf(file) {
            continue;
        }
        progress(&summary);
        summary.files += 1;
        let path = file.to_string_lossy();
        let collection = match fs::read(file)
            .map_err(anyhow::Error::from)
            .and_then(|bytes| Ok(parse_collection(&bytes)?))
        {
            Ok(collection) => collection,
            Err(error) => {
                summary.invalid += 1;
                report(Finding::Invalid {
                    path: &path,
                    record: None,
                    error: error.to_string(),
                })?;
                continue;
            }
        };
        for (index, tree) in collection.trees.into_iter().enumerate() {
            let record = index + 1;
            match identity(&Collection { trees: vec![tree] }) {
                Err(error) => {
                    summary.invalid += 1;
                    report(Finding::Invalid {
                        path: &path,
                        record: Some(record),
                        error: format!("{error:#}"),
                    })?;
                }
                Ok(None) => summary.other_sizes += 1,
                Ok(Some(hash)) => {
                    inventory(InventoryEntry {
                        path: &path,
                        record,
                        canonical_hash: hash,
                    })?;
                    summary.parsed_19 += 1;
                    let present = target.contains(&hash);
                    if seen.insert(hash) {
                        if present {
                            summary.present += 1;
                        } else {
                            summary.absent += 1;
                        }
                    }
                    if !present {
                        report(Finding::Absent {
                            path: &path,
                            record,
                            canonical_hash: canonical::hash_hex(&hash),
                        })?;
                    }
                }
            }
        }
    }
    Ok(summary)
}
