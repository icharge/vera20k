//! VERA's Modern menus (`MenuStyle::Modern`, docs/menu-styles.md): the main
//! menu's own art, with the battle behind the menu (`frontend::menu_demo`)
//! seen through the RA2TS movie's television where its picture plays. The
//! television keeps its frame and the black border inside it; only the
//! picture gives way to the battle.
//!
//! The layout is Classic widescreen's: the controller, the button column,
//! the press sounds and every action are the retail page's.

use super::layout::{MainMenuShellLayout, RA2TS_L_H, RA2TS_L_W, compute_widescreen_layout};
use crate::ui::shell::geom::RectPx;

/// `0xE2` as Modern lays it out: Classic widescreen's.
pub(crate) fn compute_modern_layout(screen_w: u32, screen_h: u32) -> MainMenuShellLayout {
    compute_widescreen_layout(screen_w, screen_h)
}

/// The television's shape in a wide window (`[VERA] ModernTv=`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum TvShape {
    /// The television widened to the spread area: its rounded sides keep
    /// their shape and its straight top and bottom run longer.
    #[default]
    Wide,
    /// The retail television, centred in the spread area.
    Retail,
}

/// What lies over the battle in the television (`[VERA] ModernTvPicture=`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum TvPicture {
    /// The battle alone.
    Clear,
    /// Faint scanlines.
    Crt,
    /// Faint scanlines and a light radar grid.
    #[default]
    CrtGrid,
    /// Faint scanlines and the RA2TS movie's own picture, faint, over the
    /// battle.
    Radar,
}

macro_rules! ini_enum {
    ($name:ident { $($variant:ident => $ini:literal, $key:literal;)* }) => {
        impl $name {
            const ALL: &'static [Self] = &[$(Self::$variant),*];

            /// The Options list's rows, top to bottom.
            pub(crate) fn choices() -> Vec<Self> {
                Self::ALL.to_vec()
            }

            pub(crate) fn label(self) -> String {
                crate::i18n::tr(match self { $(Self::$variant => $key),* })
            }

            /// The `[VERA]` value.
            pub(crate) const fn ini_value(self) -> &'static str {
                match self { $(Self::$variant => $ini),* }
            }

            /// A value this build does not know reads as the default.
            pub(crate) fn from_ini_value(value: &str) -> Self {
                Self::ALL
                    .iter()
                    .copied()
                    .find(|v| v.ini_value().eq_ignore_ascii_case(value.trim()))
                    .unwrap_or_default()
            }
        }
    };
}

ini_enum!(TvShape {
    Wide => "Wide", "VERA:ModernTvWide";
    Retail => "Retail", "VERA:ModernTvRetail";
});

ini_enum!(TvPicture {
    Clear => "Clear", "VERA:ModernTvPictureClear";
    Crt => "Crt", "VERA:ModernTvPictureCrt";
    CrtGrid => "CrtGrid", "VERA:ModernTvPictureCrtGrid";
    Radar => "Radar", "VERA:ModernTvPictureRadar";
});

/// The share of the television's width at each side that keeps its shape
/// when it widens; the middle, whose top and bottom are straight, stretches.
pub(crate) const TV_EDGE: f32 = 0.22;

/// The picture's opening inside the RA2TS television, in its 632x570
/// pixels, measured from the movie's frame: the area its metal bezel
/// encloses, less the black border inside the bezel (22 pixels), as every
/// sixth row's first and last column. The television is a little wider at the
/// right and the bottom than a symmetric shape would be.
const OPENING_ROWS: [(u16, u16, u16); 86] = [
    (30, 270, 368),
    (36, 173, 467),
    (42, 148, 489),
    (48, 132, 504),
    (54, 122, 515),
    (60, 113, 524),
    (66, 104, 531),
    (72, 97, 538),
    (78, 91, 543),
    (84, 86, 548),
    (90, 81, 551),
    (96, 77, 556),
    (102, 72, 560),
    (108, 68, 564),
    (114, 65, 568),
    (120, 62, 570),
    (126, 59, 574),
    (132, 56, 576),
    (138, 53, 579),
    (144, 52, 580),
    (150, 50, 583),
    (156, 48, 584),
    (162, 47, 586),
    (168, 46, 588),
    (174, 44, 589),
    (180, 43, 590),
    (186, 42, 591),
    (192, 41, 592),
    (198, 41, 593),
    (204, 40, 594),
    (210, 39, 594),
    (216, 39, 594),
    (222, 39, 595),
    (228, 38, 595),
    (234, 38, 595),
    (240, 38, 596),
    (246, 38, 596),
    (252, 37, 596),
    (258, 38, 596),
    (264, 38, 596),
    (270, 38, 596),
    (276, 38, 596),
    (282, 38, 596),
    (288, 38, 596),
    (294, 38, 596),
    (300, 38, 596),
    (306, 38, 596),
    (312, 38, 596),
    (318, 38, 596),
    (324, 38, 596),
    (330, 38, 595),
    (336, 38, 595),
    (342, 38, 595),
    (348, 39, 595),
    (354, 39, 594),
    (360, 39, 594),
    (366, 40, 594),
    (372, 41, 593),
    (378, 41, 593),
    (384, 42, 591),
    (390, 43, 590),
    (396, 44, 589),
    (402, 46, 588),
    (408, 47, 586),
    (414, 48, 584),
    (420, 50, 583),
    (426, 52, 580),
    (432, 54, 579),
    (438, 56, 576),
    (444, 59, 573),
    (450, 62, 570),
    (456, 65, 568),
    (462, 68, 564),
    (468, 72, 560),
    (474, 77, 555),
    (480, 81, 552),
    (486, 86, 548),
    (492, 92, 541),
    (498, 98, 537),
    (504, 106, 530),
    (510, 113, 523),
    (516, 122, 514),
    (522, 135, 503),
    (528, 152, 487),
    (534, 179, 454),
    (540, 278, 363),
];

/// The opening's centre, where the radar grid crosses.
pub(crate) const OPENING_CENTRE: (f32, f32) = (317.0, 278.0);

/// Where the television is drawn for a movie area `area`: the whole area
/// for [`TvShape::Wide`], its own shape centred for [`TvShape::Retail`] (or
/// for any area no wider than that shape).
pub(crate) fn tv_rect(area: RectPx, shape: TvShape) -> RectPx {
    let native_w = native_width(area);
    if shape == TvShape::Wide || area.w <= native_w {
        return area;
    }
    RectPx::new(area.x + (area.w - native_w) / 2, area.y, native_w, area.h)
}

/// The width the television keeps its shape at in `rect`'s height.
fn native_width(rect: RectPx) -> i32 {
    (rect.h as f32 * RA2TS_L_W as f32 / RA2TS_L_H as f32).round() as i32
}

/// The window x of the television's native x (0..632) drawn over `tv`: its
/// outer [`TV_EDGE`] at its own scale, the middle stretched over the rest.
pub(crate) fn tv_x(native_x: f32, tv: RectPx) -> f32 {
    let w = RA2TS_L_W as f32;
    let scale = tv.h as f32 / RA2TS_L_H as f32;
    let edge = w * TV_EDGE;
    let (left, width) = (tv.x as f32, tv.w as f32);
    let middle = (width - 2.0 * edge * scale).max(0.0);
    if native_x <= edge {
        left + native_x * scale
    } else if native_x >= w - edge {
        left + width - (w - native_x) * scale
    } else {
        left + edge * scale + (native_x - edge) / (w - 2.0 * edge) * middle
    }
}

/// The picture's opening in a television drawn over `tv`, as horizontal
/// bands `band` window pixels tall, each no wider than the opening is
/// anywhere within it (so no band reaches over the black border).
pub(crate) fn opening_bands(tv: RectPx, band: i32) -> Vec<RectPx> {
    let band = band.max(1);
    let scale = tv.h as f32 / RA2TS_L_H as f32;
    if scale <= 0.0 {
        return Vec::new();
    }
    // The opening's columns at a native row, between the measured rows.
    let at = |native_y: f32| -> Option<(f32, f32)> {
        let next = OPENING_ROWS
            .iter()
            .position(|(y, _, _)| f32::from(*y) >= native_y)?;
        let (y1, l1, r1) = OPENING_ROWS[next];
        if next == 0 {
            return (f32::from(y1) == native_y).then(|| (f32::from(l1), f32::from(r1)));
        }
        let (y0, l0, r0) = OPENING_ROWS[next - 1];
        let t = (native_y - f32::from(y0)) / (f32::from(y1) - f32::from(y0));
        let lerp = |a: u16, b: u16| f32::from(a) + (f32::from(b) - f32::from(a)) * t;
        Some((lerp(l0, l1), lerp(r0, r1)))
    };
    // A band takes the narrower of its top and bottom rows.
    let span = |native_top: f32, native_bottom: f32| {
        let (l0, r0) = at(native_top)?;
        let (l1, r1) = at(native_bottom)?;
        Some((l0.max(l1), r0.min(r1)))
    };
    let first = f32::from(OPENING_ROWS[0].0);
    let last = f32::from(OPENING_ROWS[OPENING_ROWS.len() - 1].0);
    let top = tv.y + (first * scale).ceil() as i32;
    let bottom = tv.y + (last * scale).floor() as i32;
    let mut out = Vec::new();
    let mut y = top;
    while y < bottom {
        let h = band.min(bottom - y);
        let native = |row: i32| (row - tv.y) as f32 / scale;
        if let Some((left, right)) = span(native(y), native(y + h).min(last)) {
            let x0 = tv_x(left, tv).ceil() as i32;
            let x1 = tv_x(right, tv).floor() as i32;
            if x1 > x0 {
                out.push(RectPx::new(x0, y, x1 - x0, h));
            }
        }
        y += h;
    }
    out
}

#[cfg(all(test, tests_ui))]
mod tests {
    use super::*;

    #[test]
    fn the_opening_stays_inside_the_television_and_its_black_border() {
        let tv = RectPx::new(0, 0, 1076, 684);
        let bands = opening_bands(tv, 4);
        assert!(!bands.is_empty());
        let scale = 684.0 / 570.0;
        for band in &bands {
            // The frame and its border are at least 36 native pixels thick
            // at the sides and 20 at the top and bottom.
            assert!(band.x as f32 >= 36.0 * scale, "{band:?}");
            assert!(
                (band.x + band.w) as f32 <= 1076.0 - 36.0 * scale,
                "{band:?}"
            );
            assert!(band.y as f32 >= 20.0 * scale, "{band:?}");
            assert!((band.y + band.h) as f32 <= 545.0 * scale, "{band:?}");
        }
        // The middle rows are widest; the top and bottom rows narrow.
        let widest = bands.iter().map(|b| b.w).max().unwrap();
        assert!(bands[0].w < widest && bands.last().unwrap().w < widest);
    }

    #[test]
    fn a_wide_television_keeps_its_sides_and_stretches_its_middle() {
        let tv = RectPx::new(0, 0, 1076, 684);
        let scale = 684.0 / 570.0;
        assert_eq!(tv_x(0.0, tv), 0.0);
        assert_eq!(tv_x(632.0, tv), 1076.0);
        assert!((tv_x(100.0, tv) - 100.0 * scale).abs() < 0.01);
        assert!((tv_x(600.0, tv) - (1076.0 - 32.0 * scale)).abs() < 0.01);
        // A retail television is its own shape, centred.
        let retail = tv_rect(tv, TvShape::Retail);
        assert_eq!(retail.w, 758);
        assert_eq!(retail.x, (1076 - 758) / 2);
        assert_eq!(tv_rect(tv, TvShape::Wide), tv);
    }

    #[test]
    fn an_unknown_value_reads_as_the_default() {
        assert_eq!(TvShape::from_ini_value("retail"), TvShape::Retail);
        assert_eq!(TvShape::from_ini_value("?"), TvShape::Wide);
        assert_eq!(TvPicture::from_ini_value("radar"), TvPicture::Radar);
        assert_eq!(TvPicture::from_ini_value(""), TvPicture::CrtGrid);
    }
}
