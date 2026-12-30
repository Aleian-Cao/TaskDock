"""Fail-closed pre-commit hook for TaskDock Public Hub.

Blocks common secret formats, forbidden local/credential files, oversized blobs,
and optional machine-local private terms loaded from gitignored
`.githooks/private_terms.local.txt` (if present on disk).
"""

import os
import re
import subprocess
import sys


def get_staged_files():
    res = subprocess.run(
        ["git", "diff", "--cached", "--name-only", "--diff-filter=ACM"],
        capture_output=True,
        text=True,
        check=False,
    )
    if res.returncode != 0:
        sys.stderr.write("ERROR: Could not read staged files.\n")
        return None
    return [line.strip() for line in res.stdout.splitlines() if line.strip()]


def get_staged_blob(path):
    res = subprocess.run(
        ["git", "show", f":{path}"],
        capture_output=True,
        check=False,
    )
    if res.returncode != 0:
        return None
    return res.stdout


def load_local_private_terms():
    """Optionally load machine-local blocklist terms from private_terms.local.txt.

    Each non-empty, non-comment line is treated as a case-insensitive literal substring.
    Returns a list of (line_number, term) tuples.
    """
    hook_dir = os.path.dirname(os.path.abspath(__file__))
    local_file = os.path.join(hook_dir, "private_terms.local.txt")
    if not os.path.isfile(local_file):
        return []
    terms = []
    try:
        with open(local_file, "r", encoding="utf-8") as fh:
            for lineno, raw in enumerate(fh, start=1):
                line = raw.strip()
                if not line or line.startswith("#"):
                    continue
                terms.append((lineno, line))
    except OSError as exc:
        sys.stderr.write(f"ERROR: Could not read {local_file}: {exc}\n")
        return None
    return terms


SECRET_PATTERNS = [
    ("PEM_PRIVATE_KEY", re.compile("-----BEGIN " + r"[A-Z0-9 ]*PRIVATE KEY-----")),
    ("OPENAI_KEY", re.compile(r"\bsk-(?:proj-|live-|test-)?[A-Za-z0-9_-]{24,}\b")),
    ("ANTHROPIC_KEY", re.compile(r"\bsk-ant-[A-Za-z0-9_-]{24,}\b")),
    ("GITHUB_TOKEN", re.compile(r"\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{24,}\b")),
    ("GITHUB_PAT", re.compile(r"\bgithub_pat_[A-Za-z0-9_]{30,}\b")),
    ("GOOGLE_API_KEY", re.compile(r"\bAIza[0-9A-Za-z_-]{30,}\b")),
    ("AWS_ACCESS_KEY", re.compile(r"\bAKIA[0-9A-Z]{16}\b")),
    ("SLACK_TOKEN", re.compile(r"\bxox[baprs]-[0-9A-Za-z-]{12,}\b")),
]

FORBIDDEN_EXTS = (".env", ".pem", ".key", ".p12", ".pfx", ".db", ".sqlite")
FORBIDDEN_NAMES = (
    "local-vars.json",
    "app-config.json",
    ".env",
    "private_terms.local.txt",
)
MAX_FILE_BYTES = 2 * 1024 * 1024


def main():
    files = get_staged_files()
    if files is None:
        return 1

    local_terms = load_local_private_terms()
    if local_terms is None:
        return 1

    errors = []
    for path in files:
        lower = path.lower()
        name = lower.rsplit("/", 1)[-1]
        if name in FORBIDDEN_NAMES or lower.endswith(FORBIDDEN_EXTS):
            errors.append(f"{path}: forbidden filename or extension")
            continue

        blob = get_staged_blob(path)
        if blob is None:
            continue
        if len(blob) > MAX_FILE_BYTES:
            errors.append(f"{path}: exceeds 2 MB limit ({len(blob)} bytes)")
            continue
        if b"\x00" in blob[:4096]:
            continue

        text = blob.decode("utf-8", errors="ignore")
        for label, pat in SECRET_PATTERNS:
            if pat.search(text):
                errors.append(f"{path}: matched secret pattern {label}")

        if local_terms:
            text_lower = text.lower()
            for lineno, needle in local_terms:
                if needle.lower() in text_lower:
                    errors.append(
                        f"{path}: matched local private term (private_terms.local.txt line {lineno})"
                    )

    if errors:
        sys.stderr.write("PRE-COMMIT BLOCKED (TaskDock Public Hub):\n")
        for err in errors:
            sys.stderr.write(f"  - {err}\n")
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
