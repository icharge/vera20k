//! VERA-only, experimental: an image model run over the battlefield.
//!
//! The battlefield is composed into the match's composition texture before the
//! screen-fixed pass draws the sidebar, messages, tooltips and cursor over it
//! (`dispatch_draw_passes`). This pass sits between the two: it reads the
//! battlefield's rectangle back, runs an ONNX image model over it through ONNX
//! Runtime and writes the result into the same rectangle. Everything drawn
//! afterwards (the sidebar, the UI and the cursor) is untouched, so it stays
//! sharp and is never delayed by the model.
//!
//! Presentation only: the simulation never sees the filtered picture, and
//! peers need not agree on it.
//!
//! The prototype runs synchronously. The frame's commands so far are
//! submitted, the picture is mapped, the model runs, and the result is queued
//! as a texture write ahead of the rest of the frame. That keeps the filtered
//! battlefield in step with the UI over it (no latency, no smearing while
//! scrolling), at the cost of one GPU round trip per drawn frame.
//!
//! The model contract (see `docs/en/ai-battlefield-filter.md`): one `float32`
//! input and one `float32` output, both `[1, 3, H, W]` RGB in `0..=1`, with
//! dynamic `H` and `W`. The output may be the input's size or a whole multiple
//! of it (a super-resolution model); for a multiple `s` the battlefield is
//! first averaged down by `s`, so the model's picture lands at the
//! battlefield's own pixels.
//!
//! The ONNX Runtime library is loaded at run time (`ort`'s `load-dynamic`), so
//! builds carry no runtime of their own and a build without the `ai-filter`
//! feature carries none of this: [`BattlefieldAiFilter::apply`] then does
//! nothing beyond one log line.

use crate::render::gpu::GpuContext;

/// `[VERA] AiFilter*=`: what the player asked of the filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiFilterConfig {
    /// `AiFilter=`: off by default.
    pub enabled: bool,
    /// `AiFilterModel=`: the `.onnx` model file.
    pub model: String,
    /// `AiFilterRuntime=`: the ONNX Runtime library (`onnxruntime.dll`,
    /// `libonnxruntime.so`, `libonnxruntime.dylib`). Empty searches the
    /// system's library path for the platform's usual name.
    pub runtime: String,
    /// `AiFilterStrength=`: percent of the model's picture mixed over the
    /// original, `0..=100`.
    pub strength: u8,
    /// `AiFilterSplit=`: filter only the battlefield's right half, with a
    /// divider, to compare the two.
    pub split: bool,
}

impl Default for AiFilterConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            model: String::new(),
            runtime: String::new(),
            strength: 100,
            split: false,
        }
    }
}

/// The battlefield filter's state: the loaded model, its readback buffer and
/// the failure that stopped it, if any. One per renderer.
#[derive(Default)]
pub struct BattlefieldAiFilter {
    /// The model and runtime the engine (or the failure) below belongs to.
    loaded_for: Option<(String, String)>,
    #[cfg(all(feature = "ai-filter", not(target_family = "wasm")))]
    engine: Option<engine::Engine>,
    /// A load or run failed for `loaded_for`: it is logged once and not
    /// retried until the model or runtime setting changes.
    failed: bool,
    #[cfg(all(feature = "ai-filter", not(target_family = "wasm")))]
    readback: Option<wgpu::Buffer>,
    stats: FrameStats,
}

impl BattlefieldAiFilter {
    /// Filter the battlefield `rect` (`[x, y, width, height]`, the texture's
    /// pixels) of `frame` in place. `encoder` holds the frame's commands so
    /// far; while the filter runs they are submitted and it is replaced by a
    /// fresh encoder that continues the frame.
    pub fn apply(
        &mut self,
        gpu: &GpuContext,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::Texture,
        rect: [u32; 4],
        config: &AiFilterConfig,
    ) {
        if !config.enabled || config.strength == 0 {
            return;
        }
        let key = (config.model.clone(), config.runtime.clone());
        if self.loaded_for.as_ref() != Some(&key) {
            self.loaded_for = Some(key);
            self.failed = false;
            self.load(config);
        }
        if self.failed {
            return;
        }
        #[cfg(all(feature = "ai-filter", not(target_family = "wasm")))]
        if let Err(error) = self.run(gpu, encoder, frame, rect, config) {
            log::warn!("AI battlefield filter stopped: {error}");
            self.failed = true;
        }
        #[cfg(not(all(feature = "ai-filter", not(target_family = "wasm"))))]
        let _ = (gpu, encoder, frame, rect);
    }

    fn load(&mut self, config: &AiFilterConfig) {
        #[cfg(all(feature = "ai-filter", not(target_family = "wasm")))]
        {
            self.engine = None;
            match engine::Engine::load(&config.model, &config.runtime) {
                Ok(engine) => {
                    log::info!(
                        "AI battlefield filter: loaded {} (scale {}x, {})",
                        config.model,
                        engine.scale(),
                        engine.provider_note(),
                    );
                    self.engine = Some(engine);
                }
                Err(error) => {
                    log::warn!("AI battlefield filter off: {error}");
                    self.failed = true;
                }
            }
        }
        #[cfg(not(all(feature = "ai-filter", not(target_family = "wasm"))))]
        {
            let _ = config;
            log::warn!(
                "AI battlefield filter off: this build has no ONNX Runtime support \
                 (build with `--features ai-filter`)"
            );
            self.failed = true;
        }
    }

    #[cfg(all(feature = "ai-filter", not(target_family = "wasm")))]
    fn run(
        &mut self,
        gpu: &GpuContext,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::Texture,
        [x, y, width, height]: [u32; 4],
        config: &AiFilterConfig,
    ) -> Result<(), String> {
        use crate::util::time::Instant;
        let Some(engine) = self.engine.as_mut() else {
            return Ok(());
        };
        let scale = engine.scale();
        // Too small to feed the model one pixel at its scale: nothing to do.
        if width < scale.max(8) || height < scale.max(8) {
            return Ok(());
        }
        let order = ByteOrder::of(frame.format())
            .ok_or_else(|| {
                format!(
                    "the battlefield's colour format {:?} is not 8-bit RGBA or BGRA, \
                     the only ones the filter reads",
                    frame.format()
                )
            })?;
        let started = Instant::now();

        // 1. Copy the battlefield into the mappable buffer and hand the frame
        //    so far to the GPU.
        let tight = width * 4;
        let padded = tight.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let size = u64::from(padded) * u64::from(height);
        if self.readback.as_ref().is_none_or(|b| b.size() < size) {
            self.readback = Some(gpu.device().create_buffer(&wgpu::BufferDescriptor {
                label: Some("AI battlefield filter readback"),
                size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }));
        }
        let buffer = self.readback.as_ref().expect("readback buffer made above");
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: frame,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        let next = gpu
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("AI battlefield filter continuation"),
            });
        let mut done = std::mem::replace(encoder, next);
        gpu.timer().end(&mut done);
        gpu.timer().begin(encoder);
        let index = gpu
            .queue()
            .submit([done.finish()])
            .ok_or("the frame so far could not be submitted")?;

        // 2. Wait for it and read the battlefield's bytes. On a failure the
        //    buffer may stay mapped or mapping, so it is dropped: a later
        //    copy into it would be a validation error.
        let pixels = read_back(gpu, buffer, size, index, [padded, tight, height]);
        let mut pixels = match pixels {
            Ok(pixels) => pixels,
            Err(error) => {
                self.readback = None;
                return Err(error);
            }
        };
        let read = started.elapsed();

        // 3. The model.
        let (input, in_w, in_h) = to_planar(&pixels, width, height, scale, order);
        let infer_started = Instant::now();
        let (output, out_w, out_h) = engine.run(input, in_w, in_h)?;
        let infer = infer_started.elapsed();

        // 4. Mix it over the original and queue the write, which the queue
        //    runs before the rest of the frame's commands.
        let split_x = config.split.then_some(width / 2);
        blend_planar(
            &mut pixels,
            width,
            height,
            &output,
            out_w,
            out_h,
            config.strength,
            split_x,
            order,
        );
        gpu.queue().write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: frame,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(tight),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.stats
            .note(read, infer, started.elapsed(), [width, height], [in_w, in_h]);
        Ok(())
    }
}

/// Wait for submission `index` and read the battlefield's bytes out of
/// `buffer`, whose rows are `padded` bytes long, `tight` of them used.
#[cfg(all(feature = "ai-filter", not(target_family = "wasm")))]
fn read_back(
    gpu: &GpuContext,
    buffer: &wgpu::Buffer,
    size: u64,
    index: wgpu::SubmissionIndex,
    [padded, tight, height]: [u32; 3],
) -> Result<Vec<u8>, String> {
    let slice = buffer.slice(..size);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = tx.send(result);
    });
    gpu.device()
        .poll(wgpu::PollType::Wait {
            submission_index: Some(index),
            timeout: Some(std::time::Duration::from_secs(2)),
        })
        .map_err(|e| format!("readback wait: {e}"))?;
    rx.recv()
        .map_err(|e| format!("readback: {e}"))?
        .map_err(|e| format!("readback map: {e}"))?;
    let mut pixels = Vec::with_capacity((tight * height) as usize);
    {
        let mapped = slice
            .get_mapped_range()
            .map_err(|e| format!("readback view: {e}"))?;
        for row in mapped.chunks_exact(padded as usize).take(height as usize) {
            pixels.extend_from_slice(&row[..tight as usize]);
        }
    }
    buffer.unmap();
    Ok(pixels)
}

/// Per-frame timings, logged every few seconds while the filter runs, for
/// judging a model's cost on a player's GPU.
#[derive(Default)]
struct FrameStats {
    frames: u32,
    read: std::time::Duration,
    infer: std::time::Duration,
    total: std::time::Duration,
    since: Option<crate::util::time::Instant>,
}

impl FrameStats {
    #[cfg_attr(
        not(all(feature = "ai-filter", not(target_family = "wasm"))),
        allow(dead_code)
    )]
    fn note(
        &mut self,
        read: std::time::Duration,
        infer: std::time::Duration,
        total: std::time::Duration,
        field: [u32; 2],
        input: [u32; 2],
    ) {
        let since = *self.since.get_or_insert_with(crate::util::time::Instant::now);
        self.frames += 1;
        self.read += read;
        self.infer += infer;
        self.total += total;
        if since.elapsed() < std::time::Duration::from_secs(5) {
            return;
        }
        let per = |d: std::time::Duration| d.as_secs_f64() * 1000.0 / f64::from(self.frames);
        log::info!(
            "AI battlefield filter: {} frames, battlefield {}x{} (model input {}x{}): \
             readback {:.1} ms, model {:.1} ms, total {:.1} ms per frame",
            self.frames,
            field[0],
            field[1],
            input[0],
            input[1],
            per(self.read),
            per(self.infer),
            per(self.total),
        );
        *self = Self::default();
    }
}

/// Where red and blue sit in a texel of the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ByteOrder {
    Bgra,
    Rgba,
}

impl ByteOrder {
    #[cfg_attr(
        not(all(feature = "ai-filter", not(target_family = "wasm"))),
        allow(dead_code)
    )]
    fn of(format: wgpu::TextureFormat) -> Option<Self> {
        match format {
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
                Some(Self::Bgra)
            }
            wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => {
                Some(Self::Rgba)
            }
            _ => None,
        }
    }

    /// The byte offsets of red, green and blue.
    fn rgb(self) -> [usize; 3] {
        match self {
            Self::Bgra => [2, 1, 0],
            Self::Rgba => [0, 1, 2],
        }
    }
}

/// The model's input: `pixels` (tight 4-byte texels) averaged down by
/// `scale`, as planar RGB `f32` in `0..=1`. Returns the planes and their size.
/// The size rounds up: a block cut by the right or bottom edge averages the
/// texels it has, so the model's output covers the whole battlefield.
/// The encoded bytes are used as they are: the model sees the picture as an
/// image file would hold it.
#[cfg_attr(
    not(all(feature = "ai-filter", not(target_family = "wasm"))),
    allow(dead_code)
)]
fn to_planar(
    pixels: &[u8],
    width: u32,
    height: u32,
    scale: u32,
    order: ByteOrder,
) -> (Vec<f32>, u32, u32) {
    let scale = scale.max(1);
    let (w, h) = (width.div_ceil(scale), height.div_ceil(scale));
    let plane = (w * h) as usize;
    let mut out = vec![0.0f32; plane * 3];
    let rgb = order.rgb();
    for py in 0..h {
        let rows = py * scale..((py + 1) * scale).min(height);
        for px in 0..w {
            let columns = px * scale..((px + 1) * scale).min(width);
            let norm = 1.0 / (255.0 * (rows.len() * columns.len()) as f32);
            let mut sum = [0u32; 3];
            for sy in rows.clone() {
                let row = (sy * width) as usize;
                for sx in columns.clone() {
                    let texel = (row + sx as usize) * 4;
                    for (c, offset) in rgb.iter().enumerate() {
                        sum[c] += u32::from(pixels[texel + offset]);
                    }
                }
            }
            let i = (py * w + px) as usize;
            for c in 0..3 {
                out[c * plane + i] = sum[c] as f32 * norm;
            }
        }
    }
    (out, w, h)
}

/// Mix the model's planar RGB `output` (`out_w` by `out_h`) over `pixels`
/// (the battlefield, `width` by `height`) at `strength` percent. Pixels the
/// output does not reach keep the original. With `split_x`, only the columns
/// from it rightwards are mixed and the column itself is darkened as a
/// divider.
#[cfg_attr(
    not(all(feature = "ai-filter", not(target_family = "wasm"))),
    allow(dead_code)
)]
#[allow(clippy::too_many_arguments)]
fn blend_planar(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    output: &[f32],
    out_w: u32,
    out_h: u32,
    strength: u8,
    split_x: Option<u32>,
    order: ByteOrder,
) {
    let plane = (out_w * out_h) as usize;
    let alpha = f32::from(strength.min(100)) / 100.0;
    let rgb = order.rgb();
    let from_x = split_x.unwrap_or(0);
    for y in 0..height.min(out_h) {
        for x in from_x..width.min(out_w) {
            let texel = ((y * width + x) * 4) as usize;
            let i = (y * out_w + x) as usize;
            for (c, offset) in rgb.iter().enumerate() {
                let original = f32::from(pixels[texel + offset]);
                let model = output[c * plane + i].clamp(0.0, 1.0) * 255.0;
                pixels[texel + offset] = (original + (model - original) * alpha).round() as u8;
            }
        }
    }
    if let Some(divider) = split_x.filter(|&x| x < width) {
        for y in 0..height {
            let texel = ((y * width + divider) * 4) as usize;
            for offset in rgb {
                pixels[texel + offset] /= 3;
            }
        }
    }
}

#[cfg(all(feature = "ai-filter", not(target_family = "wasm")))]
mod engine {
    use ort::session::Session;
    use ort::session::builder::GraphOptimizationLevel;
    use ort::value::Tensor;
    use std::sync::OnceLock;

    /// ONNX Runtime is loaded once per process, from the first library asked
    /// for: `ort` cannot swap the library later.
    static RUNTIME: OnceLock<Result<(String, ort::environment::Environment), String>> =
        OnceLock::new();

    fn environment(runtime: &str) -> Result<&'static ort::environment::Environment, String> {
        let (loaded, env) = RUNTIME
            .get_or_init(|| {
                let path = if runtime.is_empty() {
                    default_library().to_owned()
                } else {
                    runtime.to_owned()
                };
                ort::init_from(&path)
                    .map_err(|e| format!("cannot load ONNX Runtime from {path}: {e}"))?
                    .with_name("vera20k-ai-filter")
                    .build()
                    .map(|env| (runtime.to_owned(), env))
                    .map_err(|e| format!("ONNX Runtime environment: {e}"))
            })
            .as_ref()
            .map_err(Clone::clone)?;
        if loaded != runtime {
            return Err(format!(
                "ONNX Runtime was already loaded from `{loaded}` this run; restart to use `{runtime}`"
            ));
        }
        Ok(env)
    }

    fn default_library() -> &'static str {
        if cfg!(windows) {
            "onnxruntime.dll"
        } else if cfg!(target_os = "macos") {
            "libonnxruntime.dylib"
        } else {
            "libonnxruntime.so"
        }
    }

    pub(super) struct Engine {
        session: Session,
        scale: u32,
        providers: String,
    }

    impl Engine {
        pub(super) fn load(model: &str, runtime: &str) -> Result<Self, String> {
            if model.is_empty() {
                return Err("no model: set `[VERA] AiFilterModel=` to an .onnx file".into());
            }
            if !std::path::Path::new(model).is_file() {
                return Err(format!("model file not found: {model}"));
            }
            let env = environment(runtime)?;
            // The GPU providers one at a time, then the CPU, so the log can
            // say which one runs the model: a provider the library was not
            // built with, or the machine cannot run, fails its own attempt.
            // DirectML wants neither memory patterns nor parallel execution.
            let mut candidates = vec![("CUDA", Some(ort::ep::CUDA::default().build()))];
            #[cfg(windows)]
            candidates.push(("DirectML", Some(ort::ep::DirectML::default().build())));
            candidates.push(("CPU", None));
            let mut skipped = Vec::new();
            let mut chosen = None;
            for (name, provider) in candidates {
                let builder = Session::builder(env)
                    .map_err(|e| format!("session: {e}"))?
                    .with_optimization_level(GraphOptimizationLevel::Level3)
                    .and_then(|b| b.with_memory_pattern(false))
                    .and_then(|b| b.with_parallel_execution(false));
                let builder = match provider {
                    Some(provider) => builder
                        .and_then(|b| b.with_execution_providers([provider.error_on_failure()])),
                    None => builder,
                };
                let attempt = builder
                    .map_err(|e| e.to_string())
                    .and_then(|mut b| b.commit_from_file(model).map_err(|e| e.to_string()));
                match attempt {
                    Ok(session) => {
                        chosen = Some((name, session));
                        break;
                    }
                    Err(error) if name == "CPU" => {
                        return Err(format!("cannot load model {model}: {error}"));
                    }
                    Err(error) => skipped.push(format!("{name}: {error}")),
                }
            }
            let Some((name, session)) = chosen else {
                return Err(format!("cannot load model {model}"));
            };
            let providers = if skipped.is_empty() {
                format!("running on {name}")
            } else {
                format!("running on {name}; skipped {}", skipped.join("; "))
            };
            if session.inputs().len() != 1 || session.outputs().len() != 1 {
                return Err(format!(
                    "the model must have one input and one output, not {} and {}",
                    session.inputs().len(),
                    session.outputs().len()
                ));
            }
            for outlet in session.inputs().iter().chain(session.outputs()) {
                check_outlet(outlet)?;
            }
            let mut engine = Self {
                session,
                scale: 1,
                providers,
            };
            // Probe the scale with a small picture: dynamic shapes give no
            // static ratio to read.
            const PROBE: u32 = 32;
            let (_, out_w, out_h) = engine.run(vec![0.0; (3 * PROBE * PROBE) as usize], PROBE, PROBE)?;
            if out_w != out_h || out_w % PROBE != 0 || !matches!(out_w / PROBE, 1 | 2 | 4 | 8) {
                return Err(format!(
                    "the model turned a {PROBE}x{PROBE} picture into {out_w}x{out_h}; \
                     it must keep the size or enlarge it 2, 4 or 8 times"
                ));
            }
            engine.scale = out_w / PROBE;
            Ok(engine)
        }

        pub(super) fn scale(&self) -> u32 {
            self.scale
        }

        pub(super) fn provider_note(&self) -> &str {
            &self.providers
        }

        /// Run the model over planar RGB `input` (`width` by `height`).
        /// Returns its planar RGB output and the output's size.
        pub(super) fn run(
            &mut self,
            input: Vec<f32>,
            width: u32,
            height: u32,
        ) -> Result<(Vec<f32>, u32, u32), String> {
            let tensor = Tensor::from_array(([1usize, 3, height as usize, width as usize], input))
                .map_err(|e| format!("input tensor: {e}"))?;
            let outputs = self
                .session
                .run(ort::inputs![tensor])
                .map_err(|e| format!("model run: {e}"))?;
            let (shape, data) = outputs[0]
                .try_extract_tensor::<f32>()
                .map_err(|e| format!("model output: {e}"))?;
            let [batch, channels, out_h, out_w] = shape[..] else {
                return Err(format!("model output shape {shape:?} is not [1, 3, H, W]"));
            };
            if batch != 1 || channels != 3 {
                return Err(format!("model output shape {shape:?} is not [1, 3, H, W]"));
            }
            Ok((data.to_vec(), out_w as u32, out_h as u32))
        }
    }

    fn check_outlet(outlet: &ort::value::Outlet) -> Result<(), String> {
        let dtype = outlet.dtype();
        let Some(shape) = dtype.tensor_shape() else {
            return Err(format!("`{}` is not a tensor", outlet.name()));
        };
        if dtype.tensor_type() != Some(ort::value::TensorElementType::Float32) {
            return Err(format!(
                "`{}` is {:?}; the filter feeds and reads float32",
                outlet.name(),
                dtype.tensor_type()
            ));
        }
        // Dynamic dimensions are -1.
        let fixed = |d: i64| d > 0;
        if shape.len() != 4
            || (fixed(shape[0]) && shape[0] != 1)
            || (fixed(shape[1]) && shape[1] != 3)
            || fixed(shape[2])
            || fixed(shape[3])
        {
            return Err(format!(
                "`{}` has shape {:?}; the filter needs [1, 3, H, W] with dynamic H and W",
                outlet.name(),
                &shape[..]
            ));
        }
        Ok(())
    }
}

#[cfg(all(test, tests_render_a_r))]
mod tests {
    use super::{ByteOrder, blend_planar, to_planar};

    #[test]
    fn planar_input_reads_rgb_from_either_byte_order() {
        // One texel, red 255, green 0, blue 51.
        let bgra = [51, 0, 255, 255];
        let (planes, w, h) = to_planar(&bgra, 1, 1, 1, ByteOrder::Bgra);
        assert_eq!((w, h), (1, 1));
        let expected = [1.0, 0.0, 51.0 / 255.0];
        for (got, want) in planes.iter().zip(expected) {
            assert!((got - want).abs() < 1e-6, "{planes:?}");
        }
        let rgba = [255, 0, 51, 255];
        assert_eq!(to_planar(&rgba, 1, 1, 1, ByteOrder::Rgba).0, planes);
    }

    #[test]
    fn a_scaled_model_gets_the_battlefield_averaged_down() {
        // 3x2 texels at scale 2: one 2x2 block, and the odd column a 1x2
        // block cut by the edge, averaged over the texels it has.
        let mut pixels = Vec::new();
        for value in [0u8, 100, 7, 200, 60, 9] {
            pixels.extend_from_slice(&[value, value, value, 255]);
        }
        let (planes, w, h) = to_planar(&pixels, 3, 2, 2, ByteOrder::Rgba);
        assert_eq!((w, h), (2, 1));
        let full = (0.0 + 100.0 + 200.0 + 60.0) / 4.0 / 255.0;
        let edge = (7.0 + 9.0) / 2.0 / 255.0;
        for c in 0..3 {
            assert!((planes[c * 2] - full).abs() < 1e-6, "{planes:?}");
            assert!((planes[c * 2 + 1] - edge).abs() < 1e-6, "{planes:?}");
        }
    }

    #[test]
    fn strength_mixes_and_the_output_never_paints_past_itself() {
        // 2x1 battlefield, a 1x1 output of white at 50%.
        let mut pixels = vec![0, 0, 0, 255, 10, 20, 30, 255];
        blend_planar(&mut pixels, 2, 1, &[1.0, 1.0, 1.0], 1, 1, 50, None, ByteOrder::Rgba);
        assert_eq!(pixels, vec![128, 128, 128, 255, 10, 20, 30, 255]);
    }

    #[test]
    fn the_split_keeps_the_left_half_and_marks_the_divider() {
        // 4x1, all 90; output white at full strength, split at column 2.
        let mut pixels = [90u8, 90, 90, 255].repeat(4);
        blend_planar(&mut pixels, 4, 1, &[1.0; 12], 4, 1, 100, Some(2), ByteOrder::Bgra);
        assert_eq!(&pixels[0..8], &[90, 90, 90, 255, 90, 90, 90, 255]);
        // The divider column: white darkened to a third.
        assert_eq!(&pixels[8..12], &[85, 85, 85, 255]);
        assert_eq!(&pixels[12..16], &[255, 255, 255, 255]);
    }
}
