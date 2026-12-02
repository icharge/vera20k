//! VERA's Modern main menu (`MenuStyle::Steel`, docs/menu-styles.md, and
//! `MenuStyle::Radar`, which shares it): it opens as C&C Generals does, the
//! battle behind the menus filling the window with only the game logo in the
//! middle. The first mouse move, click, wheel
//! or key reveals the retail main menu: the logo lifts to the top left, the
//! right column slides in from the window's edge (its buttons with the retail
//! slide-in), and a metal border and the lower strip frame the battle. Left
//! alone for `[VERA] ModernHideMenu=` seconds, the menu hides again.
//!
//! Presentation only: the menu, its buttons and every page they open are the
//! retail main menu's.

use crate::util::time::{Duration, Instant};

use winit::event::{ElementState, WindowEvent};

use crate::app::frontend::state::FrontendState;
use crate::ui::main_menu_shell::MenuHideAfter;

/// How long the logo and the column take to move between rest and the menu.
pub(crate) const REVEAL: Duration = Duration::from_millis(650);

/// Whether the menu shows over the battle, and since when.
#[derive(Debug, Default)]
pub(crate) struct ModernIntro {
    /// The style's own reveal time (`[Style] Reveal=`), set each frame;
    /// [`REVEAL`] until then.
    reveal: Option<Duration>,
    shown: bool,
    /// When `shown` last changed, for the reveal's motion.
    changed: Option<Instant>,
    /// The player's last input on the main menu.
    last_input: Option<Instant>,
    /// The Modern main menu has been on screen this run: back at it from a
    /// page or a match, it shows the menu at once.
    seen: bool,
    /// The pointer's last window position, so that only a real move wakes it.
    pointer: Option<(f64, f64)>,
}

impl ModernIntro {
    fn set_shown(&mut self, shown: bool, now: Instant) {
        if self.shown != shown {
            // Where the motion is now, read before the flip: from rest
            // (long settled, or never moved) that is the far end, so the
            // reveal runs its whole length; one that reverses mid-way
            // starts from where it is.
            let at = self.linear(now);
            self.shown = shown;
            let elapsed = self.reveal().mul_f32(if shown { at } else { 1.0 - at });
            self.changed = Some(now.checked_sub(elapsed).unwrap_or(now));
        }
        if shown {
            self.last_input = Some(now);
        }
    }

    fn reveal(&self) -> Duration {
        self.reveal.unwrap_or(REVEAL).max(Duration::from_millis(1))
    }

    /// From 0 (the logo alone) to 1 (the menu), at an even pace.
    fn linear(&self, now: Instant) -> f32 {
        let t = self.changed.map_or(1.0, |at| {
            (now.saturating_duration_since(at).as_secs_f32() / self.reveal().as_secs_f32()).min(1.0)
        });
        if self.shown { t } else { 1.0 - t }
    }

    /// From 0 (the logo alone) to 1 (the menu), eased: quick to start,
    /// gentle to settle.
    pub(crate) fn progress(&self, now: Instant) -> f32 {
        let t = self.linear(now);
        1.0 - (1.0 - t).powi(3)
    }

    /// Whether the menu is hidden or on its way out: its buttons take no
    /// input and the retail slide is not running.
    pub(crate) fn hidden(&self) -> bool {
        !self.shown
    }
}

/// Whether the Steel intro owns the main menu now: the style has the panel
/// and the main menu itself shows, with no page, box or dialog over it. The
/// startup splash is over by then: the frame and the window events reach
/// the menu only after it (`Startup::shows_splash`).
pub(crate) fn active(frontend: &FrontendState) -> bool {
    frontend.menu_style.modern_panel()
        && frontend.screen == crate::ui::game_screen::GameScreen::MainMenu
        && frontend.shell_route == crate::app::shell_route::ShellRoute::MainMenu
        && frontend.shell_message_box.is_none()
        && frontend.options_dialog.is_none()
        && frontend.keyboard_dialog.is_none()
        && frontend.quit_cascade.is_none()
        && frontend.fullscreen_movie.is_none()
        && frontend.credits_roll.is_none()
}

/// Whether the main menu's dialog is hidden behind the Modern logo.
pub(crate) fn hides_menu(frontend: &FrontendState) -> bool {
    active(frontend) && frontend.modern_intro.hidden()
}

/// A window event on the Modern main menu: a real pointer move, a click, the
/// wheel or a key wakes the menu. The click or key that wakes it is spent on
/// waking (returns `true`), so it never presses a button the player has not
/// seen; once the menu shows, events go on as usual.
pub(crate) fn takes_event(frontend: &mut FrontendState, event: &WindowEvent, now: Instant) -> bool {
    if !active(frontend) {
        return false;
    }
    let intro = &mut frontend.modern_intro;
    let was_hidden = intro.hidden();
    match event {
        WindowEvent::CursorMoved { position, .. } => {
            let at = (position.x, position.y);
            let moved = intro
                .pointer
                .replace(at)
                .is_some_and(|last| (last.0 - at.0).abs() + (last.1 - at.1).abs() >= 2.0);
            if moved {
                intro.set_shown(true, now);
            }
            false
        }
        WindowEvent::MouseInput { state, .. }
        | WindowEvent::KeyboardInput {
            event: winit::event::KeyEvent { state, .. },
            ..
        } => {
            if *state == ElementState::Pressed {
                intro.set_shown(true, now);
                was_hidden
            } else {
                // The release of a press that woke the menu goes nowhere.
                was_hidden
            }
        }
        WindowEvent::MouseWheel { .. } => {
            intro.set_shown(true, now);
            was_hidden
        }
        _ => false,
    }
}

/// Once a frame of the Modern main menu: back from elsewhere it shows the
/// menu; left alone past `hide_after`, the menu hides. Returns the reveal's
/// progress for this frame.
pub(crate) fn frame(frontend: &mut FrontendState, hide_after: MenuHideAfter, now: Instant) -> f32 {
    let away = !active(frontend);
    let reveal_ms = crate::ui::main_menu_shell::StyleSpec::of(frontend.menu_style).reveal_ms;
    let intro = &mut frontend.modern_intro;
    intro.reveal = Some(Duration::from_millis(reveal_ms.max(1.0) as u64));
    if away {
        // A page, box or match is in front: back at the main menu, the menu
        // shows. Before the main menu's first showing, the logo waits.
        if intro.seen {
            if !intro.shown {
                intro.shown = true;
                intro.changed = None;
            }
            intro.last_input = Some(now);
        }
    } else if !intro.seen {
        intro.seen = true;
        intro.last_input = Some(now);
    } else if intro.shown
        && let (Some(limit), Some(last)) = (hide_after.duration(), intro.last_input)
        && now.saturating_duration_since(last) >= limit
    {
        intro.set_shown(false, now);
    }
    intro.progress(now)
}

#[cfg(all(test, tests_app_frontend))]
mod tests {
    use super::*;

    #[test]
    fn the_reveal_runs_both_ways_and_turns_back_mid_way() {
        let start = Instant::now() + REVEAL;
        let mut intro = ModernIntro::default();
        // At rest since the menu first showed: the first input runs the
        // whole reveal rather than jumping to its end.
        intro.set_shown(true, start);
        assert!(intro.progress(start) < 0.01);
        intro.set_shown(false, start);
        // Hidden and long settled: shown again, it starts from the logo.
        let start = start + REVEAL * 4;
        assert_eq!(intro.progress(start), 0.0);
        intro.set_shown(true, start);
        assert!(intro.progress(start) < 0.01);
        assert_eq!(intro.progress(start + REVEAL), 1.0);
        let half = start + REVEAL / 2;
        let midway = intro.progress(half);
        assert!(midway > 0.5 && midway < 1.0);
        intro.set_shown(false, half);
        assert!((intro.progress(half) - midway).abs() < 0.02);
        assert_eq!(intro.progress(half + REVEAL), 0.0);
    }
}
