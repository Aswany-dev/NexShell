#!/usr/bin/env python3
"""Verifies a NexShell GitHub Release (or local pre-publish staging directory)
against the permanent Minimal, Clean, Professional Release Assets Policy.

Allowed & required assets per release (8 files total):
  User downloads:
    - NexShell-vX.Y.Z-windows-x64-setup.exe   (Windows x64 NSIS installer)
    - NexShell-vX.Y.Z-linux-x64.tar.gz        (Linux x64 package)
  Strictly required updater files:
    - update-manifest.json                    (Windows x64 signed manifest)
    - update-manifest.json.sig                (Windows x64 Ed25519 signature)
    - inc__nexshell.exe                       (Windows x64 incremental binary)
    - update-manifest-linux-x64.json          (Linux x64 signed manifest)
    - update-manifest-linux-x64.json.sig      (Linux x64 Ed25519 signature)
    - inc__nexshell                           (Linux x64 incremental binary)

Any other file (individual lesson/challenge JSONs, duplicate packages, debug symbols,
temporary artifacts, source archives, or extra docs) is actively rejected.

Usage:
  python3 scripts/verify_release.py --tag v1.2.0 --repo Aswany-dev/NexShell
  python3 scripts/verify_release.py --tag v1.2.0 --dir final-assets
  python3 scripts/verify_release.py --tag v1.2.0 --release-json path/to/release.json
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path


def required_asset_names(tag: str) -> list[str]:
    """Exact minimal set of required (and solely allowed) release assets."""
    return [
        f"NexShell-{tag}-windows-x64-setup.exe",
        f"NexShell-{tag}-linux-x64.tar.gz",
        "update-manifest.json",
        "update-manifest.json.sig",
        "inc__nexshell.exe",
        "update-manifest-linux-x64.json",
        "update-manifest-linux-x64.json.sig",
        "inc__nexshell",
    ]


def allowed_asset_names(tag: str) -> set[str]:
    return set(required_asset_names(tag))


def _classify_disallowed_asset(name: str) -> str:
    lower = name.lower()
    if "resources__content" in lower or "lesson" in lower or "challenge" in lower or "scenario" in lower:
        return "educational/lesson content must not be uploaded as separate release assets"
    if lower.endswith((".pdb", ".dsym", ".debug", ".map")):
        return "debug symbols must not be uploaded"
    if lower.endswith("-portable.zip") or lower.endswith(".msi"):
        return "duplicate package/installer must not be uploaded"
    if "sha256sums" in lower or lower.endswith((".md", ".txt", ".log", ".tmp")):
        return "unnecessary auxiliary/temporary file must not be uploaded"
    return "unexpected asset outside the minimal release allowlist"


def validate_asset_map(asset_map: dict[str, int], expected_tag: str) -> list[str]:
    """Validates a filename -> size map against the minimal release asset policy."""
    errors: list[str] = []
    allowed = allowed_asset_names(expected_tag)

    for req in required_asset_names(expected_tag):
        if req not in asset_map:
            errors.append(f"Missing required release asset: {req}")
        elif asset_map[req] <= 0:
            errors.append(f"Required release asset is empty (0 bytes): {req}")

    for name in sorted(asset_map):
        if name not in allowed:
            reason = _classify_disallowed_asset(name)
            errors.append(f"Disallowed release asset '{name}': {reason}")

    return errors


def validate_release_payload(payload: dict, expected_tag: str) -> list[str]:
    """Validates a GitHub Release JSON payload and returns a list of errors (empty = OK)."""
    errors: list[str] = []

    tag_name = payload.get("tagName") or payload.get("tag_name")
    if tag_name != expected_tag:
        errors.append(f"Release tag mismatch: expected '{expected_tag}', got '{tag_name}'.")

    is_draft = payload.get("isDraft")
    if is_draft is None:
        is_draft = payload.get("draft", False)
    if is_draft:
        errors.append(f"Release '{expected_tag}' is still a draft; releases must be published.")

    assets = payload.get("assets") or []
    asset_map: dict[str, int] = {}
    for item in assets:
        name = item.get("name")
        size = item.get("size", 0)
        if isinstance(name, str):
            asset_map[name] = int(size) if isinstance(size, (int, float)) else 0

    errors.extend(validate_asset_map(asset_map, expected_tag))
    return errors


def validate_directory(assets_dir: Path, expected_tag: str) -> list[str]:
    """Validates a local pre-publish staging directory before GitHub Release upload."""
    if not assets_dir.is_dir():
        return [f"Release assets directory does not exist: {assets_dir}"]

    asset_map: dict[str, int] = {}
    for child in sorted(assets_dir.iterdir()):
        if child.is_file():
            asset_map[child.name] = child.stat().st_size
        else:
            return [f"Disallowed non-file entry in release assets directory: {child.name}"]

    return validate_asset_map(asset_map, expected_tag)


def fetch_release_json(repo: str, tag: str) -> dict:
    cmd = [
        "gh",
        "release",
        "view",
        tag,
        "--repo",
        repo,
        "--json",
        "tagName,name,isDraft,url,assets",
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        raise RuntimeError(f"Failed to query GitHub Release '{tag}' in '{repo}': {proc.stderr.strip()}")
    return json.loads(proc.stdout)


def main() -> int:
    parser = argparse.ArgumentParser(description="Verify a NexShell GitHub Release or staging directory.")
    parser.add_argument("--tag", required=True, help="Expected release tag (e.g. v1.2.0)")
    parser.add_argument("--repo", default="Aswany-dev/NexShell", help="GitHub owner/repo")
    parser.add_argument("--dir", type=Path, default=None, help="Verify a local pre-publish assets directory")
    parser.add_argument("--release-json", type=Path, default=None, help="Local JSON file instead of querying gh")
    args = parser.parse_args()

    if args.dir is not None:
        errors = validate_directory(args.dir, args.tag)
        if errors:
            for err in errors:
                print(f"ERROR: {err}", file=sys.stderr)
            return 1
        count = len(required_asset_names(args.tag))
        print(f"OK: Verified pre-publish release directory {args.dir} for {args.tag} ({count} minimal assets)")
        return 0

    try:
        if args.release_json is not None:
            payload = json.loads(args.release_json.read_text(encoding="utf-8"))
        else:
            payload = fetch_release_json(args.repo, args.tag)
    except Exception as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1

    errors = validate_release_payload(payload, args.tag)
    if errors:
        for err in errors:
            print(f"ERROR: {err}", file=sys.stderr)
        return 1

    url = payload.get("url") or payload.get("html_url") or ""
    assets = payload.get("assets") or []
    print(f"OK: Verified published release {args.tag} ({len(assets)} minimal assets) {url}".strip())
    return 0


if __name__ == "__main__":
    sys.exit(main())
