//! VERA's menu styles (`[VERA] MenuStyle=`) and the battle behind the menus
//! (`[VERA] MenuDemoMap=`), as the Options page lists them
//! (docs/menu-styles.md).
//!
//! Presentation only: neither setting reaches the simulation or the rules
//! digest. Classic, the default, is the retail shell gamemd draws.

/// How the front end's menus look outside a match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum MenuStyle {
    /// The retail 800x600 shell, scaled to fit the window at its own shape.
    #[default]
    Vanilla,
    /// Battle TV: the retail shell with its right-hand column at the
    /// window's right edge, the movie frame spread over the rest of a wide
    /// window, and the battle playing inside the RA2TS movie's television
    /// (`modern.rs`).
    BattleTv,
    /// VERA's Modern main menu, the way Generals opens: the battle fills the
    /// window inside a red steel frame with the game logo in the middle, and
    /// the first input brings in VERA's own panel of buttons under the logo
    /// (`app::frontend::modern_intro`, `app::frontend::modern_menu_render`).
    /// Single Player and Movies & Credits show the same way.
    Steel,
    /// Modern's menu panel and logo over VERA's animated radar instead of a
    /// battle: a neon map, a turning sweep, blips and pulses, the logo at
    /// the radar's middle (`render::radar_menu`).
    Radar,
}

impl MenuStyle {
    pub(crate) const ALL: [Self; 4] = [Self::Vanilla, Self::BattleTv, Self::Steel, Self::Radar];

    /// The `[VERA] MenuStyle=` value.
    pub(crate) const fn ini_value(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla",
            Self::BattleTv => "BattleTv",
            Self::Steel => "Steel",
            Self::Radar => "Radar",
        }
    }

    /// A value this build does not know reads as Vanilla, so a hand-edited
    /// INI never hides the retail menu. The styles' earlier names still
    /// read: `Classic` as Vanilla and `Modern` as Steel; `Widescreen`, the
    /// Classic widescreen style this build no longer has, as Battle TV,
    /// which keeps its layout and its battle.
    pub(crate) fn from_ini_value(value: &str) -> Self {
        let value = value.trim();
        if let Some((_, style)) = OLD_NAMES
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(value))
        {
            return *style;
        }
        Self::ALL
            .into_iter()
            .find(|style| style.ini_value().eq_ignore_ascii_case(value))
            .unwrap_or_default()
    }

    /// Whether the pages in the traditional layout (Skirmish, Options, the
    /// online pages, Campaign, the score pages) take a wide window's whole
    /// width (upstream's Widescreen Menus): always in VERA's own styles
    /// (Battle TV, Modern and Radar), and in Classic when
    /// `[VERA] WideMainMenu=` asks.
    pub(crate) const fn wide_menus(self, wide_main_menu: bool) -> bool {
        wide_main_menu || !matches!(self, Self::Vanilla)
    }

    /// Whether the movie-frame pages (main menu, Single Player, Movies &
    /// Credits) spread over a wide window: Battle TV and Modern.
    pub(crate) const fn spreads(self) -> bool {
        !matches!(self, Self::Vanilla)
    }

    /// Whether the menus are drawn over a battle (`frontend::menu_demo`)
    /// instead of the RA2TS movie. Classic is the retail menu; Radar draws
    /// its radar instead.
    pub(crate) const fn plays_battle(self) -> bool {
        !matches!(self, Self::Vanilla | Self::Radar)
    }

    /// Whether the main menu, Single Player and Movies & Credits put their
    /// buttons on Modern's panel under the game logo, which the first input
    /// brings in (`frontend::modern_intro`): Modern and Radar.
    pub(crate) const fn modern_panel(self) -> bool {
        matches!(self, Self::Steel | Self::Radar)
    }
}

/// The longest name a style's folder may have.
pub(crate) const MAX_PACK_NAME: usize = 32;

/// Whether `name` may be a style's folder: letters, digits, spaces, `-` and
/// `_`, so that a name read from a settings file can never leave `menus/`,
/// and not one of the built-in styles' own names.
pub(crate) fn pack_name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_PACK_NAME
        && name == name.trim()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b' ' | b'-' | b'_'))
        && !MenuStyle::ALL
            .iter()
            .any(|style| style.ini_value().eq_ignore_ascii_case(name))
        && !OLD_NAMES
            .iter()
            .any(|(old, _)| old.eq_ignore_ascii_case(name))
}

/// Names the built-in styles had before, which `[VERA] MenuStyle=` still
/// reads, and the style each now is.
const OLD_NAMES: [(&str, MenuStyle); 3] = [
    ("Classic", MenuStyle::Vanilla),
    ("Modern", MenuStyle::Steel),
    ("Widescreen", MenuStyle::BattleTv),
];

/// When the Modern main menu hides again and the logo comes back
/// (`[VERA] ModernHideMenu=`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum MenuHideAfter {
    /// The menu stays until a page opens.
    Never,
    After30,
    /// A minute without input.
    #[default]
    After60,
}

impl MenuHideAfter {
    const ALL: [Self; 3] = [Self::Never, Self::After30, Self::After60];

    /// The `[VERA] ModernHideMenu=` value.
    pub(crate) const fn ini_value(self) -> &'static str {
        match self {
            Self::Never => "Never",
            Self::After30 => "30",
            Self::After60 => "60",
        }
    }

    /// A value this build does not know reads as the default.
    pub(crate) fn from_ini_value(value: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|hide| hide.ini_value().eq_ignore_ascii_case(value.trim()))
            .unwrap_or_default()
    }

    /// How long the menu waits for input before it hides; `None` never.
    pub(crate) const fn duration(self) -> Option<std::time::Duration> {
        match self {
            Self::Never => None,
            Self::After30 => Some(std::time::Duration::from_secs(30)),
            Self::After60 => Some(std::time::Duration::from_secs(60)),
        }
    }
}

/// What plays behind the menus: nothing (the retail movie), VERA's own
/// Frontline and Invasion battles, an authored campaign mission, or a random battle the
/// computer fights.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum MenuBackground {
    #[default]
    Off,
    /// VERA's Frontline map: two armies fighting over a crossing, made for
    /// the menus (`vera-menu-frontline.map`, docs/menu-demo.md).
    Frontline,
    /// VERA's Invasion map: Soviet columns and paradrops assault an American
    /// city to Hell March 2 (`vera-menu-invasion.map`, docs/menu-demo.md).
    Invasion,
    /// Computer armies of random sides on a random map, the player watching.
    Random,
    /// A campaign record of `[Battles]` (`ALL1`, `SOV5`, `TUT1`), by its id.
    Mission(String),
    /// A map file of a mod's or the player's own (`Map:mybattle.map`),
    /// found as the game finds any map: in the selected mod's folder or the
    /// player's Maps folder. It plays as VERA's own battles do.
    Map(String),
    /// Several of the above, played in turn (`Frontline,Invasion,ALL5`):
    /// each time the battle on screen starts over, the next takes its place.
    List(Vec<MenuBackground>),
}

/// The most battles one `MenuDemoMap=` list names; the rest are left out.
pub(crate) const MAX_MENU_BACKGROUNDS: usize = 16;

impl MenuBackground {
    /// An empty value or `Off` keeps the retail menu; the campaign names
    /// stand for their first missions; anything else names a record, which
    /// the demo refuses at start when the campaign list lacks it. A comma
    /// separated value is a list played in turn; its empty and `Off` entries
    /// are left out, and a list of one is that battle.
    pub(crate) fn from_ini_value(value: &str) -> Self {
        if !value.contains(',') {
            return Self::single(value);
        }
        let mut items: Vec<Self> = value
            .split(',')
            .map(Self::single)
            .filter(|item| *item != Self::Off)
            .take(MAX_MENU_BACKGROUNDS)
            .collect();
        match items.len() {
            0 => Self::Off,
            1 => items.remove(0),
            _ => Self::List(items),
        }
    }

    fn single(value: &str) -> Self {
        let value = value.trim();
        // `Map:` and a file's name, which may be nothing but a name: no
        // folder in it, and a map's ending.
        if let Some(file) = value
            .get(..4)
            .filter(|prefix| prefix.eq_ignore_ascii_case("map:"))
            .map(|_| value[4..].trim())
        {
            let lower = file.to_ascii_lowercase();
            let named = !file.is_empty()
                && file.len() <= 64
                && !file.starts_with('.')
                && !file.contains(['/', '\\', ':'])
                && [".map", ".mpr", ".yrm"]
                    .iter()
                    .any(|end| lower.ends_with(end));
            return if named {
                Self::Map(file.to_owned())
            } else {
                Self::Off
            };
        }
        match value.to_ascii_lowercase().as_str() {
            "" | "off" | "no" | "0" | "none" => Self::Off,
            "frontline" => Self::Frontline,
            "invasion" => Self::Invasion,
            "random" => Self::Random,
            "allied" | "alliance" => Self::Mission("ALL1".to_owned()),
            "soviet" => Self::Mission("SOV1".to_owned()),
            "bootcamp" | "boot" => Self::Mission("TUT1".to_owned()),
            _ => Self::Mission(value.to_ascii_uppercase()),
        }
    }
}

#[cfg(all(test, tests_ui))]
mod tests {
    use super::{MenuBackground, MenuStyle, pack_name_ok};

    #[test]
    fn a_packs_name_can_never_leave_the_menus_folder_or_shadow_a_built_in_style() {
        for name in ["Blue", "My Style-2", "blue_hud"] {
            assert!(pack_name_ok(name), "{name}");
        }
        for name in [
            "",
            "..",
            "a/b",
            "a\\b",
            "C:x",
            " Blue",
            "steel",
            "Vanilla",
            "modern",
            "Classic",
            "RADAR",
            "Widescreen",
            "a-name-that-is-far-too-long-for-a-folder",
        ] {
            assert!(!pack_name_ok(name), "{name:?}");
        }
    }

    #[test]
    fn an_unknown_style_reads_as_the_retail_menu() {
        assert_eq!(MenuStyle::from_ini_value("modern"), MenuStyle::Steel);
        assert_eq!(MenuStyle::from_ini_value("Classic"), MenuStyle::Vanilla);
        assert_eq!(MenuStyle::from_ini_value("battletv"), MenuStyle::BattleTv);
        assert_eq!(MenuStyle::from_ini_value("RADAR"), MenuStyle::Radar);
        // The removed Classic widescreen keeps its layout and battle.
        assert_eq!(
            MenuStyle::from_ini_value(" Widescreen "),
            MenuStyle::BattleTv
        );
        assert_eq!(MenuStyle::from_ini_value(""), MenuStyle::Vanilla);
        assert_eq!(MenuStyle::from_ini_value("Fancy"), MenuStyle::Vanilla);
        for style in MenuStyle::ALL {
            assert_eq!(MenuStyle::from_ini_value(style.ini_value()), style);
        }
    }

    #[test]
    fn campaign_names_stand_for_their_first_missions() {
        let mission = |id: &str| MenuBackground::Mission(id.to_owned());
        assert_eq!(MenuBackground::from_ini_value("Allied"), mission("ALL1"));
        assert_eq!(MenuBackground::from_ini_value("soviet"), mission("SOV1"));
        assert_eq!(MenuBackground::from_ini_value("BootCamp"), mission("TUT1"));
        assert_eq!(MenuBackground::from_ini_value("all5"), mission("ALL5"));
        assert_eq!(
            MenuBackground::from_ini_value("Random"),
            MenuBackground::Random
        );
        assert_eq!(
            MenuBackground::from_ini_value(" frontline "),
            MenuBackground::Frontline
        );
        assert_eq!(
            MenuBackground::from_ini_value("INVASION"),
            MenuBackground::Invasion
        );
        // A list plays in turn; empty and Off entries drop out.
        let list = MenuBackground::from_ini_value(" frontline, ,Off,all5 ");
        assert_eq!(
            list,
            MenuBackground::List(vec![MenuBackground::Frontline, mission("ALL5")])
        );
        assert_eq!(
            MenuBackground::from_ini_value("Invasion,off"),
            MenuBackground::Invasion
        );
        // A map of a mod's or the player's own, by its file's name alone.
        let map = MenuBackground::from_ini_value("map: MyBattle.map ");
        assert_eq!(map, MenuBackground::Map("MyBattle.map".to_owned()));
        for bad in ["Map:", "Map:../x.map", "Map:a\\b.map", "Map:notes.txt"] {
            assert_eq!(
                MenuBackground::from_ini_value(bad),
                MenuBackground::Off,
                "{bad}"
            );
        }
        for off in ["", "  ", "Off", "no"] {
            assert_eq!(MenuBackground::from_ini_value(off), MenuBackground::Off);
        }
    }
}
