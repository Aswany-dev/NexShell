#!/usr/bin/env python3
"""Generates concise, user-focused GitHub Release notes from CHANGELOG.md.

Permanent NexShell policy:
  - Keep release notes short, scannable (< 30 seconds), and free of technical clutter.
  - Include only: What's New, Improvements, Bug Fixes (omitting empty sections), and Downloads.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

try:
    from scripts.validate_changelog import CHANGELOG_PATH, parse_sections
except ModuleNotFoundError:  # Direct invocation: python3 scripts/generate_release_notes.py
    from validate_changelog import CHANGELOG_PATH, parse_sections

SECTION_MAP: dict[str, str] = {
    "added": "What's New",
    "improved": "Improvements",
    "changed": "Improvements",
    "fixed": "Bug Fixes",
    "security": "Bug Fixes",
}

SECTION_ORDER = ("What's New", "Improvements", "Bug Fixes")
MAX_BULLETS_PER_SECTION = {
    "What's New": 5,
    "Improvements": 4,
    "Bug Fixes": 4,
}
MAX_BULLET_CHARS = 220

# Parenthetical file/module/symbol lists such as (`src-tauri/src/window_mode.rs`, `App.tsx`)
PAREN_CODE_LIST_RE = re.compile(r"\s*\([^()]*`[^`()]+`[^()]*\)")
INTERNAL_BULLET_RE = re.compile(
    r"^\*\*(?:Verification Screenshots|Backward-Compatible .+ Tests|Comprehensive Automated Test Suites)\*\*",
    re.IGNORECASE,
)
TRAILING_STOPWORDS = {
    "and", "or", "with", "without", "for", "to", "in", "on", "of", "the", "a", "an", "via", "from", "by", "as",
}


def _condense_bullet(raw: str) -> str:
    """Cleans a changelog bullet into a short, user-friendly line."""
    text = raw.strip()
    # Remove parenthetical file/code lists like (`src-tauri/src/window_mode.rs`, `App.tsx`)
    text = PAREN_CODE_LIST_RE.sub("", text)
    # Collapse excess whitespace
    text = re.sub(r"\s+", " ", text).strip()

    # Keep only the first sentence when multiple sentences exist
    sentence_match = re.match(r"^(.+?\.)(?:\s+[A-Z].*)$", text)
    if sentence_match and len(sentence_match.group(1)) >= 28:
        text = sentence_match.group(1).strip()

    # Enforce concise length without cutting mid-word or on a dangling connector
    if len(text) > MAX_BULLET_CHARS:
        words = text[: MAX_BULLET_CHARS - 1].rsplit(" ", 1)[0].split()
        while words and words[-1].rstrip(",;:-").lower() in TRAILING_STOPWORDS:
            words.pop()
        cut = " ".join(words).rstrip(",;:-.")
        text = f"{cut}…"

    # Clean up double punctuation like ".."
    text = re.sub(r"\.\.+", ".", text)
    return text


def build_release_notes(tag: str, changelog_text: str) -> str:
    """Builds concise GitHub Release notes for `tag` from `CHANGELOG.md` text."""
    version = tag.removeprefix("v")
    sections = parse_sections(changelog_text)
    if version not in sections:
        raise ValueError(f"CHANGELOG.md does not contain a finalized section for '{version}'")

    _, body = sections[version]
    if not body.strip():
        raise ValueError(f"CHANGELOG.md section for '{version}' is empty")

    grouped: dict[str, list[str]] = {name: [] for name in SECTION_ORDER}
    current_target: str | None = None

    for line in body.splitlines():
        heading_match = re.match(r"^###\s+(.+?)\s*$", line)
        if heading_match:
            raw_heading = heading_match.group(1).strip().lower()
            current_target = SECTION_MAP.get(raw_heading)
            continue

        # Only process top-level bullets; skip indented implementation sub-bullets
        if current_target and line.startswith("- "):
            raw_bullet = line[2:].strip()
            if not raw_bullet or INTERNAL_BULLET_RE.match(raw_bullet):
                continue
            condensed = _condense_bullet(raw_bullet)
            limit = MAX_BULLETS_PER_SECTION[current_target]
            if condensed and condensed not in grouped[current_target] and len(grouped[current_target]) < limit:
                grouped[current_target].append(condensed)

    out_blocks: list[str] = []
    for section_name in SECTION_ORDER:
        bullets = grouped[section_name]
        if not bullets:
            continue
        block = [f"## {section_name}", ""]
        block.extend(f"- {item}" for item in bullets)
        out_blocks.append("\n".join(block))

    downloads = "\n".join(
        [
            "## Downloads",
            "",
            f"- **Windows (x64)**: `NexShell-{tag}-windows-x64-setup.exe`",
            f"- **Linux (x64)**: `NexShell-{tag}-linux-x64.tar.gz`",
        ]
    )
    out_blocks.append(downloads)
    return "\n\n".join(out_blocks) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Generate concise, user-focused GitHub Release notes from CHANGELOG.md."
    )
    parser.add_argument("--tag", required=True, help="Release tag (e.g. v1.2.0)")
    parser.add_argument(
        "--changelog",
        type=Path,
        default=CHANGELOG_PATH,
        help="Path to CHANGELOG.md",
    )
    parser.add_argument(
        "--out",
        type=Path,
        default=None,
        help="Write generated release notes to this path (prints to stdout if omitted)",
    )
    args = parser.parse_args()

    if not args.tag.startswith("v"):
        print(f"ERROR: tag '{args.tag}' must start with 'v'", file=sys.stderr)
        return 1

    try:
        notes = build_release_notes(args.tag, args.changelog.read_text(encoding="utf-8"))
    except Exception as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1

    if args.out is not None:
        args.out.write_text(notes, encoding="utf-8")
        print(f"Generated concise release notes for {args.tag} -> {args.out}")
    else:
        sys.stdout.write(notes)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
