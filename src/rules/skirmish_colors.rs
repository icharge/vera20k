//! Lobby player colours: YR's eight and VERA's extra colours.
//!
//! ## VERA's extra lobby colours
//!
//! gamemd's lobby lists eight colours, priorities 0..=7, and gives an observer
//! priority 8; `Game_GetLinkedColor` (`0x0069A310`) reads all nine from the
//! SessionClass table ([`crate::rules::color_scheme::PRIORITY_TO_SCHEME_INDEX`]).
//! VERA seats thirty players, so its lobbies list up to twenty-two more:
//! priorities 9..=30, each a `[Colors]` entry named by `[SkirmishColors]`.
//! gamemd has no such list, so nothing here cites a native address beyond the
//! conversion it extends. Priorities 0..=8 keep their native meaning, and a
//! priority past the list still passes through the native tail.
//!
//! `[SkirmishColors]` is a registry in the rules INI: `N=Name`, in order, at
//! most [`MAX_EXTRA_COLORS`] names, each a `[Colors]` entry. Without the
//! section the list is the built-in `skirmish_colors.ini`, whose `[Colors]`
//! also supplies the H,S,V of a listed name the rules `[Colors]` leaves out;
//! those entries are appended after the rules' own. A name neither defines is
//! skipped, as is `none`, a second mention of an entry, and an entry one of
//! YR's eight already shows. Rules whose `[Colors]` is too short for YR's
//! eight get no built-in colour: an appended entry would land where the
//! table points and repaint one of the eight.
//!
//! ## A mod's Ares colour slots
//!
//! Ares lets a mod choose the lobby's colours in `uimd.ini [Colors]`:
//! `SlotN.ColorScheme=` names slot N's `[Colors]` entry, `SlotN.DisplayColor=`
//! its swatch, `Observer.ColorScheme=` the observer's entry, and `Count=` (8 to
//! 16) how many slots a lobby lists. [`ares_color_slots`] copies those keys
//! into the rules of an Ares game as `[AresColorSlots]`. Slots 1..=8 are
//! priorities 0..=7 and the later ones follow at [`FIRST_EXTRA_PRIORITY`], as
//! 8 stays the observer's here. A mod that sets `Count=` gets its slots and
//! the colours its own `[SkirmishColors]` adds, not the built-in ones.
//! Ares source: `Ares.UISettings.cpp` (the defaults) and
//! `Misc/Interface.PlayerColors.cpp` (the conversion).
//!
//! ## Dependency rules
//! - Part of rules/ — depends on rules/color_scheme, rules/house_colors and
//!   rules/ini_parser only.

use std::sync::LazyLock;

use crate::rules::color_scheme::{
    ColorSchemeEntry, read_scheme_hsv, scheme_entry_by_name, scheme_entry_for_priority,
};
use crate::rules::ini_parser::{IniFile, IniSection};

/// YR's lobby colours: priorities 0..=7 of the SessionClass table.
pub const RETAIL_COLOR_COUNT: usize = 8;
/// The priority gamemd gives an observer (`0x0069B97D`): the table's default.
pub const OBSERVER_PRIORITY: u8 = 8;
/// The first priority of VERA's extra lobby colours.
pub const FIRST_EXTRA_PRIORITY: u8 = OBSERVER_PRIORITY + 1;
/// Most extra colours a lobby lists: with YR's eight, one for each of thirty
/// players.
pub const MAX_EXTRA_COLORS: usize = 22;

const LIST_SECTION: &str = "SkirmishColors";
/// The buffer the `[Colors]` reader takes its values into (`0x00474C70`); a
/// listed name is cut the same way.
const NAME_CAPACITY: usize = 0x40;

/// Where the rules of an Ares game hold the mod's `uimd.ini [Colors]` slots.
const SLOT_SECTION: &str = "AresColorSlots";
/// Ares' `MaxColorCount`.
const MAX_ARES_SLOTS: usize = 16;
/// The `[Colors]` entry of a slot whose scheme does not exist: Ares falls back
/// to runtime scheme 4 (hook `0x0069A310`).
const MISSING_SCHEME_ENTRY: u8 = 2;
/// Ares' default scheme of each slot, `Slot1` first; slots 15 and 16 take the
/// observer's.
const DEFAULT_SLOT_SCHEMES: [&str; 14] = [
    "Gold",
    "DarkRed",
    "DarkBlue",
    "DarkGreen",
    "Orange",
    "DarkSky",
    "Purple",
    "Magenta",
    "NeonBlue",
    "LightBlue",
    "Yellow",
    "Green",
    "Red",
    "Grey",
];
const DEFAULT_OBSERVER_SCHEME: &str = "LightGrey";
/// Ares' default swatch of slots 9 to 14; white after them.
const DEFAULT_EXTRA_SWATCHES: [[u8; 3]; 6] = [
    [0x94, 0x5D, 0xEF],
    [0x73, 0xFF, 0xE7],
    [0xFF, 0xEF, 0x63],
    [0x08, 0xC3, 0x5A],
    [0xBD, 0x55, 0x00],
    [0x80, 0x80, 0x80],
];

/// The `[AresColorSlots]` section a mod's `uimd.ini` asks for; `None` when its
/// `[Colors]` sets no slot.
pub fn ares_color_slots(uimd: &IniFile) -> Option<IniFile> {
    let colors = uimd.section("Colors")?;
    let mut text = String::new();
    let mut copy = |key: &str| {
        if let Some(value) = colors.read_name(key, 2048) {
            text.push_str(&format!("{key}={value}\n"));
        }
    };
    copy("Count");
    copy("Observer.ColorScheme");
    for slot in 1..=MAX_ARES_SLOTS {
        copy(&format!("Slot{slot}.ColorScheme"));
        copy(&format!("Slot{slot}.DisplayColor"));
    }
    (!text.is_empty()).then(|| IniFile::from_str(&format!("[{SLOT_SECTION}]\n{text}")))
}

/// `skirmish_colors.ini`: the default list and the H,S,V of its names.
fn built_in() -> &'static IniFile {
    static BUILT_IN: LazyLock<IniFile> =
        LazyLock::new(|| IniFile::from_str(include_str!("skirmish_colors.ini")));
    &BUILT_IN
}

/// The names `[SkirmishColors]` lists, in order. `None` without the section.
fn listed_names(ini: &IniFile) -> Option<Vec<String>> {
    let section = ini.section(LIST_SECTION)?;
    Some(
        section
            .keys()
            .filter_map(|key| section.read_name(key, NAME_CAPACITY))
            .map(str::to_owned)
            .collect(),
    )
}

/// The built-in `[Colors]` entry for `name`, in the built-in spelling.
fn built_in_scheme(name: &str) -> Option<ColorSchemeEntry> {
    let section = built_in().section("Colors")?;
    let key = section
        .keys()
        .find(|key| key.eq_ignore_ascii_case(name.trim()))?;
    Some(ColorSchemeEntry {
        name: key.to_string(),
        hsv: read_scheme_hsv(section, key),
    })
}

/// The player-colour conversion a rules load selects, and the colours its
/// lobby lists.
///
/// `Default` is YR's own: the eight-priority table and no extra colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct SkirmishColorMode {
    /// The `[Colors]` entry of each extra lobby colour, in list order; only
    /// the first `extra_count` are set.
    #[serde(default)]
    extra_entries: [u8; MAX_EXTRA_COLORS],
    #[serde(default)]
    extra_count: u8,
    /// The `[Colors]` entries of priorities 0..=8 when a mod's Ares colour
    /// slots choose them; `None` is gamemd's table.
    #[serde(default)]
    slot_entries: Option<[u8; RETAIL_COLOR_COUNT + 1]>,
    /// Each Ares slot's own swatch, `Slot1` first; `None` is gamemd's.
    #[serde(default)]
    slot_swatches: [Option<[u8; 3]>; MAX_ARES_SLOTS],
}

/// The rules digest peers and saves compare folds this in: the slots only when
/// a mod has them, so every other game keeps its digest, and never a swatch,
/// which no match reads.
impl std::hash::Hash for SkirmishColorMode {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.extra_entries.hash(state);
        self.extra_count.hash(state);
        if let Some(entries) = self.slot_entries {
            entries.hash(state);
        }
    }
}

impl SkirmishColorMode {
    /// YR's eight-priority conversion (`PRIORITY_TO_SCHEME_INDEX`), with no
    /// extra lobby colours.
    pub const VANILLA: Self = Self {
        extra_entries: [0; MAX_EXTRA_COLORS],
        extra_count: 0,
        slot_entries: None,
        slot_swatches: [None; MAX_ARES_SLOTS],
    };

    /// A mode whose extra lobby colours are these `[Colors]` entries.
    #[cfg(any(test, feature = "test-support"))]
    pub fn with_extra_entries(entries: &[u8]) -> Self {
        let mut mode = Self::VANILLA;
        for &entry in entries {
            mode.push_extra(entry);
        }
        mode
    }

    fn push_extra(&mut self, entry: u8) {
        self.extra_entries[usize::from(self.extra_count)] = entry;
        self.extra_count += 1;
    }

    fn extras(&self) -> &[u8] {
        &self.extra_entries[..usize::from(self.extra_count)]
    }

    /// The `[Colors]` entry of the extra lobby colour `priority` names.
    fn extra_entry(self, priority: i32) -> Option<usize> {
        let index = priority.checked_sub(i32::from(FIRST_EXTRA_PRIORITY))?;
        let entry = self.extras().get(usize::try_from(index).ok()?)?;
        Some(usize::from(*entry))
    }

    /// The entry a mod's Ares slots give a retail priority, the observer's 8
    /// or the random -2, which Ares also answers with the observer's.
    fn slot_entry(self, priority: i32) -> Option<usize> {
        let index = match priority {
            -2 => usize::from(OBSERVER_PRIORITY),
            priority => usize::try_from(priority).ok()?,
        };
        Some(usize::from(*self.slot_entries?.get(index)?))
    }

    /// Whether a mod's Ares colour slots choose the first eight colours.
    pub fn has_ares_slots(self) -> bool {
        self.slot_entries.is_some()
    }

    /// The colour priorities a lobby lists, in order: YR's eight, then the
    /// extra colours. Priority 8 is the observer's and never listed.
    pub fn lobby_priorities(self) -> impl Iterator<Item = u8> + Clone {
        (0..RETAIL_COLOR_COUNT as u8)
            .chain((0..self.extra_count).map(|index| FIRST_EXTRA_PRIORITY + index))
    }

    pub fn lobby_color_count(self) -> usize {
        RETAIL_COLOR_COUNT + usize::from(self.extra_count)
    }

    /// Whether a lobby lists `priority` as a colour a player can hold.
    pub fn is_lobby_priority(self, priority: i32) -> bool {
        (0..RETAIL_COLOR_COUNT as i32).contains(&priority) || self.extra_entry(priority).is_some()
    }

    /// The lobby colour after `priority` in list order, wrapping; the first
    /// for a priority the lobby does not list.
    pub fn next_lobby_priority(self, priority: i32) -> u8 {
        let mut listed = self.lobby_priorities();
        listed
            .clone()
            .skip_while(|listed| i32::from(*listed) != priority)
            .nth(1)
            .or_else(|| listed.next())
            .unwrap_or(0)
    }

    /// Native `Game_GetLinkedColor` (`0x0069A310`) extended with VERA's extra
    /// lobby colours (see the module doc).
    ///
    /// Returns a scheme index, not an entry: callers divide by two
    /// ([`Self::entry_for_priority`]). An extra colour answers the odd half of
    /// its entry's pair, the half a player colour selects.
    pub fn scheme_index_for_priority(self, priority: i32) -> usize {
        if let Some(entry) = self.extra_entry(priority).or(self.slot_entry(priority)) {
            entry * 2 + 1
        } else {
            crate::rules::color_scheme::scheme_index_for_priority(priority)
        }
    }

    /// `[Colors]` entry a player colour priority selects under this mode.
    ///
    /// The vanilla answer stays owned by
    /// [`crate::rules::color_scheme::scheme_entry_for_priority`].
    pub fn entry_for_priority(self, priority: i32) -> usize {
        if let Some(entry) = self.extra_entry(priority).or(self.slot_entry(priority)) {
            entry
        } else {
            scheme_entry_for_priority(priority)
        }
    }

    /// The swatch a mod's Ares colour slot gives `priority`.
    pub fn slot_swatch(self, priority: i32) -> Option<[u8; 3]> {
        let priority = usize::try_from(priority).ok()?;
        let slot = match priority.checked_sub(usize::from(OBSERVER_PRIORITY)) {
            None => priority,
            Some(0) => return None,
            Some(_) => priority - 1,
        };
        *self.slot_swatches.get(slot)?
    }

    /// The slots of `[AresColorSlots]`; those past the eighth only when the
    /// mod sets `Count=`.
    fn from_slots(section: &IniSection, schemes: &[ColorSchemeEntry]) -> Self {
        let entry = |key: String, default: &str| {
            let name = section.read_name(&key, NAME_CAPACITY).unwrap_or(default);
            scheme_entry_by_name(schemes, name)
                .and_then(|entry| u8::try_from(entry).ok())
                .filter(|&entry| entry != crate::rules::house_colors::NO_REMAP.0)
                .unwrap_or_else(|| {
                    log::warn!("uimd.ini [Colors] {key}: [Colors] has no entry {name}");
                    MISSING_SCHEME_ENTRY
                })
        };
        let slot_entry = |slot: usize| {
            let default = DEFAULT_SLOT_SCHEMES
                .get(slot)
                .copied()
                .unwrap_or(DEFAULT_OBSERVER_SCHEME);
            entry(format!("Slot{}.ColorScheme", slot + 1), default)
        };
        let swatch = |slot: usize| {
            let key = format!("Slot{}.DisplayColor", slot + 1);
            let default = slot.checked_sub(RETAIL_COLOR_COUNT).map(|extra| {
                DEFAULT_EXTRA_SWATCHES
                    .get(extra)
                    .copied()
                    .unwrap_or([0xFF; 3])
            });
            section
                .read_int_fields_present(
                    &key,
                    NAME_CAPACITY,
                    default.unwrap_or_default().map(i32::from),
                )
                .map(|rgb| rgb.map(|channel| channel as u8))
                .or(default)
        };
        let mut mode = Self::VANILLA;
        let mut entries = [0; RETAIL_COLOR_COUNT + 1];
        for slot in 0..RETAIL_COLOR_COUNT {
            entries[slot] = slot_entry(slot);
            mode.slot_swatches[slot] = swatch(slot);
        }
        entries[RETAIL_COLOR_COUNT] =
            entry("Observer.ColorScheme".to_owned(), DEFAULT_OBSERVER_SCHEME);
        mode.slot_entries = Some(entries);
        let count = section
            .read_int("Count", RETAIL_COLOR_COUNT as i32)
            .clamp(RETAIL_COLOR_COUNT as i32, MAX_ARES_SLOTS as i32) as usize;
        for slot in RETAIL_COLOR_COUNT..count {
            mode.push_extra(slot_entry(slot));
            mode.slot_swatches[slot] = swatch(slot);
        }
        mode
    }

    /// Read the mode from one rules load. A listed name the rules `[Colors]`
    /// leaves out is appended to `schemes` from the built-in definitions, so
    /// every consumer of the scheme list sees it.
    pub fn from_ini(ini: &IniFile, schemes: &mut Vec<ColorSchemeEntry>) -> Self {
        let slots = ini.section(SLOT_SECTION);
        let mut mode = slots.map_or(Self::VANILLA, |slots| Self::from_slots(slots, schemes));
        let counted = slots.is_some_and(|slots| slots.read_name("Count", NAME_CAPACITY).is_some());
        let names = listed_names(ini)
            .or_else(|| listed_names(built_in()).filter(|_| !counted))
            .unwrap_or_default();
        // An extra colour that repeats one of YR's eight helps nobody tell two
        // players apart.
        let mut shown: Vec<usize> = mode
            .lobby_priorities()
            .map(|priority| mode.entry_for_priority(i32::from(priority)))
            .collect();
        // Appending to a list too short for the eight would put a built-in
        // colour where the priority table points.
        let rules_hold_the_eight = shown.iter().all(|&entry| entry < schemes.len());
        for name in names {
            if name.eq_ignore_ascii_case("none") || name.eq_ignore_ascii_case("<none>") {
                continue;
            }
            if usize::from(mode.extra_count) == MAX_EXTRA_COLORS {
                log::warn!(
                    "[{LIST_SECTION}] lists more than {MAX_EXTRA_COLORS} colours; {name} and later are ignored"
                );
                break;
            }
            let known = scheme_entry_by_name(schemes, &name);
            let entry = known.unwrap_or(schemes.len());
            // A house colour is a byte, and its top value means "no remap".
            let Some(entry_byte) = u8::try_from(entry)
                .ok()
                .filter(|&entry| entry != crate::rules::house_colors::NO_REMAP.0)
            else {
                log::warn!(
                    "[{LIST_SECTION}] {name}: [Colors] entry {entry} is past the last house colour"
                );
                continue;
            };
            if known.is_none() {
                let Some(scheme) = built_in_scheme(&name).filter(|_| rules_hold_the_eight) else {
                    log::warn!("[{LIST_SECTION}] names {name}, but [Colors] has no such entry");
                    continue;
                };
                schemes.push(scheme);
            }
            if shown.contains(&entry) {
                continue;
            }
            shown.push(entry);
            mode.push_extra(entry_byte);
        }
        mode
    }
}

#[cfg(all(test, tests_rules_o_z))]
mod tests {
    use super::*;

    /// The retail `[Colors]` entries YR's eight priorities select.
    const RETAIL_EIGHT: [usize; 8] = [1, 5, 10, 14, 6, 12, 8, 7];

    #[test]
    fn retail_rules_list_thirty_colours_none_black_white_or_grey() {
        let Some(rules) = crate::rules::retail_ini_fixture::retail_rulesmd_rules() else {
            return;
        };
        let mode = rules.skirmish_colors();
        let listed: Vec<u8> = mode.lobby_priorities().collect();
        assert_eq!(listed.len(), 30);
        assert_eq!(listed[..8], [0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(listed[8..], (9..=30).collect::<Vec<u8>>()[..]);
        assert!(!mode.is_lobby_priority(i32::from(OBSERVER_PRIORITY)));

        // YR's eight keep their entries; the extras follow the rules' own
        // [Colors] in list order, the first of them VeraBurgundy.
        let entries: Vec<usize> = listed
            .iter()
            .map(|&priority| mode.entry_for_priority(i32::from(priority)))
            .collect();
        assert_eq!(entries[..8], RETAIL_EIGHT);
        let first_extra = rules.color_schemes.len() - 22;
        assert_eq!(
            entries[8..],
            (first_extra..first_extra + 22).collect::<Vec<_>>()[..]
        );
        assert_eq!(rules.color_schemes[first_extra].name, "VeraBurgundy");
        assert_eq!(mode.scheme_index_for_priority(9), first_extra * 2 + 1);

        // Every listed colour has a hue a player can name: neither washed out
        // nor dark, and no two share an entry.
        for (index, &entry) in entries.iter().enumerate() {
            let scheme = &rules.color_schemes[entry];
            let [_, saturation, value] = scheme.hsv;
            assert!(
                saturation >= 100 && value >= 100,
                "{}: {:?}",
                scheme.name,
                scheme.hsv
            );
            assert!(
                !entries[..index].contains(&entry),
                "{} listed twice",
                scheme.name
            );
        }

        // 8 stays the observer's default and a priority past the list keeps
        // the native pass-through.
        assert_eq!(mode.entry_for_priority(8), 2);
        assert_eq!(mode.scheme_index_for_priority(31), 31);
    }

    #[test]
    fn a_rules_list_replaces_the_built_in_one_and_skips_what_it_cannot_show() {
        let mut text = String::from("[Colors]\n");
        for index in 0..15 {
            text.push_str(&format!("Stock{index}={index},200,200\n"));
        }
        // Mine is the rules' own entry 15; VeraTeal is a built-in name the
        // rules redefine as entry 16; VeraLime comes from the built-in file.
        text.push_str(
            "Mine=10,20,30\nVeraTeal=1,2,3\n\
             [SkirmishColors]\n1=Mine\n2=none\n3=NoSuchColour\n4=veralime\n\
             5=Stock5\n6=MINE\n7=VeraTeal\n",
        );
        let ini = IniFile::from_str(&text);
        let mut schemes = crate::rules::color_scheme::parse_color_schemes(&ini);
        let mode = SkirmishColorMode::from_ini(&ini, &mut schemes);

        // `none` and the unknown name are skipped, Stock5 is YR's red, and the
        // second Mine repeats the first.
        assert_eq!(
            mode.lobby_priorities().collect::<Vec<_>>()[8..],
            [9, 10, 11]
        );
        assert_eq!(mode.entry_for_priority(9), 15);
        assert_eq!(mode.entry_for_priority(10), 17);
        assert_eq!(mode.entry_for_priority(11), 16);
        assert_eq!(schemes.len(), 18);
        assert_eq!(schemes[17].name, "VeraLime");
        assert_eq!(schemes[17].hsv, [54, 255, 235]);
        assert_eq!(schemes[16].hsv, [1, 2, 3]);
        // Past the list, the native tail still answers.
        assert_eq!(mode.entry_for_priority(12), 6);

        assert_eq!(mode.next_lobby_priority(7), 9);
        assert_eq!(mode.next_lobby_priority(11), 0);
        assert_eq!(mode.next_lobby_priority(8), 0);
    }
}
