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

The sources are found by these names:

    Neon Red Terrain Map.png
    04_radar_rings.png  05_radar_crosshair.png  06_radar_ticks.png
    07_radar_bearings.png  08_radar_sweep.png  11_blip_single.png
    12_pulse_single.png
"""

from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image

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


if __name__ == "__main__":
    main()
