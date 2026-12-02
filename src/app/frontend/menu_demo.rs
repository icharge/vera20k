//! VERA's demo battlefield behind the main menu (`[VERA] MenuDemoMap=`,
//! docs/menu-demo.md).
//!
//! Off by default: an empty (or `Off`) value draws the retail `0xE2` menu over
//! its RA2TS movie exactly as gamemd does. VERA's own `Frontline` or `Invasion` battle, a
//! campaign mission (`ALL5`, or `Allied`, `Soviet` or `BootCamp` for a
//! campaign's first) or `Random` (a battle between computer armies on a
//! random map, the player watching) is
//! loaded in the background once the real menu is at rest; its world stays
//! installed and the menu draws over the live battlefield with its movie
//! translucent.
//!
//! The demo is presentation only: it reads the same loading pipeline a
//! campaign start uses, so the map is the authored mission, and it never
//! changes the simulation's rules. It shows no messages or timers and takes
//! no scrolling from the pointer or the keys. A real match replaces its
//! world; back at the main menu, it loads again.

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
    /// How many battles of a list (`MenuBackground::List`) have started:
    /// the next start plays the list's entry after the last one.
    turn: usize,
    /// The view the menu shows and when it was last drawn
    /// ([`Self::eased_view`]); presentation only.
    eased: Option<((f32, f32), u64)>,
    /// The battle on screen asked for its own music (a map trigger played a
    /// theme): the menu's INTRO gives way to it until the battle ends.
    owns_music: bool,
    /// How loud the battle's sound is now, 0 to 1 of [`DEMO_SOUND_SHARE`],
    /// and when it was last set ([`Self::sound_scale`]).
    sound: Option<(f32, u64)>,
}

/// The battle's sound effects and EVA play at this share of the player's
/// own volumes, so the menus' cues stand out over it.
pub(crate) const DEMO_SOUND_SHARE: f32 = 0.3;
/// How long the battle's sound takes to fade fully out or in.
const SOUND_FADE_MS: f32 = 600.0;

/// How quickly the shown view closes on the battle's own: the gap shrinks
/// by e each this many milliseconds.
const VIEW_EASE_MS: f32 = 180.0;
/// A view change larger than this, in world pixels, is a cut (a jump, a new
/// battle, a resize), not a pan: the shown view follows it at once.
const VIEW_CUT_PIXELS: f32 = 400.0;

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
    /// time the main menu is at rest.
    pub(crate) fn reconfigure(&mut self) {
        self.reconfigured = true;
    }

    /// Options picked Classic, the retail menu: the battle on screen stops
    /// (its world stays loaded but no longer advances or draws), and another
    /// style starts one again ([`Self::reconfigure`]).
    pub(crate) fn stop(&mut self) {
        self.phase = MenuDemoPhase::Off;
        self.source = None;
        self.reconfigured = false;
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
    /// marks itself [`MenuDemoPhase::Loading`] first; any other launch is a
    /// real match, whose world replaces the demo's. The demo waits, and
    /// loads again the next time the main menu is at rest.
    pub(crate) fn launch_begins(&mut self) {
        if self.phase != MenuDemoPhase::Loading {
            self.phase = MenuDemoPhase::Idle;
            self.source = None;
            self.reconfigured = false;
        }
        self.owns_music = false;
    }

    /// A map trigger played a theme while the battle is on screen: the
    /// battle's music then plays behind the menus instead of INTRO.
    pub(crate) fn battle_played_music(&mut self) {
        if self.is_running() {
            self.owns_music = true;
        }
    }

    /// Whether the menus leave the music to the battle.
    pub(crate) fn owns_music(&self) -> bool {
        self.is_running() && self.owns_music
    }

    /// The view to draw the battle at: the battle's own view (`stepped`),
    /// eased per drawn frame. Mission-camera pans (`FocusOn`) step once per
    /// game frame in whole pixels, a few pixels every several pictures at
    /// the menu's slow pans, which reads as a shake; the easing spreads each
    /// step over the pictures between. The simulation's view is untouched.
    pub(crate) fn eased_view(&mut self, stepped: (f32, f32), now_ms: u64) -> (f32, f32) {
        let shown = match self.eased {
            Some((view, then))
                if (view.0 - stepped.0).abs() < VIEW_CUT_PIXELS
                    && (view.1 - stepped.1).abs() < VIEW_CUT_PIXELS =>
            {
                let elapsed = now_ms.saturating_sub(then) as f32;
                let keep = (-elapsed / VIEW_EASE_MS).exp();
                (
                    stepped.0 + (view.0 - stepped.0) * keep,
                    stepped.1 + (view.1 - stepped.1) * keep,
                )
            }
            _ => stepped,
        };
        self.eased = Some((shown, now_ms));
        shown
    }

    /// The demo world's sound scale this frame: [`DEMO_SOUND_SHARE`] while
    /// `heard`, fading to silence over [`SOUND_FADE_MS`] while not (a page
    /// in the traditional style over the Modern menu, a movie, the credits)
    /// and back.
    pub(crate) fn sound_scale(&mut self, heard: bool, now_ms: u64) -> f32 {
        let target = if heard { 1.0 } else { 0.0 };
        let level = match self.sound {
            Some((level, then)) => {
                let step = now_ms.saturating_sub(then) as f32 / SOUND_FADE_MS;
                if level < target {
                    (level + step).min(target)
                } else {
                    (level - step).max(target)
                }
            }
            None => target,
        };
        self.sound = Some((level, now_ms));
        level * DEMO_SOUND_SHARE
    }

    /// Whether the battle holds still: a movie or the credits play over the
    /// menus, and the battle waits for them rather than running on unseen.
    pub(crate) fn held(frontend: &crate::app::frontend::state::FrontendState) -> bool {
        frontend.fullscreen_movie.is_some() || frontend.credits_roll.is_some()
    }

    /// The window changed size and the view moved with it: show the new view
    /// at once rather than easing across.
    pub(crate) fn window_resized(&mut self) {
        self.eased = None;
    }

    /// A world was installed: return `true` when it is the demo's, so the
    /// caller shows the main menu rather than the match.
    pub(crate) fn installed(&mut self) -> bool {
        if self.phase == MenuDemoPhase::Loading {
            self.phase = MenuDemoPhase::Running;
            self.eased = None;
            self.owns_music = false;
            self.started_ms = crate::app::match_runtime::frame_pacer::wall_clock_ms();
            if let Some(source) = &self.source {
                log::info!("Menu demo battlefield is up: {source:?}");
            }
            true
        } else {
            false
        }
    }

    /// A load or draw attributed to the demo failed: keep the menu reachable.
    pub(crate) fn load_failed(&mut self) {
        if matches!(self.phase, MenuDemoPhase::Loading | MenuDemoPhase::Running) {
            self.phase = MenuDemoPhase::Failed;
            self.source = None;
        }
    }

    /// Start the configured background on the first usable boot-menu pass,
    /// after the startup movie and under the splash (which then stays up
    /// until the battle is ready), before another page or load owns the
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
        let source = next_in_turn(source, &mut self.turn);
        self.phase = MenuDemoPhase::Loading;
        self.source = Some(source.clone());
        let started = match &source {
            MenuBackground::Off => Ok(()),
            MenuBackground::Frontline => begin_mission(
                state,
                DEFAULT_MISSION,
                Some(vera_battle_map(
                    crate::map::source::MENU_FRONTLINE,
                    crate::util::ra2_launch::enabled(),
                )),
            ),
            MenuBackground::Invasion => begin_mission(
                state,
                DEFAULT_MISSION,
                Some(vera_battle_map(
                    crate::map::source::MENU_INVASION,
                    crate::util::ra2_launch::enabled(),
                )),
            ),
            MenuBackground::Mission(id) => begin_mission(state, id, None),
            MenuBackground::Map(file) => begin_mission(state, DEFAULT_MISSION, Some(file)),
            MenuBackground::Random => begin_random_battle(state),
            // `next_in_turn` takes an entry out of any list with one.
            MenuBackground::List(_) => Err("The battle list names no battle".to_owned()),
        };
        if let Err(reason) = started {
            log::warn!("Menu demo: {reason}");
            if self.phase == MenuDemoPhase::Loading {
                self.phase = MenuDemoPhase::Failed;
                self.source = None;
            }
            // The player learns why the menu has no battle and how to turn
            // it off.
            crate::app::App::open_shell_notice(
                &state.platform.window,
                &state.renderer,
                &mut state.frontend,
                &state.process_assets,
                &state.persistence.options_profile,
                failure_notice(&reason),
            );
        }
    }
}

/// The battle a start plays: a list's entry after the one played last
/// (`turn` counts the list's starts), anything else as it is.
fn next_in_turn(source: MenuBackground, turn: &mut usize) -> MenuBackground {
    match source {
        MenuBackground::List(mut items) if !items.is_empty() => {
            let index = *turn % items.len();
            *turn = turn.wrapping_add(1);
            items.swap_remove(index)
        }
        other => other,
    }
}

/// Tell the player how to recover from an optional menu battlefield failure.
pub(crate) fn failure_notice(reason: &str) -> String {
    let detail: String = reason.chars().take(200).collect();
    format!(
        "{}: menu battlefield unavailable.\n\n{detail}\n\nCheck the campaign files, or pick another Battle Behind Menus in Options.",
        crate::i18n::tr("VERA:LoadingFailed")
    )
}

/// What plays behind the menus. Classic is the retail menu and plays none;
/// Battle TV and Modern are drawn over a battle, the setting's, or
/// Frontline when it names none.
pub(crate) fn configured_background(
    profile: &crate::app::persistence::options_profile::RetailOptionsProfile,
) -> MenuBackground {
    let shown_style = profile.shown_menu_style().style;
    if !shown_style.plays_battle() {
        return MenuBackground::Off;
    }
    match MenuBackground::from_ini_value(&profile.menu_demo_map) {
        // The player picked none: the style's own (`[Style] Battle=`), or
        // else Frontline.
        MenuBackground::Off => crate::ui::main_menu_shell::StyleSpec::of(shown_style)
            .battle
            .clone()
            .unwrap_or(DEFAULT_BACKGROUND),
        background => background,
    }
}

/// The battle the menus play when the player picked none.
pub(crate) const DEFAULT_BACKGROUND: MenuBackground = MenuBackground::Frontline;

/// The map of VERA's own battle `yr_map`: in RA2 Mode (`ra2`), Heartland,
/// the battle made from Red Alert 2's units, since Frontline's and Invasion's
/// Yuri's Revenge units do not exist there.
fn vera_battle_map(yr_map: &'static str, ra2: bool) -> &'static str {
    if ra2 {
        crate::map::source::MENU_HEARTLAND
    } else {
        yr_map
    }
}

/// The campaign record VERA's own battles start under: the record lends its
/// campaign identity (CD, continuation) only; the map is the battle's own.
const DEFAULT_MISSION: &str = "ALL1";

/// Load the campaign record `id` behind the menu, or `scenario` under that
/// record's identity; an error when the campaign list lacks the record or
/// it has no mission.
fn begin_mission(state: &mut AppState, id: &str, scenario: Option<&str>) -> Result<(), String> {
    state.process_assets.refresh_empty_campaigns_if_available();
    let Some(campaigns) = state.process_assets.campaigns() else {
        return Err(format!("Campaign mission {id} is unavailable"));
    };
    let mut clock = crate::app::match_bootstrap::OrdinaryMatchSeedClock;
    let startup = crate::app::match_bootstrap::prepare_campaign_startup(
        campaigns,
        id,
        state.persistence.options_profile.difficulty,
        scenario,
        crate::app::match_bootstrap::CampaignLaunchOptions::for_speed_control(
            state.frontend.campaign_speed_control,
            state.persistence.options_profile.game_speed,
        ),
        &mut clock,
    );
    let Some(startup) = startup else {
        return Err(format!("Campaign mission {id} is unavailable"));
    };
    log::info!(
        "Menu demo: loading {} ({id}) behind the main menu",
        startup.selected_map_file(),
    );
    crate::app::loading::pump::begin_loading(
        state,
        crate::app::loading::pump::LoadingRequest::campaign(startup.for_demo_without_movies()),
    );
    Ok(())
}

/// Seat computer armies of random sides and colours on a random Battle map
/// the player has, the player watching, and load it behind the menu. The
/// draws come from the wall clock, not any game random stream: the demo is
/// presentation and nothing reads them back.
fn begin_random_battle(state: &mut AppState) -> Result<(), String> {
    use crate::skirmish_launch::{
        AiDifficulty, LaunchCountry, LaunchHumanRole, LaunchStartPosition, LaunchTeam,
        SkirmishAiSlot, SkirmishHumanSlot, SkirmishLaunchMode, SkirmishLaunchOptions,
        SkirmishLaunchSession, SkirmishLocalSlot,
    };
    let Some(mode) = crate::skirmish_modes::mode_by_id(
        &state.frontend.skirmish_modes,
        crate::skirmish_launch::BATTLE_MODE_ID,
    ) else {
        return Err("No Battle mode for a random battle".to_owned());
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
        return Err("No Battle map for a random battle".to_owned());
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
    Ok(())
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
    fn ra2_mode_plays_heartland_for_veras_own_battles() {
        use crate::map::source::{MENU_FRONTLINE, MENU_HEARTLAND, MENU_INVASION};
        assert_eq!(
            super::vera_battle_map(MENU_FRONTLINE, false),
            MENU_FRONTLINE
        );
        assert_eq!(super::vera_battle_map(MENU_FRONTLINE, true), MENU_HEARTLAND);
        assert_eq!(super::vera_battle_map(MENU_INVASION, true), MENU_HEARTLAND);
    }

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
        for style in [MenuStyle::BattleTv, MenuStyle::Modern] {
            profile.menu_style = style;
            assert_eq!(
                super::configured_background(&profile),
                MenuBackground::Random
            );
        }
        profile.menu_demo_map.clear();
        assert_eq!(
            super::configured_background(&profile),
            MenuBackground::Frontline
        );
    }

    #[test]
    fn the_shown_view_eases_toward_a_pan_and_follows_a_cut() {
        let mut demo = MenuDemo::default();
        assert_eq!(demo.eased_view((100.0, 100.0), 1_000), (100.0, 100.0));
        // A two-pixel pan step is spread over the next pictures.
        let next = demo.eased_view((102.0, 100.0), 1_016);
        assert!(next.0 > 100.0 && next.0 < 101.0, "{next:?}");
        // A jump across the map is shown at once.
        assert_eq!(demo.eased_view((900.0, 100.0), 1_032), (900.0, 100.0));
    }

    #[test]
    fn the_battle_sound_fades_out_and_back_at_its_share() {
        use super::DEMO_SOUND_SHARE;
        let mut demo = MenuDemo::default();
        assert_eq!(demo.sound_scale(true, 1_000), DEMO_SOUND_SHARE);
        // Half way through the fade out, then silent; it comes back the same way.
        let half = demo.sound_scale(false, 1_300);
        assert!((half - DEMO_SOUND_SHARE / 2.0).abs() < 0.01, "{half}");
        assert_eq!(demo.sound_scale(false, 1_600), 0.0);
        assert_eq!(demo.sound_scale(false, 5_000), 0.0);
        assert_eq!(demo.sound_scale(true, 5_600), DEMO_SOUND_SHARE);
    }

    #[test]
    fn a_list_plays_each_battle_in_turn() {
        let list = MenuBackground::List(vec![
            MenuBackground::Frontline,
            MenuBackground::Invasion,
            MenuBackground::Random,
        ]);
        let mut turn = 0;
        let played: Vec<_> = (0..4)
            .map(|_| super::next_in_turn(list.clone(), &mut turn))
            .collect();
        assert_eq!(
            played,
            [
                MenuBackground::Frontline,
                MenuBackground::Invasion,
                MenuBackground::Random,
                MenuBackground::Frontline
            ]
        );
        assert_eq!(
            super::next_in_turn(MenuBackground::Invasion, &mut turn),
            MenuBackground::Invasion
        );
    }

    #[test]
    fn options_bring_a_demo_back() {
        let mut demo = MenuDemo::default();
        demo.phase = MenuDemoPhase::Off;
        assert!(!demo.wants_start());
        demo.reconfigure();
        assert!(demo.wants_start());
    }

    #[test]
    fn a_real_match_replaces_the_demo_until_the_menu_rests_again() {
        let mut demo = MenuDemo::default();
        demo.phase = MenuDemoPhase::Loading;
        demo.launch_begins();
        assert!(demo.is_loading(), "the demo's own load keeps its phase");
        assert!(demo.installed());
        assert!(demo.is_running());
        demo.launch_begins();
        assert!(!demo.is_running());
        // `maybe_start` loads it again once the main menu is back at rest.
        assert!(demo.wants_start());
        assert!(demo.coming());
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
    fn a_failed_running_demo_stops_rendering_its_battlefield() {
        let mut demo = MenuDemo::default();
        demo.phase = MenuDemoPhase::Loading;
        assert!(demo.installed());
        demo.load_failed();
        assert_eq!(demo.phase(), MenuDemoPhase::Failed);
        assert!(!demo.is_running());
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
