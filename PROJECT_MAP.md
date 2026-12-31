# TaskDock — Project Map, Progress & Development History (`PROJECT_MAP.md`)

> **Purpose:** Single Source of Truth for the Owner and any new `AI-master` session resuming product development on **TaskDock** (`Public Hub`). Read this file first before touching code.
>
> **Last updated:** `2026-12-31` (`v0.4.1`)

---

## 1. Current Snapshot

| Item | Verified State `[measured]` |
|---|---|
| **Overall status** | **`v0.4.1` Released** — Privacy-First Smart Task Intake, pure-Rust 6-tool MCP stdio server (`taskdock-cli mcp`) with Owner Skip/Won't-Do (`×`) zombie-task guard, full-canvas 2-pane Desktop Settings, inline Task Edit, Audit filters, Windows DPAPI secret store, `ai-profile.json` / `TDAI1:...` onboarding, and Localhost Agent REST API (`127.0.0.1:47821/v1`) |
| **Product repo (Public Hub)** | `https://github.com/Aleian-Cao/TaskDock` · released `v0.4.1` on `main` |
| **Release packaging** | `tools/build_release.ps1 -Version "0.4.1"` builds `TaskDock_0.4.1_x64-setup.exe` (per-user NSIS), `TaskDock-v0.4.1-win-x64-portable.zip` (Portable), and `SHA256SUMS.txt` |
| **Verification baseline** | Rust unit + integration suites (`cargo test -p taskdock-core -p taskdock-cli`), frontend contracts (`web/scripts/check-contracts.mjs` VI↔EN parity + WCAG 2.2 AA + zero `@tauri-apps/*` leaks), seasonal calendar (`web/scripts/verify-seasonal.mjs` `9,131/9,131` days), and dual `.githooks/pre-commit` Public hygiene + Master Guard M23 |
| **Seat boundary** | This repository is strictly **Seat 1 (Product Development Master)**. Personal todos, schedules, API keys (`ai-secret.dpapi`), and organization-specific endpoint kits live strictly outside this Public repository. |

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
   - Latest daily log in `.agent/logs/` — currently `.agent/logs/2026-12-31.md`
3. **Run fast baseline checks before editing:**
   ```powershell
   $env:CARGO_HTTP_MULTIPLEXING='false'
   cargo test -p taskdock-core -p taskdock-cli
   npm --prefix web run typecheck && npm --prefix web test
   ```
4. **Invariants (NEVER break):**
   - **Public Hub hygiene:** zero secrets, zero credentials, zero private/organization endpoints or machine-specific absolute paths in tracked files.
   - **Zero-LLM scheduler guardrail:** `G2` jobs cannot `auto_run`; scheduled background scripts never call remote LLMs silently. Local AI runs strictly on demand and Smart Task Intake always stops at the G2 human preview table.
   - **Private-AI & DPAPI isolation:** `private_ai_only` defaults `true` (hard-blocks public cloud AI hosts); client-side secret redactor scrubs secrets before transmission; AI API keys live only in DPAPI (`%LOCALAPPDATA%\TaskDock\ai-secret.dpapi`), never in `app-config.json`, `TDAI1:...`, `ai-profile.json`, or Git.
   - **Local Agent API boundary:** strictly `127.0.0.1`, Bearer token auth, zero CORS headers, hard-blocked `DELETE` and shell `/run`.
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
| **2026-12-30** | **v0.3.0 Smart AI Intake & Local Agent API + Anti-AI-UI Polish** | Shipped BYO OpenAI-compatible Local/LAN AI intake (Text + `Ctrl+V` Vision `<= 1280px` + G2 preview table + duplicate guard), Windows DPAPI API key store, `[REDACTED_SECRET]` scrubber, public-cloud AI blocklist, `ai-profile.json` & `TDAI1:...`, loopback Local Agent REST API (`127.0.0.1:47821/v1`), CLI `focus`/`unfocus`/`defer`/`intake`/`api-info`, plus post-ship Anti-AI-UI high-density refactor (`a57e4be`). |
| **2026-12-31** | **v0.4.0 Native Rust MCP Stdio Server (`feat/v0.4-mcp`)** | Added zero-Python pure-Rust MCP JSON-RPC 2.0 stdio server (`crates/taskdock-core/src/mcp.rs`, invoked via `taskdock-cli mcp`) exposing the standard 6-tool contract (`taskdock_health`, `taskdock_today`, `taskdock_upsert`, `taskdock_done`, `taskdock_weekly_review`, `taskdock_sync`) over loopback `127.0.0.1` (`no_proxy`, live token rotation, zero token leakage, no `DELETE`/shell, dedup, strict cluster boundary lock, optional `--cluster`/`--cluster-config`, and direct SQLite WAL fallback). |
| **2026-12-31** | **v0.4.1 Skip (`×`) + 2-Pane Settings & Full UI Polish** | Added 1-click Popover Skip/Won't-Do (`×`) under checkbox with Undo, `Skipped` filter tab & MCP zombie-task guard (`skipped_by_owner` / `skipped_recent`); upgraded Settings to a full-canvas 2-pane layout with live appearance sync & copyable MCP config; added inline Edit Task + `1240px` notes preview, 1-line Popover counter strip, calm Jobs actions, Audit status filters, and refined Dark Mode blue CTA (`5.17:1` WCAG AA). |

---

## 4. Source Architecture Map

| Directory / File | Responsibility |
|---|---|
| `Cargo.toml` | Rust workspace root (`v0.4.1`) uniting core library, CLI, and Tauri desktop shell. |
| `crates/taskdock-core/` (`src/models.rs`, `src/db.rs`, `src/mirror.rs`, `src/scheduler.rs`, `src/runner.rs`, `src/config.rs`, `src/dpapi.rs`, `src/ai_intake.rs`, `src/local_api.rs`, `src/mcp.rs`, `src/sync/git_sync.rs`, `src/sync/secret_scan.rs`, `tests/integration_tests.rs`) | SQLite WAL schema & migrations, strict counts, LF atomic mirrors, DST-safe Zero-LLM scheduler & runner, `TD1:...` & `TDAI1:...` non-secret codecs, sidecar `ai-profile.json` discovery, Win32 DPAPI secret store, OpenAI `/v1` Local AI client (LAN-first → WAN fallback, secret redactor, cloud blocklist), loopback Local Agent HTTP/1.1 API, pure-Rust MCP stdio JSON-RPC 2.0 server, fail-closed Git sync & clone, and full unit/integration tests. |
| `crates/taskdock-cli/` (`src/main.rs`) | Headless CLI (`list`, `add`, `done`, `focus`, `unfocus`, `defer`, `intake`, `api-info`, `mcp`, `clusters`, `jobs`, `run`, `sync`) sharing `taskdock-core` directly over SQLite WAL and loopback Local Agent API. |
| `src-tauri/` (`src/lib.rs`, `src/win32_dock.rs`, `src/toast.rs`, `tauri.conf.json`) | Windows 11 taskbar docking (`Shell_TrayWnd`), tray icon, global shortcut, 10-min background pull & 120s debounced push, embedded Local Agent API lifecycle with `< 50ms` UI refresh callback, and Tauri IPC commands. |
| `web/` (`package.json`, `tailwind.config.js`, `src/types/api.ts`, `src/lib/host.ts`, `src/lib/theme.ts`, `src/lib/seasonal.ts`, `src/lib/format.ts`, `src/lib/imageResize.ts`, `src/components/PillApp.tsx`, `src/components/PopoverApp.tsx`, `src/components/MainApp.tsx`, `src/components/ui/SmartIntakeModal.tsx`, `src/components/tabs/TodosTab.tsx`, `src/components/tabs/JobsTab.tsx`, `src/components/tabs/AuditTab.tsx`, `src/components/tabs/SettingsTab.tsx`, `src/i18n/vi.ts`, `src/i18n/en.ts`) | React 18 + TypeScript + Tailwind 3 UI for all 3 windows + Smart Intake Modal (Text + client-side Canvas image resizer + G2 preview table), Settings panels for Local AI & Local Agent API, isolated Tauri IPC in `web/src/lib/host.ts`, full VI/EN dictionaries, theme tokens, and offline Vietnamese seasonal engine. |
| `web/scripts/` (`check-contracts.mjs`, `verify-seasonal.mjs`) | Automated contract checks (VI/EN parity, WCAG 2.2 AA contrast, zero hardcoded UI labels, zero `@tauri-apps/*` leaks) and 25-year golden seasonal calendar verification. |
| `tools/` (`build_release.ps1`, `installer.nsi`, `README_INSTALL.txt`) | Automated v0.4.1 release pipeline generating per-user NSIS setup, Portable ZIP, and `SHA256SUMS.txt`. |
| `.githooks/` (`pre-commit`, `pre_commit.py`, `master_guard_fallback.py`) | Dual fail-closed pre-commit gate: Public secret/local-term blocker + Master Guard M23 enforcer. |

---

## 5. Active Documentation & Contracts

- `README.md` — Public overview, embedded System UI Overview (`docs/images/ui-overview.png`), v0.4.1 feature summary, build steps, and `taskdock-cli` usage.
- `docs/images/ui-overview.png` — Single 9-surface `v0.4.1` UI review board (Pill, Popover, Work Queue, Recurring Schedules, Activity Log, Smart Intake G2 Preview, 2-Pane Settings + MCP, INS Mode VI, Light Mode EN; generic demo data).
- `AGENTS.md` — Seat 1 (`AI-master`) rules, boundaries, and commit discipline for this repository.
- `docs/LOCAL_AI_AND_AGENT_API.md` — Bilingual VI/EN reference for Smart Task Intake (Text + Vision), NDA/DPAPI privacy model, `ai-profile.json` / `TDAI1:...` team onboarding, Localhost Agent REST API (`127.0.0.1:47821/v1`) with PowerShell/cURL/Python examples, and upgraded `taskdock-cli`.
- `docs/GITHUB_SYNC_GUIDE.md` — Bilingual VI/EN guide for multi-device GitHub Private Repo sync (`TD1:...`, 1-click Clone, `local-vars.json`, `allowed_hosts`, conflict recovery).
- `docs/PRIVATE_HUB_SETUP.md` — Quick Private Hub reference linking to `docs/GITHUB_SYNC_GUIDE.md`.
- `docs/ARCHITECTURE.md` — Local-only & 2-Hub architecture, DPAPI/Local AI/Local API security boundaries, and crate breakdown.
- `.agent/master-guard.json` — Master Guard M23 configuration (`drift_max_commits: 3`, `state_max_lines: 40`).

---

## 6. Open Backlog & Next Milestones (`v0.5.0` Candidates)

1. **In-app Release Update Checker (opt-in)** querying GitHub Releases API for newer `TaskDock` tags without auto-downloading executables silently.
2. **Live multi-machine soak verification** across two Windows workstations using the `TD1:...` Join Code and 1-click Clone & Connect flow.
3. **Optional code-signing / Winget manifest** if distributing beyond internal teams.

---

## 7. Root Markdown Index (Root Hygiene M23)

All tracked `.md` files at the repository root belong to the Master Guard allowlist:
- `README.md` — Active public entry document.
- `PROJECT_MAP.md` — Active Single Source of Truth map (this file).
- `AGENTS.md` — Active Seat 1 (`AI-master`) governance rules.
