#!/usr/bin/env python3
"""Clean-room and de-identification safety gate for public repository commits.

Checks tracked/staged files (or working tree) for:
- Forbidden proprietary binaries/archives (.asar, .dll, .exe, .pdb, .msi)
- Personal user home paths (Windows/macOS/Linux with real usernames)
- Raw Windows HID/USB device instance paths containing serials
- Private keys, tokens, API keys, or obvious secret assignments
"""

from __future__ import annotations

import argparse
from pathlib import Path
import re
import subprocess
import sys

FORBIDDEN_EXTS = {
    ".asar",
    ".dll",
    ".exe",
    ".pdb",
    ".msi",
    ".dmp",
    ".sqlite",
    ".db",
    ".pem",
    ".key",
    ".p12",
    ".pfx",
}

SKIP_DIRS = {".git", "target", "node_modules", "dist", "work", "outputs"}
SELF_PATH = "scripts/check-public-safety.py"

PATTERNS: list[tuple[str, re.Pattern[str]]] = [
    (
        "windows-user-path",
        re.compile(r"(?i)[A-Z]:\\Users\\(?!<user>|<name>|example|runneradmin|public\b)[A-Za-z0-9._-]+\\"),
    ),
    (
        "unix-home-path",
        re.compile(r"/(?:home|Users)/(?!<user>|<name>|example|runner|sandbox\b)[A-Za-z0-9._-]+/"),
    ),
    (
        "raw-hid-instance-path",
        re.compile(r"(?i)\\\\\?\\hid#vid_[0-9a-f]{4}&pid_[0-9a-f]{4}#[^\s\"']+"),
    ),
    (
        "private-key-block",
        re.compile(r"-----BEGIN (?:RSA |EC |OPENSSH |DSA )?PRIVATE KEY-----"),
    ),
    (
        "github-token",
        re.compile(r"\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{20,}\b"),
    ),
    (
        "openai-or-sk-token",
        re.compile(r"\bsk-[A-Za-z0-9_-]{20,}\b"),
    ),
    (
        "tailnet-hostname",
        re.compile(r"\b[a-z0-9-]+\.ts\.net\b", re.IGNORECASE),
    ),
    (
        "vendor-binary-reference",
        re.compile(r"(?i)CoolTEK_SDK_[A-Za-z0-9_.-]+\.dll"),
    ),
]


def list_files(root: Path, staged_only: bool) -> list[Path]:
    if staged_only:
        out = subprocess.check_output(
            ["git", "-C", str(root), "diff", "--cached", "--name-only", "-z", "--diff-filter=ACMR"],
        )
        # Without -z, git writes names that are not ASCII as quoted escapes.
        return [root / name.decode("utf-8") for name in out.split(b"\0") if name]

    files: list[Path] = []
    for path in root.rglob("*"):
        if not path.is_file():
            continue
        rel_parts = path.relative_to(root).parts
        if any(part in SKIP_DIRS for part in rel_parts):
            continue
        files.append(path)
    return sorted(files)


def scan(root: Path, staged_only: bool) -> list[str]:
    failures: list[str] = []
    for path in list_files(root, staged_only):
        rel = path.relative_to(root).as_posix()
        if path.suffix.lower() in FORBIDDEN_EXTS:
            failures.append(f"FAIL [{rel}]: forbidden binary/archive extension {path.suffix}")
            continue
        if rel == SELF_PATH:
            continue
        try:
            raw = path.read_bytes()
        except OSError as exc:
            failures.append(f"FAIL [{rel}]: unreadable file ({exc})")
            continue
        if b"\x00" in raw[:8192]:
            continue
        text = raw.decode("utf-8", errors="replace")
        for lineno, line in enumerate(text.splitlines(), start=1):
            for rule_name, regex in PATTERNS:
                if regex.search(line):
                    failures.append(f"FAIL [{rel}:{lineno}]: matched safety rule '{rule_name}'")
    return failures


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Public repo clean-room & de-identification gate")
    parser.add_argument("--staged", action="store_true", help="Scan only git staged files")
    args = parser.parse_args(argv)

    root = Path(__file__).resolve().parent.parent
    failures = scan(root, staged_only=args.staged)
    for item in failures:
        print(item)
    print(f"Public safety check: {len(failures)} FAIL")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
