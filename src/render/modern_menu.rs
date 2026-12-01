//! The art of the Modern menu style (`MenuStyle::Modern`,
//! docs/menu-styles.md): the window frame, the menu panel, its buttons and
//! the radar.
//!
//! The PNGs are YuriNET's Modern menu set, cut for the game by
//! `tools/modern_menu_art.py`, and embedded. They are drawn at the scale the
//! window's layout asks for: the sources are resampled on the CPU to that
//! scale and packed into a small atlas, so the shell's nearest-texel draw
//! shows them smooth at any window size. Slice pieces keep their corners and
//! caps at that scale and stretch only edges and middles, whose art does not
//! change along the stretch.

use image::imageops::FilterType;
use image::{ImageFormat, RgbaImage};

use crate::render::batch::{BatchRenderer, BatchTexture, SpriteInstance};
use crate::render::chrome_atlas::{ChromeAtlasEntry, ChromePiece, pack_chrome_atlas};
use crate::render::gpu::GpuContext;
use crate::render::shell_paint;
use crate::ui::main_menu_shell::{FRAME_ART, PANEL_ART};
use crate::ui::shell::geom::RectPx;

const FRAME_PNG: &[u8] = include_bytes!("modern_menu/frame.png");
const PANEL_PNG: &[u8] = include_bytes!("modern_menu/panel.png");
const BUTTON_PNGS: [&[u8]; 4] = [
    include_bytes!("modern_menu/button_normal.png"),
    include_bytes!("modern_menu/button_hover.png"),
    include_bytes!("modern_menu/button_pressed.png"),
    include_bytes!("modern_menu/button_disabled.png"),
];
const RADAR_PNG: &[u8] = include_bytes!("modern_menu/radar.png");

/// A button's caps (its chamfered ends and their bevel) as a share of its
/// height.
const BUTTON_CAP: f32 = 0.3;

/// The four button looks, in `BUTTON_PNGS` order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ButtonLook {
    Normal = 0,
    Hover = 1,
    Pressed = 2,
    Disabled = 3,
}

/// The sizes the art is drawn at, as screen pixels per art pixel: the
/// window frame's, the panel's, the buttons' (their height over the art's)
/// and the radar's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ArtScale {
    pub(crate) frame: f32,
    pub(crate) panel: f32,
    pub(crate) button: f32,
    pub(crate) radar: f32,
}

impl ArtScale {
    /// The scales rounded to a 128th, so a window being dragged rebuilds the
    /// atlas only when the art would change.
    fn key(self) -> [u32; 4] {
        let q = |v: f32| (v.clamp(0.02, 4.0) * 128.0).round() as u32;
        [q(self.frame), q(self.panel), q(self.button), q(self.radar)]
    }
}

/// A slice piece in the atlas, with its edges (left, top, right, bottom) in
/// its own, drawn, pixels.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Slice {
    pub(crate) entry: ChromeAtlasEntry,
    pub(crate) edges: [f32; 4],
}

pub(crate) struct ModernMenuArt {
    key: [u32; 4],
    pub(crate) texture: BatchTexture,
    pub(crate) frame: Slice,
    pub(crate) panel: Slice,
    pub(crate) buttons: [Slice; 4],
    pub(crate) radar: ChromeAtlasEntry,
    /// A soft red light, long across and along: the scan that runs round
    /// the frame's grid (`frontend::modern_menu_render`).
    pub(crate) sweep_h: ChromeAtlasEntry,
    pub(crate) sweep_v: ChromeAtlasEntry,
}

/// A soft light `w` x `h`: lit red at its middle, fading to nothing at its
/// ends and edges.
fn glow(w: u32, h: u32, label: &str) -> ChromePiece {
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let fall = |at: u32, of: u32| {
                let t = (at as f32 + 0.5) / of as f32 * 2.0 - 1.0;
                (1.0 - t * t).max(0.0)
            };
            let a = fall(x, w) * fall(y, h);
            rgba.extend_from_slice(&[255, 96, 72, (a * a * 220.0) as u8]);
        }
    }
    ChromePiece {
        label: label.to_owned(),
        width: w,
        height: h,
        rgba,
    }
}

fn decode(bytes: &[u8]) -> Option<RgbaImage> {
    image::load_from_memory_with_format(bytes, ImageFormat::Png)
        .map_err(|error| log::warn!("Could not decode the Modern menu art: {error}"))
        .ok()
        .map(|image| image.into_rgba8())
}

/// `image` resampled by `scale`, at least one pixel each way.
fn resampled(image: &RgbaImage, scale: f32, label: &str) -> ChromePiece {
    let w = ((image.width() as f32 * scale).round() as u32).clamp(1, 4096);
    let h = ((image.height() as f32 * scale).round() as u32).clamp(1, 4096);
    let out = image::imageops::resize(image, w, h, FilterType::Triangle);
    ChromePiece {
        label: label.to_owned(),
        width: w,
        height: h,
        rgba: out.into_raw(),
    }
}

impl ModernMenuArt {
    /// The art at `scale`, kept when `current` already has it.
    pub(crate) fn ensure(
        current: &mut Option<Self>,
        gpu: &GpuContext,
        batch: &BatchRenderer,
        scale: ArtScale,
    ) {
        if current.as_ref().is_none_or(|art| art.key != scale.key()) {
            // A failure keeps the old art rather than none.
            if let Some(art) = Self::build(gpu, batch, scale) {
                *current = Some(art);
            }
        }
    }

    fn build(gpu: &GpuContext, batch: &BatchRenderer, scale: ArtScale) -> Option<Self> {
        let key = scale.key();
        let [fs, ps, bs, rs] = key.map(|k| k as f32 / 128.0);
        let mut pieces = vec![
            resampled(&decode(FRAME_PNG)?, fs, "frame"),
            resampled(&decode(PANEL_PNG)?, ps, "panel"),
            resampled(&decode(RADAR_PNG)?, rs, "radar"),
        ];
        for png in BUTTON_PNGS {
            pieces.push(resampled(&decode(png)?, bs, "button"));
        }
        pieces.push(glow(128, 24, "sweep-h"));
        pieces.push(glow(24, 128, "sweep-v"));
        let (texture, entries) = pack_chrome_atlas(gpu, batch, "Modern menu art", &pieces)?;
        let edges = |edges: [f32; 4], scale: f32| edges.map(|e| (e * scale).round().max(1.0));
        let button = |i: usize| {
            let cap = (entries[i].pixel_size[1] * BUTTON_CAP).round().max(1.0);
            Slice {
                entry: entries[i],
                edges: [cap, 0.0, cap, 0.0],
            }
        };
        Some(Self {
            key,
            texture,
            frame: Slice {
                entry: entries[0],
                edges: edges(FRAME_ART.edges, fs),
            },
            panel: Slice {
                entry: entries[1],
                edges: edges([0.0, PANEL_ART.top, 0.0, PANEL_ART.foot], ps),
            },
            radar: entries[2],
            buttons: std::array::from_fn(|look| button(3 + look)),
            sweep_h: entries[7],
            sweep_v: entries[8],
        })
    }
}

/// A part of `entry` in its own pixels `(x, y, w, h)` as UVs.
fn part(entry: ChromeAtlasEntry, x: f32, y: f32, w: f32, h: f32) -> ([f32; 2], [f32; 2]) {
    let (pw, ph) = (entry.pixel_size[0].max(1.0), entry.pixel_size[1].max(1.0));
    let (u, v) = (entry.uv_size[0] / pw, entry.uv_size[1] / ph);
    (
        [entry.uv_origin[0] + x * u, entry.uv_origin[1] + y * v],
        [w * u, h * v],
    )
}

/// `entry` whole over `rect`.
pub(crate) fn sprite(entry: ChromeAtlasEntry, rect: RectPx, alpha: f32) -> Option<SpriteInstance> {
    (rect.w > 0 && rect.h > 0 && alpha > 0.0).then(|| {
        shell_paint::quad(
            [rect.x as f32, rect.y as f32],
            [rect.w as f32, rect.h as f32],
            (entry.uv_origin, entry.uv_size),
            [1.0; 3],
            alpha,
            shell_paint::MOVIE_DEPTH,
        )
    })
}

/// One axis of a slice: `(source start, source length, screen start,
/// screen length)` for the start edge, the middle and the end edge. The
/// source is `source` long with edges `edges`; the screen is `len` from
/// `at`, the edges drawn `drawn` long. A screen shorter than its two edges
/// shares itself between them.
type Span = (f32, f32, f32, f32);

fn spans(source: f32, edges: (f32, f32), at: f32, len: f32, drawn: (f32, f32)) -> [Span; 3] {
    let (start, end) = edges;
    let fit = (len / (drawn.0 + drawn.1).max(1.0)).min(1.0);
    let (a, b) = (drawn.0 * fit, drawn.1 * fit);
    [
        (0.0, start, at, a),
        (
            start,
            (source - start - end).max(0.0),
            at + a,
            (len - a - b).max(0.0),
        ),
        (source - end, end, at + len - b, b),
    ]
}

/// `slice` over `rect`: its corners at their drawn size, its edges and
/// middle stretched. `hollow` leaves the middle out.
pub(crate) fn nine_slice(
    slice: Slice,
    rect: RectPx,
    alpha: f32,
    hollow: bool,
    out: &mut Vec<SpriteInstance>,
) {
    if rect.w <= 0 || rect.h <= 0 || alpha <= 0.0 {
        return;
    }
    let (pw, ph) = (slice.entry.pixel_size[0], slice.entry.pixel_size[1]);
    let [l, t, r, b] = slice.edges;
    let cols = spans(pw, (l, r), rect.x as f32, rect.w as f32, (l, r));
    let rows = spans(ph, (t, b), rect.y as f32, rect.h as f32, (t, b));
    push_grid(slice.entry, &cols, &rows, alpha, hollow, out);
}

/// `slice` scaled to `rect`'s width at its own shape, stretched only
/// between its top and bottom edges.
pub(crate) fn column_slice(slice: Slice, rect: RectPx, alpha: f32, out: &mut Vec<SpriteInstance>) {
    if rect.w <= 0 || rect.h <= 0 || alpha <= 0.0 {
        return;
    }
    let (pw, ph) = (slice.entry.pixel_size[0], slice.entry.pixel_size[1]);
    let k = rect.w as f32 / pw.max(1.0);
    let [_, t, _, b] = slice.edges;
    let cols = [(0.0, pw, rect.x as f32, rect.w as f32)];
    let rows = spans(ph, (t, b), rect.y as f32, rect.h as f32, (t * k, b * k));
    push_grid(slice.entry, &cols, &rows, alpha, false, out);
}

/// `slice` across `rect` at the rect's height: its caps keep the art's
/// shape, its middle stretches.
pub(crate) fn row_slice(slice: Slice, rect: RectPx, alpha: f32, out: &mut Vec<SpriteInstance>) {
    if rect.w <= 0 || rect.h <= 0 || alpha <= 0.0 {
        return;
    }
    let (pw, ph) = (slice.entry.pixel_size[0], slice.entry.pixel_size[1]);
    let k = rect.h as f32 / ph.max(1.0);
    let [l, _, r, _] = slice.edges;
    let cols = spans(pw, (l, r), rect.x as f32, rect.w as f32, (l * k, r * k));
    let rows = [(0.0, ph, rect.y as f32, rect.h as f32)];
    push_grid(slice.entry, &cols, &rows, alpha, false, out);
}

fn push_grid(
    entry: ChromeAtlasEntry,
    cols: &[Span],
    rows: &[Span],
    alpha: f32,
    hollow: bool,
    out: &mut Vec<SpriteInstance>,
) {
    for (row, &(sy, sh, dy, dh)) in rows.iter().enumerate() {
        for (col, &(sx, sw, dx, dw)) in cols.iter().enumerate() {
            if hollow && row == 1 && col == 1 {
                continue;
            }
            if dw <= 0.0 || dh <= 0.0 || sw <= 0.0 || sh <= 0.0 {
                continue;
            }
            out.push(shell_paint::quad(
                [dx, dy],
                [dw, dh],
                part(entry, sx, sy, sw, sh),
                [1.0; 3],
                alpha,
                shell_paint::MOVIE_DEPTH,
            ));
        }
    }
}

#[cfg(all(test, tests_render_a_r))]
mod tests {
    use super::*;

    fn slice(size: f32, edge: f32) -> Slice {
        Slice {
            entry: ChromeAtlasEntry {
                uv_origin: [0.0, 0.0],
                uv_size: [1.0, 1.0],
                pixel_size: [size, size],
            },
            edges: [edge; 4],
        }
    }

    #[test]
    fn a_nine_slice_covers_its_rect_even_when_smaller_than_its_corners() {
        for rect in [RectPx::new(10, 20, 300, 200), RectPx::new(0, 0, 30, 12)] {
            let mut out = Vec::new();
            nine_slice(slice(64.0, 20.0), rect, 1.0, false, &mut out);
            let area: f32 = out.iter().map(|s| s.size[0] * s.size[1]).sum();
            assert!((area - (rect.w * rect.h) as f32).abs() < 0.5, "{rect:?}");
            for s in &out {
                assert!(s.position[0] >= rect.x as f32 && s.position[1] >= rect.y as f32);
                assert!(s.position[0] + s.size[0] <= (rect.x + rect.w) as f32 + 0.01);
                assert!(s.position[1] + s.size[1] <= (rect.y + rect.h) as f32 + 0.01);
            }
        }
    }
}
