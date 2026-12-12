//! `menu.wasm` for a Modern or Radar menu style: a button that moves the
//! menu panel to the other side of the window, a line of text, and a logo
//! that bobs. The side is kept in the module's storage, so it is the same
//! the next time the game starts.
//!
//! A menu module is a client module (`vera:client`), as a mod's `ui.wasm`
//! is. On the menu it can add texts, pictures and buttons of its own, hear
//! of clicks on its buttons, move the style's `Panel` and `Logo` by their
//! `X` and `Y` (their offsets from where the style puts them, in pixels of
//! the style's design window), hold the panel at the window's left, middle
//! or right (the panel's `Hold`: 0, 1, 2), and read the panel's `Width`,
//! `Height` and `Gap` (from the window's edge) and the window's `Width`,
//! `Height` and `Index` (the page that shows) to stay clear of the panel at
//! any window size.
#![no_std]

use core::sync::atomic::{AtomicI32, Ordering};

use vera20k_sdk::client;
use vera20k_sdk::client::prelude::*;

static TEXT: NodeSlot = NodeSlot::new();
static SWAP: NodeSlot = NodeSlot::new();
static PANEL: NodeSlot = NodeSlot::new();
static LOGO: NodeSlot = NodeSlot::new();
static WINDOW: NodeSlot = NodeSlot::new();
/// The side the panel is held at now, as the panel's `Hold` (0 left, 1
/// middle, 2 right), and the side the player asked for.
static HOLD: AtomicI32 = AtomicI32::new(2);
static GOAL: AtomicI32 = AtomicI32::new(2);
/// The panel's own `X` offset (the style's), and the glide's offset from
/// it now, in sixteenths of a design pixel.
static BASE_X: AtomicI32 = AtomicI32::new(0);
static GLIDE_X16: AtomicI32 = AtomicI32::new(0);
/// Milliseconds since the module started, for the logo's bob.
static CLOCK_MS: AtomicI32 = AtomicI32::new(0);

/// The storage key that keeps the side (one byte: 0, 1 or 2).
const SIDE_KEY: &str = "hold";

/// A node's `Hold` is one of nine: 0 top left, 1 top middle, 2 top right,
/// ... 8 bottom right. Its `X` and `Y` go right and down from there.
const TOP_LEFT: i64 = 0;
const TOP_RIGHT: i64 = 2;

fn get(node: Node, prop: Prop) -> i32 {
    if node.is_none() {
        return 0;
    }
    node.get(prop).map_or(0, |v| v as i32)
}

/// Where a panel held at `hold` stands from the window's left edge, in
/// design pixels.
fn panel_left(hold: i32) -> i32 {
    let (window, panel) = (WINDOW.get(), PANEL.get());
    let (window_w, panel_w, gap) = (
        get(window, Prop::Width),
        get(panel, Prop::Width),
        get(panel, Prop::Gap),
    );
    match hold {
        0 => gap,
        1 => (window_w - panel_w) / 2,
        _ => window_w - gap - panel_w,
    }
}

/// Put the text and the button in the top corner away from the panel held
/// at `hold`, `Gap` in from the window's edges; their text lines up with
/// that edge.
fn place_own(hold: i32) {
    let gap = i64::from(get(PANEL.get(), Prop::Gap));
    let (corner, x) = if hold == 0 {
        (TOP_RIGHT, -gap)
    } else {
        (TOP_LEFT, gap)
    };
    for (slot, y) in [(&TEXT, gap + 32), (&SWAP, gap + 64)] {
        let node = slot.get();
        if !node.is_none() {
            let _ = node.set(Prop::Hold, corner);
            let _ = node.set(Prop::X, x);
            let _ = node.set(Prop::Y, y);
        }
    }
}

fn start() {
    if let Ok(panel) = Ui::find("Panel") {
        PANEL.set(panel);
    }
    if let Ok(logo) = Ui::find("Logo") {
        LOGO.set(logo);
    }
    if let Ok(window) = Ui::find("Window") {
        WINDOW.set(window);
    }
    let panel = PANEL.get();
    let own = get(panel, Prop::Hold);
    BASE_X.store(get(panel, Prop::X), Ordering::Relaxed);
    // The side the player chose last time, else the style's own.
    let mut buf = [0u8; 1];
    let hold = match Storage::read(SIDE_KEY, &mut buf) {
        Ok([side]) if *side < 3 => i32::from(*side),
        _ => own,
    };
    HOLD.store(hold, Ordering::Relaxed);
    GOAL.store(hold, Ordering::Relaxed);
    if hold != own && !panel.is_none() {
        let _ = panel.set(Prop::Hold, i64::from(hold));
    }

    if let Ok(text) = Ui::create_with(NodeKind::Text, Node(NO_HANDLE), &[(Prop::Width, 360)]) {
        let _ = text.set_label("THIS LINE AND BUTTON COME FROM MENU.WASM");
        TEXT.set(text);
    }
    let button = Ui::create_with(
        NodeKind::Button,
        Node(NO_HANDLE),
        &[(Prop::Width, 220), (Prop::Height, 40)],
    );
    let Ok(button) = button else {
        client::log("menu-swap: no button");
        return;
    };
    let _ = button.set_label("SWAP SIDES");
    SWAP.set(button);
    place_own(hold);
}

fn on_click(event: &ClientEventRecord) {
    if event.node() != SWAP.get() {
        return;
    }
    // From the left to the right; from the right or the middle to the left.
    let goal = if GOAL.load(Ordering::Relaxed) == 0 {
        2
    } else {
        0
    };
    GOAL.store(goal, Ordering::Relaxed);
    let _ = Storage::write(SIDE_KEY, &[goal as u8]);
    place_own(goal);
}

fn render(dt: f32, _alpha: f32) {
    let ms = (dt * 1000.0) as i32;
    let clock = CLOCK_MS.load(Ordering::Relaxed).wrapping_add(ms) & 0x3FFF_FFFF;
    CLOCK_MS.store(clock, Ordering::Relaxed);

    // The panel glides to the side asked for: a fifth of what is left
    // every 16 ms, measured in this frame's window so a resize mid-glide
    // still lands. There its hold changes and the glide's offset ends.
    let panel = PANEL.get();
    let (hold, goal) = (HOLD.load(Ordering::Relaxed), GOAL.load(Ordering::Relaxed));
    if hold != goal && !panel.is_none() {
        let target = (panel_left(goal) - panel_left(hold)) * 16;
        let now = GLIDE_X16.load(Ordering::Relaxed);
        let base = BASE_X.load(Ordering::Relaxed);
        if (target - now).abs() <= 8 {
            let _ = panel.set(Prop::Hold, i64::from(goal));
            let _ = panel.set(Prop::X, i64::from(base));
            HOLD.store(goal, Ordering::Relaxed);
            GLIDE_X16.store(0, Ordering::Relaxed);
        } else {
            let next = now + ((target - now) * ms.clamp(0, 80)) / 80;
            GLIDE_X16.store(next, Ordering::Relaxed);
            let _ = panel.set(Prop::X, i64::from(base + next / 16));
        }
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
