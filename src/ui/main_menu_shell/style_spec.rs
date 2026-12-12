//! VERA: a menu style's layout as data (docs/menu-styles.md). The Modern and
//! Radar styles are INI files built into the game (`menu_modern.ini`, and
//! `menu_radar.ini` written over it): where the panel, the buttons and the
//! logo sit, and how their pictures are sliced. `modern_panel.rs` lays a
//! window out from a [`StyleSpec`]; nothing there names a style.
//!
//! A file never stops the menu: a key that is missing, is no number or is
//! out of range keeps the value under it (the built-in file's, and under
//! that [`StyleSpec::FLOOR`]) and is named in the problems the read returns.
//! Capitals don't count in sections and keys, as in `veraui.ini`.
//!
//! Presentation only: nothing here reaches the simulation or the rules
//! digest.

use std::sync::{LazyLock, PoisonError, RwLock};

use crate::rules::ini_parser::{IniFile, IniSection};

/// ReadString capacity of one value.
const VALUE_CAPACITY: usize = 0x200;
/// The most blips a radar holds; the rest of a longer list are left out.
const MAX_BLIPS: usize = 32;
/// The largest length a file may write, in design or picture pixels.
const FAR: f32 = 8192.0;

/// The window frame's art (`frame.png`): its size, the edges a nine-slice
/// keeps (left, top, right, bottom; the bottom left holds the psi plate),
/// its band's width inside which the battle shows, and how high the psi
/// plate stands from its foot.
#[derive(Debug, Clone, PartialEq)]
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

/// The menu panel's art (`panel.png`): its width, the head and foot a
/// column slice keeps, the heading's box in the head and the buttons'
/// column, in its pixels.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PanelArt {
    pub(crate) width: f32,
    pub(crate) top: f32,
    pub(crate) foot: f32,
    pub(crate) heading: (f32, f32, f32, f32),
    pub(crate) column: (f32, f32),
}

/// Where the panel stands in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PanelHold {
    /// Against the window's left edge, inside the frame.
    Left,
    /// Against the window's right edge, inside the frame.
    Right,
    /// In the window's middle.
    Middle,
}

/// Where the panel and the logo are put: what Edit Style
/// (`app::frontend::menu_edit`) moves and saves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Placement {
    pub(crate) panel_hold: PanelHold,
    /// How far the panel stands from where its hold puts it, right and
    /// down, in design pixels.
    pub(crate) panel_offset: (f32, f32),
    /// How far the logo stands from its place, the same way.
    pub(crate) logo_offset: (f32, f32),
}

/// Where the logo stands once the menu is in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum LogoHold {
    /// Above the panel, its right edge on the panel's, `widen` times the
    /// panel's width at most.
    OverPanel { widen: f32 },
    /// In the window's middle, above the panel.
    Centre,
}

/// How the panel comes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PanelEnter {
    /// It slides in from past the window's edge.
    Slide,
    /// It opens downwards where it stands, its buttons fading in as the
    /// opening reaches them.
    Unfold,
}

/// The lights that run round the frame's grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ScanLights {
    /// How many, evenly apart round the frame; none at 0.
    pub(crate) count: u32,
    /// One round, in milliseconds.
    pub(crate) period_ms: f32,
    /// A light's length as a share of the window's side, 0..=1.
    pub(crate) length: f32,
    pub(crate) color: [f32; 3],
}

/// The chase along the frame's digital bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BarChase {
    /// One run, in milliseconds.
    pub(crate) period_ms: f32,
    pub(crate) segments: u32,
    /// How many segments stay lit behind the head.
    pub(crate) trail: f32,
}

/// The colours of the style's text, each 0..=1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TextColors {
    pub(crate) caption: [f32; 3],
    pub(crate) disabled: [f32; 3],
    pub(crate) status: [f32; 3],
    /// The heading and the version.
    pub(crate) heading: [f32; 3],
}

/// The Radar style's scene (`render::radar_menu`): the sweep, the blips and
/// how bright each layer is. Points and sizes are pixels of the radar's
/// 1920x1080 canvas.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RadarSpec {
    /// One turn of the sweep, clockwise.
    pub(crate) turn_ms: f32,
    /// The compass bearing (degrees, 0 up, clockwise) of the sweep art's
    /// sharp, leading side at rest, and of its brightest ray.
    pub(crate) edge_deg: f32,
    pub(crate) peak_deg: f32,
    pub(crate) blips: Vec<(f32, f32)>,
    /// A blip's dot across, and its pulse ring's widest.
    pub(crate) blip_size: f32,
    pub(crate) pulse_size: f32,
    /// How long a blip stays lit after the sweep passes, and its pulse runs.
    pub(crate) blip_fade_ms: f32,
    pub(crate) pulse_ms: f32,
    /// What a blip keeps between passes, 0..=1.
    pub(crate) blip_rest: f32,
    /// How bright the map, the grid and the sweep are drawn, 0..=1.
    pub(crate) map: f32,
    pub(crate) grid: f32,
    pub(crate) sweep: f32,
    /// The sweep's colour, each 0..=1 (`[Radar] SweepColor=`).
    pub(crate) sweep_color: [f32; 3],
}

/// One menu style's layout and motion. Lengths are design pixels unless a
/// field says they are a picture's; times are milliseconds.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StyleSpec {
    /// The window size the design lengths are written for.
    pub(crate) design: (f32, f32),
    /// The battle the style asks for behind its menus (`[Style] Battle=`,
    /// as `[VERA] MenuDemoMap=` writes one); the player's own pick wins.
    pub(crate) battle: Option<super::MenuBackground>,
    pub(crate) frame: FrameArt,
    pub(crate) panel_art: PanelArt,
    pub(crate) panel_hold: PanelHold,
    /// The panel's and the logo's offsets from where their holds put them
    /// (`[Panel] X=`, `Y=`, `[Logo] X=`, `Y=`), right and down.
    pub(crate) panel_offset: (f32, f32),
    pub(crate) logo_offset: (f32, f32),
    pub(crate) panel_width: f32,
    /// The most of the window's width the panel takes, 0..=1.
    pub(crate) panel_max_width: f32,
    /// Between the frame and the panel.
    pub(crate) margin: f32,
    /// Between the panel's head or foot and the buttons.
    pub(crate) pad: f32,
    pub(crate) button_height: f32,
    pub(crate) button_gap: f32,
    /// The buttons' pictures' height, in their pixels.
    pub(crate) button_art_height: f32,
    /// How much of a button picture's height each of its ends (its caps,
    /// which keep their shape as the button stretches) takes, 0..=0.5.
    pub(crate) button_cap: f32,
    /// Whether the built-in panel and buttons are the see-through glass
    /// ones (Radar's) rather than Steel's; a pack's own pictures replace
    /// either.
    pub(crate) panel_see_through: bool,
    pub(crate) logo_hold: LogoHold,
    /// The room the logo is given over the tallest panel.
    pub(crate) logo_room: f32,
    /// The clear space between the logo and the panel.
    pub(crate) logo_gap: f32,
    /// The most of the window's width the logo takes, 0..=1.
    pub(crate) logo_max_width: f32,
    /// The status help's and the version's line.
    pub(crate) line_height: f32,
    /// The logo and the panel between rest and the menu.
    pub(crate) reveal_ms: f32,
    /// Whether the window frame, its scan lights and its bar are drawn.
    pub(crate) frame_shown: bool,
    /// The frame fading out over a page in its own layout, and back in.
    pub(crate) frame_fade_ms: f32,
    pub(crate) panel_enter: PanelEnter,
    /// A newly opened page's panel coming in.
    pub(crate) page_ms: f32,
    pub(crate) scan_lights: ScanLights,
    pub(crate) bar_chase: BarChase,
    /// Where the logo's middle rests while the menu is hidden, down the
    /// window, 0..=1.
    pub(crate) logo_rest: f32,
    /// The logo settling on a new place (the time constant of its approach).
    pub(crate) logo_glide_ms: f32,
    pub(crate) text: TextColors,
    /// The radar scene, drawn by the styles that start from Radar.
    pub(crate) radar: RadarSpec,
}

static MODERN_INI: LazyLock<IniFile> = LazyLock::new(|| parse(include_bytes!("menu_modern.ini")));
static RADAR_INI: LazyLock<IniFile> = LazyLock::new(|| parse(include_bytes!("menu_radar.ini")));
static MODERN: LazyLock<StyleSpec> = LazyLock::new(|| built_in(&[&MODERN_INI]));
static RADAR: LazyLock<StyleSpec> = LazyLock::new(|| built_in(&[&MODERN_INI, &RADAR_INI]));

/// The selected style's layout with its pack's own `menu.ini` written over
/// the built-in files ([`StyleSpec::set_own`]); None while no pack writes
/// one. Derived from the pack's file alone, which `render::menu_pack` owns:
/// `set_own` is its only writer and replaces it whole whenever that file
/// changes. Each replacement is leaked so that a layout can hold it
/// (`ModernPanelLayout::spec`), but only once per distinct layout
/// ([`LEAKED`]): the folder is read again whenever any of its files is
/// saved, and a picture saved over and over leaves the layout as it was.
static OWN: RwLock<Option<(super::MenuStyle, &'static StyleSpec)>> = RwLock::new(None);

/// Every layout [`StyleSpec::set_own`] has leaked, for a layout equal to
/// one of them to reuse it. Bounded by the distinct layouts a session
/// writes; [`MAX_LEAKED`] at most are compared.
static LEAKED: std::sync::Mutex<Vec<&'static StyleSpec>> = std::sync::Mutex::new(Vec::new());
/// The most leaked layouts compared against a new one.
const MAX_LEAKED: usize = 64;

/// The placement being tried in Edit Style, in place of the selected
/// style's own, while the player drags: plain numbers, replaced whole by
/// `app::frontend::menu_edit` (its only writer) and cleared when the edit
/// ends. None outside an edit, which is every player's game.
static EDIT: RwLock<Option<Placement>> = RwLock::new(None);

/// `LoadFromStraw` drops a last line that has no line break.
fn parse(bytes: &[u8]) -> IniFile {
    let mut complete = Vec::with_capacity(bytes.len() + 1);
    complete.extend_from_slice(bytes);
    complete.push(b'\n');
    IniFile::from_bytes(&complete).unwrap_or_else(|_| IniFile::empty())
}

fn built_in(files: &[&IniFile]) -> StyleSpec {
    let (spec, problems) = StyleSpec::read(files);
    debug_assert!(problems.is_empty(), "{problems:?}");
    spec
}

/// A key a file wrote that could not be used, as the log names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SpecProblem {
    pub(crate) section: &'static str,
    pub(crate) key: &'static str,
    pub(crate) text: String,
}

impl std::fmt::Display for SpecProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "[{}] {}={}: not a value this key takes, ignored",
            self.section, self.key, self.text
        )
    }
}

impl StyleSpec {
    /// What stands under every file: a layout that draws with no file at
    /// all. The built-in files write every key over it.
    const FLOOR: Self = Self {
        design: (1280.0, 720.0),
        battle: None,
        frame: FrameArt {
            size: (1280.0, 720.0),
            edges: [0.0; 4],
            band: 0.0,
            plate: 0.0,
            grid: (0.0, 0.0),
            bar: (0.0, 0.0, 0.0, 0.0),
            bar_period: 1.0,
        },
        panel_art: PanelArt {
            width: 380.0,
            top: 0.0,
            foot: 0.0,
            heading: (0.0, 0.0, 0.0, 0.0),
            column: (0.0, 380.0),
        },
        panel_hold: PanelHold::Right,
        panel_offset: (0.0, 0.0),
        logo_offset: (0.0, 0.0),
        panel_width: 380.0,
        panel_max_width: 0.46,
        margin: 14.0,
        pad: 6.0,
        button_height: 40.0,
        button_gap: 6.0,
        button_art_height: 40.0,
        button_cap: 0.3,
        panel_see_through: false,
        logo_hold: LogoHold::OverPanel { widen: 1.0 },
        logo_room: 190.0,
        logo_gap: 26.0,
        logo_max_width: 0.5,
        line_height: 20.0,
        reveal_ms: 650.0,
        frame_shown: true,
        frame_fade_ms: 400.0,
        panel_enter: PanelEnter::Slide,
        page_ms: 450.0,
        scan_lights: ScanLights {
            count: 0,
            period_ms: 7000.0,
            length: 0.16,
            color: [1.0; 3],
        },
        bar_chase: BarChase {
            period_ms: 1800.0,
            segments: 1,
            trail: 1.0,
        },
        logo_rest: 0.47,
        logo_glide_ms: 90.0,
        text: TextColors {
            caption: [1.0; 3],
            disabled: [0.6; 3],
            status: [1.0; 3],
            heading: [1.0; 3],
        },
        radar: RadarSpec {
            turn_ms: 4500.0,
            edge_deg: 242.0,
            peak_deg: 232.0,
            blips: Vec::new(),
            blip_size: 20.0,
            pulse_size: 120.0,
            blip_fade_ms: 1600.0,
            pulse_ms: 1400.0,
            blip_rest: 0.12,
            map: 0.85,
            grid: 0.9,
            sweep: 0.85,
            sweep_color: [1.0, 0.0, 0.0],
        },
    };

    /// The layout of a style with VERA's panel (`MenuStyle::modern_panel`):
    /// its pack's own where one is set ([`Self::set_own`]), else the one the
    /// game ships, Radar's or, for every other style, Modern's.
    pub(crate) fn of(style: super::MenuStyle) -> &'static Self {
        let own = *OWN.read().unwrap_or_else(PoisonError::into_inner);
        match own {
            Some((owner, spec)) if owner == style => spec,
            _ => Self::built_in(style),
        }
    }

    /// Where this layout puts the panel and the logo: Edit Style's while
    /// an edit is under way ([`Self::set_edit`]), else its own.
    pub(crate) fn placement(&self) -> Placement {
        let edit = *EDIT.read().unwrap_or_else(PoisonError::into_inner);
        edit.unwrap_or_else(|| self.own_placement())
    }

    /// Where this layout's own keys put the panel and the logo.
    pub(crate) fn own_placement(&self) -> Placement {
        Placement {
            panel_hold: self.panel_hold,
            panel_offset: self.panel_offset,
            logo_offset: self.logo_offset,
        }
    }

    /// Try `placement` in place of the selected style's own (Edit Style),
    /// or with None go back to the style's.
    pub(crate) fn set_edit(placement: Option<Placement>) {
        *EDIT.write().unwrap_or_else(PoisonError::into_inner) = placement;
    }

    /// `style`'s layout from the files built into the game.
    pub(crate) fn built_in(style: super::MenuStyle) -> &'static Self {
        match style {
            super::MenuStyle::Radar => &RADAR,
            _ => &MODERN,
        }
    }

    /// What a pack's `menu.ini` (`file`, its bytes) says of itself: the
    /// built-in style it starts from (`[Style] Base=Steel` or `Radar`;
    /// Steel without one) and its name for Options (`[Style] Name=`).
    pub(crate) fn pack_heading(file: &[u8]) -> (super::MenuStyle, Option<String>) {
        let own = parse(file);
        let mut reader = Reader {
            files: &[&own],
            problems: Vec::new(),
        };
        let base = reader
            .word(
                "Style",
                "Base",
                &[
                    ("Steel", super::MenuStyle::Steel),
                    ("Radar", super::MenuStyle::Radar),
                    // The name Steel had before.
                    ("Modern", super::MenuStyle::Steel),
                ],
            )
            .unwrap_or(super::MenuStyle::Steel);
        let name = reader
            .texts("Style", "Name")
            .into_iter()
            .map(|name| name.trim().to_owned())
            .find(|name| !name.is_empty() && name.chars().count() <= 48);
        (base, name)
    }

    /// Write `style`'s pack's own `menu.ini` (`file`, its bytes) over the
    /// built-in layout, or go back to the built-in one with None. Returns
    /// what in the file could not be used; the rest of it holds.
    pub(crate) fn set_own(style: super::MenuStyle, file: Option<&[u8]>) -> Vec<SpecProblem> {
        let (own, problems) = match file {
            Some(bytes) => {
                let (spec, problems) = Self::read_own(style, bytes);
                (Some((style, Self::interned(spec))), problems)
            }
            None => (None, Vec::new()),
        };
        *OWN.write().unwrap_or_else(PoisonError::into_inner) = own;
        problems
    }

    /// `spec` for the life of the process: a layout leaked before that is
    /// equal to it, or else `spec` leaked now.
    pub(crate) fn interned(spec: Self) -> &'static Self {
        let mut leaked = LEAKED.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(same) = leaked.iter().rev().find(|old| ***old == spec) {
            return same;
        }
        let spec: &'static Self = Box::leak(Box::new(spec));
        if leaked.len() >= MAX_LEAKED {
            leaked.remove(0);
        }
        leaked.push(spec);
        spec
    }

    /// The layout a pack's own `menu.ini` (`file`, its bytes) gives when
    /// written over `style`'s built-in one, with what in it could not be
    /// used.
    pub(crate) fn read_own(style: super::MenuStyle, file: &[u8]) -> (Self, Vec<SpecProblem>) {
        let own = parse(file);
        match style {
            super::MenuStyle::Radar => Self::read(&[&MODERN_INI, &RADAR_INI, &own]),
            _ => Self::read(&[&MODERN_INI, &own]),
        }
    }

    /// The layout `files` write, each over the one before it, with what
    /// could not be used.
    pub(crate) fn read(files: &[&IniFile]) -> (Self, Vec<SpecProblem>) {
        let mut spec = Self::FLOOR;
        let mut reader = Reader {
            files,
            problems: Vec::new(),
        };
        let r = &mut reader;
        if let Some([w, h]) = r.lengths("Style", "Design", 1.0) {
            spec.design = (w, h);
        }

        if let Some(battle) = r.pick("Style", "Battle", |text| {
            Some(super::MenuBackground::from_ini_value(text))
                .filter(|battle| *battle != super::MenuBackground::Off)
        }) {
            spec.battle = Some(battle);
        }

        let frame = &mut spec.frame;
        if let Some([w, h]) = r.lengths("Frame", "Size", 1.0) {
            frame.size = (w, h);
        }
        r.set(&mut frame.edges, |r| r.lengths("Frame", "Slice", 0.0));
        r.set(&mut frame.band, |r| r.length("Frame", "Band", 0.0));
        r.set(&mut frame.plate, |r| r.length("Frame", "Plate", 0.0));
        if let Some([from, to]) = r.lengths("Frame", "Grid", 0.0) {
            frame.grid = (from, to);
        }
        if let Some([x, y, w, h]) = r.lengths("Frame", "Bar", 0.0) {
            frame.bar = (x, y, w, h);
        }
        r.set(&mut frame.bar_period, |r| r.length("Frame", "Stripes", 0.5));

        let art = &mut spec.panel_art;
        r.set(&mut art.width, |r| r.length("Panel", "ArtWidth", 1.0));
        if let Some([_, top, _, foot]) = r.lengths("Panel", "Slice", 0.0) {
            (art.top, art.foot) = (top, foot);
        }
        if let Some([x0, y0, x1, y1]) = r.lengths("Panel", "Heading", 0.0) {
            art.heading = (x0, y0, x1, y1);
        }
        if let Some([x0, x1]) = r.lengths("Panel", "Column", 0.0) {
            art.column = (x0, x1);
        }
        r.set(&mut spec.panel_see_through, |r| {
            r.yes_no("Panel", "SeeThrough")
        });
        r.set(&mut spec.panel_hold, |r| {
            r.word(
                "Panel",
                "Hold",
                &[
                    ("Left", PanelHold::Left),
                    ("Right", PanelHold::Right),
                    ("Middle", PanelHold::Middle),
                ],
            )
        });
        r.set(&mut spec.panel_offset.0, |r| r.offset("Panel", "X"));
        r.set(&mut spec.panel_offset.1, |r| r.offset("Panel", "Y"));
        r.set(&mut spec.logo_offset.0, |r| r.offset("Logo", "X"));
        r.set(&mut spec.logo_offset.1, |r| r.offset("Logo", "Y"));
        r.set(&mut spec.panel_width, |r| r.length("Panel", "Width", 1.0));
        r.set(&mut spec.panel_max_width, |r| {
            r.share("Panel", "MaxWidth", 1.0)
        });
        r.set(&mut spec.margin, |r| r.length("Panel", "Margin", 0.0));
        r.set(&mut spec.pad, |r| r.length("Panel", "Pad", 0.0));

        r.set(&mut spec.button_height, |r| {
            r.length("Buttons", "RowHeight", 1.0)
        });
        r.set(&mut spec.button_gap, |r| r.length("Buttons", "Gap", 0.0));
        r.set(&mut spec.button_art_height, |r| {
            r.length("Buttons", "ArtHeight", 1.0)
        });
        r.set(&mut spec.button_cap, |r| r.share("Buttons", "Cap", 0.5));

        // `Widen` is OverPanel's alone; it is read whichever the file holds
        // to, so a file may write it before `Hold`.
        let widen = r.share("Logo", "Widen", 8.0).map(|widen| widen.max(1.0));
        let over_panel = LogoHold::OverPanel {
            widen: widen.unwrap_or(match Self::FLOOR.logo_hold {
                LogoHold::OverPanel { widen } => widen,
                LogoHold::Centre => 1.0,
            }),
        };
        r.set(&mut spec.logo_hold, |r| {
            r.word(
                "Logo",
                "Hold",
                &[("OverPanel", over_panel), ("Centre", LogoHold::Centre)],
            )
        });
        r.set(&mut spec.logo_room, |r| r.length("Logo", "Room", 0.0));
        r.set(&mut spec.logo_gap, |r| r.length("Logo", "Gap", 0.0));
        r.set(&mut spec.logo_max_width, |r| {
            r.share("Logo", "MaxWidth", 1.0)
        });

        r.set(&mut spec.line_height, |r| {
            r.length("Text", "LineHeight", 1.0)
        });

        // Motion. A time is at least a millisecond, so nothing divides by
        // zero; a file wanting no motion writes 1.
        r.set(&mut spec.reveal_ms, |r| r.length("Style", "Reveal", 1.0));
        r.set(&mut spec.frame_shown, |r| r.yes_no("Frame", "Show"));
        r.set(&mut spec.frame_fade_ms, |r| r.length("Frame", "Fade", 1.0));
        r.set(&mut spec.panel_enter, |r| {
            r.word(
                "Panel",
                "Enter",
                &[("Slide", PanelEnter::Slide), ("Unfold", PanelEnter::Unfold)],
            )
        });
        r.set(&mut spec.page_ms, |r| r.length("Panel", "PageTime", 1.0));
        let scan = &mut spec.scan_lights;
        r.set(&mut scan.count, |r| r.count("ScanLights", "Count", 0, 16));
        r.set(&mut scan.period_ms, |r| {
            r.length("ScanLights", "Period", 1.0)
        });
        r.set(&mut scan.length, |r| r.share("ScanLights", "Length", 1.0));
        r.set(&mut scan.color, |r| r.color("ScanLights", "Color"));
        let bar = &mut spec.bar_chase;
        r.set(&mut bar.period_ms, |r| r.length("BarChase", "Period", 1.0));
        r.set(&mut bar.segments, |r| {
            r.count("BarChase", "Segments", 1, 64)
        });
        r.set(&mut bar.trail, |r| r.length("BarChase", "Trail", 0.5));
        r.set(&mut spec.logo_rest, |r| r.share("Logo", "Rest", 1.0));
        r.set(&mut spec.logo_glide_ms, |r| r.length("Logo", "Glide", 1.0));
        let text = &mut spec.text;
        r.set(&mut text.caption, |r| r.color("Text", "Caption"));
        r.set(&mut text.disabled, |r| r.color("Text", "Disabled"));
        r.set(&mut text.status, |r| r.color("Text", "Status"));
        r.set(&mut text.heading, |r| r.color("Text", "Heading"));

        let radar = &mut spec.radar;
        r.set(&mut radar.turn_ms, |r| r.length("Radar", "Turn", 1.0));
        r.set(&mut radar.edge_deg, |r| r.degrees("Radar", "Edge"));
        r.set(&mut radar.peak_deg, |r| r.degrees("Radar", "Peak"));
        r.set(&mut radar.blips, |r| r.points("Radar", "Blips"));
        r.set(&mut radar.blip_size, |r| r.length("Radar", "BlipSize", 1.0));
        r.set(&mut radar.pulse_size, |r| {
            r.length("Radar", "PulseSize", 1.0)
        });
        r.set(&mut radar.blip_fade_ms, |r| {
            r.length("Radar", "BlipFade", 1.0)
        });
        r.set(&mut radar.pulse_ms, |r| r.length("Radar", "Pulse", 1.0));
        r.set(&mut radar.blip_rest, |r| r.share("Radar", "BlipRest", 1.0));
        r.set(&mut radar.map, |r| r.share("Radar", "Map", 1.0));
        r.set(&mut radar.grid, |r| r.share("Radar", "Grid", 1.0));
        r.set(&mut radar.sweep, |r| r.share("Radar", "Sweep", 1.0));
        r.set(&mut radar.sweep_color, |r| r.color("Radar", "SweepColor"));
        (spec, reader.problems)
    }
}

/// Reads keys from layered files, the last file that wrote a usable value
/// winning.
struct Reader<'a> {
    files: &'a [&'a IniFile],
    problems: Vec<SpecProblem>,
}

impl Reader<'_> {
    fn set<T>(&mut self, slot: &mut T, read: impl FnOnce(&mut Self) -> Option<T>) {
        if let Some(value) = read(self) {
            *slot = value;
        }
    }

    /// `key`'s text in `section` of each file that writes it, the last
    /// file's first.
    fn texts(&self, section: &str, key: &str) -> Vec<String> {
        self.files
            .iter()
            .rev()
            .filter_map(|file| {
                let name = file
                    .section_names()
                    .into_iter()
                    .find(|name| name.eq_ignore_ascii_case(section))?;
                let section: &IniSection = file.section(name)?;
                let key = section.keys().find(|k| k.eq_ignore_ascii_case(key))?;
                Some(section.read_string(key, "", VALUE_CAPACITY))
            })
            .collect()
    }

    /// The first of `key`'s values `parse` takes; each one before it that
    /// it does not is a problem.
    fn pick<T>(
        &mut self,
        section: &'static str,
        key: &'static str,
        parse: impl Fn(&str) -> Option<T>,
    ) -> Option<T> {
        for text in self.texts(section, key) {
            match parse(text.trim()) {
                Some(value) => return Some(value),
                None => self.problems.push(SpecProblem { section, key, text }),
            }
        }
        None
    }

    /// One length of at least `min`.
    fn length(&mut self, section: &'static str, key: &'static str, min: f32) -> Option<f32> {
        self.pick(section, key, |text| number(text).filter(|v| *v >= min))
    }

    /// `N` lengths of at least `min`, between commas.
    fn lengths<const N: usize>(
        &mut self,
        section: &'static str,
        key: &'static str,
        min: f32,
    ) -> Option<[f32; N]> {
        self.pick(section, key, |text| {
            let mut out = [0.0; N];
            let mut parts = text.split(',');
            for slot in &mut out {
                *slot = number(parts.next()?.trim()).filter(|v| *v >= min)?;
            }
            parts.next().is_none().then_some(out)
        })
    }

    /// A share written as a percentage (`46%`), up to `max` (1 is 100%).
    fn share(&mut self, section: &'static str, key: &'static str, max: f32) -> Option<f32> {
        self.pick(section, key, |text| {
            let share = number(text.strip_suffix('%')?.trim_end())? / 100.0;
            (share > 0.0 && share <= max).then_some(share)
        })
    }

    /// An offset: a length, with a minus sign before it for left or up.
    fn offset(&mut self, section: &'static str, key: &'static str) -> Option<f32> {
        self.pick(section, key, |text| match text.strip_prefix('-') {
            Some(rest) => number(rest).map(|value| -value),
            None => number(text),
        })
    }

    /// A compass bearing in degrees, under 360.
    fn degrees(&mut self, section: &'static str, key: &'static str) -> Option<f32> {
        self.pick(section, key, |text| number(text).filter(|v| *v < 360.0))
    }

    /// Points, each `x,y`, with spaces between them: at least one, and the
    /// first [`MAX_BLIPS`] of a longer list.
    fn points(&mut self, section: &'static str, key: &'static str) -> Option<Vec<(f32, f32)>> {
        self.pick(section, key, |text| {
            let points: Option<Vec<(f32, f32)>> = text
                .split_ascii_whitespace()
                .take(MAX_BLIPS)
                .map(|point| {
                    let (x, y) = point.split_once(',')?;
                    Some((number(x)?, number(y)?))
                })
                .collect();
            points.filter(|points| !points.is_empty())
        })
    }

    /// A whole number in `min..=max`.
    fn count(
        &mut self,
        section: &'static str,
        key: &'static str,
        min: u32,
        max: u32,
    ) -> Option<u32> {
        self.pick(section, key, |text| {
            let digits = text.len() <= 3 && text.bytes().all(|byte| byte.is_ascii_digit());
            let value = text.parse::<u32>().ok().filter(|_| digits)?;
            (min..=max).contains(&value).then_some(value)
        })
    }

    /// A colour: red, green and blue, each a whole number up to 255.
    fn color(&mut self, section: &'static str, key: &'static str) -> Option<[f32; 3]> {
        self.pick(section, key, |text| {
            let mut out = [0.0; 3];
            let mut parts = text.split(',');
            for slot in &mut out {
                let part = parts.next()?.trim();
                let digits = part.len() <= 3 && part.bytes().all(|byte| byte.is_ascii_digit());
                let value = part.parse::<u32>().ok().filter(|v| digits && *v <= 255)?;
                *slot = value as f32 / 255.0;
            }
            parts.next().is_none().then_some(out)
        })
    }

    /// Yes or no, as the game's INI files write them.
    fn yes_no(&mut self, section: &'static str, key: &'static str) -> Option<bool> {
        self.word(
            section,
            key,
            &[
                ("yes", true),
                ("true", true),
                ("1", true),
                ("no", false),
                ("false", false),
                ("0", false),
            ],
        )
    }

    /// One of `words`, whatever its capitals.
    fn word<T: Copy>(
        &mut self,
        section: &'static str,
        key: &'static str,
        words: &[(&str, T)],
    ) -> Option<T> {
        self.pick(section, key, |text| {
            words
                .iter()
                .find(|(word, _)| word.eq_ignore_ascii_case(text))
                .map(|(_, value)| *value)
        })
    }
}

/// A length: up to five digits, with up to three more after one point.
/// Anything else (a sign, an exponent, a word) is no number, so a typing
/// mistake is reported instead of read as zero.
fn number(text: &str) -> Option<f32> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let digits = |part: &str, most: usize| {
        part.len() <= most && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    if whole.is_empty() || !digits(whole, 5) || !digits(fraction, 3) {
        return None;
    }
    if text.contains('.') && fraction.is_empty() {
        return None;
    }
    let scale = [1.0, 10.0, 100.0, 1000.0][fraction.len()];
    let value =
        whole.parse::<u32>().ok()? as f32 + fraction.parse::<u32>().unwrap_or(0) as f32 / scale;
    (value <= FAR).then_some(value)
}

#[cfg(all(test, tests_ui))]
mod tests {
    use super::*;

    /// A pack that moves its panel and writes one offset that is no number.
    const MOVED: &str = "[Panel]\nHold=left\nX=-120\nY=40.5\n[Logo]\nX=-\n";

    #[test]
    fn the_built_in_files_read_without_a_problem_and_radar_writes_over_modern() {
        for files in [&[&*MODERN_INI][..], &[&*MODERN_INI, &*RADAR_INI][..]] {
            assert_eq!(StyleSpec::read(files).1, []);
        }
        let (modern, radar) = (
            StyleSpec::of(crate::ui::main_menu_shell::MenuStyle::Steel),
            StyleSpec::of(crate::ui::main_menu_shell::MenuStyle::Radar),
        );
        assert_eq!(modern.frame.edges, [320.0, 110.0, 320.0, 110.0]);
        assert_eq!(modern.frame.bar_period, 6.5);
        assert_eq!(
            (modern.panel_art.top, modern.panel_art.foot),
            (222.0, 109.0)
        );
        assert_eq!(modern.panel_max_width, 0.46);
        assert_eq!(modern.logo_hold, LogoHold::OverPanel { widen: 1.35 });
        // Radar changes five keys and keeps every other of Modern's.
        assert_eq!(
            (radar.panel_hold, radar.panel_width, radar.button_height),
            (PanelHold::Middle, 300.0, 36.0)
        );
        assert_eq!(
            (radar.logo_hold, radar.logo_max_width),
            (LogoHold::Centre, 0.6)
        );
        assert_eq!(radar.frame, modern.frame);
        assert_eq!(radar.panel_art, modern.panel_art);
        // Motion: Modern's frame shows and its panel slides; Radar has no
        // frame and its panel unfolds.
        assert_eq!(
            (modern.frame_shown, modern.panel_enter),
            (true, PanelEnter::Slide)
        );
        assert_eq!(
            (radar.frame_shown, radar.panel_enter),
            (false, PanelEnter::Unfold)
        );
        assert_eq!((modern.logo_rest, radar.logo_rest), (0.47, 0.5));
        assert_eq!(modern.scan_lights.count, 2);
        assert_eq!(modern.text.heading, [1.0, 214.0 / 255.0, 64.0 / 255.0]);
        assert_eq!(radar.scan_lights, modern.scan_lights);
        // Radar's scene: its ten blips and its turn.
        assert_eq!(radar.radar.blips.len(), 10);
        assert_eq!(radar.radar.blips[0], (709.0, 840.0));
        assert_eq!((radar.radar.turn_ms, radar.radar.edge_deg), (4500.0, 242.0));
        assert_eq!((radar.radar.blip_rest, radar.radar.map), (0.12, 0.85));
        // Radar's panel is see-through glass, Modern's steel; both keep the
        // red sweep and the same button caps.
        assert_eq!(
            (modern.panel_see_through, radar.panel_see_through),
            (false, true)
        );
        assert_eq!(radar.radar.sweep_color, [1.0, 0.0, 0.0]);
        assert_eq!((modern.button_cap, radar.button_cap), (0.3, 0.3));
    }

    #[test]
    fn a_pack_colours_its_sweep_sets_its_button_caps_and_its_glass() {
        let own = IniFile::from_str(
            "[Radar]
SweepColor=0,255,51
[Buttons]
Cap=25%
[Panel]
SeeThrough=yes
",
        );
        let (spec, problems) = StyleSpec::read(&[&MODERN_INI, &own]);
        assert_eq!(problems, []);
        assert_eq!(spec.radar.sweep_color, [0.0, 1.0, 51.0 / 255.0]);
        assert_eq!((spec.button_cap, spec.panel_see_through), (0.25, true));
        // A cap over half the button's height leaves no middle, so it is
        // refused and the one under it stays.
        let wide = IniFile::from_str(
            "[Buttons]
Cap=60%
",
        );
        let (spec, problems) = StyleSpec::read(&[&MODERN_INI, &wide]);
        assert_eq!(spec.button_cap, 0.3);
        assert_eq!(problems.len(), 1);
    }

    #[test]
    fn a_layout_saved_again_unchanged_reuses_the_one_kept_before() {
        let (spec, _) = StyleSpec::read(&[
            &MODERN_INI,
            &IniFile::from_str(
                "[Panel]
Width=333
",
            ),
        ]);
        let first = StyleSpec::interned(spec.clone());
        let again = StyleSpec::interned(spec.clone());
        assert!(std::ptr::eq(first, again));
        let mut other = spec;
        other.panel_width = 334.0;
        assert!(!std::ptr::eq(first, StyleSpec::interned(other)));
    }

    #[test]
    fn a_pack_names_its_base_style_and_its_row_in_options() {
        use crate::ui::main_menu_shell::MenuStyle;
        assert_eq!(
            StyleSpec::pack_heading(b"[style]\nbase=radar\nName=Blue steel\n"),
            (MenuStyle::Radar, Some("Blue steel".to_owned()))
        );
        // Without a base, or with one that is no style with a panel: Modern.
        assert_eq!(
            StyleSpec::pack_heading(b"[Panel]\nWidth=300\n"),
            (MenuStyle::Steel, None)
        );
        assert_eq!(
            StyleSpec::pack_heading(b"[Style]\nBase=Classic\n").0,
            MenuStyle::Steel
        );
        // A style may name the battle behind its menus, a map of its own too.
        let own = IniFile::from_str("[Style]\nBattle=Invasion,Map:steel.map\n");
        let battle = StyleSpec::read(&[&MODERN_INI, &own]).0.battle;
        assert_eq!(
            battle,
            Some(super::super::MenuBackground::List(vec![
                super::super::MenuBackground::Invasion,
                super::super::MenuBackground::Map("steel.map".to_owned()),
            ]))
        );
        assert_eq!(StyleSpec::built_in(MenuStyle::Steel).battle, None);
    }

    #[test]
    fn a_value_a_key_does_not_take_keeps_the_one_under_it_and_is_reported() {
        let own = IniFile::from_str(
            "[panel]\nwidth=420\nHold=Sideways\nMaxWidth=460\n[Buttons]\nRowHeight=-4\nGap=1e3\n\
             [Frame]\nSlice=1,2,3\nShow=maybe\n[ScanLights]\nCount=99\nColor=300,0,0\n\
             [Style]\nReveal=0\n[Radar]\nBlips=10,20 x,5\nEdge=400\n",
        );
        let (spec, problems) = StyleSpec::read(&[&MODERN_INI, &own]);
        let modern = StyleSpec::of(crate::ui::main_menu_shell::MenuStyle::Steel);
        // Capitals don't count, and a good value is taken.
        assert_eq!(spec.panel_width, 420.0);
        assert_eq!(spec.panel_hold, modern.panel_hold);
        // An offset may be to the left or up; a bare sign is no number.
        let moved = IniFile::from_str(MOVED);
        let (placed, refused) = StyleSpec::read(&[&MODERN_INI, &moved]);
        assert_eq!(
            (placed.panel_hold, placed.panel_offset, placed.logo_offset),
            (PanelHold::Left, (-120.0, 40.5), (0.0, 0.0))
        );
        assert_eq!(refused.len(), 1);
        assert_eq!(spec.panel_max_width, modern.panel_max_width);
        assert_eq!(spec.button_height, modern.button_height);
        assert_eq!(spec.button_gap, modern.button_gap);
        assert_eq!(spec.frame.edges, modern.frame.edges);
        assert_eq!(spec.frame_shown, modern.frame_shown);
        assert_eq!(spec.scan_lights, modern.scan_lights);
        assert_eq!(spec.reveal_ms, modern.reveal_ms);
        let keys: Vec<_> = problems.iter().map(|p| (p.section, p.key)).collect();
        assert_eq!(
            keys,
            [
                ("Frame", "Slice"),
                ("Panel", "Hold"),
                ("Panel", "MaxWidth"),
                ("Buttons", "RowHeight"),
                ("Buttons", "Gap"),
                ("Style", "Reveal"),
                ("Frame", "Show"),
                ("ScanLights", "Count"),
                ("ScanLights", "Color"),
                ("Radar", "Edge"),
                ("Radar", "Blips"),
            ]
        );
    }
}
