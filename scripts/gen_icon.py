#!/usr/bin/env python3
"""Generate a 1024x1024 placeholder app icon.

Theme: immersive deep-space pulse — dark navy backdrop, cyan glow,
white lightning glyph. Output: src-tauri/icon.png
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "src-tauri" / "icon.png"

SIZE = 1024
# Match the in-app palette tokens (Tailwind theme) so the dock icon
# tonally matches what the user sees once the window is open.
BG = (12, 14, 20, 255)         # bg-primary  #0c0e14
GLOW = (125, 211, 252, 200)    # accent-cyan #7dd3fc
FG = (240, 248, 255, 255)      # near-white  AliceBlue


def find_emoji_font():
    """Try a sequence of macOS-bundled fonts that ship a lightning glyph
    and a sane Latin fallback. Apple Symbols carries U+26A1 cleanly at
    monochrome stroke weight, which is what we want for a flat icon."""
    candidates = [
        "/System/Library/Fonts/Apple Symbols.ttf",
        "/System/Library/Fonts/AppleSDGothicNeo.ttc",
        "/Library/Fonts/Arial Unicode.ttf",
    ]
    for p in candidates:
        if Path(p).exists():
            return p
    return None


def build():
    img = Image.new("RGBA", (SIZE, SIZE), BG)

    # Cyan radial glow centered behind the glyph. We render to an
    # alpha mask first so the blur doesn't bleed the navy backdrop.
    glow = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    g = ImageDraw.Draw(glow)
    cx, cy = SIZE // 2, SIZE // 2
    for r in range(SIZE // 2, 0, -8):
        # Quadratic falloff — bright center, soft halo.
        t = 1 - (r / (SIZE // 2))
        a = int(160 * (t ** 2))
        g.ellipse(
            [cx - r, cy - r, cx + r, cy + r],
            fill=(GLOW[0], GLOW[1], GLOW[2], a),
        )
    glow = glow.filter(ImageFilter.GaussianBlur(radius=40))
    img = Image.alpha_composite(img, glow)

    # Foreground glyph: ⚡ U+26A1. Fall back to '*' so the script never
    # crashes on a stripped system font.
    draw = ImageDraw.Draw(img)
    font_path = find_emoji_font()
    glyph = "\u26A1"
    if font_path:
        try:
            font = ImageFont.truetype(font_path, 640)
        except OSError:
            font = ImageFont.load_default()
            glyph = "*"
    else:
        font = ImageFont.load_default()
        glyph = "*"

    bbox = draw.textbbox((0, 0), glyph, font=font)
    tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
    draw.text(
        ((SIZE - tw) / 2 - bbox[0], (SIZE - th) / 2 - bbox[1] - 20),
        glyph,
        fill=FG,
        font=font,
    )

    # Round the corners to ~22% of side — matches macOS Big Sur+ icon
    # template so the icon doesn't look out of place in the Dock.
    mask = Image.new("L", (SIZE, SIZE), 0)
    md = ImageDraw.Draw(mask)
    md.rounded_rectangle((0, 0, SIZE, SIZE), radius=int(SIZE * 0.22), fill=255)
    final = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    final.paste(img, (0, 0), mask=mask)

    OUT.parent.mkdir(parents=True, exist_ok=True)
    final.save(OUT)
    print(f"wrote {OUT} ({SIZE}x{SIZE})")


if __name__ == "__main__":
    build()
