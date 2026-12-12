//! VERA's Modern menus (`MenuStyle::Steel`, docs/menu-styles.md): where
//! their art goes in a window of any size and shape. The battle fills the
//! window inside the steel and red frame (its psi plate at the bottom left);
//! the status help sits above the psi plate beside the panel (on its
//! wider side: the bottom left unless the panel is held left), and
//! the game logo over the menu panel at the right, the page's heading in the
//! panel's head, its buttons in the panel and the version under it.
//!
//! Presentation only: the buttons are the page's own (their ids, actions,
//! help and sounds); this only places them.

use super::style_spec::{LogoHold, PanelHold, StyleSpec};
use crate::ui::shell::geom::RectPx;

/// The main menu's buttons, the most a Modern page shows.
pub(crate) const MAIN_MENU_BUTTONS: usize = 7;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ModernPanelLayout {
    /// The style's layout this was made from (`style_spec`): its frame's
    /// and panel's slice lines, which the paint needs with the rectangles.
    pub(crate) spec: &'static StyleSpec,
    pub(crate) screen: RectPx,
    /// Screen pixels per design pixel.
    pub(crate) unit: f32,
    /// Screen pixels per art pixel of the frame, the panel and the buttons.
    pub(crate) frame_scale: f32,
    pub(crate) panel_scale: f32,
    pub(crate) button_scale: f32,
    /// The status help, above the frame's psi plate.
    pub(crate) status: RectPx,
    /// How far a panel held at the window's side stands in from its edge
    /// (the frame's band and the style's margin), in screen pixels.
    pub(crate) margin: i32,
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
/// buttons, from `style`'s built-in layout (`StyleSpec::of`: Modern's, or
/// Radar's narrower panel in the middle). Any size gives a layout, a
/// degenerate one at worst; nothing here divides by zero or indexes by the
/// window.
pub(crate) fn modern_panel_layout(
    screen_w: i32,
    screen_h: i32,
    buttons: usize,
    style: super::MenuStyle,
) -> ModernPanelLayout {
    layout_of(StyleSpec::of(style), screen_w, screen_h, buttons)
}

/// Whether `spec` leaves every button of a page in the window, inside the
/// panel and clear of the next, at the window sizes players use: None when
/// it does, else the first window and button count where it does not. A
/// layout that fails this can leave a player without a button to press.
pub(crate) fn buttons_fit(spec: &'static StyleSpec) -> Option<String> {
    let inside = |outer: RectPx, inner: RectPx| {
        inner.x >= outer.x
            && inner.y >= outer.y
            && inner.x + inner.w <= outer.x + outer.w
            && inner.y + inner.h <= outer.y + outer.h
    };
    for (w, h) in [
        (800, 600),
        (1024, 768),
        (1280, 720),
        (1920, 1080),
        (2560, 1080),
    ] {
        for count in [1, 3, MAIN_MENU_BUTTONS] {
            let layout = layout_of(spec, w, h, count);
            let fits = inside(layout.screen, layout.panel)
                && layout
                    .buttons
                    .iter()
                    .all(|b| b.w > 0 && b.h > 0 && inside(layout.panel, *b))
                && layout
                    .buttons
                    .windows(2)
                    .all(|pair| pair[0].y + pair[0].h <= pair[1].y);
            if !fits {
                return Some(format!(
                    "in a {w}x{h} window a page of {count} buttons does not fit its panel"
                ));
            }
        }
    }
    None
}

/// [`modern_panel_layout`] from a style's layout `spec`.
fn layout_of(
    spec: &'static StyleSpec,
    screen_w: i32,
    screen_h: i32,
    buttons: usize,
) -> ModernPanelLayout {
    let (frame_art, panel_art) = (&spec.frame, &spec.panel_art);
    let (panel_design_w, button_design_h) = (spec.panel_width, spec.button_height);
    let (design_w, design_h) = (spec.design.0.max(1.0), spec.design.1.max(1.0));
    let art_w = panel_art.width.max(1.0);
    let (w, h) = (screen_w.max(1) as f32, screen_h.max(1) as f32);
    let screen = RectPx::new(0, 0, screen_w.max(0), screen_h.max(0));
    let frame_scale = (w / frame_art.size.0.max(1.0))
        .min(h / frame_art.size.1.max(1.0))
        .clamp(0.15, 2.0);
    let band = frame_art.band * frame_scale;
    // The panel's height in design pixels for `n` buttons.
    let head = panel_art.top * panel_design_w / art_w;
    let foot = panel_art.foot * panel_design_w / art_w;
    let (pad, gap) = (spec.pad, spec.button_gap);
    let column_h = |n: f32| head + pad + n * (button_design_h + gap) - gap + pad + foot;
    // The unit fits the main menu's panel (the tallest), its margins and
    // some logo to the window's height, and leaves the battle at least half
    // a wide window; every page shares it, so their art and text match.
    let tall = column_h(buttons.max(MAIN_MENU_BUTTONS) as f32)
        + 2.0 * spec.margin
        + spec.line_height
        + spec.logo_room;
    let unit = ((h - 2.0 * band) / tall.max(1.0))
        .min(h / design_h)
        .min(w * spec.panel_max_width / panel_design_w.max(1.0))
        .min(w / design_w * 1.6)
        .clamp(0.15, 4.0);
    let u = |v: f32| v * unit;
    let margin = band + u(spec.margin);
    let panel_w = u(panel_design_w).min(w - 2.0 * margin).max(1.0);
    let panel_scale = panel_w / art_w;
    let panel_h = u(column_h(buttons as f32));
    let version_h = u(spec.line_height);
    // Where the hold puts the panel, then its offset from there (its own
    // keys, or Edit Style's while the player drags), kept in the window.
    let place = spec.placement();
    let moved = |offset: (f32, f32)| offset.0 != 0.0 || offset.1 != 0.0;
    let panel_x = match place.panel_hold {
        PanelHold::Left => margin,
        PanelHold::Middle => (w - panel_w) / 2.0,
        PanelHold::Right => w - margin - panel_w,
    };
    let panel_y = (h - margin - version_h - panel_h).max(margin);
    let (panel_x, panel_y) = if moved(place.panel_offset) {
        (
            (panel_x + u(place.panel_offset.0)).clamp(0.0, (w - panel_w).max(0.0)),
            (panel_y + u(place.panel_offset.1)).clamp(0.0, (h - panel_h - version_h).max(0.0)),
        )
    } else {
        (panel_x, panel_y)
    };
    let panel = RectPx::new(px(panel_x), px(panel_y), px(panel_w), px(panel_h));
    let (hx0, hy0, hx1, hy1) = panel_art.heading;
    let heading = RectPx::new(
        px(panel_x + hx0 * panel_scale),
        px(panel_y + hy0 * panel_scale),
        px((hx1 - hx0) * panel_scale),
        px((hy1 - hy0) * panel_scale),
    );
    let (cx0, cx1) = panel_art.column;
    let first = panel_y + panel_art.top * panel_scale + u(pad);
    let button_h = u(button_design_h);
    let buttons = (0..buttons)
        .map(|i| {
            let y = first + i as f32 * u(button_design_h + gap);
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
    let logo_h = panel_y - logo_top - u(spec.logo_gap);
    let (logo_w, logo_x) = match spec.logo_hold {
        // Centred in the window, as wide as its share of it.
        LogoHold::Centre => {
            let logo_w = (w * spec.logo_max_width).max(panel_w);
            (logo_w, (w - logo_w) / 2.0)
        }
        LogoHold::OverPanel { widen } => {
            let logo_w = (panel_w * widen).min(w * spec.logo_max_width).max(panel_w);
            (logo_w, panel_x + panel_w - logo_w)
        }
    };
    let (logo_x, logo_top) = if moved(place.logo_offset) {
        (
            (logo_x + u(place.logo_offset.0)).clamp(-logo_w / 2.0, w - logo_w / 2.0),
            (logo_top + u(place.logo_offset.1)).clamp(0.0, (h - logo_h.max(0.0)).max(0.0)),
        )
    } else {
        (logo_x, logo_top)
    };
    let logo =
        (logo_h >= u(30.0)).then(|| RectPx::new(px(logo_x), px(logo_top), px(logo_w), px(logo_h)));
    // The status help stands beside the panel, on whichever side has more
    // room: left of a panel held right or in the middle, right of one held
    // left.
    let left_w = panel_x - 2.0 * margin;
    let right_x = panel_x + panel_w + margin;
    let right_w = w - right_x - margin;
    let (status_x, status_w) = if right_w > left_w + 1.0 {
        (right_x, right_w)
    } else {
        (margin, left_w)
    };
    let status = RectPx::new(
        px(status_x),
        px(h - frame_art.plate * frame_scale - u(6.0 + spec.line_height)),
        px(status_w.max(0.0)),
        px(u(spec.line_height)),
    );
    ModernPanelLayout {
        spec,
        screen,
        unit,
        frame_scale,
        panel_scale,
        button_scale: button_h / spec.button_art_height.max(1.0),
        status,
        margin: px(margin),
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
            let layout = modern_panel_layout(w, h, 7, super::super::MenuStyle::Steel);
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

    /// The built-in files (`menu_modern.ini`, `menu_radar.ini`) place the
    /// panel, the buttons and the logo where the constants they replaced
    /// did: these rectangles are the ones that code gave at 1600x900.
    #[test]
    fn the_built_in_files_keep_each_styles_layout() {
        use super::super::MenuStyle;
        let rect = RectPx::new;
        let modern = modern_panel_layout(1600, 900, 7, MenuStyle::Steel);
        assert_eq!(modern.panel, rect(1111, 283, 413, 519));
        assert_eq!(modern.buttons[0], rect(1153, 398, 330, 43));
        assert_eq!(modern.buttons[6], rect(1153, 698, 330, 43));
        assert_eq!(modern.logo, Some(rect(966, 63, 558, 191)));
        let radar = modern_panel_layout(1600, 900, 7, MenuStyle::Radar);
        assert_eq!(radar.panel, rect(622, 303, 356, 495));
        assert_eq!(radar.buttons[0], rect(659, 404, 284, 43));
        assert_eq!(radar.buttons[6], rect(659, 703, 284, 43));
        assert_eq!(radar.logo, Some(rect(320, 64, 960, 209)));
    }

    /// A panel held left leaves the status help the window's right, where
    /// there is room for it, rather than no width at all at its left.
    #[test]
    fn the_status_help_takes_the_wider_side_of_the_panel() {
        use super::super::MenuStyle;
        let steel = modern_panel_layout(1600, 900, 7, MenuStyle::Steel);
        assert!(steel.status.x + steel.status.w <= steel.panel.x);
        let mut left = StyleSpec::of(MenuStyle::Steel).clone();
        left.panel_hold = PanelHold::Left;
        let left = layout_of(StyleSpec::interned(left), 1600, 900, 7);
        assert!(left.status.w > 400, "{:?}", left.status);
        assert!(left.status.x >= left.panel.x + left.panel.w);
        assert!(left.status.x + left.status.w <= 1600);
        // Radar's panel stands in the middle: the left side, as before.
        let radar = modern_panel_layout(1600, 900, 7, MenuStyle::Radar);
        assert!(radar.status.x + radar.status.w <= radar.panel.x);
    }

    #[test]
    fn a_degenerate_window_still_lays_out() {
        for (w, h) in [(0, 0), (1, 1), (-5, 40)] {
            assert_eq!(
                modern_panel_layout(w, h, 7, super::super::MenuStyle::Steel)
                    .buttons
                    .len(),
                7
            );
        }
    }
}
