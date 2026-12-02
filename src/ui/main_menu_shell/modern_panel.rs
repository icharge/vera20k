//! VERA's Modern menus (`MenuStyle::Modern`, docs/menu-styles.md): where
//! their art goes in a window of any size and shape. The battle fills the
//! window inside the steel and red frame (its psi plate at the bottom left);
//! the status help sits above the psi plate at the bottom left, and
//! the game logo over the menu panel at the right, the page's heading in the
//! panel's head, its buttons in the panel and the version under it.
//!
//! Presentation only: the buttons are the page's own (their ids, actions,
//! help and sounds); this only places them.

use crate::ui::shell::geom::RectPx;

/// The window frame's art (`render::modern_menu`, `frame.png`): its size,
/// the edges a nine-slice keeps (left, top, right, bottom; the bottom left
/// holds the psi plate), its band's width inside which the battle shows, and
/// how high the psi plate stands from its foot.
pub(crate) struct FrameArt {
    pub(crate) size: (f32, f32),
    pub(crate) edges: [f32; 4],
    pub(crate) band: f32,
    pub(crate) plate: f32,
    /// The red grid's band, from the window's edge, inside the steel.
    pub(crate) grid: (f32, f32),
    /// The digital bar by the psi plate: its left, its top from the art's
    /// foot, its width and height, and its stripes' pitch.
    pub(crate) bar: (f32, f32, f32, f32),
    pub(crate) bar_period: f32,
}

pub(crate) const FRAME_ART: FrameArt = FrameArt {
    size: (1672.0, 941.0),
    edges: [320.0, 110.0, 320.0, 110.0],
    band: 64.0,
    plate: 82.0,
    grid: (22.0, 60.0),
    bar: (126.0, 61.0, 86.0, 11.0),
    bar_period: 6.5,
};

/// The menu panel's art (`panel.png`): its width, the head and foot a
/// column slice keeps, the heading's box in the head and the buttons'
/// column, in its pixels.
pub(crate) struct PanelArt {
    pub(crate) width: f32,
    pub(crate) top: f32,
    pub(crate) foot: f32,
    pub(crate) heading: (f32, f32, f32, f32),
    pub(crate) column: (f32, f32),
}

pub(crate) const PANEL_ART: PanelArt = PanelArt {
    width: 842.0,
    top: 222.0,
    foot: 109.0,
    heading: (225.0, 80.0, 620.0, 142.0),
    column: (86.0, 758.0),
};

/// The buttons' art height (`button_*.png`).
pub(crate) const BUTTON_ART_H: f32 = 160.0;

/// The layout's design size: at this window every length below is in
/// screen pixels.
const DESIGN_W: f32 = 1280.0;
const DESIGN_H: f32 = 720.0;
const PANEL_W: f32 = 380.0;
const BUTTON_H: f32 = 40.0;
/// Radar's panel is narrower and its buttons a little shorter, so more of
/// the radar shows beside it.
const RADAR_PANEL_W: f32 = 300.0;
const RADAR_BUTTON_H: f32 = 36.0;
const BUTTON_GAP: f32 = 6.0;
/// Between the panel's head or foot and the buttons.
const PAD: f32 = 6.0;
const MARGIN: f32 = 14.0;
const LINE_H: f32 = 20.0;
/// The room the logo is given over the main menu's panel.
const LOGO_H: f32 = 190.0;
/// The clear space between the logo and the panel.
const LOGO_GAP: f32 = 26.0;
/// How much wider than the panel the logo may stand, out over the battle.
const LOGO_WIDEN: f32 = 1.35;
/// The main menu's buttons, the most a Modern page shows.
pub(crate) const MAIN_MENU_BUTTONS: usize = 7;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ModernPanelLayout {
    pub(crate) screen: RectPx,
    /// Screen pixels per design pixel.
    pub(crate) unit: f32,
    /// Screen pixels per art pixel of the frame, the panel and the buttons.
    pub(crate) frame_scale: f32,
    pub(crate) panel_scale: f32,
    pub(crate) button_scale: f32,
    /// The status help, above the frame's psi plate.
    pub(crate) status: RectPx,
    /// Where the logo fits, above the panel; `None` with no room for it.
    pub(crate) logo: Option<RectPx>,
    pub(crate) panel: RectPx,
    pub(crate) heading: RectPx,
    /// The buttons top to bottom, in the page's order.
    pub(crate) buttons: Vec<RectPx>,
    pub(crate) version: RectPx,
}

impl ModernPanelLayout {
    /// The bit font's scale for the panel's captions.
    pub(crate) fn text_factor(&self) -> f32 {
        (self.unit * 1.15).max(0.5)
    }
}

fn px(v: f32) -> i32 {
    v.round() as i32
}

/// The Modern layout of a `screen_w` x `screen_h` window with `buttons`
/// buttons, in `style` (Modern, or Radar's narrower panel). Any size gives a
/// layout, a degenerate one at worst; nothing here divides by zero or
/// indexes by the window.
pub(crate) fn modern_panel_layout(
    screen_w: i32,
    screen_h: i32,
    buttons: usize,
    style: super::MenuStyle,
) -> ModernPanelLayout {
    let (panel_design_w, button_design_h) = if style == super::MenuStyle::Radar {
        (RADAR_PANEL_W, RADAR_BUTTON_H)
    } else {
        (PANEL_W, BUTTON_H)
    };
    let (w, h) = (screen_w.max(1) as f32, screen_h.max(1) as f32);
    let screen = RectPx::new(0, 0, screen_w.max(0), screen_h.max(0));
    let frame_scale = (w / FRAME_ART.size.0)
        .min(h / FRAME_ART.size.1)
        .clamp(0.15, 2.0);
    let band = FRAME_ART.band * frame_scale;
    // The panel's height in design pixels for `n` buttons.
    let head = PANEL_ART.top * panel_design_w / PANEL_ART.width;
    let foot = PANEL_ART.foot * panel_design_w / PANEL_ART.width;
    let column_h =
        |n: f32| head + PAD + n * (button_design_h + BUTTON_GAP) - BUTTON_GAP + PAD + foot;
    // The unit fits the main menu's panel (the tallest), its margins and
    // some logo to the window's height, and leaves the battle at least half
    // a wide window; every page shares it, so their art and text match.
    let tall = column_h(buttons.max(MAIN_MENU_BUTTONS) as f32) + 2.0 * MARGIN + LINE_H + LOGO_H;
    let unit = ((h - 2.0 * band) / tall)
        .min(h / DESIGN_H)
        .min(w * 0.46 / panel_design_w)
        .min(w / DESIGN_W * 1.6)
        .clamp(0.15, 4.0);
    let u = |v: f32| v * unit;
    let margin = band + u(MARGIN);
    let panel_w = u(panel_design_w).min(w - 2.0 * margin).max(1.0);
    let panel_scale = panel_w / PANEL_ART.width;
    let panel_h = u(column_h(buttons as f32));
    let version_h = u(LINE_H);
    let radar = style == super::MenuStyle::Radar;
    // Modern's panel stands at the right; Radar's in the middle, over the
    // radar's middle.
    let panel_x = if radar {
        (w - panel_w) / 2.0
    } else {
        w - margin - panel_w
    };
    let panel_y = (h - margin - version_h - panel_h).max(margin);
    let panel = RectPx::new(px(panel_x), px(panel_y), px(panel_w), px(panel_h));
    let (hx0, hy0, hx1, hy1) = PANEL_ART.heading;
    let heading = RectPx::new(
        px(panel_x + hx0 * panel_scale),
        px(panel_y + hy0 * panel_scale),
        px((hx1 - hx0) * panel_scale),
        px((hy1 - hy0) * panel_scale),
    );
    let (cx0, cx1) = PANEL_ART.column;
    let first = panel_y + PANEL_ART.top * panel_scale + u(PAD);
    let button_h = u(button_design_h);
    let buttons = (0..buttons)
        .map(|i| {
            let y = first + i as f32 * u(button_design_h + BUTTON_GAP);
            RectPx::new(
                px(panel_x + cx0 * panel_scale),
                px(y),
                px((cx1 - cx0) * panel_scale),
                px(button_h),
            )
        })
        .collect();
    let version = RectPx::new(
        px(panel_x),
        px(panel_y + panel_h),
        px(panel_w),
        px(version_h),
    );
    // The logo over the panel, right-aligned with it and wider than it (but
    // in the right half of the window), its top just under the frame's top
    // band and a clear gap above the panel.
    let logo_top = band + u(2.0);
    let logo_h = panel_y - logo_top - u(LOGO_GAP);
    // Radar's stands centred over its panel, as wide as the window's middle.
    let logo_w = if radar {
        (w * 0.6).max(panel_w)
    } else {
        (panel_w * LOGO_WIDEN).min(w * 0.5).max(panel_w)
    };
    let logo_x = if radar {
        (w - logo_w) / 2.0
    } else {
        panel_x + panel_w - logo_w
    };
    let logo =
        (logo_h >= u(30.0)).then(|| RectPx::new(px(logo_x), px(logo_top), px(logo_w), px(logo_h)));
    let left_w = panel_x - 2.0 * margin;
    let status = RectPx::new(
        px(margin),
        px(h - FRAME_ART.plate * frame_scale - u(6.0 + LINE_H)),
        px(left_w.max(0.0)),
        px(u(LINE_H)),
    );
    ModernPanelLayout {
        screen,
        unit,
        frame_scale,
        panel_scale,
        button_scale: button_h / BUTTON_ART_H,
        status,
        logo,
        panel,
        heading,
        buttons,
        version,
    }
}

/// `0xE2` in the Modern style: Classic widescreen's layout (what the shared
/// page paint reads) with its buttons, status line and version where the
/// Modern panel shows them, which is where its controller hit-tests them.
pub(crate) fn compute_modern_main_menu_layout(
    screen_w: u32,
    screen_h: u32,
    style: super::MenuStyle,
) -> super::MainMenuShellLayout {
    let mut layout = super::compute_widescreen_layout(screen_w, screen_h);
    let panel = modern_panel_layout(
        screen_w as i32,
        screen_h as i32,
        layout.buttons.len(),
        style,
    );
    for (button, rect) in layout.buttons.iter_mut().zip(&panel.buttons) {
        button.rect = *rect;
    }
    layout.tooltip_line = panel.status;
    layout.version_line = panel.version;
    layout
}

/// A movie-frame page (Single Player `0x100`, Movies & Credits `0x101`) in
/// the Modern style: as [`compute_modern_main_menu_layout`], its buttons and
/// status line on the Modern panel.
pub(crate) fn compute_modern_page_layout(
    spec: &crate::ui::shell::menu_page::MenuPageSpec,
    screen_w: u32,
    screen_h: u32,
    style: super::MenuStyle,
) -> crate::ui::shell::menu_page::MenuPageLayout {
    let mut page = crate::ui::shell::menu_page::compute_widescreen_layout(spec, screen_w, screen_h);
    let panel = modern_panel_layout(screen_w as i32, screen_h as i32, page.buttons.len(), style);
    for (button, rect) in page.buttons.iter_mut().zip(&panel.buttons) {
        button.rect = *rect;
    }
    page.status_help = panel.status;
    page
}

#[cfg(all(test, tests_ui))]
mod tests {
    use super::*;

    fn inside(outer: RectPx, inner: RectPx) -> bool {
        inner.x >= outer.x
            && inner.y >= outer.y
            && inner.x + inner.w <= outer.x + outer.w
            && inner.y + inner.h <= outer.y + outer.h
    }

    #[test]
    fn the_panel_and_its_buttons_stay_in_the_window_at_any_shape() {
        let sizes = [
            (1280, 720),
            (1920, 1080),
            (656, 959),
            (2400, 900),
            (320, 240),
            (200, 900),
            (1600, 300),
        ];
        for (w, h) in sizes {
            let layout = modern_panel_layout(w, h, 7, super::super::MenuStyle::Modern);
            assert!(
                inside(layout.screen, layout.panel),
                "{w}x{h}: {:?}",
                layout.panel
            );
            for (i, button) in layout.buttons.iter().enumerate() {
                assert!(inside(layout.panel, *button), "{w}x{h}: button {i}");
            }
            for pair in layout.buttons.windows(2) {
                assert!(
                    pair[0].y + pair[0].h <= pair[1].y,
                    "{w}x{h}: buttons overlap"
                );
            }
            assert!(inside(layout.screen, layout.version), "{w}x{h}: version");
        }
    }

    #[test]
    fn a_degenerate_window_still_lays_out() {
        for (w, h) in [(0, 0), (1, 1), (-5, 40)] {
            assert_eq!(
                modern_panel_layout(w, h, 7, super::super::MenuStyle::Modern)
                    .buttons
                    .len(),
                7
            );
        }
    }
}
