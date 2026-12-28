#!/usr/bin/env python3
"""Automated tests for NexShell Semantic Versioning, synchronization, and release workflow."""

from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path

from scripts import validate_changelog
from scripts.version_manager import (
    ROOT,
    SemVer,
    check_version_sync,
    is_docs_only_change,
    promote_changelog,
    read_versions,
    write_synced_version,
)


def make_fixture_repo(base: Path, version: str = "1.0.0", unreleased: str = "### Added\n- Smart review cards.") -> None:
    (base / "frontend").mkdir(parents=True, exist_ok=True)
    (base / "src-tauri").mkdir(parents=True, exist_ok=True)

    (base / "Cargo.toml").write_text(
        f"""[workspace]
members = ["src-tauri"]

[workspace.package]
version = "{version}"
edition = "2021"
""",
        encoding="utf-8",
    )
    (base / "frontend" / "package.json").write_text(
        json.dumps({"name": "nexshell-frontend", "version": version}, indent=2) + "\n",
        encoding="utf-8",
    )
    (base / "frontend" / "package-lock.json").write_text(
        json.dumps(
            {
                "name": "nexshell-frontend",
                "version": version,
                "lockfileVersion": 3,
                "packages": {"": {"name": "nexshell-frontend", "version": version}},
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    (base / "src-tauri" / "tauri.conf.json").write_text(
        json.dumps({"productName": "NexShell", "version": version}, indent=2) + "\n",
        encoding="utf-8",
    )
    (base / "CHANGELOG.md").write_text(
        f"""# Changelog

## [Unreleased]

{unreleased}

## [1.0.0] - 2026-12-25

### Added
- Initial stable release.
""",
        encoding="utf-8",
    )


class SemanticVersioningTests(unittest.TestCase):
    def test_patch_increments(self) -> None:
        v = SemVer.parse("1.0.0")
        self.assertEqual(str(v.bump("patch")), "1.0.1")
        self.assertEqual(str(v.bump("patch").bump("patch")), "1.0.2")
        self.assertEqual(str(SemVer.parse("1.2.9").bump("patch")), "1.2.10")

    def test_minor_increments_and_resets_patch(self) -> None:
        self.assertEqual(str(SemVer.parse("1.0.0").bump("minor")), "1.1.0")
        self.assertEqual(str(SemVer.parse("1.0.3").bump("minor")), "1.1.0")
        self.assertEqual(str(SemVer.parse("1.1.7").bump("minor")), "1.2.0")

    def test_major_increments_and_resets_minor_and_patch(self) -> None:
        self.assertEqual(str(SemVer.parse("1.0.0").bump("major")), "2.0.0")
        self.assertEqual(str(SemVer.parse("1.2.5").bump("major")), "2.0.0")
        self.assertEqual(str(SemVer.parse("2.9.9").bump("major")), "3.0.0")

    def test_rejects_invalid_semver_strings(self) -> None:
        for bad in ("1.0", "1.0.0.0", "01.0.0", "v1.2", "latest", "1.a.0", ""):
            with self.assertRaises(ValueError):
                SemVer.parse(bad)

    def test_version_synchronization_and_mismatch_detection(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            make_fixture_repo(root, "1.0.0")

            self.assertEqual(str(check_version_sync(root, tag="v1.0.0")), "1.0.0")

            # Bump minor -> 1.1.0 across all 4 files
            target = check_version_sync(root).bump("minor")
            write_synced_version(target, root=root)
            versions = read_versions(root)
            self.assertEqual(set(versions.values()), {"1.1.0"})
            self.assertEqual(str(check_version_sync(root, tag="v1.1.0")), "1.1.0")

            # Tag mismatch fails
            with self.assertRaises(ValueError):
                check_version_sync(root, tag="v1.0.0")

            # Tag missing leading v fails
            with self.assertRaises(ValueError):
                check_version_sync(root, tag="1.1.0")

            # Out-of-sync tauri.conf.json fails
            tauri_path = root / "src-tauri" / "tauri.conf.json"
            tauri_path.write_text(json.dumps({"version": "1.0.9"}), encoding="utf-8")
            with self.assertRaises(ValueError):
                check_version_sync(root)

    def test_changelog_promotion_and_validation(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            make_fixture_repo(root, "1.0.0")

            promote_changelog(SemVer(1, 1, 0), release_date="2026-12-27", root=root)
            text = (root / "CHANGELOG.md").read_text(encoding="utf-8")
            sections = validate_changelog.parse_sections(text)
            self.assertIn("Unreleased", sections)
            self.assertEqual(sections["Unreleased"][1], "")
            self.assertIn("1.1.0", sections)
            self.assertIn("Smart review cards", sections["1.1.0"][1])
            self.assertIn("1.0.0", sections)

            # Promoting again with empty [Unreleased] must fail
            with self.assertRaises(ValueError):
                promote_changelog(SemVer(1, 1, 1), release_date="2026-12-28", root=root)

            # Duplicate version promotion must fail even with non-empty [Unreleased]
            (root / "CHANGELOG.md").write_text(
                text.replace("## [Unreleased]\n", "## [Unreleased]\n\n### Fixed\n- Patch fix.\n", 1),
                encoding="utf-8",
            )
            with self.assertRaises(ValueError):
                promote_changelog(SemVer(1, 1, 0), release_date="2026-12-28", root=root)

    def test_docs_only_detection(self) -> None:
        self.assertTrue(is_docs_only_change(["README.md", "docs/RELEASING.md", "CHANGELOG.md"]))
        self.assertTrue(is_docs_only_change(["docs/screenshots/demo.png", "CONTRIBUTING.md"]))
        self.assertFalse(is_docs_only_change(["README.md", "crates/nexshell-academy/src/lib.rs"]))
        self.assertFalse(is_docs_only_change(["frontend/src/App.tsx"]))
        self.assertFalse(is_docs_only_change(["Cargo.toml"]))

    def test_verify_release_payload_validation(self) -> None:
        from scripts.verify_release import (
            allowed_asset_names,
            required_asset_names,
            validate_directory,
            validate_release_payload,
        )

        tag = "v1.2.0"
        expected_required = required_asset_names(tag)
        self.assertEqual(len(expected_required), 8)
        self.assertEqual(allowed_asset_names(tag), set(expected_required))

        valid_assets = [{"name": name, "size": 1024} for name in expected_required]

        valid_payload = {
            "tagName": tag,
            "isDraft": False,
            "url": f"https://github.com/Aswany-dev/NexShell/releases/tag/{tag}",
            "assets": valid_assets,
        }
        self.assertEqual(validate_release_payload(valid_payload, tag), [])

        # Draft release must fail
        draft_payload = dict(valid_payload, isDraft=True)
        self.assertTrue(any("draft" in e.lower() for e in validate_release_payload(draft_payload, tag)))

        # Missing required Windows installer must fail
        missing_exe = dict(
            valid_payload,
            assets=[a for a in valid_assets if a["name"] != f"NexShell-{tag}-windows-x64-setup.exe"],
        )
        self.assertTrue(any("windows-x64-setup.exe" in e for e in validate_release_payload(missing_exe, tag)))

        # Empty (0 byte) signature must fail
        empty_sig = dict(
            valid_payload,
            assets=[
                {"name": a["name"], "size": 0 if a["name"] == "update-manifest.json.sig" else a["size"]}
                for a in valid_assets
            ],
        )
        self.assertTrue(any("empty" in e.lower() for e in validate_release_payload(empty_sig, tag)))

        # Missing incremental binary must fail
        no_inc = dict(valid_payload, assets=[a for a in valid_assets if not a["name"].startswith("inc__")])
        no_inc_errors = validate_release_payload(no_inc, tag)
        self.assertTrue(any("inc__nexshell.exe" in e for e in no_inc_errors))
        self.assertTrue(any("inc__nexshell" in e and not e.endswith(".exe") for e in no_inc_errors))

        # Disallowed extra assets must be actively rejected
        for extra_name, expected_reason in (
            ("inc__resources__content__lessons__level1_foundations.json", "lesson"),
            ("inc__resources__content__challenges__scenarios.json", "lesson"),
            (f"NexShell-{tag}-windows-x64-portable.zip", "duplicate"),
            ("nexshell.pdb", "debug"),
            ("SHA256SUMS.txt", "auxiliary"),
        ):
            extra_payload = dict(valid_payload, assets=valid_assets + [{"name": extra_name, "size": 512}])
            extra_errors = validate_release_payload(extra_payload, tag)
            self.assertTrue(
                any(extra_name in e and expected_reason in e.lower() for e in extra_errors),
                f"Expected '{extra_name}' to be rejected with '{expected_reason}', got: {extra_errors}",
            )

        # Pre-publish staging directory validation (--dir mode)
        with tempfile.TemporaryDirectory() as tmp:
            stage_dir = Path(tmp)
            for name in expected_required:
                (stage_dir / name).write_bytes(b"ok")
            self.assertEqual(validate_directory(stage_dir, tag), [])

            # Adding an individual lesson JSON into staging must fail
            (stage_dir / "inc__resources__content__lessons__level1_foundations.json").write_bytes(b"{}")
            dir_errors = validate_directory(stage_dir, tag)
            self.assertTrue(any("disallowed" in e.lower() for e in dir_errors))

    def test_generate_release_notes_policy(self) -> None:
        from scripts.generate_release_notes import build_release_notes

        sample_changelog = """# Changelog

## [Unreleased]

## [1.3.0] - 2026-12-29

### Added
- **Quick Palette** (`frontend/src/QuickPalette.tsx`, `App.tsx`): Launch commands faster from anywhere. Includes extra internal commentary that should not bloat the bullet.
  - Sub-bullet implementation detail that must be omitted.
- **Verification Screenshots**: Captured screenshots in artifacts.

### Fixed
- **Clipboard Paste** (`Terminal.tsx`): Prevented duplicate lines when pasting multi-line text.

## [1.2.0] - 2026-12-28

### Added
- Previous release item.
"""
        notes = build_release_notes("v1.3.0", sample_changelog)
        self.assertIn("## What's New", notes)
        self.assertIn("## Bug Fixes", notes)
        self.assertIn("## Downloads", notes)
        # Empty section (Improvements) must be omitted
        self.assertNotIn("## Improvements", notes)
        # Internal sub-bullets, file lists, and verification-only bullets must be omitted
        self.assertNotIn("QuickPalette.tsx", notes)
        self.assertNotIn("Sub-bullet implementation detail", notes)
        self.assertNotIn("Verification Screenshots", notes)
        # Only primary Windows and Linux downloads listed
        self.assertIn("`NexShell-v1.3.0-windows-x64-setup.exe`", notes)
        self.assertIn("`NexShell-v1.3.0-linux-x64.tar.gz`", notes)
        self.assertNotIn("portable.zip", notes)

        # Live CHANGELOG.md must generate concise notes for the current version
        live_version = str(check_version_sync(ROOT))
        live_notes = build_release_notes(
            f"v{live_version}",
            (ROOT / "CHANGELOG.md").read_text(encoding="utf-8"),
        )
        self.assertIn("## Downloads", live_notes)
        self.assertLess(len(live_notes), 2500)

    def test_live_repository_version_sync_and_release_workflow_guards(self) -> None:
        # Live repo must always be synchronized
        current = check_version_sync(ROOT)
        self.assertGreaterEqual(current.major, 1)

        release_yml = (ROOT / ".github" / "workflows" / "release.yml").read_text(encoding="utf-8")
        # Permanent policy: automatic main-branch release detection with duplicate-release guard
        self.assertIn("branches:\n      - main", release_yml)
        self.assertIn('"v*.*.*"', release_yml)
        self.assertIn("should_release", release_yml)
        self.assertIn("draft: false", release_yml)
        self.assertIn("verify-release:", release_yml)
        self.assertIn("scripts/verify_release.py", release_yml)
        # Mandatory quality, security, and minimal-release policy gates
        for required_snippet in (
            "cargo test --workspace",
            "npm run lint",
            "npm run typecheck",
            "npm run build",
            "scripts/validate_changelog.py",
            "scripts/version_manager.py",
            "scripts/generate_release_notes.py",
            'scripts/verify_release.py --tag "$TAG" --dir final-assets',
            "--require-signature",
            "nexshell-manifest-gen --verify",
            "NEXSHELL_SIGNING_KEY",
            "dry_run",
        ):
            self.assertIn(required_snippet, release_yml)

        # Disallowed release bloat must not be re-introduced into release.yml
        for forbidden_snippet in (
            "windows-x64-portable.zip",
            "content/lessons",
            "content/challenges",
            "SHA256SUMS",
        ):
            self.assertNotIn(forbidden_snippet, release_yml)


if __name__ == "__main__":
    unittest.main()
