//! `menu.wasm` for a Modern or Radar menu style: a button that moves the
//! menu panel to the other side of the window, a line of text, and a logo
//! that bobs. The side is kept in the module's storage, so it is the same
//! the next time the game starts.
//!
//! A menu module is a client module (`vera:client`), as a mod's `ui.wasm`
//! is. On the menu it can add texts, pictures and buttons of its own, hear
//! of clicks on its buttons, and move the style's `Panel` and `Logo` by
//! their `X` and `Y` (their offsets from where the style puts them, in
//! pixels of the style's design window).
#![no_std]

use core::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use vera20k_sdk::client;
use vera20k_sdk::client::prelude::*;

static SWAP: NodeSlot = NodeSlot::new();
static PANEL: NodeSlot = NodeSlot::new();
static LOGO: NodeSlot = NodeSlot::new();
/// Whether the panel stands on the other side.
static SWAPPED: AtomicBool = AtomicBool::new(false);
/// The panel's offset now, in sixteenths of a design pixel.
static PANEL_X16: AtomicI32 = AtomicI32::new(0);
/// Milliseconds since the module started, for the logo's bob.
static CLOCK_MS: AtomicI32 = AtomicI32::new(0);

/// How far the panel moves to the other side, in design pixels.
const SWAP_X: i32 = -820;
/// The storage key that keeps the side.
const SIDE_KEY: &str = "side";

/// The nine holds, as `Hold` takes them: 0 top left, 4 middle, 7 the middle
/// of the bottom edge, 8 bottom right.
const BOTTOM: i64 = 7;

fn start() {
    let mut buf = [0u8; 1];
    let swapped = matches!(Storage::read(SIDE_KEY, &mut buf), Ok([1]));
    SWAPPED.store(swapped, Ordering::Relaxed);
    if swapped {
        PANEL_X16.store(SWAP_X * 16, Ordering::Relaxed);
    }
    if let Ok(panel) = Ui::find("Panel") {
        PANEL.set(panel);
    }
    if let Ok(logo) = Ui::find("Logo") {
        LOGO.set(logo);
    }

    if let Ok(text) = Ui::create_with(
        NodeKind::Text,
        Node(NO_HANDLE),
        &[(Prop::Hold, BOTTOM), (Prop::Y, -128), (Prop::Width, 360)],
    ) {
        let _ = text.set_label("THIS LINE AND BUTTON COME FROM MENU.WASM");
    }
    let button = Ui::create_with(
        NodeKind::Button,
        Node(NO_HANDLE),
        &[
            (Prop::Hold, BOTTOM),
            (Prop::Y, -80),
            (Prop::Width, 220),
            (Prop::Height, 40),
        ],
    );
    let Ok(button) = button else {
        client::log("menu-swap: no button");
        return;
    };
    let _ = button.set_label("SWAP SIDES");
    SWAP.set(button);
}

fn on_click(event: &ClientEventRecord) {
    if event.node() != SWAP.get() {
        return;
    }
    let swapped = !SWAPPED.load(Ordering::Relaxed);
    SWAPPED.store(swapped, Ordering::Relaxed);
    let _ = Storage::write(SIDE_KEY, &[u8::from(swapped)]);
}

fn render(dt: f32, _alpha: f32) {
    let ms = (dt * 1000.0) as i32;
    let clock = CLOCK_MS.load(Ordering::Relaxed).wrapping_add(ms) & 0x3FFF_FFFF;
    CLOCK_MS.store(clock, Ordering::Relaxed);

    // The panel glides to its side: a fifth of what is left every 16 ms.
    let goal = if SWAPPED.load(Ordering::Relaxed) { SWAP_X * 16 } else { 0 };
    let now = PANEL_X16.load(Ordering::Relaxed);
    let step = ((goal - now) * ms.clamp(0, 80)) / 80;
    let next = if (goal - now).abs() <= 8 { goal } else { now + step };
    PANEL_X16.store(next, Ordering::Relaxed);
    let panel = PANEL.get();
    if !panel.is_none() {
        let _ = panel.set(Prop::X, i64::from(next / 16));
    }

    // The logo bobs six pixels up and down, once every three seconds.
    let logo = LOGO.get();
    if !logo.is_none() {
        let phase = clock % 3000;
        let up = if phase < 1500 { phase } else { 3000 - phase };
        let _ = logo.set(Prop::Y, i64::from(up * 12 / 1500 - 6));
    }
}

vera20k_sdk::on_start!(start);
vera20k_sdk::on_render!(render);
vera20k_sdk::on_client_event!(
    ClientEvent::Click => on_click,
);
