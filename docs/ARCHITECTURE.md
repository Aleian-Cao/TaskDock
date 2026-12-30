# TaskDock Architecture

## 2-Hub Separation

1. **Public Hub (`TaskDock`):** Contains only application source code, generic demo presets (`presets.rs`), and pre-commit guards blocking secrets or private identifiers.
2. **Private Hub (separate Git repo, configured in Settings):** Stores your real clusters, recurring schedules, append-only monthly history (`history/YYYY-MM.jsonl`), and read-only Markdown views (`TODO_LIVE.md`, `SCHEDULE_LIVE.md`). Machine-specific paths live inside gitignored `local-vars.json`.

## Core Crates

- `crates/taskdock-core`:
  - `db.rs`: SQLite WAL storage, state-separated counts, real Undo snapshot table, LWW merge helpers with delete tombstones.
  - `scheduler.rs`: `chrono-tz` scheduling, dual-timezone formatting, missed-run detection capped to a 7-day lookback window, strict `G2 => !auto_run` invariant.
  - `runner.rs`: Zero-LLM subprocess runner (`CREATE_NO_WINDOW`), strict `${VAR}` resolution from `local-vars.json`, streaming stdout/stderr, timeout guard, and process-tree termination on cancel.
  - `mirror.rs`: Atomic LF-normalized JSON/JSONL/Markdown exporter and LWW importer.
  - `sync/`: `SyncProvider` trait (`GitSyncProvider` in v1; ready for `GitHubIssuesProvider` in v2) + `secret_scan.rs`.
- `crates/taskdock-cli`: Thin CLI sharing `taskdock-core` directly over SQLite WAL.
- `src-tauri`: Thin desktop shell (`win32_dock.rs` for `Shell_TrayWnd` docking, `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW`, `400ms` Z-order watchdog, fullscreen detection via `SHQueryUserNotificationState` + foreground bounds).
- `web`: React 18 + TypeScript + Tailwind CSS 3 (`src/lib/host.ts` is the only file allowed to import `@tauri-apps/*`).

