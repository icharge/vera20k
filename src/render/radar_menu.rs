//! The art of the Radar menu style (`MenuStyle::Radar`,
//! docs/menu-styles.md): a neon red map under a radar whose sweep turns,
//! blips that flash as it passes them and pulse rings that ripple out from
//! them.
//!
//! The PNGs are the radar set made for YuriNET, prepared by
//! `tools/radar_menu_art.py` and embedded; none of it is retail art. The
//! radar is drawn on a 1920x1080 canvas whose pivot is its middle: the map
//! covers the window, and the radar's layers are placed so their pivot sits
//! where the menu wants it (`app::frontend::modern_menu_render`).
//!
//! The batch draws quads without rotation, so the sweep is turned on the
//! CPU: its art is read once into polar form (angle by radius), and each
//! frame a quarter-size picture of the canvas looks every pixel's angle and
//! radius up in it, turned by the sweep's angle. The picture is drawn
//! scaled with linear filtering, which keeps the soft sweep smooth.

use image::{ImageFormat, RgbaImage};

use crate::render::batch::{BatchRenderer, BatchTexture, SpriteInstance};
use crate::render::gpu::GpuContext;
use crate::render::menu_pack::{MenuPack, PictureSize};
use crate::render::shell_paint;
use crate::ui::shell::geom::RectPx;

const MAP_PNG: &[u8] = include_bytes!("radar_menu/map.png");
const GRID_PNG: &[u8] = include_bytes!("radar_menu/grid.png");
const SWEEP_PNG: &[u8] = include_bytes!("radar_menu/sweep.png");
const BLIP_PNG: &[u8] = include_bytes!("radar_menu/blip.png");
const PULSE_PNG: &[u8] = include_bytes!("radar_menu/pulse.png");

/// The radar's canvas and its pivot, in canvas pixels.
pub(crate) const CANVAS: (f32, f32) = (1920.0, 1080.0);
const PIVOT: (f32, f32) = (960.0, 540.0);
/// `sweep.png` is the canvas at half size.
const SWEEP_ART_SCALE: f32 = 0.5;

/// The sweep picture drawn each frame: the canvas at a quarter.
const SWEEP_W: u32 = 480;
const SWEEP_H: u32 = 270;
const SWEEP_STEP: f32 = CANVAS.0 / SWEEP_W as f32;
/// The polar form's angle steps (a whole turn) and radius steps (one per
/// sweep pixel, out to the canvas's corners).
const ANGLES: usize = 1024;
const RADII: usize = 280;

/// One turn of the sweep, clockwise.
const TURN_S: f64 = 4.5;
/// The compass bearing (degrees, 0 up, clockwise) of the sweep's leading
/// edge at rest: its sharp side, where the alpha rises steeply. The art
/// fades towards higher bearings from its sharp side, so the game reads it
/// mirrored about its brightest bearing (`polar_form`): the sharp side
/// then leads a clockwise turn and the fade trails it.
const LEADING_EDGE_DEG: f64 = 242.0;

/// The blips, in canvas pixels: the four the art places (`09_radar_blips`)
/// and more over the map, clear of the logo in the middle.
const BLIPS: [(f32, f32); 10] = [
    (709.0, 840.0),
    (864.0, 912.0),
    (752.0, 952.0),
    (557.0, 1030.0),
    (1250.0, 250.0),
    (1560.0, 600.0),
    (330.0, 520.0),
    (1300.0, 880.0),
    (560.0, 200.0),
    (1700.0, 300.0),
];
/// A blip's dot across, and the pulse ring's widest, in canvas pixels; the
/// art's dot fills 86 of its 128 pixels, its ring 122.
const BLIP_DOT: f32 = 20.0;
const BLIP_ART_FILL: f32 = 86.0 / 128.0;
const PULSE_ART_FILL: f32 = 122.0 / 128.0;
const PULSE_WIDEST: f32 = 120.0;
/// How long a blip stays lit after the sweep passes, and how long its
/// pulse runs.
const BLIP_FADE_S: f32 = 1.6;
const PULSE_S: f32 = 1.4;
/// What a blip keeps between passes.
const BLIP_REST: f32 = 0.12;

/// The map's tint: a touch darker than its art, so the menu reads over it.
const MAP_TINT: [f32; 3] = [0.85; 3];

pub(crate) struct RadarMenuArt {
    map: BatchTexture,
    map_size: (u32, u32),
    grid: BatchTexture,
    /// The blip (left) and the pulse ring (right), 128 pixels each.
    sprites: BatchTexture,
    sweep_texture: wgpu::Texture,
    sweep: BatchTexture,
    /// The sweep art's alpha, `ANGLES` rows of `RADII`.
    polar: Vec<u8>,
    /// Each sweep pixel's angle step and radius step; the radius past the
    /// art's reach is `RADII`.
    cells: Vec<(u16, u16)>,
    pixels: Vec<u8>,
    /// The angle step the sweep picture was last drawn at.
    drawn_at: Option<usize>,
}

/// The compass bearing of `(dx, dy)` (screen axes, y down) as a share of a
/// turn: 0 up, a quarter to the right.
fn bearing(dx: f32, dy: f32) -> f32 {
    (dx.atan2(-dy) / std::f32::consts::TAU).rem_euclid(1.0)
}

/// Where the sweep's art is brightest, as a compass bearing in degrees,
/// and the canvas radius its angular profile is read at: near enough the
/// pivot that every bearing of the wedge and its tail lies inside the art.
const SWEEP_PEAK_DEG: f32 = 232.0;
const PROFILE_RADIUS: f32 = 300.0;

/// The sweep art's alpha in polar form: row `a` is bearing `a / ANGLES`,
/// column `r` the canvas radius `r * SWEEP_STEP`. The art is cut by the
/// canvas's edges (its tail by the top of its box), so it is read as two
/// profiles: across bearings at `PROFILE_RADIUS`, and outwards along its
/// brightest bearing, held where that ray leaves the art. Their product is
/// the sweep at every bearing and radius, with no cut edges when turned.
fn polar_form(sweep: &RgbaImage) -> Vec<u8> {
    let (w, h) = (sweep.width() as i32, sweep.height() as i32);
    // The art's alpha at bearing `turn` (radians) and canvas radius
    // `radius`; `None` outside the art. The art is one channel (grey).
    let sample = |turn: f32, radius: f32| {
        let (sin, cos) = turn.sin_cos();
        let radius = radius * SWEEP_ART_SCALE;
        let x = (PIVOT.0 * SWEEP_ART_SCALE + radius * sin).round() as i32;
        let y = (PIVOT.1 * SWEEP_ART_SCALE - radius * cos).round() as i32;
        ((0..w).contains(&x) && (0..h).contains(&y))
            .then(|| f32::from(sweep.get_pixel(x as u32, y as u32).0[0]))
    };
    let peak = SWEEP_PEAK_DEG.to_radians();
    let mirrored = |turn: f32| 2.0 * peak - turn;
    let reference = sample(peak, PROFILE_RADIUS).unwrap_or(0.0).max(1.0);
    let mut held = 0.0;
    let outwards: Vec<f32> = (0..RADII)
        .map(|r| {
            if let Some(alpha) = sample(peak, r as f32 * SWEEP_STEP) {
                held = alpha / reference;
            }
            held
        })
        .collect();
    let mut polar = vec![0; ANGLES * RADII];
    for (a, row) in polar.chunks_exact_mut(RADII).enumerate() {
        let turn = a as f32 / ANGLES as f32 * std::f32::consts::TAU;
        let across = sample(mirrored(turn), PROFILE_RADIUS).unwrap_or(0.0);
        for (out, along) in row.iter_mut().zip(&outwards) {
            *out = (across * along).round().clamp(0.0, 255.0) as u8;
        }
    }
    polar
}

/// Each sweep pixel's angle and radius steps.
fn sweep_cells() -> Vec<(u16, u16)> {
    let mut cells = Vec::with_capacity((SWEEP_W * SWEEP_H) as usize);
    for y in 0..SWEEP_H {
        for x in 0..SWEEP_W {
            let dx = (x as f32 + 0.5) * SWEEP_STEP - PIVOT.0;
            let dy = (y as f32 + 0.5) * SWEEP_STEP - PIVOT.1;
            let a = (bearing(dx, dy) * ANGLES as f32) as usize % ANGLES;
            let r = ((dx.hypot(dy) / SWEEP_STEP).round() as usize).min(RADII);
            cells.push((a as u16, r as u16));
        }
    }
    cells
}

/// The sweep's turn at `now_ms`, as a share of a turn clockwise.
fn sweep_turn(now_ms: u64) -> f64 {
    ((now_ms as f64 / 1000.0) / TURN_S).fract()
}

/// How long ago, in seconds, the sweep's leading edge last passed the
/// bearing `at` (a share of a turn) at `now_ms`.
fn since_swept(at: f32, now_ms: u64) -> f32 {
    let edge = (LEADING_EDGE_DEG / 360.0 + sweep_turn(now_ms)).rem_euclid(1.0);
    // The edge moves to higher bearings: it is past `at` by how far above
    // `at` it now is.
    let behind = (edge - f64::from(at)).rem_euclid(1.0);
    (behind * TURN_S) as f32
}

/// The map's part that covers `window` at its own shape, cut evenly on the
/// longer axis: its UV origin and size.
fn cover_uv((w, h): (u32, u32), window: RectPx) -> ([f32; 2], [f32; 2]) {
    let art = w as f32 / h.max(1) as f32;
    let screen = window.w.max(1) as f32 / window.h.max(1) as f32;
    if screen > art {
        let v = art / screen;
        ([0.0, (1.0 - v) / 2.0], [1.0, v])
    } else {
        let u = screen / art;
        ([(1.0 - u) / 2.0, 0.0], [u, 1.0])
    }
}

/// The radar's draws, back to front.
pub(crate) struct RadarScene<'a> {
    pub(crate) layers: Vec<(&'a BatchTexture, Vec<SpriteInstance>)>,
}

impl RadarMenuArt {
    /// The art, built once. Each picture is `pack`'s own where it has one:
    /// the map at any size (it covers the window), the others at the
    /// built-in picture's size, since they are placed on the radar's canvas.
    pub(crate) fn ensure(
        current: &mut Option<Self>,
        gpu: &GpuContext,
        batch: &BatchRenderer,
        pack: &MenuPack,
    ) {
        if current.is_none() {
            *current = Self::build(gpu, batch, pack);
        }
    }

    fn build(gpu: &GpuContext, batch: &BatchRenderer, pack: &MenuPack) -> Option<Self> {
        let decode =
            |name: &str, built_in: &[u8]| pack.picture(name, built_in, PictureSize::AsBuiltIn);
        let map = pack.picture("map.png", MAP_PNG, PictureSize::Any)?;
        let grid = decode("grid.png", GRID_PNG)?;
        let sweep = decode("sweep.png", SWEEP_PNG)?;
        let (blip, pulse) = (
            decode("blip.png", BLIP_PNG)?,
            decode("pulse.png", PULSE_PNG)?,
        );
        let mut sprites = RgbaImage::new(256, 128);
        image::imageops::replace(&mut sprites, &blip, 0, 0);
        image::imageops::replace(&mut sprites, &pulse, 128, 0);
        let limit = gpu.device.limits().max_texture_dimension_2d;
        if map.width().max(map.height()).max(grid.width()) > limit {
            log::warn!("The Radar menu art is larger than this GPU's {limit} px textures");
            return None;
        }
        let texture = |image: &RgbaImage| {
            batch
                .create_updatable_texture(
                    &gpu.device,
                    &gpu.queue,
                    image.as_raw(),
                    image.width(),
                    image.height(),
                    wgpu::FilterMode::Linear,
                )
                .1
        };
        let pixels = vec![0; (SWEEP_W * SWEEP_H * 4) as usize];
        let (sweep_texture, sweep_batch) = batch.create_updatable_texture(
            &gpu.device,
            &gpu.queue,
            &pixels,
            SWEEP_W,
            SWEEP_H,
            wgpu::FilterMode::Linear,
        );
        Some(Self {
            map: texture(&map),
            map_size: map.dimensions(),
            grid: texture(&grid),
            sprites: texture(&sprites),
            sweep_texture,
            sweep: sweep_batch,
            polar: polar_form(&sweep),
            cells: sweep_cells(),
            pixels,
            drawn_at: None,
        })
    }

    /// Turn the sweep picture to `now_ms`: redrawn only when it has turned
    /// a step since.
    pub(crate) fn turn(&mut self, gpu: &GpuContext, now_ms: u64) {
        let step = ((sweep_turn(now_ms) * ANGLES as f64).round() as i64).rem_euclid(ANGLES as i64)
            as usize;
        if self.drawn_at == Some(step) {
            return;
        }
        self.drawn_at = Some(step);
        for (&(a, r), px) in self.cells.iter().zip(self.pixels.chunks_exact_mut(4)) {
            let r = usize::from(r);
            let alpha = if r < RADII {
                // The pixel at bearing `a` shows the art's bearing `a - step`.
                let from = (usize::from(a) + ANGLES - step) % ANGLES;
                self.polar[from * RADII + r]
            } else {
                0
            };
            px.copy_from_slice(&[255, 0, 0, alpha]);
        }
        gpu.queue.write_texture(
            self.sweep_texture.as_image_copy(),
            &self.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SWEEP_W * 4),
                rows_per_image: Some(SWEEP_H),
            },
            wgpu::Extent3d {
                width: SWEEP_W,
                height: SWEEP_H,
                depth_or_array_layers: 1,
            },
        );
    }

    /// The radar over `window` with its pivot at `pivot` (screen pixels), at
    /// `now_ms`. The map covers the window; the radar keeps the canvas's
    /// shape at the scale that covers the window.
    pub(crate) fn scene(&self, window: RectPx, pivot: [f32; 2], now_ms: u64) -> RadarScene<'_> {
        let depth = shell_paint::MOVIE_DEPTH;
        let full = ([0.0, 0.0], [1.0, 1.0]);
        let at = [window.x as f32, window.y as f32];
        let size = [window.w as f32, window.h as f32];
        let map = shell_paint::quad(
            at,
            size,
            cover_uv(self.map_size, window),
            MAP_TINT,
            1.0,
            depth,
        );
        let s = (size[0] / CANVAS.0).max(size[1] / CANVAS.1);
        let canvas_at = [pivot[0] - PIVOT.0 * s, pivot[1] - PIVOT.1 * s];
        let canvas = |x: f32, y: f32| [canvas_at[0] + x * s, canvas_at[1] + y * s];
        let canvas_size = [CANVAS.0 * s, CANVAS.1 * s];
        let grid = shell_paint::quad(canvas_at, canvas_size, full, [1.0; 3], 0.9, depth);
        let sweep = shell_paint::quad(canvas_at, canvas_size, full, [1.0; 3], 0.85, depth);
        let blip_uv = ([0.0, 0.0], [0.5, 1.0]);
        let pulse_uv = ([0.5, 0.0], [0.5, 1.0]);
        let mut sprites = Vec::with_capacity(BLIPS.len() * 2);
        for &(x, y) in &BLIPS {
            let age = since_swept(bearing(x - PIVOT.0, y - PIVOT.1), now_ms);
            let centre = canvas(x, y);
            let square = |across: f32| {
                let side = across * s;
                (
                    [centre[0] - side / 2.0, centre[1] - side / 2.0],
                    [side, side],
                )
            };
            if age < PULSE_S {
                let t = age / PULSE_S;
                let ring = BLIP_DOT + (PULSE_WIDEST - BLIP_DOT) * t;
                let (p, side) = square(ring / PULSE_ART_FILL);
                let fade = (1.0 - t) * (1.0 - t);
                sprites.push(shell_paint::quad(p, side, pulse_uv, [1.0; 3], fade, depth));
            }
            let lit = BLIP_REST + (1.0 - BLIP_REST) * (-age / BLIP_FADE_S * 3.0).exp();
            let (p, side) = square(BLIP_DOT / BLIP_ART_FILL);
            sprites.push(shell_paint::quad(p, side, blip_uv, [1.0; 3], lit, depth));
        }
        RadarScene {
            layers: vec![
                (&self.map, vec![map]),
                (&self.grid, vec![grid]),
                (&self.sweep, vec![sweep]),
                (&self.sprites, sprites),
            ],
        }
    }
}

#[cfg(all(test, tests_render_a_r))]
mod tests {
    use super::*;

    #[test]
    fn a_blip_lights_as_the_sweeps_leading_edge_reaches_it() {
        // At time 0 the edge is on its rest bearing; a blip there was just
        // swept, one a little behind it (below: the sweep turns clockwise)
        // a moment ago, one a little ahead not for almost a whole turn.
        let edge = (LEADING_EDGE_DEG / 360.0) as f32;
        assert!(since_swept(edge, 0) < 0.01);
        assert!(since_swept(edge - 0.01, 0) < 0.1);
        assert!(since_swept(edge + 0.01, 0) > TURN_S as f32 * 0.9);
        // A quarter turn on, the edge has moved a quarter clockwise.
        let quarter = (TURN_S * 250.0) as u64;
        assert!(since_swept(edge + 0.25, quarter) < 0.01);
    }
}
