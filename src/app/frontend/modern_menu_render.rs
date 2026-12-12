//! VERA's Modern menus (`MenuStyle::Steel`, docs/menu-styles.md): the
//! battle inside the steel and red frame, its grid and digital bar alive,
//! and the page's buttons on the menu panel under the game logo, in the
//! Modern art (`render::modern_menu`) at the places
//! `ui::main_menu_shell::modern_panel_layout` gives them.
//!
//! Presentation only: the buttons, their hover, press, help and actions are
//! the page's own controller's; this paints what it reports.

use std::borrow::Cow;

use vera20k_gui::{Gui, NodeId, Prop, Value};

use crate::app::frontend::menu_page_render::FamilyFrame;
use crate::app::frontend::shell_pass::TexturedDraw;
use crate::app::frontend::state::FrontendState;
use crate::app::strings::Strings;
use crate::render::batch::{BatchTexture, SpriteInstance};
use crate::render::chrome_atlas::ChromeAtlasEntry;
use crate::render::modern_menu::{self, ButtonLook, ModernMenuArt};
use crate::render::radar_menu::{RadarMenuArt, RadarScene};
use crate::render::shell_paint::{PaintLabel, SHELL_TEXT_RGB_ENABLED};
use crate::ui::main_menu_shell::{MenuStyle, ModernPanelLayout, modern_panel_layout};
use crate::ui::shell::descriptor::DialogResourceId;
use crate::ui::shell::geom::{RectPx, ShellAlign};

/// How much of the Modern frame shows, 0 to 1, and when that was set.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FrameFade {
    level: f32,
    at_ms: u64,
}

impl FrameFade {
    /// The level a frame later, moving towards shown (`shown`) or hidden at
    /// an even pace, `fade_ms` from one to the other (`[Frame] Fade=`); a
    /// first look starts where it is wanted.
    fn step(last: Option<Self>, shown: bool, now_ms: u64, fade_ms: f32) -> Self {
        let target = if shown { 1.0 } else { 0.0 };
        let level = last.map_or(target, |last| {
            let step = now_ms.saturating_sub(last.at_ms) as f32 / fade_ms.max(1.0);
            if last.level < target {
                (last.level + step).min(target)
            } else {
                (last.level - step).max(target)
            }
        });
        Self {
            level,
            at_ms: now_ms,
        }
    }

    /// The frame's opacity, eased.
    pub(crate) fn alpha(self) -> f32 {
        self.level * self.level * (3.0 - 2.0 * self.level)
    }
}

/// Whether the page on screen is one the Modern panel shows (the main menu,
/// Single Player, Movies & Credits); the others keep their traditional
/// layout inside the frame.
pub(crate) fn panel_page(frontend: &crate::app::frontend::state::FrontendState) -> bool {
    super::modern_intro::active(frontend)
        || super::menu_page_render::FamilyPage::menu_page(frontend).is_some()
}

/// Keep the Modern art at the window's scale while the menus are in the
/// Modern style: once a frame, before any page paints.
pub(crate) fn ensure_art(
    frontend: &mut crate::app::frontend::state::FrontendState,
    renderer: &crate::app::renderer_state::RendererState,
    settings_dir: Option<&std::path::Path>,
    named_pack: &str,
    storage_root: Option<&std::path::Path>,
) {
    if !frontend.menu_style.modern_panel() {
        return;
    }
    // The style's folder under `menus/`: its own name, or the style of a
    // mod's or the player's own that starts from it (`MenuStylePack=`).
    let folder = if named_pack.is_empty() {
        frontend.menu_style.ini_value()
    } else {
        named_pack
    };
    // The style's own pictures (`render::menu_pack`): another style, mod or
    // settings folder builds the art again from its pictures.
    // A saved picture or `menu.ini` does the same about a second later.
    if crate::render::menu_pack::MenuPack::ensure(
        &mut frontend.menu_pack,
        folder,
        settings_dir,
        crate::app::match_runtime::frame_pacer::wall_clock_ms(),
    ) {
        frontend.modern_menu_art = None;
        frontend.radar_menu_art = None;
        frontend.menu_pack_notes.clear();
        // The pack's own layout over the built-in one, or the built-in one
        // again where it has none. What it could not use is logged; the rest
        // of the file holds.
        let own = frontend
            .menu_pack
            .as_ref()
            .and_then(crate::render::menu_pack::MenuPack::layout_file);
        let battle_before = crate::ui::main_menu_shell::StyleSpec::of(frontend.menu_style)
            .battle
            .clone();
        for problem in
            crate::ui::main_menu_shell::StyleSpec::set_own(frontend.menu_style, own.as_deref())
        {
            log::warn!("{folder} menu's menu.ini: {problem}");
            frontend.menu_pack_notes.push(format!("menu.ini {problem}"));
        }
        // A style that now asks for another battle gets it the next time
        // the main menu is at rest.
        if crate::ui::main_menu_shell::StyleSpec::of(frontend.menu_style).battle != battle_before {
            frontend.menu_demo.reconfigure();
        }
        // The style's own module (`frontend::menu_module`) goes with the
        // files it was loaded from, and what it moved with it.
        frontend.menu_module = None;
        frontend.menu_module_images.clear();
        if frontend.menu_edit.is_none() {
            crate::ui::main_menu_shell::StyleSpec::set_edit(None);
        }
        let module = frontend
            .menu_pack
            .as_ref()
            .and_then(|pack| Some((pack.module_file()?, pack.name().to_owned(), storage_root?)));
        if let Some((bytes, name, root)) = module {
            let spec = crate::ui::main_menu_shell::StyleSpec::of(frontend.menu_style);
            match super::menu_module::MenuModule::load(&bytes, root, &name, spec) {
                Ok(module) => frontend.menu_module = Some(module),
                Err(note) => {
                    log::warn!("{folder} menu's {note}");
                    frontend.menu_pack_notes.push(note);
                }
            }
        }
    }
    let (w, h) = crate::app::frontend::shell_layout::shell_screen_size(&renderer.gpu);
    let layout = crate::ui::main_menu_shell::modern_panel_layout(
        w as i32,
        h as i32,
        crate::ui::main_menu_shell::MAIN_MENU_BUTTONS,
        frontend.menu_style,
    );
    // The frame shows on the pages with the Modern panel and fades out over
    // a page in the traditional layout (Skirmish, Options, online), which
    // fills the window itself.
    let panel_page = panel_page(frontend);
    let now_ms = crate::app::match_runtime::frame_pacer::wall_clock_ms();
    frontend.modern_frame = Some(FrameFade::step(
        frontend.modern_frame,
        panel_page,
        now_ms,
        layout.spec.frame_fade_ms,
    ));
    if let Some(pack) = frontend
        .menu_pack
        .as_ref()
        .filter(|_| frontend.menu_style == MenuStyle::Radar && panel_page)
    {
        RadarMenuArt::ensure(
            &mut frontend.radar_menu_art,
            &renderer.gpu,
            &renderer.batch_renderer,
            pack,
            layout.spec,
            &mut frontend.menu_pack_notes,
        );
        if let Some(radar) = frontend.radar_menu_art.as_mut() {
            radar.turn(&renderer.gpu, now_ms, &layout.spec.radar);
        }
    }
    let frame = layout.frame_scale;
    glide_logo(frontend, renderer, panel_page);
    let Some(pack) = frontend.menu_pack.as_ref() else {
        return;
    };
    ModernMenuArt::ensure(
        &mut frontend.modern_menu_art,
        &renderer.gpu,
        &renderer.batch_renderer,
        modern_menu::ArtScale {
            frame,
            panel: layout.panel_scale,
            button: layout.button_scale,
            radar: 1.0,
            see_through: layout.spec.panel_see_through,
        },
        pack,
        layout.spec,
        &mut frontend.menu_pack_notes,
    );
    // The style's own module: its frame, then what it asked of the menu.
    // A fault switches it off; the menu says so and carries on.
    if !panel_page {
        return;
    }
    let page = super::menu_module::page_of(frontend);
    let Some(module) = frontend.menu_module.as_mut() else {
        return;
    };
    match module.frame(now_ms, &layout, page) {
        Ok(()) => {
            if frontend.menu_edit.is_none()
                && let Some(placement) = module.nodes.placement()
            {
                crate::ui::main_menu_shell::StyleSpec::set_edit(Some(placement));
            }
            // The pictures its nodes name, each read once from the folder
            // (again after any file of it is saved); one that is missing or
            // no PNG is a line at the top of the menu, for the style's maker.
            for name in module.nodes.pictures() {
                let known = frontend
                    .menu_module_images
                    .iter()
                    .any(|(known, _)| *known == name);
                if known || frontend.menu_module_images.len() >= MAX_MODULE_IMAGES {
                    continue;
                }
                let image = match pack.module_picture(&name) {
                    Ok(picture) => {
                        module.nodes.set_art_size(&name, picture.dimensions());
                        let texture = renderer
                            .batch_renderer
                            .create_updatable_texture(
                                renderer.gpu.device(),
                                renderer.gpu.queue(),
                                picture.as_raw(),
                                picture.width(),
                                picture.height(),
                                wgpu::FilterMode::Linear,
                            )
                            .1;
                        Some((texture, picture.dimensions()))
                    }
                    Err(note) => {
                        log::warn!("{folder} menu's {note}");
                        frontend.menu_pack_notes.push(note);
                        None
                    }
                };
                frontend.menu_module_images.push((name, image));
            }
        }
        Err(note) => {
            log::warn!("{folder} menu's {note}");
            frontend.menu_pack_notes.push(note);
            frontend.menu_module = None;
            if frontend.menu_edit.is_none() {
                crate::ui::main_menu_shell::StyleSpec::set_edit(None);
            }
        }
    }
}

/// The most pictures one module's nodes may name.
const MAX_MODULE_IMAGES: usize = 16;

/// The Modern page on screen and since when: a newly opened page's panel
/// slides in from the right, so moving between pages is a transition
/// rather than a cut.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PageEntry {
    page: super::menu_page_render::FamilyPage,
    since: crate::util::time::Instant,
}

/// How far the current page's panel has come in: 0 as it opens, 1 in place,
/// eased to settle gently.
pub(crate) fn entry_progress(
    frontend: &crate::app::frontend::state::FrontendState,
    now: crate::util::time::Instant,
) -> f32 {
    // How long a page's panel takes to come in (`[Panel] PageTime=`).
    let page_s = crate::ui::main_menu_shell::StyleSpec::of(frontend.menu_style).page_ms / 1000.0;
    frontend.modern_page.map_or(1.0, |entry| {
        let t =
            (now.saturating_duration_since(entry.since).as_secs_f32() / page_s.max(0.001)).min(1.0);
        1.0 - (1.0 - t).powi(3)
    })
}

/// How far the panel is in: in as the page opens, out again over the
/// page's teardown slide when one of its buttons leaves it.
fn panel_in(
    frontend: &crate::app::frontend::state::FrontendState,
    now: crate::util::time::Instant,
) -> f32 {
    let leaving =
        super::shell_transition::shell_exit_progress(&frontend.shell_exit).map_or(0.0, |t| t * t);
    entry_progress(frontend, now).min(1.0 - leaving)
}

/// Note the page on screen, restarting its entry when it changes. A page
/// without the panel ends the entry, so the next panel page slides in too.
fn track_page(
    frontend: &mut crate::app::frontend::state::FrontendState,
    page: Option<super::menu_page_render::FamilyPage>,
    now: crate::util::time::Instant,
) {
    match page {
        Some(page) if frontend.modern_page.is_some_and(|entry| entry.page == page) => {}
        Some(page) => frontend.modern_page = Some(PageEntry { page, since: now }),
        None => frontend.modern_page = None,
    }
}

/// Where the logo shows this frame, and when it was last moved there.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LogoGlide {
    rect: [f32; 4],
    at: crate::util::time::Instant,
}

impl LogoGlide {
    pub(crate) fn rect(&self) -> RectPx {
        let [x, y, w, h] = self.rect.map(f32::round);
        RectPx::new(x as i32, y as i32, w as i32, h as i32)
    }
}

/// Move the logo towards where this frame's page and reveal want it, so it
/// glides to each new place (the menu coming in or going, another page's
/// panel, a resized window) and never jumps. A page without the panel drops
/// it; back on one, it comes in from the middle of the window.
fn glide_logo(
    frontend: &mut crate::app::frontend::state::FrontendState,
    renderer: &crate::app::renderer_state::RendererState,
    panel_page: bool,
) {
    use super::menu_page_render::FamilyPage;
    // The style's own logo where its pack has one, else the built-in one.
    let native = frontend
        .modern_menu_art
        .as_ref()
        .and_then(|art| art.logo)
        .or_else(|| {
            frontend
                .main_menu_shell_chrome
                .as_ref()
                .and_then(|chrome| chrome.menu_demo_logo)
        })
        .map(|logo| logo.native_size());
    let page = if super::modern_intro::active(frontend) {
        Some(FamilyPage::MainMenu)
    } else {
        FamilyPage::menu_page(frontend)
    };
    track_page(
        frontend,
        page.filter(|_| panel_page),
        crate::util::time::Instant::now(),
    );
    let (Some(native), Some(page), true) = (native, page, panel_page) else {
        frontend.modern_logo = None;
        return;
    };
    // Modern lays its pages out its own way; the wide option is Classic's.
    let page_layout = page.layout(&renderer.gpu, frontend.menu_style, false);
    let layout = modern_panel_layout(
        page_layout.screen.w,
        page_layout.screen.h,
        page_layout.buttons.len(),
        frontend.menu_style,
    );
    let reveal = renderer.modern_reveal.unwrap_or(1.0);
    let Some(target) = logo_rect(&layout, native, reveal) else {
        frontend.modern_logo = None;
        return;
    };
    let now = crate::util::time::Instant::now();
    let as_f32 = |r: RectPx| [r.x as f32, r.y as f32, r.w as f32, r.h as f32];
    let goal = as_f32(target);
    let from = frontend.modern_logo.map_or_else(
        || logo_rect(&layout, native, 0.0).map_or(goal, as_f32),
        |glide| glide.rect,
    );
    let dt = frontend
        .modern_logo
        .map_or(0.0, |glide| {
            now.saturating_duration_since(glide.at).as_secs_f32()
        })
        .min(0.25);
    // The time constant of its approach (`[Logo] Glide=`).
    let settle = (layout.spec.logo_glide_ms / 1000.0).max(0.001);
    let k = 1.0 - (-dt / settle).exp();
    let mut rect = [0.0; 4];
    for i in 0..4 {
        let step = from[i] + (goal[i] - from[i]) * k;
        // Within half a pixel it has arrived.
        rect[i] = if (goal[i] - step).abs() < 0.5 {
            goal[i]
        } else {
            step
        };
    }
    frontend.modern_logo = Some(LogoGlide { rect, at: now });
}

/// One of the panel's buttons as its page reports it.
pub(crate) struct ModernButton {
    pub(crate) caption: String,
    pub(crate) look: ButtonLook,
}

/// The buttons `ids` of the page rooted at `root` in `gui`, in order: their
/// captions (upper case, as the panel shows them) and how each looks now.
pub(crate) fn page_buttons(
    strings: &Strings,
    gui: &Gui,
    root: NodeId,
    ids: &[u16],
    hovered: Option<NodeId>,
    pressed: Option<NodeId>,
) -> Vec<ModernButton> {
    ids.iter()
        .filter_map(|&id| gui.find_id(root, i32::from(id)))
        .map(|node| {
            let caption = match gui.get(node, Prop::Label).ok().flatten() {
                Some(Value::Text(key)) => strings.label(key, key),
                _ => match gui.get(node, Prop::Text).ok().flatten() {
                    Some(Value::Text(text)) => text.clone(),
                    _ => String::new(),
                },
            };
            let enabled = !matches!(
                gui.get(node, Prop::Enabled).ok().flatten(),
                Some(Value::Bool(false))
            );
            let look = if !enabled {
                ButtonLook::Disabled
            } else if pressed == Some(node) {
                ButtonLook::Pressed
            } else if hovered == Some(node) {
                ButtonLook::Hover
            } else {
                ButtonLook::Normal
            };
            ModernButton {
                caption: caption.to_uppercase(),
                look,
            }
        })
        .collect()
}

/// What the page shows besides its buttons.
pub(crate) struct ModernText {
    pub(crate) heading: String,
    pub(crate) status: String,
    pub(crate) version: String,
}

/// The Modern page: its art, back to front, and its text.
pub(crate) struct ModernPaint<'a> {
    pub(crate) draws: Vec<TexturedDraw<'a>>,
    pub(crate) labels: Vec<PaintLabel<'static>>,
}

/// The reveal's pace for what glides with it (the logo, the radar): the
/// reveal is eased to come in quickly (`ModernIntro::progress`); this goes
/// back to an even pace and eases at both ends.
fn glide(reveal: f32) -> f32 {
    let even = 1.0 - (1.0 - reveal.clamp(0.0, 1.0)).cbrt();
    even * even * (3.0 - 2.0 * even)
}

/// Where the Radar style's radar has its middle: the window's, under the
/// menu, which stands in the middle in that style.
pub(crate) fn radar_centre(layout: &ModernPanelLayout) -> [f32; 2] {
    [layout.screen.w as f32 / 2.0, layout.screen.h as f32 / 2.0]
}

/// The game logo where `reveal` has it: in the middle of the window at rest
/// (0), in the panel's logo slot with the menu in (1), gliding between. How
/// far down the window it rests is the style's (`[Logo] Rest=`): Radar's
/// rests on the radar's middle and rises into its slot over the centred
/// panel.
pub(crate) fn logo_rect(
    layout: &ModernPanelLayout,
    native: (i32, i32),
    reveal: f32,
) -> Option<RectPx> {
    if native.0 <= 0 || native.1 <= 0 || layout.screen.w <= 0 || layout.screen.h <= 0 {
        return None;
    }
    let aspect = native.1 as f32 / native.0 as f32;
    let (w, h) = (layout.screen.w as f32, layout.screen.h as f32);
    let rest_w = (w * 0.48).min(h * 0.34 / aspect);
    let rest_y = layout.spec.logo_rest;
    let rest = (
        (w - rest_w) / 2.0,
        h * rest_y - rest_w * aspect / 2.0,
        rest_w,
    );
    // In the slot: as wide as fits, centred over it, its top at the slot's
    // top (just under the frame). With no slot it shrinks away into the
    // panel's top.
    let menu = match layout.logo {
        Some(slot) => {
            let fit = (slot.w as f32).min(slot.h as f32 / aspect);
            (
                slot.x as f32 + (slot.w as f32 - fit) / 2.0,
                slot.y as f32,
                fit,
            )
        }
        None => (
            (layout.panel.x + layout.panel.w / 2) as f32,
            layout.panel.y as f32,
            0.0,
        ),
    };
    let glide = glide(reveal);
    let lerp = |a: f32, b: f32| a + (b - a) * glide;
    let width = lerp(rest.2, menu.2);
    let rect = RectPx::new(
        lerp(rest.0, menu.0).round() as i32,
        lerp(rest.1, menu.1).round() as i32,
        width.round() as i32,
        (width * aspect).round() as i32,
    );
    (rect.w > 0 && rect.h > 0).then_some(rect)
}

/// The strips a scan light's fall-off is drawn in.
const SCAN_STRIPS: usize = 10;

/// The frame's red grid comes alive: two lights run round it, lighting only
/// its lines (the grid mask, `ModernMenuArt::frame_grid`), evenly apart, as
/// many as the style says (`[ScanLights]`; Modern's two run opposite
/// each other, along the straight runs of the grid between its corners
/// (clockwise: the top left to right, the right side down, the bottom right
/// to left, the left side up), each fading in and out at the corners.
fn scan_lights(
    art: &ModernMenuArt,
    layout: &ModernPanelLayout,
    now_ms: u64,
) -> Vec<SpriteInstance> {
    let frame_art = &layout.spec.frame;
    let s = layout.screen;
    let fs = layout.frame_scale;
    let (inner, outer) = (frame_art.grid.0 * fs, frame_art.grid.1 * fs);
    let thick = outer - inner;
    // The straight runs: from past one corner piece to before the next.
    let [l, t, r, b] = frame_art.edges.map(|e| e * fs);
    let (w, h) = (s.w as f32, s.h as f32);
    let runs = [
        // (start, end, fixed coordinate, horizontal)
        (l, w - r, inner, true),
        (t, h - b, w - outer, false),
        (w - r, l, h - outer, true),
        (h - b, t, inner, false),
    ];
    let lengths: Vec<f32> = runs
        .iter()
        .map(|run| (run.1 - run.0).abs().max(0.0))
        .collect();
    let total: f32 = lengths.iter().sum();
    if total <= 1.0 || thick <= 0.0 {
        return Vec::new();
    }
    // Only the phase matters, so the wall clock serves.
    let lights = layout.spec.scan_lights;
    let phase = (now_ms as f64 / f64::from(lights.period_ms.max(1.0))).fract() as f32;
    let mut out = Vec::new();
    for light in 0..lights.count {
        let offset = light as f32 / lights.count as f32;
        let mut at = ((phase + offset) % 1.0) * total;
        for (run, length) in runs.iter().zip(&lengths) {
            if at > *length {
                at -= length;
                continue;
            }
            let (from, to, fixed, horizontal) = *run;
            let dir = if to >= from { 1.0 } else { -1.0 };
            let along = from + dir * at;
            let size = (if horizontal { w } else { h }) * lights.length;
            // Fade in and out over the run's ends.
            let edge = (at.min(length - at) / size.max(1.0)).clamp(0.0, 1.0);
            // The light: the grid lines under it lit, brightest at its
            // middle, in strips across its length.
            for i in 0..SCAN_STRIPS {
                let t0 = i as f32 / SCAN_STRIPS as f32;
                let t1 = (i + 1) as f32 / SCAN_STRIPS as f32;
                let mid = (t0 + t1) - 1.0;
                let glow = (1.0 - mid * mid).max(0.0) * edge;
                let (a0, a1) = (
                    along - size / 2.0 + t0 * size,
                    along - size / 2.0 + t1 * size,
                );
                let clip = if horizontal {
                    [a0, fixed, a1, fixed + thick]
                } else {
                    [fixed, a0, fixed + thick, a1]
                };
                crate::render::modern_menu::nine_slice_clipped(
                    art.frame_grid,
                    s,
                    clip,
                    lights.color,
                    glow,
                    &mut out,
                );
            }
            break;
        }
    }
    out
}

/// The digital bar by the frame's psi plate comes alive: a lit head runs
/// along its stripes, left to right, with a fading trail, like an activity
/// meter. The bar is in the frame's bottom-left corner, which keeps its
/// shape at the frame's scale.
fn bar_chase(art: &ModernMenuArt, layout: &ModernPanelLayout, now_ms: u64) -> Vec<SpriteInstance> {
    let fs = layout.frame_scale;
    let (bx, from_foot, bw, bh) = layout.spec.frame.bar;
    let (x, y) = (bx * fs, layout.screen.h as f32 - from_foot * fs);
    let (w, h) = (bw * fs, bh * fs);
    if w < 2.0 || h < 1.0 {
        return Vec::new();
    }
    // One run's time, the bar's segments and how many stay lit behind the
    // head (`[BarChase]`).
    let chase = layout.spec.bar_chase;
    let (segments, trail) = (chase.segments.max(1) as usize, chase.trail.max(0.5));
    let phase = (now_ms as f64 / f64::from(chase.period_ms.max(1.0))).fract() as f32;
    let head = phase * (segments as f32 + trail);
    let entry = art.bar_lit;
    (0..segments)
        .filter_map(|i| {
            let behind = head - i as f32;
            if !(0.0..trail).contains(&behind) {
                return None;
            }
            let glow = 1.0 - behind / trail;
            let (t0, t1) = (i as f32 / segments as f32, (i + 1) as f32 / segments as f32);
            Some(crate::render::shell_paint::quad(
                [x + t0 * w, y],
                [(t1 - t0) * w, h],
                (
                    [
                        entry.uv_origin[0] + t0 * entry.uv_size[0],
                        entry.uv_origin[1],
                    ],
                    [(t1 - t0) * entry.uv_size[0], entry.uv_size[1]],
                ),
                [1.0; 3],
                glow * glow,
                crate::render::shell_paint::MOVIE_DEPTH,
            ))
        })
        .collect()
}

fn shifted(rect: RectPx, dx: i32) -> RectPx {
    RectPx::new(rect.x + dx, rect.y, rect.w, rect.h)
}

/// How far Radar's panel has unfolded as it comes in: once the logo has
/// risen most of the way, its head fades in, then it opens downwards from under its heading to its full height,
/// each button fading in as the opening reaches it. Modern's panel is always
/// open (`open`).
struct RadarUnfold {
    /// The panel at its current height.
    panel: RectPx,
    alpha: f32,
    /// 0 closed (head and foot only) to 1 open.
    open: f32,
    /// Where the opening has reached, in screen rows.
    reached: f32,
}

impl RadarUnfold {
    fn open(layout: &ModernPanelLayout) -> Self {
        Self {
            panel: layout.panel,
            alpha: 1.0,
            open: 1.0,
            reached: f32::MAX,
        }
    }

    fn at(layout: &ModernPanelLayout, reveal: f32) -> Self {
        let ease = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        // At the logo's pace, so the panel comes in under the logo once it
        // has risen out of the way.
        let g = glide(reveal);
        let alpha = ease((g - 0.45) * 4.0);
        let open = ease((g - 0.55) / 0.45);
        let scale = layout.panel_scale;
        let panel_art = &layout.spec.panel_art;
        let (head, foot) = (panel_art.top * scale, panel_art.foot * scale);
        let full = layout.panel.h as f32;
        let height = (head + foot) + (full - head - foot).max(0.0) * open;
        let panel = RectPx::new(
            layout.panel.x,
            layout.panel.y,
            layout.panel.w,
            height.round() as i32,
        );
        Self {
            panel,
            alpha,
            open,
            reached: layout.panel.y as f32 + height - foot,
        }
    }

    /// A button's opacity: fading in as the opening passes it, whole once
    /// the opening reaches its foot.
    fn button_alpha(&self, rect: RectPx) -> f32 {
        let h = rect.h.max(1) as f32;
        ((self.reached - rect.y as f32) / h).clamp(0.0, 1.0) * self.alpha
    }
}

/// The Modern page at `reveal` (0: the logo alone over the battle, 1: the
/// menu in): the panel slides in from the right
/// and the logo shows where it has glided to (`LogoGlide`). The window frame
/// always shows. With the Radar style's `radar` scene, that fills the window
/// behind it all instead, with neither frame nor corner radar.
#[allow(clippy::too_many_arguments)]
pub(crate) fn modern_paint<'a>(
    art: &'a ModernMenuArt,
    radar: Option<RadarScene<'a>>,
    logo: Option<(&'a BatchTexture, ChromeAtlasEntry, RectPx)>,
    layout: &ModernPanelLayout,
    buttons: &[ModernButton],
    text: ModernText,
    reveal: f32,
    panel_in: f32,
    frame_alpha: f32,
) -> ModernPaint<'a> {
    // The panel follows the reveal and the page's own entry.
    let reveal = reveal.clamp(0.0, 1.0).min(panel_in.clamp(0.0, 1.0));
    let spec = layout.spec;
    let (framed, colors) = (spec.frame_shown, spec.text);
    // The panel slides in from past the window's right edge, or unfolds
    // where it stands (`RadarUnfold`), as the style says (`[Panel] Enter=`).
    let (dx, unfold) = if spec.panel_enter == crate::ui::main_menu_shell::PanelEnter::Slide {
        let slide = (1.0 - reveal) * (layout.screen.w - layout.panel.x).max(0) as f32;
        (slide.round() as i32, RadarUnfold::open(layout))
    } else {
        (0, RadarUnfold::at(layout, reveal))
    };
    let mut panel = Vec::new();
    if reveal > 0.0 {
        modern_menu::column_slice(
            art.panel,
            shifted(unfold.panel, dx),
            unfold.alpha,
            &mut panel,
        );
        for (rect, button) in layout.buttons.iter().zip(buttons) {
            let slice = art.buttons[button.look as usize];
            let alpha = unfold.button_alpha(*rect);
            modern_menu::row_slice(slice, shifted(*rect, dx), alpha, &mut panel);
        }
    }
    let mut frame = Vec::new();
    if framed {
        modern_menu::nine_slice(art.frame, layout.screen, frame_alpha, true, &mut frame);
    }
    frame.extend(
        bar_chase(
            art,
            layout,
            crate::app::match_runtime::frame_pacer::wall_clock_ms(),
        )
        .into_iter()
        .filter(|_| framed)
        .map(|light| SpriteInstance {
            alpha: light.alpha * frame_alpha,
            ..light
        }),
    );
    frame.extend(
        scan_lights(
            art,
            layout,
            crate::app::match_runtime::frame_pacer::wall_clock_ms(),
        )
        .into_iter()
        .filter(|_| framed)
        .map(|light| SpriteInstance {
            alpha: light.alpha * frame_alpha,
            ..light
        }),
    );

    let mut draws: Vec<TexturedDraw<'a>> = radar
        .into_iter()
        .flat_map(|scene| scene.layers)
        .map(|(texture, instances)| TexturedDraw { texture, instances })
        .collect();
    draws.push(TexturedDraw {
        texture: &art.texture,
        instances: panel,
    });
    if let Some((texture, entry, rect)) = logo {
        draws.push(TexturedDraw {
            texture,
            instances: modern_menu::sprite(entry, rect, 1.0).into_iter().collect(),
        });
    }
    draws.push(TexturedDraw {
        texture: &art.texture,
        instances: frame,
    });

    let centred = ShellAlign::H_CENTER | ShellAlign::V_CENTER;
    let label = |text: Cow<'static, str>, rect: RectPx, align, rgb| PaintLabel {
        text,
        rect,
        align,
        rgb,
        path_a_reveal: None,
    };
    let mut labels = Vec::new();
    // Text has no fade: on a fading panel or button it shows once that is
    // mostly in.
    if reveal > 0.0 && unfold.alpha >= 0.6 {
        labels.push(label(
            text.heading.to_uppercase().into(),
            shifted(layout.heading, dx),
            centred,
            colors.heading,
        ));
        for (rect, button) in layout.buttons.iter().zip(buttons) {
            if unfold.button_alpha(*rect) < 0.6 {
                continue;
            }
            let rgb = if button.look == ButtonLook::Disabled {
                colors.disabled
            } else {
                colors.caption
            };
            // Pressed, the caption sinks a pixel with the face.
            let sink = i32::from(button.look == ButtonLook::Pressed) * (rect.h / 24).max(1);
            let at = RectPx::new(rect.x + dx, rect.y + sink, rect.w, rect.h);
            labels.push(label(button.caption.clone().into(), at, centred, rgb));
        }
        labels.extend((unfold.open >= 1.0).then(|| {
            label(
                text.version.into(),
                shifted(layout.version, dx),
                ShellAlign::H_RIGHT | ShellAlign::V_CENTER,
                colors.heading,
            )
        }));
    }
    if reveal >= 1.0 && !text.status.is_empty() {
        labels.push(label(
            text.status.into(),
            layout.status,
            ShellAlign::V_CENTER,
            colors.status,
        ));
    }
    ModernPaint { draws, labels }
}

/// Turn a family page's `frame` (its buttons already on it) into the Modern
/// page: no retail panel or column, the Modern art over the battle (under
/// the page while the battle is on its way), and the page's buttons on the
/// panel with `title_key`'s heading, the status help and `version`. `reveal`
/// is the main menu's reveal; the other pages show at 1. Each page's panel
/// slides in as the page opens (`PageEntry`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn modern_frame<'a>(
    frame: &mut FamilyFrame<'a>,
    frontend: &'a FrontendState,
    strings: &Strings,
    dialog: DialogResourceId,
    title_key: &str,
    version: String,
    reveal: f32,
    demo: bool,
) {
    let screen = frame.layout.screen;
    let layout = modern_panel_layout(screen.w, screen.h, frame.ids.len(), frontend.menu_style);
    frame.backdrop = false;
    frame.retail_panel = false;
    frame.panel.title = None;
    frame.panel.column = None;
    frame.label_factor = Some(layout.text_factor());
    let status = frame
        .panel
        .status
        .take()
        .map(|label| label.text.into_owned())
        .unwrap_or_default();
    let buttons = frame
        .buttons
        .map(|(gui, root)| {
            page_buttons(
                strings,
                gui,
                root,
                &frame.ids,
                frontend.shell_controller.hovered_node_in(dialog),
                crate::ui::shell::page::held_in(gui, root),
            )
        })
        .unwrap_or_default();
    let text = ModernText {
        heading: strings.text(title_key),
        status,
        version,
    };
    let Some(art) = frontend.modern_menu_art.as_ref() else {
        return;
    };
    let logo = art
        .logo
        .map(|own| (&art.texture, own))
        .or_else(|| {
            frontend
                .main_menu_shell_chrome
                .as_ref()
                .and_then(|chrome| Some((&chrome.texture, chrome.menu_demo_logo?)))
        })
        .zip(frontend.modern_logo)
        .map(|((texture, entry), glide)| (texture, entry, glide.rect()));
    let radar = frontend
        .radar_menu_art
        .as_ref()
        .filter(|_| frontend.menu_style == MenuStyle::Radar)
        .map(|radar| {
            let pivot = radar_centre(&layout);
            radar.scene(
                layout.screen,
                pivot,
                crate::app::match_runtime::frame_pacer::wall_clock_ms(),
                &layout.spec.radar,
            )
        });
    let mut paint = modern_paint(
        art,
        radar,
        logo,
        &layout,
        &buttons,
        text,
        reveal,
        panel_in(frontend, crate::util::time::Instant::now()),
        frontend.modern_frame.map_or(1.0, FrameFade::alpha),
    );
    // The style's own module's nodes, over the panel: its texts, its
    // buttons in the style's button art, its pictures. They come and go
    // with the panel (its fade), and like the panel's their text shows once
    // they are mostly in.
    let fade = reveal
        .clamp(0.0, 1.0)
        .min(panel_in(frontend, crate::util::time::Instant::now()).clamp(0.0, 1.0));
    if let Some(module) = frontend.menu_module.as_ref().filter(|_| fade > 0.0) {
        use super::menu_module::Kind;
        let colors = layout.spec.text;
        let mut faces = Vec::new();
        for (node, rect) in module.nodes.placed(&layout) {
            // A text or caption lines up the way its node is held: at the
            // window's left, middle or right.
            let along = match node.hold % 3 {
                0 => ShellAlign::V_CENTER,
                1 => ShellAlign::H_CENTER | ShellAlign::V_CENTER,
                _ => ShellAlign::H_RIGHT | ShellAlign::V_CENTER,
            };
            match node.kind {
                Kind::Text => paint.labels.extend((fade >= 0.6).then(|| PaintLabel {
                    text: node.label.clone().into(),
                    rect,
                    align: along,
                    rgb: colors.caption,
                    path_a_reveal: None,
                })),
                Kind::Button => {
                    let look = module.nodes.look(node, rect);
                    modern_menu::row_slice(art.buttons[look as usize], rect, fade, &mut faces);
                    let rgb = if look == ButtonLook::Disabled {
                        colors.disabled
                    } else {
                        colors.caption
                    };
                    // Pressed, the caption sinks a pixel with the face, as
                    // the panel's buttons' do.
                    let sink = i32::from(look == ButtonLook::Pressed) * (rect.h / 24).max(1);
                    paint.labels.extend((fade >= 0.6).then(|| PaintLabel {
                        text: node.label.clone().into(),
                        rect: RectPx::new(rect.x, rect.y + sink, rect.w, rect.h),
                        align: ShellAlign::H_CENTER | ShellAlign::V_CENTER,
                        rgb,
                        path_a_reveal: None,
                    }));
                }
                Kind::Image => {
                    let picture = frontend
                        .menu_module_images
                        .iter()
                        .find(|(name, _)| *name == node.art)
                        .and_then(|(_, image)| image.as_ref());
                    if let Some((texture, _)) = picture {
                        paint.draws.push(TexturedDraw {
                            texture,
                            instances: vec![crate::render::shell_paint::quad(
                                [rect.x as f32, rect.y as f32],
                                [rect.w as f32, rect.h as f32],
                                ([0.0, 0.0], [1.0, 1.0]),
                                [1.0; 3],
                                fade,
                                crate::render::shell_paint::MOVIE_DEPTH,
                            )],
                        });
                    }
                }
            }
        }
        paint.draws.push(TexturedDraw {
            texture: &art.texture,
            instances: faces,
        });
    }
    frame.labels = paint.labels;
    frame
        .labels
        .extend(pack_note_label(&layout, &frontend.menu_pack_notes));
    let now_ms = crate::app::match_runtime::frame_pacer::wall_clock_ms();
    if let Some(text) = super::menu_edit::line(frontend, now_ms) {
        // Under the folder's mistakes, where there are any.
        let line = layout.status.h.max(1);
        let top = (layout.spec.frame.band * layout.frame_scale).round() as i32 + line * 2;
        frame.labels.push(PaintLabel {
            text: text.into(),
            rect: RectPx::new(
                layout.margin,
                top,
                (layout.screen.w - 2 * layout.margin).max(0),
                line,
            ),
            align: ShellAlign::V_CENTER,
            rgb: SHELL_TEXT_RGB_ENABLED,
            path_a_reveal: None,
        });
    }
    if reveal < 0.05 {
        frame.labels.push(hint_label(&layout));
    }
    if demo {
        frame.demo_alpha = Some(1.0);
        frame.over_battle = paint.draws;
    } else {
        frame.under = paint.draws;
    }
}

/// What the style's own folder got wrong, for its maker: the first mistake,
/// with how many more the log holds, in a line at the top left inside the
/// frame. None when all of it holds, which is every player's game.
fn pack_note_label(layout: &ModernPanelLayout, notes: &[String]) -> Option<PaintLabel<'static>> {
    let first = notes.first()?;
    let more = notes.len() - 1;
    let text = if more == 0 {
        crate::i18n::tr_fill("VERA:MenuPackProblem", &[("problem", first)])
    } else {
        crate::i18n::tr_fill(
            "VERA:MenuPackProblems",
            &[("problem", first), ("count", &more)],
        )
    };
    let line = layout.status.h.max(1);
    let inset = layout.margin;
    let top = (layout.spec.frame.band * layout.frame_scale).round() as i32 + line / 2;
    Some(PaintLabel {
        text: text.into(),
        rect: RectPx::new(inset, top, (layout.screen.w - 2 * inset).max(0), line),
        align: ShellAlign::V_CENTER,
        rgb: SHELL_TEXT_RGB_ENABLED,
        path_a_reveal: None,
    })
}

/// The hint under the logo while the menu is hidden, in the shell's yellow.
pub(crate) fn hint_label(layout: &ModernPanelLayout) -> PaintLabel<'static> {
    let line = (24.0 * layout.unit).round() as i32;
    let s = layout.screen;
    PaintLabel {
        text: crate::i18n::tr("VERA:ModernIntroHint").into(),
        rect: RectPx::new(s.x, s.y + s.h * 5 / 6, s.w, line),
        align: ShellAlign::H_CENTER,
        rgb: SHELL_TEXT_RGB_ENABLED,
        path_a_reveal: None,
    }
}

#[cfg(all(test, tests_app_frontend))]
mod tests {
    use super::*;
    use crate::ui::main_menu_shell::modern_panel_layout;

    #[test]
    fn the_logo_glides_from_the_middle_to_its_slot_over_the_panel() {
        let layout = modern_panel_layout(1280, 720, 7, MenuStyle::Steel);
        let rest = logo_rect(&layout, (400, 160), 0.0).unwrap();
        let shown = logo_rect(&layout, (400, 160), 1.0).unwrap();
        assert!((rest.x + rest.w / 2 - 640).abs() <= 1);
        let slot = layout.logo.unwrap();
        assert!(shown.x >= slot.x && shown.x + shown.w <= slot.x + slot.w);
        assert!(shown.y >= slot.y && shown.y + shown.h <= slot.y + slot.h + 1);
        // The quick reveal's first frames move the logo only a little.
        let early = logo_rect(&layout, (400, 160), 0.3).unwrap();
        assert!((early.x - rest.x).abs() < (shown.x - rest.x).abs() / 3);
    }

    #[test]
    fn the_radar_panel_unfolds_and_its_buttons_come_in_top_first() {
        let layout = modern_panel_layout(1280, 720, 7, MenuStyle::Radar);
        let shut = RadarUnfold::at(&layout, 0.0);
        assert_eq!(shut.alpha, 0.0);
        assert!(shut.panel.h < layout.panel.h / 2);
        // Part way open, the top button is in before the bottom one.
        let (first, last) = (layout.buttons[0], layout.buttons[6]);
        assert!((1..1000).any(|i| {
            let part = RadarUnfold::at(&layout, i as f32 / 1000.0);
            part.button_alpha(first) > 0.9 && part.button_alpha(last) < 0.1
        }));
        let open = RadarUnfold::at(&layout, 1.0);
        assert_eq!(open.panel, layout.panel);
        assert_eq!(open.button_alpha(last), 1.0);
    }

    #[test]
    fn the_radar_menu_stands_in_the_middle_under_the_logo() {
        let layout = modern_panel_layout(1280, 720, 7, MenuStyle::Radar);
        assert!((layout.panel.x + layout.panel.w / 2 - 640).abs() <= 1);
        let rest = logo_rect(&layout, (400, 160), 0.0).unwrap();
        assert!((rest.x + rest.w / 2 - 640).abs() <= 1);
        assert!((rest.y + rest.h / 2 - 360).abs() <= 1);
        // With the menu in, the logo stands centred above the panel.
        let shown = logo_rect(&layout, (400, 160), 1.0).unwrap();
        assert!((shown.x + shown.w / 2 - 640).abs() <= 1);
        assert!(shown.y + shown.h <= layout.panel.y);
    }
}
