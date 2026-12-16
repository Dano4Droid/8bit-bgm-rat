//! One chat run's temporary directory: the addendum and the
//! materialized API CLI, created before any spawn work and removed
//! whole on drop. Ownership stays here so every exit path out of
//! `OmpRunner::start` — and the active run itself — cleans up through
//! this one guard; there is no per-file removal to forget.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::ui::api::API_CLI_SOURCE;

pub(super) static RUN_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Holding exactly `addendum.md` and `bgmrat_api.py` under a unique
/// `<system temp>/bgmrat-omp-run-<pid>-<sequence>-<nanos>/` path.
pub(super) struct RunDirectory {
    path: PathBuf,
}

impl RunDirectory {
    pub(super) fn create() -> Result<Self, String> {
        let sequence = RUN_COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "bgmrat-omp-run-{}-{sequence}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir(&path).map_err(|error| {
            format!(
                "could not create chat run directory {}: {error}",
                path.display()
            )
        })?;
        Ok(Self { path })
    }

    pub(super) fn addendum_path(&self) -> PathBuf {
        self.path.join("addendum.md")
    }

    pub(super) fn cli_path(&self) -> PathBuf {
        self.path.join("bgmrat_api.py")
    }
}

impl Drop for RunDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// Write the per-run addendum and the embedded CLI into the run
/// directory. A failure drops the directory guard, which cleans up.
pub(super) fn write_run_files(run_directory: &RunDirectory, addendum: &str) -> Result<(), String> {
    let addendum_path = run_directory.addendum_path();
    std::fs::write(&addendum_path, addendum).map_err(|error| {
        format!(
            "could not write chat addendum {}: {error}",
            addendum_path.display()
        )
    })?;
    let cli_path = run_directory.cli_path();
    std::fs::write(&cli_path, API_CLI_SOURCE).map_err(|error| {
        format!(
            "could not write chat API CLI {}: {error}",
            cli_path.display()
        )
    })?;
    Ok(())
}
