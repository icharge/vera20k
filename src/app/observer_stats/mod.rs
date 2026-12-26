//! The match statistics of an observer, after OpenRA's observer UI
//! (`mods/ra/chrome/ingame-observer.yaml`, `ObserverStatsLogic`,
//! `ObserverProductionIconsWidget`, `LineGraphWidget`, `PlayerStatistics`):
//! while this game watches a match, sits in it as an observer or plays a
//! replay (`MatchState::shows_statistics`), a small button at the battlefield's top left, which opens a list, and the keys F1 none, F2
//! basic, F3 economy, F4 production, F5 support powers, F6 combat, F7 army,
//! F8/F9 the economy and army graphs choose a table in OpenRA's row layout.
//! The economy graph draws one figure of the table, picked above it or with F8
//! again.
//!
//! The figures are the simulation crate's ([`MatchTotals`]). A replay's are
//! known for every second of the match ahead of time, so the tables follow
//! its timeline, also while it is dragged; a live match is followed here from
//! frame to frame.
//!
//! Presentation only: the simulation and saves are untouched. Flags come from
//! the skirmish PCXs (cameo atlas `flag()`), cameos draw at 55x44 with a
//! radial build clock and the m:ss left.

use std::collections::HashMap;
use std::sync::Arc;

use winit::keyboard::KeyCode;

use self::panel_overlay::{OverlayPanel, PanelImage, PanelQuad, PanelText};

pub(crate) mod panel_overlay;
use crate::app::match_diagnostics::MatchDiagnosticsState;
use crate::i18n::tr;
use crate::map::entities::EntityCategory;
use crate::map::houses::HouseColorMap;
use crate::render::bit_font::BitFont;
use crate::render::sidebar_cameo_atlas::SidebarCameoAtlas;
use crate::sim::intern::InternedId;
use crate::sim::replay::{HouseTotals, MatchTally, MatchTotals};
use crate::sim::runtime::SimRuntime;

/// The frames in one second of a superweapon's countdown, as in the game's own
/// timers (`presentation::super_timers`) at any game speed.
const COUNTDOWN_FRAMES_PER_SECOND: u32 = 15;
/// Graph samples every 30 seconds, as OpenRA's.
pub(crate) const SAMPLE_SECONDS: usize = 30;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Tab {
    #[default]
    None,
    Basic,
    Economy,
    Production,
    SupportPowers,
    Combat,
    Army,
    EconomyGraph,
    ArmyGraph,
}

impl Tab {
    const ALL: [Tab; 9] = [
        Tab::None,
        Tab::Basic,
        Tab::Economy,
        Tab::Production,
        Tab::SupportPowers,
        Tab::Combat,
        Tab::Army,
        Tab::EconomyGraph,
        Tab::ArmyGraph,
    ];

    /// Its name in the list.
    fn label(self) -> &'static str {
        match self {
            Tab::None => "VERA:StatsNone",
            Tab::Basic => "VERA:StatsBasic",
            Tab::Economy => "VERA:StatsEconomy",
            Tab::Production => "VERA:StatsProduction",
            Tab::SupportPowers => "VERA:StatsSuperweapons",
            Tab::Combat => "VERA:StatsCombat",
            Tab::Army => "VERA:StatsArmy",
            Tab::EconomyGraph => "VERA:StatsEconomyGraph",
            Tab::ArmyGraph => "VERA:StatsArmyGraph",
        }
    }

    fn key(code: KeyCode) -> Option<Tab> {
        Some(match code {
            KeyCode::F1 => Tab::None,
            KeyCode::F2 => Tab::Basic,
            KeyCode::F3 => Tab::Economy,
            KeyCode::F4 => Tab::Production,
            KeyCode::F5 => Tab::SupportPowers,
            KeyCode::F6 => Tab::Combat,
            KeyCode::F7 => Tab::Army,
            KeyCode::F8 => Tab::EconomyGraph,
            KeyCode::F9 => Tab::ArmyGraph,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug)]
enum Hit {
    /// Open or close the list.
    List,
    Tab(Tab),
    /// Draw this one of [`GRAPHED`].
    Figure(usize),
}

/// The observer's statistics panel: the table shown, the open list, the
/// cursor and the last drawn panel's click targets (window pixels), and
/// the match statistics tracker. The match state owns one.
#[derive(Default)]
pub(crate) struct ObserverStats {
    active: bool,
    tab: Tab,
    /// The economy graph's figure, one of [`GRAPHED`].
    figure: usize,
    /// Whether the list is open.
    open: bool,
    /// Whether the button was last drawn wide: it stays so while the cursor
    /// is on any part of it.
    wide: bool,
    cursor: (f32, f32),
    hits: Vec<([f32; 4], Hit)>,
    captured_press: bool,
    /// Bottom edge of the last drawn panel in window pixels, with an open
    /// list, or `0.0` when hidden.
    window_bottom: f32,
    live: Live,
    icons: Icons,
    /// The panel's GPU side.
    painter: panel_overlay::PanelPainter,
}

/// What the panel reads of the match: its simulation, the Houses' colours
/// and the cameo atlas (cameos and flags).
#[derive(Clone, Copy)]
pub(crate) struct MatchView<'a> {
    pub(crate) runtime: Option<&'a SimRuntime>,
    pub(crate) house_colors: &'a HouseColorMap,
    pub(crate) cameos: Option<&'a SidebarCameoAtlas>,
    /// The players' names, and a replay's timeline.
    pub(crate) diagnostics: &'a MatchDiagnosticsState,
    /// The seconds on the live match's clock, which the sidebar shows.
    pub(crate) clock: usize,
    /// How long a live match's frame lasts; `None` at unlimited speed.
    pub(crate) frame_ms: Option<f32>,
}

impl MatchView<'_> {
    /// `frames` of this match in whole seconds, rounded up: at the speed that
    /// a live match is played at, or on a replay's timeline.
    fn seconds(&self, frames: u32) -> u32 {
        let replay = self.diagnostics.replay_time();
        let frame_ms = replay.map_or(self.frame_ms, |time| Some(1000.0 / time.rate.max(1) as f32));
        // Unlimited speed shows a frame with each picture.
        (frames as f32 * frame_ms.unwrap_or(1000.0 / 60.0) / 1000.0).ceil() as u32
    }
}

impl ObserverStats {
    /// Whether the panel shows (this game watches its match).
    pub(crate) fn active(&self) -> bool {
        self.active
    }

    /// Drop GPU resources held on the current device (WebGL context recovery).
    #[allow(
        dead_code,
        reason = "called by graphics_recovery during device-loss recovery"
    )]
    pub(crate) fn drop_device_art(&mut self) {
        self.painter.drop_device_art();
    }

    /// Clear cached hitboxes and close any open dropdown when the panel is
    /// hidden behind a modal or UI-hidden export.
    pub(crate) fn clear_hits(&mut self) {
        self.open = false;
        self.wide = false;
        self.hits.clear();
        self.captured_press = false;
        self.window_bottom = 0.0;
    }

    /// Battlefield top rows, in frame pixels, that the drawn statistics panel
    /// occupies (0 when hidden), so `MessageList` starts cleanly underneath it.
    pub(crate) fn message_top(
        &self,
        placement: crate::app::diagnostics::performance_overlay::PanelPlacement,
    ) -> i32 {
        if !self.active || self.window_bottom <= 0.0 {
            return 0;
        }
        placement.battlefield_rows(self.window_bottom).max(0)
    }

    /// Whether nothing but the list's button shows.
    pub(crate) fn at_rest(&self) -> bool {
        self.tab == Tab::None && !self.open
    }

    /// Every frame of a match: keep the statistics while watching, start or
    /// stop the panel. Only reads the world when `sim_home` is true (never a
    /// lent presentation copy, which has no objects).
    pub(crate) fn update(&mut self, view: MatchView<'_>, watching: bool, sim_home: bool) {
        if watching {
            if sim_home && let Some(runtime) = view.runtime {
                if !view.diagnostics.replay_has_totals() {
                    self.live.observe(runtime, view.clock, self.tab == Tab::Combat);
                }
                self.icons.observe(runtime, self.tab);
            }
            self.active = true;
        } else {
            self.stop();
        }
    }

    /// Every frame outside a match: the panel is off.
    pub(crate) fn update_outside_match(&mut self) {
        self.stop();
    }

    fn stop(&mut self) {
        self.active = false;
        self.open = false;
        self.wide = false;
        self.hits.clear();
        self.captured_press = false;
        self.window_bottom = 0.0;
        self.live = Live::default();
        self.icons = Icons::default();
        self.painter.drop_device_art();
    }

    /// A key while watching; `true` when it was the panel's.
    pub(crate) fn key(&mut self, code: KeyCode) -> bool {
        if !self.active {
            return false;
        }
        if let Some(tab) = Tab::key(code) {
            if tab == Tab::EconomyGraph && self.tab == tab {
                self.figure = (self.figure + 1) % GRAPHED.len();
            }
            self.tab = tab;
            self.open = false;
            return true;
        }
        match code {
            KeyCode::Escape if self.open => {
                self.open = false;
                true
            }
            _ => false,
        }
    }

    /// The mouse moved (window pixels).
    pub(crate) fn cursor(&mut self, x: f32, y: f32) {
        self.cursor = (x, y);
    }

    /// A left press; `true` when it hit the panel.
    pub(crate) fn click(&mut self) -> bool {
        if !self.active {
            return false;
        }
        let (x, y) = self.cursor;
        let hit = self
            .hits
            .iter()
            .rev()
            .find(|(r, _)| x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3])
            .map(|&(_, hit)| hit);
        let Some(hit) = hit else {
            // A click elsewhere closes an open list.
            let closed = std::mem::take(&mut self.open);
            self.captured_press = closed;
            return closed;
        };
        match hit {
            Hit::List => self.open = !self.open,
            Hit::Tab(tab) => {
                self.tab = tab;
                self.open = false;
            }
            Hit::Figure(figure) => {
                self.figure = figure;
                self.open = false;
            }
        }
        self.captured_press = true;
        true
    }

    /// Consume the left release matching a press captured by the panel.
    pub(crate) fn release(&mut self) -> bool {
        std::mem::take(&mut self.captured_press)
    }
}

/// One playing House.
struct Playing {
    id: InternedId,
    /// Its row's name: the player's, else its country.
    label: String,
    country: Option<String>,
    color: [f32; 3],
}

/// The playing Houses (not neutral; defeated ones keep their row, as in
/// OpenRA), in House order.
fn playing(view: MatchView<'_>) -> Vec<Playing> {
    let Some(rt) = view.runtime else {
        return Vec::new();
    };
    let sim = &rt.simulation;
    let mut houses = sim
        .houses()
        .order()
        .iter()
        .filter_map(|&id| {
            let house = sim.houses().get(&id)?;
            if house.multiplay_passive() || sim.session().is_observer_house(id) {
                return None;
            }
            let name = sim.interner().resolve(id).to_owned();
            let country = house
                .country()
                .map(|c| sim.interner().resolve(c).to_owned());
            // A player's name; a computer House is named after its country.
            let plain_name =
                name.chars().any(|c| c.is_ascii_alphanumeric()) && !name.starts_with('<');
            let label = match view.diagnostics.controller_label(&name) {
                Some(label) => label.to_owned(),
                None if plain_name => name.clone(),
                None => country.clone().unwrap_or_else(|| "Computer".to_owned()),
            };
            let color = view
                .house_colors
                .get(&name)
                .map_or([128; 3], |&index| {
                    crate::render::palette_light::house_color_rgb(
                        &rt.resources.rules.house_color_ramps,
                        index,
                    )
                })
                .map(|v| f32::from(v) / 255.0);
            Some(Playing {
                id,
                label,
                country,
                color,
            })
        })
        .collect::<Vec<_>>();
    // Same labels (two computers of one country): number them, as OpenRA's
    // rows carry distinct player names.
    let labels: Vec<String> = houses.iter().map(|h| h.label.clone()).collect();
    for (i, house) in houses.iter_mut().enumerate() {
        if labels.iter().filter(|l| **l == labels[i]).count() > 1 {
            let n = labels[..=i].iter().filter(|l| **l == labels[i]).count();
            house.label = format!("{} {n}", house.label);
        }
    }
    houses
}

/// The figures of a match that is watched live, from frame to frame.
#[derive(Default)]
struct Live {
    seed: u64,
    frame: Option<u32>,
    /// The match clock's seconds then.
    clock: Option<usize>,
    tally: Option<MatchTally>,
    now: Arc<MatchTotals>,
    /// The figures at each graph sample since this game began to watch.
    course: Vec<Arc<MatchTotals>>,
}

impl Live {
    /// Once per new simulation frame. The figures go by the match clock
    /// (`clock`, in seconds), for a match may run at any speed. `vision`
    /// counts what each player has uncovered, once a second.
    fn observe(&mut self, runtime: &SimRuntime, clock: usize, vision: bool) {
        let session = runtime.simulation.session();
        let (seed, frame) = (session.seed(), session.binary_frame());
        if self.frame == Some(frame) && self.seed == seed {
            return;
        }
        if self.seed != seed || self.frame.is_some_and(|last| frame < last) {
            *self = Self {
                seed,
                ..Self::default()
            };
        }
        self.frame = Some(frame);
        let last = self.clock.replace(clock);
        let samples = samples_due(last, clock);
        let tally = self.tally.get_or_insert_with(|| MatchTally::new(1));
        self.now = Arc::new(tally.observe(clock, runtime, vision && last != Some(clock)));
        for _ in 0..samples {
            self.course.push(Arc::clone(&self.now));
        }
    }
}

/// How many graph samples fall due as the match clock goes from `last` to `now`
/// seconds: the first at once, then one for every [`SAMPLE_SECONDS`].
fn samples_due(last: Option<usize>, now: usize) -> usize {
    last.map_or(1, |last| (now / SAMPLE_SECONDS).saturating_sub(last / SAMPLE_SECONDS))
}

/// A factory item's progress when first seen: the remaining time follows
/// from the rate since then.
#[derive(Clone, Copy)]
struct Started {
    frame: u32,
    progress: u16,
    /// It stands still, for its owner cannot pay.
    unpaid: bool,
}

impl Started {
    /// Where to measure an item's rate from. The time spent without money is no
    /// measure of it, so it is taken anew from there.
    fn next(before: Option<Self>, frame: u32, progress: u16, unpaid: bool) -> Self {
        match before {
            Some(before) if !unpaid && before.progress <= progress => Self {
                unpaid,
                ..before
            },
            _ => Self {
                frame,
                progress,
                unpaid,
            },
        }
    }
}

/// What the tables of icons read of the displayed world.
#[derive(Default)]
struct Icons {
    /// The frame and the table that this was read for.
    read: Option<(u32, Tab)>,
    production: HashMap<(InternedId, String), Started>,
    /// Each player's fighting units by type, most first.
    army: HashMap<InternedId, Vec<(String, u32)>>,
}

impl Icons {
    fn observe(&mut self, runtime: &SimRuntime, tab: Tab) {
        let frame = runtime.simulation.session().binary_frame();
        let last = self.read.replace((frame, tab));
        if last == Some((frame, tab)) {
            return;
        }
        if last.is_none_or(|(last, before)| frame < last || before != tab) {
            self.production.clear();
        }
        match tab {
            Tab::Production => self.producing(runtime, frame),
            Tab::Army => self.fighting(runtime),
            _ => {}
        }
    }

    fn fighting(&mut self, runtime: &SimRuntime) {
        let sim = &runtime.simulation;
        let mut counts: HashMap<InternedId, HashMap<InternedId, u32>> = HashMap::new();
        for (_, entity, core) in sim.entities().iter_with_core() {
            if core.is_alive()
                && !core.status().in_limbo()
                && entity.category() != EntityCategory::Structure
            {
                let types = counts.entry(entity.owner()).or_default();
                *types.entry(entity.type_ref()).or_default() += 1;
            }
        }
        let by_name = |types: HashMap<InternedId, u32>| {
            let named = types.into_iter().filter_map(|(type_id, count)| {
                let name = sim.interner().resolve(type_id);
                let object = runtime.resources.rules.object(name);
                object
                    .is_none_or(|t| !t.harvester && t.deploys_into.is_none() && !t.slaved)
                    .then(|| (name.to_owned(), count))
            });
            let mut units: Vec<_> = named.collect();
            units.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            units
        };
        self.army = counts.into_iter().map(|(id, types)| (id, by_name(types))).collect();
    }

    /// When each factory item started, for the time that it still takes.
    fn producing(&mut self, runtime: &SimRuntime, frame: u32) {
        let sim = &runtime.simulation;
        let rules = &runtime.resources.rules;
        let mut live = HashMap::new();
        for (&id, house) in sim.houses().iter() {
            if house.multiplay_passive() || sim.session().is_observer_house(id) {
                continue;
            }
            let owner = sim.interner().resolve(id);
            for item in crate::sim::production::queue_view_for_owner(sim, rules, owner) {
                if item.state == crate::sim::production::BuildQueueState::Queued {
                    continue;
                }
                let key = (id, sim.interner().resolve(item.type_id).to_owned());
                let unpaid = item.state == crate::sim::production::BuildQueueState::Building
                    && crate::sim::production::waits_for_money(sim, id, item.type_id);
                let before = self.production.get(&key).copied();
                let started = Started::next(before, frame, item.progress, unpaid);
                live.insert(key, started);
            }
        }
        self.production = live;
    }

    /// Whether a factory item stands still for want of money.
    fn unpaid(&self, owner: InternedId, type_name: &str) -> bool {
        self.production
            .get(&(owner, type_name.to_owned()))
            .is_some_and(|started| started.unpaid)
    }

    /// Remaining frames of a factory item at `progress`, from its rate.
    fn remaining(
        &self,
        owner: InternedId,
        type_name: &str,
        progress: u16,
        frame: u32,
    ) -> Option<u32> {
        let started = self.production.get(&(owner, type_name.to_owned()))?;
        let done = u32::from(progress.checked_sub(started.progress).filter(|&d| d > 0)?);
        let left = u32::from(crate::sim::production::PRODUCTION_STEPS.saturating_sub(progress));
        Some(left * frame.saturating_sub(started.frame) / done)
    }
}

/// "m:ss" (OpenRA's `WidgetUtils.FormatTime`).
fn format_time(seconds: u32) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Thousands separators, as OpenRA's `NumberFormatInfo.CurrentInfo` (en).
fn grouped(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if value < 0 { format!("-{out}") } else { out }
}

fn money(value: i64) -> String {
    format!("${}", grouped(value))
}

// ---- Panel ----------------------------------------------------------------

const WHITE: [f32; 3] = [1.0, 1.0, 1.0];
/// OpenRA's `00000090` backgrounds, darker: white figures and thin lines have
/// to show on snow.
const SHADE: [f32; 4] = [0.0, 0.0, 0.0, 0.85];
/// The list's colours are the replay bar's.
const ACCENT: [f32; 3] = [0.957, 0.773, 0.29];
const ACCENT_LIT: [f32; 4] = [ACCENT[0], ACCENT[1], ACCENT[2], 1.0];
const LIT: [f32; 4] = [0.925, 0.918, 0.812, 1.0];
const EDGE: [f32; 4] = [0.494, 0.557, 0.569, 1.0];
const BACK: [f32; 4] = [0.047, 0.075, 0.09, 1.0];
const BACK_LIT: [f32; 4] = [0.184, 0.239, 0.259, 1.0];
const ROW: f32 = 24.0;
/// The faded right end of a row.
const FADE: f32 = 40.0;
/// Cameos at 11/12 of the sidebar's 60x48, in rows of their height (bigger
/// than OpenRA's 32x24, so RA2's cameos stay readable).
const ICON_W: f32 = 55.0;
const ICON_H: f32 = 44.0;
const ICON_ROW: f32 = 46.0;
const ICON_SPACING: f32 = 1.0;
const ICONS_MIN_WIDTH: f32 = 240.0;

#[derive(Clone, Copy)]
enum Align {
    Left,
    Right,
}

/// Lays OpenRA's widgets out in its pixels times `s`, from the top left.
struct Painter<'a> {
    font: &'a BitFont,
    s: f32,
    ox: f32,
    oy: f32,
    panel: OverlayPanel,
    hits: Vec<([f32; 4], Hit)>,
    cursor: (f32, f32),
    /// The player rows' height: [`ROW`], or [`ICON_ROW`] in the icon tabs.
    row: f32,
    /// How much of a row's right end fades.
    fade: f32,
}

impl Painter<'_> {
    fn quad(&mut self, x: f32, y: f32, w: f32, h: f32, rgba: [f32; 4]) {
        let s = self.s;
        self.panel.quads.push(PanelQuad {
            x: (self.ox + x * s).floor(),
            y: (self.oy + y * s).floor(),
            w: (w * s).ceil(),
            h: (h * s).ceil(),
            rgba,
        });
    }

    /// A quad in window pixels over the images.
    fn over(&mut self, x: f32, y: f32, w: f32, h: f32, rgba: [f32; 4]) {
        self.panel.over_quads.push(PanelQuad { x, y, w, h, rgba });
    }

    fn width_of(&self, text: &str) -> f32 {
        self.font.text_width(text) as f32
    }

    /// Text in a box `w` wide and `h` high, vertically centred.
    fn label(&mut self, x: f32, y: f32, w: f32, h: f32, text: &str, align: Align, rgb: [f32; 3]) {
        let tw = self.width_of(text);
        let tx = match align {
            Align::Left => x,
            Align::Right => x + w - tw,
        };
        let ty = y + (h - self.font.cell_height()) / 2.0;
        self.panel.texts.push(PanelText {
            x: (self.ox + tx * self.s).floor(),
            y: (self.oy + ty * self.s).floor(),
            text: text.to_owned(),
            rgb,
        });
    }

    /// Text clipped to `w` (with an ellipsis).
    fn fit(&self, text: &str, w: f32) -> String {
        if self.width_of(text) <= w {
            return text.to_owned();
        }
        let mut out: String = text.to_owned();
        while !out.is_empty() && self.width_of(&format!("{out}...")) > w {
            out.pop();
        }
        format!("{out}...")
    }

    fn image(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        entry: &crate::render::sidebar_cameo_atlas::SidebarCameoEntry,
        alpha: f32,
    ) {
        let s = self.s;
        // The full canvas fits the box; its visible crop lands inside.
        let scale = (w / entry.canvas_size[0]).min(h / entry.canvas_size[1]);
        let cx = x + (w - entry.canvas_size[0] * scale) / 2.0 + entry.crop_origin[0] * scale;
        let cy = y + (h - entry.canvas_size[1] * scale) / 2.0 + entry.crop_origin[1] * scale;
        self.panel.images.push(PanelImage {
            x: (self.ox + cx * s).round(),
            y: (self.oy + cy * s).round(),
            w: (entry.pixel_size[0] * scale * s).round(),
            h: (entry.pixel_size[1] * scale * s).round(),
            uv_origin: entry.uv_origin,
            uv_size: entry.uv_size,
            alpha,
        });
    }

    fn hit(&mut self, x: f32, y: f32, w: f32, h: f32, hit: Hit) {
        let s = self.s;
        self.hits
            .push(([self.ox + x * s, self.oy + y * s, w * s, h * s], hit));
    }

    fn hovered(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        let s = self.s;
        let (cx, cy) = self.cursor;
        let (x, y) = (self.ox + x * s, self.oy + y * s);
        cx >= x && cy >= y && cx < x + w * s && cy < y + h * s
    }

    /// OpenRA's player and header row background, a block that fades at its
    /// right end. It fades over less than OpenRA's 200, and a player's colour
    /// lies on a shade: white figures have to show on snow.
    fn row_background(&mut self, y: f32, width: f32, rgb: [f32; 3], alpha: f32) {
        let solid = (width - self.fade).max(0.0);
        let row = self.row;
        self.quad(0.0, y, solid, row, [rgb[0], rgb[1], rgb[2], alpha]);
        const STEPS: usize = 20;
        let step = (width - solid) / STEPS as f32;
        for i in 0..STEPS {
            let a = alpha * (1.0 - (i as f32 + 0.5) / STEPS as f32);
            self.quad(
                solid + i as f32 * step,
                y,
                step,
                row,
                [rgb[0], rgb[1], rgb[2], a],
            );
        }
    }

    /// The darkened, not yet done part of a build clock over an icon:
    /// clockwise from the top up to `progress` is clear (OpenRA's clock
    /// sequence; RA2's GCLOCK2 alike).
    fn clock(&mut self, x: f32, y: f32, progress: f32) {
        if progress >= 1.0 {
            return;
        }
        let s = self.s;
        let (x0, y0) = (self.ox + x * s, self.oy + y * s);
        let (w, h) = ((ICON_W * s) as i32, (ICON_H * s) as i32);
        let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
        let done = progress.clamp(0.0, 1.0) * std::f32::consts::TAU;
        let dark = [0.0, 0.0, 0.0, 0.6];
        // Row runs of covered pixels.
        let row_h = s.max(1.0) as i32;
        let mut py = 0;
        while py < h {
            let mut run: Option<i32> = None;
            for px in 0..=w {
                let covered = px < w && {
                    let dx = px as f32 + 0.5 - cx;
                    let dy = py as f32 + row_h as f32 / 2.0 - cy;
                    let mut a = dx.atan2(-dy);
                    if a < 0.0 {
                        a += std::f32::consts::TAU;
                    }
                    a >= done
                };
                match (covered, run) {
                    (true, None) => run = Some(px),
                    (false, Some(start)) => {
                        self.over(
                            x0 + start as f32,
                            y0 + py as f32,
                            (px - start) as f32,
                            row_h as f32,
                            dark,
                        );
                        run = None;
                    }
                    _ => {}
                }
            }
            py += row_h;
        }
    }

    /// Text with a contrast outline, in window pixels relative to an icon.
    fn icon_text(&mut self, x: f32, y: f32, text: &str, center: bool) {
        let s = self.s;
        let tw = self.width_of(text);
        let tx = if center { x - tw / 2.0 } else { x - tw };
        self.panel.texts.push(PanelText {
            x: (self.ox + tx * s).floor(),
            y: (self.oy + y * s).floor(),
            text: text.to_owned(),
            rgb: WHITE,
        });
    }

    fn finish(self) -> (OverlayPanel, Vec<([f32; 4], Hit)>) {
        (self.panel, self.hits)
    }
}

type Cell = (String, [f32; 3]);

/// A column of figures: its heading, a figure as wide as it is likely to get,
/// and what it shows.
type Column = (&'static str, &'static str, fn(&HouseTotals) -> Cell);

fn dollars(value: i64) -> Cell {
    (money(value), WHITE)
}

fn number(value: impl Into<i64>) -> Cell {
    (grouped(value.into()), WHITE)
}

fn power(of: &HouseTotals) -> Cell {
    let (output, drain) = (of.power_output, of.power_drain);
    let rgb = if drain > output {
        [1.0, 0.25, 0.25]
    } else if drain * 10 > output * 9 {
        [1.0, 0.85, 0.2]
    } else {
        [0.35, 1.0, 0.35]
    };
    (format!("{drain}/{output}"), rgb)
}

fn vision(of: &HouseTotals) -> Cell {
    let seen = of.vision;
    (seen.map_or("-".to_owned(), |seen| format!("{seen}%")), WHITE)
}

const MONEY: &str = "$88,888";
const COUNT: &str = "888";

const BASIC: &[Column] = &[
    ("VERA:StatsCash", MONEY, |of| dollars(of.cash)),
    ("VERA:StatsPower", "888/888", power),
    ("VERA:StatsKills", COUNT, |of| number(of.units_killed + of.buildings_killed)),
    ("VERA:StatsLosses", COUNT, |of| number(of.units_lost + of.buildings_lost)),
    ("VERA:StatsDestroyed", MONEY, |of| dollars(of.destroyed)),
    ("VERA:StatsLost", MONEY, |of| dollars(of.lost)),
    ("VERA:StatsScore", "8,888", |of| number(of.score)),
    ("VERA:StatsBuilt", COUNT, |of| number(of.built)),
];
const ECONOMY: &[Column] = &[
    ("VERA:StatsCash", MONEY, |of| dollars(of.cash)),
    ("VERA:StatsIncome", MONEY, |of| dollars(of.income)),
    ("VERA:StatsAssets", MONEY, |of| dollars(of.assets)),
    ("VERA:StatsEarned", MONEY, |of| dollars(of.earned)),
    ("VERA:StatsSpent", MONEY, |of| dollars(of.spent)),
    ("VERA:StatsHarvesters", COUNT, |of| number(of.harvesters)),
    ("VERA:StatsDerricks", COUNT, |of| number(of.derricks)),
];
/// The economy graph's figures: the heading, the value, and whether it is money.
type Graphed = (&'static str, fn(&HouseTotals) -> i64, bool);
const GRAPHED: &[Graphed] = &[
    ("VERA:StatsIncome", |of| of.income, true),
    ("VERA:StatsCash", |of| of.cash, true),
    ("VERA:StatsAssets", |of| of.assets, true),
    ("VERA:StatsEarned", |of| of.earned, true),
    ("VERA:StatsSpent", |of| of.spent, true),
    ("VERA:StatsHarvesters", |of| of.harvesters.into(), false),
    ("VERA:StatsDerricks", |of| of.derricks.into(), false),
];
const ARMY: Graphed = ("VERA:StatsArmyValue", |of| of.army, true);
const COMBAT: &[Column] = &[
    ("VERA:StatsDestroyed", MONEY, |of| dollars(of.destroyed)),
    ("VERA:StatsLost", MONEY, |of| dollars(of.lost)),
    ("VERA:StatsUnitsKilled", COUNT, |of| number(of.units_killed)),
    ("VERA:StatsUnitsLost", COUNT, |of| number(of.units_lost)),
    ("VERA:StatsBuildingsKilled", COUNT, |of| number(of.buildings_killed)),
    ("VERA:StatsBuildingsLost", COUNT, |of| number(of.buildings_lost)),
    ("VERA:StatsArmyValue", MONEY, |of| dollars(of.army)),
    ("VERA:StatsVision", "100%", vision),
];

/// Where the columns begin, after the player's flag and name.
const NAMES: f32 = 160.0;
/// Room for the names and between columns on a narrow screen.
const NARROW_NAMES: f32 = 110.0;
const BETWEEN: f32 = 14.0;
const NARROW_BETWEEN: f32 = 9.0;
const GRAPH_W: f32 = 760.0;
const GRAPH_H: f32 = 240.0;
/// The button that opens the list, and the list. At rest the button is a
/// square of its height.
const LIST_W: f32 = 185.0;
const LIST_H: f32 = 25.0;

impl ObserverStats {
    /// Draw the panel over `destination` while watching, anchored inside
    /// `placement` and below `perf_bottom` when the performance overlay is
    /// visible. Returns `true` when a panel was encoded.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw(
        &mut self,
        view: MatchView<'_>,
        font: &BitFont,
        placement: crate::app::diagnostics::performance_overlay::PanelPlacement,
        perf_bottom: f32,
        gpu: &crate::render::gpu::GpuContext,
        batch: &crate::render::batch::BatchRenderer,
        encoder: &mut wgpu::CommandEncoder,
        destination: &wgpu::Texture,
    ) -> bool {
        let Some(panel) = self.panel(view, font, placement, perf_bottom, destination.height() as f32)
        else {
            self.window_bottom = 0.0;
            return false;
        };
        panel_overlay::encode(
            &mut self.painter,
            gpu,
            batch,
            encoder,
            destination,
            font,
            &[panel],
            view.cameos.map(|atlas| &atlas.texture),
        );
        true
    }

    /// The statistics panel at the battlefield's top left; `None` while not
    /// watching.
    fn panel(
        &mut self,
        view: MatchView<'_>,
        font: &BitFont,
        placement: crate::app::diagnostics::performance_overlay::PanelPlacement,
        perf_bottom: f32,
        height: f32,
    ) -> Option<OverlayPanel> {
        let sp = self;
        if !sp.active {
            return None;
        }
        let rt = view.runtime?;
        let sim = &rt.simulation;
        let rules = &rt.resources.rules;
        let atlas = view.cameos;
        let houses = playing(view);
        let s = (height / 1080.0).max(placement.scale).floor().max(1.0);
        let oy = if perf_bottom > 0.0 {
            perf_bottom + 5.0 * s
        } else {
            placement.top
        };
        let mut p = Painter {
            font,
            s,
            ox: placement.left,
            oy,
            panel: OverlayPanel {
                scale: s,
                ..Default::default()
            },
            hits: Vec::new(),
            cursor: sp.cursor,
            row: ROW,
            fade: FADE,
        };

        // The button that opens the list: only its picture until it is pointed
        // at or used, then with the name of the table shown.
        {
            let title = match sp.tab {
                Tab::None => "VERA:Stats",
                tab => tab.label(),
            };
            let used = !sp.at_rest();
            let reach = if used || sp.wide { LIST_W } else { LIST_H };
            let lit = p.hovered(0.0, 0.0, reach, LIST_H) || sp.open;
            sp.wide = used || lit;
            let width = if sp.wide { LIST_W } else { LIST_H };
            p.quad(0.0, 0.0, width, LIST_H, EDGE);
            p.quad(1.0, 1.0, width - 2.0, LIST_H - 2.0, if lit { BACK_LIT } else { BACK });
            // A small bar chart.
            for (bar, high) in [6.0, 12.0, 9.0].into_iter().enumerate() {
                p.quad(6.0 + 5.0 * bar as f32, 18.0 - high, 3.0, high, ACCENT_LIT);
            }
            p.quad(5.0, 19.0, 15.0, 1.0, LIT);
            if sp.wide {
                let room = LIST_W - LIST_H - 24.0;
                let title = p.fit(&tr(title), room);
                p.label(LIST_H + 2.0, 0.0, room, LIST_H, &title, Align::Left, ACCENT);
                // An arrow down.
                for row in 0..4 {
                    let row = row as f32;
                    p.quad(LIST_W - 18.0 + row, 11.0 + row, 7.0 - 2.0 * row, 1.0, LIT);
                }
            }
            p.hit(0.0, 0.0, width, LIST_H, Hit::List);
        }

        let top = 30.0;
        let graph_width = GRAPH_W.min(placement.max_width / s).max(400.0);
        // The figures to pick from stand above the economy graph.
        let picks = match sp.tab {
            Tab::EconomyGraph => {
                let wide = GRAPHED.iter().map(|(heading, ..)| p.width_of(&tr(heading)) + 16.0);
                in_rows(wide, graph_width)
            }
            _ => Vec::new(),
        };
        let picks_height = picks.last().map_or(0.0, |&(_, row, _)| ROW * (row + 1) as f32);
        let docked_height = match sp.tab {
            Tab::None => 25.0,
            Tab::Basic | Tab::Economy | Tab::Combat => top + ROW * (1 + houses.len()) as f32,
            Tab::Production | Tab::SupportPowers | Tab::Army => {
                top + ROW + ICON_ROW * houses.len() as f32
            }
            Tab::EconomyGraph | Tab::ArmyGraph => top + picks_height + GRAPH_H,
        };
        // The messages stand under an open list too.
        let list = if sp.open { LIST_H + list_height() } else { 0.0 };
        sp.window_bottom = oy + list.max(docked_height) * s;
        let frame = sim.session().binary_frame();
        match sp.tab {
            Tab::None => {}
            Tab::Basic | Tab::Economy | Tab::Combat => {
                let columns = match sp.tab {
                    Tab::Basic => BASIC,
                    Tab::Economy => ECONOMY,
                    _ => COMBAT,
                };
                let now = match view.diagnostics.replay_totals() {
                    Some(totals) => totals,
                    None => Arc::clone(&sp.live.now),
                };
                // Among computer players nobody uncovers the map.
                let explored = now.houses.iter().any(|(_, totals)| totals.vision.is_some());
                let columns = match columns.split_last() {
                    Some((_, others)) if sp.tab == Tab::Combat && !explored => others,
                    _ => columns,
                };
                let unknown = HouseTotals::default();
                let rows: Vec<Vec<Cell>> = houses
                    .iter()
                    .map(|house| now.of(house.id).unwrap_or(&unknown))
                    .map(|totals| columns.iter().map(|(_, _, cell)| cell(totals)).collect())
                    .collect();
                // Each column is as wide as its heading and its figures.
                let columns: Vec<(String, f32)> = columns
                    .iter()
                    .enumerate()
                    .map(|(at, (heading, usual, _))| {
                        let heading = tr(heading);
                        let figures = rows.iter().map(|row| p.width_of(&row[at].0));
                        let wide = figures
                            .fold(p.width_of(&heading), f32::max)
                            .max(p.width_of(usual));
                        (heading, wide)
                    })
                    .collect();
                let wide: Vec<f32> = columns.iter().map(|&(_, wide)| wide).collect();
                let (names, between, fits) = arrange(&wide, placement.max_width / s);
                let mut right = names;
                let columns: Vec<(String, f32, f32)> = columns
                    .into_iter()
                    .take(fits)
                    .map(|(heading, wide)| {
                        let left = right;
                        right += wide + between;
                        (heading, left, wide)
                    })
                    .collect();
                // The last column stands before the fade.
                let solid = right - between + 4.0;
                let width = (solid + FADE).min((placement.max_width / s).max(solid));
                p.fade = width - solid;
                p.row_background(top, width, [0.0; 3], SHADE[3]);
                p.label(40.0, top, 120.0, ROW, &tr("VERA:StatsPlayer"), Align::Left, WHITE);
                for (heading, x, w) in &columns {
                    p.label(*x, top, *w, ROW, heading, Align::Right, WHITE);
                }
                for (i, (house, row)) in houses.iter().zip(&rows).enumerate() {
                    let y = top + ROW * (i + 1) as f32;
                    player_cells(&mut p, house, y, width, names, atlas);
                    for ((_, x, w), (figure, rgb)) in columns.iter().zip(row) {
                        p.label(*x, y, *w, ROW, figure, Align::Right, *rgb);
                    }
                }
            }
            Tab::Production | Tab::SupportPowers | Tab::Army => {
                // Icons first, then the rows sized to the widest one.
                let mut rows: Vec<Vec<IconCell>> = Vec::new();
                for house in &houses {
                    rows.push(match sp.tab {
                        Tab::Production => production_icons(view, sim, rules, &sp.icons, house.id, frame),
                        Tab::SupportPowers => power_icons(sim, rules, house.id, frame),
                        _ => {
                            let units = sp.icons.army.get(&house.id);
                            let cell = |(name, count): &(String, u32)| IconCell {
                                image: Icon::Object(name.clone()),
                                progress: None,
                                text: None,
                                count: Some(*count),
                            };
                            units.into_iter().flatten().map(cell).collect()
                        }
                    });
                }
                let widest = rows
                    .iter()
                    .map(|r| r.len() as f32 * (ICON_W + ICON_SPACING))
                    .fold(ICONS_MIN_WIDTH, f32::max);
                let width = (NAMES + widest).max(400.0);
                p.row_background(top, width, [0.0; 3], SHADE[3]);
                p.row = ICON_ROW;
                p.label(40.0, top, 120.0, ROW, &tr("VERA:StatsPlayer"), Align::Left, WHITE);
                let heading = tr(sp.tab.label());
                p.label(NAMES, top, 200.0, ROW, &heading, Align::Left, WHITE);
                for (i, (house, icons)) in houses.iter().zip(rows).enumerate() {
                    let y = top + ROW + ICON_ROW * i as f32;
                    player_cells(&mut p, house, y, width, NAMES, atlas);
                    for (n, icon) in icons.iter().enumerate() {
                        let x = NAMES + n as f32 * (ICON_W + ICON_SPACING);
                        draw_icon(&mut p, atlas, icon, x, y + (ICON_ROW - ICON_H) / 2.0);
                    }
                }
                p.row = ROW;
            }
            Tab::EconomyGraph | Tab::ArmyGraph => {
                let (heading, value, dollars) = match sp.tab {
                    Tab::ArmyGraph => ARMY,
                    _ => GRAPHED[sp.figure],
                };
                if !picks.is_empty() {
                    p.quad(0.0, top, graph_width, picks_height, SHADE);
                }
                for (figure, &(x, row, wide)) in picks.iter().enumerate() {
                    let y = top + ROW * row as f32;
                    let shown = figure == sp.figure;
                    if shown || p.hovered(x, y, wide, ROW) {
                        p.quad(x, y, wide, ROW, BACK_LIT);
                    }
                    let rgb = if shown { ACCENT } else { WHITE };
                    let text = tr(GRAPHED[figure].0);
                    p.label(x + 8.0, y, wide - 16.0, ROW, &text, Align::Left, rgb);
                    p.hit(x, y, wide, ROW, Hit::Figure(figure));
                }
                // A replay's graph has room for the whole match.
                let replay = view.diagnostics.replay_course(SAMPLE_SECONDS);
                let (course, room) = match &replay {
                    Some((course, room)) => (course, (*room).max(10)),
                    None => (&sp.live.course, 0),
                };
                // From the last sample to the time shown.
                let step = view.diagnostics.replay_time().map_or(0, |time| time.rate.max(1))
                    * SAMPLE_SECONDS;
                let now = view.diagnostics.replay_totals().filter(|_| step > 0);
                let tail = now.as_ref().map(|now| (now, (now.at % step) as f32 / step as f32));
                let of = |totals: &MatchTotals, house| totals.of(house).map_or(0, value);
                let series: Vec<Series<'_>> = houses
                    .iter()
                    .map(|house| Series {
                        name: &house.label,
                        rgb: house.color.map(|part| part + (1.0 - part) * 0.35),
                        values: course.iter().map(|totals| of(totals, house.id)).collect(),
                        now: tail.map(|(now, part)| (of(now, house.id), part)),
                    })
                    .collect();
                let size = [graph_width, GRAPH_H];
                line_graph(&mut p, top + picks_height, size, room, &series, &tr(heading), dollars);
            }
        }

        // The open dropdown's list, over everything.
        if sp.open {
            dropdown_list(&mut p, sp.tab);
        }

        let (panel, hits) = p.finish();
        sp.hits = hits;
        Some(panel)
    }
}

/// Buttons `wide` in as few rows of `room` as hold them: where each begins, its
/// row and its width.
fn in_rows(wide: impl Iterator<Item = f32>, room: f32) -> Vec<(f32, usize, f32)> {
    let (mut x, mut row) = (0.0, 0);
    let place = |wide: f32| {
        if x > 0.0 && x + wide > room {
            (x, row) = (0.0, row + 1);
        }
        let placed = (x, row, wide);
        x += wide;
        placed
    };
    wide.map(place).collect()
}

/// Fit columns `wide` into `room`: where they begin, the space between them,
/// and how many of them there is room for.
fn arrange(wide: &[f32], room: f32) -> (f32, f32, usize) {
    let figures: f32 = wide.iter().sum();
    let count = wide.len().max(1) as f32;
    let between = ((room - NAMES - figures) / count).clamp(NARROW_BETWEEN, BETWEEN);
    let names = (room - figures - between * count).clamp(NARROW_NAMES, NAMES);
    let mut right = names;
    let fits = wide.iter().take_while(|&&wide| {
        right += wide + between;
        right <= room + 1.0
    });
    (names, between, fits.count())
}

/// A name and the number after it, with its space.
fn split_number(label: &str) -> (&str, &str) {
    match label.rfind(' ') {
        Some(at) if label[at + 1..].parse::<u8>().is_ok() => label.split_at(at),
        _ => (label, ""),
    }
}

/// Flag and name over the player's colour (OpenRA's player row).
fn player_cells(
    p: &mut Painter<'_>,
    house: &Playing,
    y: f32,
    width: f32,
    names: f32,
    atlas: Option<&crate::render::sidebar_cameo_atlas::SidebarCameoAtlas>,
) {
    let row = p.row;
    let hover = p.hovered(0.0, y, width, row);
    p.row_background(y, width, [0.0; 3], SHADE[3]);
    p.row_background(y, width, house.color, if hover { 0.5 } else { 0.35 });
    if let Some(flag) = house
        .country
        .as_deref()
        .and_then(|c| atlas.and_then(|a| a.flag(c)))
    {
        p.image(5.0, y + (row - 20.0) / 2.0, 35.0, 20.0, flag, 1.0);
    }
    // A shortened name keeps its number: it tells computer players apart.
    let (name, number) = split_number(&house.label);
    let name = p.fit(name, names - 46.0 - p.width_of(number)) + number;
    p.label(42.0, y, names - 46.0, row, &name, Align::Left, WHITE);
}

enum Icon {
    Object(String),
    Super(String),
}

struct IconCell {
    image: Icon,
    /// Build clock progress (0..1), `None`: no clock.
    progress: Option<f32>,
    /// The timer or state in the icon's middle.
    text: Option<String>,
    /// A count at its top (queued copies, army units).
    count: Option<u32>,
}

/// One icon per item in production, grouped by type, as
/// `ObserverProductionIconsWidget`: ready first, then building by remaining
/// time, then on hold; the count of queued copies on top.
fn production_icons(
    view: MatchView<'_>,
    sim: &crate::sim::world::Simulation,
    rules: &crate::rules::ruleset::RuleSet,
    icons: &Icons,
    owner: InternedId,
    frame: u32,
) -> Vec<IconCell> {
    use crate::sim::production::BuildQueueState as Q;
    let items =
        crate::sim::production::queue_view_for_owner(sim, rules, sim.interner().resolve(owner));
    let mut groups: Vec<(String, Vec<&crate::sim::production::QueueItemView>)> = Vec::new();
    for item in &items {
        let name = sim.interner().resolve(item.type_id).to_owned();
        match groups.iter_mut().find(|(n, _)| *n == name) {
            Some((_, list)) => list.push(item),
            None => groups.push((name, vec![item])),
        }
    }
    let steps = f32::from(crate::sim::production::PRODUCTION_STEPS);
    let mut cells: Vec<(u32, IconCell)> = Vec::new();
    for (name, list) in groups {
        let Some(current) = list.iter().find(|i| i.state != Q::Queued) else {
            continue;
        };
        let remaining = icons.remaining(owner, &name, current.progress, frame);
        let (order, text) = match current.state {
            Q::Done => (0, tr("VERA:StatsReady")),
            Q::Paused => (u32::MAX, tr("VERA:StatsOnHold")),
            _ if icons.unpaid(owner, &name) => (u32::MAX, tr("VERA:StatsOnHold")),
            _ => (
                1 + remaining.unwrap_or(u32::MAX - 2),
                remaining.map_or_else(
                    || "...".to_owned(),
                    |frames| format_time(view.seconds(frames)),
                ),
            ),
        };
        cells.push((
            order,
            IconCell {
                image: Icon::Object(name),
                progress: Some(f32::from(current.progress) / steps),
                text: Some(text),
                count: (list.len() > 1).then_some(list.len() as u32),
            },
        ));
    }
    cells.sort_by_key(|(order, _)| *order);
    cells.into_iter().map(|(_, c)| c).collect()
}

/// The House's superweapons with their charge, as
/// `ObserverSupportPowerIconsWidget`.
fn power_icons(
    sim: &crate::sim::world::Simulation,
    rules: &crate::rules::ruleset::RuleSet,
    owner: InternedId,
    frame: u32,
) -> Vec<IconCell> {
    use crate::sim::superweapon::SuperWeaponStatus;
    let instances = sim.super_weapons().get(&owner);
    crate::sim::superweapon::superweapon_views_for_owner(sim, rules, &owner)
        .into_iter()
        .map(|view| {
            let remaining = instances
                .and_then(|m| m.get(&view.type_id))
                .map_or(0, |i| i.charge_remaining(frame as i32).max(0) as u32);
            let text = if view.is_ready {
                tr("VERA:StatsReady")
            } else if view.display.status == Some(SuperWeaponStatus::Hold) || !view.is_online {
                tr("VERA:StatsOnHold")
            } else {
                format_time(remaining.div_ceil(COUNTDOWN_FRAMES_PER_SECOND))
            };
            IconCell {
                image: Icon::Super(sim.interner().resolve(view.type_id).to_owned()),
                progress: Some(if view.is_ready { 1.0 } else { view.progress }),
                text: Some(text),
                count: None,
            }
        })
        .collect()
}

fn draw_icon(
    p: &mut Painter<'_>,
    atlas: Option<&crate::render::sidebar_cameo_atlas::SidebarCameoAtlas>,
    icon: &IconCell,
    x: f32,
    y: f32,
) {
    let entry = atlas.and_then(|a| match &icon.image {
        Icon::Object(name) => a.cameo(name, false),
        Icon::Super(name) => a.superweapon(name),
    });
    match entry {
        Some(entry) => p.image(x, y, ICON_W, ICON_H, entry, 1.0),
        None => p.quad(x, y, ICON_W, ICON_H, [0.2, 0.2, 0.2, 1.0]),
    }
    if let Some(progress) = icon.progress {
        p.clock(x, y, progress);
    }
    let line = p.font.cell_height();
    if let Some(text) = &icon.text {
        // In the middle: a cameo has its name at the bottom.
        p.icon_text(x + ICON_W / 2.0, y + (ICON_H - line) / 2.0 - 2.0, text, true);
    }
    if let Some(count) = icon.count {
        p.icon_text(x + ICON_W - 1.0, y, &count.to_string(), false);
    }
}

fn list_height() -> f32 {
    ROW * Tab::ALL.len() as f32 + 4.0
}

/// The tables to choose from, each with its key.
fn dropdown_list(p: &mut Painter<'_>, shown: Tab) {
    let y0 = LIST_H;
    let h = list_height();
    // Over the table: the list's backgrounds cover its images, and the text
    // under them goes, as text is drawn last.
    let s = p.s;
    let (left, top) = (p.ox, p.oy + y0 * s);
    let (right, bottom) = (left + LIST_W * s, top + h * s);
    let line = p.font.cell_height() * s;
    let apart = |x: f32, y: f32, w: f32, h: f32| {
        x + w <= left || x >= right || y + h <= top || y >= bottom
    };
    let font = p.font;
    p.panel.texts.retain(|t| apart(t.x, t.y, font.text_width(&t.text) as f32 * s, line));
    let back = |p: &mut Painter<'_>, x: f32, y: f32, w: f32, h: f32, rgba| {
        let (x, y) = ((p.ox + x * s).floor(), (p.oy + y * s).floor());
        p.over(x, y, (w * s).ceil(), (h * s).ceil(), rgba);
    };
    back(p, 0.0, y0, LIST_W, h, EDGE);
    back(p, 1.0, y0, LIST_W - 2.0, h - 1.0, BACK);
    for (i, tab) in Tab::ALL.into_iter().enumerate() {
        let y = y0 + 2.0 + ROW * i as f32;
        if p.hovered(0.0, y, LIST_W, ROW) {
            back(p, 2.0, y, LIST_W - 4.0, ROW, BACK_LIT);
        }
        let label = p.fit(&tr(tab.label()), LIST_W - 42.0);
        let rgb = if tab == shown { ACCENT } else { WHITE };
        p.label(8.0, y, LIST_W - 42.0, ROW, &label, Align::Left, rgb);
        let key = format!("F{}", i + 1);
        p.label(8.0, y, LIST_W - 16.0, ROW, &key, Align::Right, [0.6; 3]);
        p.hit(0.0, y, LIST_W, ROW, Hit::Tab(tab));
    }
}

/// One player's line in a light shade of their colour: a value for each sample, and the one of now, a part of a
/// sample later.
struct Series<'a> {
    name: &'a str,
    rgb: [f32; 3],
    values: Vec<i64>,
    now: Option<(i64, f32)>,
}

impl Series<'_> {
    fn last(&self) -> i64 {
        self.now.map(|(now, _)| now).or(self.values.last().copied()).unwrap_or(0)
    }

    /// The newest `room` samples and now: how far along, and the value.
    fn points(&self, room: usize) -> Vec<(f32, i64)> {
        let shown = &self.values[self.values.len().saturating_sub(room)..];
        let end = shown.len().saturating_sub(1) as f32;
        let now = self.now.map(|(value, part)| (end + part, value));
        let samples = shown.iter().enumerate().map(|(i, &value)| (i as f32, value));
        samples.chain(now).collect()
    }
}

/// `LineGraphWidget` (the newest 40 samples, or `room` for a whole match, the
/// largest value of at least $5,000 at the plot's top, the legend top right
/// sorted by the last value).
fn line_graph(
    p: &mut Painter<'_>,
    top: f32,
    [width, height]: [f32; 2],
    room: usize,
    series: &[Series<'_>],
    y_label: &str,
    dollars: bool,
) {
    let figure = if dollars { money } else { grouped };
    const PADDING: f32 = 5.0;
    const Y_AXIS_SIZE: usize = 10;
    /// Samples in a minute, and the least room for its number.
    const MINUTE: usize = 60 / SAMPLE_SECONDS;
    const LABEL_W: f32 = 24.0;
    const MAX_LEGEND_WIDTH: f32 = 140.0;
    p.quad(0.0, top, width, height, SHADE);
    let width = width - 5.0;
    let line = p.font.cell_height();
    let x_axis_size = if room > 0 { room } else { 40 };
    let x_label = tr("VERA:StatsMinute");
    let graph_bottom = PADDING * 2.0 + line * 2.0;
    // One line more than OpenRA at the top: the Y label stands there.
    let gh = height - (graph_bottom + PADDING * 2.0 + line);
    let max_value = series
        .iter()
        .flat_map(|series| series.points(x_axis_size))
        .map(|(_, value)| value)
        .max()
        .unwrap_or(0)
        .max(0) as f32;
    // The largest value, rounded up to $1,000 and at least $5,000, at the
    // top of the plot. A count goes up in tens, so that each line is whole.
    let (unit, least) = if dollars { (1000.0, 5000.0) } else { (10.0, 10.0) };
    let scale = gh / ((max_value / unit).ceil() * unit).max(least);
    let y_value_w = p.width_of(&figure((gh / scale).round() as i64));
    let longest = series
        .iter()
        .map(|series| p.width_of(series.name))
        .fold(0.0, f32::max)
        .min(MAX_LEGEND_WIDTH);
    let y_label_w = line;
    let gw = (width - (PADDING * 4.0 + y_value_w + longest + y_label_w)).max(40.0);
    let x_step = gw / x_axis_size as f32;
    let y_step = gh / Y_AXIS_SIZE as f32;
    let origin_x = PADDING * 2.0 + y_value_w + y_label_w;
    let origin_y = top + height - graph_bottom;
    let point_count = series.iter().map(|series| series.values.len()).max().unwrap_or(0);
    let point_start = point_count.saturating_sub(x_axis_size);
    let point_end = point_count.max(x_axis_size);

    let mut sorted: Vec<&Series<'_>> = series.iter().collect();
    sorted.sort_by_key(|series| std::cmp::Reverse(series.last()));
    // The lowest line that a last value may stand on without covering another.
    let mut free = top + PADDING;
    for (key, series) in sorted.iter().enumerate() {
        let (name, rgb) = (series.name, &series.rgb);
        let color = [rgb[0], rgb[1], rgb[2], 1.0];
        // Clamped to >= 0 so negative income (e.g. Spy credit theft) never
        // draws below the X-axis over the Game Minute labels.
        let place = |(along, value): (f32, i64)| {
            (origin_x + along * x_step, origin_y - value.max(0) as f32 * scale)
        };
        let points = series.points(x_axis_size);
        for pair in points.windows(2) {
            let ((x1, y1), (x2, y2)) = (place(pair[0]), place(pair[1]));
            let n = ((x2 - x1).abs().max((y2 - y1).abs()) * p.s)
                .ceil()
                .clamp(1.0, 1000.0) as usize;
            for k in 0..=n {
                let t = k as f32 / n as f32;
                p.quad(x1 + (x2 - x1) * t, y1 + (y2 - y1) * t, 2.0, 2.0, color);
            }
        }
        if let Some(&last) = points.last()
            && last.1 != 0
        {
            let text = figure(last.1);
            let tw = p.width_of(&text);
            let (x, y) = place(last);
            let lx = x.min(origin_x + gw - tw).max(origin_x);
            let ly = (y - 2.0 - line).max(free);
            free = ly + line;
            p.label(lx, ly, tw, line, &text, Align::Left, *rgb);
        }
        let fitted = p.fit(name, longest);
        p.label(
            width - (longest + PADDING),
            top + line * key as f32 + 3.0,
            longest,
            line,
            &fitted,
            Align::Left,
            *rgb,
        );
    }
    // X axis.
    let label_w = p.width_of(&x_label);
    p.label(
        origin_x + gw / 2.0 - label_w / 2.0,
        top + height - (line + PADDING),
        label_w,
        line,
        &x_label,
        Align::Left,
        WHITE,
    );
    // As many minutes between two labels as they need room.
    let mut stride = MINUTE;
    for minutes in [2, 5, 10, 20, 30, 60] {
        if stride as f32 * x_step < LABEL_W {
            stride = minutes * MINUTE;
        }
    }
    for (x, n) in (point_start..=point_end).enumerate() {
        let tx = origin_x + x as f32 * x_step;
        if n % stride != 0 {
            continue;
        }
        p.quad(tx, origin_y - 5.0, 1.0, 5.0, [1.0; 4]);
        let text = (n / MINUTE).to_string();
        let w = p.width_of(&text);
        p.label(
            tx - w / 2.0,
            origin_y + 2.0,
            w,
            line,
            &text,
            Align::Left,
            WHITE,
        );
    }
    // Y axis (OpenRA turns its label upright; here it stands at the top).
    p.label(
        PADDING,
        top + PADDING,
        y_value_w + y_label_w,
        line,
        y_label,
        Align::Left,
        WHITE,
    );
    let mut y = y_step;
    while y <= gh + 0.01 {
        p.quad(origin_x, origin_y - y, 5.0, 1.0, [1.0; 4]);
        let text = figure((y / scale).round() as i64);
        let w = p.width_of(&text);
        p.label(
            origin_x - (w + 3.0),
            origin_y - y - line / 2.0,
            w,
            line,
            &text,
            Align::Left,
            WHITE,
        );
        y += y_step;
    }
    p.quad(origin_x, origin_y, gw, 1.0, [1.0; 4]);
    p.quad(origin_x, origin_y - gh, 1.0, gh, [1.0; 4]);
}

#[cfg(all(test, tests_app))]
mod tests {
    use super::*;

    #[test]
    fn times_and_numbers_read_like_openra() {
        assert_eq!(format_time(0), "0:00");
        assert_eq!(format_time(61), "1:01");
        assert_eq!(format_time(3661), "1:01:01");
        assert_eq!(money(1_234_567), "$1,234,567");
        assert_eq!(money(-950), "$-950");
        assert_eq!(grouped(1000), "1,000");
    }

    #[test]
    fn columns_narrow_before_one_is_left_out() {
        assert_eq!(arrange(&[60.0; 8], 2000.0), (NAMES, BETWEEN, 8));
        let (names, between, fits) = arrange(&[60.0; 8], 672.0);
        assert_eq!((names, fits), (120.0, 8));
        assert_eq!(between, NARROW_BETWEEN);
        assert_eq!(arrange(&[60.0; 8], 600.0), (NARROW_NAMES, NARROW_BETWEEN, 7));
    }

    #[test]
    fn a_line_ends_at_the_time_shown() {
        let mut line = Series {
            name: "Ann",
            rgb: WHITE,
            values: vec![1, 2, 3],
            now: Some((9, 0.5)),
        };
        assert_eq!(line.points(2), [(0.0, 2), (1.0, 3), (1.5, 9)]);
        assert_eq!(line.last(), 9);
        line.now = None;
        assert_eq!(line.points(40), [(0.0, 1), (1.0, 2), (2.0, 3)]);
        assert_eq!(line.last(), 3);
    }

    #[test]
    fn a_shortened_name_keeps_its_number() {
        assert_eq!(split_number("Original AI 3"), ("Original AI", " 3"));
        assert_eq!(split_number("Original AI"), ("Original AI", ""));
        assert_eq!(split_number("Yuri"), ("Yuri", ""));
    }

    #[test]
    fn a_figure_that_has_no_room_starts_a_new_row() {
        let placed = in_rows([60.0, 50.0, 40.0].into_iter(), 120.0);
        assert_eq!(placed, [(0.0, 0, 60.0), (60.0, 0, 50.0), (0.0, 1, 40.0)]);
    }

    #[test]
    fn f8_again_draws_the_next_figure() {
        let mut stats = ObserverStats {
            active: true,
            ..Default::default()
        };
        assert!(stats.key(KeyCode::F8));
        assert_eq!(stats.figure, 0);
        for _ in 1..GRAPHED.len() {
            stats.key(KeyCode::F8);
        }
        assert_eq!(stats.figure, GRAPHED.len() - 1);
        stats.key(KeyCode::F8);
        assert_eq!(stats.figure, 0);
    }

    #[test]
    fn a_live_graph_is_sampled_by_the_match_clock() {
        assert_eq!(samples_due(None, 0), 1);
        assert_eq!(samples_due(Some(0), 29), 0);
        assert_eq!(samples_due(Some(29), 30), 1);
        assert_eq!(samples_due(Some(30), 30), 0);
        // A match that stood still for a while keeps its place on the axis.
        assert_eq!(samples_due(Some(59), 125), 3);
    }

    #[test]
    fn an_unpaid_item_has_no_time_and_is_measured_anew() {
        let owner = crate::sim::intern::test_intern("Ann");
        let left = |started: Started, progress, frame| {
            let production = HashMap::from([((owner, "MTNK".to_owned()), started)]);
            let icons = Icons {
                production,
                ..Default::default()
            };
            let unpaid = icons.unpaid(owner, "MTNK");
            (unpaid, icons.remaining(owner, "MTNK", progress, frame))
        };
        let steps = u32::from(crate::sim::production::PRODUCTION_STEPS);
        let paid = Started::next(None, 100, 0, false);
        let going = Started::next(Some(paid), 200, 10, false);
        assert_eq!(left(going, 10, 200), (false, Some((steps - 10) * 10)));
        // The money runs out for a thousand frames.
        let held = Started::next(Some(going), 1200, 10, true);
        assert_eq!(left(held, 10, 1200), (true, None));
        let again = Started::next(Some(held), 1210, 11, false);
        assert_eq!(left(again, 11, 1210), (false, Some((steps - 11) * 10)));
    }

    #[test]
    fn f_keys_pick_openra_tabs() {
        assert_eq!(Tab::key(KeyCode::F1), Some(Tab::None));
        assert_eq!(Tab::key(KeyCode::F4), Some(Tab::Production));
        assert_eq!(Tab::key(KeyCode::F9), Some(Tab::ArmyGraph));
        assert_eq!(Tab::key(KeyCode::KeyB), None);
    }

    #[test]
    fn non_watcher_stays_inactive_and_stop_resets_tracker_state() {
        let mut stats = ObserverStats::default();
        let colors = HouseColorMap::default();
        let diagnostics = MatchDiagnosticsState::default();
        let empty_view = MatchView {
            runtime: None,
            house_colors: &colors,
            cameos: None,
            diagnostics: &diagnostics,
            clock: 0,
            frame_ms: Some(1000.0 / 60.0),
        };
        // A minute at 60 frames a second, not four at 15.
        assert_eq!(empty_view.seconds(3600), 60);
        // Non-watching player cannot activate panel or trigger F-keys.
        stats.update(empty_view, false, true);
        assert!(!stats.active());
        assert!(!stats.key(KeyCode::F2));

        // Watching activates panel; lent frame (`sim_home = false`) preserves state.
        stats.update(empty_view, true, false);
        assert!(stats.active());
        assert!(stats.at_rest());
        assert!(stats.key(KeyCode::F6));
        assert_eq!(stats.tab, Tab::Combat);
        stats.live.frame = Some(900);

        // Leaving the match forgets its figures; the table stays chosen.
        stats.update_outside_match();
        assert!(!stats.active());
        assert_eq!(stats.live.frame, None);
        assert_eq!(stats.tab, Tab::Combat);
    }

    #[test]
    fn click_capture_also_consumes_matching_release() {
        let mut stats = ObserverStats {
            active: true,
            hits: vec![([0.0, 0.0, 100.0, 25.0], Hit::List)],
            cursor: (10.0, 10.0),
            ..ObserverStats::default()
        };
        assert!(stats.click());
        assert!(stats.open);
        assert!(stats.release());
        assert!(!stats.release());
    }

    #[test]
    fn message_top_clears_docked_panel_and_resets_when_hidden() {
        use crate::app::diagnostics::performance_overlay::PanelPlacement;

        let placement = PanelPlacement::top_left(0.0, 0.0, 1280.0, 1.0);
        let mut stats = ObserverStats {
            active: true,
            window_bottom: placement.top + 105.0,
            ..ObserverStats::default()
        };
        let rows = stats.message_top(placement);
        assert!(
            rows as f32 > stats.window_bottom,
            "message lane ({rows}) must start strictly below the stats panel ({})",
            stats.window_bottom
        );

        stats.clear_hits();
        assert_eq!(stats.message_top(placement), 0);
    }
}
