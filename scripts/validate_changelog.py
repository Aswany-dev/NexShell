#!/usr/bin/env python3
"""Automated Keep-a-Changelog & semantic-version consistency validator for NexShell."""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CHANGELOG_PATH = ROOT / "CHANGELOG.md"
CARGO_TOML_PATH = ROOT / "Cargo.toml"
PACKAGE_JSON_PATH = ROOT / "frontend" / "package.json"
PACKAGE_LOCK_PATH = ROOT / "frontend" / "package-lock.json"
TAURI_CONF_PATH = ROOT / "src-tauri" / "tauri.conf.json"

SEMVER_RE = re.compile(r"^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$")
RELEASE_HEADING_RE = re.compile(
    r"^## \[(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)\] - (\d{4}-\d{2}-\d{2})\s*$"
)


def parse_sections(text: str) -> dict[str, tuple[str, str]]:
    """Returns mapping version -> (heading_line, body)."""
    sections: dict[str, tuple[str, str]] = {}
    lines = text.splitlines()
    current_key: str | None = None
    current_heading = ""
    buf: list[str] = []

    def flush() -> None:
        if current_key is not None:
            sections[current_key] = (current_heading, "\n".join(buf).strip())

    for line in lines:
        if line.startswith("## ["):
            flush()
            m_rel = RELEASE_HEADING_RE.match(line)
            if line.strip() == "## [Unreleased]":
                key = "Unreleased"
            elif m_rel:
                key = m_rel.group(1)
            else:
                raise ValueError(f"Invalid changelog section heading: {line!r}")
            if key in sections:
                raise ValueError(f"Duplicate changelog section heading for '{key}'")
            current_key = key
            current_heading = line
            buf = []
        elif current_key is not None:
            buf.append(line)
    flush()
    return sections


def read_cargo_version() -> str:
    text = CARGO_TOML_PATH.read_text(encoding="utf-8")
    m = re.search(r'^\[workspace\.package\].*?^version\s*=\s*"([^"]+)"', text, re.S | re.M)
    if not m:
        raise ValueError("Could not find [workspace.package] version in Cargo.toml")
    return m.group(1)


def read_frontend_version() -> str:
    data = json.loads(PACKAGE_JSON_PATH.read_text(encoding="utf-8"))
    ver = data.get("version")
    if not isinstance(ver, str) or not ver:
        raise ValueError("Could not find version in frontend/package.json")
    return ver


def read_frontend_lock_versions() -> list[tuple[str, str]]:
    if not PACKAGE_LOCK_PATH.exists():
        return []
    data = json.loads(PACKAGE_LOCK_PATH.read_text(encoding="utf-8"))
    out: list[tuple[str, str]] = []
    ver = data.get("version")
    if isinstance(ver, str) and ver:
        out.append(("frontend/package-lock.json", ver))
    root_ver = data.get("packages", {}).get("", {}).get("version")
    if isinstance(root_ver, str) and root_ver:
        out.append(('frontend/package-lock.json:packages[""]', root_ver))
    return out


def read_tauri_version() -> str:
    data = json.loads(TAURI_CONF_PATH.read_text(encoding="utf-8"))
    ver = data.get("version")
    if not isinstance(ver, str) or not ver:
        raise ValueError("Could not find version in src-tauri/tauri.conf.json")
    return ver


def main() -> int:
    parser = argparse.ArgumentParser(description="Validate CHANGELOG.md and version tags.")
    parser.add_argument("--tag", help="Release tag to validate (e.g. v1.0.0)")
    parser.add_argument(
        "--extract-notes",
        help="Write the matched release section notes to the given file path",
    )
    args = parser.parse_args()

    if not CHANGELOG_PATH.exists():
        print("ERROR: CHANGELOG.md is missing", file=sys.stderr)
        return 1

    text = CHANGELOG_PATH.read_text(encoding="utf-8")
    if not text.lstrip().startswith("# Changelog"):
        print("ERROR: CHANGELOG.md must begin with '# Changelog'", file=sys.stderr)
        return 1

    try:
        sections = parse_sections(text)
    except ValueError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1

    if "Unreleased" not in sections:
        print("ERROR: CHANGELOG.md is missing '## [Unreleased]' section", file=sys.stderr)
        return 1

    release_versions = [k for k in sections if k != "Unreleased"]
    if not release_versions:
        print("ERROR: CHANGELOG.md contains no released version sections", file=sys.stderr)
        return 1

    cargo_ver = read_cargo_version()
    frontend_ver = read_frontend_version()
    tauri_ver = read_tauri_version()
    all_versions = [
        ("Cargo.toml", cargo_ver),
        ("frontend/package.json", frontend_ver),
        ("src-tauri/tauri.conf.json", tauri_ver),
        *read_frontend_lock_versions(),
    ]
    if len({v for _, v in all_versions}) != 1:
        summary = ", ".join(f"{name}={ver}" for name, ver in all_versions)
        print(f"ERROR: version mismatch between manifests ({summary})", file=sys.stderr)
        return 1

    if args.tag:
        if not args.tag.startswith("v"):
            print(f"ERROR: release tag '{args.tag}' must start with 'v'", file=sys.stderr)
            return 1
        raw_ver = args.tag.removeprefix("v")
        if not SEMVER_RE.match(raw_ver):
            print(f"ERROR: invalid semver tag '{args.tag}'", file=sys.stderr)
            return 1
        if raw_ver != cargo_ver:
            print(
                f"ERROR: tag '{args.tag}' does not match Cargo.toml/package.json version '{cargo_ver}'",
                file=sys.stderr,
            )
            return 1
        if raw_ver not in sections:
            print(
                f"ERROR: CHANGELOG.md is missing section '## [{raw_ver}] - YYYY-MM-DD'",
                file=sys.stderr,
            )
            return 1
        heading, body = sections[raw_ver]
        if not body.strip():
            print(f"ERROR: CHANGELOG.md section for {raw_ver} is empty", file=sys.stderr)
            return 1
        if args.extract_notes:
            out_path = Path(args.extract_notes)
            out_path.write_text(f"{heading}\n\n{body}\n", encoding="utf-8")
            print(f"Extracted release notes for v{raw_ver} to {out_path}")
        print(f"Validated CHANGELOG.md and version consistency for v{raw_ver}.")
    else:
        print(
            f"Validated CHANGELOG.md ({len(release_versions)} releases; workspace version {cargo_ver})."
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
