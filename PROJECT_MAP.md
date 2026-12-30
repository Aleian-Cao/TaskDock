# TaskDock — Project Map, Progress & Development History (`PROJECT_MAP.md`)

> **Purpose:** Single Source of Truth for the Owner and any new `AI-master` session resuming product development on **TaskDock** (`Public Hub`). Read this file first before touching code.
>
> **Last updated:** `2026-12-30` (`v0.2.0`)

---

## 1. Current Snapshot

| Item | Verified State `[measured]` |
|---|---|
| **Overall status** | **`Released v0.2.0`** — Smart Work Queue (`focus_date` + 7-day lookahead), full VI/EN i18n, Light/Dark/INS Mode, offline Vietnamese Seasonal UI, and fail-closed multi-device GitHub sync (`TD1:...` + 1-click Clone) |
| **Product repo (Public Hub)** | `https://github.com/Aleian-Cao/TaskDock` · release tag `v0.2.0` · active dev branch `feat/v0.3-dev` |
| **Latest release artifacts** | GitHub Release `v0.2.0`: `TaskDock_0.2.0_x64-setup.exe` (per-user NSIS), `TaskDock-v0.2.0-win-x64-portable.zip` (Portable), `SHA256SUMS.txt` |
| **Automated verification** | `cargo test -p taskdock-core -p taskdock-cli`: `8/8` unit + `5/5` integration PASS · `web/scripts/check-contracts.mjs`: `273/273` VI↔EN keys, `54/54` WCAG 2.2 AA PASS · `web/scripts/verify-seasonal.mjs`: `9,131/9,131` days (2026–2050) `0` drift |
| **Seat boundary** | This repository is strictly **Seat 1 (Product Development Master)**. Personal todos, schedules, and private data live in the user's separate Private Hub repository (never inside this repo). |

---

## 2. Cold-Start Checklist (Start Clean Without Drift)

1. **Run Master Guard preflight first:**
   ```powershell
   python -I -X utf8 .githooks/master_guard_fallback.py preflight --repo .
   ```
   (Or run the central `master_guard.py preflight --repo .` when `AEOS_HUB_ROOT` is configured.)
2. **Read 3 files in order:**
   - `PROJECT_MAP.md` (this file)
   - `.agent/sessions/AI-master-state.md` (current seat pointer, `<= 40` lines)
   - Latest daily log in `.agent/logs/` — currently `.agent/logs/2026-12-30.md`
3. **Run fast baseline checks before editing:**
   ```powershell
   $env:CARGO_HTTP_MULTIPLEXING='false'
   cargo test -p taskdock-core -p taskdock-cli
   npm --prefix web run typecheck && npm --prefix web test
   ```
4. **Invariants (NEVER break):**
   - **Public Hub hygiene:** zero secrets, zero credentials, zero private/personal task data or machine-specific absolute paths in tracked files.
   - **Zero-LLM scheduler guardrail:** `G2` jobs cannot `auto_run`; scheduled background scripts never call remote LLMs silently.
   - **State-separated counts:** `focused_today` and `due_soon_7d` never inflate `overdue` or `due_today`; `due_date` stays immutable when pinning a task to focus today.
   - **Protected `main` (M20):** develop on `feat/*` branches; every commit carries a 5-field `Work` entry in `.agent/logs/` and passes `.githooks/pre-commit`.

---

## 3. Development Timeline

| Date | Release / Milestone | Highlights |
|---|---|---|
| **2026-12-29** | **v0.1.0 Foundation** | Pure-Rust Tauri v2 desktop app (`Pill` 360×44 `WS_EX_NOACTIVATE` + `400ms` Z-order watchdog + fullscreen auto-hide, `Popover`, `Main`), SQLite WAL, `taskdock-cli`, timezone-safe `Asia/Ho_Chi_Minh` scheduler, fail-closed 2-Hub Git sync. |
| **2026-12-30** | **High-Density UI + INS Mode + Seasonal UI** | High-density hairline redesign (`anti-ai-ui` & `information-density`), 100% VI/EN i18n, official `INS Mode` (`#062C80` chrome, `#F3F6FA` workspace, `#2563EB` CTA), 100% offline Vietnamese lunar/solar Seasonal UI (9 occasions, `27/7` Memorial `2px` lotus, `9,131/9,131` golden days verified). |
| **2026-12-30** | **v0.2.0 Release** | Smart Work Queue (`focus_date` persisting across midnight + 7-day & High-priority lookahead + honest Pill amber/blue/green dot), first-push `-u origin` Git fix, 10-min background auto-pull, Sync Status Toast, non-secret `TD1:...` Join Code + 1-click Clone with interactive GCM login, per-user NSIS installer + Portable ZIP + `SHA256SUMS.txt` published on GitHub Releases. |
| **2026-12-30** | **Master Guard Governance (M21/M23)** | Added 4-file AI-master governance (`PROJECT_MAP.md`, `AGENTS.md`, `.agent/sessions/AI-master-state.md`, `.agent/logs/`), dual pre-commit hook (Public leak gate + Master Guard M23), and clean Seat 1 vs Seat 2 separation. |

---

## 4. Source Architecture Map

| Directory / File | Responsibility |
|---|---|
| `Cargo.toml` | Rust workspace root (`v0.2.0`) uniting core library, CLI, and Tauri desktop shell. |
| `crates/taskdock-core/` (`src/models.rs`, `src/db.rs`, `src/mirror.rs`, `src/scheduler.rs`, `src/runner.rs`, `src/config.rs`, `src/sync/git_sync.rs`, `src/sync/secret_scan.rs`) | SQLite WAL schema & idempotent migrations (`focus_date`), strict counts, LF atomic mirrors, DST-safe scheduler, Zero-LLM process runner, `TD1:...` join-code codec, fail-closed Git sync & clone, diagnostics, and 13 Rust unit/integration tests (`tests/integration_tests.rs`). |
| `crates/taskdock-cli/` (`src/main.rs`) | Headless CLI (`list`, `add`, `done`, `clusters`, `jobs`, `run`, `sync`) for external scripts and Seat 2 personal task operations via SQLite WAL. |
| `src-tauri/` (`src/lib.rs`, `src/win32_dock.rs`, `src/toast.rs`, `tauri.conf.json`) | Windows 11 taskbar docking (`Shell_TrayWnd`), tray icon, global shortcut, 10-min background pull & 120s debounced push, and Tauri IPC commands. |
| `web/` (`package.json`, `tailwind.config.js`, `src/lib/host.ts`, `src/lib/theme.ts`, `src/lib/seasonal.ts`, `src/lib/format.ts`, `src/components/PillApp.tsx`, `src/components/PopoverApp.tsx`, `src/components/MainApp.tsx`, `src/components/tabs/TodosTab.tsx`, `src/components/tabs/JobsTab.tsx`, `src/components/tabs/AuditTab.tsx`, `src/components/tabs/SettingsTab.tsx`, `src/i18n/vi.ts`, `src/i18n/en.ts`) | React 18 + TypeScript + Tailwind 3 UI for all 3 windows, isolated Tauri IPC in `web/src/lib/host.ts`, full VI/EN dictionaries, theme tokens, and offline Vietnamese seasonal engine. |
| `web/scripts/` (`check-contracts.mjs`, `verify-seasonal.mjs`) | Automated contract checks (VI/EN parity, WCAG 2.2 AA contrast, zero hardcoded UI labels, zero `@tauri-apps/*` leaks) and 25-year golden seasonal calendar verification. |
| `tools/` (`build_release.ps1`, `installer.nsi`, `README_INSTALL.txt`) | Automated v0.2.0 release pipeline generating per-user NSIS setup, Portable ZIP, and `SHA256SUMS.txt`. |
| `.githooks/` (`pre-commit`, `pre_commit.py`, `master_guard_fallback.py`) | Dual fail-closed pre-commit gate: Public secret/local-term blocker + Master Guard M23 enforcer. |

---

## 5. Active Documentation & Contracts

- `README.md` — Public overview, feature summary, build steps, and `taskdock-cli` usage.
- `AGENTS.md` — Seat 1 (`AI-master`) rules, boundaries, and commit discipline for this repository.
- `docs/ARCHITECTURE.md` — 3-surface architecture, SQLite WAL + 2-Hub design, and security invariants.
- `docs/GITHUB_SYNC_GUIDE.md` — Bilingual VI/EN guide for multi-device GitHub Private Repo sync (`TD1:...`, 1-click Clone, `local-vars.json`, `allowed_hosts`, conflict recovery).
- `docs/PRIVATE_HUB_SETUP.md` — Quick Private Hub reference linking to `docs/GITHUB_SYNC_GUIDE.md`.
- `.agent/master-guard.json` — Master Guard M23 configuration (`drift_max_commits: 3`, `state_max_lines: 40`).

---

## 6. Open Backlog & Next Milestones (`v0.3.0` Candidates)

1. **CLI `focus` / `unfocus` & `defer` subcommands** in `crates/taskdock-cli/src/main.rs` so external task-management seats can pin/unpin `focus_date` and reschedule `due_date` directly via `taskdock-cli`.
2. **In-app Release Update Checker (opt-in)** querying GitHub Releases API for newer `TaskDock` tags without auto-downloading executables silently.
3. **Live multi-machine soak verification** on Machine 2 (`personal-pc`) using the `TD1:...` Join Code and 1-click Clone & Connect flow.
4. **Optional code-signing / Winget manifest** if distributing beyond personal workstations.

---

## 7. Root Markdown Index (Root Hygiene M23)

All tracked `.md` files at the repository root belong to the Master Guard allowlist:
- `README.md` — Active public entry document.
- `PROJECT_MAP.md` — Active Single Source of Truth map (this file).
- `AGENTS.md` — Active Seat 1 (`AI-master`) governance rules.
