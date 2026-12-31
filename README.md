# TaskDock

A lightweight Windows 11 taskbar-pinned work queue, **privacy-first Local AI task assistant**, **agent-callable localhost task hub**, and **Zero-LLM** recurring automation runner built with **Tauri v2 (pure Rust)** + **React 18 / Tailwind CSS 3**.

## System UI Overview

![TaskDock v0.4.1 — Full System UI Overview](docs/images/ui-overview.png)

*All 9 surfaces captured from `v0.4.1` (generic demo data): Taskbar Pill (`360×44`), Quick Popover (`Ctrl+Alt+T`, 1-click Skip `×`), Work Queue (Focus Today, inline Edit, Notes Preview), Zero-LLM Recurring Schedules, Activity Log filters, Smart Task Intake G2 Preview Table, 2-Pane Settings with Native Rust MCP snippet, INS Mode (Vietnamese `#062C80`), and Light Mode (English).*

## What's New in v0.4.1

- **1-Click Skip / Won't-Do (`×`) + MCP Zombie-Task Guard:** Adds a compact `×` button directly beneath each Popover checkbox (non-destructive `archived` with Undo Toast), a **Skipped** filter tab with 1-click reopen in Tasks, a `Skipped / Won't Do` section in `TODO_LIVE.md`, and automatic MCP protection (`taskdock_today` surfaces `skipped_by_owner`, `taskdock_upsert` returns `action: "skipped_by_owner"` instead of recreating declined tasks, and `taskdock_weekly_review` includes `skipped_recent`).
- **Full-Canvas 2-Pane Desktop Settings & UI Polish:** Upgraded Settings into a Linear/VS Code-style left navigation rail + spacious right key-value panes (live theme/language switching, zero clipping, ready-to-copy `taskdock-cli mcp` JSON snippet); added inline **Edit Task** button + `1240px` notes preview in Tasks, single-line Popover counter strip, calm rest-state Jobs actions, Audit status filters, and a refined blue primary CTA in Dark Mode (`5.17:1` WCAG AA).

## Highlights from v0.4.0

- **Zero-Python Native Rust MCP Stdio Server (`taskdock-cli mcp`):** Ships directly inside `taskdock-cli.exe` with JSON-RPC 2.0 stdio transport (`2025-06-18` / `2025-03-26` / `2024-11-05`) and 6 drop-in safe tools (`taskdock_health`, `taskdock_today`, `taskdock_upsert`, `taskdock_done`, `taskdock_weekly_review`, `taskdock_sync`). Connects strictly to loopback `127.0.0.1` (`no_proxy`, dynamic token reload, zero token leakage), enforces deduplication and cluster boundaries (with optional `--cluster` / `--cluster-config` server lock), blocks `DELETE` and shell `/run`, and falls back cleanly to direct SQLite WAL or structured `OFFLINE` when `TaskDock.exe` is closed.
- **Anti-AI-UI & High-Density Polish:** Flattened Settings into a single zero-scroll hairline sheet (`divide-y` with progressive `<details>` disclosure), flattened Smart Task Intake Step 2 into a crisp tabular G2 approval view with zero nested cards or decorative badges, and banned `Sparkles` icons programmatically in `web/scripts/check-contracts.mjs`.

## Highlights from v0.3.0

- **Smart Task Intake (BYO Local/LAN OpenAI-Compatible AI + Vision):** Paste emails, chat threads, meeting notes, or **`Ctrl+V` screenshots** (client-side Canvas resized to `<= 1280px` JPEG) to extract structured task proposals matched to existing clusters, VN-anchored deadlines, and open tasks (potential duplicates are **auto-unchecked**). Every proposal goes through a **G2 Human-in-the-Loop preview table** before saving with full Undo — while background scheduled jobs remain **100% Zero-LLM**.
- **Multi-Layer NDA Safety & Zero-Friction Team Onboarding:**
  - **Local/Private AI Only (`private_ai_only` default ON):** Hard-blocks public cloud AI domains (`api.openai.com`, `api.anthropic.com`, `generativelanguage.googleapis.com`, etc.), tries `lan_base_url` first (`2.5s` connect timeout) → falls back to `wan_base_url` with custom headers, and auto-redacts client-side secrets (`[REDACTED_SECRET]`) before sending.
  - **Windows DPAPI Secret Store:** Personal API keys are encrypted per-user at `%LOCALAPPDATA%\TaskDock\ai-secret.dpapi` — never saved to `app-config.json` or synced to Git.
  - **Sidecar `ai-profile.json` & Non-Secret `TDAI1:...` Codes:** Distribute team endpoint config cleanly with zero embedded keys. Single-PC colleagues run completely locally on SQLite + Local AI with **no GitHub account required**.
- **Localhost Agent & AI-Master REST JSON API (`127.0.0.1:47821/v1`):** Pure-Rust loopback-only API discovered via `%LOCALAPPDATA%\TaskDock\local-api.json` (constant-time Bearer token, **zero CORS**, **NO `DELETE`**, **NO shell `/run`**). External AI agents and scripts can query summaries/todos, create/update/complete/focus/defer tasks, invoke draft-only `/v1/ai/intake`, and trigger Private Hub sync with **live `< 50ms` Pill/Popover UI refresh** and full Undo attribution.
- **Upgraded `taskdock-cli` + Native Rust MCP Server (`taskdock-cli mcp`):** Adds `mcp` (zero-Python JSON-RPC 2.0 stdio server exposing 6 safe tools over `127.0.0.1` with dedup, cluster boundary lock, and SQLite fallback) alongside `focus`, `unfocus`, `defer`, `intake`, `api-info`, `list`, `add`, `done`, `clusters`, `jobs`, `run`, and `sync`.

## Core Features

- **Pinned Bottom-Left Taskbar Pill:** Sits neatly inside the Windows 11 taskbar (`tb_h - 4px`) with `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` so it never steals focus, a `400ms` Z-order watchdog, and automatic hiding during fullscreen apps (PowerPoint, RDP, video).
- **3-Surface UI + Smart Intake Modal:** Taskbar Pill → Quick Popover (`Ctrl+Alt+T`) → Full Manager Window (Project Clusters, Smart Work Queue with `focus_date` + 7-day lookahead, Recurring Schedules, Activity Log, Settings for Local AI / Local Agent API / 2-Hub Sync).
- **Full VI/EN i18n, Dark / Light / INS Mode & Offline Seasonal UI:** 100% Vietnamese & English UI parity, three WCAG 2.2 AA themes (**Dark**, **Light**, and high-contrast navy **INS Mode**), plus an offline Vietnamese solar/lunar seasonal indicator (2025–2050, zero network calls).
- **Zero-LLM Safety Guardrail:** Scheduled background runs only execute deterministic local scripts (`G1`). AI-assisted workflows or external reports stay reminder-only (`G2`) with 1-click Copy Prompt & Open Folder actions so background automation never burns LLM quotas.
- **Timezone-Safe Dual-Clock Scheduler:** Anchored to a fixed timezone (`Asia/Ho_Chi_Minh`, UTC+7) displayed alongside your local OS timezone (handles DST shifts automatically). Missed slots during sleep/shutdown are flagged as `MISSED` with 1-click catch-up instead of flooding scripts simultaneously.
- **Local-First SQLite WAL + Optional Fail-Closed 2-Hub Git Sync (`TD1:...`):**
  - Works offline out-of-the-box on a single PC with **no GitHub account required**.
  - For multi-PC users, pair devices in 1 click using a non-secret `TD1:...` Join Code, interactive Windows Git Credential Manager sign-in, 10-minute auto-pull + 120-second debounced push, gitignored `local-vars.json`, per-PC `allowed_hosts`, secret scanning, and `BLOCKED_CONFLICT` (`git rebase --abort`) safety.

## Download & Install (Windows 11 / 10 x64)

Download the latest release from [GitHub Releases](https://github.com/Aleian-Cao/TaskDock/releases):

- **Per-User Installer (`TaskDock_0.4.1_x64-setup.exe`):** Installs into `%LOCALAPPDATA%\Programs\TaskDock` with Start Menu & optional Desktop shortcuts — no Administrator/UAC prompt needed.
- **Portable ZIP (`TaskDock-v0.4.1-win-x64-portable.zip`):** Extract anywhere and run `TaskDock.exe` (includes `taskdock-cli.exe`, `README_INSTALL.txt`, and `LICENSE`). Drop a team `ai-profile.json` next to `TaskDock.exe` for zero-config Local AI onboarding.
- Verify integrity against `SHA256SUMS.txt` (`Get-FileHash -Algorithm SHA256 <file>`).

## Documentation

- **[docs/LOCAL_AI_AND_AGENT_API.md](docs/LOCAL_AI_AND_AGENT_API.md)** — Bilingual (Tiếng Việt / English) guide for Smart Task Intake (Text + Vision), NDA/DPAPI privacy model, `ai-profile.json` / `TDAI1:...` team onboarding, Localhost Agent REST API (`127.0.0.1:47821/v1`) with PowerShell / cURL / Python examples, and upgraded `taskdock-cli`.
- **[docs/GITHUB_SYNC_GUIDE.md](docs/GITHUB_SYNC_GUIDE.md)** — Bilingual (Tiếng Việt / English) multi-device GitHub Private Repo setup, `TD1:...` pairing, `local-vars.json`, `allowed_hosts`, and `BLOCKED_CONFLICT` recovery.
- **[docs/PRIVATE_HUB_SETUP.md](docs/PRIVATE_HUB_SETUP.md)** — Quick Private Hub Git layout reference.
- **[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)** — Local-only & 2-Hub architecture, security boundaries, and crate breakdown.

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
.\tools\build_release.ps1 -Version "0.4.1"

# Package without re-running tests (e.g. right after manual verification)
.\tools\build_release.ps1 -Version "0.4.1" -SkipTests
```

Outputs are written to `dist-release\v0.4.1\` (gitignored):
- `TaskDock_0.4.1_x64-setup.exe`
- `TaskDock-v0.4.1-win-x64-portable.zip`
- `SHA256SUMS.txt`

## Pre-Commit Safety Hook

Enable the repository pre-commit hook (blocks common secret patterns, forbidden credential files, files > 2 MB, and runs Master Guard M23 checks):

```powershell
git config core.hooksPath .githooks
```

Optionally, create a gitignored `.githooks/private_terms.local.txt` (one case-insensitive term per line, `#` for comments) to block machine-local or private terms from ever being staged on your workstation.

## CLI Usage (`taskdock-cli`)

Scripts and AI agents can interact with TaskDock via SQLite WAL (or via the Localhost Agent REST API at `%LOCALAPPDATA%\TaskDock\local-api.json`):

```powershell
taskdock-cli list --json
taskdock-cli add "Review weekly checklist" --cluster general --priority high --due 2027-01-05
taskdock-cli focus "Review weekly checklist"
taskdock-cli unfocus "Review weekly checklist"
taskdock-cli defer "Review weekly checklist" 2027-01-12
taskdock-cli done "Review weekly checklist"
taskdock-cli intake --text "Prepare test summary by Friday" --json
taskdock-cli api-info
taskdock-cli mcp
taskdock-cli sync --json
```

## License

[MIT](LICENSE)
