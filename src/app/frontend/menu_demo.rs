//! VERA's demo battlefield behind the main menu (`[VERA] MenuDemoMap=`,
//! docs/menu-demo.md).
//!
//! Off by default: an empty (or `Off`) value draws the retail `0xE2` menu over
//! its RA2TS movie exactly as gamemd does. A campaign mission (`ALL5`, or
//! `Allied`, `Soviet` or `BootCamp` for a campaign's first) or `Random` (a
//! battle between computer armies on a random map, the player watching) is
//! loaded in the background once the real menu is at rest; its world stays
//! installed and the menu draws over the live battlefield with its movie
//! translucent.
//!
//! The demo is presentation only: it reads the same loading pipeline a
//! campaign start uses, so the map is the authored mission, and it never
//! changes the simulation's rules. It is abandoned for the rest of the
//! process as soon as a real match starts.

use crate::app::AppState;
use crate::app::input::precedence::{ModalPage, ScreenPage};
use crate::sim::house_state::HouseOutcomeKind;
use crate::ui::game_screen::GameScreen;
use crate::ui::main_menu_shell::MenuBackground;

/// How long a random battle plays before another takes its place, in
/// milliseconds. The player watches as an observer, whose house the game
/// counts as beaten from the start, so no outcome tells when the computer
/// armies have finished: the clock alone does.
const RANDOM_BATTLE_MAX_MS: u64 = 12 * 60 * 1000;

/// The computer armies a random battle seats, at most: fewer when the map
/// has fewer starts.
const RANDOM_BATTLE_ARMIES: usize = 4;

/// How far the demo has got this run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum MenuDemoPhase {
    /// No demo has been considered yet.
    #[default]
    Idle,
    /// The campaign mission is being read by the loading pipeline.
    Loading,
    /// The world is installed and the menu draws over it.
    Running,
    /// The setting is off.
    Off,
    /// A real launch replaced the demo: it stays away for the rest of the
    /// run, whatever the setting.
    Abandoned,
    /// The campaign or its first mission could not be prepared.
    Failed,
}

/// The main menu's demo battlefield.
#[derive(Debug, Default)]
pub(crate) struct MenuDemo {
    phase: MenuDemoPhase,
    /// What is loaded or playing; never [`MenuBackground::Off`].
    source: Option<MenuBackground>,
    /// Options changed the setting: the next rest at the main menu starts
    /// what it names now.
    reconfigured: bool,
    /// When the battle on screen started, for [`RANDOM_BATTLE_MAX_MS`].
    started_ms: u64,
}

impl MenuDemo {
    #[cfg(test)]
    pub(crate) fn phase(&self) -> MenuDemoPhase {
        self.phase
    }

    pub(crate) fn is_running(&self) -> bool {
        self.phase == MenuDemoPhase::Running
    }

    pub(crate) fn is_idle(&self) -> bool {
        self.phase == MenuDemoPhase::Idle
    }

    /// Whether a battle is on its way behind the menu: not yet considered,
    /// loading, or asked for again by Options. A menu that shows the battle
    /// in place of its movie (Modern) waits on a dark backdrop meanwhile.
    pub(crate) fn coming(&self) -> bool {
        matches!(self.phase, MenuDemoPhase::Idle | MenuDemoPhase::Loading) || self.reconfigured
    }

    pub(crate) fn is_loading(&self) -> bool {
        self.phase == MenuDemoPhase::Loading
    }

    /// Whether the frame loop should give [`Self::maybe_start`] a turn: the
    /// demo has not been considered yet, or Options changed it.
    pub(crate) fn wants_start(&self) -> bool {
        self.is_idle() || (self.reconfigured && self.phase != MenuDemoPhase::Loading)
    }

    /// Options picked another background or menu style: it starts the next
    /// time the main menu is at rest. A demo a real launch replaced stays
    /// away.
    pub(crate) fn reconfigure(&mut self) {
        if self.phase != MenuDemoPhase::Abandoned {
            self.reconfigured = true;
        }
    }

    /// Options picked Classic, the retail menu: the battle on screen stops
    /// (its world stays loaded but no longer advances or draws), and another
    /// style starts one again ([`Self::reconfigure`]).
    pub(crate) fn stop(&mut self) {
        if self.phase != MenuDemoPhase::Abandoned {
            self.phase = MenuDemoPhase::Off;
            self.source = None;
            self.reconfigured = false;
        }
    }

    /// Whether the battle on screen should give way to a new one: a lost
    /// mission, or a random battle that has played its time.
    pub(crate) fn restart_due(
        &self,
        published: Option<HouseOutcomeKind>,
        app_voice_wait: Option<HouseOutcomeKind>,
        now_ms: u64,
    ) -> bool {
        match self.source {
            Some(MenuBackground::Random) => {
                now_ms.saturating_sub(self.started_ms) >= RANDOM_BATTLE_MAX_MS
            }
            _ => restart_requested(published, app_voice_wait),
        }
    }

    /// Every launch passes here before it reads a map. The demo's own start
    /// marks itself [`MenuDemoPhase::Loading`] first; any other launch ends
    /// the demo for the rest of the run rather than replace its world.
    pub(crate) fn launch_begins(&mut self) {
        if self.phase != MenuDemoPhase::Loading {
            self.phase = MenuDemoPhase::Abandoned;
            self.source = None;
            self.reconfigured = false;
        }
    }

    /// A world was installed: return `true` when it is the demo's, so the
    /// caller shows the main menu rather than the match.
    pub(crate) fn installed(&mut self) -> bool {
        if self.phase == MenuDemoPhase::Loading {
            self.phase = MenuDemoPhase::Running;
            self.started_ms = crate::app::match_runtime::frame_pacer::wall_clock_ms();
            if let Some(source) = &self.source {
                log::info!("Menu demo battlefield is up: {source:?}");
            }
            true
        } else {
            false
        }
    }

    /// A load attributed to the demo failed: keep the main menu reachable.
    pub(crate) fn load_failed(&mut self) {
        if self.phase == MenuDemoPhase::Loading {
            self.phase = MenuDemoPhase::Failed;
            self.source = None;
        }
    }

    /// Start the configured background on the first usable boot-menu pass,
    /// after startup movies and splash, before another page or load owns the
    /// screen; and again at the main menu's next rest after Options changed
    /// it ([`Self::reconfigure`]).
    pub(crate) fn maybe_start(&mut self, state: &mut AppState) {
        if !self.wants_start() {
            return;
        }
        let configured = configured_background(&state.persistence.options_profile);
        if configured == MenuBackground::Off {
            self.stop();
            return;
        }
        if state.frontend.screen != GameScreen::MainMenu
            || state.frontend.shell_route != crate::app::shell_route::ShellRoute::MainMenu
            || state.frontend.startup_splash.is_some()
            || state.frontend.fullscreen_movie.is_some()
            || state.frontend.loading_session.is_some()
            || state.process_assets.manager().is_none()
        {
            return;
        }
        self.reconfigured = false;
        self.begin(state, configured);
    }

    /// The battle on screen ended (or, for a random battle, ran its time):
    /// load the configured background again behind the same menu, or the
    /// one on screen when the setting is now off. The caller has already
    /// taken this state out of `frontend`.
    pub(crate) fn restart(&mut self, state: &mut AppState) {
        if !self.is_running() {
            return;
        }
        let configured = configured_background(&state.persistence.options_profile);
        let source = match configured {
            MenuBackground::Off => self.source.clone(),
            configured => Some(configured),
        };
        let Some(source) = source else {
            self.phase = MenuDemoPhase::Failed;
            return;
        };
        log::info!("Menu demo battlefield ended; starting it again");
        self.reconfigured = false;
        self.begin(state, source);
    }

    fn begin(&mut self, state: &mut AppState, source: MenuBackground) {
        self.phase = MenuDemoPhase::Loading;
        self.source = Some(source.clone());
        let started = match &source {
            MenuBackground::Off => false,
            MenuBackground::Mission(id) => begin_mission(state, id),
            MenuBackground::Random => begin_random_battle(state),
        };
        if !started && self.phase == MenuDemoPhase::Loading {
            self.phase = MenuDemoPhase::Failed;
            self.source = None;
        }
    }
}

/// What plays behind the menus. Classic is the retail menu and plays none;
/// Classic widescreen and Modern are drawn over a battle, the setting's, or
/// the Allied campaign's first mission when it names none.
pub(crate) fn configured_background(
    profile: &crate::app::persistence::options_profile::RetailOptionsProfile,
) -> MenuBackground {
    if !profile.menu_style.plays_battle() {
        return MenuBackground::Off;
    }
    match MenuBackground::from_ini_value(&profile.menu_demo_map) {
        MenuBackground::Off => MenuBackground::Mission(DEFAULT_MISSION.to_owned()),
        background => background,
    }
}

/// The battle the menus play when the player picked none.
pub(crate) const DEFAULT_MISSION: &str = "ALL1";

/// Load the campaign record `id` behind the menu; false when the campaign
/// list lacks it or it has no mission.
fn begin_mission(state: &mut AppState, id: &str) -> bool {
    state.process_assets.refresh_empty_campaigns_if_available();
    let Some(campaigns) = state.process_assets.campaigns() else {
        return false;
    };
    let mut clock = crate::app::match_bootstrap::OrdinaryMatchSeedClock;
    let startup = crate::app::match_bootstrap::prepare_campaign_startup(
        campaigns,
        id,
        state.persistence.options_profile.difficulty,
        None,
        crate::app::match_bootstrap::CampaignLaunchOptions::for_speed_control(
            state.frontend.campaign_speed_control,
            state.persistence.options_profile.game_speed,
        ),
        &mut clock,
    );
    let Some(startup) = startup else {
        log::warn!("Menu demo: campaign mission {id} is unavailable");
        return false;
    };
    log::info!(
        "Menu demo: loading {} ({id}) behind the main menu",
        startup.selected_map_file(),
    );
    crate::app::loading::pump::begin_loading(
        state,
        crate::app::loading::pump::LoadingRequest::campaign(startup.for_demo_without_movies()),
    );
    true
}

/// Seat computer armies of random sides and colours on a random Battle map
/// the player has, the player watching, and load it behind the menu. The
/// draws come from the wall clock, not any game random stream: the demo is
/// presentation and nothing reads them back.
fn begin_random_battle(state: &mut AppState) -> bool {
    use crate::skirmish_launch::{
        AiDifficulty, LaunchCountry, LaunchHumanRole, LaunchStartPosition, LaunchTeam,
        SkirmishAiSlot, SkirmishHumanSlot, SkirmishLaunchMode, SkirmishLaunchOptions,
        SkirmishLaunchSession, SkirmishLocalSlot,
    };
    let Some(mode) = crate::skirmish_modes::mode_by_id(
        &state.frontend.skirmish_modes,
        crate::skirmish_launch::BATTLE_MODE_ID,
    ) else {
        log::warn!("Menu demo: no Battle mode for a random battle");
        return false;
    };
    let maps: Vec<(String, usize)> = state
        .frontend
        .scenario_catalog
        .records()
        .iter()
        .filter(|record| {
            !record.is_online()
                && record.kind == crate::map::skirmish_scenarios::SkirmishScenarioKind::ConcreteMap
                && record.player_capacity >= 2
                && crate::map::skirmish_scenarios::record_matches_mode(record, mode)
        })
        .map(|record| {
            let starts = usize::try_from(record.player_capacity).unwrap_or(2);
            (record.file_name.clone(), starts)
        })
        .collect();
    let mut draw = RandomDraws::new(crate::app::match_runtime::frame_pacer::wall_clock_ms());
    let Some((map, starts)) = maps.get(draw.below(maps.len())).cloned() else {
        log::warn!("Menu demo: no Battle map for a random battle");
        return false;
    };
    let armies = starts.clamp(2, RANDOM_BATTLE_ARMIES);
    // Yuri's side is Yuri's Revenge's own.
    let countries = if crate::util::ra2_launch::enabled() {
        9
    } else {
        10
    };
    let mut colors: Vec<u8> = (0..8).collect();
    let mut opponents = Vec::with_capacity(armies);
    for index in 0..armies {
        let color = colors.remove(draw.below(colors.len()));
        opponents.push(SkirmishAiSlot {
            raw_slot_index: u8::try_from(index + 1).unwrap_or(1),
            country: LaunchCountry::from_country_index(draw.below(countries) as u32),
            country_random: false,
            color_index: color,
            color_random: false,
            start_position: LaunchStartPosition::Auto,
            team: LaunchTeam::None,
            difficulty: AiDifficulty::Hard,
        });
    }
    let observer = SkirmishHumanSlot {
        raw_slot_index: Some(0),
        name: crate::i18n::tr("VERA:MenuBackgroundObserver"),
        slot: SkirmishLocalSlot {
            country: LaunchCountry::America,
            country_random: false,
            color_index: colors.first().copied().unwrap_or(0),
            color_random: false,
            start_position: LaunchStartPosition::Auto,
            team: LaunchTeam::None,
        },
        role: LaunchHumanRole::from_observer(true),
    };
    let session = SkirmishLaunchSession::from_rows(
        SkirmishLaunchMode::from_game_mode(mode),
        Some(map.clone()),
        vec![observer],
        0,
        opponents,
        SkirmishLaunchOptions::default(),
    );
    log::info!("Menu demo: loading a random battle on {map} with {armies} computer armies");
    let seed = crate::app::match_bootstrap::read_match_seed(
        &mut crate::app::match_bootstrap::OrdinaryMatchSeedClock,
    );
    crate::app::loading::pump::begin_loading(
        state,
        crate::app::loading::pump::LoadingRequest::unverified_legacy_skirmish(session, seed),
    );
    true
}

/// A small xorshift stream for the random battle's seats; presentation only.
struct RandomDraws(u64);

impl RandomDraws {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    /// A value in `0..count`, or 0 when `count` is 0.
    fn below(&mut self, count: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        if count == 0 {
            0
        } else {
            (self.0 % count as u64) as usize
        }
    }
}

/// The House publishes its verdict before the app's voice wait/result route.
/// The demo has no in-game exit router, so either published result must end a
/// lost background mission before its end-game card can cover the shell.
pub(crate) fn restart_requested(
    published: Option<HouseOutcomeKind>,
    app_voice_wait: Option<HouseOutcomeKind>,
) -> bool {
    published == Some(HouseOutcomeKind::Defeat) || app_voice_wait == Some(HouseOutcomeKind::Defeat)
}

/// Only menu-owned screens and the launcher's keyboard modal may copy the
/// running battlefield into their shell frame.
pub(crate) fn draws_behind(
    running: bool,
    screen: &GameScreen,
    modal: Option<ModalPage>,
    page: ScreenPage,
) -> bool {
    running
        && *screen == GameScreen::MainMenu
        && matches!(modal, None | Some(ModalPage::Keyboard))
        && !matches!(page, ScreenPage::FullscreenMovie | ScreenPage::CreditsRoll)
}

#[cfg(all(test, tests_app_frontend))]
mod tests {
    use super::{MenuDemo, MenuDemoPhase, RANDOM_BATTLE_MAX_MS, draws_behind, restart_requested};
    use crate::app::input::precedence::{ModalPage, ScreenPage};
    use crate::sim::house_state::HouseOutcomeKind;
    use crate::ui::game_screen::GameScreen;
    use crate::ui::main_menu_shell::MenuBackground;

    #[test]
    fn a_random_battle_gives_way_only_when_its_time_is_up() {
        let mut demo = MenuDemo::default();
        demo.source = Some(MenuBackground::Random);
        demo.started_ms = 1_000;
        assert!(!demo.restart_due(None, None, 1_000 + RANDOM_BATTLE_MAX_MS - 1));
        assert!(demo.restart_due(None, None, 1_000 + RANDOM_BATTLE_MAX_MS));
        // The watching player's house counts as beaten from the first frame.
        assert!(!demo.restart_due(Some(HouseOutcomeKind::Defeat), None, 1_000));
        demo.source = Some(MenuBackground::Mission("ALL1".to_owned()));
        assert!(!demo.restart_due(Some(HouseOutcomeKind::Victory), None, u64::MAX));
        assert!(demo.restart_due(Some(HouseOutcomeKind::Defeat), None, 1_000));
    }

    #[test]
    fn only_classic_keeps_the_retail_menu_without_a_battle() {
        use crate::app::persistence::options_profile::RetailOptionsProfile;
        use crate::ui::main_menu_shell::MenuStyle;
        let mut profile = RetailOptionsProfile {
            menu_demo_map: "Random".to_owned(),
            ..RetailOptionsProfile::default()
        };
        assert_eq!(super::configured_background(&profile), MenuBackground::Off);
        for style in [MenuStyle::Widescreen, MenuStyle::Modern] {
            profile.menu_style = style;
            assert_eq!(
                super::configured_background(&profile),
                MenuBackground::Random
            );
        }
        profile.menu_demo_map.clear();
        assert_eq!(
            super::configured_background(&profile),
            MenuBackground::Mission("ALL1".to_owned())
        );
    }

    #[test]
    fn options_bring_a_demo_back_unless_a_real_launch_replaced_it() {
        let mut demo = MenuDemo::default();
        demo.phase = MenuDemoPhase::Off;
        assert!(!demo.wants_start());
        demo.reconfigure();
        assert!(demo.wants_start());
        let mut demo = MenuDemo::default();
        demo.phase = MenuDemoPhase::Running;
        demo.launch_begins();
        demo.reconfigure();
        assert!(!demo.wants_start());
    }

    #[test]
    fn a_real_launch_abandons_the_demo_and_its_own_load_does_not() {
        let mut demo = MenuDemo::default();
        demo.phase = MenuDemoPhase::Loading;
        demo.launch_begins();
        assert!(demo.is_loading(), "the demo's own load keeps its phase");
        assert!(demo.installed());
        assert!(demo.is_running());
        demo.launch_begins();
        assert_eq!(demo.phase(), MenuDemoPhase::Abandoned);
        assert!(!demo.is_running());
    }

    #[test]
    fn a_failed_demo_load_leaves_the_menu_working() {
        let mut demo = MenuDemo::default();
        demo.phase = MenuDemoPhase::Loading;
        demo.load_failed();
        assert_eq!(demo.phase(), MenuDemoPhase::Failed);
        assert!(!demo.installed());
    }

    #[test]
    fn published_defeat_restarts_before_an_app_voice_wait_exists() {
        assert!(restart_requested(Some(HouseOutcomeKind::Defeat), None));
        assert!(!restart_requested(Some(HouseOutcomeKind::Victory), None));
        assert!(!restart_requested(None, None));
    }

    #[test]
    fn keyboard_modal_keeps_the_demo_behind_its_controls() {
        assert!(draws_behind(
            true,
            &GameScreen::MainMenu,
            Some(ModalPage::Keyboard),
            ScreenPage::LauncherOptions,
        ));
        assert!(!draws_behind(
            true,
            &GameScreen::MainMenu,
            Some(ModalPage::ShellError),
            ScreenPage::MainMenu,
        ));
        assert!(!draws_behind(
            true,
            &GameScreen::MainMenu,
            None,
            ScreenPage::FullscreenMovie,
        ));
        assert!(!draws_behind(
            false,
            &GameScreen::MainMenu,
            Some(ModalPage::Keyboard),
            ScreenPage::LauncherOptions,
        ));
    }
}
