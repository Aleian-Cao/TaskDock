# AGENTS.md — TaskDock Product Development Seat (`AI-master`)

## 1. Seat Scope & Hard Boundary (2-Seat Separation)

This repository (`TaskDock` — Public Hub) belongs strictly to **Seat 1: Product Development `AI-master`**.

- **In scope here:** Rust core (`crates/taskdock-core`, `crates/taskdock-cli`), Tauri Windows shell (`src-tauri`), React/Tailwind frontend (`web`), release packaging (`tools`), and public documentation (`docs`, `README.md`).
- **Out of scope here (NEVER mix into this repo):** Personal todos, personal recurring schedules, weekly work reports, private client/project names, or machine-specific local paths. Personal task operations belong to **Seat 2** (external task-ops workspace interacting via `taskdock-cli` and the user's separate Private Hub repository).

## 2. Cold-Start Sequence (Mandatory Every Session — M21/M23)

1. Run preflight from repository root:
   ```powershell
   python -I -X utf8 .githooks/master_guard_fallback.py preflight --repo .
   ```
   (When the central ecosystem hub is mounted via `AEOS_HUB_ROOT`, run `master_guard.py preflight --repo .`.)
2. Read in order:
   - `PROJECT_MAP.md`
   - `.agent/sessions/AI-master-state.md`
   - Latest daily log in `.agent/logs/`
3. Verify working branch (`git branch --show-current`). Never commit directly to `main` (M20); develop on `feat/*`, `fix/*`, or `chore/*` branches.

## 3. Mechanical Gates & Commit Discipline (M23)

- **Dual pre-commit gate (`.githooks/pre-commit`):**
  1. `.githooks/pre_commit.py` blocks secrets, forbidden extensions/filenames, files > 2 MB, and any machine-local private terms listed in gitignored `.githooks/private_terms.local.txt`.
  2. Master Guard (`master_guard.py` / `.githooks/master_guard_fallback.py`) enforces:
     - 5-field `Work` entry (`Type: Work`, `Seat`, `Done`, `Steps run`, `Evidence`) in `.agent/logs/YYYY-MM-DD.md` referencing changed files/modules.
     - `.agent/sessions/AI-master-state.md` `<= 40` lines (pointer-not-copy) and `PROJECT_MAP.md` 7 sections with `0` broken paths.
     - Drift cap `N = 3` commits (`0` drift on version/release changes).
     - Root Hygiene: every root `*.md` must be allowlisted or indexed in `PROJECT_MAP.md`.
- **Never bypass hooks:** `--no-verify`, `-n`, changing `core.hooksPath`, or setting `AEOS_ALLOW_*` bypass variables in agent commands is forbidden.
- **Targeted staging (M17):** stage files explicitly; never blind-stage unrelated files.

## 4. Build & Test Baseline (Windows)

Always set `$env:CARGO_HTTP_MULTIPLEXING='false'` before running `cargo` on Windows:

```powershell
$env:CARGO_HTTP_MULTIPLEXING='false'
cargo test -p taskdock-core -p taskdock-cli
npm --prefix web run typecheck && npm --prefix web test && npm --prefix web run build
```

Release builds run via `tools/build_release.ps1 -Version "<x.y.z>"`.

