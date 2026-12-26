//! The replay bar on the screen: its layout for this frame, its tips and its
//! drawing. It keeps to the same pixel space as the pointer and chat, and
//! houses keep their in-game colours even if the camera moves.

use crate::app::PlatformState;
use crate::app::match_diagnostics::{
    CommandStrip, ReplayBar, ReplayBarSpace, ReplayButton, ReplayTime,
};
use crate::app::match_protocol::house_ui::{HouseUiSources, house_ui_name};
use crate::app::match_runtime::watching::{self, WatchView};
use crate::app::persistence::options_profile::RetailOptionsProfile;
use crate::app::presentation::text_hud::{TextHud, rgb};
use crate::app::presentation::world::PresentationMatch;
use crate::app::renderer_state::RendererState;
use crate::app::strings::Strings;
use crate::assets::csf_file::type_ui_name;
use crate::i18n::{tr, tr_fill};
use crate::render::batch::SpriteInstance;
use crate::render::bit_font::BitFont;
use crate::rules::ruleset::RuleSet;
use crate::sim::intern::InternedId;
use crate::sim::replay::{ReplayEvent, ReplayEventKind};
use crate::ui::game_screen::GameScreen;
use crate::ui::shell::geom::RectPx;
use vera20k_gui::Rect;

type Rgb = [u8; 3];
const LIGHT: Rgb = [236, 234, 207];
const ACCENT: Rgb = [244, 197, 74];
const PANEL: Rgb = [12, 19, 23];
const PLATE: Rgb = [47, 61, 66];
const EMPTY_LINE: Rgb = [84, 95, 99];
/// The part of the line that a drag shows without waiting.
const KEPT_LINE: Rgb = [58, 142, 158];
/// The stretch of a big battle, under the line.
const BATTLE: Rgb = [222, 84, 52];
/// The buttons' own colour on the Allied, the Soviet and Yuri's bar.
const SIDES: [Rgb; 3] = [[125, 185, 255], [240, 192, 80], [206, 160, 255]];

/// A view that the replay can show.
pub struct ReplayView {
    pub view: WatchView,
    /// The number key that shows it.
    pub key: usize,
    pub name: String,
    pub rgb: Rgb,
}

/// The replay bar as this frame shows it.
pub struct ReplayScreen {
    pub bar: ReplayBar,
    pub time: ReplayTime,
    pub views: Vec<ReplayView>,
    /// The number of the view shown, in `views`, and of the one after it.
    pub view: usize,
    next: usize,
    side: i32,
    /// What the timeline marks, each with its colour: its player's.
    events: Vec<(ReplayEvent, Rgb)>,
    /// The event under the pointer: its place on the line and its words.
    pointed: Option<(i32, Vec<(String, Rgb)>)>,
}

/// The players that the replay can follow, by name.
pub fn player_names(match_state: PresentationMatch<'_>, rules: Option<&RuleSet>) -> Vec<String> {
    let (views, ..) = views(match_state, rules);
    views.into_iter().skip(1).map(|view| view.name).collect()
}

fn colours<'a>(
    match_state: PresentationMatch<'a>,
    rules: Option<&'a RuleSet>,
) -> HouseUiSources<'a> {
    let colors = match_state.match_presentation.house_color_map();
    HouseUiSources::new(colors, rules, None, "Computer")
}

/// The whole map, then each player that the recording can follow; the number
/// of the view shown and of the one after it.
fn views(
    match_state: PresentationMatch<'_>,
    rules: Option<&RuleSet>,
) -> (Vec<ReplayView>, usize, usize) {
    let whole = ReplayView {
        view: WatchView::ReplayObserver,
        key: 0,
        name: tr("VERA:ReplayWholeMap"),
        rgb: LIGHT,
    };
    let mut views = vec![whole];
    let Some(runtime) = match_state.sim_runtime.presentation() else {
        return (views, 0, 0);
    };
    let sim = &runtime.simulation;
    let sources = colours(match_state, rules);
    for card in 0..8 {
        if let Some(view @ WatchView::Player(owner)) = watching::replay_card_view(sim, card) {
            let house = sim.interner().resolve(owner);
            let name = match_state.match_diagnostics.controller_label(house);
            views.push(ReplayView {
                view,
                key: card + 1,
                name: name.unwrap_or(house).to_owned(),
                rgb: sources.text_rgb(sim, owner),
            });
        }
    }
    let session = sim.session();
    let shown = (!session.replay_observer())
        .then(|| session.current_house().map(WatchView::Player))
        .flatten()
        .and_then(|shown| views.iter().position(|view| view.view == shown))
        .unwrap_or(0);
    let next = watching::replay_key_view(sim, winit::keyboard::KeyCode::Tab)
        .and_then(|next| views.iter().position(|view| view.view == next))
        .unwrap_or(shown);
    (views, shown, next)
}

/// The bar of a replay on the match screen, and `None` on any other screen.
pub fn on_screen(
    platform: &PlatformState,
    renderer: &RendererState,
    screen: &GameScreen,
    match_state: PresentationMatch<'_>,
    rules: Option<&RuleSet>,
    settings: &RetailOptionsProfile,
) -> Option<ReplayScreen> {
    if *screen != GameScreen::InGame {
        return None;
    }
    let time = match_state.match_diagnostics.replay_time()?;
    let spec = match_state.match_presentation.sidebar_layout_spec();
    let (x, y, w, h) =
        crate::app::input::camera::tactical_viewport_px(platform, renderer, screen, spec, settings);
    let frame = crate::app::presentation::sidebar_surface::sidebar_frame(
        platform, settings, renderer, screen, spec,
    );
    let strip = crate::app::presentation::sidebar_build::command_bar::layout_and_slots(
        platform, renderer, screen, match_state, rules, settings,
    )
    .and_then(|(bar, _)| {
        let place = |rect| {
            let [x, y, w, h] = frame.bar_rect_to_frame_px(rect);
            RectPx::new(x, y, w, h)
        };
        let first = place(bar.slot(0)?);
        Some(CommandStrip {
            area: RectPx {
                w: place(bar.right_cap).x - first.x,
                ..first
            },
            tile: first.w,
            tiles: bar.tile_count as i32,
        })
    });
    let (views, view, next) = views(match_state, rules);
    let font = &renderer.bit_font;
    let width = |text: &str| font.text_width(text) as i32;
    let names: Vec<_> = views.iter().map(|view| width(&view.name)).collect();
    let bar = ReplayBar::new(ReplayBarSpace {
        style: settings.replay().bar,
        battlefield: RectPx::new(x as i32, y as i32, w as i32, h as i32),
        strip,
        font_height: font.cell_height() as i32,
        // Digits may differ in width: no clock is wider than this one.
        clock: width(&"00:00 / 00:00".replace('0', "8")).max(width(&clock(&time))),
        names: &names,
        view,
    })?;
    let side =
        crate::app::presentation::sidebar_render::current_sidebar_side(match_state.sim_runtime, rules);
    let events = match_state.sim_runtime.presentation().map(|runtime| {
        let sources = colours(match_state, rules);
        let events = match_state.match_diagnostics.replay_events();
        let colour = |event: &ReplayEvent| {
            let house = player_of(event);
            house.map_or(BATTLE, |house| sources.text_rgb(&runtime.simulation, house))
        };
        events.iter().map(|event| (event.clone(), colour(event))).collect()
    });
    Some(ReplayScreen {
        bar,
        events: events.unwrap_or_default(),
        pointed: None,
        time,
        views,
        view,
        next,
        side,
    })
}

fn player_of(event: &ReplayEvent) -> Option<InternedId> {
    match event.kind {
        ReplayEventKind::Battle { .. } => None,
        ReplayEventKind::BuildingsLost { house, .. }
        | ReplayEventKind::SuperWeapon { house, .. }
        | ReplayEventKind::Defeated { house } => Some(house),
    }
}

fn clock(time: &ReplayTime) -> String {
    if time.seeking {
        format!("{} > {}", time.clock(time.position), time.clock(time.shown))
    } else {
        format!("{} / {}", time.clock(time.shown), time.clock(time.total))
    }
}

/// Between a replay tip's text and its key, which may be empty.
pub(crate) const TIP_KEY: char = '\t';

/// `text`, then the key that does the same; the tip draws it in a box.
pub(crate) fn with_key(text: String, key: &str) -> String {
    format!("{text}{TIP_KEY}{key}")
}

impl ReplayScreen {
    /// The view that a button of the bar asks for.
    pub fn asked_view(&self, button: ReplayButton) -> Option<WatchView> {
        let index = match button {
            ReplayButton::NextView => self.next,
            ReplayButton::View(index) => index,
            _ => return None,
        };
        self.views.get(index).map(|view| view.view)
    }

    /// Put the event under the pointer into words.
    pub fn point_at(
        &mut self,
        cursor: (i32, i32),
        match_state: PresentationMatch<'_>,
        rules: Option<&RuleSet>,
        strings: &Strings,
    ) {
        let Self { bar, time, events, .. } = self;
        if !time.can_seek || time.dragging || !bar.on_timeline(cursor.0, cursor.1) {
            return;
        }
        let at = bar.event_at(cursor.0, events.iter().map(|(event, _)| event), time.total);
        let Some((event, colour)) = at.map(|at| &events[at]) else {
            return;
        };
        let count = |key, count: u32| tr_fill(key, &[("count", &count)]);
        let what = match &event.kind {
            ReplayEventKind::Battle { units } => count("VERA:ReplayEventBattle", *units),
            ReplayEventKind::BuildingsLost { count: lost, .. } => {
                count("VERA:ReplayEventBuildings", *lost)
            }
            ReplayEventKind::SuperWeapon { name, .. } => {
                let weapon = rules.and_then(|rules| rules.super_weapon(name));
                let shown = type_ui_name(
                    weapon.and_then(|weapon| weapon.ui_name.as_deref()),
                    strings.table(),
                );
                if shown.is_empty() { name.clone() } else { shown }
            }
            ReplayEventKind::Defeated { .. } => tr("VERA:ReplayEventDefeated"),
        };
        let mut words = vec![(time.clock(event.first), ACCENT)];
        if let Some(house) = player_of(event)
            && let Some(runtime) = match_state.sim_runtime.presentation()
        {
            let section = runtime.simulation.interner().resolve(house);
            let name = match_state
                .match_diagnostics
                .controller_label(section)
                .map(str::to_owned)
                .or_else(|| house_ui_name(match_state.sim_runtime, rules, strings, house));
            words.push((name.unwrap_or_else(|| section.to_owned()), *colour));
        }
        words.push((what, LIGHT));
        self.pointed = Some((bar.x_at(event.first, time.total), words));
    }

    /// What a button does, and its key.
    pub fn tip(&self, button: ReplayButton) -> String {
        use ReplayButton as B;
        let jump = |key, seconds: i32| tr_fill(key, &[("seconds", &seconds)]);
        match button {
            B::Start => with_key(tr("VERA:ReplayTipStart"), "Home"),
            B::End => with_key(tr("VERA:ReplayTipEnd"), "End"),
            B::Back => with_key(jump("VERA:ReplayTipBack", 60), "PgUp"),
            B::Forward => with_key(jump("VERA:ReplayTipForward", 60), "PgDn"),
            B::BackShort => with_key(jump("VERA:ReplayTipBack", 10), "["),
            B::ForwardShort => with_key(jump("VERA:ReplayTipForward", 10), "]"),
            B::Previous => with_key(tr("VERA:ReplayTipPrevious"), ","),
            B::Next => with_key(tr("VERA:ReplayTipNext"), "."),
            B::PlayPause if self.time.paused => with_key(tr("VERA:ReplayPlay"), "Space"),
            B::PlayPause => with_key(tr("VERA:ReplayPause"), "Space"),
            B::Slower => with_key(tr("VERA:ReplayTipSlower"), "-"),
            B::Faster => with_key(tr("VERA:ReplayTipFaster"), "="),
            B::NextSpeed | B::Speed(_) => with_key(
                tr_fill(
                    "VERA:ReplayTipSpeed",
                    &[("speed", &self.time.speed.label())],
                ),
                "",
            ),
            B::NextView => with_key(
                tr_fill(
                    "VERA:ReplayTipNextView",
                    &[
                        ("name", &self.views[self.view].name),
                        ("next", &self.views[self.next].name),
                    ],
                ),
                "Tab",
            ),
            B::View(index) => self.views.get(index).map_or_else(String::new, |view| {
                with_key(
                    tr_fill("VERA:ReplayTipView", &[("name", &view.name)]),
                    &view.key.to_string(),
                )
            }),
            B::Seek(_) => String::new(),
        }
    }
}

/// A picture of 22 by 13 pixels.
type Icon = [&'static str; 13];

/// The start's picture turned round.
const END: Icon = [
    "......................",
    "...#.............##...",
    "...####..........##...",
    "...######........##...",
    "...########......##...",
    "...###########...##...",
    "...############..##...",
    "...###########...##...",
    "...########......##...",
    "...######........##...",
    "...####..........##...",
    "...#.............##...",
    "......................",
];
/// One frame forward; one frame back is it turned round.
const STEP: Icon = [
    "......................",
    "......###..#..........",
    "......###..##.........",
    "......###..####.......",
    "......###..#####......",
    "......###..#######....",
    "......###..########...",
    "......###..#######....",
    "......###..#####......",
    "......###..####.......",
    "......###..##.........",
    "......###..#..........",
    "......................",
];
const PLAY: Icon = [
    "......#...............",
    "......###.............",
    "......#####...........",
    "......#######.........",
    "......########........",
    "......##########......",
    "......############....",
    "......##########......",
    "......########........",
    "......#######.........",
    "......#####...........",
    "......###.............",
    "......#...............",
];
const PAUSE: Icon = [".....####....####....."; 13];
const EYE: Icon = [
    "......................",
    "........######........",
    ".....############.....",
    "....##############....",
    "...######....######...",
    "..######......######..",
    ".#######......#######.",
    "..######......######..",
    "...######....######...",
    "....##############....",
    ".....############.....",
    "........######........",
    "......................",
];
const ICON: [i32; 2] = [22, 13];

/// A mark on the timeline: seven by seven pixels, across the line.
const MARK_ROWS: i32 = 7;
type Mark = [&'static str; MARK_ROWS as usize];
const SUPER_WEAPON: Mark = [
    "...#...",
    "..###..",
    ".#####.",
    "#######",
    ".#####.",
    "..###..",
    "...#...",
];
const BUILDINGS: Mark = [
    "...#...",
    "..###..",
    ".#####.",
    "#######",
    ".#####.",
    ".##.##.",
    ".##.##.",
];
const DEFEATED: Mark = [
    "##...##",
    "###.###",
    ".#####.",
    "..###..",
    ".#####.",
    "###.###",
    "##...##",
];

/// The runs of a picture's row, as start and length.
fn runs(row: &str) -> impl Iterator<Item = (i32, i32)> + '_ {
    let mut at = 0;
    row.split_inclusive('.').filter_map(move |part| {
        let start = at;
        at += part.len() as i32;
        let filled = part.trim_end_matches('.').len() as i32;
        (filled > 0).then_some((start, filled))
    })
}

fn mixed(color: Rgb, with: Rgb, percent: u32) -> Rgb {
    std::array::from_fn(|i| {
        ((u32::from(color[i]) * (100 - percent) + u32::from(with[i]) * percent) / 100) as u8
    })
}

/// A picture's colour from its top to its bottom, as the bar's own buttons
/// are shaded.
fn shade(color: Rgb, row: usize) -> Rgb {
    match row {
        0..=2 => mixed(color, [255; 3], 60),
        3..=4 => mixed(color, [255; 3], 30),
        5..=8 => color,
        9..=10 => mixed(color, [0; 3], 20),
        _ => mixed(color, [0; 3], 40),
    }
}

/// Draw the bar. `kept` are the times that a drag shows at once.
pub(super) fn draw(
    screen: &ReplayScreen,
    font: &BitFont,
    offset: [f32; 2],
    cursor: (i32, i32),
    kept: Option<(usize, usize)>,
    panels: &mut Vec<SpriteInstance>,
    glyphs: &mut Vec<SpriteInstance>,
) {
    let ReplayScreen { bar, time, views, .. } = screen;
    let mut hud = TextHud::named("ReplayControls");
    hud.begin();
    let at = |x: i32, y: i32| [x as f32 + offset[0], y as f32 + offset[1]];
    let mut fill = |area: RectPx, color, depth| {
        if area.w > 0 && area.h > 0 {
            hud.fill(
                Rect::new(area.x, area.y, area.w, area.h),
                at(area.x, area.y),
                [area.w as f32, area.h as f32],
                rgb(color),
                depth,
            );
        }
    };
    let cell = font.cell_height() as i32;
    let width = |text: &str| font.text_width(text) as i32;
    let mut texts: Vec<(String, i32, i32, Rgb)> = Vec::new();
    // `text` in `area`: its left edge `inset` pixels in, or in the middle.
    let mut write = |text: String, area: RectPx, inset: Option<i32>, color| {
        let x = area.x + inset.unwrap_or((area.w - width(&text)) / 2);
        texts.push((text, x, area.y + (area.h - cell) / 2, color));
    };

    if let Some(area) = bar.panel {
        fill(area, PANEL, 0.000219);
        fill(RectPx { h: 1, ..area }, [126, 142, 145], 0.000218);
    }

    // The timeline.
    let line = bar.line;
    let part = |from: i32, to: i32, grow: i32| {
        RectPx::new(from, line.y - grow, to - from, line.h + 2 * grow)
    };
    fill(line, EMPTY_LINE, 0.000218);
    if time.can_seek {
        let x = |index| bar.x_at(index, time.total);
        if let Some((from, to)) = kept {
            fill(part(x(from), x(to), 2 * bar.scale), KEPT_LINE, 0.0002178);
            fill(part(x(from), x(to), 0), EMPTY_LINE, 0.0002175);
        }
        fill(part(line.x, x(time.position), 0), ACCENT, 0.000217);
        let mut stride = time.rate.max(1) * 60;
        while time.total / stride > (line.w / 10).max(1) as usize {
            stride *= 5;
        }
        for index in (stride..time.total).step_by(stride) {
            fill(part(x(index), x(index) + 1, bar.scale), [183, 187, 174], 0.000216);
        }
        let size = bar.scale;
        let top = line.y + line.h / 2 - (MARK_ROWS * size + 1) / 2;
        for (event, colour) in &screen.events {
            let first = x(event.first);
            let picture = match event.kind {
                ReplayEventKind::Battle { .. } => {
                    let wide = bar.battle_end(event, time.total) - first;
                    let under = line.y + line.h + size;
                    fill(RectPx::new(first, under, wide, 2 * size), *colour, 0.0002158);
                    continue;
                }
                ReplayEventKind::BuildingsLost { .. } => &BUILDINGS,
                ReplayEventKind::SuperWeapon { .. } => &SUPER_WEAPON,
                ReplayEventKind::Defeated { .. } => &DEFEATED,
            };
            let run = |row: i32, (start, length): (i32, i32), grow: i32| {
                RectPx::new(
                    first - bar.mark_reach() + start * size - grow,
                    top + row * size - grow,
                    length * size + 2 * grow,
                    size + 2 * grow,
                )
            };
            // A dark edge, then the mark: what is drawn later covers.
            for (grow, colour) in [(1, [0; 3]), (0, *colour)] {
                for (row, pixels) in (0..).zip(picture) {
                    for part in runs(pixels) {
                        fill(run(row, part, grow), colour, 0.0002155);
                    }
                }
            }
        }
        let middle = x(time.shown);
        let half = 3 * bar.scale;
        fill(part(middle - half, middle + half + 1, 3 * bar.scale), LIGHT, 0.000215);
    }

    // The view names of the large bar.
    for &(place, index) in &bar.views {
        let Some(view) = views.get(index) else { continue };
        let shown = index == screen.view;
        let plate = if shown { ACCENT } else { PLATE };
        let hovered = place.contains(cursor.0, cursor.1) && !shown;
        fill(place, if hovered { mixed(plate, LIGHT, 25) } else { plate }, 0.000218);
        write(view.name.clone(), place, None, if shown { PANEL } else { view.rgb });
    }

    // The buttons.
    let side = SIDES[usize::try_from(screen.side).unwrap_or(0).min(2)];
    for &(place, button) in &bar.buttons {
        use ReplayButton as B;
        let color = match button {
            B::PlayPause | B::NextSpeed => ACCENT,
            B::Slower | B::Faster => side,
            B::NextView => views[screen.view].rgb,
            _ if time.can_seek => side,
            _ => [110, 118, 120],
        };
        let color = if place.contains(cursor.0, cursor.1) && !time.dragging {
            mixed(color, [255; 3], 55)
        } else {
            color
        };
        let (picture, turned) = match button {
            B::Start => (&END, true),
            B::End => (&END, false),
            B::Previous => (&STEP, true),
            B::Next => (&STEP, false),
            B::PlayPause if time.paused => (&PLAY, false),
            B::PlayPause => (&PAUSE, false),
            B::NextView => (&EYE, false),
            _ => {
                let label = match button {
                    B::Back => "-60s",
                    B::BackShort => "-10s",
                    B::ForwardShort => "+10s",
                    B::Forward => "+60s",
                    B::Slower => "-",
                    B::Faster => "+",
                    _ => time.speed.label(),
                };
                write(label.to_owned(), place, None, color);
                continue;
            }
        };
        let size = ICON.map(|pixels| pixels * bar.scale);
        let named = button == B::NextView && bar.names_view;
        let left = place.x + if named { 4 * bar.scale } else { (place.w - size[0]) / 2 };
        let top = place.y + (place.h - size[1]) / 2;
        for (row, line) in picture.iter().enumerate() {
            for (start, length) in runs(line) {
                let start = if turned { ICON[0] - start - length } else { start };
                let run = RectPx::new(
                    left + start * bar.scale,
                    top + row as i32 * bar.scale,
                    length * bar.scale,
                    bar.scale,
                );
                fill(run, shade(color, row), 0.000215);
            }
        }
        if named {
            let inset = 4 * bar.scale + size[0] + 4;
            write(views[screen.view].name.clone(), place, Some(inset), color);
        }
    }

    let text = clock(time);
    let busy = time.seeking || time.dragging;
    let inset = bar.clock.w - width(&text);
    write(text, bar.clock, Some(inset), if busy { ACCENT } else { LIGHT });

    // The time under the pointer, or that a jump failed, over the line.
    let pointed = time.can_seek && (time.dragging || bar.on_timeline(cursor.0, cursor.1));
    let (label, middle) = if let Some((x, words)) = &screen.pointed {
        (words.clone(), *x)
    } else if pointed {
        let index = if time.dragging {
            time.shown
        } else {
            bar.pointer_index(cursor.0, *time)
        };
        let x = cursor.0.clamp(line.x, line.x + line.w);
        (vec![(time.clock(index), ACCENT)], x)
    } else {
        let failed = time.failed.then(|| (tr("VERA:ReplaySeekFailed"), ACCENT));
        (Vec::from_iter(failed), bar.x_at(time.shown, time.total))
    };
    if !label.is_empty() {
        const APART: i32 = 8;
        let w = label.iter().map(|(word, _)| width(word) + APART).sum::<i32>() - APART + 12;
        let left = (middle - w / 2).clamp(line.x, (line.x + line.w - w).max(line.x));
        let box_ = RectPx::new(left, bar.time_box_top(cell), w, cell + 6);
        fill(box_, ACCENT, 0.0002142);
        fill(RectPx::new(left + 1, box_.y + 1, w - 2, box_.h - 2), [0; 3], 0.0002141);
        let mut inset = 6;
        for (word, colour) in label {
            let next = inset + width(&word) + APART;
            write(word, box_, Some(inset), colour);
            inset = next;
        }
    }

    for (text, x, y, color) in texts {
        hud.text(
            Rect::new(x, y, width(&text), cell),
            &text,
            at(x, y),
            rgb(color),
            Some((0.000214, 0)),
        );
    }
    hud.finish(font);
    panels.extend(hud.boxes().copied());
    glyphs.extend(hud.glyphs().copied());
}

#[cfg(all(test, tests_app_presentation))]
mod tests {
    use super::*;

    #[test]
    fn the_pictures_are_whole_and_read_as_runs() {
        for icon in [END, STEP, PLAY, PAUSE, EYE] {
            for (row, mirror) in icon.iter().zip(icon.iter().rev()) {
                assert_eq!(row.len(), ICON[0] as usize);
                assert_eq!(row, mirror, "the same above and below");
                let filled: i32 = runs(row).map(|(_, length)| length).sum();
                assert_eq!(filled as usize, row.matches('#').count());
            }
        }
        for mark in [SUPER_WEAPON, BUILDINGS, DEFEATED] {
            assert!(mark.iter().all(|row| row.len() == 7), "three to each side");
        }
        assert_eq!(runs(EYE[4]).collect::<Vec<_>>(), [(3, 6), (13, 6)]);
    }
}
