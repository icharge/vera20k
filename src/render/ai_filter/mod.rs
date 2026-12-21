//! Experimental: an ONNX Runtime image filter over the battlefield only.
//!
//! VERA-only presentation extension, off by default: gamemd has no
//! equivalent, and nothing here reaches `sim/`, the network, a save or a
//! replay, so players may differ without a desync.
//!
//! Where it runs: the match draws the battlefield into the composition, then
//! (after the ChronoScreen warp) the sidebar, messages, tooltips and the
//! software cursor. This pass sits at that boundary, scissored to the
//! tactical rect, so the interface is drawn afterwards at full sharpness and
//! is never touched by the network.
//!
//! How it stays light and responsive:
//! - **Never blocks a frame.** Each cycle captures the battlefield (GPU
//!   downsample to an inference grid), maps it one frame later, runs the
//!   network on its own thread and uploads the result when it arrives. The
//!   frame loop only ever polls.
//! - **A delta, not a replacement.** What the network changed is stored as a
//!   clamped signed delta (`pixels::MAX_DELTA`) and added to *this* frame's
//!   battlefield, shifted by the camera's scroll since the capture. Units,
//!   selection boxes and scrolling stay live; the retail palette stays, with
//!   the filter only able to nudge it.
//! - **Bounded cost.** Inference resolution follows a pixel budget that
//!   shrinks when a frame's inference runs over `TARGET_INFERENCE_MS`, so a
//!   mid-range GPU trades filter resolution, never frame rate.
//!
//! Without the `ai-filter` cargo feature (and on the web) the worker reports
//! no runtime once and the pass draws nothing.

pub mod builtin_model;
pub mod pixels;
mod worker;

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use bytemuck::{Pod, Zeroable};

pub use worker::{BackendSpec, ModelSource, Provider};
use worker::{Event, Job, Worker};

/// The player's settings, published once per frame.
#[derive(Clone, Debug, PartialEq)]
pub struct AiFilterSettings {
    pub enabled: bool,
    /// 0..1: how much of the network's change is applied.
    pub strength: f32,
    /// Ceiling for the inference grid, in pixels. The adaptive budget never
    /// exceeds it.
    pub max_pixels: u32,
    /// Inference time the adaptive budget aims for, in milliseconds. Raising
    /// it trades frame-to-frame freshness for resolution.
    pub target_ms: f32,
    pub backend: BackendSpec,
}

impl Default for AiFilterSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            strength: 0.6,
            // About 960x540: a 1080p battlefield at half resolution.
            max_pixels: 960 * 540,
            target_ms: pixels::TARGET_INFERENCE_MS,
            backend: BackendSpec {
                runtime_library: None,
                model: ModelSource::BuiltIn,
                provider: Provider::Auto,
            },
        }
    }
}

/// The world camera when a frame was drawn: where the composite pass moves an
/// older delta to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewPose {
    /// Camera scroll, world pixels.
    pub camera: [f32; 2],
    /// Composition pixels per world pixel (wheel zoom times frame scale).
    pub pixels_per_world: f32,
}

/// A delta older than this many frames is dropped rather than shown: the
/// worker has stalled and the battlefield has moved on.
const MAX_DELTA_AGE_FRAMES: u64 = 30;

/// The same limit in wall-clock time. The frame count only advances while a
/// match draws, so this is what stops one match's last delta from showing
/// in the next.
#[cfg(not(target_arch = "wasm32"))]
const MAX_DELTA_AGE: std::time::Duration = std::time::Duration::from_millis(500);

const MAP_PENDING: u8 = 0;
const MAP_DONE: u8 = 1;
const MAP_FAILED: u8 = 2;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    tactical: [f32; 4],
    extra: [f32; 2],
    strength: f32,
    _pad: f32,
}

/// Capture in flight, keyed by a tag the worker echoes back.
#[derive(Clone, Copy)]
struct Capture {
    tag: u64,
    frame: u64,
    pose: ViewPose,
    tactical: [u32; 4],
    grid: [u32; 2],
    #[cfg(not(target_arch = "wasm32"))]
    captured_at: std::time::Instant,
}

enum Stage {
    Idle,
    /// Copied to the readback buffer in a frame not yet known to be submitted.
    Copied(Capture),
    Mapping(Capture, Arc<AtomicU8>),
    Inferring(Capture),
}

#[derive(PartialEq)]
enum Status {
    Starting,
    Ready,
    /// Stays failed until the settings change; logged once.
    Failed,
}

struct Pipelines {
    format: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    capture: wgpu::RenderPipeline,
    composite_add: wgpu::RenderPipeline,
    composite_subtract: wgpu::RenderPipeline,
}

struct CaptureTargets {
    grid: [u32; 2],
    texture: wgpu::Texture,
    readback: wgpu::Buffer,
    uniform: wgpu::Buffer,
}

struct DeltaTexture {
    size: [u32; 2],
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    capture: Capture,
}

/// The renderer's owner of the filter: one per process, GPU state built on
/// first use and dropped while the filter is off.
pub struct BattlefieldAiFilter {
    worker: Option<Worker>,
    status: Status,
    failed_spec: Option<BackendSpec>,
    stage: Stage,
    pipelines: Option<Pipelines>,
    capture_targets: Option<CaptureTargets>,
    delta: Option<DeltaTexture>,
    pixel_budget: u32,
    next_tag: u64,
    frame: u64,
    last_inference_ms: f32,
    /// `AiFilterSettings::target_ms` this frame; also stretches how old a
    /// delta may be before it is dropped.
    target_ms: f32,
    inferences: u64,
}

impl Default for BattlefieldAiFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl BattlefieldAiFilter {
    pub fn new() -> Self {
        Self {
            worker: None,
            status: Status::Starting,
            failed_spec: None,
            stage: Stage::Idle,
            pipelines: None,
            capture_targets: None,
            delta: None,
            pixel_budget: AiFilterSettings::default().max_pixels,
            next_tag: 1,
            frame: 0,
            last_inference_ms: 0.0,
            target_ms: pixels::TARGET_INFERENCE_MS,
            inferences: 0,
        }
    }

    /// A slow target (`AiFilterTargetMs=`) means slow deltas: keep each one
    /// for a few inferences rather than dropping every one as stale.
    #[cfg(not(target_arch = "wasm32"))]
    fn slow_delta_age(&self) -> std::time::Duration {
        std::time::Duration::from_secs_f32(self.target_ms.max(0.0) * 4.0 / 1000.0)
    }

    fn max_delta_age_frames(&self) -> u64 {
        // At 60 frames a second.
        MAX_DELTA_AGE_FRAMES.max((self.target_ms.max(0.0) * 4.0 * 0.06).ceil() as u64)
    }

    /// Nothing started and nothing to release: the frame may skip the call.
    pub fn is_dormant(&self) -> bool {
        self.worker.is_none() && self.pipelines.is_none() && self.failed_spec.is_none()
    }

    /// Milliseconds the last inference took, for diagnostics overlays.
    pub fn last_inference_ms(&self) -> f32 {
        self.last_inference_ms
    }

    /// Release everything; the next enabled frame starts over.
    fn shut_down(&mut self) {
        self.worker = None;
        self.status = Status::Starting;
        self.stage = Stage::Idle;
        self.capture_targets = None;
        self.delta = None;
        self.pipelines = None;
    }

    /// Capture this frame's battlefield for the next inference and add the
    /// latest delta to it. `target` is the match composition, `tactical` the
    /// battlefield in its pixels. Call after every battlefield draw and before
    /// the sidebar, interface and cursor.
    pub fn encode(
        &mut self,
        gpu: &crate::render::gpu::GpuContext,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Texture,
        tactical: [u32; 4],
        pose: ViewPose,
        settings: &AiFilterSettings,
    ) {
        let device = gpu.device();
        if !settings.enabled || crate::render::gpu::webgl_fallback(device) {
            if self.worker.is_some() || self.pipelines.is_some() || self.failed_spec.is_some() {
                self.shut_down();
                self.failed_spec = None;
            }
            return;
        }
        self.frame += 1;
        let [_, _, tw, th] = tactical;
        let size = target.size();
        if tw < 8 || th < 8 || tactical[0] + tw > size.width || tactical[1] + th > size.height {
            return;
        }
        // At strength 0 nothing would be drawn: keep the thread, skip the work.
        self.target_ms = settings.target_ms;
        if settings.strength <= 0.0 || !self.ensure_worker(settings) {
            return;
        }
        self.drain_events(gpu, settings);
        if self.status != Status::Ready {
            return;
        }
        self.ensure_pipelines(device, target.format());
        self.advance_readback(device);
        if matches!(self.stage, Stage::Idle) {
            self.capture(gpu, encoder, target, tactical, pose);
        }
        self.composite(gpu, encoder, target, tactical, pose, settings.strength);
    }

    /// Start (or restart, after a settings change) the inference thread.
    /// `false` while it cannot run.
    fn ensure_worker(&mut self, settings: &AiFilterSettings) -> bool {
        if self.failed_spec.as_ref() == Some(&settings.backend) {
            return false;
        }
        if self
            .worker
            .as_ref()
            .is_some_and(|w| w.spec() != &settings.backend)
        {
            self.shut_down();
        }
        if self.worker.is_none() {
            self.failed_spec = None;
            self.pixel_budget = settings.max_pixels;
            self.worker = Some(Worker::spawn(settings.backend.clone()));
            self.status = Status::Starting;
        }
        true
    }

    fn fail(&mut self, spec: BackendSpec, reason: &str) {
        log::warn!("AI filter off: {reason}");
        self.shut_down();
        self.status = Status::Failed;
        self.failed_spec = Some(spec);
    }

    fn drain_events(&mut self, gpu: &crate::render::gpu::GpuContext, settings: &AiFilterSettings) {
        while let Some(event) = self.worker.as_ref().and_then(Worker::poll) {
            match event {
                Event::Ready(description) => {
                    log::info!("AI filter ready: {description}");
                    self.status = Status::Ready;
                }
                Event::Failed(reason) => {
                    self.fail(settings.backend.clone(), &reason);
                    return;
                }
                Event::JobFailed(_, reason) => {
                    self.fail(settings.backend.clone(), &reason);
                    return;
                }
                Event::Done(output) => {
                    let Stage::Inferring(capture) = self.stage else {
                        continue;
                    };
                    if capture.tag != output.tag {
                        continue;
                    }
                    self.stage = Stage::Idle;
                    self.last_inference_ms = output.millis;
                    self.pixel_budget = pixels::adapt_pixel_budget(
                        self.pixel_budget,
                        settings.max_pixels,
                        output.millis,
                        settings.target_ms,
                    );
                    self.inferences += 1;
                    if self.inferences % 120 == 1 {
                        log::info!(
                            "AI filter: {:.1} ms per inference at {}x{}",
                            output.millis,
                            output.width,
                            output.height
                        );
                    }
                    self.upload_delta(gpu, capture, output.width, output.height, &output.delta);
                }
            }
        }
    }

    fn advance_readback(&mut self, device: &wgpu::Device) {
        let Some(targets) = &self.capture_targets else {
            self.stage = Stage::Idle;
            return;
        };
        match std::mem::replace(&mut self.stage, Stage::Idle) {
            Stage::Copied(capture) => {
                // The frame that encoded the copy has been submitted.
                let state = Arc::new(AtomicU8::new(MAP_PENDING));
                let callback_state = state.clone();
                targets
                    .readback
                    .slice(..)
                    .map_async(wgpu::MapMode::Read, move |result| {
                        let value = if result.is_ok() { MAP_DONE } else { MAP_FAILED };
                        callback_state.store(value, Ordering::Release);
                    });
                self.stage = Stage::Mapping(capture, state);
            }
            Stage::Mapping(capture, state) => {
                let _ = device.poll(wgpu::PollType::Poll);
                match state.load(Ordering::Acquire) {
                    MAP_PENDING => self.stage = Stage::Mapping(capture, state),
                    MAP_DONE => {
                        let [w, h] = capture.grid;
                        let rgba = match targets.readback.slice(..).get_mapped_range() {
                            Ok(mapped) => Some(pixels::unpad_rows(&mapped, w, h)),
                            Err(_) => None,
                        };
                        targets.readback.unmap();
                        // A mapping that cannot be read drops this capture;
                        // the next frame captures again from Idle.
                        let Some(rgba) = rgba else {
                            return;
                        };
                        let job = Job {
                            tag: capture.tag,
                            width: w,
                            height: h,
                            rgba,
                        };
                        if self
                            .worker
                            .as_ref()
                            .is_some_and(|worker| worker.submit(job))
                        {
                            self.stage = Stage::Inferring(capture);
                        }
                    }
                    // A failed map left the buffer unmapped; capture again.
                    _ => {}
                }
            }
            other => self.stage = other,
        }
    }

    fn ensure_pipelines(&mut self, device: &wgpu::Device, target_format: wgpu::TextureFormat) {
        let format = crate::render::webgl::encoded_format(device, target_format);
        if self.pipelines.as_ref().is_some_and(|p| p.format == format) {
            return;
        }
        self.capture_targets = None;
        self.delta = None;
        self.pipelines = Some(build_pipelines(device, format));
    }

    fn capture(
        &mut self,
        gpu: &crate::render::gpu::GpuContext,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Texture,
        tactical: [u32; 4],
        pose: ViewPose,
    ) {
        let device = gpu.device();
        let pipelines = self.pipelines.as_ref().expect("pipelines are built first");
        let grid = pixels::inference_size([tactical[2], tactical[3]], self.pixel_budget);
        if grid[0] == 0 {
            return;
        }
        if self.capture_targets.as_ref().is_none_or(|t| t.grid != grid) {
            self.capture_targets = Some(create_capture_targets(device, grid));
        }
        let targets = self.capture_targets.as_ref().unwrap();
        gpu.queue().write_buffer(
            &targets.uniform,
            0,
            bytemuck::bytes_of(&Params {
                tactical: tactical.map(|v| v as f32),
                extra: [grid[0] as f32, grid[1] as f32],
                strength: 0.0,
                _pad: 0.0,
            }),
        );
        let source = target.create_view(&wgpu::TextureViewDescriptor {
            format: Some(pipelines.format),
            ..Default::default()
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("AI filter capture"),
            layout: &pipelines.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&source),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&pipelines.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: targets.uniform.as_entire_binding(),
                },
            ],
        });
        let grid_view = targets.texture.create_view(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("AI filter capture"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &grid_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&pipelines.capture);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        encoder.copy_texture_to_buffer(
            targets.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &targets.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(pixels::padded_row_bytes(grid[0])),
                    rows_per_image: Some(grid[1]),
                },
            },
            wgpu::Extent3d {
                width: grid[0],
                height: grid[1],
                depth_or_array_layers: 1,
            },
        );
        let tag = self.next_tag;
        self.next_tag += 1;
        self.stage = Stage::Copied(Capture {
            tag,
            frame: self.frame,
            pose,
            tactical,
            grid,
            #[cfg(not(target_arch = "wasm32"))]
            captured_at: std::time::Instant::now(),
        });
    }

    fn upload_delta(
        &mut self,
        gpu: &crate::render::gpu::GpuContext,
        capture: Capture,
        width: u32,
        height: u32,
        delta: &[u8],
    ) {
        let Some(pipelines) = &self.pipelines else {
            return;
        };
        let device = gpu.device();
        if self
            .delta
            .as_ref()
            .is_none_or(|d| d.size != [width, height])
        {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                texture_binding_view_dimension: None,
                label: Some("AI filter delta"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let uniform = uniform_buffer(device, "AI filter composite");
            let view = texture.create_view(&Default::default());
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("AI filter composite"),
                layout: &pipelines.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&pipelines.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: uniform.as_entire_binding(),
                    },
                ],
            });
            self.delta = Some(DeltaTexture {
                size: [width, height],
                texture,
                group,
                uniform,
                capture,
            });
        }
        let target = self.delta.as_mut().unwrap();
        target.capture = capture;
        gpu.queue().write_texture(
            target.texture.as_image_copy(),
            delta,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    fn composite(
        &self,
        gpu: &crate::render::gpu::GpuContext,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Texture,
        tactical: [u32; 4],
        pose: ViewPose,
        strength: f32,
    ) {
        let (Some(pipelines), Some(delta)) = (&self.pipelines, &self.delta) else {
            return;
        };
        let strength = strength.clamp(0.0, 1.0);
        let then = delta.capture;
        // A resize, a moved battlefield or a wheel zoom since the capture:
        // the delta's pixels no longer line up by a plain shift, so wait for
        // the next one.
        if strength <= 0.0
            || then.tactical != tactical
            || (then.pose.pixels_per_world - pose.pixels_per_world).abs() > 1e-4
            || self.frame.saturating_sub(then.frame) > self.max_delta_age_frames()
        {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if then.captured_at.elapsed() > MAX_DELTA_AGE.max(self.slow_delta_age()) {
            return;
        }
        let shift = pixels::scroll_shift(pose.camera, then.pose.camera, pose.pixels_per_world);
        gpu.queue().write_buffer(
            &delta.uniform,
            0,
            bytemuck::bytes_of(&Params {
                tactical: tactical.map(|v| v as f32),
                extra: shift,
                strength,
                _pad: 0.0,
            }),
        );
        let view = target.create_view(&wgpu::TextureViewDescriptor {
            format: Some(pipelines.format),
            ..Default::default()
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("AI filter composite"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_scissor_rect(tactical[0], tactical[1], tactical[2], tactical[3]);
        pass.set_bind_group(0, &delta.group, &[]);
        // A unorm target clamps a blend source to 0..1, so the signed delta
        // goes down in two halves: brighten, then darken.
        pass.set_pipeline(&pipelines.composite_add);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&pipelines.composite_subtract);
        pass.draw(0..3, 1..2);
    }
}

fn uniform_buffer(device: &wgpu::Device, label: &str) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: std::mem::size_of::<Params>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn create_capture_targets(device: &wgpu::Device, grid: [u32; 2]) -> CaptureTargets {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        texture_binding_view_dimension: None,
        label: Some("AI filter capture"),
        size: wgpu::Extent3d {
            width: grid[0],
            height: grid[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("AI filter readback"),
        size: u64::from(pixels::padded_row_bytes(grid[0])) * u64::from(grid[1]),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    CaptureTargets {
        grid,
        texture,
        readback,
        uniform: uniform_buffer(device, "AI filter capture"),
    }
}

fn shader_source() -> String {
    format!(
        "const MAX_DELTA: f32 = {:?};\n{}",
        pixels::MAX_DELTA,
        include_str!("ai_filter.wgsl")
    )
}

fn build_pipelines(device: &wgpu::Device, format: wgpu::TextureFormat) -> Pipelines {
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("AI filter"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("AI filter"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("AI filter"),
        source: wgpu::ShaderSource::Wgsl(shader_source().into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("AI filter"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = |label: &str, entry: &str, format, blend| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(entry),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend,
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    };
    let signed = |operation| {
        Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        })
    };
    Pipelines {
        capture: pipeline(
            "AI filter capture",
            "fs_capture",
            wgpu::TextureFormat::Rgba8Unorm,
            None,
        ),
        composite_add: pipeline(
            "AI filter add",
            "fs_composite",
            format,
            signed(wgpu::BlendOperation::Add),
        ),
        composite_subtract: pipeline(
            "AI filter subtract",
            "fs_composite",
            format,
            signed(wgpu::BlendOperation::ReverseSubtract),
        ),
        format,
        layout,
        sampler,
    }
}

#[cfg(all(test, tests_render_a_r))]
mod tests {
    use super::*;

    #[test]
    fn ai_filter_is_off_by_default() {
        let settings = AiFilterSettings::default();
        assert!(!settings.enabled);
        assert_eq!(settings.backend.model, ModelSource::BuiltIn);
        assert!(settings.strength > 0.0 && settings.strength <= 1.0);
    }

    #[test]
    fn ai_filter_shader_compiles() {
        use wgpu::naga;
        let source = shader_source();
        let module = naga::front::wgsl::parse_str(&source).expect("the AI filter shader parses");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("the AI filter shader validates");
    }

    #[test]
    fn params_match_the_wgsl_uniform_layout() {
        // vec4f + vec2f + f32 + f32 = 32 bytes, 16-byte aligned.
        assert_eq!(std::mem::size_of::<Params>(), 32);
    }

    #[test]
    fn provider_names_parse() {
        assert_eq!(Provider::from_ini_value("CUDA"), Provider::Cuda);
        assert_eq!(Provider::from_ini_value("dml"), Provider::DirectMl);
        assert_eq!(Provider::from_ini_value("cpu"), Provider::Cpu);
        assert_eq!(Provider::from_ini_value(""), Provider::Auto);
    }
}
