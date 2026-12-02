//! Shared paint helpers for the front-end shell renderers: CSF caption
//! lookup, the owner-draw button label clip, the software cursor sprite and
//! one RGB565-presented composition pass.

use crate::app::frontend::state::FrontendState;
use crate::app::match_runtime::state::MatchState;
use crate::app::persistence::PersistenceState;
use crate::app::renderer_state::RendererState;
use crate::app::state::PlatformState;
use crate::render::batch::{BatchTexture, SpriteInstance};
use crate::render::shell_surface_present::SurfaceEffects;
use crate::render::shell_text::ShellTextDraw;
use crate::ui::shell::geom::RectPx;

/// Native owner-draw button label clip: unpressed `(x, y+1, w-2, h-1)`,
/// pressed `(x+2, y+5, w-4, h-5)`.
pub(crate) fn owner_draw_button_label_rect(rect: RectPx, pressed: bool) -> RectPx {
    let (dx, dy) = if pressed { (2, 5) } else { (0, 1) };
    RectPx::new(
        rect.x + dx,
        rect.y + dy,
        (rect.w - 2 - dx).max(0),
        (rect.h - dy).max(0),
    )
}

/// The cursor a page draws. A message box over the page draws it above itself
/// instead ([`top_software_cursor`]).
pub(crate) fn software_cursor<'a>(
    platform: &mut PlatformState,
    renderer: &RendererState,
    frontend: &FrontendState,
    match_state: &'a mut MatchState,
    persistence: &PersistenceState,
    depth: f32,
) -> Option<(&'a BatchTexture, SpriteInstance)> {
    use crate::app::input::precedence::{ModalPage, modal_page};
    if modal_page(platform, renderer, frontend, match_state, persistence)
        == Some(ModalPage::ShellMessageBox)
    {
        return None;
    }
    top_software_cursor(
        platform,
        renderer,
        frontend,
        match_state,
        persistence,
        depth,
    )
}

/// Default software cursor in screen space (camera at the origin): the raw
/// pointer minus the hotspot, sized to the current animation frame and grown
/// with a fitted menu's art, drawn from the sequence's frame-0 texture. `None`
/// without a software cursor.
pub(crate) fn top_software_cursor<'a>(
    platform: &mut PlatformState,
    renderer: &RendererState,
    frontend: &FrontendState,
    match_state: &'a mut MatchState,
    persistence: &PersistenceState,
    depth: f32,
) -> Option<(&'a BatchTexture, SpriteInstance)> {
    // Outside the client area, or over an inactive window, the system arrow
    // owns the pointer; mouse.shp would otherwise stay painted next to it.
    if !platform.owns_pointer() {
        return None;
    }
    let cursor = match_state.match_presentation.software_cursor.as_ref()?;
    // Shell screens (menu, skirmish setup, score) only ever show the default
    // arrow, which is a single static frame.
    let sequence = cursor.get(crate::app::types::CursorId::Default)?;
    let frame = sequence.frames.get(
        match_state
            .input
            .software_cursor_frame_index(crate::app::types::CursorId::Default, sequence)?,
    )?;
    if crate::app::input::hardware_cursor::takes_cursor(
        platform,
        renderer,
        &frontend.screen,
        &match_state.input,
        crate::app::types::CursorId::Default,
        0,
    ) {
        return None;
    }
    let texture = &sequence.frames.first()?.texture;
    let scale = crate::app::frontend::shell_layout::menu_cursor_scale(
        platform,
        renderer,
        frontend,
        match_state,
        persistence,
    );
    Some((
        texture,
        SpriteInstance {
            position: [
                match_state.input.cursor_x - sequence.hotspot[0] * scale,
                match_state.input.cursor_y - sequence.hotspot[1] * scale,
            ],
            size: [frame.width * scale, frame.height * scale],
            uv_origin: [0.0, 0.0],
            uv_size: [1.0, 1.0],
            depth,
            tint: [1.0, 1.0, 1.0],
            alpha: 1.0,
            ..Default::default()
        },
    ))
}

/// Sprites that share one texture.
pub(crate) struct TexturedDraw<'a> {
    pub(crate) texture: &'a BatchTexture,
    pub(crate) instances: Vec<SpriteInstance>,
}

/// One shell composition: textured sprite batches in order, then clipped
/// text, then the optional cursor, presented through the RGB565 presenter
/// with the optional 16-bit surface effects.
#[derive(Default)]
pub(crate) struct ShellComposition<'a> {
    pub(crate) draws: &'a [TexturedDraw<'a>],
    pub(crate) text: &'a [ShellTextDraw],
    pub(crate) cursor: Option<(&'a BatchTexture, SpriteInstance)>,
    pub(crate) effects: Option<SurfaceEffects>,
    /// `draws` go through VERA's online client's smoothing
    /// ([`crate::render::batch::BatchRenderer::draw_chrome`]).
    pub(crate) smooth_art: bool,
    /// VERA's menu demo: draws after the video-window battlefield copy, from
    /// translucent movie and panel art to opaque button controls.
    pub(crate) opaque_draws: &'a [TexturedDraw<'a>],
    /// VERA's menu demo: the page art's opacity. `None` uses
    /// [`MENU_DEMO_ALPHA`]; family pages choose a more open background.
    pub(crate) demo_alpha: Option<f32>,
    /// VERA's menu demo: a world hole punched through the page art before
    /// the translucent movie and panel draw (the family video area).
    pub(crate) demo_hole: Option<RectPx>,
    /// VERA's Modern menus: more world holes, the bands of the television's
    /// opening (`ui::main_menu_shell::opening_bands`).
    pub(crate) demo_window: &'a [RectPx],
}

/// Encode `composition` into the shell source surface and present it to
/// `destination`.
pub(crate) fn encode_shell_pass(
    renderer: &RendererState,
    encoder: &mut wgpu::CommandEncoder,
    destination: &wgpu::Texture,
    label: &str,
    composition: ShellComposition<'_>,
) {
    encode_composition(
        renderer,
        encoder,
        destination,
        label,
        composition,
        wgpu::LoadOp::Clear(crate::app::types::CLEAR_COLOR),
        true,
    );
}

/// Encode `composition` over what the shell source surface already holds and
/// present the result to `destination`.
pub(crate) fn encode_shell_pass_over_page(
    renderer: &RendererState,
    encoder: &mut wgpu::CommandEncoder,
    destination: &wgpu::Texture,
    label: &str,
    composition: ShellComposition<'_>,
) {
    encode_composition(
        renderer,
        encoder,
        destination,
        label,
        composition,
        wgpu::LoadOp::Load,
        false,
    );
}

fn encode_composition(
    renderer: &RendererState,
    encoder: &mut wgpu::CommandEncoder,
    destination: &wgpu::Texture,
    label: &str,
    composition: ShellComposition<'_>,
    color_load: wgpu::LoadOp<wgpu::Color>,
    copy_world: bool,
) {
    let ShellComposition {
        draws,
        text,
        cursor,
        effects,
        smooth_art,
        opaque_draws,
        demo_alpha,
        demo_hole,
        demo_window,
    } = composition;
    if renderer.menu_demo_active {
        encode_over_battlefield(
            renderer,
            encoder,
            destination,
            draws,
            opaque_draws,
            text,
            cursor,
            copy_world,
            if copy_world {
                demo_alpha.unwrap_or(MENU_DEMO_ALPHA)
            } else {
                1.0
            },
            if copy_world { demo_hole } else { None },
            if copy_world { demo_window } else { &[] },
        );
        return;
    }
    let gpu = &renderer.gpu;
    let batch = &renderer.batch_renderer;
    batch.update_camera(
        gpu,
        gpu.config().width as f32,
        gpu.config().height as f32,
        0.0,
        0.0,
        1.0,
        crate::render::batch::DepthAxis::NONE,
    );
    let buffers: Vec<_> = draws
        .iter()
        .map(|draw| batch.create_instance_buffer(gpu, &draw.instances))
        .collect();
    let opaque_buffers: Vec<_> = opaque_draws
        .iter()
        .map(|draw| batch.create_instance_buffer(gpu, &draw.instances))
        .collect();
    let text_buffers: Vec<_> = text
        .iter()
        .map(|draw| batch.create_instance_buffer(gpu, &draw.instances))
        .collect();
    let cursor_buffer = cursor.as_ref().and_then(|(_, instance)| {
        batch.create_instance_buffer(gpu, std::slice::from_ref(instance))
    });
    let color = renderer.shell_surface_presenter.source_render_view();
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &color,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: color_load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: renderer.depth_target.view(),
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    for (draw, buffer) in draws.iter().zip(&buffers) {
        if let Some((buffer, count)) = buffer.as_ref() {
            batch.draw_chrome(&mut pass, draw.texture, buffer, *count, smooth_art);
        }
    }
    for (draw, buffer) in opaque_draws.iter().zip(&opaque_buffers) {
        if let Some((buffer, count)) = buffer.as_ref() {
            batch.draw_chrome(&mut pass, draw.texture, buffer, *count, smooth_art);
        }
    }
    crate::render::shell_text::draw_clipped(
        &mut pass,
        batch,
        renderer.bit_font.atlas(),
        text,
        &text_buffers,
        (gpu.config().width, gpu.config().height),
    );
    drop(pass);
    let presenter = &renderer.shell_surface_presenter;
    presenter.stage_cursor_free_composition(
        &renderer.retail_screenshot_frame_cache,
        gpu.device(),
        encoder,
        (gpu.config().width, gpu.config().height),
    );
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Shell cursor after retained composition"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &color,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: renderer.depth_target.view(),
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    if let (Some((texture, _)), Some((buffer, count))) = (cursor, cursor_buffer.as_ref()) {
        batch.draw_with_buffer_passthrough(&mut pass, texture, buffer, *count);
    }
    drop(pass);
    match effects {
        Some(effects) => {
            presenter.encode_present_with_effects(gpu.queue(), encoder, destination, effects)
        }
        None => presenter.encode_present(encoder, destination),
    }
}

/// Sprite batches drawn in order over a black clear onto `view` through the
/// passthrough pipeline at the window's pixel camera, with no shell surface:
/// the status card and the startup splash, which must draw without the
/// shell's chrome or the app state.
pub(crate) fn encode_sprite_pass(
    gpu: &crate::render::gpu::GpuContext,
    batch: &crate::render::batch::BatchRenderer,
    encoder: &mut wgpu::CommandEncoder,
    targets: (&wgpu::TextureView, &wgpu::TextureView),
    label: &str,
    draws: &[TexturedDraw<'_>],
) {
    let (width, height) = (gpu.config().width as f32, gpu.config().height as f32);
    let flat = crate::render::batch::DepthAxis::NONE;
    batch.update_camera(gpu, width, height, 0.0, 0.0, 1.0, flat);
    let buffers: Vec<_> = draws
        .iter()
        .map(|draw| batch.create_instance_buffer(gpu, &draw.instances))
        .collect();
    let (view, depth) = targets;
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        // The passthrough pipeline declares Depth32Float even though it
        // compares Always and does not write depth.
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    for (draw, buffer) in draws.iter().zip(&buffers) {
        if let Some((buffer, count)) = buffer {
            batch.draw_with_buffer_passthrough(&mut pass, draw.texture, buffer, *count);
        }
    }
}

/// The shell art's opacity over VERA's demo battlefield
/// (`frontend::menu_demo`): the live map reads through the left content area.
/// The right sidebar, cursor, text and buttons stay opaque.
pub(crate) const MENU_DEMO_ALPHA: f32 = 0.90;

/// Where the battlefield shows: the menu page's rect, left of its sidebar,
/// as `(x, y, width, height)` in window pixels. A window as wide as the page
/// spreads it over the window; a taller or narrower one keeps the retail
/// page, and the battle stays inside it rather than spilling into the bars.
fn demo_world_copy_rect(window: (u32, u32), page: RectPx, sidebar_x: i32) -> [u32; 4] {
    let clamp = |value: i32, limit: u32| u32::try_from(value).unwrap_or(0).min(limit);
    let (x, y) = (clamp(page.x, window.0), clamp(page.y, window.1));
    let right = clamp(sidebar_x, window.0).min(clamp(page.x + page.w, window.0));
    let bottom = clamp(page.y + page.h, window.1);
    [x, y, right.saturating_sub(x), bottom.saturating_sub(y)]
}

/// Where a fitted page (Skirmish, Options, the online pages) lies in the
/// window, and its mapping: the 4:3 page fitted in the middle, or with
/// Widescreen Menus (`[VERA] WideMainMenu=`) in a window wider than 4:3 the
/// whole width, its panel docked at the right edge.
fn fitted_page_rect(renderer: &RendererState) -> (RectPx, crate::ui::shell::geom::ShellScale) {
    let size = (renderer.gpu.config().width, renderer.gpu.config().height);
    let docked = renderer
        .wide_menus
        .then(|| crate::ui::shell::menu_page::wide_scale(size.0 as i32, size.1 as i32))
        .flatten();
    match docked {
        Some(scale) => {
            let dialog = scale.dialog_rect();
            (RectPx::new(0, dialog.y, size.0 as i32, dialog.h), scale)
        }
        None => {
            let scale = crate::app::frontend::shell_layout::shell_scale_for_screen(size);
            (scale.dialog_rect(), scale)
        }
    }
}

/// Which page the battle shows behind ([`copy_demo_world_left_of_sidebar`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DemoCopy {
    /// A movie-frame family page (the main menu, Single Player, Movies &
    /// Credits): left of its right column, or the whole window in Modern,
    /// whose own translucent panel lies over the battle.
    MenuPage,
    /// A fitted page (Skirmish, Options, the online pages): the whole
    /// window, or in Modern only the page itself, with black at its sides.
    FittedPage,
}

/// Clear the shell window, then put the live battlefield only on the menu
/// page, left of its sidebar. The right column and any bars around a retail
/// page start on an opaque black base even where the authored sprites have
/// transparent pixels.
fn copy_demo_world_left_of_sidebar(
    renderer: &RendererState,
    destination: &wgpu::Texture,
    area: DemoCopy,
) -> Option<u32> {
    let world = renderer.combat_light_renderer.composition_texture();
    if world.size() != destination.size() {
        return None;
    }
    let gpu = &renderer.gpu;
    // Only the styles that play a battle reach here, and they lay the menu
    // out their own way: the wide option is Classic's.
    let layout =
        crate::app::frontend::shell_layout::main_menu_layout(gpu, renderer.menu_style, false);
    let modern = renderer.menu_style == crate::ui::main_menu_shell::MenuStyle::Steel;
    let all = i32::try_from(destination.width()).unwrap_or(i32::MAX);
    let (page, column) = match area {
        // VERA's Modern pages lay their own translucent panel over the
        // battle, which fills the window (`frontend::modern_menu_render`).
        DemoCopy::MenuPage if modern => (layout.scale.window(), all),
        // The page: the scaled 800x600 dialog, reaching left to the movie
        // frame where Battle TV spreads it to the window's edge.
        DemoCopy::MenuPage => {
            let dialog = layout.scale.dialog_rect();
            let left = dialog.x.min(layout.movie.x).max(0);
            (
                RectPx::new(left, dialog.y, dialog.x + dialog.w - left, dialog.h),
                layout.right_panel.top.x,
            )
        }
        // A traditional page over the Modern menu shows the battle only
        // through itself; the window beside it is black.
        DemoCopy::FittedPage if modern => (fitted_page_rect(renderer).0, all),
        DemoCopy::FittedPage => (layout.scale.window(), all),
    };
    let [x, y, width, height] =
        demo_world_copy_rect((destination.width(), destination.height()), page, column);
    let sidebar_x = x + width;
    let mut copy = gpu
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Menu demo battlefield copy"),
        });
    {
        let color = destination.create_view(&Default::default());
        let _clear = copy.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Opaque menu sidebar base"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(crate::app::types::CLEAR_COLOR),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    if width > 0 && height > 0 {
        let origin = wgpu::Origin3d { x, y, z: 0 };
        copy.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: world,
                mip_level: 0,
                origin,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: destination,
                mip_level: 0,
                origin,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }
    gpu.queue().submit([copy.finish()]);
    Some(sidebar_x)
}

/// VERA's menu demo: present a completed shell surface over the current
/// battlefield at `alpha`. Direct shell pages (Skirmish, Options, LAN) draw
/// into the shell surface rather than a [`ShellComposition`]; this gives them
/// the same shared background. The page keeps its fitted rect (its controls
/// reach its edges, so it is never cut); the battle fills the whole window
/// and shows in the bars around the page instead of black. Returns `false`
/// when the world and window sizes differ, so the caller can fall back to
/// its ordinary presentation.
pub(crate) fn present_shell_over_battlefield(
    renderer: &RendererState,
    encoder: &mut wgpu::CommandEncoder,
    destination: &wgpu::Texture,
    alpha: f32,
    frame: &[TexturedDraw<'_>],
) -> bool {
    if copy_demo_world_left_of_sidebar(renderer, destination, DemoCopy::FittedPage).is_none() {
        return false;
    }

    let gpu = &renderer.gpu;
    let batch = &renderer.batch_renderer;
    let page = batch.existing_texture_page(
        gpu.device(),
        renderer.shell_surface_presenter.source_texture(),
    );
    let (width, height) = (gpu.config().width as f32, gpu.config().height as f32);
    // The page's rect; its right column is opaque. Widescreen Menus
    // (`[VERA] WideMainMenu=`) lays a fitted page over the whole width, its
    // panel docked at the window's right edge.
    let (dialog, scale) = fitted_page_rect(renderer);
    let [left, top, right, bottom] = [
        dialog.x.max(0) as f32,
        dialog.y.max(0) as f32,
        ((dialog.x + dialog.w) as f32).min(width),
        ((dialog.y + dialog.h) as f32).min(height),
    ];
    let sidebar_x = (right
        - (crate::ui::shell::geom::RIGHT_PANEL_WIDTH as f32 * scale.factor()).round())
    .max(left) as u32;
    let instance = SpriteInstance {
        position: [left, top],
        size: [right - left, bottom - top],
        uv_origin: [left / width, top / height],
        uv_size: [(right - left) / width, (bottom - top) / height],
        depth: 0.0,
        tint: [1.0, 1.0, 1.0],
        alpha,
        ..Default::default()
    };
    let buffer = batch.create_instance_buffer(gpu, std::slice::from_ref(&instance));
    let opaque_panel = SpriteInstance {
        alpha: 1.0,
        ..instance
    };
    let panel_buffer = batch.create_instance_buffer(gpu, std::slice::from_ref(&opaque_panel));
    let frame_buffers: Vec<_> = frame
        .iter()
        .map(|draw| batch.create_instance_buffer(gpu, &draw.instances))
        .collect();
    let color = destination.create_view(&Default::default());
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Shell page over the menu battlefield"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &color,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &renderer.depth_target.view(),
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    if let Some((buffer, count)) = buffer.as_ref() {
        batch.draw_chrome(&mut pass, &page, buffer, *count, false);
    }
    if (sidebar_x as f32) < right
        && bottom > top
        && let Some((buffer, count)) = panel_buffer.as_ref()
    {
        pass.set_scissor_rect(
            sidebar_x,
            top as u32,
            right as u32 - sidebar_x,
            (bottom - top) as u32,
        );
        batch.draw_chrome(&mut pass, &page, buffer, *count, false);
    }
    // The frame along the window's edges, over the battle and the page.
    pass.set_scissor_rect(0, 0, gpu.config().width, gpu.config().height);
    for (draw, buffer) in frame.iter().zip(&frame_buffers) {
        if let Some((buffer, count)) = buffer.as_ref() {
            batch.draw_chrome(&mut pass, draw.texture, buffer, *count, false);
        }
    }
    true
}

/// VERA's main-menu demo: copy the completed battlefield into the window when
/// `copy_world`, then paint the shell composition over it. Every menu page
/// shares this, so the same map stays behind the whole front end. `hole` is a
/// rectangle the page's art must not cover (the main menu's video area): the
/// battlefield is copied into it after the page's own draws.
fn encode_over_battlefield(
    renderer: &RendererState,
    encoder: &mut wgpu::CommandEncoder,
    destination: &wgpu::Texture,
    draws: &[TexturedDraw<'_>],
    opaque_draws: &[TexturedDraw<'_>],
    text: &[ShellTextDraw],
    cursor: Option<(&BatchTexture, SpriteInstance)>,
    copy_world: bool,
    alpha: f32,
    hole: Option<RectPx>,
    window: &[RectPx],
) {
    let holes: Vec<RectPx> = hole.into_iter().chain(window.iter().copied()).collect();
    let sidebar_x = copy_world
        .then(|| copy_demo_world_left_of_sidebar(renderer, destination, DemoCopy::MenuPage))
        .flatten();
    let gpu = &renderer.gpu;
    let batch = &renderer.batch_renderer;
    batch.update_camera(
        gpu,
        gpu.config().width as f32,
        gpu.config().height as f32,
        0.0,
        0.0,
        1.0,
        crate::render::batch::DepthAxis::NONE,
    );
    let scaled: Vec<Vec<SpriteInstance>> = draws
        .iter()
        .map(|draw| {
            draw.instances
                .iter()
                .map(|instance| SpriteInstance {
                    alpha: instance.alpha * alpha,
                    ..*instance
                })
                .collect()
        })
        .collect();
    let buffers: Vec<_> = draws
        .iter()
        .zip(&scaled)
        .map(|(_, instances)| batch.create_instance_buffer(gpu, instances))
        .collect();
    let panel_buffers: Vec<_> = if sidebar_x.is_some() {
        draws
            .iter()
            .map(|draw| batch.create_instance_buffer(gpu, &draw.instances))
            .collect()
    } else {
        Vec::new()
    };
    let opaque_buffers: Vec<_> = opaque_draws
        .iter()
        .map(|draw| batch.create_instance_buffer(gpu, &draw.instances))
        .collect();
    let text_buffers: Vec<_> = text
        .iter()
        .map(|draw| batch.create_instance_buffer(gpu, &draw.instances))
        .collect();
    let cursor_buffer = cursor.as_ref().and_then(|(_, instance)| {
        batch.create_instance_buffer(gpu, std::slice::from_ref(instance))
    });
    let color = destination.create_view(&Default::default());
    if copy_world && !holes.is_empty() {
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Shell page over the menu battlefield"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &renderer.depth_target.view(),
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let Some(sidebar_x) = sidebar_x {
                if sidebar_x > 0 {
                    pass.set_scissor_rect(0, 0, sidebar_x, destination.height());
                    for (draw, buffer) in draws.iter().zip(&buffers) {
                        if let Some((buffer, count)) = buffer.as_ref() {
                            batch.draw_chrome(&mut pass, draw.texture, buffer, *count, false);
                        }
                    }
                }
                if sidebar_x < destination.width() {
                    pass.set_scissor_rect(
                        sidebar_x,
                        0,
                        destination.width() - sidebar_x,
                        destination.height(),
                    );
                    for (draw, buffer) in draws.iter().zip(&panel_buffers) {
                        if let Some((buffer, count)) = buffer.as_ref() {
                            batch.draw_chrome(&mut pass, draw.texture, buffer, *count, false);
                        }
                    }
                }
            } else {
                for (draw, buffer) in draws.iter().zip(&buffers) {
                    if let Some((buffer, count)) = buffer.as_ref() {
                        batch.draw_chrome(&mut pass, draw.texture, buffer, *count, false);
                    }
                }
            }
        }
        // The page's frame stays; the video area becomes the battlefield.
        let source = renderer.combat_light_renderer.composition_texture();
        let (width, height) = (destination.width(), destination.height());
        for hole in &holes {
            let x = hole.x.max(0) as u32;
            let y = hole.y.max(0) as u32;
            let w = (hole.w.max(0) as u32)
                .min(width.saturating_sub(x))
                .min(sidebar_x.unwrap_or(width).saturating_sub(x));
            let h = (hole.h.max(0) as u32).min(height.saturating_sub(y));
            if source.size() == destination.size() && w > 0 && h > 0 {
                encoder.copy_texture_to_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: source,
                        mip_level: 0,
                        origin: wgpu::Origin3d { x, y, z: 0 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::TexelCopyTextureInfo {
                        texture: destination,
                        mip_level: 0,
                        origin: wgpu::Origin3d { x, y, z: 0 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Shell sidebar over the menu battlefield"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &renderer.depth_target.view(),
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for (draw, buffer) in opaque_draws.iter().zip(&opaque_buffers) {
            if let Some((buffer, count)) = buffer.as_ref() {
                batch.draw_chrome(&mut pass, draw.texture, buffer, *count, false);
            }
        }
        for (draw, buffer) in text.iter().zip(&text_buffers) {
            let Some((buffer, count)) = buffer.as_ref() else {
                continue;
            };
            let Some(scissor) = draw.scissor.within(gpu.config().width, gpu.config().height) else {
                continue;
            };
            pass.set_scissor_rect(scissor.x, scissor.y, scissor.w, scissor.h);
            batch.draw_with_buffer_passthrough(
                &mut pass,
                renderer.bit_font.atlas(),
                buffer,
                *count,
            );
        }
        if let (Some((texture, _)), Some((buffer, count))) = (cursor, cursor_buffer.as_ref()) {
            batch.draw_with_buffer_passthrough(&mut pass, texture, buffer, *count);
        }
    } else {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Shell over the menu battlefield"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &renderer.depth_target.view(),
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if let Some(sidebar_x) = sidebar_x {
            if sidebar_x > 0 {
                pass.set_scissor_rect(0, 0, sidebar_x, destination.height());
                for (draw, buffer) in draws.iter().zip(&buffers) {
                    if let Some((buffer, count)) = buffer.as_ref() {
                        batch.draw_chrome(&mut pass, draw.texture, buffer, *count, false);
                    }
                }
            }
            if sidebar_x < destination.width() {
                pass.set_scissor_rect(
                    sidebar_x,
                    0,
                    destination.width() - sidebar_x,
                    destination.height(),
                );
                for (draw, buffer) in draws.iter().zip(&panel_buffers) {
                    if let Some((buffer, count)) = buffer.as_ref() {
                        batch.draw_chrome(&mut pass, draw.texture, buffer, *count, false);
                    }
                }
            }
            pass.set_scissor_rect(0, 0, destination.width(), destination.height());
        } else {
            for (draw, buffer) in draws.iter().zip(&buffers) {
                if let Some((buffer, count)) = buffer.as_ref() {
                    batch.draw_chrome(&mut pass, draw.texture, buffer, *count, false);
                }
            }
        }
        for (draw, buffer) in opaque_draws.iter().zip(&opaque_buffers) {
            if let Some((buffer, count)) = buffer.as_ref() {
                batch.draw_chrome(&mut pass, draw.texture, buffer, *count, false);
            }
        }
        for (draw, buffer) in text.iter().zip(&text_buffers) {
            let Some((buffer, count)) = buffer.as_ref() else {
                continue;
            };
            let Some(scissor) = draw.scissor.within(gpu.config().width, gpu.config().height) else {
                continue;
            };
            pass.set_scissor_rect(scissor.x, scissor.y, scissor.w, scissor.h);
            batch.draw_with_buffer_passthrough(
                &mut pass,
                renderer.bit_font.atlas(),
                buffer,
                *count,
            );
        }
        if let (Some((texture, _)), Some((buffer, count))) = (cursor, cursor_buffer.as_ref()) {
            batch.draw_with_buffer_passthrough(&mut pass, texture, buffer, *count);
        }
    }
}

#[cfg(all(test, tests_app_frontend))]
mod tests {
    use super::*;

    #[test]
    fn demo_world_copy_stops_at_the_sidebar_edge() {
        let page = |w, h| RectPx::new(0, 0, w, h);
        assert_eq!(
            demo_world_copy_rect((1024, 768), page(1024, 768), 807),
            [0, 0, 807, 768]
        );
        assert_eq!(
            demo_world_copy_rect((640, 480), page(640, 480), -8),
            [0, 0, 0, 480]
        );
        assert_eq!(
            demo_world_copy_rect((640, 480), page(640, 480), 900),
            [0, 0, 640, 480]
        );
    }

    #[test]
    fn a_tall_window_keeps_the_battle_inside_the_retail_page() {
        // 620x905: the 800x600 page scales to 620x465, centred; nothing of
        // the battle shows in the bars above and below it.
        let page = RectPx::new(0, 220, 620, 465);
        assert_eq!(
            demo_world_copy_rect((620, 905), page, 489),
            [0, 220, 489, 465]
        );
    }

    #[test]
    fn owner_draw_label_clip_matches_native_up_and_pressed_rects() {
        let button = RectPx::new(644, 199, 156, 42);
        assert_eq!(
            owner_draw_button_label_rect(button, false),
            RectPx::new(644, 200, 154, 41)
        );
        assert_eq!(
            owner_draw_button_label_rect(button, true),
            RectPx::new(646, 204, 152, 37)
        );
    }
}
