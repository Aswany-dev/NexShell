#!/usr/bin/env python3
"""Authoritative Semantic Versioning & synchronization manager for NexShell.

Synchronizes the single project version across:
  - Cargo.toml ([workspace.package].version)
  - frontend/package.json ("version")
  - frontend/package-lock.json ("version" and packages[""]."version")
  - src-tauri/tauri.conf.json ("version")
And optionally promotes CHANGELOG.md [Unreleased] into a dated release section.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import re
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
STRICT_SEMVER_RE = re.compile(r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$")
CARGO_WORKSPACE_VER_RE = re.compile(
    r'(^\[workspace\.package\][^\[]*?^version\s*=\s*")([^"]+)(")',
    re.MULTILINE | re.DOTALL,
)
RELEASE_HEADING_RE = re.compile(
    r"^## \[(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)\] - (\d{4}-\d{2}-\d{2})\s*$"
)
DOCS_ONLY_EXTENSIONS = {".md", ".txt", ".png", ".jpg", ".jpeg", ".gif", ".svg"}
DOCS_ONLY_PREFIXES = ("docs/", ".github/ISSUE_TEMPLATE/", ".github/PULL_REQUEST_TEMPLATE")
DOCS_ONLY_FILES = {
    "README.md",
    "CHANGELOG.md",
    "CONTRIBUTING.md",
    "CODE_OF_CONDUCT.md",
    "SECURITY.md",
    "LICENSE",
}


@dataclass(frozen=True)
class SemVer:
    major: int
    minor: int
    patch: int

    @classmethod
    def parse(cls, value: str) -> "SemVer":
        raw = value.strip().removeprefix("v")
        m = STRICT_SEMVER_RE.match(raw)
        if not m:
            raise ValueError(
                f"Invalid Semantic Version '{value}'. Expected strict MAJOR.MINOR.PATCH (e.g. 1.1.0)."
            )
        return cls(int(m.group(1)), int(m.group(2)), int(m.group(3)))

    def bump(self, kind: str) -> "SemVer":
        if kind == "patch":
            return SemVer(self.major, self.minor, self.patch + 1)
        if kind == "minor":
            return SemVer(self.major, self.minor + 1, 0)
        if kind == "major":
            return SemVer(self.major + 1, 0, 0)
        raise ValueError(f"Unknown bump kind '{kind}'. Expected patch, minor, or major.")

    def __str__(self) -> str:
        return f"{self.major}.{self.minor}.{self.patch}"

    @property
    def tag(self) -> str:
        return f"v{self}"


def is_docs_only_change(changed_paths: list[str]) -> bool:
    """Returns True when every changed path is documentation/community metadata only."""
    cleaned = [p.strip().lstrip("./") for p in changed_paths if p.strip()]
    if not cleaned:
        return True
    for path in cleaned:
        if path in DOCS_ONLY_FILES:
            continue
        if any(path.startswith(prefix) for prefix in DOCS_ONLY_PREFIXES):
            continue
        if path.startswith("assets/branding/") and Path(path).suffix.lower() in DOCS_ONLY_EXTENSIONS:
            continue
        return False
    return True


def read_versions(root: Path = ROOT) -> dict[str, str]:
    """Reads all authoritative version locations in the repository."""
    versions: dict[str, str] = {}

    cargo_path = root / "Cargo.toml"
    cargo_text = cargo_path.read_text(encoding="utf-8")
    m = CARGO_WORKSPACE_VER_RE.search(cargo_text)
    if not m:
        raise ValueError(f"Could not find [workspace.package] version in {cargo_path}")
    versions["Cargo.toml"] = m.group(2)

    pkg_path = root / "frontend" / "package.json"
    pkg_data = json.loads(pkg_path.read_text(encoding="utf-8"))
    pkg_ver = pkg_data.get("version")
    if not isinstance(pkg_ver, str) or not pkg_ver:
        raise ValueError(f"Missing 'version' in {pkg_path}")
    versions["frontend/package.json"] = pkg_ver

    lock_path = root / "frontend" / "package-lock.json"
    if lock_path.exists():
        lock_data = json.loads(lock_path.read_text(encoding="utf-8"))
        lock_ver = lock_data.get("version")
        root_pkg_ver = lock_data.get("packages", {}).get("", {}).get("version")
        if not isinstance(lock_ver, str) or not lock_ver:
            raise ValueError(f"Missing top-level 'version' in {lock_path}")
        versions["frontend/package-lock.json"] = lock_ver
        if isinstance(root_pkg_ver, str) and root_pkg_ver:
            versions['frontend/package-lock.json:packages[""]'] = root_pkg_ver

    tauri_path = root / "src-tauri" / "tauri.conf.json"
    tauri_data = json.loads(tauri_path.read_text(encoding="utf-8"))
    tauri_ver = tauri_data.get("version")
    if not isinstance(tauri_ver, str) or not tauri_ver:
        raise ValueError(f"Missing 'version' in {tauri_path}")
    versions["src-tauri/tauri.conf.json"] = tauri_ver

    return versions


def check_version_sync(root: Path = ROOT, tag: str | None = None) -> SemVer:
    """Verifies that every tracked manifest carries the exact same valid SemVer."""
    versions = read_versions(root)
    unique = set(versions.values())
    if len(unique) != 1:
        details = ", ".join(f"{k}={v}" for k, v in versions.items())
        raise ValueError(f"Version mismatch detected: {details}")

    current = SemVer.parse(next(iter(unique)))

    if tag is not None:
        if not tag.startswith("v"):
            raise ValueError(f"Release tag '{tag}' must begin with 'v' (e.g. v{current}).")
        parsed_tag = SemVer.parse(tag)
        if parsed_tag != current:
            raise ValueError(
                f"Release tag '{tag}' does not match synchronized repository version '{current}'."
            )

    return current


def write_synced_version(target: SemVer, root: Path = ROOT, dry_run: bool = False) -> list[str]:
    """Writes the target SemVer to all synchronized version files."""
    ver_str = str(target)
    updated: list[str] = []

    # 1. Cargo.toml ([workspace.package].version)
    cargo_path = root / "Cargo.toml"
    cargo_text = cargo_path.read_text(encoding="utf-8")
    new_cargo, count = CARGO_WORKSPACE_VER_RE.subn(rf"\g<1>{ver_str}\g<3>", cargo_text, count=1)
    if count != 1:
        raise ValueError(f"Failed to update [workspace.package] version in {cargo_path}")
    if not dry_run:
        cargo_path.write_text(new_cargo, encoding="utf-8")
    updated.append("Cargo.toml")

    # 2. frontend/package.json
    pkg_path = root / "frontend" / "package.json"
    pkg_data = json.loads(pkg_path.read_text(encoding="utf-8"))
    pkg_data["version"] = ver_str
    if not dry_run:
        pkg_path.write_text(json.dumps(pkg_data, indent=2) + "\n", encoding="utf-8")
    updated.append("frontend/package.json")

    # 3. frontend/package-lock.json
    lock_path = root / "frontend" / "package-lock.json"
    if lock_path.exists():
        lock_data = json.loads(lock_path.read_text(encoding="utf-8"))
        lock_data["version"] = ver_str
        if isinstance(lock_data.get("packages"), dict) and "" in lock_data["packages"]:
            lock_data["packages"][""]["version"] = ver_str
        if not dry_run:
            lock_path.write_text(json.dumps(lock_data, indent=2) + "\n", encoding="utf-8")
        updated.append("frontend/package-lock.json")

    # 4. src-tauri/tauri.conf.json
    tauri_path = root / "src-tauri" / "tauri.conf.json"
    tauri_data = json.loads(tauri_path.read_text(encoding="utf-8"))
    tauri_data["version"] = ver_str
    if not dry_run:
        tauri_path.write_text(json.dumps(tauri_data, indent=2) + "\n", encoding="utf-8")
    updated.append("src-tauri/tauri.conf.json")

    return updated


def promote_changelog(
    target: SemVer,
    release_date: str | None = None,
    root: Path = ROOT,
    dry_run: bool = False,
) -> str:
    """Moves ## [Unreleased] entries into ## [X.Y.Z] - YYYY-MM-DD and resets [Unreleased]."""
    changelog_path = root / "CHANGELOG.md"
    if not changelog_path.exists():
        raise ValueError("CHANGELOG.md does not exist.")

    date_str = release_date or dt.date.today().isoformat()
    if not re.match(r"^\d{4}-\d{2}-\d{2}$", date_str):
        raise ValueError(f"Invalid release date '{date_str}'. Expected YYYY-MM-DD.")

    text = changelog_path.read_text(encoding="utf-8")
    if re.search(rf"^## \[{re.escape(str(target))}\] - ", text, re.MULTILINE):
        raise ValueError(f"CHANGELOG.md already contains a release section for {target}.")

    marker = "## [Unreleased]"
    idx = text.find(marker)
    if idx == -1:
        raise ValueError("CHANGELOG.md is missing '## [Unreleased]' heading.")

    after_marker = idx + len(marker)
    next_release = re.search(r"^## \[", text[after_marker:], re.MULTILINE)
    if next_release:
        unreleased_body = text[after_marker : after_marker + next_release.start()].strip()
        tail = text[after_marker + next_release.start() :]
    else:
        unreleased_body = text[after_marker:].strip()
        tail = ""

    if not unreleased_body:
        raise ValueError(
            "CHANGELOG.md [Unreleased] section is empty. Add accurate release notes before finalizing a version."
        )

    prefix = text[:idx]
    new_text = (
        f"{prefix}## [Unreleased]\n\n"
        f"## [{target}] - {date_str}\n\n"
        f"{unreleased_body}\n"
    )
    if tail:
        new_text += f"\n{tail}"

    if not dry_run:
        changelog_path.write_text(new_text, encoding="utf-8")
    return new_text


def main() -> int:
    parser = argparse.ArgumentParser(description="NexShell semantic version manager.")
    sub = parser.add_subparsers(dest="cmd", required=True)

    sub.add_parser("current", help="Print the synchronized current version.")

    p_check = sub.add_parser("check", help="Verify all version files are synchronized.")
    p_check.add_argument("--tag", help="Optional git tag (e.g. v1.1.0) to verify against.")

    p_bump = sub.add_parser("bump", help="Increment semantic version (patch, minor, or major).")
    p_bump.add_argument("part", choices=["patch", "minor", "major"])
    p_bump.add_argument(
        "--finalize-changelog",
        action="store_true",
        help="Promote CHANGELOG.md [Unreleased] entries into the new version section.",
    )
    p_bump.add_argument("--date", help="Release date in YYYY-MM-DD format (default: today).")
    p_bump.add_argument("--dry-run", action="store_true", help="Compute without writing files.")

    p_set = sub.add_parser("set", help="Set an explicit MAJOR.MINOR.PATCH version.")
    p_set.add_argument("version", help="Explicit SemVer string (e.g. 1.1.0).")
    p_set.add_argument("--finalize-changelog", action="store_true")
    p_set.add_argument("--date", help="Release date in YYYY-MM-DD format (default: today).")
    p_set.add_argument("--dry-run", action="store_true")

    p_docs = sub.add_parser(
        "is-docs-only",
        help="Exit 0 if all provided paths are documentation-only, else exit 2.",
    )
    p_docs.add_argument("paths", nargs="*")

    args = parser.parse_args()

    try:
        if args.cmd == "current":
            print(check_version_sync())
            return 0

        if args.cmd == "check":
            ver = check_version_sync(tag=args.tag)
            print(f"OK: synchronized version {ver}" + (f" matches {args.tag}" if args.tag else ""))
            return 0

        if args.cmd == "bump":
            current = check_version_sync()
            target = current.bump(args.part)
            files = write_synced_version(target, dry_run=args.dry_run)
            if args.finalize_changelog:
                promote_changelog(target, release_date=args.date, dry_run=args.dry_run)
                files.append("CHANGELOG.md")
            prefix = "[DRY RUN] " if args.dry_run else ""
            print(f"{prefix}{current} -> {target} ({args.part}): {', '.join(files)}")
            return 0

        if args.cmd == "set":
            current = check_version_sync()
            target = SemVer.parse(args.version)
            files = write_synced_version(target, dry_run=args.dry_run)
            if args.finalize_changelog:
                promote_changelog(target, release_date=args.date, dry_run=args.dry_run)
                files.append("CHANGELOG.md")
            prefix = "[DRY RUN] " if args.dry_run else ""
            print(f"{prefix}{current} -> {target}: {', '.join(files)}")
            return 0

        if args.cmd == "is-docs-only":
            if is_docs_only_change(args.paths):
                print("docs-only")
                return 0
            print("code-or-release-impacting")
            return 2

    except ValueError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
