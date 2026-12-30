# Setting Up Your Private Hub Repository

1. Create a new **private** repository on GitHub (e.g., `TaskDock-Data`).
2. Clone it to a separate directory outside the `TaskDock` code repo (e.g., `C:\Users\<you>\TaskDock-Data`).
3. Add `.gitattributes` locking LF line endings:
   ```gitattributes
   *.json text eol=lf
   *.jsonl text eol=lf
   *.md text eol=lf
   ```
4. Add `.gitignore` excluding local secrets and machine-specific variables:
   ```gitignore
   local-vars.json
   *.tmp
   *.lock
   *.db
   .env
   ```
5. Create `local-vars.json` (never committed) with your machine role and local path variables:
   ```json
   {
     "machine_role": "work-pc",
     "machine_name": "MY-WORKSTATION",
     "vars": {
       "PYTHON_EXE": "C:\\Python314\\python.exe",
       "BACKUP_DIR": "D:\\Backups"
     }
   }
   ```
6. Open TaskDock → **Settings** → set **Private Hub directory** and **Private GitHub Repo URL**, then click **Save changes** and **Sync now**.

## Multi-Machine Notes

- Tag each schedule's `allowed_hosts` with `work-pc`, `personal-pc`, or `all`. Non-matching machines display the schedule as read-only while still seeing its run history via Git sync.
- Edits merge via Last-Write-Wins (`updated_at_utc` + `updated_by_host`).
- Deletions propagate via soft tombstones (`deleted_at_utc`).
- If two machines edit the exact same task concurrently, TaskDock runs `git rebase --abort` and enters `BLOCKED_CONFLICT` cleanly without losing data.

