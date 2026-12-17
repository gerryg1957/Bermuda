//! Publication of Study Library SGFs. Failure before publication leaves the
//! editor free to roll back its edit. After publication it must keep the edit.
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
};
use tempfile::NamedTempFile;

/// Fingerprint the exact bytes read, including SGF formatting and encoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Revision([u8; 32]);

impl Revision {
    pub fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }
}

pub struct Published {
    pub revision: Revision,
    pub sync_warning: Option<io::Error>,
}

/// A missing revision means create only, never replace an unexpected file.
pub fn save(path: &Path, expected: Option<Revision>, sgf: &[u8]) -> Result<Published> {
    let sync_warning = publish(path, expected, |file| file.write_all(sgf))?;
    Ok(Published {
        revision: Revision::of(sgf),
        sync_warning,
    })
}

fn publish(
    path: &Path,
    expected: Option<Revision>,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> Result<Option<io::Error>> {
    let parent = path.parent().context("Missing study directory")?;
    let mut temp = NamedTempFile::new_in(parent).context("Creating temporary study file")?;
    write(temp.as_file_mut()).context("Writing study")?;
    temp.flush().context("Flushing study")?;
    temp.as_file()
        .sync_all()
        .context("Synchronising study contents")?;

    // Serialize cooperating Linux writers across the check and rename, even
    // though replacing a file changes its inode. Never wait on the UI thread.
    #[cfg(target_os = "linux")]
    let directory = File::open(parent).context("Opening study directory")?;
    #[cfg(target_os = "linux")]
    directory
        .try_lock()
        .context("Cannot lock study directory. Please retry")?;

    let published = if let Some(revision) = expected {
        let metadata = fs::symlink_metadata(path)
            .context("Cannot check the saved study. It may have been moved or deleted")?;
        ensure!(metadata.is_file(), "The study is no longer a regular file");
        ensure!(!metadata.permissions().readonly(), "The study is read-only");

        let mut options = File::options();
        options.read(true).write(true);
        // Deny other writers while checking. Allow our own atomic replacement.
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            const FILE_SHARE_READ: u32 = 1;
            const FILE_SHARE_DELETE: u32 = 4;
            options.share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE);
        }
        let mut current = options
            .open(path)
            .context("Opening saved study for comparison")?;
        let mut bytes = Vec::new();
        current
            .read_to_end(&mut bytes)
            .context("Checking saved study contents")?;
        ensure!(
            revision == Revision::of(&bytes),
            "The saved study changed outside this editor. Reopen it before editing"
        );
        // Same-directory rename (MoveFileExW with REPLACE_EXISTING on Windows).
        // Never delete the old file first or fall back to truncating it.
        temp.persist(path).context("Replacing saved study")?
    } else {
        temp.persist_noclobber(path).context("Creating new study")?
    };

    // A sync error here cannot undo the rename. Report it separately so that
    // the in-memory revision and undo stack follow the published contents.
    #[cfg(target_os = "linux")]
    {
        drop(published);
        Ok(directory.sync_all().err())
    }
    #[cfg(not(target_os = "linux"))]
    {
        // Windows has no portable directory fsync. Flush the published handle.
        Ok(published.sync_all().err())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    const ORIGINAL: &[u8] = b"(;SZ[19];B[dd]C[original])";
    const EDITED: &[u8] = b"(;SZ[19];B[dd]C[edited](;W[pp])(;W[qq]))";

    fn only_study(path: &Path, expected: &[u8]) {
        assert_eq!(fs::read(path).unwrap(), expected);
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn old_study_stays_visible_until_complete_replacement() -> Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("Go study.sgf");
        let first = save(&path, None, ORIGINAL)?;
        assert!(first.sync_warning.is_none());
        let warning = publish(&path, Some(first.revision), |file| {
            file.write_all(&EDITED[..10])?;
            assert_eq!(fs::read(&path)?, ORIGINAL);
            assert_eq!(fs::read_dir(dir.path())?.count(), 2);
            file.write_all(&EDITED[10..])
        })?;
        assert!(warning.is_none());
        only_study(&path, EDITED);
        Ok(())
    }

    #[test]
    fn partial_write_failure_preserves_original_and_removes_temporary_file() -> Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("saved.sgf");
        fs::write(&path, ORIGINAL)?;
        let error = publish(&path, Some(Revision::of(ORIGINAL)), |file| {
            file.write_all(&EDITED[..10])?;
            Err(io::Error::other("simulated failure after partial write"))
        })
        .unwrap_err();
        assert!(format!("{error:#}").contains("simulated failure"));
        only_study(&path, ORIGINAL);
        Ok(())
    }

    #[test]
    fn new_file_collision_stale_writer_and_external_deletion_are_safe() -> Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("saved.sgf");
        let first = save(&path, None, ORIGINAL)?;
        assert!(save(&path, None, EDITED).is_err());
        only_study(&path, ORIGINAL);
        let second = save(&path, Some(first.revision), EDITED)?;
        assert_eq!(second.revision, Revision::of(EDITED));
        assert!(save(&path, Some(first.revision), ORIGINAL).is_err());
        only_study(&path, EDITED);
        fs::remove_file(&path)?;
        assert!(save(&path, Some(second.revision), ORIGINAL).is_err());
        assert_eq!(fs::read_dir(dir.path())?.count(), 0);
        Ok(())
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn busy_library_rejects_write_without_damaging_study() -> Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("saved.sgf");
        fs::write(&path, ORIGINAL)?;
        let lock = File::open(dir.path())?;
        lock.try_lock()?;
        assert!(save(&path, Some(Revision::of(ORIGINAL)), EDITED).is_err());
        only_study(&path, ORIGINAL);
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn sharing_violation_keeps_previous_study() -> Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempdir()?;
        let path = dir.path().join("saved.sgf");
        fs::write(&path, ORIGINAL)?;
        // Permit comparison but deny deletion/rename.
        let _reader = File::options().read(true).share_mode(3).open(&path)?;
        assert!(save(&path, Some(Revision::of(ORIGINAL)), EDITED).is_err());
        only_study(&path, ORIGINAL);
        Ok(())
    }
}
