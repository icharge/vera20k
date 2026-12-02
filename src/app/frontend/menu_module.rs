//! VERA: a menu style's own Wasm module (`menus/<Style>/menu.wasm`,
//! docs/menu-styles.md "A module for your style"). It is a client module
//! under `vera:client@1.0`, the world a mod's `ui.wasm` runs in
//! (docs/rfcs/0001-wasm-extension-modules.md section 10), written with the
//! same SDK, and sandboxed the same way: no files, no network, no clock and
//! an operation budget a frame. This is the menu's side of that API.
//!
//! On the menu there is no match, so the calls that read or change one
//! answer `NotFound`, `Gone`, `Refused` or `Unsupported` and never fault: a
//! module made for a match does not crash here. What a menu module can do:
//!
//! - add texts, pictures and buttons of its own (`Text`, `Image`,
//!   `Button`), placed by `Hold`, `X`, `Y`, `Width` and `Height` in pixels
//!   of the style's design window;
//! - learn of a click on one of its buttons (`Click`);
//! - move the style's panel and logo (`Ui::find("Panel")`, `"Logo"`, then
//!   `X` and `Y`: their offsets from where the style puts them), for
//!   motion the style's keys do not have;
//! - keep bytes between runs (storage) and write to the log.
//!
//! Presentation only: nothing here reaches the simulation or the rules
//! digest. A module that faults is switched off, its nodes go and the menu
//! says so; the menu itself always carries on.

use std::path::Path;

use vera20k_wasm_ext::client::{ClientHost, REF_KIND_NODE, client_action, client_event, node_kind};
use vera20k_wasm_ext::{
    ActionParams, ClientEvent, ClientModule, FindPage, Invalid, Limits, NodeInit, Order,
    PROPERTIES, Query, Source, Status,
};

use crate::app::ui_modules::storage::Storage;
use crate::ui::main_menu_shell::{ModernPanelLayout, Placement, StyleSpec};
use crate::ui::shell::geom::RectPx;

/// The style's layout file's neighbour that holds the module.
pub(crate) const MODULE_FILE: &str = "menu.wasm";
/// The most nodes a menu module holds; creating more is refused.
const MAX_NODES: usize = 64;
/// The longest name, label or picture name a node takes, in bytes.
const MAX_TEXT: usize = 128;
/// The engine's own parts a module may find and move.
const PANEL: u32 = 1;
const LOGO: u32 = 2;
/// The first serial of a module's own nodes.
const FIRST_OWN: u32 = 16;
/// The nine holds of `veraui.ini`, by their `Hold` value.
const HOLD_MIDDLE: u8 = 4;

/// What a node is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Text,
    Image,
    Button,
}

/// One node a module made.
#[derive(Debug, Clone)]
pub(crate) struct Node {
    serial: u32,
    pub(crate) kind: Kind,
    name: String,
    pub(crate) label: String,
    /// A picture's file name in the style's folder (`Image`).
    pub(crate) art: String,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    hold: u8,
    visible: bool,
    enabled: bool,
    clickable: bool,
}

/// The node properties a menu module's nodes have (appendix 7.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Prop {
    Name,
    Label,
    Art,
    X,
    Y,
    Width,
    Height,
    Hold,
    Visible,
    Enabled,
    Clickable,
}

fn prop_of(prop: i32) -> Result<Option<Prop>, Invalid> {
    let name = usize::try_from(prop)
        .ok()
        .and_then(|index| PROPERTIES.get(index))
        .ok_or_else(|| Invalid(format!("property {prop}")))?;
    Ok(Some(match *name {
        "Name" => Prop::Name,
        "Label" => Prop::Label,
        "Art" => Prop::Art,
        "X" => Prop::X,
        "Y" => Prop::Y,
        "Width" => Prop::Width,
        "Height" => Prop::Height,
        "Hold" => Prop::Hold,
        "Visible" => Prop::Visible,
        "Enabled" => Prop::Enabled,
        "Clickable" => Prop::Clickable,
        _ => return Ok(None),
    }))
}

fn handle(serial: u32) -> i64 {
    (REF_KIND_NODE << 48) | i64::from(serial)
}

/// A node reference's serial; None for any other reference.
fn serial_of(reference: i64) -> Option<u32> {
    ((reference >> 48) & 0x1F == REF_KIND_NODE)
        .then(|| u32::try_from(reference & ((1 << 48) - 1)).ok())
        .flatten()
        .filter(|serial| *serial != 0)
}

/// A place a module wrote, kept inside what a window could hold.
fn place(value: i64) -> i32 {
    value.clamp(-8192, 8192) as i32
}

/// The module's nodes, the placement it gave the style's parts and the
/// events that wait for it: everything of a menu module the menu reads.
#[derive(Debug)]
pub(crate) struct MenuNodes {
    nodes: Vec<Node>,
    next: u32,
    events: Vec<ClientEvent>,
    /// Render frames the module has seen (`client_frame`).
    frame: i32,
    /// Where the module put the panel and the logo; the style's own until
    /// it moves one.
    placement: Placement,
    moved: bool,
    pointer: (f32, f32),
}

impl MenuNodes {
    fn new(placement: Placement) -> Self {
        Self {
            nodes: Vec::new(),
            next: FIRST_OWN,
            events: Vec::new(),
            frame: 0,
            placement,
            moved: false,
            pointer: (-1.0, -1.0),
        }
    }

    fn node(&self, serial: u32) -> Option<&Node> {
        self.nodes.iter().find(|node| node.serial == serial)
    }

    fn node_mut(&mut self, serial: u32) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|node| node.serial == serial)
    }

    /// The placement the module gave the style's parts, once it moved one.
    pub(crate) fn placement(&self) -> Option<Placement> {
        self.moved.then_some(self.placement)
    }

    /// The module's nodes that show, back to front, each with its rectangle
    /// in a window laid out as `layout`: its `Hold` corner of the window,
    /// then `X` and `Y` in from there, in design pixels.
    pub(crate) fn placed<'a>(
        &'a self,
        layout: &'a ModernPanelLayout,
    ) -> impl Iterator<Item = (&'a Node, RectPx)> + 'a {
        self.nodes
            .iter()
            .filter(|node| node.visible)
            .map(move |node| (node, node_rect(node, layout)))
    }

    /// Whether the pointer is on one of the module's buttons, for its look.
    pub(crate) fn hovered(&self, rect: RectPx) -> bool {
        contains(rect, self.pointer)
    }

    /// The pointer moved to `at`.
    fn pointer_moved(&mut self, at: (f32, f32)) {
        self.pointer = at;
    }

    /// A left press at the pointer: the topmost of the module's buttons
    /// there gets a `Click`. Returns whether one took it.
    fn press(&mut self, layout: &ModernPanelLayout) -> bool {
        let hit = self
            .nodes
            .iter()
            .rev()
            .filter(|node| {
                node.kind == Kind::Button && node.visible && node.enabled && node.clickable
            })
            .find(|node| contains(node_rect(node, layout), self.pointer))
            .map(|node| node.serial);
        if let Some(serial) = hit {
            self.events.push(ClientEvent {
                kind: client_event::CLICK,
                source: Source::Mod,
                reference: handle(serial),
                id: -1,
                value: 0,
                data: Vec::new(),
            });
        }
        hit.is_some()
    }
}

fn contains(rect: RectPx, at: (f32, f32)) -> bool {
    at.0 >= rect.x as f32
        && at.1 >= rect.y as f32
        && at.0 < (rect.x + rect.w) as f32
        && at.1 < (rect.y + rect.h) as f32
}

/// A node's rectangle: its size (a text without one gets a line, a button
/// a row of the style's, a picture what its file has) at its `Hold` of the
/// window, `X` right and `Y` down from there.
fn node_rect(node: &Node, layout: &ModernPanelLayout) -> RectPx {
    let unit = layout.unit;
    let px = |v: i32| (v as f32 * unit).round() as i32;
    let spec = layout.spec;
    let (default_w, default_h) = match node.kind {
        Kind::Text => (400.0, spec.line_height),
        Kind::Button => (spec.panel_width * 0.6, spec.button_height),
        Kind::Image => (128.0, 128.0),
    };
    let w = if node.width > 0 {
        px(node.width)
    } else {
        (default_w * unit).round() as i32
    };
    let h = if node.height > 0 {
        px(node.height)
    } else {
        (default_h * unit).round() as i32
    };
    let screen = layout.screen;
    let (column, row) = (i32::from(node.hold % 3), i32::from(node.hold / 3));
    let x = match column {
        0 => screen.x,
        1 => screen.x + (screen.w - w) / 2,
        _ => screen.x + screen.w - w,
    };
    let y = match row {
        0 => screen.y,
        1 => screen.y + (screen.h - h) / 2,
        _ => screen.y + screen.h - h,
    };
    RectPx::new(x + px(node.x), y + px(node.y), w, h)
}

/// The menu's side of `vera:client` for one call into the module.
struct Host<'a> {
    nodes: &'a mut MenuNodes,
    storage: &'a mut Storage,
    /// `client_init` may only look names up and log (appendix 2.2).
    init: bool,
}

impl Host<'_> {
    /// A module's own node, or `Invalid` for a reference that is no node's.
    fn own(&mut self, reference: i64) -> Result<Option<&mut Node>, Invalid> {
        let serial = serial_of(reference).ok_or_else(|| Invalid(format!("node {reference}")))?;
        Ok(self.nodes.node_mut(serial))
    }
}

impl ClientHost for Host<'_> {
    fn frame(&mut self) -> i32 {
        self.nodes.frame
    }

    fn log(&mut self, line: &str) {
        log::info!(target: "ext_module", "menu.wasm: {line}");
    }

    fn has_kind(&mut self, _table: i32, _id: i32) -> bool {
        false
    }

    fn lookup(&mut self, _kind: i32, _name: &str) -> Result<(i32, Status), Invalid> {
        Ok((0, Status::NotFound))
    }

    fn name_of(&mut self, _kind: i32, _id: i32) -> Result<(String, Status), Invalid> {
        Ok((String::new(), Status::NotFound))
    }

    fn get(&mut self, reference: i64, prop: i32) -> Result<(i64, Status), Invalid> {
        let Some(serial) = serial_of(reference) else {
            // An object, a house, the camera: there is no match here.
            return Ok((0, Status::Gone));
        };
        let Some(prop) = prop_of(prop)? else {
            return Ok((0, Status::Unsupported));
        };
        let offset = match serial {
            PANEL => Some(self.nodes.placement.panel_offset),
            LOGO => Some(self.nodes.placement.logo_offset),
            _ => None,
        };
        if let Some((x, y)) = offset {
            return Ok(match prop {
                Prop::X => (x.round() as i64, Status::Ok),
                Prop::Y => (y.round() as i64, Status::Ok),
                Prop::Visible => (1, Status::Ok),
                _ => (0, Status::Unsupported),
            });
        }
        let Some(node) = self.nodes.node(serial) else {
            return Ok((0, Status::Gone));
        };
        let value = match prop {
            Prop::X => i64::from(node.x),
            Prop::Y => i64::from(node.y),
            Prop::Width => i64::from(node.width),
            Prop::Height => i64::from(node.height),
            Prop::Hold => i64::from(node.hold),
            Prop::Visible => i64::from(node.visible),
            Prop::Enabled => i64::from(node.enabled),
            Prop::Clickable => i64::from(node.clickable),
            Prop::Name | Prop::Label | Prop::Art => return Ok((0, Status::Unsupported)),
        };
        Ok((value, Status::Ok))
    }

    fn find(&mut self, _query: &Query, _cap: usize) -> Result<(FindPage, Status), Invalid> {
        Ok((FindPage::default(), Status::Ok))
    }

    fn var_get(&mut self, _scope: i64, _var: i32) -> Result<(i64, Status), Invalid> {
        Ok((0, Status::NotFound))
    }

    fn set(&mut self, reference: i64, prop: i32, value: i64) -> Result<Status, Invalid> {
        if self.init {
            return Ok(Status::Refused);
        }
        let Some(serial) = serial_of(reference) else {
            return Ok(Status::Refused);
        };
        let Some(prop) = prop_of(prop)? else {
            return Ok(Status::Unsupported);
        };
        if matches!(serial, PANEL | LOGO) {
            let offset = if serial == PANEL {
                &mut self.nodes.placement.panel_offset
            } else {
                &mut self.nodes.placement.logo_offset
            };
            match prop {
                Prop::X => offset.0 = place(value) as f32,
                Prop::Y => offset.1 = place(value) as f32,
                _ => return Ok(Status::Unsupported),
            }
            self.nodes.moved = true;
            return Ok(Status::Ok);
        }
        let Some(node) = self.nodes.node_mut(serial) else {
            return Ok(Status::Gone);
        };
        match prop {
            Prop::X => node.x = place(value),
            Prop::Y => node.y = place(value),
            Prop::Width => node.width = place(value).max(0),
            Prop::Height => node.height = place(value).max(0),
            Prop::Hold => match u8::try_from(value).ok().filter(|hold| *hold < 9) {
                Some(hold) => node.hold = hold,
                None => return Err(Invalid(format!("Hold {value}"))),
            },
            Prop::Visible => node.visible = value != 0,
            Prop::Enabled => node.enabled = value != 0,
            Prop::Clickable => node.clickable = value != 0,
            Prop::Name | Prop::Label | Prop::Art => return Ok(Status::Unsupported),
        }
        Ok(Status::Ok)
    }

    fn set_bytes(&mut self, reference: i64, prop: i32, bytes: &[u8]) -> Result<Status, Invalid> {
        if self.init {
            return Ok(Status::Refused);
        }
        let Some(prop) = prop_of(prop)? else {
            return Ok(Status::Unsupported);
        };
        let Some(node) = self.own(reference)? else {
            return Ok(Status::Gone);
        };
        if bytes.len() > MAX_TEXT {
            return Ok(Status::Refused);
        }
        let text = String::from_utf8_lossy(bytes).into_owned();
        match prop {
            Prop::Name => node.name = text,
            Prop::Label => node.label = text,
            // A file of the style's own folder, never a path.
            Prop::Art if text.contains(['/', '\\', ':']) || text.starts_with('.') => {
                return Ok(Status::Refused);
            }
            Prop::Art => node.art = text,
            _ => return Ok(Status::Unsupported),
        }
        Ok(Status::Ok)
    }

    fn node_create(
        &mut self,
        kind: i32,
        parent: i64,
        init: &[NodeInit],
    ) -> Result<(i64, Status), Invalid> {
        if self.init {
            return Ok((0, Status::Refused));
        }
        let kind = match kind {
            node_kind::TEXT => Kind::Text,
            node_kind::IMAGE => Kind::Image,
            node_kind::BUTTON => Kind::Button,
            // Rows, grids, lists and the battlefield's kinds: not here.
            _ => return Ok((0, Status::Unsupported)),
        };
        // A menu module's nodes stand on the window itself.
        if parent != 0 {
            return Ok((0, Status::Unsupported));
        }
        if self.nodes.nodes.len() >= MAX_NODES {
            return Ok((0, Status::Refused));
        }
        let serial = self.nodes.next;
        self.nodes.next += 1;
        self.nodes.nodes.push(Node {
            serial,
            kind,
            name: String::new(),
            label: String::new(),
            art: String::new(),
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            hold: 0,
            visible: true,
            enabled: true,
            clickable: kind == Kind::Button,
        });
        let node = handle(serial);
        for value in init {
            self.set(node, value.prop, value.value)?;
        }
        Ok((node, Status::Ok))
    }

    fn node_remove(&mut self, node: i64) -> Result<Status, Invalid> {
        let serial = serial_of(node).ok_or_else(|| Invalid(format!("node {node}")))?;
        let before = self.nodes.nodes.len();
        self.nodes.nodes.retain(|node| node.serial != serial);
        Ok(if self.nodes.nodes.len() < before {
            Status::Ok
        } else if matches!(serial, PANEL | LOGO) {
            // The style's own parts stay.
            Status::Refused
        } else {
            Status::Gone
        })
    }

    fn node_find(&mut self, name: &str) -> Result<(i64, Status), Invalid> {
        if let Some(node) = self
            .nodes
            .nodes
            .iter()
            .find(|node| !node.name.is_empty() && node.name == name)
        {
            return Ok((handle(node.serial), Status::Ok));
        }
        Ok(match name {
            "Panel" => (handle(PANEL), Status::Ok),
            "Logo" => (handle(LOGO), Status::Ok),
            _ => (0, Status::NotFound),
        })
    }

    fn action(
        &mut self,
        kind: i32,
        _target: i64,
        _params: &ActionParams,
        text: &str,
        _extra: &[u8],
    ) -> Result<Status, Invalid> {
        Ok(match kind {
            client_action::SHOW_MESSAGE => {
                log::info!(target: "ext_module", "menu.wasm says: {text}");
                Status::Ok
            }
            // Sounds, the camera, selection, hotkeys: a match's.
            _ => Status::Unsupported,
        })
    }

    fn send_order(&mut self, _order: &Order) -> Result<Status, Invalid> {
        Ok(Status::Refused)
    }

    fn send_message(&mut self, _data: &[u8]) -> Result<Status, Invalid> {
        Ok(Status::Refused)
    }

    fn storage_read(&mut self, key: &str) -> Result<(Option<Vec<u8>>, Status), Invalid> {
        self.storage.read(key)
    }

    fn storage_write(&mut self, key: &str, data: &[u8]) -> Result<Status, Invalid> {
        if self.init {
            return Ok(Status::Refused);
        }
        self.storage.write(key, data)
    }

    fn status_template(&mut self, _text: &str) -> Result<Status, Invalid> {
        Ok(Status::Refused)
    }
}

/// A style's loaded module with what it made.
pub(crate) struct MenuModule {
    module: ClientModule,
    storage: Storage,
    pub(crate) nodes: MenuNodes,
    started: bool,
    last_ms: u64,
}

impl MenuModule {
    /// Load `bytes` (a style's `menu.wasm`) and run its `client_init`.
    /// `key` names its storage (the style's folder), under `storage_root`.
    /// `Err` is the line the menu shows: the module is not used.
    pub(crate) fn load(
        bytes: &[u8],
        storage_root: &Path,
        key: &str,
        spec: &StyleSpec,
    ) -> Result<Self, String> {
        let module = ClientModule::load(bytes, Limits::MOD)
            .map_err(|error| format!("{MODULE_FILE}: {error}"))?;
        let mut this = Self {
            module,
            storage: Storage::open(storage_root, &format!("menu-{key}")),
            nodes: MenuNodes::new(spec.own_placement()),
            started: false,
            last_ms: 0,
        };
        let mut host = Host {
            nodes: &mut this.nodes,
            storage: &mut this.storage,
            init: true,
        };
        this.module
            .init(&mut host)
            .map_err(|fault| format!("{MODULE_FILE} stopped: {fault}"))?;
        Ok(this)
    }

    /// One drawn frame of the menu at `now_ms`: the module's start the
    /// first time, then the clicks that wait and its render call. `Err` is
    /// the line the menu shows: the module has faulted and must be dropped.
    pub(crate) fn frame(&mut self, now_ms: u64) -> Result<(), String> {
        let dt = if self.last_ms == 0 {
            0.0
        } else {
            (now_ms.saturating_sub(self.last_ms) as f32 / 1000.0).min(0.1)
        };
        self.last_ms = now_ms;
        self.nodes.frame = self.nodes.frame.wrapping_add(1).max(0);
        let events = std::mem::take(&mut self.nodes.events);
        let mut host = Host {
            nodes: &mut self.nodes,
            storage: &mut self.storage,
            init: false,
        };
        self.module.begin_frame();
        let stopped = |fault| format!("{MODULE_FILE} stopped: {fault}");
        if !self.started {
            self.started = true;
            self.module.start(&mut host).map_err(stopped)?;
        }
        self.module.events(&mut host, &events).map_err(stopped)?;
        self.module.render(&mut host, dt, 0.0).map_err(stopped)
    }

    /// The pointer moved to `at`, in the window's pixels.
    pub(crate) fn pointer_moved(&mut self, at: (f32, f32)) {
        self.nodes.pointer_moved(at);
    }

    /// A left press: whether one of the module's buttons took it.
    pub(crate) fn press(&mut self, layout: &ModernPanelLayout) -> bool {
        self.nodes.press(layout)
    }
}

/// A window event while a Modern or Radar page with a module shows: the
/// pointer's moves are noted for its buttons' looks, and a left press on
/// one of its buttons is that button's click (returns `true`: the event
/// goes nowhere else). `window` is the window's size in the pixels the
/// menu is laid out in.
pub(crate) fn takes_event(
    frontend: &mut crate::app::frontend::state::FrontendState,
    window: (u32, u32),
    event: &winit::event::WindowEvent,
) -> bool {
    use winit::event::{ElementState, MouseButton, WindowEvent};
    if !super::modern_menu_render::panel_page(frontend) || super::modern_intro::hides_menu(frontend)
    {
        return false;
    }
    let style = frontend.menu_style;
    let Some(module) = frontend.menu_module.as_mut() else {
        return false;
    };
    match event {
        WindowEvent::CursorMoved { position, .. } => {
            module.pointer_moved((position.x as f32, position.y as f32));
            false
        }
        WindowEvent::MouseInput {
            state: ElementState::Pressed,
            button: MouseButton::Left,
            ..
        } => {
            let layout = crate::ui::main_menu_shell::modern_panel_layout(
                window.0 as i32,
                window.1 as i32,
                crate::ui::main_menu_shell::MAIN_MENU_BUTTONS,
                style,
            );
            module.press(&layout)
        }
        _ => false,
    }
}

#[cfg(all(test, tests_app_frontend))]
mod tests {
    use super::*;
    use crate::ui::main_menu_shell::{MenuStyle, modern_panel_layout};
    use vera20k_wasm_ext::property_id;

    fn prop(name: &str) -> i32 {
        property_id(name).expect("a property of the API")
    }

    fn storage() -> Storage {
        let root = std::env::temp_dir().join(format!("vera20k-menu-module-{}", std::process::id()));
        Storage::open(&root, "test")
    }

    #[test]
    fn a_module_places_its_button_gets_its_click_and_moves_the_panel() {
        let spec = StyleSpec::built_in(MenuStyle::Modern);
        let mut nodes = MenuNodes::new(spec.own_placement());
        let mut store = storage();
        let mut host = Host {
            nodes: &mut nodes,
            storage: &mut store,
            init: false,
        };
        // A button at the window's bottom left, 20 in and 30 up.
        let init = [
            NodeInit {
                prop: prop("Hold"),
                value: 6,
            },
            NodeInit {
                prop: prop("X"),
                value: 20,
            },
            NodeInit {
                prop: prop("Y"),
                value: -30,
            },
            NodeInit {
                prop: prop("Width"),
                value: 200,
            },
            NodeInit {
                prop: prop("Height"),
                value: 40,
            },
        ];
        let (button, status) = host.node_create(node_kind::BUTTON, 0, &init).unwrap();
        assert_eq!(status, Status::Ok);
        assert_eq!(
            host.set_bytes(button, prop("Label"), b"Swap").unwrap(),
            Status::Ok
        );
        assert_eq!(
            host.set_bytes(button, prop("Name"), b"Swap").unwrap(),
            Status::Ok
        );
        assert_eq!(host.node_find("Swap").unwrap(), (button, Status::Ok));
        // A picture names a file of the style's folder, never a path.
        let (image, _) = host.node_create(node_kind::IMAGE, 0, &[]).unwrap();
        assert_eq!(
            host.set_bytes(image, prop("Art"), b"../x.png").unwrap(),
            Status::Refused
        );
        assert_eq!(
            host.set_bytes(image, prop("Art"), b"badge.png").unwrap(),
            Status::Ok
        );
        // The style's own panel: found by name, moved by its offset.
        let (panel, status) = host.node_find("Panel").unwrap();
        assert_eq!(status, Status::Ok);
        assert_eq!(host.set(panel, prop("X"), -300).unwrap(), Status::Ok);
        assert_eq!(host.get(panel, prop("X")).unwrap(), (-300, Status::Ok));
        assert_eq!(host.node_remove(panel).unwrap(), Status::Refused);
        // What belongs to a match answers, and never faults.
        assert_eq!(
            host.get(0x0001_0000_0000_0007, prop("Health")).unwrap().1,
            Status::Gone
        );
        assert_eq!(host.send_message(&[1]).unwrap(), Status::Refused);
        assert_eq!(
            host.node_create(node_kind::CAMEO_GRID, 0, &[]).unwrap().1,
            Status::Unsupported
        );

        assert_eq!(nodes.placement().unwrap().panel_offset, (-300.0, 0.0));
        // Its place and size are design pixels, scaled as the style is.
        let layout = modern_panel_layout(1280, 720, 7, MenuStyle::Modern);
        let px = |v: f32| (v * layout.unit).round() as i32;
        let (_, rect) = nodes.placed(&layout).next().unwrap();
        assert_eq!(
            rect,
            RectPx::new(px(20.0), 720 - px(40.0) + px(-30.0), px(200.0), px(40.0))
        );
        // A press on the button is its click; one beside it is nobody's.
        nodes.pointer_moved((500.0, 300.0));
        assert!(!nodes.press(&layout));
        nodes.pointer_moved(((rect.x + 5) as f32, (rect.y + 5) as f32));
        assert!(nodes.press(&layout));
        assert_eq!(nodes.events.len(), 1);
        assert_eq!(
            (nodes.events[0].kind, nodes.events[0].reference),
            (client_event::CLICK, button)
        );
    }

    #[test]
    fn a_module_may_only_look_and_log_while_it_initialises() {
        let spec = StyleSpec::built_in(MenuStyle::Modern);
        let mut nodes = MenuNodes::new(spec.own_placement());
        let mut store = storage();
        let mut host = Host {
            nodes: &mut nodes,
            storage: &mut store,
            init: true,
        };
        assert_eq!(
            host.node_create(node_kind::TEXT, 0, &[]).unwrap(),
            (0, Status::Refused)
        );
        let (panel, _) = host.node_find("Panel").unwrap();
        assert_eq!(host.set(panel, prop("X"), 5).unwrap(), Status::Refused);
        assert!(nodes.placement().is_none());
    }
}
