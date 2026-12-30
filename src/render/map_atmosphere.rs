// Copyright (c) 2026 Halvor Nikolai Rusten and VERA20K contributors.
// SPDX-License-Identifier: GPL-3.0-only
// Additional GPLv3 Section 7 terms apply where applicable; see LEGAL.md.

//! Optional theater lighting, `[VERA] MapAtmosphere=`. The snapshots and weather
//! belong to the renderer. Neither the terrain cache nor the simulation sees them.

use super::batch::BatchRenderer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Theater {
    Snow,
    Temperate,
    Urban,
    NewUrban,
    Desert,
    Lunar,
}

impl From<&str> for Theater {
    fn from(name: &str) -> Self {
        if name.eq_ignore_ascii_case("SNOW") {
            Self::Snow
        } else if name.eq_ignore_ascii_case("URBAN") {
            Self::Urban
        } else if name.eq_ignore_ascii_case("NEWURBAN") {
            Self::NewUrban
        } else if name.eq_ignore_ascii_case("DESERT") {
            Self::Desert
        } else if name.eq_ignore_ascii_case("LUNAR") {
            Self::Lunar
        } else {
            Self::Temperate
        }
    }
}

/// File units are percentages except for shadow length (world pixels).
/// No profile, replay, map or gameplay owner needs to know these controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapAtmosphere {
    pub enabled: bool,
    pub grade: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub shadow_tint: f32,
    pub shadow_length: f32,
    pub shadow_strength: f32,
    pub cloud_strength: f32,
    pub cloud_scale: f32,
    pub cloud_speed: f32,
    pub sun_strength: f32,
    pub sun_x: f32,
    pub sun_width: f32,
    pub bloom: f32,
    pub bloom_threshold: f32,
    pub fog: f32,
    pub snow: f32,
    pub snow_speed: f32,
    /// How much of the map's own light is taken out before grading.
    pub balance: f32,
    pub exposure: f32,
    /// The map light that counts as full day, `0` for any. Darker maps are dimmed
    /// less and get less sun: a night map stays as dark as it is.
    full_day: f32,
    // Linear colours and the fraction of the grade spared on warm accents.
    dark_tint: [f32; 3],
    lit_tint: [f32; 3],
    warm_accent: f32,
    shadow_absorption: [f32; 3],
    cloud_absorption: [f32; 3],
    cloud_edge: f32,
    sun_colour: [f32; 3],
    snow_glint: bool,
    bend_sun: bool,
    fog_colour: [f32; 3],
    fog_uses_scene_light: bool,
    flake_colour: [f32; 3],
    // Squared distance weights, far and near radii, then velocities in pixels/s.
    flake_shape: [f32; 4],
    drift: [f64; 4],
}

impl Default for MapAtmosphere {
    fn default() -> Self {
        Self {
            enabled: false,
            grade: 100.0,
            contrast: 118.0,
            saturation: 80.0,
            shadow_tint: 100.0,
            shadow_length: 75.0,
            shadow_strength: 80.0,
            cloud_strength: 48.0,
            cloud_scale: 75.0,
            cloud_speed: 200.0,
            sun_strength: 75.0,
            sun_x: 19.0,
            sun_width: 7.0,
            bloom: 50.0,
            bloom_threshold: 60.0,
            fog: 40.0,
            snow: 100.0,
            snow_speed: 100.0,
            balance: 100.0,
            exposure: 40.0,
            full_day: 0.0,
            dark_tint: [0.60, 0.80, 1.12],
            lit_tint: [0.88, 1.0, 1.17],
            warm_accent: 0.9,
            shadow_absorption: [1.0, 0.74, 0.42],
            cloud_absorption: [1.18, 1.0, 0.72],
            cloud_edge: 0.44,
            sun_colour: [1.0, 0.982, 0.891],
            snow_glint: true,
            bend_sun: false,
            fog_colour: [0.48, 0.62, 0.78],
            fog_uses_scene_light: false,
            flake_colour: [0.9, 0.96, 1.0],
            flake_shape: [1.0, 0.63, 0.86, 1.85],
            drift: [8.0, 23.0, 17.0, 44.0],
        }
    }
}

impl MapAtmosphere {
    pub fn for_theater(name: &str) -> Self {
        Self::preset(Theater::from(name))
    }

    fn preset(theater: Theater) -> Self {
        // Keep the map's dusk, night and local lights outside the snow theater.
        let temperate = Self {
            balance: 0.0,
            exposure: 53.0,
            full_day: 1.0,
            contrast: 112.0,
            saturation: 91.0,
            dark_tint: [0.76, 0.93, 1.16],
            lit_tint: [0.97, 0.99, 1.0],
            warm_accent: 0.4,
            shadow_length: 80.0,
            shadow_strength: 83.0,
            shadow_absorption: [1.0, 0.92, 0.80],
            cloud_strength: 46.0,
            cloud_edge: 0.55,
            cloud_scale: 75.0,
            cloud_speed: 75.0,
            cloud_absorption: [1.1, 1.0, 0.82],
            sun_strength: 200.0,
            sun_x: 30.0,
            sun_width: 13.0,
            sun_colour: [1.0, 0.8, 0.45],
            snow_glint: false,
            bend_sun: true,
            // By day only paint would glow: yellow buses, white cars.
            bloom: 0.0,
            fog: 16.0,
            fog_colour: [0.68, 0.62, 0.52],
            fog_uses_scene_light: true,
            snow: 0.0,
            ..Self::default()
        };
        let urban = Self {
            exposure: 57.0,
            contrast: 110.0,
            saturation: 98.0,
            dark_tint: [0.76, 0.91, 1.14],
            lit_tint: [0.93, 0.98, 1.04],
            warm_accent: 0.9,
            shadow_length: 65.0,
            shadow_strength: 80.0,
            shadow_absorption: [1.0, 0.98, 0.95],
            cloud_strength: 44.0,
            cloud_absorption: [1.03, 1.0, 0.96],
            sun_width: 15.0,
            sun_colour: [1.0, 0.90, 0.72],
            fog: 12.0,
            fog_colour: [0.6, 0.59, 0.56],
            cloud_scale: 72.0,
            ..temperate
        };
        match theater {
            Theater::Snow => Self::default(),
            Theater::Temperate => temperate,
            Theater::NewUrban => Self {
                exposure: 61.0,
                contrast: 105.0,
                cloud_strength: 41.0,
                shadow_strength: 76.0,
                dark_tint: [0.84, 0.95, 1.10],
                cloud_scale: 85.0,
                sun_colour: [1.0, 0.87, 0.64],
                ..urban
            },
            Theater::Urban => urban,
            Theater::Desert => Self {
                saturation: 98.0,
                dark_tint: [0.80, 0.91, 1.10],
                lit_tint: [0.99, 0.98, 0.97],
                warm_accent: 0.65,
                shadow_length: 95.0,
                shadow_strength: 88.0,
                shadow_absorption: [0.94, 1.0, 0.88],
                cloud_strength: 43.0,
                cloud_edge: 0.54,
                cloud_absorption: [1.08, 1.0, 0.82],
                sun_width: 16.0,
                sun_colour: [1.0, 0.88, 0.62],
                fog: 18.0,
                fog_colour: [0.84, 0.59, 0.31],
                snow: 70.0,
                flake_colour: [0.85, 0.62, 0.34],
                flake_shape: [0.22, 1.0, 0.42, 0.68],
                drift: [43.0, 3.0, 79.0, 7.0],
                exposure: 52.0,
                contrast: 112.0,
                cloud_scale: 85.0,
                ..temperate
            },
            Theater::Lunar => Self {
                exposure: 63.0,
                contrast: 110.0,
                saturation: 100.0,
                dark_tint: [0.94, 0.975, 1.02],
                lit_tint: [0.96, 0.99, 1.01],
                warm_accent: 0.9,
                shadow_strength: 86.0,
                shadow_absorption: [1.0, 0.99, 0.98],
                cloud_strength: 0.0,
                bend_sun: false,
                fog: 0.0,
                full_day: 0.65,
                sun_colour: [0.95, 0.97, 1.0],
                sun_width: 11.0,
                ..temperate
            },
        }
    }

    #[cfg(any(not(target_arch = "wasm32"), test))]
    fn with_overrides(mut self, text: &str, warned: &mut u32) -> Self {
        // Each key has a stable warning bit across reloads.
        let mut bit = 1u32;
        let mut read = |key: &str, valid: &mut dyn FnMut(&str) -> bool| {
            let value = text
                .trim_start_matches('\u{feff}')
                .lines()
                .rev()
                .find_map(|line| {
                    let (name, value) = line.split_once('=')?;
                    name.trim().eq_ignore_ascii_case(key).then(|| value.trim())
                });
            if let Some(value) = value
                && !valid(value)
                && *warned & bit == 0
            {
                log::warn!("Map atmosphere: invalid {key}, keeping the preset value");
                *warned |= bit;
            }
            bit <<= 1;
        };
        let s = &mut self;
        read("Enabled", &mut |value| {
            s.enabled = match value {
                "1" => true,
                "0" => false,
                v if v.eq_ignore_ascii_case("true") => true,
                v if v.eq_ignore_ascii_case("false") => false,
                _ => return false,
            };
            true
        });
        let mut number = |key, field: &mut f32, min, max| {
            read(key, &mut |value| {
                let Some(n) = value.parse::<f32>().ok().filter(|n| n.is_finite()) else {
                    return false;
                };
                *field = n.clamp(min, max);
                true
            });
        };
        number("Grade", &mut s.grade, 0.0, 100.0);
        number("Contrast", &mut s.contrast, 50.0, 150.0);
        number("Saturation", &mut s.saturation, 0.0, 150.0);
        number("ShadowTint", &mut s.shadow_tint, 0.0, 100.0);
        number("ShadowLength", &mut s.shadow_length, 0.0, 128.0);
        number("ShadowStrength", &mut s.shadow_strength, 0.0, 95.0);
        number("CloudStrength", &mut s.cloud_strength, 0.0, 65.0);
        number("CloudScale", &mut s.cloud_scale, 10.0, 500.0);
        number("CloudSpeed", &mut s.cloud_speed, 0.0, 500.0);
        number("SunStrength", &mut s.sun_strength, 0.0, 200.0);
        number("SunX", &mut s.sun_x, 0.0, 100.0);
        number("SunWidth", &mut s.sun_width, 0.5, 50.0);
        number("Bloom", &mut s.bloom, 0.0, 150.0);
        number("BloomThreshold", &mut s.bloom_threshold, 0.0, 100.0);
        number("Fog", &mut s.fog, 0.0, 80.0);
        number("Snow", &mut s.snow, 0.0, 200.0);
        number("SnowSpeed", &mut s.snow_speed, 0.0, 500.0);
        number("Balance", &mut s.balance, 0.0, 100.0);
        number("Exposure", &mut s.exposure, 10.0, 200.0);
        self
    }
}

/// Wall time throttles filesystem access only, even during accelerated captures.
/// All shader motion comes from the tactical composite's supplied clock.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct SettingsFile {
    path: std::path::PathBuf,
    text: String,
    checked: Option<std::time::Instant>,
    modified: Option<std::time::SystemTime>,
    warned: u32,
}

#[cfg(not(target_arch = "wasm32"))]
impl SettingsFile {
    fn from_env() -> Option<Self> {
        let path = std::env::var_os("VERA20K_MAP_ATMOSPHERE").filter(|s| !s.is_empty())?;
        Some(Self {
            path: path.into(),
            ..Self::default()
        })
    }

    fn poll(&mut self) -> bool {
        if self.checked.is_some_and(|t| t.elapsed().as_millis() < 500) {
            return false;
        }
        self.checked = Some(std::time::Instant::now());
        let result = std::fs::metadata(&self.path)
            .and_then(|m| m.modified())
            .and_then(|mtime| {
                if self.modified == Some(mtime) {
                    return Ok(false);
                }
                self.text = std::fs::read_to_string(&self.path)?;
                self.modified = Some(mtime);
                Ok(true)
            });
        result.unwrap_or_else(|error| {
            let changed = self.modified.take().is_some();
            self.text.clear();
            const IO_WARNING: u32 = 1 << 31;
            if self.warned & IO_WARNING == 0 {
                log::warn!(
                    "Map atmosphere: {}: {error}, using the preset",
                    self.path.display()
                );
                self.warned |= IO_WARNING;
            }
            changed
        })
    }
}

fn shader_source() -> String {
    super::tactical_shader::world_source(include_str!("map_atmosphere.wgsl"))
}

// vec4 rows keep the same uniform layout on WebGL2 and native devices.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    rect: [f32; 4],
    grade: [f32; 4],
    shadow: [f32; 4],
    sun: [f32; 4],
    weather: [f32; 4],
    flakes: [f32; 4],
    light: [f32; 4],
    dark_tint: [f32; 4],
    lit_tint: [f32; 4],
    shadow_absorption: [f32; 4],
    cloud_absorption: [f32; 4],
    sun_colour: [f32; 4],
    fog_colour: [f32; 4],
    flake_colour: [f32; 4],
    flake_shape: [f32; 4],
}

impl Params {
    fn new(s: MapAtmosphere, map_light: [f32; 3], rect: [u32; 4], clock_ms: u64) -> Self {
        // Keep sub-pixel motion even when the clock is machine uptime. Drift
        // repeats every 256 lattice cells, independently along each axis.
        let seconds = clock_ms as f64 * 0.001;
        let drift = |speed: f64, spacing: f64| {
            (seconds * f64::from(s.snow_speed) * 0.01 * speed).rem_euclid(spacing * 256.0) as f32
        };
        let row = |[r, g, b]: [f32; 3], w| [r, g, b, w];
        let [r, g, b] = map_light;
        let day = if s.full_day > 0.0 {
            ((0.3 * r + 0.55 * g + 0.15 * b) / s.full_day - 0.6) / 0.35
        } else {
            1.0
        };
        let day = if day.is_finite() {
            day.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let sun = s.sun_strength * day;
        let exposure = 100.0 + (s.exposure - 100.0) * day;
        Self {
            rect: rect.map(|n| n as f32),
            grade: [s.grade, s.contrast, s.saturation, s.shadow_tint].map(|n| n * 0.01),
            shadow: [
                s.shadow_length,
                s.shadow_strength * 0.01,
                s.cloud_strength * 0.01,
                s.cloud_scale * 0.01,
            ],
            sun: [sun, s.sun_x, s.sun_width, s.bloom].map(|n| n * 0.01),
            weather: [
                s.bloom_threshold * 0.01,
                s.fog * 0.01,
                s.snow * 0.01,
                (seconds % 86400.0) as f32 * s.cloud_speed * 0.01,
            ],
            flakes: if s.snow > 0.0 {
                let [x, y, u, v] = s.drift;
                [
                    drift(x, 53.0),
                    drift(y, 53.0),
                    drift(u, 113.0),
                    drift(v, 113.0),
                ]
            } else {
                [0.0; 4]
            },
            light: {
                // A map may set any light, even none: never divide by it raw.
                let [r, g, b] = map_light.map(|light| {
                    let light = if light.is_finite() {
                        light.clamp(0.2, 2.0)
                    } else {
                        1.0
                    };
                    1.0 + (light - 1.0) * s.balance * 0.01
                });
                [r, g, b, exposure * 0.01]
            },
            dark_tint: row(s.dark_tint, s.warm_accent),
            lit_tint: row(s.lit_tint, if s.bend_sun { 1.0 } else { 0.0 }),
            shadow_absorption: row(s.shadow_absorption, 0.0),
            cloud_absorption: row(s.cloud_absorption, s.cloud_edge),
            sun_colour: row(s.sun_colour, if s.snow_glint { 1.0 } else { 0.0 }),
            fog_colour: row(s.fog_colour, if s.fog_uses_scene_light { 1.0 } else { 0.0 }),
            flake_colour: row(s.flake_colour, 0.0),
            flake_shape: s.flake_shape,
        }
    }
}

/// All theaters share the same pipelines and snapshots.
#[derive(Default)]
pub struct MapAtmospherePass {
    settings: MapAtmosphere,
    theater: Option<Theater>,
    ticked: bool,
    generation: u64,
    map_light: Option<[f32; 3]>,
    /// The level of every cell's ground and of its bridge deck, or its ground
    /// again without one, row by row, with the map's width.
    levels: (u32, Vec<[i8; 2]>),
    min_level: i8,
    terrain_writes: Option<(u64, u64)>,
    levels_changed: bool,
    /// Frames until the levels are read again.
    levels_due: u32,
    #[cfg(not(target_arch = "wasm32"))]
    file: Option<SettingsFile>,
    resources: Option<Box<Resources>>,
}

impl MapAtmospherePass {
    pub fn new() -> Self {
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            file: SettingsFile::from_env(),
            ..Self::default()
        }
    }

    fn poll_settings(&mut self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if self.file.as_mut().is_some_and(SettingsFile::poll) {
            self.refresh_settings();
        }
        if !self.enabled() {
            self.resources = None;
        }
        self.enabled()
    }

    /// The tuning file can force the look onto any map for judging it.
    fn enabled(&self) -> bool {
        self.theater.is_some() && (self.ticked || self.settings.enabled)
    }

    fn refresh_settings(&mut self) {
        let Some(theater) = self.theater else { return };
        self.settings = MapAtmosphere::preset(theater);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(file) = &mut self.file {
            self.settings = self.settings.with_overrides(&file.text, &mut file.warned);
        }
    }

    fn choose(&mut self, ticked: bool, theater: Option<&str>) {
        self.ticked = ticked;
        let theater = theater.map(Theater::from);
        if theater != self.theater {
            self.theater = theater;
            self.refresh_settings();
        }
    }

    /// The host advances the generation on map installs, loads and replay seeks.
    pub fn prepare(
        &mut self,
        ticked: bool,
        generation: u64,
        theater: Option<&str>,
        light: Option<[f32; 3]>,
        terrain: Option<&crate::map::resolved_terrain::ResolvedTerrainGrid>,
    ) -> bool {
        self.choose(ticked, theater);
        self.map_light = light;
        if self.generation != generation || (terrain.is_none() && self.terrain_writes.is_some()) {
            self.generation = generation;
            self.levels.0 = 0;
            self.levels.1.clear();
            self.min_level = 0;
            self.terrain_writes = None;
            self.levels_due = 0;
            self.levels_changed = true;
        }
        let enabled = self.poll_settings();
        if !enabled {
            self.levels_due = 0;
        } else if let Some(terrain) = terrain {
            self.sync_levels(terrain);
        }
        enabled
    }

    fn sync_levels(&mut self, terrain: &crate::map::resolved_terrain::ResolvedTerrainGrid) {
        if self.levels_due > 0 {
            self.levels_due -= 1;
            return;
        }
        let writes = (terrain.mutation_epoch(), terrain.cells_writes());
        if self.terrain_writes == Some(writes) {
            return;
        }
        self.terrain_writes = Some(writes);
        self.levels_due = 30;
        let width = usize::from(terrain.width());
        let len = width * usize::from(terrain.height());
        let (old_width, levels) = &mut self.levels;
        if *old_width != width as u32 || levels.len() != len {
            *old_width = width as u32;
            levels.clear();
            levels.resize(len, [0; 2]);
            self.levels_changed = true;
        }
        self.min_level = 0;
        for cell in terrain.iter() {
            let (x, y) = (usize::from(cell.rx), usize::from(cell.ry));
            if x < width
                && let Some(slot) = levels.get_mut(y * width + x)
            {
                let ground = cell.level as i8;
                let deck = cell.bridge_deck_level_if_any().unwrap_or(cell.level) as i8;
                let pair = [ground.min(MAX_LEVEL), deck.max(ground).min(MAX_LEVEL)];
                self.min_level = self.min_level.min(ground);
                self.levels_changed |= *slot != pair;
                *slot = pair;
            }
        }
    }

    /// Runs at the common exit of terrain draw, shift and restore. Never
    /// modify either retained picture or the composition at this point.
    pub fn capture_ground(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        batch: &BatchRenderer,
        target: &wgpu::Texture,
    ) {
        if !self.enabled() {
            return;
        }
        let bloom = self.settings.bloom > 0.0;
        if let Some(r) = &mut self.resources
            && r.ground.format() == target.format()
        {
            if self.levels_changed {
                r.levels =
                    level_binding(device, queue, &r.level_layout, &self.levels, self.min_level);
            }
            if r.ground.size() != target.size() || r.structures.is_some() != bloom {
                r.resize(device, target, bloom);
            }
        } else {
            self.resources = Some(Box::new(Resources::new(device, queue, batch, target, self)));
        }
        self.levels_changed = false;
        let r = self.resources.as_ref().expect("created above");
        encoder.copy_texture_to_texture(
            target.as_image_copy(),
            r.ground.as_image_copy(),
            target.size(),
        );
    }

    /// Runs after trees and building bodies, before units, animations, fire
    /// and beams. Whatever still shows from this snapshot never glows.
    pub fn capture_structures(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::Texture) {
        if let Some(structures) = self.resources.as_ref().and_then(|r| r.structures.as_ref()) {
            encoder.copy_texture_to_texture(
                target.as_image_copy(),
                structures.as_image_copy(),
                target.size(),
            );
        }
    }

    /// Finish before labels, retaining all colour outside the tactical clip.
    /// Return the number of closed passes for the renderer's submission budget.
    pub fn finish(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        batch: &BatchRenderer,
        view: &wgpu::TextureView,
        rect: [u32; 4],
        clock_ms: u64,
    ) -> usize {
        let Some(r) = &self.resources else { return 0 };
        let [x, y, width, height] = rect;
        if width == 0 || height == 0 {
            return 0;
        }
        let mut params = Params::new(
            self.settings,
            self.map_light.unwrap_or([1.0; 3]),
            rect,
            clock_ms,
        );
        params.shadow_absorption[3] = f32::from(self.min_level);
        queue.write_buffer(&r.uniform, 0, bytemuck::bytes_of(&params));
        encoder.copy_texture_to_texture(
            view.texture().as_image_copy(),
            r.scene.as_image_copy(),
            r.scene.size(),
        );
        let mut passes = 0;
        for (pipeline, stage) in r.pipelines.iter().zip(&r.stages) {
            if params.sun[3] == 0.0
                && matches!(stage.name, "fs_bright" | "fs_horizontal" | "fs_vertical")
            {
                continue;
            }
            passes += 1;
            let load = if stage.output.is_some() {
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
            } else {
                wgpu::LoadOp::Load
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(stage.name),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: stage.output.as_ref().unwrap_or(view),
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if stage.output.is_none() {
                pass.set_scissor_rect(x, y, width, height);
            }
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, batch.camera_bind_group(), &[]);
            pass.set_bind_group(1, &stage.inputs, &[]);
            pass.set_bind_group(2, &r.levels, &[]);
            pass.draw(0..3, 0..1);
        }
        passes
    }
}

/// A bridge deck can sit four levels above level 14.
const MAX_LEVEL: i8 = 18;
const INTERMEDIATE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const PASSES: [&str; 7] = [
    "fs_mask",
    "fs_march",
    "fs_soften",
    "fs_bright",
    "fs_horizontal",
    "fs_vertical",
    "fs_finish",
];

struct Stage {
    name: &'static str,
    inputs: wgpu::BindGroup,
    output: Option<wgpu::TextureView>,
}

/// Four bytes for every map cell: the ground's level, its drawn surface's, and
/// two bounds the shader skips needless searches with. The first is the
/// highest level drawn over the cell's place on the flat map; the second is
/// the highest ground on the way to the sun from there.
fn level_texels(width: usize, levels: &[[i8; 2]], min_level: i8) -> Vec<[u8; 4]> {
    // Keep bilinear samples unshifted on nonnegative maps.
    let encode = |level: i8| (i16::from(level) - i16::from(min_level)) as u8;
    let height = levels.len().checked_div(width).unwrap_or(0);
    let at = |x: i32, y: i32| {
        let inside = (0..width as i32).contains(&x) && (0..height as i32).contains(&y);
        inside.then(|| levels[y as usize * width + x as usize])
    };
    // `cliff_shadow` looks 14 to 203 world pixels against SHADOW_WAY, and its
    // blended level reaches into the neighbouring cells.
    let mut way: Vec<(i32, i32)> = Vec::new();
    for step in 2..=29 {
        let far = step as f32 * 7.0;
        let (across, down) = (-0.975 * far / 30.0, 0.223 * far / 15.0);
        let (x, y) = ((down + across) * 0.5, (down - across) * 0.5);
        for dy in (y - 1.5).floor() as i32..=(y + 1.5).ceil() as i32 {
            for dx in (x - 1.5).floor() as i32..=(x + 1.5).ceil() as i32 {
                if !way.contains(&(dx, dy)) {
                    way.push((dx, dy));
                }
            }
        }
    }
    let mut texels = Vec::with_capacity(levels.len());
    for (i, &[ground, surface]) in levels.iter().enumerate() {
        let (x, y) = ((i % width) as i32, (i / width) as i32);
        // A level lifts the picture half a cell along both axes.
        let drawn = (1..=i32::from(MAX_LEVEL)).rev().find(|&level| {
            let (near, far) = (level / 2, (level + 1) / 2);
            [(near, near), (near, far), (far, near), (far, far)]
                .into_iter()
                .filter_map(|(dx, dy)| at(x + dx, y + dy))
                .any(|[_, surface]| i32::from(surface) >= level)
        });
        let toward_sun = way
            .iter()
            .filter_map(|&(dx, dy)| at(x + dx, y + dy))
            .map(|[ground, _]| ground)
            .max();
        texels.push([
            encode(ground),
            encode(surface),
            drawn.unwrap_or(0) as u8,
            encode(toward_sun.unwrap_or(0)),
        ]);
    }
    texels
}

fn level_binding(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    (width, levels): &(u32, Vec<[i8; 2]>),
    min_level: i8,
) -> wgpu::BindGroup {
    // One flat cell stands in until the first map is read.
    let flat = levels.is_empty();
    let texels = if flat {
        vec![[0; 4]]
    } else {
        level_texels(*width as usize, levels, min_level)
    };
    let width = if flat { 1 } else { *width };
    let descriptor = wgpu::TextureDescriptor {
        label: Some("Map ground levels"),
        size: wgpu::Extent3d {
            width,
            height: texels.len() as u32 / width,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    };
    let view = wgpu::util::DeviceExt::create_texture_with_data(
        device,
        queue,
        &descriptor,
        wgpu::util::TextureDataOrder::LayerMajor,
        bytemuck::cast_slice(&texels),
    )
    .create_view(&Default::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Map ground levels"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&view),
        }],
    })
}

struct Resources {
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    level_layout: wgpu::BindGroupLayout,
    levels: wgpu::BindGroup,
    pipelines: [wgpu::RenderPipeline; PASSES.len()],
    ground: wgpu::Texture,
    structures: Option<wgpu::Texture>,
    scene: wgpu::Texture,
    stages: [Stage; PASSES.len()],
}

impl Resources {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        batch: &BatchRenderer,
        target: &wgpu::Texture,
        atmosphere: &MapAtmospherePass,
    ) -> Self {
        use super::shroud_buffer::{layout_entry, texture_entry, uniform_entry};
        let sample = wgpu::TextureSampleType::Float { filterable: true };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Map atmosphere"),
            entries: &[
                uniform_entry(0),
                texture_entry(1, sample),
                texture_entry(2, sample),
                texture_entry(3, sample),
                texture_entry(4, sample),
                layout_entry(
                    5,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Map atmosphere"),
            size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let level_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Map ground levels"),
            entries: &[texture_entry(0, sample)],
        });
        let levels = level_binding(
            device,
            queue,
            &level_layout,
            &atmosphere.levels,
            atmosphere.min_level,
        );
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Map atmosphere"),
            source: wgpu::ShaderSource::Wgsl(shader_source().into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Map atmosphere"),
            bind_group_layouts: &[
                Some(batch.camera_bind_group_layout()),
                Some(&layout),
                Some(&level_layout),
            ],
            immediate_size: 0,
        });
        let pipelines = PASSES.map(|name| {
            let format = if name == "fs_finish" {
                target.format()
            } else {
                INTERMEDIATE
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(name),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        });
        let (ground, structures, scene, stages) = Self::targets(
            device,
            target,
            &layout,
            &uniform,
            atmosphere.settings.bloom > 0.0,
        );
        Self {
            layout,
            uniform,
            level_layout,
            levels,
            pipelines,
            ground,
            structures,
            scene,
            stages,
        }
    }

    fn resize(&mut self, device: &wgpu::Device, target: &wgpu::Texture, bloom: bool) {
        (self.ground, self.structures, self.scene, self.stages) =
            Self::targets(device, target, &self.layout, &self.uniform, bloom);
    }

    fn targets(
        device: &wgpu::Device,
        target: &wgpu::Texture,
        layout: &wgpu::BindGroupLayout,
        uniform: &wgpu::Buffer,
        with_bloom: bool,
    ) -> (
        wgpu::Texture,
        Option<wgpu::Texture>,
        wgpu::Texture,
        [Stage; PASSES.len()],
    ) {
        let texture = |label, divisor| {
            let full = divisor == 1;
            let size = wgpu::Extent3d {
                width: target.width().div_ceil(divisor),
                height: target.height().div_ceil(divisor),
                depth_or_array_layers: 1,
            };
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: if full { target.format() } else { INTERMEDIATE },
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | if full {
                        wgpu::TextureUsages::COPY_DST
                    } else {
                        wgpu::TextureUsages::RENDER_ATTACHMENT
                    },
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let ground = texture("Atmosphere ground", 1);
        let structures = with_bloom.then(|| texture("Atmosphere structures", 1));
        let scene = texture("Atmosphere scene", 1);
        let g = ground.create_view(&Default::default());
        let b = structures
            .as_ref()
            .map(|t| t.create_view(&Default::default()));
        let s = scene.create_view(&Default::default());
        let mask = texture("Atmosphere mask / softened shadow", 2).create_view(&Default::default());
        let march = texture("Atmosphere projected shadow", 2).create_view(&Default::default());
        let bloom =
            with_bloom.then(|| texture("Atmosphere bloom", 4).create_view(&Default::default()));
        let blur = with_bloom
            .then(|| texture("Atmosphere bloom horizontal", 4).create_view(&Default::default()));
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Atmosphere bilinear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        // Reuse the mask after marching and the bright pass after horizontal
        // filtering. Unused slots point to a snapshot, never the attachment.
        let stages = [
            (&g, &s, Some(&mask)),
            (&mask, &s, Some(&march)),
            (&march, &s, Some(&mask)),
            (b.as_ref().unwrap_or(&g), &s, bloom.as_ref()),
            (bloom.as_ref().unwrap_or(&g), &s, blur.as_ref()),
            (blur.as_ref().unwrap_or(&g), &s, bloom.as_ref()),
            (&mask, bloom.as_ref().unwrap_or(&g), None),
        ];
        let stages = std::array::from_fn(|i| {
            let (first, second, output) = stages[i];
            let name = PASSES[i];
            let inputs = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(name),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&g),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&s),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(first),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(second),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                ],
            });
            Stage {
                name,
                inputs,
                output: output.cloned(),
            }
        });
        (ground, structures, scene, stages)
    }
}

#[cfg(all(test, tests_render_a_r))]
mod tests {
    use super::*;

    #[test]
    fn the_box_works_in_every_theater() {
        let mut pass = MapAtmospherePass::default();
        for name in [
            "SNOW",
            "temperate",
            "URBAN",
            "NewUrban",
            "desert",
            "LUNAR",
            "MOD",
        ] {
            pass.choose(true, Some(name));
            assert!(pass.poll_settings(), "{name}");
            assert_eq!(pass.settings, MapAtmosphere::for_theater(name));
            pass.choose(false, Some(name));
            assert!(!pass.poll_settings(), "{name}");
        }
        pass.choose(true, None);
        assert!(!pass.poll_settings());
        assert_eq!(
            MapAtmosphere::for_theater("MOD"),
            MapAtmosphere::for_theater("TEMPERATE")
        );
        assert_ne!(
            MapAtmosphere::for_theater("NewUrban"),
            MapAtmosphere::for_theater("URBAN")
        );
    }

    #[test]
    fn replacing_a_world_drops_light_and_levels_even_in_the_same_theater() {
        use crate::map::resolved_terrain::{test_flat_cell, test_grid};
        let terrain = test_grid(2, 2, test_flat_cell);
        let mut pass = MapAtmospherePass::default();
        pass.prepare(true, 1, Some("SNOW"), Some([0.5; 3]), Some(&terrain));
        assert_eq!(pass.map_light, Some([0.5; 3]));
        assert_eq!(pass.levels.1.len(), 4);
        let ridge = test_grid(2, 2, |x, y| {
            let mut cell = test_flat_cell(x, y);
            cell.level = 4;
            cell
        });
        pass.prepare(true, 2, Some("SNOW"), Some([1.0; 3]), Some(&ridge));
        assert_eq!(pass.map_light, Some([1.0; 3]));
        assert_eq!(pass.levels.1, [[4, 4]; 4]);
        pass.prepare(true, 3, Some("SNOW"), None, None);
        assert_eq!(pass.map_light, None);
        assert!(pass.levels.1.is_empty());
    }

    #[test]
    fn negative_ground_and_positive_deck_keep_their_signed_order() {
        use crate::map::resolved_terrain::{test_flat_cell, test_grid};
        let terrain = test_grid(2, 1, |x, y| {
            let mut cell = test_flat_cell(x, y);
            cell.level = (-1i8) as u8;
            cell.has_bridge_deck = x == 1;
            cell.bridge_deck_level = 3;
            cell
        });
        let mut pass = MapAtmospherePass::default();
        pass.prepare(true, 1, Some("URBAN"), None, Some(&terrain));
        assert_eq!(pass.levels.1, [[-1, -1], [-1, 3]]);
        let texels = level_texels(2, &pass.levels.1, pass.min_level);
        assert_eq!(texels[0][..2], [0, 0]);
        assert_eq!(texels[1][..2], [0, 4]);
    }

    #[test]
    fn night_has_no_sun_streak() {
        for name in ["TEMPERATE", "URBAN", "NEWURBAN", "DESERT", "LUNAR"] {
            let s = MapAtmosphere::for_theater(name);
            let night = Params::new(s, [0.6 * s.full_day; 3], [0; 4], 0);
            assert_eq!(night.sun[0], 0.0, "{name}");
            assert_eq!(night.light[3], 1.0, "{name}");
            let day = Params::new(s, [1.0; 3], [0; 4], 0);
            assert_eq!(day.sun[0], 2.0, "{name}");
            assert_eq!(day.lit_tint[3] > 0.0, name != "LUNAR");
        }
    }

    #[test]
    fn snow_skips_the_short_shadow_filter() {
        for name in ["SNOW", "DESERT", "LUNAR", "URBAN", "NEWURBAN", "TEMPERATE"] {
            let s = MapAtmosphere::for_theater(name);
            let params = Params::new(s, [1.0; 3], [0; 4], 0);
            assert_eq!(params.sun_colour[3] == 0.0, name != "SNOW");
        }
        assert!(
            shader_source()
                .contains("if settings.sun_colour.w == 0.0 && i > 0 && reached > projected")
        );
    }

    #[test]
    fn snow_uses_the_defaults() {
        let s = MapAtmosphere::for_theater("sNoW");
        assert_eq!(s, MapAtmosphere::default());
        let p = Params::new(s, [1.0; 3], [0; 4], 1000);
        assert_eq!(p.dark_tint, [0.60, 0.80, 1.12, 0.9]);
        assert_eq!(p.lit_tint, [0.88, 1.0, 1.17, 0.0]);
        assert_eq!(p.shadow_absorption, [1.0, 0.74, 0.42, 0.0]);
        assert_eq!(p.cloud_absorption, [1.18, 1.0, 0.72, 0.44]);
        assert_eq!(p.sun_colour, [1.0, 0.982, 0.891, 1.0]);
        assert_eq!(p.fog_colour, [0.48, 0.62, 0.78, 0.0]);
        assert_eq!(p.flake_colour, [0.9, 0.96, 1.0, 0.0]);
        assert_eq!(p.flake_shape, [1.0, 0.63, 0.86, 1.85]);
        assert_eq!(p.flakes, [8.0, 23.0, 17.0, 44.0]);
    }

    #[test]
    fn other_theaters_keep_the_maps_own_light() {
        for name in ["TEMPERATE", "URBAN", "NEWURBAN", "DESERT", "LUNAR", "MOD"] {
            let s = MapAtmosphere::for_theater(name);
            let p = Params::new(s, [0.6, 0.5, 0.7], [0; 4], 1000);
            assert_eq!(p.light[..3], [1.0; 3], "{name}");
            let day = Params::new(s, [1.0; 3], [0; 4], 1000);
            assert!(day.light[3] < 0.85 && p.light[3] > day.light[3], "{name}");
            assert!(day.sun[0] > p.sun[0], "{name}");
            if name == "DESERT" {
                assert!(p.weather[2] > 0.0);
                assert!(p.flakes[0] > p.flakes[1] && p.flakes[2] > p.flakes[3]);
            } else {
                assert_eq!(p.weather[2], 0.0, "{name}");
            }
        }
    }

    #[test]
    fn lunar_has_no_weather() {
        let s = MapAtmosphere::for_theater("lunar");
        assert_eq!([s.cloud_strength, s.fog, s.snow], [0.0; 3]);
    }

    #[test]
    fn missing_keys_keep_the_preset_without_warning() {
        let preset = MapAtmosphere::for_theater("DESERT");
        let mut warned = 0;
        let settings = preset.with_overrides("Grade=45", &mut warned);
        assert_eq!(
            settings,
            MapAtmosphere {
                grade: 45.0,
                ..preset
            }
        );
        assert_eq!(warned, 0);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn file_overrides_follow_the_theater() {
        let mut pass = MapAtmospherePass {
            file: Some(SettingsFile {
                text: "Enabled=true\nContrast=115".into(),
                ..SettingsFile::default()
            }),
            ..MapAtmospherePass::default()
        };
        for name in ["SNOW", "LUNAR", "TEMPERATE"] {
            pass.choose(false, Some(name));
            assert!(pass.enabled());
            assert_eq!(
                pass.settings,
                MapAtmosphere {
                    enabled: true,
                    contrast: 115.0,
                    ..MapAtmosphere::for_theater(name)
                }
            );
        }
        pass.choose(false, None);
        assert!(!pass.enabled());
    }

    /// The two bounds must never hide a cell the shader's search would find.
    #[test]
    fn level_bounds_cover_the_ground_they_stand_for() {
        // A plateau of level 4 in the middle of a flat 24 x 24 map.
        let mut levels = vec![[0i8; 2]; 24 * 24];
        for y in 10..14 {
            for x in 10..14 {
                levels[y * 24 + x] = [4, 4];
            }
        }
        let texels = level_texels(24, &levels, 0);
        let at = |x: usize, y: usize| texels[y * 24 + x];
        assert_eq!(at(12, 12)[..2], [4, 4]);
        // Drawn four half cells up the screen.
        assert_eq!(at(10, 10)[2], 4);
        assert_eq!(at(8, 8)[2], 4);
        assert_eq!(at(20, 20)[2], 0);
        // The sun stands toward smaller x and larger y.
        assert_eq!(at(13, 8)[3], 4);
        assert_eq!(at(11, 18)[3], 0);
        assert!(level_texels(0, &[], 0).is_empty());
    }

    #[test]
    fn settings_are_opt_in_and_finite() {
        let mut warned = 0;
        let defaults = MapAtmosphere::default();
        assert!(!defaults.enabled);
        let settings = defaults.with_overrides(
            "# demo\n Enabled = true\nGrade=NaN\nContrast=inf\nSnow=-12\nSunX=145\n\
             CloudScale=0\nBloomThreshold=68.5\nFog=\nShadowLength=9999",
            &mut warned,
        );
        assert!(settings.enabled);
        assert_eq!(settings.grade, defaults.grade);
        assert_eq!(settings.contrast, defaults.contrast);
        assert_eq!(settings.fog, defaults.fog);
        assert_eq!(settings.saturation, defaults.saturation);
        assert_eq!(settings.snow, 0.0);
        assert_eq!(settings.sun_x, 100.0);
        assert_eq!(settings.cloud_scale, 10.0);
        assert_eq!(settings.bloom_threshold, 68.5);
        assert_eq!(settings.shadow_length, 128.0);
        assert_eq!(warned.count_ones(), 3);
        let invalid = defaults.with_overrides("Enabled=maybe\nGrade=NaN", &mut warned);
        assert!(!invalid.enabled);
        assert_eq!(warned.count_ones(), 4);
        assert!(defaults.with_overrides("Enabled=1", &mut warned).enabled);
    }

    #[test]
    fn weather_follows_only_the_supplied_clock() {
        let settings = MapAtmosphere::default();
        let at = |ms| Params::new(settings, [1.0; 3], [7, 11, 1279, 719], ms);
        let held = at(3_000_000_000);
        let repeated = at(3_000_000_000);
        let next = at(3_000_000_016);
        assert_eq!(bytemuck::bytes_of(&held), bytemuck::bytes_of(&repeated));
        assert_ne!(held.weather[3], next.weather[3]);
        assert_ne!(held.flakes, next.flakes);
    }

    #[test]
    fn shader_validates_and_translates_to_webgl2() {
        let source = shader_source();
        let module = naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("map atmosphere validates");
        let options = naga::back::glsl::Options {
            version: naga::back::glsl::Version::Embedded {
                version: 300,
                is_webgl: true,
            },
            ..Default::default()
        };
        assert_eq!(module.entry_points.len(), PASSES.len() + 1);
        for name in PASSES {
            assert!(
                module.entry_points.iter().any(|entry| {
                    entry.name == name && entry.stage == naga::ShaderStage::Fragment
                }),
                "missing fragment {name}"
            );
        }
        for entry in &module.entry_points {
            let pipeline = naga::back::glsl::PipelineOptions {
                shader_stage: entry.stage,
                entry_point: entry.name.clone(),
                multiview: None,
            };
            let mut glsl = String::new();
            naga::back::glsl::Writer::new(
                &mut glsl,
                &module,
                &info,
                &options,
                &pipeline,
                naga::proc::BoundsCheckPolicies::default(),
            )
            .and_then(|mut writer| writer.write().map(drop))
            .unwrap_or_else(|error| panic!("{}: {error}", entry.name));
        }
    }
}
