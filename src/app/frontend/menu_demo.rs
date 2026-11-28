//! VERA's demo battlefield behind the main menu (`[VERA] MenuDemoMap=`,
//! docs/menu-demo.md).
//!
//! Off by default: an empty (or `Off`) value draws the retail `0xE2` menu over
//! its RA2TS movie exactly as gamemd does. A campaign value (`Allied`,
//! `Soviet` or `BootCamp`) loads that campaign's first mission in the
//! background once the real menu is at rest, keeps its world installed, and
//! the menu draws over the live battlefield with its movie translucent.
//!
//! The demo is presentation only: it reads the same loading pipeline a
//! campaign start uses, so the map is the authored mission, and it never
//! changes the simulation's rules. It is abandoned for the rest of the
//! process as soon as a real match starts.

use crate::app::AppState;
use crate::app::input::precedence::{ModalPage, ScreenPage};
use crate::sim::house_state::HouseOutcomeKind;
use crate::ui::campaign_shell::CampaignSide;
use crate::ui::game_screen::GameScreen;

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
    /// The setting is off, or a real launch replaced the demo.
    Off,
    /// The campaign or its first mission could not be prepared.
    Failed,
}

/// The main menu's demo battlefield.
#[derive(Debug, Default)]
pub(crate) struct MenuDemo {
    phase: MenuDemoPhase,
    side: Option<CampaignSide>,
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

    pub(crate) fn is_loading(&self) -> bool {
        self.phase == MenuDemoPhase::Loading
    }

    /// Every launch passes here before it reads a map. The demo's own start
    /// marks itself [`MenuDemoPhase::Loading`] first; any other launch ends
    /// the demo for the rest of the run rather than replace its world.
    pub(crate) fn launch_begins(&mut self) {
        if self.phase != MenuDemoPhase::Loading {
            self.phase = MenuDemoPhase::Off;
            self.side = None;
        }
    }

    /// A world was installed: return `true` when it is the demo's, so the
    /// caller shows the main menu rather than the match.
    pub(crate) fn installed(&mut self) -> bool {
        if self.phase == MenuDemoPhase::Loading {
            self.phase = MenuDemoPhase::Running;
            if let Some(side) = self.side {
                log::info!("Menu demo battlefield is up: {side:?}");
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
            self.side = None;
        }
    }

    /// Start the configured mission on the first usable boot-menu pass, after
    /// startup movies and splash, before another page or load owns the screen.
    pub(crate) fn maybe_start(&mut self, state: &mut AppState) {
        if self.phase != MenuDemoPhase::Idle {
            return;
        }
        let Some(side) = configured_campaign(&state.persistence.options_profile.menu_demo_map)
        else {
            self.phase = MenuDemoPhase::Off;
            return;
        };
        if state.frontend.screen != GameScreen::MainMenu
            || state.frontend.shell_route != crate::app::shell_route::ShellRoute::MainMenu
            || state.frontend.startup_splash.is_some()
            || state.frontend.fullscreen_movie.is_some()
            || state.frontend.loading_session.is_some()
            || state.process_assets.manager().is_none()
        {
            return;
        }
        self.phase = MenuDemoPhase::Loading;
        self.side = Some(side);
        self.begin_mission(state, side);
    }

    /// The demo mission failed: load it again behind the same menu. The caller
    /// has already taken this state out of `frontend`.
    pub(crate) fn restart(&mut self, state: &mut AppState) {
        if !self.is_running() {
            return;
        }
        let side = self
            .side
            .or_else(|| configured_campaign(&state.persistence.options_profile.menu_demo_map));
        let Some(side) = side else {
            self.phase = MenuDemoPhase::Failed;
            return;
        };
        log::info!("Menu demo battlefield ended in defeat; restarting it");
        self.phase = MenuDemoPhase::Loading;
        self.side = Some(side);
        self.begin_mission(state, side);
    }

    fn begin_mission(&mut self, state: &mut AppState, side: CampaignSide) {
        state.process_assets.refresh_empty_campaigns_if_available();
        let Some(campaigns) = state.process_assets.campaigns() else {
            return;
        };
        let mut clock = crate::app::match_bootstrap::OrdinaryMatchSeedClock;
        let startup = crate::app::match_bootstrap::prepare_campaign_startup(
            campaigns,
            side.campaign_name(),
            state.persistence.options_profile.difficulty,
            None,
            crate::app::match_bootstrap::CampaignLaunchOptions::for_speed_control(
                state.frontend.campaign_speed_control,
                state.persistence.options_profile.game_speed,
            ),
            &mut clock,
        );
        let Some(startup) = startup else {
            log::warn!(
                "Menu demo: campaign {} or its first mission is unavailable",
                side.campaign_name()
            );
            self.phase = MenuDemoPhase::Failed;
            return;
        };
        log::info!(
            "Menu demo: loading {} ({}) behind the main menu",
            startup.selected_map_file(),
            side.campaign_name()
        );
        crate::app::loading::pump::begin_loading(
            state,
            crate::app::loading::pump::LoadingRequest::campaign(startup.for_demo_without_movies()),
        );
    }
}

/// The campaign `[VERA] MenuDemoMap=` names, or `None` when it is off or
/// names something this build does not know.
pub(crate) fn configured_campaign(value: &str) -> Option<CampaignSide> {
    match value.trim().to_ascii_lowercase().as_str() {
        "allied" | "alliance" | "all1" => Some(CampaignSide::Allied),
        "soviet" | "sov1" => Some(CampaignSide::Soviet),
        "bootcamp" | "boot" | "tut1" => Some(CampaignSide::BootCamp),
        _ => None,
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
    use super::{MenuDemo, MenuDemoPhase, configured_campaign, draws_behind, restart_requested};
    use crate::app::input::precedence::{ModalPage, ScreenPage};
    use crate::sim::house_state::HouseOutcomeKind;
    use crate::ui::campaign_shell::CampaignSide;
    use crate::ui::game_screen::GameScreen;

    #[test]
    fn the_setting_names_a_campaign_or_leaves_the_retail_menu() {
        assert_eq!(configured_campaign("Allied"), Some(CampaignSide::Allied));
        assert_eq!(configured_campaign(" all1 "), Some(CampaignSide::Allied));
        assert_eq!(configured_campaign("Soviet"), Some(CampaignSide::Soviet));
        assert_eq!(configured_campaign("TUT1"), Some(CampaignSide::BootCamp));
        for off in ["", "   ", "off", "no", "0", "unknown"] {
            assert_eq!(configured_campaign(off), None, "{off:?}");
        }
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
        assert_eq!(demo.phase(), MenuDemoPhase::Off);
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
