#!/usr/bin/env python3
"""Verifies a published GitHub Release and its required updater-compatible assets.

Usage:
  python3 scripts/verify_release.py --tag v1.1.0 --repo Aswany-dev/NexShell
  python3 scripts/verify_release.py --tag v1.1.0 --release-json path/to/release.json
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path


def required_asset_names(tag: str) -> list[str]:
    return [
        f"NexShell-{tag}-windows-x64-setup.exe",
        f"NexShell-{tag}-windows-x64-portable.zip",
        f"NexShell-{tag}-linux-x64.tar.gz",
        "update-manifest.json",
        "update-manifest.json.sig",
        "SHA256SUMS.txt",
        "update-manifest-linux-x64.json",
        "update-manifest-linux-x64.json.sig",
        "SHA256SUMS-linux.txt",
    ]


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

    for req in required_asset_names(expected_tag):
        if req not in asset_map:
            errors.append(f"Missing required release asset: {req}")
        elif asset_map[req] <= 0:
            errors.append(f"Required release asset is empty (0 bytes): {req}")

    inc_assets = [name for name in asset_map if name.startswith("inc__")]
    if not inc_assets:
        errors.append("Missing incremental update payload assets (expected at least one 'inc__*' asset).")

    return errors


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
    parser = argparse.ArgumentParser(description="Verify a published NexShell GitHub Release.")
    parser.add_argument("--tag", required=True, help="Expected release tag (e.g. v1.1.0)")
    parser.add_argument("--repo", default="Aswany-dev/NexShell", help="GitHub owner/repo")
    parser.add_argument("--release-json", type=Path, default=None, help="Local JSON file instead of querying gh")
    args = parser.parse_args()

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
    print(f"OK: Verified published release {args.tag} ({len(assets)} assets) {url}".strip())
    return 0


if __name__ == "__main__":
    sys.exit(main())
