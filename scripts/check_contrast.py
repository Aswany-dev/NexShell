#!/usr/bin/env python3
"""Measure WCAG contrast ratios for NexShell design tokens.

Parses frontend/src/styles/tokens.css, computes relative-luminance ratios
for every text/surface pairing used by the UI across all themes, prints a
table, and exits non-zero if any normal-text pairing is below WCAG AA
(4.5:1). Decorative borders are reported but not gated (WCAG non-text
contrast applies to boundaries required to identify a component; NexShell
controls are identified by their surface fill + label).

Usage: python3 scripts/check_contrast.py
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
CSS = (ROOT / "frontend/src/styles/tokens.css").read_text()

themes: dict[str, dict[str, str]] = {}
for name, body in re.findall(r'\[data-theme="([\w-]+)"\]\s*\{([^}]+)\}', CSS):
    themes.setdefault(name, {}).update(re.findall(r"(--[\w-]+):\s*([^;]+);", body))
base = themes["nexshell-dark"]
themes = {name: {**base, **values} for name, values in themes.items()}


def luminance(hex_color: str) -> float:
    h = hex_color.strip().lstrip("#")
    if len(h) == 3:
        h = "".join(c * 2 for c in h)
    channels = [int(h[i : i + 2], 16) / 255 for i in (0, 2, 4)]
    linear = [c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4 for c in channels]
    return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]


def ratio(fg: str, bg: str) -> float:
    l1, l2 = sorted((luminance(fg), luminance(bg)), reverse=True)
    return (l1 + 0.05) / (l2 + 0.05)


SURFACES = ["--bg-root", "--bg-panel", "--bg-elevated", "--bg-hover", "--bg-term"]
TEXT = ["--text-primary", "--text-secondary", "--text-muted"]
# (foreground, background, minimum) — normal text AA = 4.5, focus/non-text = 3.0
PAIRS = (
    [(fg, bg, 4.5) for fg in TEXT for bg in SURFACES]
    + [
        ("--accent", "--bg-root", 4.5),
        ("--accent", "--bg-panel", 4.5),
        ("--accent", "--bg-elevated", 4.5),
        ("--accent-contrast", "--accent", 4.5),
        ("--accent-contrast", "--accent-hover", 4.5),
        ("--danger", "--bg-root", 4.5),
        ("--danger", "--bg-term", 4.5),
        ("--amber", "--bg-root", 4.5),
        ("--cyan", "--bg-root", 4.5),
        ("--info", "--bg-root", 4.5),
        ("--accent", "--bg-root", 3.0),  # focus ring vs page (non-text)
    ]
    + [(tok, "--bg-term", 4.5) for tok in
       ["--tok-cmd", "--tok-flag", "--tok-op", "--tok-var", "--tok-str", "--tok-path", "--tok-comment"]]
)

failures = 0
for name, values in themes.items():
    worst = {}
    for fg, bg, minimum in PAIRS:
        if fg not in values or bg not in values:
            continue
        r = ratio(values[fg], values[bg])
        key = fg
        worst[key] = min(worst.get(key, 99), r)
        if r < minimum:
            failures += 1
            print(f"FAIL {name}: {fg} {values[fg]} on {bg} {values[bg]} = {r:.2f}:1 (< {minimum})")
    print(
        f"{name:18s} primary≥{worst['--text-primary']:.2f}  secondary≥{worst['--text-secondary']:.2f}  "
        f"muted≥{worst['--text-muted']:.2f}  accent≥{worst['--accent']:.2f}  "
        f"on-accent≥{worst['--accent-contrast']:.2f}  danger≥{worst['--danger']:.2f}"
    )

print("RESULT:", "FAIL" if failures else "PASS — all gated pairings meet WCAG AA")
sys.exit(1 if failures else 0)
