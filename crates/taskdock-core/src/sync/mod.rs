pub mod git_sync;
pub mod secret_scan;

use crate::db::Database;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SyncStatusCode {
    Synced,
    NoChanges,
    LocalOnlyNoRemote,
    SkippedUserStaged,
    BlockedSecret,
    BlockedHook,
    BlockedConflict,
    GitError,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncReport {
    pub provider: String,
    pub status: SyncStatusCode,
    pub message_vi: String,
    pub message_en: String,
    pub detail: String,
    pub files_committed: usize,
    pub imported_clusters: usize,
    pub imported_todos: usize,
    pub imported_jobs: usize,
    pub imported_runs: usize,
    pub timestamp_utc: String,
}

/// Extensible sync contract: `GitSyncProvider` implements v1; `GitHubIssuesProvider` can plug in at v2.
pub trait SyncProvider {
    fn provider_name(&self) -> &'static str;
    fn sync_now(&self, db: &Database, data_dir: &Path, host_name: &str) -> SyncReport;
    fn pull_and_import(&self, db: &Database, data_dir: &Path) -> SyncReport;
}

