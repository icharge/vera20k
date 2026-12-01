"""Prepare the Modern menu style's art (docs/menu-styles.md) for the game.

The art is the YuriNET Modern menu set: a window frame, a menu panel, a
button in its normal and lit looks. This cuts each piece to what
the game draws, makes the frame's red a see-through HUD grid, removes the panel's
baked-in heading (the game writes the page's own) and derives the pressed and
disabled buttons. Run from the
checkout with the folder holding the source PNGs:

    python -m tools.modern_menu_art <source folder> [<logo folder>]

It writes src/render/modern_menu/, which the game embeds. The source files
are found by the endings of their names:

    ...-1.png  frame, 16:9, its middle transparent
    ...-2.png  panel with eight empty slots and a "MAIN MENU" heading
    ...-3.png  button, normal
    ...-4.png  button, lit (the pointer on it)

and in the logo folder, when given, the menu logos with a drop shadow:

    01_logo_full.png       Red Alert 2 logo
    *Yuri*Emblem.png       Yuri's Revenge logo

The numbers below are pixel positions in those sources;
src/render/modern_menu.rs and src/ui/main_menu_shell/modern_panel.rs hold the
matching sizes of the outputs.
"""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter

OUT = Path(__file__).resolve().parent.parent / "src" / "render" / "modern_menu"

# Panel source rows: the heading block, one row band of the plain gap
# between two slots (it stretches to hold the buttons) and the foot.
PANEL_CROP_X = (50, 892)
PANEL_TOP = (40, 262)
PANEL_GAP = (416, 432)
PANEL_FOOT = (1548, 1657)
# The baked heading's box, which is painted out.
PANEL_TEXT = (275, 120, 670, 182)

BUTTON_H = 160
# How much of the frame's red (its HUD band and glow) still covers the
# battle between its grid's lines, and the grid's pitch in source pixels.
FRAME_RED_ALPHA = 0.78
FRAME_GRID = 10
# The most red the steel's warm tint reaches.
STEEL_TINT = 0.4


def find(folder: Path, suffix: str) -> Image.Image:
    matches = sorted(folder.glob(f"*{suffix}.png"))
    if not matches:
        sys.exit(f"no *{suffix}.png in {folder}")
    return Image.open(matches[0]).convert("RGBA")


def opaque_crop(image: Image.Image, threshold: int = 40) -> Image.Image:
    alpha = np.asarray(image)[:, :, 3]
    box = Image.fromarray(((alpha > threshold) * 255).astype(np.uint8)).getbbox()
    return image.crop(box)


def panel(source: Image.Image) -> Image.Image:
    a = np.asarray(source).astype(np.float32).copy()
    # Paint out the heading: each row of its box runs between the plain
    # pixels just left and right of it.
    x0, y0, x1, y1 = PANEL_TEXT
    t = np.linspace(0.0, 1.0, x1 - x0)[:, None]
    for y in range(y0, y1):
        left, right = a[y, x0 - 1].copy(), a[y, x1].copy()
        a[y, x0:x1] = left * (1 - t) + right * t
    clean = Image.fromarray(a.clip(0, 255).astype(np.uint8), "RGBA")
    cx0, cx1 = PANEL_CROP_X
    parts = [clean.crop((cx0, top, cx1, bottom)) for top, bottom in (PANEL_TOP, PANEL_GAP, PANEL_FOOT)]
    out = Image.new("RGBA", (cx1 - cx0, sum(p.height for p in parts)), (0, 0, 0, 0))
    y = 0
    for part in parts:
        out.paste(part, (0, y))
        y += part.height
    return out


def frame_grid(source: Image.Image) -> Image.Image:
    """The frame's red grid lines alone, white on clear: the mask the
    game's scan lights draw through, so they light only the lines."""
    a = np.asarray(frame(source)).astype(np.float32)
    s = np.asarray(source).astype(np.float32)
    r, g, b = s[:, :, 0], s[:, :, 1], s[:, :, 2]
    tint = np.clip((r - np.maximum(g, b)) / np.maximum(r, 1.0), 0.0, 1.0)
    redness = np.clip((tint - STEEL_TINT) / (1.0 - STEEL_TINT), 0.0, 1.0)
    ys, xs = np.mgrid[0 : a.shape[0], 0 : a.shape[1]]
    line = ((xs % FRAME_GRID) == 0) | ((ys % FRAME_GRID) == 0)
    grid = line & (s[:, :, 3] > 200) & (redness > 0.3)
    # Two pixels wide, so a line stays bright when the game draws the frame
    # smaller than its art.
    wide = grid.copy()
    wide[:, 1:] |= grid[:, :-1]
    wide[1:, :] |= grid[:-1, :]
    out = np.zeros_like(a)
    out[wide] = 255.0
    return Image.fromarray(out.astype(np.uint8), "RGBA")


def frame(source: Image.Image) -> Image.Image:
    """The frame with its red parts made a HUD grid: between the grid's lines
    the red is see-through, so the battle shows; the lines stay solid and
    lit. A pixel counts as red by how far its red channel stands above its
    green and blue; the steel stays as it is."""
    a = np.asarray(source).astype(np.float32).copy()
    r, g, b = a[:, :, 0], a[:, :, 1], a[:, :, 2]
    # The steel has a warm tint (up to about a third red by this measure):
    # only what stands clearly redder than that is the HUD's red.
    tint = np.clip((r - np.maximum(g, b)) / np.maximum(r, 1.0), 0.0, 1.0)
    redness = np.clip((tint - STEEL_TINT) / (1.0 - STEEL_TINT), 0.0, 1.0)
    solid = a[:, :, 3] > 200
    # The steel is opaque.
    a[solid & (tint <= STEEL_TINT), 3] = 255.0
    ys, xs = np.mgrid[0 : a.shape[0], 0 : a.shape[1]]
    line = ((xs % FRAME_GRID) == 0) | ((ys % FRAME_GRID) == 0)
    grid = line & solid & (redness > 0.3)
    a[:, :, 3] *= 1.0 - redness * (1.0 - FRAME_RED_ALPHA)
    # The lines: half way to a lit red, solid.
    lit = np.array([255.0, 52.0, 40.0])
    a[grid, :3] = a[grid, :3] * 0.45 + lit * 0.55
    a[grid, 3] = 255.0
    # The window's corners outside the frame's cut corners are black: the
    # see-through space reached from each corner pixel, and the frame's
    # soft outer edge there laid over black.
    # A copy: an image made from an array shares its read-only buffer.
    clear = Image.fromarray(((a[:, :, 3] < 128) * 255).astype(np.uint8), "L").copy()
    h, w = clear.height, clear.width
    for corner in ((0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)):
        if clear.getpixel(corner) == 255:
            ImageDraw.floodfill(clear, corner, 128)
    outside = np.asarray(clear) == 128
    # Grow by two pixels so the frame's antialiased rim goes over black too.
    grown = outside.copy()
    for _ in range(2):
        grown[1:, :] |= grown[:-1, :]
        grown[:-1, :] |= grown[1:, :]
        grown[:, 1:] |= grown[:, :-1]
        grown[:, :-1] |= grown[:, 1:]
    k = a[grown, 3:4] / 255.0
    a[grown, :3] = a[grown, :3] * k
    a[grown, 3] = 255.0
    return Image.fromarray(a.clip(0, 255).astype(np.uint8), "RGBA")


def button(source: Image.Image) -> Image.Image:
    cut = opaque_crop(source)
    w = round(cut.width * BUTTON_H / cut.height)
    return cut.resize((w, BUTTON_H), Image.LANCZOS)


def pressed(normal: Image.Image) -> Image.Image:
    return ImageEnhance.Brightness(normal).enhance(0.62)


def disabled(normal: Image.Image) -> Image.Image:
    grey = ImageEnhance.Color(normal).enhance(0.15)
    return ImageEnhance.Brightness(grey).enhance(0.55)


# The menu logos: as wide as this, with a drop shadow below and right of
# them (offset and blur in these pixels, and its darkness).
LOGO_W = 1024
SHADOW_OFFSET = (10, 14)
SHADOW_BLUR = 9
SHADOW_ALPHA = 0.75


def logo(source: Image.Image) -> Image.Image:
    """A menu logo: cut to what shows, LOGO_W wide, with a soft black drop
    shadow baked in under it (the canvas grows to hold the shadow)."""
    cut = source.crop(source.getbbox())
    cut = cut.resize((LOGO_W, round(cut.height * LOGO_W / cut.width)), Image.LANCZOS)
    pad = SHADOW_BLUR * 3
    dx, dy = SHADOW_OFFSET
    w, h = cut.width + pad * 2 + dx, cut.height + pad * 2 + dy
    alpha = np.zeros((h, w), dtype=np.uint8)
    alpha[pad + dy : pad + dy + cut.height, pad + dx : pad + dx + cut.width] = np.asarray(cut)[:, :, 3]
    shadow_a = Image.fromarray(alpha, "L").filter(ImageFilter.GaussianBlur(SHADOW_BLUR))
    shadow_a = shadow_a.point(lambda v: int(v * SHADOW_ALPHA))
    out = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    out.putalpha(shadow_a)
    out.alpha_composite(cut, (pad, pad))
    return out.crop(out.getbbox())


def main() -> None:
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    folder = Path(sys.argv[1])
    OUT.mkdir(parents=True, exist_ok=True)
    normal = button(find(folder, "-3"))
    pieces = {
        "frame.png": frame(find(folder, "-1")),
        "frame_grid.png": frame_grid(find(folder, "-1")),
        "panel.png": panel(find(folder, "-2")),
        "button_normal.png": normal,
        "button_hover.png": button(find(folder, "-4")),
        "button_pressed.png": pressed(normal),
        "button_disabled.png": disabled(normal),
    }
    if len(sys.argv) == 3:
        logos = Path(sys.argv[2])
        pieces["logo_ra2.png"] = logo(Image.open(logos / "01_logo_full.png").convert("RGBA"))
        yuri = sorted(logos.glob("*Yuri*Emblem.png"))
        if not yuri:
            sys.exit(f"no *Yuri*Emblem.png in {logos}")
        pieces["logo_yr.png"] = logo(Image.open(yuri[0]).convert("RGBA"))
    keep = set(pieces) | {"logo_ra2.png", "logo_yr.png"}
    for old in OUT.glob("*.png"):
        if old.name not in keep:
            old.unlink()
    for name, image in pieces.items():
        image.save(OUT / name, optimize=True)
        print(f"wrote {OUT / name} {image.width}x{image.height}")


if __name__ == "__main__":
    main()
