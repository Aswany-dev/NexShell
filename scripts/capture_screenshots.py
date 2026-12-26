#!/usr/bin/env python3
"""Captures real NexShell UI screenshots and an animated walkthrough GIF.

Spins up:
  1. A local signed loopback update server (v1.0.0 -> v1.0.1, 3 modified files).
  2. The real Rust `nexshell-preview` bridge exposing AppState.
  3. The built Vite frontend preview server.

No fake mockups are rendered — every frame comes directly from the real React UI
connected to the pure-Rust simulation engine.
"""

from __future__ import annotations

import hashlib
import http.server
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request
from pathlib import Path

from PIL import Image
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parent.parent
SHOTS_DIR = ROOT / "docs" / "screenshots"
PREVIEW_BIN = ROOT / "target" / "debug" / "nexshell-preview"
MANIFEST_GEN_BIN = ROOT / "target" / "debug" / "nexshell-manifest-gen"


def wait_for_port(host: str, port: int, timeout: float = 20.0) -> None:
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            with socket.create_connection((host, port), timeout=0.5):
                return
        except OSError:
            time.sleep(0.15)
    raise RuntimeError(f"Timed out waiting for {host}:{port}")


def free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def build_signed_mock_update(base_tmp: Path) -> tuple[Path, Path, str, str]:
    """Builds a 12-file v1.0.0 install dir and a real Ed25519-signed v1.0.1 release (3 files changed)."""
    install_dir = base_tmp / "install_v100"
    stage_v101 = base_tmp / "stage_v101"
    out_dir = base_tmp / "release_out"
    install_dir.mkdir(parents=True, exist_ok=True)
    stage_v101.mkdir(parents=True, exist_ok=True)

    # Generate real Ed25519 keypair
    keygen = subprocess.run(
        [str(MANIFEST_GEN_BIN), "--keygen"],
        capture_output=True,
        text=True,
        check=True,
    )
    priv_key = ""
    pub_key = ""
    for line in keygen.stdout.splitlines():
        if line.startswith("NEXSHELL_SIGNING_KEY="):
            priv_key = line.split("=", 1)[1].strip()
        elif line.startswith("NEXSHELL_PUBLIC_KEY="):
            pub_key = line.split("=", 1)[1].strip()

    binary_payload = bytes(((i * 31 + 17) % 251) for i in range(256 * 1024))
    files_v100: dict[str, bytes] = {
        "nexshell": binary_payload,
        "resources/content/lessons/level1_foundations.json": b'{"level":1,"v":"1.0.0"}\n' * 40,
        "resources/content/lessons/level2_filesystem.json": b'{"level":2,"v":"1.0.0"}\n' * 45,
        "resources/content/lessons/level3_sysadmin.json": b'{"level":3,"v":"1.0.0"}\n' * 42,
        "resources/content/lessons/level4_power_user.json": b'{"level":4,"v":"1.0.0"}\n' * 38,
        "resources/content/lessons/level5_advanced.json": b'{"level":5,"v":"1.0.0"}\n' * 44,
        "resources/content/lessons/level6_challenges.json": b'{"level":6,"v":"1.0.0"}\n' * 46,
        "resources/content/lessons/level7_tracks_expansion.json": b'{"level":7,"v":"1.0.0"}\n' * 55,
        "resources/content/challenges/scenarios.json": b'{"scenarios":8,"v":"1.0.0"}\n' * 35,
        "docs/COMMANDS.md": b"# Commands v1.0.0\n" * 60,
        "docs/ARCHITECTURE.md": b"# Arch v1.0.0\n" * 40,
        "docs/UPDATER.md": b"# Updater v1.0.0\n" * 35,
    }
    local_records = {}
    for rel, body in files_v100.items():
        p = install_dir / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(body)
        local_records[rel] = {"sha256": sha256_bytes(body), "size": len(body)}
    (install_dir / "installed-manifest.json").write_text(
        json.dumps({"version": "1.0.0", "files": local_records}, indent=2),
        encoding="utf-8",
    )

    files_v101 = dict(files_v100)
    files_v101["resources/content/lessons/level2_filesystem.json"] = (
        b'{"level":2,"v":"1.0.1","note":"updated symlink lab"}\n' * 45
    )
    files_v101["resources/content/lessons/level5_advanced.json"] = (
        b'{"level":5,"v":"1.0.1","note":"clarified awk flags"}\n' * 44
    )
    files_v101["resources/content/challenges/scenarios.json"] = (
        b'{"scenarios":8,"v":"1.0.1","note":"extra nginx hint"}\n' * 35
    )
    for rel, body in files_v101.items():
        p = stage_v101 / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(body)

    update_port = free_port()
    base_url = f"http://127.0.0.1:{update_port}"
    notes_file = base_tmp / "notes.md"
    notes_file.write_text(
        "## [1.0.1] - 2026-12-26\n\n### Improved\n"
        "- Refined symlink lab hint in Level 2 Filesystem.\n"
        "- Clarified awk field separator examples in Level 5.\n"
        "- Added extra diagnostic tip to nginx troubleshooting scenario.\n",
        encoding="utf-8",
    )
    env = dict(os.environ)
    env["NEXSHELL_SIGNING_KEY"] = priv_key
    subprocess.run(
        [
            str(MANIFEST_GEN_BIN),
            "--dir",
            str(stage_v101),
            "--version",
            "1.0.1",
            "--platform",
            "linux-x64",
            "--base-url",
            f"{base_url}/download/v1.0.1",
            "--notes-file",
            str(notes_file),
            "--out",
            str(out_dir),
            "--require-signature",
        ],
        env=env,
        check=True,
    )
    return install_dir, out_dir, base_url, pub_key


def start_update_http_server(out_dir: Path, base_url: str) -> http.server.ThreadingHTTPServer:
    port = int(base_url.rsplit(":", 1)[1])
    manifest_bytes = (out_dir / "update-manifest.json").read_bytes()
    sig_bytes = (out_dir / "update-manifest.json.sig").read_bytes()
    release_json = json.dumps(
        {
            "tag_name": "v1.0.1",
            "html_url": f"{base_url}/releases/tag/v1.0.1",
            "body": "Patch v1.0.1 release",
            "assets": [
                {
                    "name": "update-manifest-linux-x64.json",
                    "browser_download_url": f"{base_url}/download/v1.0.1/update-manifest-linux-x64.json",
                },
                {
                    "name": "update-manifest-linux-x64.json.sig",
                    "browser_download_url": f"{base_url}/download/v1.0.1/update-manifest-linux-x64.json.sig",
                },
            ],
        }
    ).encode("utf-8")

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self) -> None:
            if self.path == "/repos/Aswany-dev/NexShell/releases/latest":
                body, ctype = release_json, "application/json"
            elif self.path.endswith("update-manifest-linux-x64.json") or self.path.endswith(
                "update-manifest.json"
            ):
                body, ctype = manifest_bytes, "application/json"
            elif self.path.endswith(".sig"):
                body, ctype = sig_bytes, "text/plain"
            else:
                self.send_response(404)
                self.end_headers()
                return
            self.send_response(200)
            self.send_header("Content-Type", ctype)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, _fmt: str, *_args: object) -> None:
            pass

    srv = http.server.ThreadingHTTPServer(("127.0.0.1", port), Handler)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv


def api_post(preview_url: str, cmd: str, payload: dict | None = None) -> dict:
    req = urllib.request.Request(
        f"{preview_url}/api/{cmd}",
        data=json.dumps(payload or {}).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=10) as resp:
        return json.loads(resp.read().decode("utf-8"))


def run_cmd_in_terminal(page, text: str) -> None:
    inp = page.locator(".term-input-real").first
    inp.click()
    inp.fill(text)
    inp.press("Enter")
    page.wait_for_timeout(280)


def dismiss_overlays(page) -> None:
    """Close transient toasts/banners so gallery captures don't cover primary UI."""
    try:
        lvl_btn = page.locator('button[aria-label="Dismiss level-up notification"]')
        if lvl_btn.count() > 0:
            lvl_btn.first.click(timeout=600)
            page.wait_for_timeout(120)
    except Exception:
        pass
    for _ in range(5):
        close_btns = page.locator(".ui-toast-close")
        if close_btns.count() == 0:
            break
        try:
            close_btns.first.click(timeout=600)
        except Exception:
            break
        page.wait_for_timeout(80)
    page.wait_for_timeout(200)


def main() -> int:
    if not PREVIEW_BIN.exists() or not MANIFEST_GEN_BIN.exists():
        print("ERROR: build nexshell-preview and nexshell-manifest-gen first.", file=sys.stderr)
        return 1
    SHOTS_DIR.mkdir(parents=True, exist_ok=True)

    tmp_root = Path(tempfile.mkdtemp(prefix="nexshell-shots-"))
    preview_proc = None
    vite_proc = None
    update_srv = None
    try:
        data_dir = tmp_root / "data"
        install_dir, out_dir, update_url, pub_key = build_signed_mock_update(tmp_root)
        update_srv = start_update_http_server(out_dir, update_url)

        preview_port = 4175
        preview_env = dict(os.environ)
        preview_env.update(
            {
                "NEXSHELL_PREVIEW_PORT": str(preview_port),
                "NEXSHELL_PREVIEW_DATA_DIR": str(data_dir),
                "NEXSHELL_PREVIEW_INSTALL_DIR": str(install_dir),
                "NEXSHELL_PREVIEW_UPDATE_BASE_URL": update_url,
                "NEXSHELL_PREVIEW_UPDATE_PUBKEY": pub_key,
            }
        )
        preview_proc = subprocess.Popen(
            [str(PREVIEW_BIN)],
            cwd=str(ROOT),
            env=preview_env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        wait_for_port("127.0.0.1", preview_port)

        vite_port = 4173
        vite_proc = subprocess.Popen(
            [
                "npm",
                "--prefix",
                "frontend",
                "run",
                "preview",
                "--",
                "--host",
                "127.0.0.1",
                "--port",
                str(vite_port),
                "--strictPort",
            ],
            cwd=str(ROOT),
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        wait_for_port("127.0.0.1", vite_port)

        chrome_exec = "/usr/bin/google-chrome" if Path("/usr/bin/google-chrome").exists() else None
        captured_paths: list[Path] = []

        with sync_playwright() as p:
            browser = p.chromium.launch(
                executable_path=chrome_exec,
                headless=True,
                args=["--no-sandbox", "--disable-dev-shm-usage"],
            )
            page = browser.new_page(viewport={"width": 1360, "height": 840})

            # 0. Fresh-profile Welcome & Onboarding hero screenshot (before seeding progress)
            page.goto(f"http://127.0.0.1:{vite_port}", wait_until="networkidle")
            page.wait_for_selector(".welcome-shell", timeout=15000)
            page.wait_for_timeout(450)
            shot = SHOTS_DIR / "welcome-onboarding.png"
            page.screenshot(path=str(shot))
            captured_paths.append(shot)

            # Now seed realistic activity so returning-user views look rich and authentic
            preview_url = f"http://127.0.0.1:{preview_port}"
            boot = api_post(preview_url, "get_bootstrap_state")
            tab_id = boot["tabs"][0]["id"]
            settings = dict(boot["settings"])
            settings["onboarding_completed"] = True
            settings["show_welcome_on_start"] = True
            api_post(preview_url, "update_settings", {"settings": settings})

            for c in [
                "touch script.sh",
                "chmod 755 script.sh",
                "mkdir -p ~/projects/web",
                "echo 'server { listen 80; }' > ~/projects/web/nginx.conf",
                "grep -i listen ~/projects/web/nginx.conf",
                "ls -la",
                "systemctl status nginx",
                "syscheck",
            ]:
                api_post(preview_url, "execute_command", {"tabId": tab_id, "command": c})

            api_post(
                preview_url,
                "create_snapshot",
                {
                    "tabId": tab_id,
                    "name": "Before nginx tuning",
                    "description": "Clean Ubuntu workspace with deploy script ready",
                },
            )

            try:
                detail = api_post(preview_url, "get_lesson_detail", {"lessonId": "l1-intro"})
                answers = [q["correct_index"] for q in detail["assessment"]]
                api_post(preview_url, "submit_assessment", {"lessonId": "l1-intro", "answers": answers})
            except Exception:
                pass

            # Reload into returning-user Home dashboard
            page.reload(wait_until="networkidle")
            page.wait_for_selector(".home-grid", timeout=15000)
            page.wait_for_timeout(450)
            shot = SHOTS_DIR / "welcome-home.png"
            page.screenshot(path=str(shot))
            captured_paths.append(shot)

            # 1. Terminal Workspace + Smart Error + Learn While Typing
            page.keyboard.press("Control+1")
            page.wait_for_selector(".term-input-real", timeout=15000)
            page.wait_for_timeout(350)
            run_cmd_in_terminal(page, "neofetch")
            run_cmd_in_terminal(page, "ls -la")
            run_cmd_in_terminal(page, "cd /home/nonexistent")
            inp = page.locator(".term-input-real").first
            inp.click()
            inp.fill("chmod 755 script.sh")
            page.wait_for_timeout(400)
            shot = SHOTS_DIR / "terminal-workspace.png"
            page.screenshot(path=str(shot))
            captured_paths.append(shot)

            # 2. Visual Filesystem Explorer + Vertical Split Terminal
            inp.fill("")
            page.keyboard.press("Control+Shift+e")
            page.wait_for_timeout(300)
            page.keyboard.press("Control+Shift+d")
            page.wait_for_timeout(400)
            readme_row = page.locator(".fe-row", has_text="README.txt").first
            if readme_row.count() > 0:
                readme_row.click()
                page.wait_for_timeout(300)
            shot = SHOTS_DIR / "vfs-explorer-split.png"
            page.screenshot(path=str(shot))
            captured_paths.append(shot)

            page.keyboard.press("Control+Shift+d")
            page.keyboard.press("Control+Shift+e")
            page.wait_for_timeout(200)

            # 3. Learning Academy — 6-stage Learning Path
            page.keyboard.press("Control+2")
            page.wait_for_selector(".academy-shell", timeout=10000)
            dismiss_overlays(page)
            page.wait_for_timeout(300)
            shot = SHOTS_DIR / "academy-lesson.png"
            page.screenshot(path=str(shot))
            captured_paths.append(shot)

            # 3b. 3-Area Interactive Lesson Studio with live transparent ghost-text
            cont_btn = page.locator(".academy-shell button", has_text="Continue").first
            if cont_btn.count() == 0:
                cont_btn = page.locator(".academy-shell .path-lesson-card").first
            if cont_btn.count() > 0:
                cont_btn.click()
                page.wait_for_selector(".lesson-studio", timeout=10000)
                dismiss_overlays(page)
                studio_inp = page.locator(".lesson-studio .term-input-real").first
                if studio_inp.count() > 0:
                    studio_inp.click()
                    studio_inp.press("Control+l")
                    page.wait_for_timeout(200)
                page.wait_for_timeout(350)
                shot = SHOTS_DIR / "academy-studio.png"
                page.screenshot(path=str(shot))
                captured_paths.append(shot)
                back_btn = page.locator("button", has_text="Learning Path").first
                if back_btn.count() > 0:
                    back_btn.click()
                    page.wait_for_timeout(300)

            # 4. Academy — Realistic Challenges & Custom Challenge Creator
            page.locator('[role="tab"]', has_text="Challenges").click()
            dismiss_overlays(page)
            page.wait_for_timeout(250)
            shot = SHOTS_DIR / "academy-challenges.png"
            page.screenshot(path=str(shot))
            captured_paths.append(shot)

            # 5. Progress & Learning Analytics Dashboard
            page.keyboard.press("Control+4")
            dismiss_overlays(page)
            page.wait_for_timeout(350)
            shot = SHOTS_DIR / "progress-dashboard.png"
            page.screenshot(path=str(shot))
            captured_paths.append(shot)

            # 6. Distribution Profiles (Enhanced 5 Distros)
            page.keyboard.press("Control+5")
            page.wait_for_timeout(400)
            shot = SHOTS_DIR / "distro-selector.png"
            page.screenshot(path=str(shot))
            captured_paths.append(shot)

            # 7. Bash Scripting Playground (with executed trace debugger + centered Level-Up banner)
            page.keyboard.press("Control+7")
            page.wait_for_timeout(450)
            fn_tpl = page.locator("button", has_text="Functions, local & return").first
            if fn_tpl.count() > 0:
                fn_tpl.click()
                page.wait_for_timeout(200)
            run_btn = page.locator("button", has_text="Trace").first
            if run_btn.count() == 0:
                run_btn = page.locator("button", has_text="Run").first
            if run_btn.count() > 0:
                run_btn.click()
                page.wait_for_timeout(450)
            shot = SHOTS_DIR / "bash-playground.png"
            page.screenshot(path=str(shot))
            captured_paths.append(shot)

            # 8. Arabic RTL Localization Mode (RTL chrome + LTR terminal)
            page.keyboard.press("Control+1")
            page.wait_for_timeout(250)
            lang_btn = page.locator("header button", has_text="عربي").first
            if lang_btn.count() > 0:
                lang_btn.click()
                page.wait_for_timeout(300)
            dismiss_overlays(page)
            inp_ar = page.locator(".term-input-real").first
            inp_ar.click()
            inp_ar.fill("chmod 755 script.sh")
            page.wait_for_timeout(350)
            shot = SHOTS_DIR / "arabic-rtl.png"
            page.screenshot(path=str(shot))
            captured_paths.append(shot)

            # Switch back to English before Update Notification screenshot
            en_btn = page.locator("header button", has_text="EN").first
            if en_btn.count() > 0:
                en_btn.click()
                page.wait_for_timeout(200)
            dismiss_overlays(page)

            # 9. Update Notification Modal (genuine Ed25519-verified v1.0.0 -> v1.0.1 diff)
            upd_btn = page.locator('header button[aria-label="Open updates dialog"]').first
            if upd_btn.count() > 0:
                upd_btn.click()
                page.wait_for_timeout(700)
            shot = SHOTS_DIR / "update-notification.png"
            page.screenshot(path=str(shot))
            captured_paths.append(shot)

            browser.close()

        # Build optimized animated walkthrough GIF (960x592, adaptive palette)
        frames: list[Image.Image] = []
        gif_order = [
            "welcome-onboarding.png",
            "welcome-home.png",
            "terminal-workspace.png",
            "vfs-explorer-split.png",
            "academy-lesson.png",
            "academy-studio.png",
            "academy-challenges.png",
            "progress-dashboard.png",
            "distro-selector.png",
            "bash-playground.png",
            "arabic-rtl.png",
            "update-notification.png",
        ]
        for name in gif_order:
            p_img = SHOTS_DIR / name
            if p_img.exists():
                im = Image.open(p_img).convert("RGB").resize((960, 592), Image.Resampling.LANCZOS)
                frames.append(im.convert("P", palette=Image.Palette.ADAPTIVE, colors=256))
        gif_path = SHOTS_DIR / "nexshell-demo.gif"
        if frames:
            frames[0].save(
                gif_path,
                save_all=True,
                append_images=frames[1:],
                duration=1500,
                loop=0,
                optimize=True,
            )

        print("Captured screenshots:")
        for p_img in captured_paths:
            print(f"  {p_img.relative_to(ROOT)} ({p_img.stat().st_size:,} bytes)")
        if gif_path.exists():
            print(f"  {gif_path.relative_to(ROOT)} ({gif_path.stat().st_size:,} bytes)")
        return 0
    finally:
        if preview_proc:
            preview_proc.terminate()
            try:
                preview_proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                preview_proc.kill()
        if vite_proc:
            vite_proc.terminate()
            try:
                vite_proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                vite_proc.kill()
        if update_srv:
            update_srv.shutdown()
        shutil.rmtree(tmp_root, ignore_errors=True)


if __name__ == "__main__":
    raise SystemExit(main())
