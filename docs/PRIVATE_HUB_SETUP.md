# Setting Up Your Private Hub Repository

> **Looking for the full bilingual (VI / EN) multi-device guide for v0.2.0?**
> Read **[GITHUB_SYNC_GUIDE.md](GITHUB_SYNC_GUIDE.md)** for step-by-step Machine 1 setup, `TD1:...` Sync Join Code pairing, 1-click Clone & Connect on Machine 2, 10-minute auto-pull + 120-second auto-push behavior, and `BLOCKED_CONFLICT` recovery.

## Quick Reference (Manual Git Layout)

1. Create a new **private** repository on GitHub (e.g., `TaskDock-Data`).
2. Keep it in a separate directory outside the `TaskDock` source code repo (e.g., `C:\Users\<you>\TaskDock-Data`).
3. Ensure `.gitattributes` locks LF line endings:
   ```gitattributes
   *.json text eol=lf
   *.jsonl text eol=lf
   *.md text eol=lf
   ```
4. Ensure `.gitignore` excludes local secrets and machine-specific variables:
   ```gitignore
   local-vars.json
   *.tmp
   *.lock
   *.db
   .env
   ```
5. Store machine-specific variables in gitignored `local-vars.json` (auto-created on 1-click Clone & Connect):
   ```json
   {
     "machine_role": "work-pc",
     "machine_name": "MY-WORKSTATION",
     "vars": {
       "PYTHON_EXE": "C:\\Python312\\python.exe",
       "BACKUP_DIR": "C:\\Users\\you\\Backups"
     }
   }
   ```
6. Open TaskDock → **Settings** → set **Private Hub directory** and **Private GitHub Repo URL** → **Save changes** → **Sync now** → copy your **`TD1:...` Sync Join Code** to pair Machine 2 in one click.

## Multi-Machine Notes

- Tag each schedule's `allowed_hosts` with `work-pc`, `personal-pc`, or `all`. Non-matching machines display the schedule as read-only while still seeing its run history via Git sync.
- Sync runs automatically on startup + every **10 minutes** (background pull) and **120 seconds** after edits (debounced push), plus on-demand via **Sync now**.
- Edits merge via Last-Write-Wins (`updated_at_utc` + `updated_by_host`), and deletions propagate via soft tombstones (`deleted_at_utc`).
- On concurrent edit conflicts, TaskDock runs `git rebase --abort` and enters `BLOCKED_CONFLICT` safely with zero data loss. See [GITHUB_SYNC_GUIDE.md](GITHUB_SYNC_GUIDE.md) for recovery steps.
