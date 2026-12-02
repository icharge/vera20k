//! Initial main-menu shell render glue for dialog 0xE2.

use crate::util::time::{Duration, Instant};
use std::sync::Arc;

use anyhow::Result;

use crate::app::BUILD_STAMP;
use crate::app::frontend::menu_page_render::{
    FamilyFrame, FamilyPage, PanelState, encode_family_page, help_text, paint_shell_monitor,
    paint_shell_status_line,
};
use crate::app::frontend::shell_layout;
use crate::app::frontend::shell_pass::TexturedDraw;
use crate::app::frontend::shell_transition::{
    ColumnDraw, ExternalMenuWait, ShellFrameWave, external_menu_wait,
};
use crate::app::frontend::state::FrontendState;
use crate::app::frontend::state::ShellMessageBox;
use crate::app::input::ime::ImeState;
use crate::app::match_runtime::state::MatchState;
use crate::app::mods::Mods;
use crate::app::persistence::PersistenceState;
use crate::app::persistence::options_profile::RetailOptionsProfile;
use crate::app::process_assets::ProcessAssets;
use crate::app::renderer_state::RendererState;
use crate::app::state::PlatformState;
use crate::assets::asset_manager::AssetManager;
use crate::assets::bink_file::BinkHeader;
use crate::render::batch::SpriteInstance;
use crate::render::bink_movie::BinkMovieSurface;
use crate::render::gpu::GpuContext;
use crate::render::main_menu_shell_chrome::MainMenuShellChromeAtlas;
use crate::render::movie_backdrop::{MovieBackdrop, WidePage, beside_panel};
use crate::render::shell_paint::{
    self, CURSOR_DEPTH, MOVIE_DEPTH, PaintLabel, SHELL_TEXT_RGB_ENABLED,
};
use crate::render::shell_text_reveal::PathAReveal;
use crate::render::shell_ui_style_assets::{
    ShellUiAssetLocator, ShellUiAssetPair, ShellUiAssetResolver, mod_art_candidates,
};
use crate::ui::main_menu_shell::{MAIN_MENU_PAGE, MainMenuMovieBase, MainMenuShellLayout};
use crate::ui::shell::geom::RectPx;
use crate::ui::shell::geom::ShellAlign;
use crate::ui::shell::menu_page::MenuPageLayout;
use crate::ui::shell::static_reveal::Kind1RevealWindow;

/// Archive holding the Red Alert 2 menu loop used by the unchecked default.
///
/// `ra2ts_l.bik` exists under the same name in this archive and in `langmd.mix`
/// (Yuri's Revenge), whose copy normal priority resolves first. `ra2ts_s.bik`,
/// the 640-wide loop, ships only here, so both looks play it.
const RA2_MOVIE_ARCHIVE: &str = "language.mix";

/// VERA's Generals-inspired menu demo shows the battle in the movie's place:
/// the shell art keeps its frame, opaque and untinted, and the movie window
/// is the battle. Main Menu and Single Player show the game logo there;
/// family pages with a movie play the old RA2TS movie faintly over it.
pub(crate) const MENU_DEMO_MOVIE_ALPHA: f32 = 0.28;

fn main_menu_movie_visible(demo: bool, sliding: bool, backdrop: bool, loading: bool) -> bool {
    !demo && !sliding && !backdrop && !loading
}

fn menu_demo_logo_rect(window: RectPx, native: (i32, i32)) -> Option<RectPx> {
    if window.w <= 0 || window.h <= 0 || native.0 <= 0 || native.1 <= 0 {
        return None;
    }
    let width = (window.w.saturating_mul(2) / 3)
        .min((window.h.saturating_mul(2) / 5).saturating_mul(native.0) / native.1);
    let height = width.saturating_mul(native.1) / native.0;
    (width > 0 && height > 0).then(|| {
        RectPx::new(
            window.x + (window.w - width) / 2,
            window.y + window.h / 10,
            width,
            height,
        )
    })
}

pub(crate) fn menu_demo_logo_draw(
    chrome: &MainMenuShellChromeAtlas,
    window: RectPx,
) -> Option<TexturedDraw<'_>> {
    let logo = chrome.menu_demo_logo?;
    let rect = menu_demo_logo_rect(window, logo.native_size())?;
    Some(TexturedDraw {
        texture: &chrome.texture,
        instances: vec![menu_demo_logo_instance(logo, rect)],
    })
}

/// VERA's battle behind a fitted shell page (Skirmish, Options, the online
/// pages): a steel frame along all four edges of `window`, a mid-grey band
/// with a light outer edge and a dark inner line, the shades of the shell's
/// own metal, drawn from the shell atlas's white pixel. In the Modern style
/// (`modern` is its art and how much of its frame shows) the frame is
/// Modern's own, fading out over these pages.
pub(crate) fn window_frame<'a>(
    atlas: Option<&'a crate::render::skirmish_shell_chrome::SkirmishShellChromeAtlas>,
    modern: Option<(&'a crate::render::modern_menu::ModernMenuArt, f32)>,
    window: RectPx,
) -> Vec<TexturedDraw<'a>> {
    if let Some((art, alpha)) = modern {
        let mut instances = Vec::new();
        crate::render::modern_menu::nine_slice(art.frame, window, alpha, true, &mut instances);
        return vec![TexturedDraw {
            texture: &art.texture,
            instances,
        }];
    }
    let Some(atlas) = atlas else {
        return Vec::new();
    };
    let Some(white) = atlas.white_pixel else {
        return Vec::new();
    };
    if window.w <= 0 || window.h <= 0 {
        return Vec::new();
    }
    let scale = window.h as f32 / 600.0;
    let band = (8.0 * scale).round().max(4.0);
    let line = (1.5 * scale).round().max(1.0);
    let (x, y, w, h) = (
        window.x as f32,
        window.y as f32,
        window.w as f32,
        window.h as f32,
    );
    let solid = |pos: [f32; 2], size: [f32; 2], shade: f32| {
        shell_paint::quad(
            pos,
            size,
            (white.uv_origin, white.uv_size),
            [shade; 3],
            1.0,
            MOVIE_DEPTH,
        )
    };
    let ring = |inset: f32, thick: f32, shade: f32| {
        [
            solid([x + inset, y + inset], [w - 2.0 * inset, thick], shade),
            solid(
                [x + inset, y + h - inset - thick],
                [w - 2.0 * inset, thick],
                shade,
            ),
            solid([x + inset, y + inset], [thick, h - 2.0 * inset], shade),
            solid(
                [x + w - inset - thick, y + inset],
                [thick, h - 2.0 * inset],
                shade,
            ),
        ]
    };
    let mut instances = Vec::with_capacity(12);
    instances.extend(ring(0.0, band, 0.42));
    instances.extend(ring(0.0, line, 0.72));
    instances.extend(ring(band - line, line, 0.06));
    vec![TexturedDraw {
        texture: &atlas.texture,
        instances,
    }]
}

fn menu_demo_logo_instance(
    logo: crate::render::main_menu_shell_chrome::MainMenuShellChromeEntry,
    rect: RectPx,
) -> SpriteInstance {
    SpriteInstance {
        position: [rect.x as f32, rect.y as f32],
        size: [rect.w as f32, rect.h as f32],
        uv_origin: logo.uv_origin,
        uv_size: logo.uv_size,
        depth: MOVIE_DEPTH,
        tint: [1.0, 1.0, 1.0],
        alpha: 1.0,
        ..Default::default()
    }
}

pub(crate) enum MainMenuShellRenderResult {
    Rendered,
    Fallback,
}

/// Dialog whose child static `0x71A` owns the active RA2TS movie handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ra2tsDialogOwner {
    MainMenu0xE2,
    SinglePlayer0x100,
    MoviesAndCredits0x101,
}

/// Identity of the one RA2TS session installed for a movie-bearing dialog.
///
/// Owner and asset base change atomically because neither alone is sufficient
/// to make the decoder/texture reusable. VERA's Original YR Style option picks
/// which game's copy of the movie the session plays, so it is part of the
/// identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ra2tsMovieSessionIdentity {
    owner: Ra2tsDialogOwner,
    base: MainMenuMovieBase,
    yr_original_style: bool,
}

impl Ra2tsMovieSessionIdentity {
    const fn new(
        owner: Ra2tsDialogOwner,
        base: MainMenuMovieBase,
        yr_original_style: bool,
    ) -> Self {
        Self {
            owner,
            base,
            yr_original_style,
        }
    }

    pub(crate) const fn owner(self) -> Ra2tsDialogOwner {
        self.owner
    }

    pub(crate) const fn base(self) -> MainMenuMovieBase {
        self.base
    }
}

fn ra2ts_movie_session_is_reusable(
    movie_loaded: bool,
    active_identity: Option<Ra2tsMovieSessionIdentity>,
    requested_identity: Ra2tsMovieSessionIdentity,
) -> bool {
    movie_loaded && active_identity == Some(requested_identity)
}

/// Time between consecutive paints of a playing menu movie.
#[derive(Default)]
pub(crate) struct MenuMovieClock {
    last_paint: Option<Instant>,
}

impl MenuMovieClock {
    /// A focus or visibility change can pass without a single menu redraw.
    pub(crate) fn pause(&mut self) {
        self.last_paint = None;
    }

    fn elapsed(&mut self, now: Instant, playing: bool) -> Option<Duration> {
        if !playing {
            self.pause();
            return None;
        }
        self.last_paint.replace(now).map(|last| now - last)
    }
}

/// Drop the one active RA2TS decoder/texture and all of its cache identity.
///
/// This models destruction of the owning dialog's child static `0x71A`. The
/// next movie-bearing dialog reconstructs its own session lazily on first paint.
pub(crate) fn clear_ra2ts_movie_session(frontend: &mut FrontendState) {
    frontend.main_menu_movie = None;
    frontend.main_menu_movie_identity = None;
    frontend.main_menu_movie_clock.pause();
}

/// The slide a painted `0xE2` frame belongs to.
#[derive(Debug, Clone)]
enum MainMenuSlide {
    Steady,
    /// The first-paint slide-in.
    Entry(ShellFrameWave),
    /// The teardown slide-out (`0x00608070`).
    Exit(ShellFrameWave),
}

impl MainMenuSlide {
    /// The slide engine's column draws, which replace the buttons while it runs.
    fn column_draws(&self) -> Option<Vec<ColumnDraw>> {
        match self {
            MainMenuSlide::Steady => None,
            MainMenuSlide::Entry(wave) | MainMenuSlide::Exit(wave) => Some(wave.button_draws()),
        }
    }
}

pub(crate) fn main_menu_title_text(process_assets: &ProcessAssets) -> std::borrow::Cow<'_, str> {
    process_assets.csf_text(MAIN_MENU_PAGE.title_key).into()
}

/// What 0xE2 shows in place of its live controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MainMenuCover {
    /// Buttons, statics and the hover status line.
    Live,
    /// The empty shell backdrop: shuttered column, no statics, no movie.
    Backdrop,
    /// VERA: the backdrop of an external network launch that is joining its
    /// match (docs/spawn.md), with a connecting notice on the status line.
    /// gamemd has no such launch; buttons that could not be pressed made the
    /// wait look frozen.
    Joining,
}

impl MainMenuCover {
    fn new(modal: bool, external: Option<ExternalMenuWait>) -> Self {
        match external {
            _ if modal => Self::Backdrop,
            Some(ExternalMenuWait::Joining) => Self::Joining,
            Some(ExternalMenuWait::Reporting) => Self::Backdrop,
            None => Self::Live,
        }
    }

    fn of(frontend: &FrontendState) -> Self {
        Self::new(
            frontend
                .shell_message_box
                .as_ref()
                .is_some_and(|message_box| !message_box.keeps_page())
                || frontend.quit_cascade.is_some()
                || crate::app::frontend::shell_transition::update_check_holds_main_menu(frontend),
            external_menu_wait(frontend),
        )
    }
}

/// Path-A tint for a right-panel kind-1 static (heading `0x694`, status line
/// `0x695`): yellow text with a white highlight trail.
pub(crate) fn shell_reveal_path_a(window: Kind1RevealWindow) -> PathAReveal {
    PathAReveal {
        count: window.count,
        range: window.range,
        base_rgb: [255, 255, 0],
        highlight_rgb: [255, 255, 255],
    }
}

/// 0xE2's own statics. VERA difference: gamemd prints "<GUI:Version>
/// <VERSION.TXT>" on the version line, a fixed "1.001TUC" in every build;
/// this line names the VERA20K release instead, the version players report
/// and updates compare, on the status line's baseline rather than gamemd's
/// version-line top, so the two bottom texts line up. The teardown slide
/// leaves it blank.
fn version_labels(mods: &Mods, layout: &MainMenuShellLayout) -> Vec<PaintLabel<'static>> {
    let version_rect = RectPx {
        y: layout.tooltip_line.y,
        ..layout.version_line
    };
    let mut out = vec![PaintLabel {
        text: BUILD_STAMP.into(),
        rect: version_rect,
        align: ShellAlign::H_CENTER,
        rgb: SHELL_TEXT_RGB_ENABLED,
        path_a_reveal: None,
    }];
    // VERA: the mod in use (`app::mods`), on the same line, between the
    // status help and the right panel. Retail 640x480 has no room there.
    if let Some(active) = mods.active.as_ref() {
        // As far from the panel as the status help is from the strip's left.
        let gap = layout.tooltip_line.x - layout.lower_strip.x;
        let left = layout.tooltip_line.x + layout.tooltip_line.w;
        let width = layout.right_panel.top.x - gap - left;
        if width > 0 {
            out.push(PaintLabel {
                text: crate::i18n::tr_fill("VERA:MainMenuMod", &[("mod", &active.title)]).into(),
                rect: RectPx::new(left, version_rect.y, width, version_rect.h),
                align: ShellAlign::H_RIGHT,
                rgb: SHELL_TEXT_RGB_ENABLED,
                path_a_reveal: None,
            });
        }
    }
    out
}

/// The MNSCRN parent background of a right-panel shell at `screen_w` x
/// `screen_h` (`0x0060D20B`: MNSCRNL, MNSCRNS at 640 wide): behind the `0xE2`
/// movie and chrome, and in the RA2TS area of the menu pages while no movie
/// is drawn. The retail layout draws the canvas at the centred dialog origin;
/// a scaled page grows it with the page.
pub(crate) fn shell_parent_background_instances(
    atlas: &MainMenuShellChromeAtlas,
    screen_w: i32,
    screen_h: i32,
    scale: crate::ui::shell::geom::ShellScale,
) -> Vec<SpriteInstance> {
    let (entry, (x, y)) = match scale.is_unscaled() {
        true if screen_w == 640 => (
            atlas.parent_background_640_mnscrns,
            crate::ui::shell::geom::dialog_origin(screen_w, screen_h),
        ),
        true => (
            atlas.parent_background_large_mnscrnl,
            crate::ui::shell::geom::dialog_origin(screen_w, screen_h),
        ),
        false => (atlas.parent_background_large_mnscrnl, (0, 0)),
    };
    let mut out = Vec::new();
    if let Some(entry) = entry {
        let depth = shell_paint::PARENT_BACKGROUND_DEPTH;
        shell_paint::push_entry_scaled(&mut out, entry, x, y, scale, depth);
    }
    out
}

/// A family list box `window` over that parent background
/// ([`push_list_backing`]).
pub(crate) fn push_family_list_backing(
    out: &mut Vec<SpriteInstance>,
    atlas: &MainMenuShellChromeAtlas,
    (screen_w, screen_h): (i32, i32),
    scale: crate::ui::shell::geom::ShellScale,
    window: RectPx,
    bar: Option<RectPx>,
) {
    let backgrounds = match scale.is_unscaled() && screen_w == 640 {
        true => (
            atlas.parent_background_640_mnscrns,
            atlas.parent_background_640_mnscrns_list,
        ),
        false => (
            atlas.parent_background_large_mnscrnl,
            atlas.parent_background_large_mnscrnl_list,
        ),
    };
    push_list_backing(out, backgrounds, (screen_w, screen_h), scale, window, bar);
}

/// A list box `window` (`0x00619230`) over its dialog's background `plain`,
/// drawn from the dialog's origin: inside its inner frame ring `dark`, the
/// background one RGB565 unit darker (translucency 0), and, when the list
/// has a scrollbar `bar`, `plain` inside the bar. Both come from the texels
/// the background draws there.
pub(crate) fn push_list_backing(
    out: &mut Vec<SpriteInstance>,
    (plain, dark): (
        Option<crate::render::main_menu_shell_chrome::MainMenuShellChromeEntry>,
        Option<crate::render::main_menu_shell_chrome::MainMenuShellChromeEntry>,
    ),
    (screen_w, screen_h): (i32, i32),
    scale: crate::ui::shell::geom::ShellScale,
    window: RectPx,
    bar: Option<RectPx>,
) {
    // In front of the background (the pass depth-tests), the bar over the
    // interior, both behind the panel art.
    let back = shell_paint::PARENT_BACKGROUND_DEPTH;
    let mut push =
        |entry: Option<crate::render::main_menu_shell_chrome::MainMenuShellChromeEntry>,
         rect: RectPx,
         depth: f32| {
            let Some(entry) = entry else {
                return;
            };
            if scale.is_unscaled() {
                let origin = crate::ui::shell::geom::dialog_origin(screen_w, screen_h);
                shell_paint::push_entry_crop(out, entry, origin, rect, depth);
            } else {
                let (w, h) = entry.native_size();
                let area = scale.scale_rect(RectPx::new(0, 0, w, h));
                shell_paint::push_entry_window_crop(out, entry, area, rect, depth);
            }
        };
    let interior = RectPx::new(window.x + 1, window.y + 1, window.w - 1, window.h - 1);
    push(dark, interior, back - 0.00001);
    if let Some(bar) = bar {
        let track = vera20k_gui::shell::list::scrollbar_interior(bar);
        push(plain, track, back - 0.00002);
    }
}

/// The RA2TS movie filling `rect`, once its session is loaded. The movie
/// draws its own television frame, so in a rect wider than the movie's
/// shape (Battle TV's spread area) it
/// keeps that shape, centred, with the shell background spread around it
/// ([`spread_parent_background_instances`]).
pub(crate) fn movie_draw(
    main_menu_movie: &Option<BinkMovieSurface>,
    rect: RectPx,
) -> Option<TexturedDraw<'_>> {
    let movie = main_menu_movie.as_ref()?;
    let shape = crate::ui::main_menu_shell::RA2TS_BASE_MOVIE;
    let native_w = rect.h as f32 * shape.w as f32 / shape.h as f32;
    let instance = |position: [f32; 2], size: [f32; 2], uv: ([f32; 2], [f32; 2])| SpriteInstance {
        position,
        size,
        uv_origin: uv.0,
        uv_size: uv.1,
        depth: MOVIE_DEPTH,
        tint: [1.0, 1.0, 1.0],
        alpha: 1.0,
        ..Default::default()
    };
    let draw = if rect.w as f32 <= native_w * 1.02 {
        instance(
            [rect.x as f32, rect.y as f32],
            [rect.w as f32, rect.h as f32],
            ([0.0, 0.0], [1.0, 1.0]),
        )
    } else {
        instance(
            [
                rect.x as f32 + (rect.w as f32 - native_w) / 2.0,
                rect.y as f32,
            ],
            [native_w, rect.h as f32],
            ([0.0, 0.0], [1.0, 1.0]),
        )
    };
    Some(TexturedDraw {
        texture: movie.batch_texture(),
        instances: vec![draw],
    })
}

/// The share of the spread background's width at each side that keeps its
/// shape ([`shell_paint::spread_quads`]).
const SPREAD_FRAME_EDGE: f32 = 0.25;

/// VERA's Modern menus (`MenuStyle::BattleTv`): the RA2TS television in the
/// movie area, its frame and black border drawn from the movie, and its
/// picture replaced by the battle behind the menu seen through the opening
/// ([`crate::ui::main_menu_shell::opening_bands`]).
pub(crate) struct ModernTv<'a> {
    /// The television, drawn before the battle's copy.
    pub(crate) frame: Vec<TexturedDraw<'a>>,
    /// Where the battle shows.
    pub(crate) window: Vec<RectPx>,
    /// What lies over the battle, drawn after its copy.
    pub(crate) over_battle: Vec<TexturedDraw<'a>>,
}

/// The red of the RA2TS radar's lines.
const RADAR_RGB: [f32; 3] = [1.0, 0.18, 0.12];

/// [`ModernTv`] for a movie area `area`. With `battle` off (it is still on
/// its way) the opening is black instead: Modern never shows the movie's
/// picture while a battle can play.
pub(crate) fn modern_tv<'a>(
    movie: &'a Option<BinkMovieSurface>,
    atlas: Option<&'a crate::render::skirmish_shell_chrome::SkirmishShellChromeAtlas>,
    area: RectPx,
    picture: crate::ui::main_menu_shell::TvPicture,
    battle: bool,
) -> ModernTv<'a> {
    use crate::ui::main_menu_shell::{
        OPENING_CENTRE, RA2TS_BASE_MOVIE, TV_EDGE, TV_EDGE_V, TvPicture, opening_bands, tv_x,
    };
    // The television widened to the spread area: its rounded sides keep
    // their shape and its straight top and bottom run longer. An area
    // narrower than the television's own shape (a tall window, whose page
    // fills its height) keeps that shape instead, centred, rather than
    // squeezing it into an oval.
    let tv = area;
    let scale = crate::ui::main_menu_shell::tv_scale(tv);
    let native_w = (RA2TS_BASE_MOVIE.w as f32 * scale).round() as i32;
    let bands = opening_bands(tv, ((2.0 * scale).round() as i32).max(2));
    let mut out = ModernTv {
        frame: Vec::new(),
        window: Vec::new(),
        over_battle: Vec::new(),
    };
    if let Some(movie) = movie.as_ref() {
        // A tall television grows the same way down its height: its top
        // and bottom keep their shape and its straight sides run longer.
        let native_h = RA2TS_BASE_MOVIE.h as f32 * scale;
        let kept = (native_h * TV_EDGE_V).round() as i32;
        let rows: Vec<(RectPx, f32, f32)> = if tv.h as f32 > native_h + 1.0 {
            vec![
                (RectPx::new(tv.x, tv.y, tv.w, kept), 0.0, TV_EDGE_V),
                (
                    RectPx::new(tv.x, tv.y + kept, tv.w, tv.h - 2 * kept),
                    TV_EDGE_V,
                    1.0 - 2.0 * TV_EDGE_V,
                ),
                (
                    RectPx::new(tv.x, tv.y + tv.h - kept, tv.w, kept),
                    1.0 - TV_EDGE_V,
                    TV_EDGE_V,
                ),
            ]
        } else {
            vec![(tv, 0.0, 1.0)]
        };
        out.frame.push(TexturedDraw {
            texture: movie.batch_texture(),
            instances: rows
                .into_iter()
                .flat_map(|(rect, v, vh)| {
                    shell_paint::three_slice_quads(
                        rect,
                        native_w,
                        TV_EDGE,
                        ([0.0, v], [1.0, vh]),
                        [1.0; 3],
                        1.0,
                        MOVIE_DEPTH,
                    )
                })
                .collect(),
        });
    }
    let Some(atlas) = atlas else {
        return out;
    };
    let Some(white) = atlas.white_pixel else {
        return out;
    };
    let fill = |rect: RectPx, rgb: [f32; 3], alpha: f32, depth: f32| {
        shell_paint::quad(
            [rect.x as f32, rect.y as f32],
            [rect.w as f32, rect.h as f32],
            (white.uv_origin, white.uv_size),
            rgb,
            alpha,
            depth,
        )
    };
    let over = shell_paint::DIALOG_BACKGROUND_DEPTH;
    if !battle {
        out.frame.push(TexturedDraw {
            texture: &atlas.texture,
            instances: bands
                .iter()
                .map(|band| fill(*band, [0.0; 3], 1.0, MOVIE_DEPTH - 0.00001))
                .collect(),
        });
        return out;
    }
    let mut lines = Vec::new();
    if picture != TvPicture::Clear {
        // Faint scanlines, every third row of the window.
        let step = ((3.0 * scale).round() as i32).max(2);
        for band in &bands {
            let mut y = band.y + (step - band.y.rem_euclid(step)) % step;
            while y < band.y + band.h {
                lines.push(fill(
                    RectPx::new(band.x, y, band.w, 1),
                    [0.0; 3],
                    0.22,
                    over,
                ));
                y += step;
            }
        }
    }
    if picture == TvPicture::CrtGrid {
        // A light radar grid: the cross through the opening's centre and
        // four rings, as the RA2TS radar draws them.
        let cx = tv_x(OPENING_CENTRE.0, tv);
        let cy = crate::ui::main_menu_shell::tv_y(OPENING_CENTRE.1, tv);
        let inside = |x: f32, y: f32| {
            bands.iter().any(|b| {
                y >= b.y as f32
                    && y < (b.y + b.h) as f32
                    && x >= b.x as f32
                    && x < (b.x + b.w) as f32
            })
        };
        let thick = (2.0 * scale).round().max(1.0) as i32;
        for band in &bands {
            if (band.y as f32..(band.y + band.h) as f32).contains(&cy) {
                lines.push(fill(
                    RectPx::new(band.x, cy as i32, band.w, thick),
                    RADAR_RGB,
                    0.35,
                    over,
                ));
            }
            lines.push(fill(
                RectPx::new(cx as i32, band.y, thick, band.h),
                RADAR_RGB,
                0.35,
                over,
            ));
        }
        let reach = 256.0 * scale;
        for ring in 1..=4 {
            let r = reach * ring as f32 / 4.0 * if ring == 4 { 1.6 } else { 1.0 };
            let dots = ((std::f32::consts::TAU * r) / (4.0 * scale)).ceil() as usize;
            for i in 0..dots {
                let a = i as f32 / dots as f32 * std::f32::consts::TAU;
                let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
                if inside(x, y) {
                    lines.push(fill(
                        RectPx::new(x as i32, y as i32, thick, thick),
                        RADAR_RGB,
                        0.40,
                        over,
                    ));
                }
            }
        }
    }
    out.window = bands;
    out.over_battle.push(TexturedDraw {
        texture: &atlas.texture,
        instances: lines,
    });
    out
}

/// [`shell_parent_background_instances`] for Battle TV's spread
/// page (`MenuStyle::BattleTv`): the canvas's movie-frame columns, left
/// of the right panel, spread from the window's left edge to `movie`'s
/// right, the frame's rounded corners kept and its straight top and bottom
/// run on ([`shell_paint::spread_quads`]); the rest at its scaled place.
pub(crate) fn spread_parent_background_instances(
    atlas: &MainMenuShellChromeAtlas,
    scale: crate::ui::shell::geom::ShellScale,
    movie: RectPx,
) -> Vec<SpriteInstance> {
    let Some(entry) = atlas.parent_background_large_mnscrnl else {
        return Vec::new();
    };
    let dialog = scale.dialog_rect();
    let frame_right = movie.x + movie.w;
    let share = ((frame_right - dialog.x) as f32 / dialog.w.max(1) as f32).clamp(0.0, 1.0);
    let depth = shell_paint::PARENT_BACKGROUND_DEPTH;
    let [u, v] = entry.uv_origin;
    let [uw, vh] = entry.uv_size;
    let frame = RectPx::new(0, dialog.y, frame_right.max(0), dialog.h);
    let mut out = shell_paint::spread_quads(
        frame,
        frame_right - dialog.x,
        SPREAD_FRAME_EDGE,
        ([u, v], [uw * share, vh]),
        [1.0; 3],
        1.0,
        depth,
    );
    out.push(shell_paint::quad(
        [frame_right as f32, dialog.y as f32],
        [(dialog.x + dialog.w - frame_right) as f32, dialog.h as f32],
        ([u + uw * share, v], [uw * (1.0 - share), vh]),
        [1.0; 3],
        1.0,
        depth,
    ));
    out
}

pub(crate) fn demo_movie_draw(
    main_menu_movie: &Option<BinkMovieSurface>,
    window: RectPx,
) -> Option<TexturedDraw<'_>> {
    let mut draw = movie_draw(main_menu_movie, window)?;
    for instance in &mut draw.instances {
        instance.alpha *= MENU_DEMO_MOVIE_ALPHA;
    }
    Some(draw)
}

/// The player's own background for wide `page`, once the menus' art is
/// loaded.
fn wide_picture<'a>(
    renderer: &RendererState,
    frontend: &'a FrontendState,
    page: WidePage,
) -> Option<&'a MovieBackdrop> {
    let atlas = frontend.skirmish_shell_chrome.as_ref()?;
    let pictures = &atlas.wide_pictures;
    pictures.get(&renderer.gpu, &renderer.batch_renderer, page)
}

/// Keep the movie's blurred copy while a wide page has no picture to draw.
pub(super) fn sync_wide_backdrop(
    renderer: &RendererState,
    frontend: &mut FrontendState,
    layout: &MenuPageLayout,
    page: WidePage,
) {
    let blurred = layout.is_wide() && wide_picture(renderer, frontend, page).is_none();
    if let Some(movie) = frontend.main_menu_movie.as_mut() {
        movie.show_backdrop(&renderer.gpu, &renderer.batch_renderer, blurred);
    }
}

/// VERA: what a wide movie page draws behind its movie, also while a slide
/// hides that ([`FamilyFrame::wide`]), down to the movie's bottom edge,
/// which the lower strip covers: the player's picture centred on the movie
/// ([`MovieBackdrop::around_movie`]), or the movie's blurred copy left of
/// the panel. None on a page that is not wide.
pub(super) fn wide_backdrop_draws<'a>(
    renderer: &RendererState,
    frontend: &'a FrontendState,
    layout: &MenuPageLayout,
    page: WidePage,
) -> Option<Vec<TexturedDraw<'a>>> {
    if !layout.is_wide() {
        return None;
    }
    let depth = shell_paint::WIDE_BACKDROP_DEPTH;
    let blurred = || {
        let beside_panel = RectPx {
            x: 0,
            w: layout.right_panel.top.x,
            ..layout.movie
        };
        let backdrop = frontend.main_menu_movie.as_ref()?.backdrop()?;
        Some((backdrop, vec![backdrop.instance(beside_panel, depth)]))
    };
    let shown = wide_picture(renderer, frontend, page)
        .map(|picture| {
            let quads = picture.around_movie(layout.screen, layout.movie, depth);
            (picture, quads)
        })
        .or_else(blurred);
    let draw = shown.map(|(backdrop, instances)| TexturedDraw {
        texture: backdrop.batch_texture(),
        instances,
    });
    Some(draw.into_iter().collect())
}

/// VERA: what a wide page without the movie draws in place of the parent
/// background, as wide Options does: the player's picture beside the panel
/// ([`beside_panel`]), or a blurred background over the window: Campaign's
/// and the online pages' own, or the shell's. None on a page that is not
/// wide.
pub(super) fn wide_still_draws<'a>(
    renderer: &RendererState,
    frontend: &'a FrontendState,
    layout: &MenuPageLayout,
    page: WidePage,
) -> Option<Vec<TexturedDraw<'a>>> {
    if !layout.is_wide() {
        return None;
    }
    let blurred = || {
        let campaign = || frontend.campaign_art.as_ref()?.wide_background.as_ref();
        let online = |dialog| {
            let art = crate::app::shell_wol::leaf::art(&frontend.wol_art, dialog)?;
            art.wide_background.as_ref()
        };
        let own = match page {
            WidePage::Campaign | WidePage::CampaignRa2 => campaign(),
            WidePage::OnlineLogin => online(crate::ui::wol_login::DIALOG),
            WidePage::OnlineLobby => online(crate::ui::wol_lobby::DIALOG),
            WidePage::OnlineOptions => online(crate::ui::wol_options::DIALOG),
            WidePage::OnlineQuickMatch => online(crate::ui::wol_quick_match::DIALOG),
            _ => None,
        };
        let atlas = frontend.skirmish_shell_chrome.as_ref()?;
        let background = own.or(atlas.wide_shell_background.as_ref())?;
        Some((background, layout.screen))
    };
    let area = beside_panel(layout.right_panel.top.x, layout.scale);
    let draw = wide_picture(renderer, frontend, page)
        .map(|picture| (picture, area))
        .or_else(blurred)
        .map(|(background, area)| TexturedDraw {
            texture: background.batch_texture(),
            instances: vec![background.instance(area, shell_paint::WIDE_BACKDROP_DEPTH)],
        });
    Some(draw.into_iter().collect())
}

/// VERA: the player's own picture for a wide `page`, RA2 mode's Campaign or
/// a campaign score, in place of the dialog's background at `background`: as
/// tall, and centred on it, so that what it shows of the page's opaque art
/// lies under that in every window. None without that picture.
pub(super) fn wide_aligned_draws<'a>(
    renderer: &RendererState,
    frontend: &'a FrontendState,
    layout: &MenuPageLayout,
    background: RectPx,
    page: WidePage,
) -> Option<Vec<TexturedDraw<'a>>> {
    let pictures = &frontend.skirmish_shell_chrome.as_ref()?.wide_pictures;
    let (gpu, batch) = (&renderer.gpu, &renderer.batch_renderer);
    let picture = pictures.own(gpu, batch, page)?;
    let depth = shell_paint::WIDE_BACKDROP_DEPTH;
    Some(vec![TexturedDraw {
        texture: picture.batch_texture(),
        instances: picture.around_movie(layout.screen, background, depth),
    }])
}

/// VERA: the first of the player's own pictures for a wide score `0x108`,
/// beside the panel. None without one: the side's art shows instead, with
/// [`wide_blurred_draws`] at its sides.
pub(super) fn wide_score_draws<'a>(
    renderer: &RendererState,
    frontend: &'a FrontendState,
    layout: &MenuPageLayout,
    pages: &[WidePage],
) -> Option<Vec<TexturedDraw<'a>>> {
    let pictures = &frontend.skirmish_shell_chrome.as_ref()?.wide_pictures;
    let (gpu, batch) = (&renderer.gpu, &renderer.batch_renderer);
    let picture = pages
        .iter()
        .find_map(|&page| pictures.own(gpu, batch, page))?;
    let area = beside_panel(layout.right_panel.top.x, layout.scale);
    Some(vec![TexturedDraw {
        texture: picture.batch_texture(),
        instances: vec![picture.instance(area, shell_paint::WIDE_BACKDROP_DEPTH)],
    }])
}

/// VERA: `background`, a page's own art blurred, over a wide page's window.
pub(super) fn wide_blurred_draws<'a>(
    layout: &MenuPageLayout,
    background: Option<&'a MovieBackdrop>,
) -> Vec<TexturedDraw<'a>> {
    let draw = background.map(|background| TexturedDraw {
        texture: background.batch_texture(),
        instances: vec![background.instance(layout.screen, shell_paint::WIDE_BACKDROP_DEPTH)],
    });
    draw.into_iter().collect()
}

/// VERA: the darker ground of a family list box `window` over
/// [`wide_still_draws`], inside its frame ring as
/// [`push_family_list_backing`] has it on the 4:3 page.
pub(super) fn wide_list_backing(
    frontend: &FrontendState,
    window: RectPx,
) -> Option<TexturedDraw<'_>> {
    wide_grounds(frontend, &[window])
}

/// [`wide_list_backing`] behind each of `windows`.
pub(super) fn wide_grounds<'a>(
    frontend: &'a FrontendState,
    windows: &[RectPx],
) -> Option<TexturedDraw<'a>> {
    let atlas = frontend.skirmish_shell_chrome.as_ref()?;
    let pixel = atlas.white_pixel?;
    let depth = shell_paint::PARENT_BACKGROUND_DEPTH;
    let shade = |&window: &RectPx| shell_paint::wide_list_shade(pixel, window, depth);
    Some(TexturedDraw {
        texture: &atlas.texture,
        instances: windows.iter().map(shade).collect(),
    })
}

/// VERA: score `0x108`'s shaded `rect` over the player's picture, as dark as
/// the proc leaves the side's art (`0x00621B80`, colour 0, weight `0x9F`).
pub(super) fn wide_score_ground(
    frontend: &FrontendState,
    rect: RectPx,
    depth: f32,
) -> Option<TexturedDraw<'_>> {
    let atlas = frontend.skirmish_shell_chrome.as_ref()?;
    let shade = shell_paint::wide_shade(atlas.white_pixel?, rect, 159.0 / 255.0, depth);
    Some(TexturedDraw {
        texture: &atlas.texture,
        instances: vec![shade],
    })
}

pub(crate) fn ensure_movie_for_current_layout(
    renderer: &RendererState,
    frontend: &mut FrontendState,
    process_assets: &ProcessAssets,
    options_profile: &RetailOptionsProfile,
    requested_owner: Ra2tsDialogOwner,
) -> Result<()> {
    let layout = shell_layout::main_menu_layout(
        &renderer.gpu,
        frontend.menu_style,
        options_profile.wide_menus(),
    );
    let yr_original_style = options_profile.plays_yr_original_style();
    let requested_identity =
        Ra2tsMovieSessionIdentity::new(requested_owner, layout.movie_base, yr_original_style);
    if ra2ts_movie_session_is_reusable(
        frontend.main_menu_movie.is_some(),
        frontend.main_menu_movie_identity,
        requested_identity,
    ) {
        return Ok(());
    }
    clear_ra2ts_movie_session(frontend);

    let Some(assets) = process_assets.manager() else {
        frontend
            .main_menu_shell_error
            .get_or_insert_with(|| crate::i18n::tr("VERA:GameArchivesUnavailable"));
        return Ok(());
    };
    let load_movie = |bytes: &[u8], source: &str| {
        BinkMovieSurface::from_bytes(
            &renderer.gpu,
            &renderer.batch_renderer,
            Arc::<[u8]>::from(bytes),
            source.to_string(),
            true,
            wgpu::FilterMode::Nearest,
        )
    };
    let max_dimension = renderer.gpu.device.limits().max_texture_dimension_2d;
    let mod_movie = mod_menu_movie_candidates(assets, layout.movie_base, max_dimension).find_map(
        |(asset_name, bytes, source)| match load_movie(bytes, source) {
            Ok(movie) => Some((asset_name, movie)),
            Err(err) => {
                log::warn!("Skipping mod menu movie {asset_name} from {source}: {err:#}");
                None
            }
        },
    );
    let (asset_name, movie) = if let Some(movie) = mod_movie {
        movie
    } else {
        let asset_name = layout.movie_base.asset_name();
        let Some((bytes, source)) = menu_movie_bytes(assets, asset_name, yr_original_style) else {
            log::warn!("Missing main-menu movie asset {asset_name}");
            frontend.main_menu_shell_error = Some(crate::i18n::tr_fill(
                "VERA:MenuMovieMissing",
                &[("movie", &asset_name)],
            ));
            return Ok(());
        };
        match load_movie(bytes, source) {
            Ok(movie) => (asset_name, movie),
            Err(err) => {
                log::warn!("Failed to load main-menu movie {asset_name} from {source}: {err:#}");
                frontend.main_menu_shell_error = Some(crate::i18n::tr_fill(
                    "VERA:MenuMovieUnreadable",
                    &[
                        ("movie", &asset_name),
                        ("source", &source),
                        ("error", &format!("{err:#}")),
                    ],
                ));
                return Ok(());
            }
        }
    };
    log::info!(
        "Loaded {asset_name} for main menu from {}",
        movie.source_archive()
    );
    frontend.main_menu_movie = Some(movie);
    frontend.main_menu_movie_identity = Some(requested_identity);
    Ok(())
}

/// The active mod can supply art for either native movie slot. A launcher can
/// ship a short, wide status card under the same name, so look for a clip that
/// fits the menu's picture area. Within each slot, keep the mod's search order.
fn mod_menu_movie_candidates(
    assets: &AssetManager,
    preferred: MainMenuMovieBase,
    max_dimension: u32,
) -> impl Iterator<Item = (&'static str, &[u8], &str)> {
    let alternative = match preferred {
        MainMenuMovieBase::Ra2tsS => MainMenuMovieBase::Ra2tsL,
        MainMenuMovieBase::Ra2tsL => MainMenuMovieBase::Ra2tsS,
    };
    [preferred, alternative].into_iter().flat_map(move |base| {
        let name = base.asset_name();
        mod_art_candidates(assets, name)
            .filter(move |asset| {
                BinkHeader::probe(asset.bytes).is_ok_and(|header| {
                    header.width.max(header.height) <= max_dimension
                        && header.width <= header.height * 2
                        && header.height <= header.width * 2
                })
            })
            .map(move |asset| (name, asset.bytes, asset.source))
    })
}

/// Step the shared menu loop once for this paint.
pub(super) fn step_ra2ts_movie(
    platform: &PlatformState,
    gpu: &GpuContext,
    frontend: &mut FrontendState,
    shown: bool,
) -> bool {
    let playing = shown && platform.movie_activity(None).runs();
    let elapsed = frontend
        .main_menu_movie_clock
        .elapsed(Instant::now(), playing);
    let Some(movie) = frontend.main_menu_movie.as_mut() else {
        return true;
    };
    let Some(elapsed) = elapsed else {
        // The next interval starts at the frame that remained on screen.
        movie.resume_clock();
        return true;
    };
    if let Err(err) = movie.step(gpu, elapsed.as_secs_f64()) {
        log::warn!("Failed to step RA2TS menu movie: {err:#}");
        frontend.main_menu_shell_error = Some(crate::i18n::tr_fill(
            "VERA:MenuMovieFailed",
            &[("error", &format!("{err:#}"))],
        ));
        return false;
    }
    true
}

/// The menu movie's bytes and the archive they came from.
///
/// Native YR 1.11 gamemd.exe, GZF 2026-10-15, VA 0x00531cc0
/// (MainMenuDialog0xE2__Run), selects Ra2ts_s at width 640 and Ra2ts_l
/// otherwise, then gives that name to the movie control. Resolve through the
/// shared first-match asset lookup, preserving loose-file and archive priority.
/// VERA's Original YR Style option uses the ordinary first-match
/// lookup. The unchecked default requires the named member from
/// [`RA2_MOVIE_ARCHIVE`]; a missing RA2 copy is reported instead of silently
/// resolving the YR member with the same name.
fn menu_movie_bytes<'a>(
    assets: &'a AssetManager,
    asset_name: &str,
    yr_original_style: bool,
) -> Option<(&'a [u8], &'a str)> {
    let resolver = ShellUiAssetResolver::new(assets, yr_original_style);
    resolver
        .resolve(ShellUiAssetPair::new(
            ShellUiAssetLocator::archive(asset_name, RA2_MOVIE_ARCHIVE),
            ShellUiAssetLocator::active(asset_name),
        ))
        .map(|asset| (asset.bytes, asset.source))
        .map_err(|err| {
            log::warn!("Could not resolve {asset_name} for the selected shell style: {err:#}")
        })
        .ok()
}

/// Paint 0xE2, sliding in, sliding out or steady.
pub(crate) fn render_main_menu_shell(
    platform: &mut PlatformState,
    renderer: &RendererState,
    frontend: &mut FrontendState,
    match_state: &mut MatchState,
    process_assets: &ProcessAssets,
    persistence: &PersistenceState,
    encoder: &mut wgpu::CommandEncoder,
    destination: &wgpu::Texture,
) -> Result<MainMenuShellRenderResult> {
    let slide = match crate::app::frontend::shell_transition::shell_exit_wave(
        &frontend.shell_exit,
        crate::app::frontend::shell_transition::ShellSlideKind::MainMenu,
    ) {
        Some(wave) => MainMenuSlide::Exit(wave.clone()),
        None => frontend
            .shell_first_paint_slide
            .clone()
            .map_or(MainMenuSlide::Steady, MainMenuSlide::Entry),
    };
    // Either slide leaves the heading blank.
    let title_window = if matches!(slide, MainMenuSlide::Steady) {
        frontend.shell_page_title.paint(Instant::now())
    } else {
        None
    };
    Ok(
        if render_main_menu(
            platform,
            renderer,
            frontend,
            match_state,
            process_assets,
            persistence,
            encoder,
            destination,
            title_window,
            slide,
        )? {
            MainMenuShellRenderResult::Rendered
        } else {
            MainMenuShellRenderResult::Fallback
        },
    )
}

/// 0xE2 on the family shell over its MNSCRN parent background and RA2TS
/// movie; false when its art is missing.
fn render_main_menu(
    platform: &mut PlatformState,
    renderer: &RendererState,
    frontend: &mut FrontendState,
    match_state: &mut MatchState,
    process_assets: &ProcessAssets,
    persistence: &PersistenceState,
    encoder: &mut wgpu::CommandEncoder,
    destination: &wgpu::Texture,
    title_window: Option<Kind1RevealWindow>,
    slide: MainMenuSlide,
) -> Result<bool> {
    // States 6 and 7 (Exit confirmation, then the quit) run after 0xE2 is
    // destroyed: the confirmation shows over the empty shell backdrop
    // (`0x0052FEC0`). Retail leaves the destroyed box's last image on screen
    // through the quit fade (nothing repaints after OK); here the backdrop
    // shows alone (evidence note residual).
    sync_shell_menu_settings(renderer, &mut frontend.shell_message_box);
    let cover = MainMenuCover::of(frontend);
    let backdrop = cover != MainMenuCover::Live;
    // VERA's demo battlefield sits behind a translucent RA2TS movie. Classic
    // widescreen and Modern show the battle without the movie, and show no
    // movie either while their battle is on its way (`MenuStyle`).
    let demo = frontend.menu_demo.is_running();
    let style = frontend.menu_style;
    let battle_style = style.plays_battle();
    let modern = style == crate::ui::main_menu_shell::MenuStyle::BattleTv;
    let intro = style.modern_panel();
    // Radar draws its own radar where the movie would be.
    let radar = style == crate::ui::main_menu_shell::MenuStyle::Radar;
    let awaiting_battle = battle_style && !demo && frontend.menu_demo.coming();
    if !backdrop && !frontend.menu_demo.is_loading() && !radar {
        ensure_movie_for_current_layout(
            renderer,
            frontend,
            process_assets,
            &persistence.options_profile,
            Ra2tsDialogOwner::MainMenu0xE2,
        )?;
    }
    if frontend.main_menu_shell_error.is_some()
        || !super::menu_page_render::family_art_ready(
            renderer,
            frontend,
            process_assets,
            &persistence.options_profile,
        )
    {
        // Reading the demo mission behind the menu must not turn a transient
        // missing atlas into a permanent menu error.
        if !frontend.menu_demo.is_loading() {
            frontend
                .main_menu_shell_error
                .get_or_insert_with(|| crate::i18n::tr("VERA:MenuArtworkUnavailable"));
        }
        return Ok(false);
    }

    // While either slide runs the RA2TS static shows no movie and gets no
    // timer (`0x006071E0`; the teardown also stops it with 0x4E2), so the
    // parent background shows and the movie clock starts after the slide.
    let sliding = !matches!(slide, MainMenuSlide::Steady);
    let leaving = matches!(slide, MainMenuSlide::Exit(_));
    // Modern's television is the movie's frame, so the movie keeps playing
    // behind its battle; elsewhere the battle replaces it.
    let movie_shown = main_menu_movie_visible(
        demo && !modern && !intro,
        sliding,
        backdrop,
        frontend.menu_demo.is_loading(),
    ) && !awaiting_battle
        && !radar;
    if !step_ra2ts_movie(platform, &renderer.gpu, frontend, movie_shown) {
        return Ok(false);
    }

    let wide_main_menu = persistence.options_profile.wide_menus();
    let layout = shell_layout::main_menu_layout(&renderer.gpu, frontend.menu_style, wide_main_menu);
    let page = layout.page();
    sync_wide_backdrop(renderer, frontend, &page, WidePage::MainMenu);
    // The teardown slide starts with a full dialog repaint (`0x00622C4F`)
    // that covers the children, and the engine pumps no messages until it
    // ends: the heading, status and version statics stay blank and the
    // monitor window shows the right panel's own art underneath.
    let monitor = if backdrop || leaving {
        None
    } else {
        paint_shell_monitor(frontend)
    };
    let status = if leaving || cover == MainMenuCover::Backdrop {
        None
    } else {
        let key = match cover {
            MainMenuCover::Joining => Some("GUI:ConnectingToPlayers".to_owned()),
            _ => FamilyPage::MainMenu.status_key(&frontend.shell_controller),
        };
        let text = help_text(process_assets, key.as_deref());
        paint_shell_status_line(&mut frontend.shell_status_line, text, page.status_help)
    };
    let panel = PanelState {
        leaving,
        // The slide engine and the empty backdrop draw the whole tile column
        // in place of the buttons.
        column: if backdrop {
            Some(shell_paint::shuttered_column(page.right_panel))
        } else {
            slide.column_draws()
        },
        monitor,
        title: title_window.filter(|_| !backdrop),
        status,
    };
    let tree = FamilyPage::MainMenu.tree(&renderer.gpu, frontend, wide_main_menu);
    // An open box paints over the page next, with the cursor above it.
    let boxed = frontend.shell_message_box.is_some();
    let title = MAIN_MENU_PAGE.title_key;
    let mut frame = FamilyFrame::new("Main Menu Shell", &page, panel, title).on(
        &frontend.shell_controller,
        MAIN_MENU_PAGE.dialog,
        &tree,
    );
    frame.backdrop = true;
    frame.wide = wide_backdrop_draws(renderer, frontend, &page, WidePage::MainMenu);
    if intro {
        // VERA's Modern main menu: the battle fills the window inside its
        // frame, the logo in the middle; the panel comes in on the first
        // input (`frontend::modern_intro`, `frontend::modern_menu_render`).
        let version = match frontend.mods.active.as_ref() {
            Some(active) => format!("{} \u{b7} {BUILD_STAMP}", active.title),
            None => BUILD_STAMP.to_owned(),
        };
        super::modern_menu_render::modern_frame(
            &mut frame,
            frontend,
            process_assets,
            MAIN_MENU_PAGE.dialog,
            MAIN_MENU_PAGE.title_key,
            version,
            renderer.modern_reveal.unwrap_or(1.0),
            demo,
        );
    } else if modern && (demo || awaiting_battle) {
        // The RA2TS television with the battle in it (or, while the battle
        // loads, a black picture).
        let tv = modern_tv(
            &frontend.main_menu_movie,
            frontend.skirmish_shell_chrome.as_ref(),
            layout.movie,
            persistence.options_profile.modern_tv_picture,
            demo,
        );
        if demo {
            frame.demo_alpha = Some(1.0);
            frame.over_panel_art = tv.frame;
            frame.demo_window = tv.window;
            frame.over_battle = tv.over_battle;
        } else {
            frame.under = tv.frame;
        }
    } else if demo {
        // The frame stays as drawn; the whole movie window is the battle (the
        // RA2TS bevel belongs to the movie, not to the frame).
        frame.demo_alpha = Some(1.0);
        let window = layout.movie;
        frame.demo_hole = Some(window);
        frame.under.extend(
            frontend
                .main_menu_shell_chrome
                .as_ref()
                .and_then(|chrome| menu_demo_logo_draw(chrome, window)),
        );
    } else {
        frame
            .under
            .extend(movie_draw(&frontend.main_menu_movie, page.movie).filter(|_| movie_shown));
    }
    if !intro && !backdrop && !leaving {
        frame.labels = version_labels(&frontend.mods, &layout);
    }
    frame.cursor = !boxed;
    encode_family_page(
        platform,
        renderer,
        frontend,
        match_state,
        process_assets,
        persistence,
        encoder,
        destination,
        frame,
    );
    if boxed {
        render_shell_message_box_over_page(
            platform,
            renderer,
            frontend,
            match_state,
            process_assets,
            persistence,
            encoder,
            destination,
        );
    }
    Ok(true)
}

/// Back-to-front depths for the quit-confirm modal overlay. They sit in the clear
/// band between the menu's front-most text (`TEXT_DEPTH`) and the cursor
/// (`CURSOR_DEPTH`), so the modal blocks the menu while the cursor stays on top.
const EXIT_CONFIRM_MODAL_DEPTHS: shell_paint::ModalDepths = shell_paint::ModalDepths {
    background: 0.00050,
    button: 0.00045,
    text: 0.00040,
};

/// Paint the open message box over a page that keeps showing: the page has
/// been composed on the shell surface, so the box and the cursor go on top
/// and the surface is presented again.
pub(crate) fn render_shell_message_box_over_page(
    platform: &mut PlatformState,
    renderer: &RendererState,
    frontend: &mut FrontendState,
    match_state: &mut MatchState,
    process_assets: &ProcessAssets,
    persistence: &PersistenceState,
    encoder: &mut wgpu::CommandEncoder,
    destination: &wgpu::Texture,
) {
    sync_shell_menu_settings(renderer, &mut frontend.shell_message_box);
    let parts = sync_shell_message_box(&renderer.gpu, frontend);
    // The box's lists keep their widgets on the box as it lays out now.
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    let _ = crate::app::updater::notes::sync(&renderer.gpu, frontend);
    #[cfg(any(
        windows,
        target_os = "macos",
        target_os = "linux",
        target_os = "android"
    ))]
    let _ = crate::app::shell_mod_import::sync(renderer, frontend);
    let (Some(overlay), Some(chrome)) = (
        parts.and_then(|parts| {
            build_shell_message_box_overlay(
                &platform.ime,
                renderer,
                frontend,
                match_state,
                process_assets,
                &parts,
            )
        }),
        frontend.skirmish_shell_chrome.as_ref(),
    ) else {
        return;
    };
    let draws = [crate::app::frontend::shell_pass::TexturedDraw {
        texture: &chrome.texture,
        instances: overlay.sprites,
    }];
    // Over the online client's pages the box matches the page. Read before
    // the cursor's sprite borrows the match state.
    let smooth_art = persistence.smooth_online_menus(frontend.native_shell_ui)
        && matches!(
            crate::app::input::precedence::presented(
                platform,
                renderer,
                frontend,
                match_state,
                persistence
            )
            .1,
            crate::app::input::precedence::ScreenPage::Wol
                | crate::app::input::precedence::ScreenPage::NetworkSetup
        );
    crate::app::frontend::shell_pass::encode_shell_pass_over_page(
        renderer,
        encoder,
        destination,
        "Shell message box over page",
        crate::app::frontend::shell_pass::ShellComposition {
            draws: &draws,
            text: &overlay.text,
            cursor: crate::app::frontend::shell_pass::top_software_cursor(
                platform,
                renderer,
                frontend,
                match_state,
                persistence,
                CURSOR_DEPTH,
            ),
            effects: None,
            smooth_art,
            opaque_draws: &[],
            demo_alpha: None,
            demo_hole: None,
            demo_window: &[],
        },
    );
}

/// The box's own widgets on the shell controller follow it and its layout
/// before they paint ([`crate::ui::shell::modal::ShellBox::sync`]).
/// Its rects; none while no box is open.
fn sync_shell_message_box(
    gpu: &GpuContext,
    frontend: &mut FrontendState,
) -> Option<crate::ui::shell::modal::BoxParts> {
    let message_box = frontend.shell_message_box.as_ref()?;
    let parts = shell_layout::shell_box_parts(gpu, &message_box.shell_box);
    if let Some(message_box) = frontend.shell_message_box.as_ref() {
        let controller = &mut frontend.shell_controller;
        crate::ui::shell::menu_page::sync_box(controller, &message_box.shell_box, &parts);
    }
    Some(parts)
}

/// The Esc menu's settings tree follows its layout and values before it
/// paints.
fn sync_shell_menu_settings(
    renderer: &RendererState,
    shell_message_box: &mut Option<ShellMessageBox>,
) {
    if shell_message_box
        .as_ref()
        .and_then(crate::app::frontend::state::ShellMessageBox::menu_settings)
        .is_none()
    {
        return;
    }
    let controls = shell_layout::shell_menu_settings_layout(
        shell_layout::shell_screen_size(&renderer.gpu),
        &renderer.bit_font,
    );
    if let Some(settings) = shell_message_box
        .as_mut()
        .and_then(crate::app::frontend::state::ShellMessageBox::menu_settings_mut)
    {
        settings.shell_sync(&controls);
    }
}

/// Build the shell message box (0xCE/0x120/0x121) SHP modal overlay when it is open: the centered
/// PUDLGBGN panel + populated MNBTTN buttons and labels, sourced from
/// the skirmish chrome atlas (the only atlas that loads PUDLGBGN/MNBTTN). The
/// pressed button is read from the shared shell controller (its top dialog is the
/// modal while open). Returns `None` when the modal is closed or its art is absent.
fn build_shell_message_box_overlay(
    ime: &ImeState,
    renderer: &RendererState,
    frontend: &FrontendState,
    match_state: &MatchState,
    process_assets: &ProcessAssets,
    parts: &crate::ui::shell::modal::BoxParts,
) -> Option<shell_paint::ModalDraw> {
    use crate::app::frontend::state::ShellMessageBoxPurpose;
    let message_box = frontend.shell_message_box.as_ref()?;
    let atlas = frontend.skirmish_shell_chrome.as_ref()?;
    // VERA's own boxes pick their art: the Esc menu the Allied eagle, the
    // updater's Red Alert 2's. The others draw gamemd's.
    let background = match message_box.purpose {
        ShellMessageBoxPurpose::ShellMenu(_) => {
            atlas.mode_two_dialog_background(Some(crate::ui::sidebar::SidebarTheme::Allied))
        }
        #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
        ShellMessageBoxPurpose::UpdateOffer(_)
        | ShellMessageBoxPurpose::UpdateProgress
        | ShellMessageBoxPurpose::UpdateCheck => atlas.ra2_dialog_background,
        #[cfg(any(
            windows,
            target_os = "macos",
            target_os = "linux",
            target_os = "android"
        ))]
        ShellMessageBoxPurpose::ModImport(_) | ShellMessageBoxPurpose::ModAddChoice(_) => {
            atlas.ra2_dialog_background
        }
        ShellMessageBoxPurpose::Notice
        | ShellMessageBoxPurpose::ModRestart(_)
        | ShellMessageBoxPurpose::ModFiles(_) => atlas.ra2_dialog_background,
        _ => None,
    }
    .or_else(|| {
        // Original RA2 draws every shell message box (including the
        // "Are you sure you want to exit Red Alert 2?" confirmation) over
        // `PUDLGBGN.SHP` tinted with `DIALOG.PAL`, both in `ra2.mix ->
        // local.mix`. The stock slot above is gamemd's `DIALOGN.PAL` art.
        // Prefer RA2's own dialog art so -ra2 boxes don't look like YR.
        if crate::util::ra2_launch::enabled() {
            atlas.ra2_dialog_background
        } else {
            None
        }
    })
    .or_else(|| atlas.mode_two_dialog_background(None));
    let shell_box = &message_box.shell_box;
    let controller = &frontend.shell_controller;
    let pressed = controller
        .top_id()
        .and_then(|top| crate::ui::shell::menu_page::pressed_id(controller, top));
    let menu = message_box.menu_settings().map(|settings| {
        let controls = shell_layout::shell_menu_settings_layout(
            shell_layout::shell_screen_size(&renderer.gpu),
            &renderer.bit_font,
        );
        (settings, controls)
    });
    // The shell draws all text after its sprites, the open list's backing
    // too: what it covers gives way.
    let list: Vec<RectPx> = menu
        .as_ref()
        .and_then(|(settings, _)| settings.shell_popup_rect())
        .into_iter()
        .collect();
    let base_look = crate::app::frontend::skirmish_shell_render::BoxLook::new(
        background,
        EXIT_CONFIRM_MODAL_DEPTHS,
    );
    let look = crate::app::frontend::skirmish_shell_render::BoxLook {
        covered: &list,
        // Add Mod's greyed reorder buttons use the shell's disabled text. On
        // Android's screens that red is nearly the button's own colour, so
        // the labels stay readable in a grey.
        disabled_rgb: if message_box.is_mod_import() {
            #[cfg(not(target_os = "android"))]
            {
                shell_paint::SHELL_TEXT_RGB_DISABLED
            }
            #[cfg(target_os = "android")]
            {
                [0.62, 0.55, 0.5]
            }
        } else {
            base_look.disabled_rgb
        },
        ..base_look
    };
    let tree =
        crate::app::frontend::skirmish_shell_render::controller_tree(controller, shell_box.dialog);
    let mut draw = crate::app::frontend::skirmish_shell_render::paint_shell_box(
        ime,
        &renderer.bit_font,
        frontend,
        match_state,
        process_assets,
        Some(atlas),
        tree,
        shell_box,
        parts,
        |id| pressed == Some(id),
        look,
    );
    // The updater's offer lists what changed (`app::updater::notes`), and
    // Add Mod its parts, each from its list's widget: the lists lie on the
    // dialog's picture, which has no list backing, so their sprites go over
    // the box's and their text after its own.
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    let notes = crate::app::updater::notes::node(&renderer.gpu, frontend).map(|(node, notes)| {
        use crate::app::frontend::skirmish_shell_render::gui_paint::{GuiStyle, paint_gui_styled};
        use crate::app::updater::notes::LIST_ID;
        // The rows are the list's `Items`, written as it was built.
        let gui = frontend.shell_controller.gui();
        // A change's further rows hang under its text.
        let indent_of = |id: i32, row: usize| {
            (id == LIST_ID)
                .then(|| notes.row(row).map(|(_, indent)| indent))
                .flatten()
        };
        let style = GuiStyle {
            indent_of: Some(&indent_of),
            solid_lists: true,
            ..Default::default()
        };
        paint_gui_styled(
            ime,
            &renderer.bit_font,
            frontend,
            match_state,
            process_assets,
            gui,
            node,
            parts.scale,
            &[],
            style,
        )
    });
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    let notes = notes.map(|mut notes| {
        let controls = notes.take_lane(crate::render::hud_paint::Material::Controls);
        draw.text.extend(notes.texts);
        controls
    });
    if let Some((settings, controls)) = menu {
        crate::app::frontend::skirmish_shell_render::paint_options_settings(
            &mut draw,
            ime,
            &renderer.bit_font,
            frontend,
            match_state,
            process_assets,
            &controls,
            settings,
        );
    }
    // Add Mod's parts, each row's text inset 4 pixels from both ends and cut
    // to its row: the list's `Items`, which its sync writes as they change.
    #[cfg(any(
        windows,
        target_os = "macos",
        target_os = "linux",
        target_os = "android"
    ))]
    let import_parts = crate::app::shell_mod_import::node(&renderer.gpu, frontend).map(|node| {
        use crate::app::frontend::skirmish_shell_render::gui_paint::{GuiStyle, paint_gui_styled};
        let gui = frontend.shell_controller.gui();
        let style = GuiStyle {
            solid_lists: true,
            ..Default::default()
        };
        paint_gui_styled(
            ime,
            &renderer.bit_font,
            frontend,
            match_state,
            process_assets,
            gui,
            node,
            parts.scale,
            &[],
            style,
        )
    });
    #[cfg(any(
        windows,
        target_os = "macos",
        target_os = "linux",
        target_os = "android"
    ))]
    let import_parts = import_parts.map(|mut import_parts| {
        let controls = import_parts.take_lane(crate::render::hud_paint::Material::Controls);
        draw.text.extend(import_parts.texts);
        controls
    });
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    draw.sprites.extend(notes.into_iter().flatten());
    #[cfg(any(
        windows,
        target_os = "macos",
        target_os = "linux",
        target_os = "android"
    ))]
    draw.sprites.extend(import_parts.into_iter().flatten());
    Some(draw)
}

#[cfg(all(test, tests_app_frontend))]
mod tests {
    use super::*;
    use crate::assets::asset_manager::MediaArchiveMode;
    use crate::assets::asset_manager::test_support::{TestDirectory, audio_test_install};

    #[test]
    fn main_menu_demo_hides_movie_but_retail_menu_still_shows_it() {
        assert!(!main_menu_movie_visible(true, false, false, false));
        assert!(main_menu_movie_visible(false, false, false, false));
    }

    #[test]
    fn menu_demo_logo_sits_in_the_upper_half_of_the_battlefield_frame() {
        let window = RectPx::new(28, 59, 754, 672);
        let logo = menu_demo_logo_rect(window, (411, 163)).expect("logo fits the frame");
        assert!((logo.x + logo.w / 2 - (window.x + window.w / 2)).abs() <= 1);
        assert!(logo.w >= window.w / 2 && logo.w < window.w * 3 / 4);
        assert!(logo.y >= window.y && logo.y + logo.h < window.y + window.h / 2);
    }

    #[test]
    fn menu_demo_logo_sprite_keeps_the_png_colors() {
        let logo = crate::render::chrome_atlas::ChromeAtlasEntry {
            uv_origin: [0.25, 0.5],
            uv_size: [0.1, 0.2],
            pixel_size: [411.0, 163.0],
        };
        let sprite = menu_demo_logo_instance(logo, RectPx::new(100, 120, 411, 163));
        assert_eq!(sprite.tint, [1.0, 1.0, 1.0]);
        assert_eq!(sprite.alpha, 1.0);
        assert_eq!(sprite.uv_origin, logo.uv_origin);
    }

    #[test]
    fn family_demo_movie_lets_the_battlefield_show_through() {
        assert!(MENU_DEMO_MOVIE_ALPHA > 0.0 && MENU_DEMO_MOVIE_ALPHA < 0.5);
        assert!((0.88..1.0).contains(&crate::app::frontend::shell_pass::MENU_DEMO_ALPHA));
    }

    fn bink_header(width: u32, height: u32) -> [u8; 44] {
        let mut header = [0; 44];
        header[..4].copy_from_slice(b"BIKi");
        for (offset, value) in [
            (4, 36),
            (8, 1),
            (20, width),
            (24, height),
            (28, 15),
            (32, 1),
        ] {
            header[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        header
    }

    #[test]
    fn mod_menu_uses_full_art_behind_a_launcher_warning() {
        let install = audio_test_install("mod-menu-retail");
        let mod_dir = TestDirectory::new("mod-menu-branding");
        let large = MainMenuMovieBase::Ra2tsL;
        let name = large.asset_name();
        let stock = bink_header(632, 570);
        let branding = bink_header(632, 568);
        install.write_mix("expandmd98.mix", name, &stock);
        mod_dir.write_mix("expandmd99.mix", name, &bink_header(632, 60));
        mod_dir.write_mix("expandmd96.mix", name, &branding);
        let assets = AssetManager::with_mod(
            install.path(),
            Some(mod_dir.path()),
            MediaArchiveMode::STOCK_DIGITAL,
        )
        .unwrap();

        assert_eq!(
            assets.get_with_source_ref(name).unwrap().1,
            "expandmd99.mix"
        );
        let candidates: Vec<_> = mod_menu_movie_candidates(&assets, large, 2048).collect();
        assert_eq!(candidates, [(name, branding.as_slice(), "expandmd96.mix")]);
        // A mod with only the large clip also brands the compact shell.
        assert_eq!(
            mod_menu_movie_candidates(&assets, MainMenuMovieBase::Ra2tsS, 2048).next(),
            candidates.first().copied()
        );
    }

    #[test]
    fn mod_menu_prefers_loose_art_for_the_current_slot() {
        let install = audio_test_install("mod-menu-native-slot");
        let mod_dir = TestDirectory::new("mod-menu-loose");
        let small = MainMenuMovieBase::Ra2tsS;
        let large = MainMenuMovieBase::Ra2tsL;
        mod_dir.write_mix("expandmd99.mix", large.asset_name(), &bink_header(632, 570));
        mod_dir.write_mix("expandmd98.mix", small.asset_name(), &bink_header(472, 448));
        let loose = bink_header(472, 450);
        std::fs::write(mod_dir.path().join(small.asset_name()), loose).unwrap();
        let assets = AssetManager::with_mod(
            install.path(),
            Some(mod_dir.path()),
            MediaArchiveMode::STOCK_DIGITAL,
        )
        .unwrap();

        let (name, bytes, source) = mod_menu_movie_candidates(&assets, small, 2048)
            .next()
            .unwrap();
        assert_eq!((name, bytes), (small.asset_name(), loose.as_slice()));
        assert!(source.starts_with("loose:"));
    }

    #[test]
    fn menu_movie_resumes_at_normal_speed_after_backgrounding() {
        let mut clock = MenuMovieClock::default();
        let start = Instant::now();
        let frame = Duration::from_millis(67);
        assert_eq!(clock.elapsed(start, true), None);
        assert_eq!(clock.elapsed(start + frame, true), Some(frame));

        // Tab away and back without a single background redraw.
        clock.pause();
        let restored = start + Duration::from_secs(30);
        assert_eq!(clock.elapsed(restored, true), None);
        assert_eq!(clock.elapsed(restored + frame, true), Some(frame));

        // A still-visible inactive window can also receive background paints.
        assert_eq!(clock.elapsed(restored + 2 * frame, false), None);
        assert_eq!(clock.elapsed(restored + 3 * frame, false), None);
        let focused = restored + Duration::from_secs(10);
        assert_eq!(clock.elapsed(focused, true), None);
        assert_eq!(clock.elapsed(focused + frame, true), Some(frame));
    }

    #[test]
    fn external_launch_wait_covers_the_menu_controls() {
        // docs/spawn.md: a joining network launch takes no shell input, so it
        // must not paint the live buttons; it names what it waits for.
        assert_eq!(
            MainMenuCover::new(false, Some(ExternalMenuWait::Joining)),
            MainMenuCover::Joining
        );
        assert_eq!(
            MainMenuCover::new(false, Some(ExternalMenuWait::Reporting)),
            MainMenuCover::Backdrop
        );
        assert_eq!(MainMenuCover::new(false, None), MainMenuCover::Live);
    }

    #[test]
    #[ignore = "requires RA2_DIR with installed retail RA2/YR assets"]
    fn default_style_plays_ra2_movie_and_option_selects_yuri_revenge_copy() {
        use crate::assets::asset_manager::{AssetManager, MediaArchiveMode};
        let retail_dir = std::path::PathBuf::from(
            std::env::var_os("RA2_DIR").expect("set RA2_DIR to the retail RA2/YR install"),
        );
        let assets = AssetManager::new(&retail_dir, MediaArchiveMode::STOCK_DIGITAL)
            .expect("load retail RA2/YR assets");
        // The large loop ships in both games' archives: the default uses RA2,
        // while the option uses the active Yuri's Revenge copy.
        let large = MainMenuMovieBase::Ra2tsL.asset_name();
        let (ra2, ra2_source) = menu_movie_bytes(&assets, large, false).expect("RA2 large loop");
        let (yr, yr_source) = menu_movie_bytes(&assets, large, true).expect("YR large loop");
        assert_eq!((ra2_source, yr_source), (RA2_MOVIE_ARCHIVE, "langmd.mix"));
        assert!(ra2 != yr, "both looks play the same large loop");
        // The 640-wide loop ships only in language.mix, so both looks play it.
        let small = MainMenuMovieBase::Ra2tsS.asset_name();
        let (ra2, ra2_source) = menu_movie_bytes(&assets, small, false).expect("small loop");
        let (yr, yr_source) = menu_movie_bytes(&assets, small, true).expect("small loop");
        assert_eq!(
            (yr_source, ra2_source),
            (RA2_MOVIE_ARCHIVE, RA2_MOVIE_ARCHIVE)
        );
        assert!(yr == ra2, "the small loop differs between looks");
    }
}
