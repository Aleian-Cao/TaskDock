# TaskDock

A lightweight Windows 11 taskbar-pinned work queue, todo manager, and **Zero-LLM** recurring automation runner built with **Tauri v2 (pure Rust)** + **React 18 / Tailwind CSS 3**.

## What's New in v0.2.0

- **Smart Work Queue (`focus_date` + 7-Day Lookahead):** Separates real deadlines (`due_date`) from today's active work focus (`focus_date`). Upcoming tasks within **7 days** or marked **High priority** surface automatically across the Pill, Popover, and Todos tab with live countdowns (`2d left` / `Còn 2n`), an amber indicator when `<= 2 days` remain, and 1-click **Focus today** (`Làm hôm nay`) / **Unpin** (`Bỏ ghim`) with full Undo — keeping overdue/today counters 100% honest and showing green *All clear* only when zero open tasks remain.
- **Multi-Device GitHub Sync (`TD1:...` Join Code):** Pair a second PC in one click using a non-secret `TD1:...` Join Code (encodes only repo URL + branch, strictly rejects embedded credentials), interactive Windows Git Credential Manager sign-in, a **3-Step Sync Readiness Strip**, live **Sync Status Toast**, automatic **10-minute background pull** + **120-second debounced push**, and first-push `-u origin <branch>` handling.
- **Full VI/EN i18n, Dark / Light / INS Mode & Offline Seasonal UI:** 100% Vietnamese & English UI parity, three WCAG 2.2 AA themes (**Dark**, **Light**, and high-contrast navy **INS Mode**), plus an offline Vietnamese solar/lunar seasonal indicator (2025–2050, zero network calls).
- **Windows Release Packaging:** Per-user NSIS installer (`TaskDock_0.2.0_x64-setup.exe`, zero UAC admin prompt), Portable ZIP (`TaskDock-v0.2.0-win-x64-portable.zip`), and `SHA256SUMS.txt` generated via `tools/build_release.ps1`.

## Core Features

- **Pinned Bottom-Left Taskbar Pill:** Sits neatly inside the Windows 11 taskbar (`tb_h - 4px`) with `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` so it never steals focus, a `400ms` Z-order watchdog, and automatic hiding during fullscreen apps (PowerPoint, RDP, video).
- **3-Surface UI:** Taskbar Pill → Quick Popover (`Ctrl+Alt+T`) → Full Manager Window (Project Clusters, Smart Work Queue, Recurring Schedules, Activity Log, Settings & 2-Hub Sync).
- **Zero-LLM Safety Guardrail:** Scheduled background runs only execute deterministic local scripts (`G1`). AI-assisted workflows or external reports stay reminder-only (`G2`) with 1-click Copy Prompt & Open Folder actions so background automation never burns LLM quotas.
- **Timezone-Safe Dual-Clock Scheduler:** Anchored to a fixed timezone (`Asia/Ho_Chi_Minh`, UTC+7) displayed alongside your local OS timezone (handles DST shifts automatically). Missed slots during sleep/shutdown are flagged as `MISSED` with 1-click catch-up instead of flooding scripts simultaneously.
- **Hybrid Storage & Fail-Closed 2-Hub Git Sync:**
  - Local **SQLite WAL** cache for instant, lock-free reads/writes from both the UI and `taskdock-cli`.
  - One-way atomic LF mirrors (`clusters/*.json`, `jobs/*.json`, `history/YYYY-MM.jsonl`, `TODO_LIVE.md`, `SCHEDULE_LIVE.md`) in your separate **Private GitHub Repo**.
  - Machine-specific variables live in gitignored `local-vars.json`; schedules filter per PC via `allowed_hosts` (`work-pc` / `personal-pc` / `all`).
  - Built-in secret scanner, foreign-staged guard, `--force`-free push, and automatic `git rebase --abort` (`BLOCKED_CONFLICT`) on concurrent conflicts.

## Download & Install (Windows 11 / 10 x64)

Download the latest release from [GitHub Releases](https://github.com/Aleian-Cao/TaskDock/releases):

- **Per-User Installer (`TaskDock_0.2.0_x64-setup.exe`):** Installs into `%LOCALAPPDATA%\Programs\TaskDock` with Start Menu & optional Desktop shortcuts — no Administrator/UAC prompt needed.
- **Portable ZIP (`TaskDock-v0.2.0-win-x64-portable.zip`):** Extract anywhere and run `TaskDock.exe` (includes `taskdock-cli.exe`, `README_INSTALL.txt`, and `LICENSE`).
- Verify integrity against `SHA256SUMS.txt` (`Get-FileHash -Algorithm SHA256 <file>`).

## Documentation

- **[docs/GITHUB_SYNC_GUIDE.md](docs/GITHUB_SYNC_GUIDE.md)** — Bilingual (Tiếng Việt / English) multi-device GitHub Private Repo setup, `TD1:...` pairing, `local-vars.json`, `allowed_hosts`, and `BLOCKED_CONFLICT` recovery.
- **[docs/PRIVATE_HUB_SETUP.md](docs/PRIVATE_HUB_SETUP.md)** — Quick Private Hub Git layout reference.
- **[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)** — 2-Hub architecture and crate breakdown.

## Build from Source & Release Packaging

Prerequisites: Rust (`x86_64-pc-windows-msvc`), Node.js 20+, WebView2 runtime, and NSIS v3 (for installer packaging).

### Quick Dev Build & Tests

```powershell
# 1. Build web frontend & run contract tests
cd web
npm install
npm run typecheck
npm test
npm run build

# 2. Run Rust core & CLI tests
cd ..
$env:CARGO_HTTP_MULTIPLEXING = 'false'
cargo test -p taskdock-core -p taskdock-cli

# 3. Build desktop app & CLI
cargo build --release -p taskdock-cli -p taskdock
```

### Build Release Artifacts (NSIS Setup + Portable ZIP + SHA256SUMS)

```powershell
# Full validation + release binaries + NSIS installer + Portable ZIP + SHA256SUMS.txt
.\tools\build_release.ps1 -Version "0.2.0"

# Package without re-running tests (e.g. right after manual verification)
.\tools\build_release.ps1 -Version "0.2.0" -SkipTests
```

Outputs are written to `dist-release\v0.2.0\` (gitignored):
- `TaskDock_0.2.0_x64-setup.exe`
- `TaskDock-v0.2.0-win-x64-portable.zip`
- `SHA256SUMS.txt`

## Pre-Commit Safety Hook

Enable the repository pre-commit hook (blocks common secret patterns, forbidden credential files, and files > 2 MB):

```powershell
git config core.hooksPath .githooks
```

Optionally, create a gitignored `.githooks/private_terms.local.txt` (one case-insensitive term per line, `#` for comments) to block machine-local or private terms from ever being staged on your workstation.

## CLI Usage (`taskdock-cli`)

Scripts and AI agents can safely interact with TaskDock via SQLite WAL without corrupting Markdown files:

```powershell
taskdock-cli list --json
taskdock-cli add "Review weekly checklist" --cluster general --priority high --due 2027-01-05
taskdock-cli done "Review weekly checklist"
taskdock-cli sync --json
```

## License

[MIT](LICENSE)
