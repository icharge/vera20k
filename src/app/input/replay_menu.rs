//! The pause menu over a watched replay: its options and Load Replay's list.
//! The buttons, title and status line are the pause menu's
//! ([`super::pause_menu`]), the places [`crate::ui::shell::replay_menu`]'s.

use std::path::{Path, PathBuf};

use vera20k_gui::{Gui, NodeId, Prop, Value};

use crate::app::input::menus_state::MatchMenusState;
use crate::app::input::pause_menu::PauseMenuAction;
use crate::app::match_runtime::frame_pacer::ReplaySpeed;
use crate::app::match_runtime::replay_options::ReplayBarStyle;
use crate::app::persistence::options_profile::RetailOptionsProfile;
use crate::app::presentation::state::MatchPresentationState;
use crate::app::recent_replays::RecentReplay;
use crate::i18n::{tr, tr_fill};
use crate::ui::shell::controller::DialogController;
use crate::ui::shell::page::{self, PageEvent};
use crate::ui::shell::pause_menu::PauseMenuTemplate;
use crate::ui::shell::replay_menu::{
    self as places, BAR_LABELS, BARS, HEADING_LABELS, HEADINGS, KEYS, LIST, NOTICE, ReplayCheck,
    SPEEDS,
};

/// A change of the menu's options, which takes effect at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayChoice {
    Check(ReplayCheck, bool),
    Bar(ReplayBarStyle),
    Speed(ReplaySpeed),
}

/// What only the shell can do: leave this replay, or show another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplayRequest {
    Leave,
    Watch(PathBuf),
}

/// The open menu of a replay.
#[derive(Default)]
pub struct ReplayMenu {
    /// "Replay paused at 06:24".
    paused_at: String,
    /// The match: its kind, players and length.
    game: String,
    replays: Vec<RecentReplay>,
    /// The replay being watched is the first of `replays`; it cannot be
    /// chosen.
    watched: bool,
    /// The replay asked for could not be read.
    refused: bool,
    request: Option<ReplayRequest>,
}

impl ReplayMenu {
    pub fn new(clock: &str, game: String) -> Self {
        Self {
            paused_at: tr_fill("VERA:ReplayPausedAt", &[("time", &clock)]),
            game,
            ..Self::default()
        }
    }

    /// Fill Load Replay's list, the replay being watched first.
    pub fn list(&mut self, mut replays: Vec<RecentReplay>, watched: Option<&Path>) {
        let place = replays
            .iter()
            .position(|replay| Some(replay.path.as_path()) == watched);
        if let Some(place) = place {
            replays[..=place].rotate_right(1);
        }
        self.watched = place.is_some();
        self.replays = replays;
        self.refused = false;
    }

    /// The replay asked for could not be read: say so under the list.
    pub fn refuse(&mut self) {
        self.refused = true;
    }

    pub fn ask(&mut self, request: ReplayRequest) {
        self.request = Some(request);
    }

    pub fn take_request(&mut self) -> Option<ReplayRequest> {
        self.request.take()
    }

    /// The file of the list's row `index`.
    pub fn replay(&self, index: usize) -> Option<&Path> {
        Some(self.replays.get(index)?.path.as_path())
    }

    pub fn replays(&self) -> &[RecentReplay] {
        &self.replays
    }

    /// The list's row of the replay being watched.
    pub fn watched(&self) -> Option<usize> {
        self.watched.then_some(0)
    }

    /// The text of control `id`, which its node does not hold.
    pub fn text(&self, id: u16) -> Option<String> {
        if let Some((row, key)) = places::key_row(id) {
            let (name, text) = KEYS[row];
            return Some(match key {
                true if name.is_empty() => tr(places::DRAG),
                true => name.to_owned(),
                false => tr(text),
            });
        }
        if let Some(check) = ReplayCheck::ALL.into_iter().find(|check| check.id() == id) {
            return Some(tr(check.label()));
        }
        let named = |ids: &[u16], labels: &[&'static str]| {
            let index = ids.iter().position(|of| *of == id)?;
            Some(labels[index])
        };
        if let Some(label) = named(&BARS, &BAR_LABELS).or_else(|| named(&HEADINGS, &HEADING_LABELS))
        {
            return Some(tr(label));
        }
        if let Some(speed) = SPEEDS.iter().position(|of| *of == id) {
            return Some(ReplaySpeed::ALL[speed].label().to_owned());
        }
        match id {
            places::PAUSED_AT => Some(self.paused_at.clone()),
            places::MATCH => Some(self.game.clone()),
            places::KEYS_TITLE => Some(tr("VERA:ReplayKeys")),
            places::OPTIONS_TITLE => Some(tr("VERA:ReplayOptions")),
            places::BAR_CAPTION => Some(tr("VERA:ReplayBar")),
            places::SPEED_CAPTION => Some(tr("VERA:ReplayOpeningSpeed")),
            NOTICE if self.refused => Some(tr("VERA:ReplayRefused")),
            NOTICE => Some(String::new()),
            _ => None,
        }
    }
}

/// The bar or speed button that shows the choice in force.
pub fn chosen(settings: &RetailOptionsProfile, id: u16) -> Option<bool> {
    let options = settings.replay();
    if let Some(bar) = BARS.iter().position(|of| *of == id) {
        return Some(ReplayBarStyle::ALL[bar] == options.bar);
    }
    let speed = SPEEDS.iter().position(|of| *of == id)?;
    Some(ReplaySpeed::ALL[speed] == options.speed)
}

/// Bring the page's controls up to date with the options and the list.
pub fn sync(
    gui: &mut Gui,
    root: NodeId,
    template: PauseMenuTemplate,
    checks: [bool; 3],
    rows: usize,
    watched: Option<usize>,
) {
    match template {
        PauseMenuTemplate::Replay => {
            for check in ReplayCheck::ALL {
                let on = Value::Bool(checks[check as usize]);
                page::set(gui, root, check.id(), Prop::Checked, on);
                // Its text takes the press too, not only the box.
                if let Some(rect) = page::get(gui, root, check.id(), Prop::Rect).cloned() {
                    page::set(gui, root, check.id(), Prop::HitRect, rect);
                }
            }
        }
        PauseMenuTemplate::ReplayList => {
            if let Some(list) = gui.find_id(root, LIST.into()) {
                page::set_if_changed(gui, list, Prop::RowCount, Value::Int(rows as i32));
                let row = watched.map_or(-1, |row| row as i32);
                page::set_if_changed(gui, list, Prop::DisabledRow, Value::Int(row));
            }
        }
        _ => {}
    }
}

/// The options that are on, in [`ReplayCheck::ALL`]'s order.
pub fn checks(presentation: &MatchPresentationState, settings: &RetailOptionsProfile) -> [bool; 3] {
    ReplayCheck::ALL.map(|check| match check {
        ReplayCheck::HideControls => settings.replay().hide_controls,
        ReplayCheck::TeamColours => presentation.colors().team_colors_enabled(),
        ReplayCheck::SuperweaponTimers => presentation.toggles().superweapon_building_timers(),
    })
}

/// The row chosen on Load Replay's list.
pub fn selected(ui: &DialogController, menus: &MatchMenusState) -> Option<usize> {
    let root = ui.root_in(PauseMenuTemplate::ReplayList.dialog())?;
    let row = page::int(ui.gui(), root, LIST, Prop::Selected)?;
    let menu = menus.replay_menu()?;
    usize::try_from(row)
        .ok()
        .filter(|row| *row < menu.replays.len() && menu.watched() != Some(*row))
}

/// What a control's event asks for; the buttons of the column are the pause
/// menu's.
pub fn action(event: &PageEvent) -> Option<PauseMenuAction> {
    let choice = match *event {
        PageEvent::Toggled(id, on) => {
            let check = ReplayCheck::ALL
                .into_iter()
                .find(|check| check.id() == id)?;
            ReplayChoice::Check(check, on)
        }
        PageEvent::Activated(id) => {
            let index = |ids: &[u16]| ids.iter().position(|of| *of == id);
            match (index(&BARS), index(&SPEEDS)) {
                (Some(bar), _) => ReplayChoice::Bar(ReplayBarStyle::ALL[bar]),
                (_, Some(speed)) => ReplayChoice::Speed(ReplaySpeed::ALL[speed]),
                _ => return None,
            }
        }
        PageEvent::DoubleClicked(LIST, row) => {
            return Some(PauseMenuAction::WatchReplay(row as usize));
        }
        _ => return None,
    };
    Some(PauseMenuAction::Replay(choice))
}

#[cfg(all(test, tests_app_menus))]
mod tests {
    use super::*;
    use crate::ui::shell::replay_menu::{BOXES, ReplayPage};

    #[test]
    fn every_control_of_the_menu_has_a_text() {
        let menu = ReplayMenu::new("06:24", "Skirmish".to_owned());
        for page in [ReplayPage::Menu, ReplayPage::List] {
            for id in page.ids() {
                if BOXES.contains(&id) || id == LIST {
                    continue;
                }
                let text = menu.text(id).unwrap_or_else(|| panic!("{id:#x}"));
                assert!(!text.contains("MISSING"), "{text}");
                assert_eq!(text.is_empty(), id == NOTICE, "{id:#x}");
            }
        }
        assert!(menu.text(places::PAUSED_AT).unwrap().contains("06:24"));
    }

    #[test]
    fn controls_ask_for_the_option_they_show() {
        let of = |event| action(&event);
        assert_eq!(
            of(PageEvent::Activated(BARS[1])),
            Some(PauseMenuAction::Replay(ReplayChoice::Bar(
                ReplayBarStyle::Large
            )))
        );
        assert_eq!(
            of(PageEvent::Activated(SPEEDS[0])),
            Some(PauseMenuAction::Replay(ReplayChoice::Speed(
                ReplaySpeed::ALL[0]
            )))
        );
        assert_eq!(
            of(PageEvent::Toggled(ReplayCheck::TeamColours.id(), true)),
            Some(PauseMenuAction::Replay(ReplayChoice::Check(
                ReplayCheck::TeamColours,
                true
            )))
        );
        assert_eq!(
            of(PageEvent::DoubleClicked(LIST, 3)),
            Some(PauseMenuAction::WatchReplay(3))
        );
        assert_eq!(of(PageEvent::Activated(LIST)), None);
    }

    #[test]
    fn the_watched_replay_comes_first_and_cannot_be_chosen() {
        let replays = || ["new", "watched", "old"].map(RecentReplay::for_test).into();
        let names = |menu: &ReplayMenu| -> Vec<_> {
            let name = |replay: &RecentReplay| replay.path.display().to_string();
            menu.replays().iter().map(name).collect()
        };
        let mut menu = ReplayMenu::default();
        menu.list(replays(), Some(Path::new("watched")));
        assert_eq!(names(&menu), ["watched", "new", "old"]);
        assert_eq!(menu.watched(), Some(0));
        // A replay from outside the folder is not on the list.
        menu.list(replays(), Some(Path::new("elsewhere")));
        assert_eq!(names(&menu), ["new", "watched", "old"]);
        assert_eq!(menu.watched(), None);
    }

    #[test]
    fn a_request_is_taken_once() {
        let mut menu = ReplayMenu::default();
        menu.ask(ReplayRequest::Leave);
        assert_eq!(menu.take_request(), Some(ReplayRequest::Leave));
        assert_eq!(menu.take_request(), None);
    }
}
