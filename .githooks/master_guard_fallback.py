#!/usr/bin/env python3
"""Master Governance Guard — Zero-Trust 3-Choke-Point Mechanical Enforcer (M21/M23).

Stdlib-only (Python 3.8+), host-agnostic (Windows PowerShell/Git Bash & POSIX).
Enforces AI-Master project structure, daily `Work` journal anti-fake-compliance,
`PROJECT_MAP.md` & `<seat>-state.md` drift cap (N=3 / 0-drift on version/release),
Root Hygiene (FAIL-CLOSED), secret/conflict hygiene, Stop close-check, and Release Gate.

Subcommands:
  preflight       Choke Point 1: session cold-start & structure readiness check
  pre-commit      Choke Point 2: multi-IDE Git pre-commit gate on staged changes
  close-check     Choke Point 3a: session Stop hook check (commits + dirty WIP)
  release-check   Choke Point 3b: release/packaging gate (clean tree + HEAD/version match)
  check-structure Standalone 4-file structure + Root Hygiene + secret verification
"""
from __future__ import annotations

import argparse
import datetime
import fnmatch
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path
from typing import Any

# Force UTF-8 streams on Windows so Vietnamese output never crashes cp1252 pipes
for _s in (sys.stdout, sys.stderr):
    if hasattr(_s, "reconfigure"):
        try:
            _s.reconfigure(encoding="utf-8", errors="replace")
        except Exception:
            pass

TOOL_VERSION = "1.0.0"
BYPASS_ENV = "AEOS_ALLOW_BYPASS_GUARD"
PROTECTED_ENV = "AEOS_ALLOW_PROTECTED"

DEFAULT_CONFIG: dict[str, Any] = {
    "version": "1.0",
    "drift_max_commits": 3,
    "seat_state_file": ".agent/sessions/AI-master-state.md",
    "state_max_lines": 40,
    "project_map_file": "PROJECT_MAP.md",
    "agents_file": "AGENTS.md",
    "logs_dir": ".agent/logs",
    "protected_branches": ["main", "master"],
    "tester_branch_patterns": ["review/*"],
    "worker_branch_patterns": ["worker/*", "feat/*-w[0-9]*"],
    "version_files": [
        "VERSION",
        "package.json",
        "pyproject.toml",
        "Cargo.toml",
        "service/version.py",
        "owl/service/app.py",
        "web/package.json",
    ],
    "release_dirs": ["packaging/", "installer/"],
    "root_md_allowlist": [
        "PROJECT_MAP.md",
        "AGENTS.md",
        "README.md",
        "CLAUDE.md",
        "CHANGELOG.md",
    ],
    "central_cli_path": "",
    "fallback_sha256": "",
}

FORBIDDEN_SECRET_PATTERNS = [
    ("Anthropic API key", re.compile(r"sk-ant-[A-Za-z0-9_-]{20,}")),
    ("OpenAI API key", re.compile(r"sk-(?:proj-)?[A-Za-z0-9_-]{24,}")),
    ("GitHub classic PAT", re.compile(r"ghp_[A-Za-z0-9]{30,}")),
    ("GitHub fine-grained PAT", re.compile(r"github_pat_[A-Za-z0-9_]{30,}")),
    ("AWS Access Key", re.compile(r"AKIA[0-9A-Z]{16}")),
    ("Private Key PEM", re.compile(r"-----BEGIN (?:RSA |EC |OPENSSH |DSA |)?PRIVATE KEY-----")),
]

FORBIDDEN_FILE_GLOBS = ["*.lic", "*.pem", "*.key", "license.key", "keys.json", ".env"]
ALLOWED_ENV_GLOBS = [".env.example", ".env.*.example", "*.example"]
CONFLICT_RE = re.compile(r"^(?:<<<<<<< |=======\r?$|>>>>>>> )", re.M)

KNOWN_FILE_EXTS = {
    ".md", ".py", ".ts", ".tsx", ".js", ".jsx", ".json", ".yaml", ".yml",
    ".ps1", ".sh", ".bat", ".cmd", ".txt", ".toml", ".html", ".css",
    ".docx", ".xlsx", ".xlsm", ".pdf", ".zip", ".svg", ".png", ".cfg", ".ini",
}

BRANCH_PREFIXES = ("feat/", "review/", "spike/", "chore/", "fix/", "hotfix/", "release/", "origin/")


# --------------------------------------------------------------------------- git helpers
def run_git(repo: Path, *args: str, check: bool = False) -> tuple[int, str, str]:
    proc = subprocess.run(
        ["git", "-C", str(repo), *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=30,
    )
    if check and proc.returncode != 0:
        raise RuntimeError(f"git {' '.join(args)} failed: {proc.stderr.strip()}")
    return proc.returncode, proc.stdout, proc.stderr


def find_repo_root(start: Path) -> Path:
    rc, out, _ = run_git(start, "rev-parse", "--show-toplevel")
    if rc == 0 and out.strip():
        return Path(out.strip())
    raise RuntimeError(f"Not a git repository: {start}")


def current_branch(repo: Path) -> str:
    rc, out, _ = run_git(repo, "branch", "--show-current")
    if rc == 0 and out.strip():
        return out.strip()
    rc2, out2, _ = run_git(repo, "rev-parse", "--abbrev-ref", "HEAD")
    return out2.strip() if rc2 == 0 else ""


def head_short_sha(repo: Path) -> str:
    rc, out, _ = run_git(repo, "rev-parse", "--short=7", "HEAD")
    return out.strip() if rc == 0 else ""


def has_head(repo: Path) -> bool:
    rc, _, _ = run_git(repo, "rev-parse", "--verify", "HEAD")
    return rc == 0


def load_config(repo: Path) -> dict[str, Any]:
    cfg = dict(DEFAULT_CONFIG)
    cfg_path = repo / ".agent" / "master-guard.json"
    if cfg_path.is_file():
        data = json.loads(cfg_path.read_text(encoding="utf-8-sig"))
        if isinstance(data, dict):
            cfg.update(data)
    return cfg


def resolve_branch_role(branch: str, cfg: dict[str, Any]) -> str:
    for pat in cfg.get("tester_branch_patterns", []):
        if fnmatch.fnmatch(branch, pat):
            return "tester"
    for pat in cfg.get("worker_branch_patterns", []):
        if fnmatch.fnmatch(branch, pat):
            return "worker"
    return "master"


def staged_name_status(repo: Path) -> list[tuple[str, str]]:
    rc, out, _ = run_git(repo, "diff", "--cached", "--name-status", "--no-renames")
    if rc != 0:
        return []
    rows: list[tuple[str, str]] = []
    for line in out.splitlines():
        if "\t" not in line:
            continue
        status, path = line.split("\t", 1)
        rows.append((status.strip(), path.strip().replace("\\", "/")))
    return rows


def staged_file_text(repo: Path, rel_path: str) -> str | None:
    rc, out, _ = run_git(repo, "show", f":{rel_path}")
    return out if rc == 0 else None


def head_file_text(repo: Path, rel_path: str) -> str | None:
    if not has_head(repo):
        return None
    rc, out, _ = run_git(repo, "show", f"HEAD:{rel_path}")
    return out if rc == 0 else None


def commits_since_file(repo: Path, rel_path: str) -> int | None:
    """Return number of commits on HEAD since the last commit touching rel_path.
    Returns None if HEAD does not exist or rel_path has never been committed.
    """
    if not has_head(repo):
        return None
    rc, last_sha, _ = run_git(repo, "log", "-1", "--format=%H", "--", rel_path)
    last_sha = last_sha.strip()
    if rc != 0 or not last_sha:
        return None
    rc2, count_s, _ = run_git(repo, "rev-list", "--count", f"{last_sha}..HEAD")
    if rc2 != 0 or not count_s.strip().isdigit():
        return None
    return int(count_s.strip())


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


# --------------------------------------------------------------------------- validation helpers
def check_secret_filename(rel_path: str) -> str | None:
    name = Path(rel_path).name
    lower = name.lower()
    if any(fnmatch.fnmatch(lower, pat) for pat in ALLOWED_ENV_GLOBS):
        return None
    for pat in FORBIDDEN_FILE_GLOBS:
        if fnmatch.fnmatch(lower, pat):
            return f"Secret/license file forbidden in git: `{rel_path}` (matched `{pat}`)"
    return None


def scan_text_for_secrets_and_conflicts(text: str, label: str, *, check_conflicts: bool = True) -> list[str]:
    errs: list[str] = []
    if check_conflicts and CONFLICT_RE.search(text):
        errs.append(f"M12: merge conflict marker found in `{label}`")
    for kind, regex in FORBIDDEN_SECRET_PATTERNS:
        if regex.search(text):
            errs.append(f"Secret hygiene: potential {kind} detected in `{label}`")
    return errs


def extract_project_map_paths(text: str) -> list[str]:
    """Extract repo-relative internal paths referenced in PROJECT_MAP.md.
    Avoids false positives on external Windows paths, URLs, globs, placeholders,
    branch names, API routes, fractions, and status enums.
    """
    candidates: list[str] = []

    # 1. Markdown links [label](href)
    for _, href in re.findall(r"\[([^\]]+)\]\(([^)]+)\)", text):
        h = href.strip()
        if not h or h.startswith(("#", "http://", "https://", "mailto:", "file://")):
            continue
        h = h.split("#", 1)[0].strip()
        if h and not re.match(r"^[A-Za-z]:[/\\]", h) and not any(ch in h for ch in "*?<>"):
            candidates.append(h.replace("\\", "/"))

    # 2. Inline backticks, tracking parent-dir prefix pattern: `dir/` (`a.py`, `b.py`)
    for line in text.splitlines():
        if line.strip().startswith("```"):
            continue
        has_external_win_path = bool(re.search(r"[A-Za-z]:\\", line))
        last_repo_dir: str | None = None

        # Handle `dir/` (`file1.py`, `file2.py`) shorthand in architecture tables
        paren_matches = list(re.finditer(r"`([^`\s]+/)`\s*\(([^)]+)\)", line))
        handled_spans: set[tuple[int, int]] = set()
        for pm in paren_matches:
            parent_dir = pm.group(1).replace("\\", "/")
            if _is_repo_rel_candidate(parent_dir):
                candidates.append(parent_dir)
                last_repo_dir = parent_dir.rstrip("/")
            inner = pm.group(2)
            for fm in re.finditer(r"`([^`]+)`", inner):
                tok = fm.group(1).strip()
                if not any(ch in tok for ch in "*?<> "):
                    joined = f"{parent_dir}{tok}"
                    if _is_repo_rel_candidate(joined):
                        candidates.append(joined)
            handled_spans.add((pm.start(), pm.end()))

        for m in re.finditer(r"`([^`]+)`", line):
            if any(a <= m.start() and m.end() <= b for a, b in handled_spans):
                continue
            tok = m.group(1).strip()
            if "/" in tok and _is_repo_rel_candidate(tok):
                norm_tok = tok.replace("\\", "/")
                candidates.append(norm_tok)
                last_repo_dir = norm_tok.rstrip("/") if norm_tok.endswith("/") else str(Path(norm_tok).parent).replace("\\", "/")
                if last_repo_dir == ".":
                    last_repo_dir = None
            elif "/" not in tok and _is_repo_rel_candidate(tok):
                if last_repo_dir:
                    candidates.append(f"{last_repo_dir}/{tok}")
                elif not has_external_win_path:
                    candidates.append(tok)

    # Deduplicate preserving order
    seen: set[str] = set()
    out: list[str] = []
    for c in candidates:
        norm = c.lstrip("./") if c.startswith("./") else c
        if norm and norm not in seen:
            seen.add(norm)
            out.append(norm)
    return out


def _is_repo_rel_candidate(tok: str) -> bool:
    if not tok or len(tok) > 160:
        return False
    # Reject URLs, Windows absolute paths, API routes, flags, globs, placeholders, whitespace, key=val
    if any(ch in tok for ch in (" ", "\t", "*", "?", "<", ">", "=", ":", ";", "|", "(", ")", "[", "]", "{", "}", "\\", "$", "~")):
        return False
    if tok.startswith(("/", "-", ".", "+")) and not tok.startswith((".agent/", ".claude/", ".githooks/", "./")):
        return False
    if ".." in tok or "YYYY" in tok:
        return False
    if any(tok.startswith(bp) for bp in BRANCH_PREFIXES):
        return False
    # Directory ending with /
    if tok.endswith("/"):
        # Reject single-char or numeric/enum slashes
        if re.fullmatch(r"[A-Za-z0-9_.\-/]+/", tok) and not re.match(r"^\d+/", tok):
            # Ignore placeholders like S<N>_Results/ (already filtered by < >) or uppercase enum/
            return True
        return False
    # Must have a known file extension
    ext = Path(tok).suffix.lower()
    if ext not in KNOWN_FILE_EXTS:
        return False
    # Bare extension like ".md" already rejected by leading "." check; require at least 1 char before ext
    if not Path(tok).stem:
        return False
    # Require either a slash (nested path) OR a root-level known markdown/config/code file
    if "/" in tok:
        # Reject version/date-like strings e.g. 2026/12/29.md? No, those are valid if .md
        return True
    # Bare filename without slash: only check top-level .md files (avoid false positives on
    # bare basenames mentioned in prose like `summary_tables.py` or `errors_vi.json` or `owl-service.exe`)
    return ext == ".md"


def validate_project_map(
    repo: Path,
    cfg: dict[str, Any],
    *,
    content_override: str | None = None,
    staged_paths: set[str] | None = None,
    deleted_paths: set[str] | None = None,
) -> tuple[list[str], dict[str, Any]]:
    errs: list[str] = []
    rel = cfg["project_map_file"]
    pm_path = repo / rel
    if content_override is not None:
        text = content_override
    elif pm_path.is_file():
        text = pm_path.read_text(encoding="utf-8-sig")
    else:
        return [f"Missing mandatory `{rel}` at repository root."], {"sections": [], "broken_paths": []}

    # 1. Check 7 mandatory numbered sections (## 1. .. ## 7.)
    found_sections = set()
    for m in re.finditer(r"^##\s+([1-7])\.", text, re.M):
        found_sections.add(int(m.group(1)))
    missing_sec = [n for n in range(1, 8) if n not in found_sections]
    if missing_sec:
        errs.append(f"`{rel}` missing mandatory section heading(s): {', '.join(f'## {n}.' for n in missing_sec)}")

    # 2. Check 0 broken internal relative paths
    paths = extract_project_map_paths(text)
    broken: list[str] = []
    staged_paths = staged_paths or set()
    deleted_paths = deleted_paths or set()
    for p in paths:
        p_clean = p.rstrip("/")
        if p_clean in deleted_paths:
            broken.append(p)
            continue
        if p_clean in staged_paths or any(sp.startswith(p_clean + "/") for sp in staged_paths):
            continue
        if not (repo / p_clean).exists():
            broken.append(p)
    if broken:
        errs.append(f"`{rel}` contains {len(broken)} broken internal path(s): {', '.join(broken[:10])}")

    # 3. Secret & conflict scan on PROJECT_MAP.md
    errs.extend(scan_text_for_secrets_and_conflicts(text, rel))

    return errs, {"sections": sorted(found_sections), "checked_paths": len(paths), "broken_paths": broken}


def validate_seat_state(
    repo: Path,
    cfg: dict[str, Any],
    *,
    content_override: str | None = None,
) -> tuple[list[str], dict[str, Any]]:
    errs: list[str] = []
    rel = cfg["seat_state_file"]
    st_path = repo / rel
    if content_override is not None:
        text = content_override
    elif st_path.is_file():
        text = st_path.read_text(encoding="utf-8-sig")
    else:
        return [f"Missing mandatory seat state file `{rel}` (M21)."], {"lines": 0}

    lines = text.splitlines()
    max_lines = int(cfg.get("state_max_lines", 40))
    if len(lines) > max_lines:
        errs.append(f"M21: `{rel}` has {len(lines)} lines, exceeding the {max_lines}-line cap (pointer-not-copy).")
    if not re.search(r"^##\s+(?:Đọc theo thứ tự|Doc theo thu tu|Read order)", text, re.M | re.I):
        errs.append(f"M21: `{rel}` missing `## Đọc theo thứ tự` section.")
    pm_name = Path(cfg["project_map_file"]).name
    if pm_name not in text:
        errs.append(f"M21/M23: `{rel}` must point to `{pm_name}` in its cold-start reading order.")
    errs.extend(scan_text_for_secrets_and_conflicts(text, rel))
    return errs, {"lines": len(lines), "max_lines": max_lines}


def validate_agents_file(repo: Path, cfg: dict[str, Any], *, content_override: str | None = None) -> list[str]:
    rel = cfg["agents_file"]
    p = repo / rel
    if content_override is not None:
        text = content_override
    elif p.is_file():
        text = p.read_text(encoding="utf-8-sig")
    else:
        return [f"M23: Missing mandatory `{rel}` at repository root."]
    errs: list[str] = []
    pm_name = Path(cfg["project_map_file"]).name
    if pm_name not in text:
        errs.append(f"M23: `{rel}` must reference `{pm_name}` for cold-start onboarding.")
    errs.extend(scan_text_for_secrets_and_conflicts(text, rel))
    return errs


def validate_root_hygiene(
    repo: Path,
    cfg: dict[str, Any],
    *,
    project_map_text: str | None = None,
    extra_staged_root_md: set[str] | None = None,
    deleted_root_md: set[str] | None = None,
) -> tuple[list[str], list[str]]:
    """FAIL-CLOSED Root Hygiene: every root *.md outside allowlist must be indexed in PROJECT_MAP.md."""
    allow = {name.lower() for name in cfg.get("root_md_allowlist", [])}
    pm_path = repo / cfg["project_map_file"]
    if project_map_text is None:
        if not pm_path.is_file():
            return [], []
        project_map_text = pm_path.read_text(encoding="utf-8-sig")

    root_mds = {p.name for p in repo.iterdir() if p.is_file() and p.suffix.lower() == ".md"}
    if extra_staged_root_md:
        root_mds |= extra_staged_root_md
    if deleted_root_md:
        root_mds -= deleted_root_md

    unclassified: list[str] = []
    for name in sorted(root_mds):
        if name.lower() in allow:
            continue
        if name not in project_map_text:
            unclassified.append(name)

    errs: list[str] = []
    if unclassified:
        errs.append(
            f"Root Hygiene (M23): {len(unclassified)} root .md file(s) not indexed in `{cfg['project_map_file']}` "
            f"(classify as active or `[ARCHIVED]`): {', '.join(unclassified)}"
        )
    return errs, unclassified


# --------------------------------------------------------------------------- Work log parser & validator
def parse_work_blocks(text: str) -> list[dict[str, str]]:
    """Parse dev-journal `### [...]` sections that carry `- **Type:** Work`."""
    blocks: list[dict[str, str]] = []
    # Split on ### headings
    parts = re.split(r"(?m)^(?=###\s+)", text)
    for part in parts:
        part = part.strip()
        if not part.startswith("###"):
            continue
        if not re.search(r"(?m)^-\s+\*\*Type:\*\*\s*Work\b", part):
            continue
        rec: dict[str, str] = {"raw": part}
        for key in ("Type", "Seat", "Done", "Steps run", "Evidence"):
            m = re.search(rf"(?m)^-\s+\*\*{re.escape(key)}:\*\*\s*(.+)$", part)
            rec[key] = m.group(1).strip() if m else ""
        blocks.append(rec)
    return blocks


def extract_added_lines_from_staged_diff(repo: Path, rel_path: str) -> str:
    rc, diff, _ = run_git(repo, "diff", "--cached", "-U0", "--", rel_path)
    if rc != 0:
        return ""
    added: list[str] = []
    for line in diff.splitlines():
        if line.startswith("+++"):
            continue
        if line.startswith("+"):
            added.append(line[1:])
    return "\n".join(added)


def validate_work_block_fields(block_text: str) -> tuple[list[str], dict[str, str]]:
    errs: list[str] = []
    vals: dict[str, str] = {}
    if not re.search(r"(?m)^-\s+\*\*Type:\*\*\s*Work\b", block_text):
        errs.append("Missing `- **Type:** Work`")
    for key, min_len in (("Seat", 2), ("Done", 10), ("Steps run", 10), ("Evidence", 3)):
        m = re.search(rf"(?m)^-\s+\*\*{re.escape(key)}:\*\*\s*(.+)$", block_text)
        val = m.group(1).strip() if m else ""
        vals[key] = val
        if not val or len(val) < min_len:
            errs.append(f"Missing or too-short `- **{key}:**` (need >= {min_len} chars)")
    return errs, vals


def build_changed_tokens(non_log_files: list[str]) -> set[str]:
    tokens: set[str] = set()
    for rel in non_log_files:
        p = Path(rel)
        tokens.add(rel.lower())
        tokens.add(p.name.lower())
        if len(p.stem) >= 3:
            tokens.add(p.stem.lower())
        parts = rel.split("/")
        if len(parts) > 1 and len(parts[0]) >= 3:
            tokens.add(parts[0].lower())
            # Also second-level module dir e.g. owl/tools/trv -> trv
            if len(parts) > 2 and len(parts[-2]) >= 3:
                tokens.add(parts[-2].lower())
    return tokens


def validate_staged_work_log(
    repo: Path,
    cfg: dict[str, Any],
    staged_rows: list[tuple[str, str]],
) -> list[str]:
    logs_dir = cfg.get("logs_dir", ".agent/logs").rstrip("/")
    today_local = datetime.date.today().isoformat()
    today_utc = datetime.datetime.now(datetime.timezone.utc).date().isoformat()
    allowed_logs = {f"{logs_dir}/{today_local}.md", f"{logs_dir}/{today_utc}.md"}

    staged_files = [p for _, p in staged_rows]
    staged_logs = [p for p in staged_files if p in allowed_logs]
    if not staged_logs:
        return [
            f"M23: Commit must stage a new `Work` entry in `{logs_dir}/{today_local}.md` "
            "(5 required fields: Type: Work, Seat, Done, Steps run, Evidence)."
        ]

    log_rel = staged_logs[0]
    added_text = extract_added_lines_from_staged_diff(repo, log_rel)
    if not added_text.strip():
        return [f"M23: `{log_rel}` is staged but has no newly added lines."]

    # Parse last newly added Work block (or validate added text directly)
    blocks = parse_work_blocks(added_text)
    target_text = blocks[-1]["raw"] if blocks else added_text
    field_errs, vals = validate_work_block_fields(target_text)
    if field_errs:
        return [f"M23: Invalid `Work` entry in `{log_rel}`: " + "; ".join(field_errs)]

    errs: list[str] = []
    # Anti-copy-paste check against previous Work block in HEAD
    prev_text = head_file_text(repo, log_rel) or ""
    prev_blocks = parse_work_blocks(prev_text)
    if prev_blocks:
        new_sig = re.sub(r"\s+", " ", f"{vals.get('Done', '')}|{vals.get('Steps run', '')}").strip().lower()
        for pb in prev_blocks[-3:]:
            old_sig = re.sub(r"\s+", " ", f"{pb.get('Done', '')}|{pb.get('Steps run', '')}").strip().lower()
            if new_sig and new_sig == old_sig:
                errs.append(f"M23: `Work` entry in `{log_rel}` duplicates an existing entry verbatim (fake-compliance denied).")
                break

    # Evidence / changed-file binding check
    non_log_files = [p for p in staged_files if not p.startswith(logs_dir + "/")]
    if non_log_files:
        tokens = build_changed_tokens(non_log_files)
        low_block = target_text.lower()
        if not any(tok in low_block for tok in tokens):
            sample = ", ".join(non_log_files[:5])
            errs.append(
                f"M23: New `Work` entry in `{log_rel}` must reference at least one changed file/module "
                f"from this commit ({sample})."
            )
    return errs


def detect_zero_drift_reasons(
    repo: Path,
    cfg: dict[str, Any],
    staged_rows: list[tuple[str, str]],
) -> list[str]:
    reasons: list[str] = []
    version_files = {v.replace("\\", "/") for v in cfg.get("version_files", [])}
    release_dirs = tuple(d.rstrip("/") + "/" for d in cfg.get("release_dirs", []))
    allow_root = {a.lower() for a in cfg.get("root_md_allowlist", [])}

    # Existing top-level dirs in HEAD
    head_top_dirs: set[str] = set()
    if has_head(repo):
        rc, out, _ = run_git(repo, "ls-tree", "--name-only", "HEAD")
        if rc == 0:
            head_top_dirs = {line.strip() for line in out.splitlines() if line.strip()}

    for status, rel in staged_rows:
        if rel in version_files:
            # For general code files like owl/service/app.py, trigger if VERSION changed or pure version file
            if rel.endswith(("VERSION", "version.py", "package.json", "pyproject.toml", "Cargo.toml")):
                reasons.append(f"version file changed (`{rel}`)")
            else:
                added = extract_added_lines_from_staged_diff(repo, rel)
                if re.search(r"\bVERSION\s*=", added):
                    reasons.append(f"VERSION constant changed in `{rel}`")
        if any(rel.startswith(rd) for rd in release_dirs):
            reasons.append(f"release/packaging file changed (`{rel}`)")
        if "/" not in rel and rel.lower().endswith(".md") and rel.lower() not in allow_root and status in ("A", "D"):
            reasons.append(f"root markdown file {'added' if status == 'A' else 'deleted'} (`{rel}`)")
        if "/" in rel and status == "A":
            top = rel.split("/", 1)[0]
            if not top.startswith(".") and head_top_dirs and top not in head_top_dirs:
                reasons.append(f"new top-level module directory (`{top}/`)")

    # Deduplicate
    return list(dict.fromkeys(reasons))


# --------------------------------------------------------------------------- subcommands
def cmd_check_structure(repo: Path, cfg: dict[str, Any]) -> dict[str, Any]:
    errors: list[str] = []
    pm_errs, pm_info = validate_project_map(repo, cfg)
    errors.extend(pm_errs)
    st_errs, st_info = validate_seat_state(repo, cfg)
    errors.extend(st_errs)
    errors.extend(validate_agents_file(repo, cfg))
    rh_errs, unclassified = validate_root_hygiene(repo, cfg)
    errors.extend(rh_errs)

    logs_dir = repo / cfg.get("logs_dir", ".agent/logs")
    if not logs_dir.is_dir():
        errors.append(f"M23: Missing logs directory `{cfg.get('logs_dir', '.agent/logs')}`.")

    return {
        "status": "PASS" if not errors else "FAIL",
        "errors": errors,
        "project_map": pm_info,
        "seat_state": st_info,
        "unclassified_root_md": unclassified,
    }


def cmd_preflight(repo: Path, cfg: dict[str, Any]) -> dict[str, Any]:
    res = cmd_check_structure(repo, cfg)
    errors = list(res["errors"])
    warnings: list[str] = []

    branch = current_branch(repo)
    role = resolve_branch_role(branch, cfg)
    rc, hooks_path, _ = run_git(repo, "config", "--get", "core.hooksPath")
    hooks_path = hooks_path.strip() if rc == 0 else ""
    if hooks_path != ".githooks":
        errors.append(f"M23: `core.hooksPath` is `{hooks_path or '(unset)'}`, expected `.githooks`.")

    # Fallback hash drift check
    fb_path = repo / ".githooks" / "master_guard_fallback.py"
    central_path = Path(cfg["central_cli_path"]) if cfg.get("central_cli_path") else None
    fallback_sync = "N/A"
    if fb_path.is_file():
        fb_sha = sha256_file(fb_path)
        if central_path and central_path.is_file():
            central_sha = sha256_file(central_path)
            if fb_sha == central_sha:
                fallback_sync = "MATCH"
            else:
                fallback_sync = "STALE"
                warnings.append("Vendored `.githooks/master_guard_fallback.py` differs from central CLI; run install_master_guard.py --update-fallback.")
        elif cfg.get("fallback_sha256"):
            fallback_sync = "MATCH" if fb_sha == cfg["fallback_sha256"] else "MODIFIED"
    else:
        warnings.append("Vendored fallback `.githooks/master_guard_fallback.py` not found.")

    drift_pm = commits_since_file(repo, cfg["project_map_file"])
    drift_st = commits_since_file(repo, cfg["seat_state_file"])
    n_cap = int(cfg.get("drift_max_commits", 3))
    if drift_pm is not None and drift_pm >= n_cap:
        warnings.append(f"`{cfg['project_map_file']}` drift is {drift_pm} commits (cap N={n_cap}); next Master commit must update it.")
    if drift_st is not None and drift_st >= n_cap:
        warnings.append(f"`{cfg['seat_state_file']}` drift is {drift_st} commits (cap N={n_cap}); next Master commit must update it.")

    return {
        "status": "READY" if not errors else "BLOCKED",
        "tool_version": TOOL_VERSION,
        "repo": str(repo),
        "branch": branch,
        "role": role,
        "head": head_short_sha(repo),
        "hooks_path": hooks_path,
        "fallback_sync": fallback_sync,
        "drift": {"project_map": drift_pm, "seat_state": drift_st, "cap": n_cap},
        "project_map": res["project_map"],
        "seat_state": res["seat_state"],
        "unclassified_root_md": res["unclassified_root_md"],
        "errors": errors,
        "warnings": warnings,
    }


def cmd_pre_commit(repo: Path, cfg: dict[str, Any]) -> dict[str, Any]:
    if os.environ.get(BYPASS_ENV) == "1":
        print(f"WARNING: OWNER OVERRIDE ACTIVE ({BYPASS_ENV}=1) — Master Guard pre-commit bypassed.", file=sys.stderr)
        return {"status": "BYPASSED", "errors": []}

    errors: list[str] = []
    branch = current_branch(repo)
    role = resolve_branch_role(branch, cfg)

    # 1. M20 protected branch check
    protected = set(cfg.get("protected_branches", ["main", "master"]))
    if branch in protected and os.environ.get(PROTECTED_ENV) != "1":
        errors.append(
            f"M20: commit on protected branch `{branch}` refused. Work on a feature branch; "
            f"Owner override: host env `{PROTECTED_ENV}=1`."
        )

    rows = staged_name_status(repo)
    if not rows:
        return {"status": "PASS" if not errors else "FAIL", "errors": errors}

    staged_files = {p for st, p in rows if st != "D"}
    deleted_files = {p for st, p in rows if st == "D"}

    # 2. M12 conflict markers & Secret hygiene across ALL staged added/modified files (applies to ALL roles incl. Tester)
    for st, rel in rows:
        if st == "D":
            continue
        sec_err = check_secret_filename(rel)
        if sec_err:
            errors.append(sec_err)
        txt = staged_file_text(repo, rel)
        if txt is not None:
            # Skip binary-looking content
            if "\x00" not in txt:
                # Check conflict markers on full staged text; check secrets on newly added lines (or governance docs)
                if CONFLICT_RE.search(txt):
                    errors.append(f"M12: merge conflict marker found in staged file `{rel}`")
                added_only = extract_added_lines_from_staged_diff(repo, rel)
                for kind, regex in FORBIDDEN_SECRET_PATTERNS:
                    if regex.search(added_only):
                        errors.append(f"Secret hygiene: potential {kind} added in `{rel}`")

    # Tester branches (`review/*`) are exempt from Work log & PROJECT_MAP rules
    if role == "tester":
        return {"status": "PASS" if not errors else "FAIL", "role": role, "branch": branch, "errors": errors}

    # 3. Work log anti-fake-compliance (Master & Worker)
    errors.extend(validate_staged_work_log(repo, cfg, rows))

    # Worker branches stop here (no PROJECT_MAP / AI-master-state obligation)
    if role == "worker":
        return {"status": "PASS" if not errors else "FAIL", "role": role, "branch": branch, "errors": errors}

    # 4. Master branch: Drift cap N=3 & 0-drift triggers for PROJECT_MAP.md & seat-state
    pm_rel = cfg["project_map_file"]
    st_rel = cfg["seat_state_file"]
    n_cap = int(cfg.get("drift_max_commits", 3))
    zero_reasons = detect_zero_drift_reasons(repo, cfg, rows)

    drift_pm = commits_since_file(repo, pm_rel)
    drift_st = commits_since_file(repo, st_rel)

    need_pm = bool(zero_reasons) or (drift_pm is not None and drift_pm >= n_cap - 1)
    need_st = bool(zero_reasons) or (drift_st is not None and drift_st >= n_cap - 1)
    # Note: commits_since_file returns commits already on HEAD since last touch.
    # If drift_pm == 2, this new commit would be the 3rd commit (N=3) without updating PROJECT_MAP.md!
    # Wait: let's make semantics crystal clear:
    #   drift_pm = 0 (touched in HEAD) -> next commit is #1 without update (allowed if N=3)
    #   drift_pm = 1 -> next commit is #2 without update (allowed if N=3)
    #   drift_pm = 2 -> next commit is #3 without update -> MUST update on commit #3 (so max drift NEVER reaches 3)!
    # Let's check: commit 1 after touch (drift_pm=0 -> allowed), commit 2 (drift_pm=1 -> allowed), commit 3 (drift_pm=2 -> BLOCKED unless staged!).
    # Wait: if N=3 means "sau tối đa N=3 commit" (i.e. commit 1, 2, 3 allowed? Or blocked AT commit 3?):
    # Our plan says: "cho phép commit 1 & 2 không đụng PROJECT_MAP.md; chặn cứng ở commit thứ 3 nếu chưa cập nhật" -> exact match with `drift >= n_cap - 1` (2 >= 2)!

    if need_pm and pm_rel not in staged_files:
        why = "; ".join(zero_reasons) if zero_reasons else f"drift reached N={n_cap} commits (last updated {drift_pm} commits ago)"
        errors.append(f"M23: `{pm_rel}` must be updated and staged in this commit ({why}).")
    if need_st and st_rel not in staged_files:
        why = "; ".join(zero_reasons) if zero_reasons else f"drift reached N={n_cap} commits (last updated {drift_st} commits ago)"
        errors.append(f"M21/M23: `{st_rel}` must be updated and staged in this commit ({why}).")

    # 5. Structure validation on staged governance files & Root Hygiene
    pm_text = staged_file_text(repo, pm_rel) if pm_rel in staged_files else None
    if pm_rel in staged_files or need_pm:
        pm_errs, _ = validate_project_map(
            repo,
            cfg,
            content_override=pm_text,
            staged_paths=staged_files,
            deleted_paths=deleted_files,
        )
        errors.extend(pm_errs)

    st_text = staged_file_text(repo, st_rel) if st_rel in staged_files else None
    if st_rel in staged_files or need_st:
        st_errs, _ = validate_seat_state(repo, cfg, content_override=st_text)
        errors.extend(st_errs)

    ag_rel = cfg["agents_file"]
    if ag_rel in staged_files or not (repo / ag_rel).is_file():
        ag_text = staged_file_text(repo, ag_rel) if ag_rel in staged_files else None
        errors.extend(validate_agents_file(repo, cfg, content_override=ag_text))

    extra_root_md = {p for p in staged_files if "/" not in p and p.lower().endswith(".md")}
    del_root_md = {p for p in deleted_files if "/" not in p and p.lower().endswith(".md")}
    rh_errs, _ = validate_root_hygiene(
        repo,
        cfg,
        project_map_text=pm_text,
        extra_staged_root_md=extra_root_md,
        deleted_root_md=del_root_md,
    )
    errors.extend(rh_errs)

    return {"status": "PASS" if not errors else "FAIL", "role": role, "branch": branch, "errors": errors}


def cmd_close_check(repo: Path, cfg: dict[str, Any], since_ts: float | None = None) -> dict[str, Any]:
    """Choke Point 3a: Session Stop check for commits AND uncommitted code/doc WIP."""
    logs_dir = cfg.get("logs_dir", ".agent/logs").rstrip("/")
    today = datetime.date.today().isoformat()
    log_path = repo / logs_dir / f"{today}.md"
    log_exists = log_path.is_file()
    log_text = log_path.read_text(encoding="utf-8-sig") if log_exists else ""
    log_mtime = log_path.stat().st_mtime if log_exists else 0.0
    valid_blocks = [b for b in parse_work_blocks(log_text) if not validate_work_block_fields(b["raw"])[0]]

    reasons: list[str] = []
    reminders: list[str] = []

    # (a) New commits since session start
    if since_ts is not None and has_head(repo):
        rc, last, _ = run_git(repo, "log", "-1", f"--since=@{int(since_ts)}", "--format=%ct %h %s")
        last = last.strip()
        if rc == 0 and last:
            ct_s, rest = last.split(" ", 1)
            ct = int(ct_s)
            # Accept if today's log has a valid 5-field Work block modified >= commit time OR committed in that commit
            commit_files_rc, cfiles, _ = run_git(repo, "show", "--pretty=", "--name-only", "HEAD")
            log_rel_today = f"{logs_dir}/{today}.md"
            committed_with_log = commit_files_rc == 0 and log_rel_today in {f.strip() for f in cfiles.splitlines()}
            if not valid_blocks or (not committed_with_log and log_mtime < ct):
                reasons.append(
                    f"Session committed ({rest}) without a valid 5-field `Work` entry in `{log_rel_today}`."
                )

    # (b) Uncommitted code/doc WIP
    rc, status_out, _ = run_git(repo, "status", "--porcelain")
    dirty_non_gov: list[str] = []
    max_wip_mtime = 0.0
    st_rel = cfg["seat_state_file"]
    if rc == 0:
        for line in status_out.splitlines():
            if len(line) < 4:
                continue
            rel = line[3:].strip().strip('"').replace("\\", "/")
            if rel.startswith(logs_dir + "/") or rel == st_rel:
                continue
            dirty_non_gov.append(rel)
            fp = repo / rel
            if fp.is_file():
                max_wip_mtime = max(max_wip_mtime, fp.stat().st_mtime)

    if dirty_non_gov:
        tokens = build_changed_tokens(dirty_non_gov)
        has_matching_wip_log = False
        if valid_blocks and log_mtime >= max_wip_mtime - 2.0:
            last_raw = valid_blocks[-1]["raw"].lower()
            if any(tok in last_raw for tok in tokens):
                has_matching_wip_log = True
        if not has_matching_wip_log:
            sample = ", ".join(dirty_non_gov[:5])
            reasons.append(
                f"Uncommitted WIP detected ({len(dirty_non_gov)} file(s): {sample}) without a fresh 5-field "
                f"`Work` entry in `{logs_dir}/{today}.md` referencing the WIP."
            )
        # Check `## Dở dang` reminder in seat-state file
        st_path = repo / st_rel
        st_text = st_path.read_text(encoding="utf-8-sig") if st_path.is_file() else ""
        if "## Dở dang" not in st_text and "## Do dang" not in st_text:
            reminders.append(f"WIP remains uncommitted: record stopping point under `## Dở dang` in `{st_rel}` (keep <= {cfg.get('state_max_lines', 40)} lines).")

    return {
        "status": "BLOCK" if reasons else "OK",
        "reasons": reasons,
        "reminders": reminders,
        "dirty_files": dirty_non_gov,
        "valid_work_entries_today": len(valid_blocks),
    }


def cmd_release_check(repo: Path, cfg: dict[str, Any], version: str | None = None) -> dict[str, Any]:
    """Choke Point 3b: Release Gate before packaging a deliverable."""
    res = cmd_check_structure(repo, cfg)
    errors = list(res["errors"])

    # 1. Clean working tree required
    rc, status_out, _ = run_git(repo, "status", "--porcelain")
    dirty = [line.strip() for line in status_out.splitlines() if line.strip()] if rc == 0 else []
    if dirty:
        errors.append(f"Release Gate (M23): working tree is dirty ({len(dirty)} uncommitted path(s)). Commit before building.")

    # 2. Check no forbidden secret files anywhere in tracked files
    rc_ls, ls_out, _ = run_git(repo, "ls-files")
    if rc_ls == 0:
        for rel in ls_out.splitlines():
            sec_err = check_secret_filename(rel.strip())
            if sec_err:
                errors.append(sec_err)

    # 3. PROJECT_MAP.md & seat-state must have 0 drift at HEAD (or Snapshot contains HEAD SHA) & match --version
    sha = head_short_sha(repo)
    pm_rel = cfg["project_map_file"]
    st_rel = cfg["seat_state_file"]
    pm_drift = commits_since_file(repo, pm_rel)
    st_drift = commits_since_file(repo, st_rel)
    pm_path = repo / pm_rel
    if pm_path.is_file():
        pm_text = pm_path.read_text(encoding="utf-8-sig")
        m_sec1 = re.search(r"(?ms)^##\s+1\..*?(?=^##\s+2\.|\Z)", pm_text)
        sec1 = m_sec1.group(0) if m_sec1 else pm_text
        if pm_drift is None or (pm_drift > 0 and (not sha or sha not in sec1)):
            errors.append(
                f"Release Gate (M23): `{pm_rel}` has drift={pm_drift} commits (must be updated at HEAD or reference `{sha}` in §1 Snapshot)."
            )
        if st_drift is None or st_drift > 0:
            errors.append(f"Release Gate (M21/M23): `{st_rel}` has drift={st_drift} commits (must be updated at HEAD before release).")
        if version:
            ver_clean = version.strip().lstrip("vV")
            if ver_clean and ver_clean not in sec1:
                errors.append(f"Release Gate (M23): `{pm_rel}` §1 Snapshot does not match release version `{version}`.")

    # 4. HEAD commit must have a valid 5-field Work entry in .agent/logs/
    logs_dir = cfg.get("logs_dir", ".agent/logs").rstrip("/")
    if has_head(repo):
        rc_d, head_date, _ = run_git(repo, "log", "-1", "--format=%cs", "HEAD")
        head_date = head_date.strip()
        today = datetime.date.today().isoformat()
        candidate_logs = [repo / logs_dir / f"{today}.md"]
        if head_date and head_date != today:
            candidate_logs.append(repo / logs_dir / f"{head_date}.md")
        found_valid = False
        for lp in candidate_logs:
            if lp.is_file():
                blocks = parse_work_blocks(lp.read_text(encoding="utf-8-sig"))
                if any(not validate_work_block_fields(b["raw"])[0] for b in blocks):
                    found_valid = True
                    break
        if not found_valid:
            errors.append(f"Release Gate (M23): no valid 5-field `Work` entry found in `{logs_dir}/` for release date `{head_date or today}`.")

    return {
        "status": "PASS" if not errors else "FAIL",
        "head": sha,
        "version": version or "",
        "dirty_count": len(dirty),
        "errors": errors,
    }


# --------------------------------------------------------------------------- CLI
def print_human(cmd: str, data: dict[str, Any]) -> None:
    status = data.get("status", "UNKNOWN")
    print(f"MASTER GUARD [{cmd}] — STATUS: {status}")
    for k in ("repo", "branch", "role", "head", "hooks_path", "fallback_sync", "version"):
        if data.get(k):
            print(f"  {k}: {data[k]}")
    if "drift" in data:
        d = data["drift"]
        print(f"  drift: PROJECT_MAP={d['project_map']} · seat_state={d['seat_state']} (cap N={d['cap']})")
    if "project_map" in data and isinstance(data["project_map"], dict):
        pm = data["project_map"]
        print(f"  project_map: sections={len(pm.get('sections', []))}/7 · checked_paths={pm.get('checked_paths', 0)} · broken={len(pm.get('broken_paths', []))}")
    if "seat_state" in data and isinstance(data["seat_state"], dict):
        st = data["seat_state"]
        print(f"  seat_state: {st.get('lines', 0)}/{st.get('max_lines', 40)} lines")
    for w in data.get("warnings", []):
        print(f"  [WARN] {w}")
    for r in data.get("reminders", []):
        print(f"  [REMINDER] {r}")
    for e in data.get("errors", []) + data.get("reasons", []):
        print(f"  [FAIL] {e}", file=sys.stderr)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Master Governance Guard (3-choke-point zero-trust enforcer)")
    sub = parser.add_subparsers(dest="cmd", required=True)

    for name in ("preflight", "pre-commit", "check-structure"):
        p = sub.add_parser(name)
        p.add_argument("--repo", default=".", help="Path inside git repository")
        p.add_argument("--json", action="store_true", help="Output JSON")

    p_close = sub.add_parser("close-check")
    p_close.add_argument("--repo", default=".")
    p_close.add_argument("--since-ts", type=float, default=None)
    p_close.add_argument("--json", action="store_true")

    p_rel = sub.add_parser("release-check")
    p_rel.add_argument("--repo", default=".")
    p_rel.add_argument("--version", default=None)
    p_rel.add_argument("--json", action="store_true")

    args = parser.parse_args(argv)
    try:
        repo = find_repo_root(Path(args.repo).resolve())
        cfg = load_config(repo)
    except Exception as exc:
        out = {"status": "ERROR", "errors": [str(exc)]}
        if getattr(args, "json", False):
            print(json.dumps(out, ensure_ascii=False, indent=2))
        else:
            print(f"[FAIL] {exc}", file=sys.stderr)
        return 1

    if args.cmd == "preflight":
        data = cmd_preflight(repo, cfg)
        ok = data["status"] == "READY"
    elif args.cmd == "pre-commit":
        data = cmd_pre_commit(repo, cfg)
        ok = data["status"] in ("PASS", "BYPASSED")
    elif args.cmd == "close-check":
        data = cmd_close_check(repo, cfg, since_ts=args.since_ts)
        ok = data["status"] == "OK"
    elif args.cmd == "release-check":
        data = cmd_release_check(repo, cfg, version=args.version)
        ok = data["status"] == "PASS"
    else:
        data = cmd_check_structure(repo, cfg)
        ok = data["status"] == "PASS"

    if args.json:
        print(json.dumps(data, ensure_ascii=False, indent=2))
    else:
        print_human(args.cmd, data)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
