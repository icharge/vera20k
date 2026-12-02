"""Prepare the Radar menu style's art (docs/menu-styles.md) for the game.

The art is the radar set Charge supplied for YuriNET: a neon red terrain map
of north-eastern North America and a radar redrawn in layers on a 1920x1080
canvas whose pivot is its middle (960, 540): rings, spokes, compass ticks,
bearing numbers, the sweep, and a single blip and pulse ring. None of it is
retail art. Run from the checkout with the folder holding the source PNGs:

    python -m tools.radar_menu_art <source folder>

It writes src/render/radar_menu/, which the game embeds
(`render::radar_menu`):

    map.png     the terrain map, as supplied (any size; drawn to cover the window)
    grid.png    rings, spokes, ticks and bearings in one layer, 1920x1080
    sweep.png   the sweep's alpha at half size, 960x540, pivot (480, 270)
    blip.png    one blip, 128x128, centred
    pulse.png   one pulse ring, 128x128, centred
    panel.png, button_normal.png, button_hover.png, button_pressed.png,
    button_disabled.png
                the menu panel and its buttons, drawn here: see-through dark
                red with thin red radar lines. Their sizes and the panel's
                head, foot, heading box and button column match Modern's
                (src/ui/main_menu_shell/modern_panel.rs, PANEL_ART), so the
                same layout slices them.

The sources are found by these names:

    Neon Red Terrain Map.png
    04_radar_rings.png  05_radar_crosshair.png  06_radar_ticks.png
    07_radar_bearings.png  08_radar_sweep.png  11_blip_single.png
    12_pulse_single.png
"""

from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parent.parent / "src" / "render" / "radar_menu"
CANVAS = (1920, 1080)
GRID_LAYERS = (
    "04_radar_rings.png",
    "05_radar_crosshair.png",
    "06_radar_ticks.png",
    "07_radar_bearings.png",
)


def load(folder: Path, name: str) -> Image.Image:
    path = folder / name
    if not path.exists():
        sys.exit(f"no {name} in {folder}")
    return Image.open(path)


def save(image: Image.Image, name: str) -> None:
    path = OUT / name
    image.save(path, optimize=True)
    print(f"{path.name}: {image.size[0]}x{image.size[1]}, {path.stat().st_size // 1024} KB")


# Modern's panel and button geometry (PANEL_ART, BUTTON_ART_H).
PANEL_SIZE = (842, 347)
PANEL_TOP = 222
PANEL_FOOT = 109
PANEL_HEADING = (225, 80, 620, 142)
BUTTON_SIZE = (677, 160)
# Drawn this many times larger, then reduced, for smooth lines.
SS = 4

RED = (235, 30, 24)


def chamfered(w: float, h: float, cut: float, inset: float = 0.0) -> list[tuple[float, float]]:
    """A rectangle with its four corners cut at 45 degrees."""
    a, c = inset, cut
    return [
        (a + c, a), (w - a - c, a), (w - a, a + c), (w - a, h - a - c),
        (w - a - c, h - a), (a + c, h - a), (a, h - a - c), (a, a + c),
    ]


def scaled(points, k=SS):
    return [(x * k, y * k) for x, y in points]


def finish(big: Image.Image, size: tuple[int, int]) -> Image.Image:
    return big.resize(size, Image.Resampling.LANCZOS)


def panel() -> Image.Image:
    w, h = PANEL_SIZE
    img = Image.new("RGBA", (w * SS, h * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.polygon(scaled(chamfered(w, h, 34, 6)), fill=(14, 0, 0, 175))
    d.polygon(scaled(chamfered(w, h, 34, 6)), outline=RED + (230,), width=3 * SS)
    d.polygon(scaled(chamfered(w, h, 26, 18)), outline=RED + (80,), width=1 * SS)
    # The heading's band and its rule, with graduation ticks either side.
    x0, y0, x1, y1 = PANEL_HEADING
    d.rectangle(scaled([(x0, y0), (x1, y1)]), fill=(60, 0, 0, 90), outline=RED + (120,), width=SS)
    rule = 182
    d.line(scaled([(40, rule), (w - 40, rule)]), fill=RED + (200,), width=2 * SS)
    for x in range(48, w - 40, 24):
        tall = 10 if (x - 48) % 96 == 0 else 5
        d.line(scaled([(x, rule), (x, rule + tall)]), fill=RED + (150,), width=SS)
    # Bright corner brackets.
    for cx, cy, sx, sy in ((6, 6, 1, 1), (w - 6, 6, -1, 1), (6, h - 6, 1, -1), (w - 6, h - 6, -1, -1)):
        d.line(scaled([(cx + sx * 34, cy), (cx + sx * 90, cy)]), fill=(255, 90, 70, 255), width=4 * SS)
        d.line(scaled([(cx, cy + sy * 34), (cx, cy + sy * 70)]), fill=(255, 90, 70, 255), width=4 * SS)
    # The foot's rule.
    foot = h - PANEL_FOOT + 40
    d.line(scaled([(40, foot), (w - 40, foot)]), fill=RED + (120,), width=SS)
    return finish(img, PANEL_SIZE)


def button(fill, edge, glow: int) -> Image.Image:
    w, h = BUTTON_SIZE
    img = Image.new("RGBA", (w * SS, h * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    shape = chamfered(w, h, 30, 8)
    d.polygon(scaled(shape), fill=fill)
    if glow:
        d.polygon(scaled(chamfered(w, h, 26, 14)), outline=edge[:3] + (glow,), width=6 * SS)
    d.polygon(scaled(shape), outline=edge, width=4 * SS)
    # Short ticks at each end, as on a radar's scale.
    for x in (22, w - 22):
        d.line(scaled([(x, 52), (x, h - 52)]), fill=edge[:3] + (edge[3] // 2,), width=3 * SS)
    return finish(img, BUTTON_SIZE)


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    folder = Path(sys.argv[1])
    OUT.mkdir(parents=True, exist_ok=True)

    # The map is red on black: a 256-colour palette keeps it and saves most
    # of its bytes.
    terrain = load(folder, "Neon Red Terrain Map.png").convert("RGB")
    save(terrain.quantize(256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE), "map.png")

    grid = Image.new("RGBA", CANVAS, (0, 0, 0, 0))
    for name in GRID_LAYERS:
        layer = load(folder, name).convert("RGBA")
        if layer.size != CANVAS:
            sys.exit(f"{name} is {layer.size}, not {CANVAS}")
        grid.alpha_composite(layer)
    save(grid, "grid.png")

    # The sweep is pure red; the game needs only its alpha, and it is soft
    # enough for half size.
    sweep = load(folder, "08_radar_sweep.png").convert("RGBA").getchannel("A")
    save(sweep.resize((CANVAS[0] // 2, CANVAS[1] // 2), Image.Resampling.BOX), "sweep.png")

    save(load(folder, "11_blip_single.png").convert("RGBA"), "blip.png")
    save(load(folder, "12_pulse_single.png").convert("RGBA"), "pulse.png")

    save(panel(), "panel.png")
    save(button((70, 0, 0, 140), RED + (210,), 0), "button_normal.png")
    save(button((160, 14, 10, 170), (255, 90, 70, 255), 110), "button_hover.png")
    save(button((110, 0, 0, 200), (200, 20, 16, 255), 0), "button_pressed.png")
    save(button((40, 28, 28, 100), (120, 70, 70, 150), 0), "button_disabled.png")


if __name__ == "__main__":
    main()
