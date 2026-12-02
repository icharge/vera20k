//! VERA's sun shadow layer, the lighting lab's Enhanced shadows (not gamemd).
//!
//! Each object's silhouette is laid on the ground away from the lab's sun into
//! an R8 coverage layer: a voxel unit's picture (`shadow_layer.wgsl`) and an
//! infantryman's, a building's or a tree's SHP frame (`shadow_layer_shp.wgsl`).
//! The game's own shadows no longer draw. One full-screen pass then blurs the layer
//! and darkens the battlefield under it (`shadow_darken.wgsl`), so the soft
//! edge costs the same however many units cast. The app diverts the stencils
//! (`app::presentation::dynamic_lights::divert_shadows`); with the Classic
//! shader nothing reaches here and the game's own shadows draw unchanged.

use crate::render::batch::{BatchRenderer, BatchTexture};

/// How a mark goes into the layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MarkKind {
    /// A voxel unit's picture, cast from its ground contact.
    Voxel,
    /// An SHP frame's silhouette, cast from its bottom rows.
    ShpSilhouette,
    /// The game's own painted shadow frame, turned for the lab's sun.
    Painted,
}

/// One picture to mark: the instance as the battlefield draw built it, its
/// atlas page, and how it goes in.
pub(crate) struct ShadowMark<'a> {
    pub atlas: &'a BatchTexture,
    pub kind: MarkKind,
    pub instance: crate::render::batch::SpriteInstance,
}

pub(crate) struct ShadowLayer {
    mark_pipeline: wgpu::RenderPipeline,
    mark_shp_pipeline: wgpu::RenderPipeline,
    mark_painted_pipeline: wgpu::RenderPipeline,
    instances: Option<wgpu::Buffer>,
    darken_pipeline: wgpu::RenderPipeline,
    darken_layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    lean: wgpu::Buffer,
    lean_group: wgpu::BindGroup,
    target: Option<(wgpu::Texture, wgpu::TextureView, wgpu::BindGroup, [u32; 2])>,
}

impl ShadowLayer {
    pub(crate) fn new(
        device: &wgpu::Device,
        batch: &BatchRenderer,
        surface_format: wgpu::TextureFormat,
    ) -> Self {
        let mark_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Sun Shadow Mark"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shadow_layer.wgsl").into()),
        });
        let mark_shp_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Sun Shadow Mark SHP"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shadow_layer_shp.wgsl").into()),
        });
        let darken_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Sun Shadow Darken"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shadow_darken.wgsl").into()),
        });
        let lean_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Sun Shadow Lean"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let lean = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Sun Shadow Lean"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let lean_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Sun Shadow Lean"),
            layout: &lean_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: lean.as_entire_binding(),
            }],
        });
        let attributes = crate::render::batch::SPRITE_INSTANCE_ATTRIBUTES;
        let mark = |label: &str,
                    shader: &wgpu::ShaderModule,
                    vertex: &str,
                    pictures: &wgpu::BindGroupLayout| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[
                    Some(batch.camera_bind_group_layout()),
                    Some(pictures),
                    Some(&lean_layout),
                ],
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some(vertex),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: crate::render::batch::INSTANCE_STRIDE,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &attributes,
                    })],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some("fs_mark"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::R8Unorm,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let mark_pipeline = mark(
            "Sun Shadow Mark",
            &mark_shader,
            "vs_mark",
            &batch.unit_atlas_bind_group_layout,
        );
        let mark_shp_pipeline = mark(
            "Sun Shadow Mark SHP",
            &mark_shp_shader,
            "vs_mark",
            batch.texture_bind_group_layout(),
        );
        let mark_painted_pipeline = mark(
            "Sun Shadow Mark Painted",
            &mark_shp_shader,
            "vs_painted",
            batch.texture_bind_group_layout(),
        );
        let darken_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Sun Shadow Darken Inputs"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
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
        let darken_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Sun Shadow Darken Layout"),
                bind_group_layouts: &[Some(&darken_layout)],
                immediate_size: 0,
            });
        let darken_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Sun Shadow Darken"),
            layout: Some(&darken_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &darken_shader,
                entry_point: Some("vs_full"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &darken_shader,
                entry_point: Some("fs_darken"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Sun Shadow Darken Params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            mark_pipeline,
            mark_shp_pipeline,
            mark_painted_pipeline,
            instances: None,
            darken_pipeline,
            darken_layout,
            params,
            lean,
            lean_group,
            target: None,
        }
    }

    /// Lay `marks` into the layer by `lean` (`shadow_layer.wgsl`), then darken
    /// `view`'s `scissor` rectangle under them by `darkness` (0..1) with a
    /// blur `radius` pixels wide.
    #[allow(clippy::too_many_arguments, reason = "one frame's draw inputs")]
    pub(crate) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        batch: &BatchRenderer,
        view: &wgpu::TextureView,
        size: [u32; 2],
        scissor: [u32; 4],
        marks: &[ShadowMark<'_>],
        lean: [f32; 4],
        darkness: f32,
        radius: f32,
    ) {
        if marks.is_empty() || size[0] == 0 || size[1] == 0 {
            return;
        }
        if self.target.as_ref().is_none_or(|target| target.3 != size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Sun Shadow Layer"),
                size: wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let layer_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Sun Shadow Darken Inputs"),
                layout: &self.darken_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&layer_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: self.params.as_entire_binding(),
                    },
                ],
            });
            self.target = Some((texture, layer_view, bind_group, size));
        }
        let Some((_, layer_view, darken_group, _)) = self.target.as_ref() else {
            return;
        };
        queue.write_buffer(&self.lean, 0, bytemuck::cast_slice(&lean));
        let bytes = (marks.len() as u64) * crate::render::batch::INSTANCE_STRIDE;
        if self
            .instances
            .as_ref()
            .is_none_or(|buffer| buffer.size() < bytes)
        {
            self.instances = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Sun Shadow Marks"),
                size: bytes.next_power_of_two(),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        let Some(instances) = self.instances.as_ref() else {
            return;
        };
        let uploaded: Vec<_> = marks.iter().map(|mark| mark.instance).collect();
        queue.write_buffer(instances, 0, bytemuck::cast_slice(&uploaded));
        queue.write_buffer(
            &self.params,
            0,
            bytemuck::cast_slice(&[darkness.clamp(0.0, 1.0), radius.clamp(0.0, 8.0), 0.0, 0.0]),
        );
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Sun Shadow Mark"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: layer_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, batch.camera_bind_group(), &[]);
            pass.set_bind_group(2, &self.lean_group, &[]);
            pass.set_vertex_buffer(0, instances.slice(..));
            for (index, mark) in (0u32..).zip(marks) {
                pass.set_pipeline(match mark.kind {
                    MarkKind::Voxel => &self.mark_pipeline,
                    MarkKind::ShpSilhouette => &self.mark_shp_pipeline,
                    MarkKind::Painted => &self.mark_painted_pipeline,
                });
                pass.set_bind_group(1, &mark.atlas.bind_group, &[]);
                pass.draw(0..6, index..index + 1);
            }
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Sun Shadow Darken"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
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
        pass.set_scissor_rect(scissor[0], scissor[1], scissor[2], scissor[3]);
        pass.set_pipeline(&self.darken_pipeline);
        pass.set_bind_group(0, darken_group, &[]);
        pass.draw(0..3, 0..1);
    }
}
