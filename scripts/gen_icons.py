#!/usr/bin/env python3
"""Generate crisp anti-aliased NexShell icons (PNGs, Windows ICO, and NSIS BMPs)."""
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT_TAURI = ROOT / "src-tauri" / "icons"
OUT_BRAND = ROOT / "assets" / "branding"
OUT_TAURI.mkdir(parents=True, exist_ok=True)
OUT_BRAND.mkdir(parents=True, exist_ok=True)


def render_icon(size: int = 1024) -> Image.Image:
    """Render the geometric NexShell squircle + >_ emblem matching BrandMark.tsx."""
    s = size / 64.0
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)

    # Outer squircle background
    draw.rounded_rectangle(
        [3 * s, 3 * s, 61 * s, 61 * s],
        radius=15 * s,
        fill=(15, 20, 28, 255),
        outline=(44, 54, 69, 255),
        width=max(1, round(2 * s)),
    )

    # Inner emerald accent hairline
    draw.rounded_rectangle(
        [7 * s, 7 * s, 57 * s, 57 * s],
        radius=11 * s,
        outline=(16, 185, 129, 86),
        width=max(1, round(1.25 * s)),
    )

    stroke_w = max(2, round(4.5 * s))
    rad = stroke_w / 2.0

    # Prompt chevron '>'
    p1 = (19 * s, 23.5 * s)
    p2 = (29.5 * s, 32 * s)
    p3 = (19 * s, 40.5 * s)
    emerald = (16, 185, 129, 255)
    draw.line([p1, p2, p3], fill=emerald, width=stroke_w, joint="curve")
    for px, py in (p1, p2, p3):
        draw.ellipse((px - rad, py - rad, px + rad, py + rad), fill=emerald)

    # Underscore '_'
    u1 = (34 * s, 40.5 * s)
    u2 = (45 * s, 40.5 * s)
    off_white = (230, 237, 243, 255)
    draw.line([u1, u2], fill=off_white, width=stroke_w)
    for px, py in (u1, u2):
        draw.ellipse((px - rad, py - rad, px + rad, py + rad), fill=off_white)

    return img


def render_nsis_sidebar(icon_master: Image.Image) -> Image.Image:
    """164x314 24-bit RGB BMP sidebar image for the Windows NSIS installer."""
    w, h = 164, 314
    img = Image.new("RGB", (w, h), (11, 13, 17))
    draw = ImageDraw.Draw(img)

    # Subtle vertical tonal shift
    for y in range(h):
        t = y / max(h - 1, 1)
        r = int(11 + 6 * t)
        g = int(13 + 9 * t)
        b = int(17 + 12 * t)
        draw.line([(0, y), (w, y)], fill=(r, g, b))

    # Right edge divider and top emerald accent rule
    draw.rectangle([0, 0, w, 3], fill=(16, 185, 129))
    draw.line([(w - 1, 0), (w - 1, h)], fill=(38, 46, 58))

    # Subtle geometric frame lines
    draw.rounded_rectangle([14, 24, w - 15, h - 24], radius=12, outline=(32, 41, 53), width=1)
    draw.line([(36, 182), (w - 36, 182)], fill=(16, 185, 129))

    # Centered emblem
    emblem = icon_master.resize((88, 88), Image.Resampling.LANCZOS)
    img.paste(emblem, ((w - 88) // 2, 74), emblem)

    # Minimal bottom accent bars suggesting terminal lines
    draw.rectangle([38, 204, 108, 207], fill=(56, 70, 88))
    draw.rectangle([38, 218, 92, 221], fill=(38, 48, 62))
    draw.rectangle([38, 232, 118, 235], fill=(30, 39, 51))
    draw.rectangle([38, 266, 62, 270], fill=(16, 185, 129))
    return img


def render_nsis_header(icon_master: Image.Image) -> Image.Image:
    """150x57 24-bit RGB BMP header image for the Windows NSIS installer."""
    w, h = 150, 57
    img = Image.new("RGB", (w, h), (11, 13, 17))
    draw = ImageDraw.Draw(img)

    # Bottom hairline with emerald accent segment
    draw.line([(0, h - 1), (w, h - 1)], fill=(38, 46, 58))
    draw.rectangle([0, h - 2, 46, h - 1], fill=(16, 185, 129))

    # Subtle left-side terminal motif bars
    draw.rectangle([14, 21, 58, 24], fill=(56, 70, 88))
    draw.rectangle([14, 31, 44, 34], fill=(38, 48, 62))

    # Right-aligned crisp emblem
    emblem = icon_master.resize((37, 37), Image.Resampling.LANCZOS)
    img.paste(emblem, (w - 49, 10), emblem)
    return img


def main() -> None:
    master = render_icon(1024)
    master.resize((512, 512), Image.Resampling.LANCZOS).save(OUT_BRAND / "nexshell-icon.png")
    master.resize((512, 512), Image.Resampling.LANCZOS).save(OUT_TAURI / "icon.png")
    master.resize((256, 256), Image.Resampling.LANCZOS).save(OUT_TAURI / "128x128@2x.png")
    master.resize((128, 128), Image.Resampling.LANCZOS).save(OUT_TAURI / "128x128.png")
    master.resize((32, 32), Image.Resampling.LANCZOS).save(OUT_TAURI / "32x32.png")
    ico_sizes = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    master.save(OUT_TAURI / "icon.ico", format="ICO", sizes=ico_sizes)

    sidebar = render_nsis_sidebar(master)
    sidebar.save(OUT_TAURI / "nsis-sidebar.bmp", format="BMP")

    header = render_nsis_header(master)
    header.save(OUT_TAURI / "nsis-header.bmp", format="BMP")

    print("Generated NexShell icons and NSIS BMPs in", OUT_TAURI, "and", OUT_BRAND)


if __name__ == "__main__":
    main()
