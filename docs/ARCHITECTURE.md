# TaskDock Architecture

## 2-Hub Separation & Local-Only Mode

1. **Public Hub (`TaskDock`):** Contains only generic application source code, demo presets (`presets.rs`), OpenAI-compatible Local AI client, Localhost Agent API, and pre-commit guards blocking secrets or private identifiers.
2. **Local-Only Mode (Default for Single-PC Users):** Runs 100% locally on SQLite WAL (`%LOCALAPPDATA%\TaskDock\taskdock.db`) + optional self-hosted Local AI without requiring a GitHub account.
3. **Private Hub (Optional Separate Git Repo for Multi-PC Sync):** Stores real clusters, recurring schedules, append-only monthly history (`history/YYYY-MM.jsonl`), and read-only Markdown views (`TODO_LIVE.md`, `SCHEDULE_LIVE.md`). Machine-specific paths live inside gitignored `local-vars.json`. AI API keys are **never** stored in the Private Hub — they remain per-user encrypted via Windows DPAPI at `%LOCALAPPDATA%\TaskDock\ai-secret.dpapi`.

## Core Crates & Frontend

- `crates/taskdock-core`:
  - `db.rs`: SQLite WAL storage, state-separated counts (`overdue`, `due_today`, `focused_today`, `due_soon_7d`), real Undo snapshot table, LWW merge helpers with delete tombstones.
  - `config.rs`: `app-config.json` persistence, `local-vars.json` loading, sidecar `ai-profile.json` auto-discovery (strictly stripping any accidental keys/auth headers), and `%LOCALAPPDATA%\TaskDock\local-api.json` discovery path.
  - `dpapi.rs`: Pure Win32 FFI (`crypt32.dll` `CryptProtectData` / `CryptUnprotectData` with `CRYPTPROTECT_UI_FORBIDDEN`) storing the user's AI API key encrypted at `%LOCALAPPDATA%\TaskDock\ai-secret.dpapi`.
  - `ai_intake.rs`: Generic OpenAI-compatible `/v1` client (LAN-first `2.5s` connect → WAN fallback, multimodal `image_url` Vision support, `json_object` extraction with duplicate detection), public-cloud AI blocklist (`private_ai_only` default ON), and client-side `[REDACTED_SECRET]` scrubber.
  - `local_api.rs`: Pure-Rust HTTP/1.1 REST JSON server bound strictly to `127.0.0.1:<port>`, constant-time Bearer token auth, zero CORS headers, hard-blocked `DELETE` and `/run`, body caps, and live mutation callback for `< 50ms` UI refresh + Undo.
  - `scheduler.rs`: `chrono-tz` scheduling, dual-timezone formatting, missed-run detection capped to a 7-day lookback window, strict `G2 => !auto_run` invariant.
  - `runner.rs`: Zero-LLM subprocess runner (`CREATE_NO_WINDOW`), strict `${VAR}` resolution from `local-vars.json`, streaming stdout/stderr, timeout guard, and process-tree termination on cancel.
  - `mirror.rs`: Atomic LF-normalized JSON/JSONL/Markdown exporter and LWW importer.
  - `sync/`: `SyncProvider` trait (`GitSyncProvider` with fail-closed `TD1:...` pairing and 1-click Clone) + `secret_scan.rs`.
- `crates/taskdock-cli`: Headless CLI sharing `taskdock-core` directly over SQLite WAL (`list`, `add`, `done`, `focus`, `unfocus`, `defer`, `intake`, `api-info`, `clusters`, `jobs`, `run`, `sync`).
- `src-tauri`: Thin desktop shell (`win32_dock.rs` for `Shell_TrayWnd` docking, `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW`, `400ms` Z-order watchdog, fullscreen detection via `SHQueryUserNotificationState` + foreground bounds, background sync/scheduler, Local Agent API lifecycle, and Tauri IPC).
- `web`: React 18 + TypeScript + Tailwind CSS 3 (`src/lib/host.ts` is the only file allowed to import `@tauri-apps/*`; includes client-side `imageResize.ts` Canvas resizer and G2 `SmartIntakeModal.tsx`).
