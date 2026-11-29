//! VERA's demo battlefield behind the main menu (`[VERA] MenuDemoMap=`,
//! docs/menu-demo.md).
//!
//! Off by default: an empty (or `Off`) value draws the retail `0xE2` menu over
//! its RA2TS movie exactly as gamemd does. A campaign value (`Allied`,
//! `Soviet` or `BootCamp`) loads that campaign's first mission in the
//! background once the real menu is at rest, keeps its world installed, and
//! Main Menu and Single Player show the game logo over the live battlefield;
//! Movies & Credits keeps the translucent movie.
//!
//! The demo is presentation only: it reads the same loading pipeline a
//! campaign start uses, so the map is the authored mission, and it never
//! changes the simulation's rules. It is abandoned for the rest of the
//! process as soon as a real match starts.

use crate::app::input::precedence::{ModalPage, ScreenPage};
use crate::app::persistence::options_profile::RetailOptionsProfile;
use crate::app::process_assets::ProcessAssets;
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

    /// A load or draw attributed to the demo failed: keep the menu reachable.
    pub(crate) fn load_failed(&mut self) {
        if matches!(self.phase, MenuDemoPhase::Loading | MenuDemoPhase::Running) {
            self.phase = MenuDemoPhase::Failed;
            self.side = None;
        }
    }

    /// Start the configured mission on the first usable boot-menu pass, after
    /// startup movies and splash, before another page or load owns the screen.
    pub(crate) fn maybe_start(
        &mut self,
        configured: &str,
        menu_ready: bool,
    ) -> Option<CampaignSide> {
        if self.phase != MenuDemoPhase::Idle {
            return None;
        }
        let Some(side) = configured_campaign(configured) else {
            self.phase = MenuDemoPhase::Off;
            return None;
        };
        if !menu_ready {
            return None;
        }
        self.phase = MenuDemoPhase::Loading;
        self.side = Some(side);
        Some(side)
    }

    /// The demo mission failed: load it again behind the same menu. The caller
    /// prepares a fresh campaign load after this owner marks it as loading.
    pub(crate) fn restart(&mut self, configured: &str) -> Option<CampaignSide> {
        if !self.is_running() {
            return None;
        }
        let side = self.side.or_else(|| configured_campaign(configured));
        let Some(side) = side else {
            self.phase = MenuDemoPhase::Failed;
            return None;
        };
        log::info!("Menu demo battlefield ended in defeat; restarting it");
        self.phase = MenuDemoPhase::Loading;
        self.side = Some(side);
        Some(side)
    }
}

/// Prepare the campaign with the same registry and launch options as a real
/// start. The app owns the subsequent screen and loading transition.
pub(crate) fn prepare_mission(
    assets: &mut ProcessAssets,
    profile: &RetailOptionsProfile,
    campaign_speed_control: bool,
    side: CampaignSide,
) -> Result<crate::app::match_bootstrap::PreparedCampaignStartup, String> {
    assets.refresh_empty_campaigns_if_available();
    let campaigns = assets
        .campaigns()
        .ok_or_else(|| format!("Campaign {} is unavailable", side.campaign_name()))?;
    let mut clock = crate::app::match_bootstrap::OrdinaryMatchSeedClock;
    let startup = crate::app::match_bootstrap::prepare_campaign_startup(
        campaigns,
        side.campaign_name(),
        profile.difficulty,
        None,
        crate::app::match_bootstrap::CampaignLaunchOptions::for_speed_control(
            campaign_speed_control,
            profile.game_speed,
        ),
        &mut clock,
    )
    .ok_or_else(|| {
        format!(
            "Campaign {} or its first mission is unavailable",
            side.campaign_name()
        )
    })?;
    log::info!(
        "Menu demo: loading {} ({}) behind the main menu",
        startup.selected_map_file(),
        side.campaign_name()
    );
    Ok(startup.for_demo_without_movies())
}

/// Tell the player how to recover from an optional menu battlefield failure.
pub(crate) fn failure_notice(reason: &str) -> String {
    let detail: String = reason.chars().take(200).collect();
    format!(
        "{}: menu battlefield unavailable.\n\n{detail}\n\nCheck the campaign files, or set [VERA] MenuDemoMap=Off in VERA.INI.",
        crate::i18n::tr("VERA:LoadingFailed")
    )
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
