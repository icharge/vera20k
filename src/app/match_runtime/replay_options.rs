//! What the replay menu remembers between replays: `[VERA] ReplayBar=`,
//! `ReplayHideControls=` and `ReplaySpeed=`. Client presentation only.

use super::frame_pacer::ReplaySpeed;

/// The player's choice between the two replay bars.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReplayBarStyle {
    /// Everything inside the command bar.
    #[default]
    Compact,
    /// A button on each tile of the command bar, the rest above it.
    Large,
}

impl ReplayBarStyle {
    pub const ALL: [Self; 2] = [Self::Compact, Self::Large];

    pub const fn ini_value(self) -> &'static str {
        match self {
            Self::Compact => "Compact",
            Self::Large => "Large",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReplayOptions {
    pub bar: ReplayBarStyle,
    /// The bar goes away while the replay plays and the pointer rests.
    pub hide_controls: bool,
    /// The speed a replay opens with.
    pub speed: ReplaySpeed,
}

impl ReplayOptions {
    /// Absent keeps the current value, and so does an unknown one.
    pub fn read(&mut self, name: &dyn Fn(&str) -> Option<String>) {
        let read = |key| name(key).map(|text| text.trim().to_owned());
        if let Some(text) = read("ReplayBar")
            && let Some(bar) = ReplayBarStyle::ALL
                .into_iter()
                .find(|bar| bar.ini_value().eq_ignore_ascii_case(&text))
        {
            self.bar = bar;
        }
        if let Some(text) = read("ReplaySpeed")
            && let Some(speed) = ReplaySpeed::ALL
                .into_iter()
                .find(|speed| speed.label().eq_ignore_ascii_case(&text))
        {
            self.speed = speed;
        }
    }
}
