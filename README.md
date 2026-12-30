# TaskDock

A lightweight Windows 11 taskbar-pinned todo manager and **Zero-LLM** recurring automation runner built with **Tauri v2 (pure Rust)** + **React 18 / Tailwind CSS 3**.

## Features

- **Pinned Bottom-Left Taskbar Pill:** Sits neatly inside the Windows 11 taskbar (`tb_h - 4px`) with `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` so it never steals focus, a `400ms` Z-order watchdog, and automatic hiding during fullscreen apps (PowerPoint, RDP, video).
- **3-Surface UI:** Taskbar Pill → Quick Popover (`Ctrl+Alt+T`) → Full Manager Window (Project Clusters, Recurring Schedules, Activity Log, Settings & 2-Hub Sync).
- **Zero-LLM Safety Guardrail:** Scheduled background runs only execute deterministic local scripts (`G1`). AI-assisted workflows or external reports stay reminder-only (`G2`) with 1-click Copy Prompt & Open Folder actions so background automation never burns LLM quotas.
- **Timezone-Safe Scheduler:** Anchored to a fixed timezone (`Asia/Ho_Chi_Minh`, UTC+7) displayed alongside your local OS timezone (handles CST/CDT DST shifts automatically). Missed slots during sleep/shutdown are flagged as `MISSED` with 1-click catch-up instead of flooding scripts simultaneously.
- **Hybrid Storage & Fail-Closed Git Sync (2-Hub Architecture):**
  - Local **SQLite WAL** cache for fast, lock-free reads/writes from both the UI and `taskdock-cli`.
  - One-way atomic LF mirrors (`clusters/*.json`, `jobs/*.json`, `history/YYYY-MM.jsonl`, `TODO_LIVE.md`, `SCHEDULE_LIVE.md`) in a **separate Private Hub Git repo**.
  - Built-in secret scanner, foreign-staged guard, `--force`-free push, automatic `git rebase --abort` on conflicts, and `.gitattributes` LF enforcement across Windows machines.
- **Bilingual & Theme-Ready:** Vietnamese & English (`i18n`) plus Dark / Light / System themes.

## Architecture Overview

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and [docs/PRIVATE_HUB_SETUP.md](docs/PRIVATE_HUB_SETUP.md).

## Build from Source

Prerequisites: Rust (`x86_64-pc-windows-msvc`), Node.js 20+, WebView2 runtime.

```powershell
# 1. Build web frontend
cd web
npm install
npm run typecheck
npm test
npm run build

# 2. Run Rust core & CLI tests
cd ..
cargo test -p taskdock-core -p taskdock-cli

# 3. Build desktop app & CLI
cargo build --release -p taskdock-cli
cargo build --release -p taskdock
```

## CLI Usage (`taskdock-cli`)

AI agents and scripts can safely interact with TaskDock via SQLite WAL without corrupting Markdown files:

```powershell
taskdock-cli list --json
taskdock-cli add "Review weekly checklist" --cluster general --priority high --due 2027-01-05
taskdock-cli done "Review weekly checklist"
taskdock-cli sync --json
```

## License

MIT

