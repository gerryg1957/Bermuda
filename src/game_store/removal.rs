//! The catalogue commit is the point of no return. Record unfinished work in
//! that commit, then repeat it by canonical identity, never by reusable row ID.
use super::GameStore;
use crate::{canonical_hash, importer::move_file_path, personal_batch, read_move_file};
use anyhow::{Context, Result, ensure};
use rusqlite::{OptionalExtension, TransactionBehavior};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub enum RemovalOutcome {
    Complete,
    CleanupPending(anyhow::Error),
}

enum Target {
    Source(i64),
    Game(i64),
}

impl GameStore {
    /// Retain the canonical game and all its dependencies until the last source.
    pub fn remove_source(&mut self, source_id: i64) -> Result<RemovalOutcome> {
        self.remove_entry(Target::Source(source_id))
    }

    /// Explicit whole-game removal, including all source occurrences.
    pub fn remove(&mut self, game_id: i64) -> Result<RemovalOutcome> {
        self.remove_entry(Target::Game(game_id))
    }

    fn remove_entry(&mut self, target: Target) -> Result<RemovalOutcome> {
        self.recover_removals()
            .context("Previous removal still needs cleanup. New removal cancelled")?;
        self.commit_removal(target)?;
        Ok(match self.recover_removals() {
            Ok(()) => RemovalOutcome::Complete,
            Err(error) => RemovalOutcome::CleanupPending(error),
        })
    }

    fn commit_removal(&mut self, target: Target) -> Result<()> {
        self.connection.pragma_update(None, "synchronous", "FULL")?;
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let game_id = match target {
            Target::Source(id) => {
                let game_id: i64 = tx
                    .query_row("SELECT game_id FROM game_sources WHERE id=?1", [id], |r| {
                        r.get(0)
                    })
                    .optional()?
                    .with_context(|| format!("game source {id} does not exist"))?;
                ensure!(
                    tx.execute("DELETE FROM game_sources WHERE id=?1", [id])? == 1,
                    "game source {id} disappeared during removal"
                );
                if tx
                    .prepare("SELECT 1 FROM game_sources WHERE game_id=?1")?
                    .exists([game_id])?
                {
                    tx.commit()?;
                    return Ok(());
                }
                game_id
            }
            Target::Game(id) => {
                tx.execute("DELETE FROM game_sources WHERE game_id=?1", [id])?;
                id
            }
        };

        let (hash, stored): ([u8; 32], String) = tx
            .query_row(
                "SELECT canonical_hash, move_file FROM games WHERE id=?1",
                [game_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .with_context(|| format!("game {game_id} does not exist"))?;
        let path = managed_path(&self.database_root, &hash)?;
        ensure!(
            Path::new(&stored) == path.strip_prefix(&self.database_root)?,
            "Unexpected move path for game {game_id}"
        );
        ensure!(
            check_file(&path, &hash).context("Checking managed move file before removal")?,
            "Missing managed move file before removal: {}",
            path.display()
        );

        let queued = match &self.project {
            Some(project) => personal_batch::prune_game(project, &hash, false)
                .context("Checking paused queue before removal")?,
            None => false,
        };
        crate::ogs_import::preserve_downloads(&tx, game_id)?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS pending_game_removals (
            hash BLOB PRIMARY KEY NOT NULL, queued INTEGER NOT NULL)",
        )?;
        tx.execute(
            "INSERT INTO pending_game_removals(hash,queued) VALUES(?1,?2)",
            (&hash, queued),
        )?;
        ensure!(
            tx.execute("DELETE FROM games WHERE id=?1", [game_id])? == 1,
            "game {game_id} disappeared during removal"
        );
        tx.commit().context("Committing game removal")
    }

    /// Also called before exposing a paused queue. Hold the catalogue writer
    /// lock through unlink so a concurrent importer cannot reclaim this path.
    pub fn recover_removals(&mut self) -> Result<()> {
        if !self
            .connection
            .prepare(
                "SELECT 1 FROM sqlite_schema WHERE type='table' AND name='pending_game_removals'",
            )?
            .exists([])?
            || !self
                .connection
                .prepare("SELECT 1 FROM pending_game_removals")?
                .exists([])?
        {
            return Ok(());
        }
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut stmt = tx.prepare("SELECT hash,queued FROM pending_game_removals")?;
        let pending = stmt
            .query_map([], |r| Ok((r.get::<_, [u8; 32]>(0)?, r.get::<_, bool>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(stmt);
        for (hash, queued) in pending {
            if !tx
                .prepare("SELECT 1 FROM games WHERE canonical_hash=?1")?
                .exists([&hash])?
            {
                if queued {
                    let project = self
                        .project
                        .as_ref()
                        .context("Reopen the project to repair its paused queue")?;
                    personal_batch::prune_game(project, &hash, true)
                        .context("Paused queue update failed. Move file cleanup is waiting")?;
                }
                remove_file(&tx, &self.database_root, &hash)
                    .context("Paused queue checked. Managed move file cleanup is pending")?;
            }
            tx.execute("DELETE FROM pending_game_removals WHERE hash=?1", [&hash])?;
        }
        tx.commit()
            .context("Recording completion of removal cleanup")
    }
}

fn remove_file(tx: &rusqlite::Transaction<'_>, root: &Path, hash: &[u8; 32]) -> Result<()> {
    let path = managed_path(root, hash)?;
    let relative = path.strip_prefix(root)?;
    ensure!(
        !tx.prepare("SELECT 1 FROM games WHERE move_file=?1")?
            .exists([relative.to_string_lossy().as_ref()])?,
        "Another game references {}",
        path.display()
    );
    if check_file(&path, hash)? {
        fs::remove_file(&path).with_context(|| format!("Could not remove {}", path.display()))?;
    }
    // Retry the directory sync even after interruption between unlink and sync.
    #[cfg(target_os = "linux")]
    if let Some(parent) = path.parent().filter(|p| p.is_dir()) {
        fs::File::open(parent)?
            .sync_all()
            .context("Syncing move directory")?;
    }
    Ok(())
}

// Never store an arbitrary path as deferred authority to delete a file.
fn managed_path(root: &Path, hash: &[u8; 32]) -> Result<PathBuf> {
    let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    let mut path = root.to_owned();
    for part in move_file_path(&hex).iter() {
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(meta) => ensure!(
                !meta.is_symlink(),
                "Unexpected symlink at {}",
                path.display()
            ),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(path)
}

fn check_file(path: &Path, hash: &[u8; 32]) -> Result<bool> {
    if !path.try_exists()? {
        return Ok(false);
    }
    ensure!(
        path.is_file()
            && canonical_hash(
                &read_move_file(path).with_context(|| format!("Reading {}", path.display()))?
            )? == *hash,
        "Unexpected move file at {}",
        path.display()
    );
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AnalysisRequest, analysis_position_from_states,
        game_analysis::{GameAnalysis, Provenance, prepare_with_provenance},
        importer::ImportOutcome,
        personal_batch::Batch,
        project::Project,
        project_manager::ProjectManager,
    };
    use rusqlite::Connection;

    const SGF: &str = "(;SZ[19]PB[A]PW[B];B[aa];W[bb])";

    struct Fixture {
        temp: tempfile::TempDir,
        project: Project,
        source: i64,
        moves: PathBuf,
        other: PathBuf,
        queue: Connection,
    }

    impl Fixture {
        fn new() -> Result<Self> {
            let temp = tempfile::tempdir()?;
            let project = ProjectManager::new().create("Test", temp.path().join("project"))?;
            let mut importer = project.importer()?;
            let mut add = |name: &str, sgf: &str| -> Result<_> {
                let path = temp.path().join(name);
                fs::write(&path, sgf)?;
                let ImportOutcome::Imported { game_id, move_file } =
                    importer.import_file("Test", "1", &path)?
                else {
                    anyhow::bail!("expected import")
                };
                let states = project.game_store()?.positions(game_id)?;
                let p = analysis_position_from_states(&states, states.len() - 1)?;
                let request = AnalysisRequest {
                    id: String::new(),
                    board_size: p.board_size,
                    rules: "japanese".into(),
                    komi: 6.5,
                    initial_stones: p.initial_stones,
                    initial_player: p.initial_player,
                    moves: p.moves,
                    max_visits: 10,
                };
                let job: GameAnalysis =
                    prepare_with_provenance(request, name.into(), Provenance::default())?;
                Ok((move_file, job))
            };
            let (moves, first) = add("original.sgf", SGF)?;
            let (other, second) = add("study.sgf", "(;SZ[19]C[keep];B[dd])")?;
            let source = project.game_store()?.connection.query_row(
                "SELECT min(id) FROM game_sources",
                [],
                |r| r.get(0),
            )?;
            personal_batch::clear(&project)?;
            let queue =
                Connection::open(project.cache_path().join("personal-analysis-queue.sqlite3"))?;
            queue.execute(
                "INSERT INTO queue VALUES(1,?1)",
                [serde_json::to_string(&Batch {
                    jobs: vec![first, second],
                    completed: 1,
                })?],
            )?;
            Ok(Self {
                temp,
                project,
                source,
                moves,
                other,
                queue,
            })
        }

        fn manifest(&self) -> Result<String> {
            Ok(self
                .queue
                .query_row("SELECT manifest FROM queue", [], |r| r.get(0))?)
        }

        fn verify_recovered(&self) -> Result<()> {
            let project = ProjectManager::new().open(self.project.root())?;
            let saved = personal_batch::load(&project)?.context("surviving queue")?;
            assert_eq!(saved.completed, 0);
            assert_eq!(saved.jobs.len(), 1);
            assert_eq!(saved.jobs[0].title, "study.sgf");
            let mut store = project.game_store()?;
            store.recover_removals()?;
            assert!(
                !store
                    .connection
                    .prepare("SELECT 1 FROM pending_game_removals")?
                    .exists([])?
            );
            assert!(store.game_id_for_source(self.source).is_err());
            assert_eq!(store.game_ids()?.len(), 1);
            assert!(!self.moves.exists());
            assert_eq!(
                fs::read_to_string(self.temp.path().join("original.sgf"))?,
                SGF
            );
            assert_eq!(
                fs::read_to_string(self.temp.path().join("study.sgf"))?,
                "(;SZ[19]C[keep];B[dd])"
            );
            Ok(())
        }
    }

    #[test]
    fn malformed_queue_and_catalogue_abort_leave_the_source_intact() -> Result<()> {
        let f = Fixture::new()?;
        let mut store = f.project.game_store()?;
        let original = f.manifest()?;
        f.queue.execute("UPDATE queue SET manifest='broken'", [])?;
        assert!(
            store
                .remove_source(f.source)
                .unwrap_err()
                .to_string()
                .contains("paused queue")
        );
        assert_eq!(f.manifest()?, "broken");
        f.queue
            .execute("UPDATE queue SET manifest=?1", [&original])?;
        store.connection.execute_batch(
            "CREATE TRIGGER stop BEFORE DELETE ON games
            BEGIN SELECT RAISE(ABORT, 'simulated catalogue failure'); END;",
        )?;
        assert!(store.remove_source(f.source).is_err());
        assert_eq!(f.manifest()?, original);
        store.load(store.game_id_for_source(f.source)?)?;
        assert!(f.moves.exists());
        Ok(())
    }

    #[test]
    fn committed_removal_reports_queue_failure_and_blocks_stale_resume() -> Result<()> {
        let f = Fixture::new()?;
        let original = f.manifest()?;
        f.queue.execute_batch(
            "CREATE TRIGGER stop BEFORE UPDATE ON queue
            BEGIN SELECT RAISE(ABORT, 'simulated queue failure'); END;",
        )?;
        let result = crate::personal_game_removal::remove(&f.project, f.source)?;
        let RemovalOutcome::CleanupPending(error) = result else {
            panic!("expected partial success")
        };
        assert!(format!("{error:#}").contains("simulated queue failure"));
        assert_eq!(f.project.game_store()?.game_ids()?.len(), 1);
        assert!(personal_batch::load(&f.project).is_err());
        assert_eq!(f.manifest()?, original);
        assert!(f.moves.exists());
        f.queue.execute_batch("DROP TRIGGER stop")?;
        f.verify_recovered()
    }

    #[test]
    fn restart_after_catalogue_commit_ignores_unrelated_broken_moves() -> Result<()> {
        let f = Fixture::new()?;
        fs::write(&f.other, b"damaged unrelated move file")?;
        f.project
            .game_store()?
            .commit_removal(Target::Source(f.source))?;
        assert!(f.moves.exists());
        f.verify_recovered()
    }

    #[test]
    fn interrupted_file_cleanup_is_repeatable_and_refuses_a_replacement() -> Result<()> {
        let f = Fixture::new()?;
        let mut store = f.project.game_store()?;
        store.commit_removal(Target::Source(f.source))?;
        let saved = fs::read(&f.moves)?;
        fs::copy(&f.other, &f.moves)?;
        assert!(store.recover_removals().is_err());
        assert_eq!(fs::read(&f.moves)?, fs::read(&f.other)?);
        let pruned = f.manifest()?;
        assert_eq!(serde_json::from_str::<Batch>(&pruned)?.jobs.len(), 1);
        fs::write(&f.moves, saved)?;
        store.connection.execute_batch(
            "CREATE TEMP TRIGGER stop BEFORE DELETE ON pending_game_removals
            BEGIN SELECT RAISE(ABORT, 'interrupted after unlink'); END;",
        )?;
        assert!(store.recover_removals().is_err());
        assert!(!f.moves.exists());
        drop(store);
        f.verify_recovered()?;
        assert_eq!(f.manifest()?, pruned);
        Ok(())
    }

    #[test]
    fn only_pending_job_is_cleared_even_through_database_entry_point() -> Result<()> {
        let f = Fixture::new()?;
        let mut batch: Batch = serde_json::from_str(&f.manifest()?)?;
        batch.completed = 0;
        batch.jobs.truncate(1);
        f.queue.execute(
            "UPDATE queue SET manifest=?1",
            [serde_json::to_string(&batch)?],
        )?;
        let mut store = GameStore::open(&f.project.database_root())?;
        assert!(matches!(
            store.remove_source(f.source)?,
            RemovalOutcome::Complete
        ));
        assert!(personal_batch::load(&f.project)?.is_none());
        assert!(!f.moves.exists());
        Ok(())
    }

    #[test]
    fn missing_file_before_commit_preserves_entry_and_queue() -> Result<()> {
        let f = Fixture::new()?;
        let original = f.manifest()?;
        let mut store = f.project.game_store()?;
        let id = store.game_id_for_source(f.source)?;
        fs::remove_file(&f.moves)?;
        assert!(store.remove_source(f.source).is_err());
        assert_eq!(store.game_id_for_source(f.source)?, id);
        assert_eq!(f.manifest()?, original);
        Ok(())
    }

    #[test]
    fn stored_path_cannot_authorise_removing_a_source_sgf() -> Result<()> {
        let f = Fixture::new()?;
        let mut store = f.project.game_store()?;
        let path = f.temp.path().join("original.sgf");
        let id = store.game_id_for_source(f.source)?;
        store.connection.execute(
            "UPDATE games SET move_file=?1 WHERE id=?2",
            (path.to_string_lossy().as_ref(), id),
        )?;
        assert!(store.remove_source(f.source).is_err());
        assert_eq!(fs::read_to_string(path)?, SGF);
        assert_eq!(store.game_id_for_source(f.source)?, id);
        assert!(f.moves.exists());
        Ok(())
    }

    #[test]
    fn remaining_occurrence_and_reimport_protect_file_and_paused_job() -> Result<()> {
        let f = Fixture::new()?;
        let original = f.manifest()?;
        let path = f.temp.path().join("original.sgf");
        f.project.importer()?.import_file("Other", "1", &path)?;
        let mut store = f.project.game_store()?;
        let game = store.game_id_for_source(f.source)?;
        store.remove_source(f.source)?;
        store.load(game)?;
        assert_eq!(f.manifest()?, original);
        let last = store.connection.query_row(
            "SELECT id FROM game_sources WHERE game_id=?1",
            [game],
            |r| r.get(0),
        )?;
        store.commit_removal(Target::Source(last))?;
        let ImportOutcome::Imported { game_id, .. } =
            f.project.importer()?.import_file("Test", "1", &path)?
        else {
            panic!("expected reimport")
        };
        assert_ne!(game_id, game);
        store.recover_removals()?;
        store.load(game_id)?;
        assert_eq!(f.manifest()?, original);
        Ok(())
    }
}
