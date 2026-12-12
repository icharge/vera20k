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
//! - learn of a click on one of its buttons (`Click`, when the left button
//!   is let go over the button it went down on);
//! - move the style's panel and logo (`Ui::find("Panel")`, `"Logo"`, then
//!   `X` and `Y`: their offsets from where the style puts them), for
//!   motion the style's keys do not have, and hold the panel at the
//!   window's left, middle or right (the panel's `Hold`);
//! - read the panel's size and its gap from the window's edge (`Width`,
//!   `Height`, `Gap`) and the window's size and the page that shows
//!   (`Ui::find("Window")`: `Width`, `Height`, `Index`), to place its own
//!   nodes clear of the panel at any window size;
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
use crate::render::modern_menu::ButtonLook;
use crate::ui::main_menu_shell::{ModernPanelLayout, PanelHold, Placement, StyleSpec};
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
/// The window itself, to read its size and page from.
const WINDOW: u32 = 3;
/// The pages a module runs on, as the window's `Index`.
pub(crate) const PAGE_MAIN: i32 = 0;
pub(crate) const PAGE_SINGLE_PLAYER: i32 = 1;
pub(crate) const PAGE_MOVIES_AND_CREDITS: i32 = 2;
/// The first serial of a module's own nodes.
const FIRST_OWN: u32 = 16;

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
    pub(crate) hold: u8,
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
    Gap,
    Index,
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
        "Gap" => Prop::Gap,
        "Index" => Prop::Index,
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
    /// The button the left button went down on, until it is let go.
    held: Option<u32>,
    /// The pictures' sizes in their pixels, once the menu has read them:
    /// a picture without a `Width` or `Height` takes its file's.
    art_sizes: Vec<(String, (u32, u32))>,
    /// What the module reads of the window this frame, in design pixels:
    /// its size, the panel's size, the panel's gap from the window's edge,
    /// and the page that shows (`PAGE_*`).
    window: (i32, i32),
    panel_size: (i32, i32),
    gap: i32,
    page: i32,
}

/// What a window event did to the module's buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct ModuleInput {
    /// The event was on one of the module's buttons: it goes nowhere else.
    pub(crate) taken: bool,
    /// It finished a click on one (the menu plays the button sound).
    pub(crate) clicked: bool,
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
            held: None,
            art_sizes: Vec::new(),
            window: (0, 0),
            panel_size: (0, 0),
            gap: 0,
            page: PAGE_MAIN,
        }
    }

    /// Note what the module reads of the window laid out as `layout`, on
    /// `page` (`PAGE_*`).
    fn measure(&mut self, layout: &ModernPanelLayout, page: i32) {
        let unit = layout.unit.max(0.01);
        let design = |v: i32| (v as f32 / unit).round() as i32;
        self.window = (design(layout.screen.w), design(layout.screen.h));
        self.panel_size = (design(layout.panel.w), design(layout.panel.h));
        self.gap = design(layout.margin);
        self.page = page;
    }

    /// `name`'s picture is `size` pixels: pictures without their own size
    /// take it.
    pub(crate) fn set_art_size(&mut self, name: &str, size: (u32, u32)) {
        match self.art_sizes.iter_mut().find(|(known, _)| known == name) {
            Some((_, known)) => *known = size,
            None => self.art_sizes.push((name.to_owned(), size)),
        }
    }

    /// The picture names the module's pictures show, each once.
    pub(crate) fn pictures(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for node in &self.nodes {
            if node.kind == Kind::Image && !node.art.is_empty() && !names.contains(&node.art) {
                names.push(node.art.clone());
            }
        }
        names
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
            .map(move |node| (node, self.node_rect(node, layout)))
    }

    /// A button's look: Disabled when it is not enabled, Pressed while the
    /// left button that went down on it is held over it, Hover with the
    /// pointer on it.
    pub(crate) fn look(&self, node: &Node, rect: RectPx) -> ButtonLook {
        let over = contains(rect, self.pointer);
        if !node.enabled {
            ButtonLook::Disabled
        } else if over && self.held == Some(node.serial) {
            ButtonLook::Pressed
        } else if over && node.clickable {
            ButtonLook::Hover
        } else {
            ButtonLook::Normal
        }
    }

    /// A node's rectangle: its size (a text without one gets a line, a
    /// button a row of the style's, a picture its file's, or 128 square
    /// until the menu has read it) at its `Hold` of the window, `X` right
    /// and `Y` down from there.
    fn node_rect(&self, node: &Node, layout: &ModernPanelLayout) -> RectPx {
        let art = (node.kind == Kind::Image)
            .then(|| self.art_sizes.iter().find(|(name, _)| *name == node.art))
            .flatten()
            .map(|(_, (w, h))| (*w as f32, *h as f32));
        node_rect(node, layout, art)
    }

    /// The pointer moved to `at`.
    fn pointer_moved(&mut self, at: (f32, f32)) {
        self.pointer = at;
    }

    /// The topmost of the module's buttons under the pointer that takes
    /// the mouse (shows and is clickable, enabled or not).
    fn button_at_pointer(&self, layout: &ModernPanelLayout) -> Option<&Node> {
        self.nodes
            .iter()
            .rev()
            .filter(|node| node.kind == Kind::Button && node.visible && node.clickable)
            .find(|node| contains(self.node_rect(node, layout), self.pointer))
    }

    /// The left button went down at the pointer: on one of the module's
    /// buttons it is held there (an enabled one shows Pressed, a disabled
    /// one never clicks) and the press goes nowhere else. Returns whether one took it.
    fn press(&mut self, layout: &ModernPanelLayout) -> bool {
        let Some(node) = self.button_at_pointer(layout) else {
            return false;
        };
        self.held = Some(node.serial);
        true
    }

    /// The left button was let go: over the enabled button it went down on,
    /// that button gets a `Click`. A release after a press the module took
    /// is the module's too.
    fn release(&mut self, layout: &ModernPanelLayout) -> ModuleInput {
        let Some(serial) = self.held.take() else {
            return ModuleInput::default();
        };
        let clicked = self
            .button_at_pointer(layout)
            .is_some_and(|node| node.serial == serial && node.enabled);
        if clicked {
            self.events.push(ClientEvent {
                kind: client_event::CLICK,
                source: Source::Mod,
                reference: handle(serial),
                id: -1,
                value: 0,
                data: Vec::new(),
            });
        }
        ModuleInput {
            taken: true,
            clicked,
        }
    }
}

fn contains(rect: RectPx, at: (f32, f32)) -> bool {
    at.0 >= rect.x as f32
        && at.1 >= rect.y as f32
        && at.0 < (rect.x + rect.w) as f32
        && at.1 < (rect.y + rect.h) as f32
}

/// [`MenuNodes::node_rect`], with `art` the picture's size where known.
/// Every page's layout has the same unit (`modern_panel_layout` fits it to
/// the main menu's panel whatever the page's buttons), so a node stands in
/// the same place on each page.
fn node_rect(node: &Node, layout: &ModernPanelLayout, art: Option<(f32, f32)>) -> RectPx {
    let unit = layout.unit;
    let px = |v: i32| (v as f32 * unit).round() as i32;
    let spec = layout.spec;
    let (default_w, default_h) = match node.kind {
        Kind::Text => (400.0, spec.line_height),
        Kind::Button => (spec.panel_width * 0.6, spec.button_height),
        Kind::Image => art.unwrap_or((128.0, 128.0)),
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
        let nodes = &*self.nodes;
        let ok = |value: i32| (i64::from(value), Status::Ok);
        match serial {
            PANEL => {
                let (x, y) = nodes.placement.panel_offset;
                return Ok(match prop {
                    Prop::X => (x.round() as i64, Status::Ok),
                    Prop::Y => (y.round() as i64, Status::Ok),
                    Prop::Visible => (1, Status::Ok),
                    Prop::Hold => ok(match nodes.placement.panel_hold {
                        PanelHold::Left => 0,
                        PanelHold::Middle => 1,
                        PanelHold::Right => 2,
                    }),
                    Prop::Width => ok(nodes.panel_size.0),
                    Prop::Height => ok(nodes.panel_size.1),
                    Prop::Gap => ok(nodes.gap),
                    _ => (0, Status::Unsupported),
                });
            }
            LOGO => {
                let (x, y) = nodes.placement.logo_offset;
                return Ok(match prop {
                    Prop::X => (x.round() as i64, Status::Ok),
                    Prop::Y => (y.round() as i64, Status::Ok),
                    Prop::Visible => (1, Status::Ok),
                    _ => (0, Status::Unsupported),
                });
            }
            WINDOW => {
                return Ok(match prop {
                    Prop::X | Prop::Y => ok(0),
                    Prop::Width => ok(nodes.window.0),
                    Prop::Height => ok(nodes.window.1),
                    Prop::Index => ok(nodes.page),
                    Prop::Visible => (1, Status::Ok),
                    _ => (0, Status::Unsupported),
                });
            }
            _ => {}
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
            Prop::Name | Prop::Label | Prop::Art | Prop::Gap | Prop::Index => {
                return Ok((0, Status::Unsupported));
            }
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
        if serial == WINDOW {
            return Ok(Status::Refused);
        }
        if matches!(serial, PANEL | LOGO) {
            let placement = &mut self.nodes.placement;
            if serial == PANEL && prop == Prop::Hold {
                // A node's hold names a column too: 0, 3, 6 are the left.
                placement.panel_hold = match u8::try_from(value).ok().filter(|hold| *hold < 9) {
                    Some(hold) => match hold % 3 {
                        0 => PanelHold::Left,
                        1 => PanelHold::Middle,
                        _ => PanelHold::Right,
                    },
                    None => return Err(Invalid(format!("Hold {value}"))),
                };
                self.nodes.moved = true;
                return Ok(Status::Ok);
            }
            let offset = if serial == PANEL {
                &mut placement.panel_offset
            } else {
                &mut placement.logo_offset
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
            Prop::Name | Prop::Label | Prop::Art | Prop::Gap | Prop::Index => {
                return Ok(Status::Unsupported);
            }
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
        } else if matches!(serial, PANEL | LOGO | WINDOW) {
            // The style's own parts and the window stay.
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
            "Window" => (handle(WINDOW), Status::Ok),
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

    /// One drawn frame of the menu at `now_ms`, in a window laid out as
    /// `layout` on `page` (`PAGE_*`): the module's start the first time,
    /// then the clicks that wait and its render call. `Err` is the line the
    /// menu shows: the module has faulted and must be dropped.
    pub(crate) fn frame(
        &mut self,
        now_ms: u64,
        layout: &ModernPanelLayout,
        page: i32,
    ) -> Result<(), String> {
        self.nodes.measure(layout, page);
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

    /// The left button let go: whether that was the module's, and a click.
    pub(crate) fn release(&mut self, layout: &ModernPanelLayout) -> ModuleInput {
        self.nodes.release(layout)
    }
}

/// The page that shows, as the window's `Index` (`PAGE_*`).
pub(crate) fn page_of(frontend: &crate::app::frontend::state::FrontendState) -> i32 {
    use super::menu_page_render::FamilyPage;
    match FamilyPage::menu_page(frontend) {
        Some(FamilyPage::SinglePlayer) => PAGE_SINGLE_PLAYER,
        Some(FamilyPage::MoviesAndCredits) => PAGE_MOVIES_AND_CREDITS,
        _ => PAGE_MAIN,
    }
}

/// A window event while a Modern or Radar page with a module shows: the
/// pointer's moves are noted for its buttons' looks, a left press on one of
/// its buttons holds it, and letting go over the same button is its click.
/// A taken event goes nowhere else; a click wants the button sound.
/// `window` is the window's size in the pixels the menu is laid out in.
pub(crate) fn takes_event(
    frontend: &mut crate::app::frontend::state::FrontendState,
    window: (u32, u32),
    event: &winit::event::WindowEvent,
) -> ModuleInput {
    use winit::event::{ElementState, MouseButton, WindowEvent};
    if !super::modern_menu_render::panel_page(frontend) || super::modern_intro::hides_menu(frontend)
    {
        return ModuleInput::default();
    }
    let style = frontend.menu_style;
    let Some(module) = frontend.menu_module.as_mut() else {
        return ModuleInput::default();
    };
    // The module's nodes stand by the window, not the page's panel, and
    // every page's layout has the main menu's unit: any button count lays
    // them out the same.
    let layout = || {
        crate::ui::main_menu_shell::modern_panel_layout(
            window.0 as i32,
            window.1 as i32,
            crate::ui::main_menu_shell::MAIN_MENU_BUTTONS,
            style,
        )
    };
    match event {
        WindowEvent::CursorMoved { position, .. } => {
            module.pointer_moved((position.x as f32, position.y as f32));
            ModuleInput::default()
        }
        WindowEvent::MouseInput {
            state: ElementState::Pressed,
            button: MouseButton::Left,
            ..
        } => ModuleInput {
            taken: module.press(&layout()),
            clicked: false,
        },
        WindowEvent::MouseInput {
            state: ElementState::Released,
            button: MouseButton::Left,
            ..
        } => module.release(&layout()),
        _ => ModuleInput::default(),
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
        let spec = StyleSpec::built_in(MenuStyle::Steel);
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
        let layout = modern_panel_layout(1280, 720, 7, MenuStyle::Steel);
        let px = |v: f32| (v * layout.unit).round() as i32;
        let (_, rect) = nodes.placed(&layout).next().unwrap();
        assert_eq!(
            rect,
            RectPx::new(px(20.0), 720 - px(40.0) + px(-30.0), px(200.0), px(40.0))
        );
        // A press beside the button is nobody's. One on it holds it, and
        // letting go over it is its click.
        nodes.pointer_moved((500.0, 300.0));
        assert!(!nodes.press(&layout));
        assert_eq!(nodes.release(&layout), ModuleInput::default());
        let on = ((rect.x + 5) as f32, (rect.y + 5) as f32);
        nodes.pointer_moved(on);
        assert!(nodes.press(&layout));
        let swap = nodes.nodes[0].clone();
        assert_eq!(nodes.look(&swap, rect), ButtonLook::Pressed);
        assert!(nodes.events.is_empty());
        // Dragged off and let go: no click, though the release is its.
        nodes.pointer_moved((500.0, 300.0));
        assert_eq!(nodes.look(&swap, rect), ButtonLook::Normal);
        assert_eq!(
            nodes.release(&layout),
            ModuleInput {
                taken: true,
                clicked: false
            }
        );
        assert!(nodes.events.is_empty());
        nodes.pointer_moved(on);
        assert_eq!(nodes.look(&swap, rect), ButtonLook::Hover);
        assert!(nodes.press(&layout));
        assert_eq!(
            nodes.release(&layout),
            ModuleInput {
                taken: true,
                clicked: true
            }
        );
        assert_eq!(nodes.events.len(), 1);
        assert_eq!(
            (nodes.events[0].kind, nodes.events[0].reference),
            (client_event::CLICK, button)
        );
    }

    #[test]
    fn a_module_reads_the_window_and_panel_and_holds_the_panel_where_it_likes() {
        let spec = StyleSpec::built_in(MenuStyle::Steel);
        let mut nodes = MenuNodes::new(spec.own_placement());
        let layout = modern_panel_layout(1600, 900, 7, MenuStyle::Steel);
        nodes.measure(&layout, PAGE_SINGLE_PLAYER);
        let design = |v: i32| (v as f32 / layout.unit).round() as i64;
        let mut store = storage();
        let mut host = Host {
            nodes: &mut nodes,
            storage: &mut store,
            init: false,
        };
        let (window, status) = host.node_find("Window").unwrap();
        assert_eq!(status, Status::Ok);
        assert_eq!(
            host.get(window, prop("Width")).unwrap(),
            (design(1600), Status::Ok)
        );
        assert_eq!(
            host.get(window, prop("Height")).unwrap(),
            (design(900), Status::Ok)
        );
        assert_eq!(host.get(window, prop("Index")).unwrap(), (1, Status::Ok));
        assert_eq!(host.set(window, prop("Width"), 5).unwrap(), Status::Refused);
        assert_eq!(host.node_remove(window).unwrap(), Status::Refused);
        let (panel, _) = host.node_find("Panel").unwrap();
        assert_eq!(
            host.get(panel, prop("Width")).unwrap(),
            (design(layout.panel.w), Status::Ok)
        );
        assert_eq!(
            host.get(panel, prop("Gap")).unwrap(),
            (design(layout.margin), Status::Ok)
        );
        // Modern holds its panel at the right; the module moves it left.
        assert_eq!(host.get(panel, prop("Hold")).unwrap(), (2, Status::Ok));
        assert_eq!(host.set(panel, prop("Hold"), 6).unwrap(), Status::Ok);
        assert_eq!(host.get(panel, prop("Hold")).unwrap(), (0, Status::Ok));
        assert!(host.set(panel, prop("Hold"), 9).is_err());
        assert_eq!(nodes.placement().unwrap().panel_hold, PanelHold::Left);
    }

    #[test]
    fn a_picture_takes_its_files_size_and_a_disabled_button_takes_no_click() {
        let spec = StyleSpec::built_in(MenuStyle::Steel);
        let mut nodes = MenuNodes::new(spec.own_placement());
        let mut store = storage();
        let mut host = Host {
            nodes: &mut nodes,
            storage: &mut store,
            init: false,
        };
        let (image, _) = host.node_create(node_kind::IMAGE, 0, &[]).unwrap();
        host.set_bytes(image, prop("Art"), b"badge.png").unwrap();
        let (button, _) = host
            .node_create(
                node_kind::BUTTON,
                0,
                &[NodeInit {
                    prop: prop("Hold"),
                    value: 4,
                }],
            )
            .unwrap();
        host.set(button, prop("Enabled"), 0).unwrap();
        assert_eq!(nodes.pictures(), ["badge.png"]);
        let layout = modern_panel_layout(1280, 720, 7, MenuStyle::Steel);
        let px = |v: f32| (v * layout.unit).round() as i32;
        let size = |nodes: &MenuNodes| {
            let (_, rect) = nodes.placed(&layout).next().unwrap();
            (rect.w, rect.h)
        };
        // 128 square until the menu has read it, then the file's own.
        assert_eq!(size(&nodes), (px(128.0), px(128.0)));
        nodes.set_art_size("badge.png", (64, 32));
        assert_eq!(size(&nodes), (px(64.0), px(32.0)));
        // A disabled button looks it, takes the press and never clicks.
        let (node, rect) = nodes.placed(&layout).nth(1).unwrap();
        let node = node.clone();
        nodes.pointer_moved(((rect.x + 2) as f32, (rect.y + 2) as f32));
        assert_eq!(nodes.look(&node, rect), ButtonLook::Disabled);
        assert!(nodes.press(&layout));
        assert_eq!(nodes.look(&node, rect), ButtonLook::Disabled);
        assert_eq!(
            nodes.release(&layout),
            ModuleInput {
                taken: true,
                clicked: false
            }
        );
        assert!(nodes.events.is_empty());
    }

    #[test]
    fn a_module_may_only_look_and_log_while_it_initialises() {
        let spec = StyleSpec::built_in(MenuStyle::Steel);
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
