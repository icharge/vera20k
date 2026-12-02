//! The art of the Modern menu style (`MenuStyle::Modern`,
//! docs/menu-styles.md): the window frame, the menu panel, its buttons and
//! the digital bar's lit stripes.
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
use crate::render::menu_pack::{MenuPack, PictureSize};
use crate::render::shell_paint;
use crate::ui::main_menu_shell::{FrameArt, StyleSpec};
use crate::ui::shell::geom::RectPx;

const FRAME_PNG: &[u8] = include_bytes!("modern_menu/frame.png");
const FRAME_GRID_PNG: &[u8] = include_bytes!("modern_menu/frame_grid.png");
const PANEL_PNG: &[u8] = include_bytes!("modern_menu/panel.png");
const BUTTON_PNGS: [&[u8]; 4] = [
    include_bytes!("modern_menu/button_normal.png"),
    include_bytes!("modern_menu/button_hover.png"),
    include_bytes!("modern_menu/button_pressed.png"),
    include_bytes!("modern_menu/button_disabled.png"),
];
/// The buttons' file names in a style's own folder (`render::menu_pack`),
/// in `BUTTON_PNGS` order.
const BUTTON_NAMES: [&str; 4] = [
    "button_normal.png",
    "button_hover.png",
    "button_pressed.png",
    "button_disabled.png",
];
/// The Radar style's own panel and buttons (`tools/radar_menu_art.py`):
/// see-through, with thin red radar lines, cut to Modern's geometry so the
/// same layout slices them.
const RADAR_PANEL_PNG: &[u8] = include_bytes!("radar_menu/panel.png");
const RADAR_BUTTON_PNGS: [&[u8]; 4] = [
    include_bytes!("radar_menu/button_normal.png"),
    include_bytes!("radar_menu/button_hover.png"),
    include_bytes!("radar_menu/button_pressed.png"),
    include_bytes!("radar_menu/button_disabled.png"),
];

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
/// and (unused now) a fourth kept at 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ArtScale {
    pub(crate) frame: f32,
    pub(crate) panel: f32,
    pub(crate) button: f32,
    pub(crate) radar: f32,
    /// The Radar style's see-through panel and buttons in place of Modern's.
    pub(crate) see_through: bool,
}

impl ArtScale {
    /// The scales rounded to a 128th, so a window being dragged rebuilds the
    /// atlas only when the art would change.
    fn key(self) -> [u32; 5] {
        let q = |v: f32| (v.clamp(0.02, 4.0) * 128.0).round() as u32;
        [
            q(self.frame),
            q(self.panel),
            q(self.button),
            q(self.radar),
            u32::from(self.see_through),
        ]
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
    key: [u32; 5],
    pub(crate) texture: BatchTexture,
    pub(crate) frame: Slice,
    pub(crate) panel: Slice,
    pub(crate) buttons: [Slice; 4],
    /// The frame's digital bar (by its psi plate) lit, its slanted stripes
    /// bright, at the frame's scale: drawn over the bar in a running chase.
    pub(crate) bar_lit: ChromeAtlasEntry,
    /// The frame's red grid lines alone, white on clear, laid out as the
    /// frame is: the scan lights draw through it, so they light only the
    /// lines (`frontend::modern_menu_render`).
    pub(crate) frame_grid: Slice,
    /// The style's own logo for the edition playing (`logo_yr.png`, or in
    /// RA2 mode `logo_ra2.png`, in its `menus/<Style>/` folder), at its own
    /// size. None without one: the logo built into the game shows
    /// (`main_menu_shell_chrome`).
    pub(crate) logo: Option<ChromeAtlasEntry>,
}

/// The digital bar's stripes lit, at frame scale `scale`: slanted bars as
/// `frame`'s art draws them (`FrameArt::bar`), bright red-orange.
fn bar_stripes(frame: &FrameArt, scale: f32) -> ChromePiece {
    let (_, _, bw, bh) = frame.bar;
    let w = ((bw * scale).round() as u32).clamp(1, 1024);
    let h = ((bh * scale).round() as u32).clamp(1, 256);
    let period = (frame.bar_period * scale).max(2.0);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        // The stripes lean right going up, as the art's do.
        let lean = (h - 1 - y) as f32 * 0.6;
        for x in 0..w {
            let at = (x as f32 + lean).rem_euclid(period);
            let on = at < period * 0.55;
            rgba.extend_from_slice(&[255, 196, 168, if on { 255 } else { 0 }]);
        }
    }
    ChromePiece {
        label: "bar-lit".to_owned(),
        width: w,
        height: h,
        rgba,
    }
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
    /// The art at `scale`, kept when `current` already has it. Each
    /// picture is `pack`'s own where it has one of the built-in picture's
    /// size, since the slice lines are measured on that.
    pub(crate) fn ensure(
        current: &mut Option<Self>,
        gpu: &GpuContext,
        batch: &BatchRenderer,
        scale: ArtScale,
        pack: &MenuPack,
        spec: &StyleSpec,
        notes: &mut Vec<String>,
    ) {
        if current.as_ref().is_none_or(|art| art.key != scale.key()) {
            // A failure keeps the old art rather than none.
            if let Some(art) = Self::build(gpu, batch, scale, pack, spec, notes) {
                *current = Some(art);
            }
        }
    }

    fn build(
        gpu: &GpuContext,
        batch: &BatchRenderer,
        scale: ArtScale,
        pack: &MenuPack,
        spec: &StyleSpec,
        notes: &mut Vec<String>,
    ) -> Option<Self> {
        let (frame_art, panel_art) = (&spec.frame, &spec.panel_art);
        // Each picture at the size the style's layout measures it at.
        let px = |v: f32| v.round().clamp(1.0, 8192.0) as u32;
        let frame_size = PictureSize::Exactly(px(frame_art.size.0), px(frame_art.size.1));
        let panel_size = PictureSize::Width(px(panel_art.width));
        let button_size = PictureSize::Height(px(spec.button_art_height));
        let key = scale.key();
        let [fs, ps, bs, _, _] = key.map(|k| k as f32 / 128.0);
        let (panel_png, button_pngs) = if scale.see_through {
            (RADAR_PANEL_PNG, RADAR_BUTTON_PNGS)
        } else {
            (PANEL_PNG, BUTTON_PNGS)
        };
        let mut pieces = vec![
            resampled(
                &pack.picture("frame.png", FRAME_PNG, frame_size, notes)?,
                fs,
                "frame",
            ),
            resampled(
                &pack.picture("panel.png", panel_png, panel_size, notes)?,
                ps,
                "panel",
            ),
            bar_stripes(frame_art, fs),
        ];
        for (name, png) in BUTTON_NAMES.into_iter().zip(button_pngs) {
            pieces.push(resampled(
                &pack.picture(name, png, button_size, notes)?,
                bs,
                "button",
            ));
        }
        pieces.push(resampled(
            &pack.picture("frame_grid.png", FRAME_GRID_PNG, frame_size, notes)?,
            fs,
            "frame-grid",
        ));
        // The pack's own logo, last, so the entries before it keep their
        // places with or without one.
        let logo_name = if crate::util::ra2_launch::enabled() {
            "logo_ra2.png"
        } else {
            "logo_yr.png"
        };
        let logo_at = pack.own_picture(logo_name).map(|logo| {
            pieces.push(ChromePiece {
                label: "logo".to_owned(),
                width: logo.width(),
                height: logo.height(),
                rgba: logo.into_raw(),
            });
            pieces.len() - 1
        });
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
                edges: edges(frame_art.edges, fs),
            },
            panel: Slice {
                entry: entries[1],
                edges: edges([0.0, panel_art.top, 0.0, panel_art.foot], ps),
            },
            bar_lit: entries[2],
            buttons: std::array::from_fn(|look| button(3 + look)),
            frame_grid: Slice {
                entry: entries[7],
                edges: edges(frame_art.edges, fs),
            },
            logo: logo_at.and_then(|at| entries.get(at).copied()),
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

/// [`nine_slice`] over `rect`, only where it lies inside `clip` (`[x0, y0,
/// x1, y1]`, screen pixels), tinted `tint`: the part of the art under a
/// window, its texture cut to match.
pub(crate) fn nine_slice_clipped(
    slice: Slice,
    rect: RectPx,
    clip: [f32; 4],
    tint: [f32; 3],
    alpha: f32,
    out: &mut Vec<SpriteInstance>,
) {
    let mut all = Vec::new();
    nine_slice(slice, rect, alpha, true, &mut all);
    let [cx0, cy0, cx1, cy1] = clip;
    for quad in all {
        let [x, y] = quad.position;
        let [w, h] = quad.size;
        let (x0, y0) = (x.max(cx0), y.max(cy0));
        let (x1, y1) = ((x + w).min(cx1), (y + h).min(cy1));
        if x1 <= x0 || y1 <= y0 || w <= 0.0 || h <= 0.0 {
            continue;
        }
        let [u, v] = quad.uv_origin;
        let [uw, vh] = quad.uv_size;
        out.push(SpriteInstance {
            position: [x0, y0],
            size: [x1 - x0, y1 - y0],
            uv_origin: [u + (x0 - x) / w * uw, v + (y0 - y) / h * vh],
            uv_size: [(x1 - x0) / w * uw, (y1 - y0) / h * vh],
            tint,
            ..quad
        });
    }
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
