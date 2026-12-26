#!/usr/bin/env python3
"""Generate crisp anti-aliased NexShell icons (PNGs and Windows multi-size ICO)."""
import math
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
OUT_TAURI = ROOT / "src-tauri" / "icons"
OUT_BRAND = ROOT / "assets" / "branding"
OUT_TAURI.mkdir(parents=True, exist_ok=True)
OUT_BRAND.mkdir(parents=True, exist_ok=True)


def render_icon(size: int = 1024) -> Image.Image:
    scale = 1
    w = h = size * scale
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)

    cx, cy = w / 2, h / 2
    def hex_pts(radius: float):
        pts = []
        for i in range(6):
            angle = math.radians(60 * i - 90)
            pts.append((cx + radius * math.cos(angle), cy + radius * math.sin(angle)))
        return pts

    # Drop glow layer
    glow_layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    gdraw = ImageDraw.Draw(glow_layer)
    outer_r = w * 0.455
    gdraw.polygon(hex_pts(outer_r), outline=(16, 185, 129, 130), width=int(w * 0.045))
    glow_layer = glow_layer.filter(ImageFilter.GaussianBlur(radius=w * 0.02))
    img = Image.alpha_composite(img, glow_layer)

    # Background hexagon with vertical gradient mask
    mask = Image.new("L", (w, h), 0)
    ImageDraw.Draw(mask).polygon(hex_pts(outer_r), fill=255)
    bg = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    bg_draw = ImageDraw.Draw(bg)
    for y in range(h):
        t = y / max(h - 1, 1)
        r = int(15 * (1 - t) + 9 * t)
        g = int(23 * (1 - t) + 13 * t)
        b = int(42 * (1 - t) + 22 * t)
        bg_draw.line([(0, y), (w, y)], fill=(r, g, b, 255))
    img = Image.composite(bg, img, mask)

    # Gradient outer border ring
    ring_mask = Image.new("L", (w, h), 0)
    rm_draw = ImageDraw.Draw(ring_mask)
    rm_draw.polygon(hex_pts(outer_r), fill=255)
    rm_draw.polygon(hex_pts(outer_r * 0.905), fill=0)
    ring_grad = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    rg_draw = ImageDraw.Draw(ring_grad)
    for y in range(h):
        t = y / max(h - 1, 1)
        r = int(16 * (1 - t) + 6 * t)
        g = int(185 * (1 - t) + 182 * t)
        b = int(129 * (1 - t) + 212 * t)
        rg_draw.line([(0, y), (w, y)], fill=(r, g, b, 255))
    ring_img = Image.composite(ring_grad, Image.new("RGBA", (w, h), (0, 0, 0, 0)), ring_mask)
    img = Image.alpha_composite(img, ring_img)

    # Inner subtle frame
    draw = ImageDraw.Draw(img)
    draw.polygon(hex_pts(outer_r * 0.80), outline=(30, 41, 59, 220), width=max(2, int(w * 0.01)))

    # Prompt >_ glow + foreground
    prompt_glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    pg = ImageDraw.Draw(prompt_glow)
    stroke_w = max(4, int(w * 0.062))

    def draw_prompt(d: ImageDraw.ImageDraw, color):
        p1 = (w * 0.315, h * 0.382)
        p2 = (w * 0.478, h * 0.500)
        p3 = (w * 0.315, h * 0.618)
        u1 = (w * 0.530, h * 0.618)
        u2 = (w * 0.695, h * 0.618)
        d.line([p1, p2, p3], fill=color, width=stroke_w, joint="curve")
        d.line([u1, u2], fill=color, width=stroke_w)
        # Round caps
        rad = stroke_w / 2
        for px, py in [p1, p2, p3, u1, u2]:
            d.ellipse((px - rad, py - rad, px + rad, py + rad), fill=color)

    draw_prompt(pg, (34, 211, 238, 120))
    prompt_glow = prompt_glow.filter(ImageFilter.GaussianBlur(radius=w * 0.018))
    img = Image.alpha_composite(img, prompt_glow)

    fg_layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    fg_draw = ImageDraw.Draw(fg_layer)
    draw_prompt(fg_draw, (52, 211, 153, 255))
    # Slight cyan tint on underscore
    u1 = (w * 0.530, h * 0.618)
    u2 = (w * 0.695, h * 0.618)
    rad = stroke_w / 2
    fg_draw.line([u1, u2], fill=(34, 211, 238, 255), width=stroke_w)
    for px, py in [u1, u2]:
        fg_draw.ellipse((px - rad, py - rad, px + rad, py + rad), fill=(34, 211, 238, 255))
    img = Image.alpha_composite(img, fg_layer)

    return img


def main():
    master = render_icon(1024)
    master.resize((512, 512), Image.Resampling.LANCZOS).save(OUT_BRAND / "nexshell-icon.png")
    master.resize((512, 512), Image.Resampling.LANCZOS).save(OUT_TAURI / "icon.png")
    master.resize((256, 256), Image.Resampling.LANCZOS).save(OUT_TAURI / "128x128@2x.png")
    master.resize((128, 128), Image.Resampling.LANCZOS).save(OUT_TAURI / "128x128.png")
    master.resize((32, 32), Image.Resampling.LANCZOS).save(OUT_TAURI / "32x32.png")
    # Multi-size Windows ICO
    ico_sizes = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    master.save(OUT_TAURI / "icon.ico", format="ICO", sizes=ico_sizes)
    print("Generated NexShell icons in", OUT_TAURI, "and", OUT_BRAND)


if __name__ == "__main__":
    main()
