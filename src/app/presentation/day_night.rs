//! VERA's day/night cycle: an experiment, off unless `VERA20K_DAY_NIGHT` is set.
//!
//! Not gamemd. A day runs over the match's game frames and moves two things the
//! map's own lighting already has: the ambient of the profile every cell is lit
//! with (so lamps, lit buildings and radiation keep their added light and stand
//! out at night), and a colour over every Convert (warm at dawn and dusk, blue at
//! night). Both are applied by [`MatchLighting`](super::lighting::MatchLighting)
//! through the cells' own relight, like a map trigger's lighting change.
//! Presentation only: nothing reaches the simulation, a save's value authority,
//! the network or a replay, so players may differ without a desync.
//!
//! `VERA20K_DAY_NIGHT=<minutes>[,<start hour>]`: one day lasts `<minutes>` of game
//! time at normal speed (15 frames a second), starting at `<start hour>` (0..24,
//! default 12). Unset, empty or unparsable leaves the original picture.

use crate::map::lighting::{LightRgbKey, NEUTRAL_TIME_TINT};

/// Game frames a second at normal speed, for turning minutes into frames.
const FRAMES_PER_SECOND: f64 = 15.0;

/// One point of the day: the hour, the ambient scale and the colour, in
/// permille (1000 is the map as authored).
struct Key {
    hour: f64,
    ambient: f64,
    tint: [f64; 3],
}

/// The day, midnight to midnight; the last key wraps to the first.
const DAY: [Key; 8] = [
    Key {
        hour: 0.0,
        ambient: 380.0,
        tint: [560.0, 660.0, 1000.0],
    },
    Key {
        hour: 4.5,
        ambient: 400.0,
        tint: [600.0, 680.0, 980.0],
    },
    Key {
        hour: 6.5,
        ambient: 760.0,
        tint: [1080.0, 840.0, 760.0],
    },
    Key {
        hour: 9.0,
        ambient: 1000.0,
        tint: [1000.0, 1000.0, 1000.0],
    },
    Key {
        hour: 16.0,
        ambient: 1000.0,
        tint: [1000.0, 1000.0, 1000.0],
    },
    Key {
        hour: 18.5,
        ambient: 820.0,
        tint: [1160.0, 820.0, 620.0],
    },
    Key {
        hour: 20.0,
        ambient: 520.0,
        tint: [700.0, 680.0, 940.0],
    },
    Key {
        hour: 21.5,
        ambient: 400.0,
        tint: [580.0, 660.0, 1000.0],
    },
];

/// The lighting the cycle asks for at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DayLight {
    /// Permille of the map's ambient, in whole percent steps so a slow day
    /// relights the map a few times a second at most.
    pub ambient_permille: i32,
    /// Colour over every Convert, permille per channel, in steps of 10.
    pub tint: LightRgbKey,
}

impl DayLight {
    pub(crate) const NEUTRAL: Self = Self {
        ambient_permille: 1000,
        tint: NEUTRAL_TIME_TINT,
    };
}

/// The cycle's settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DayNight {
    frames_per_day: f64,
    start_hour: f64,
}

impl DayNight {
    /// The process's cycle from `VERA20K_DAY_NIGHT`, read once.
    pub(crate) fn from_env() -> Option<Self> {
        static ENV: std::sync::OnceLock<Option<DayNight>> = std::sync::OnceLock::new();
        *ENV.get_or_init(|| Self::parse(&std::env::var("VERA20K_DAY_NIGHT").ok()?))
    }

    fn parse(value: &str) -> Option<Self> {
        let mut parts = value.split(',').map(str::trim);
        let minutes: f64 = parts.next()?.parse().ok()?;
        if !(minutes.is_finite() && minutes > 0.0) {
            return None;
        }
        let start_hour = match parts.next() {
            Some(hour) => hour.parse::<f64>().ok().filter(|h| h.is_finite())?,
            None => 12.0,
        };
        Some(Self {
            frames_per_day: (minutes * 60.0 * FRAMES_PER_SECOND).max(1.0),
            start_hour: start_hour.rem_euclid(24.0),
        })
    }

    /// The hour (0..24) at game frame `tick`.
    pub(crate) fn hour(&self, tick: u64) -> f64 {
        (self.start_hour + tick as f64 / self.frames_per_day * 24.0).rem_euclid(24.0)
    }

    /// The lighting at game frame `tick`.
    pub(crate) fn light(&self, tick: u64) -> DayLight {
        light_at(self.hour(tick))
    }
}

/// The lighting at `hour`, eased between the two keys around it.
fn light_at(hour: f64) -> DayLight {
    let next = DAY.iter().position(|key| key.hour > hour).unwrap_or(0);
    let prev = (next + DAY.len() - 1) % DAY.len();
    let (a, b) = (&DAY[prev], &DAY[next]);
    let span = (b.hour - a.hour).rem_euclid(24.0);
    let t = if span > 0.0 {
        ((hour - a.hour).rem_euclid(24.0) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let t = t * t * (3.0 - 2.0 * t);
    let mix = |x: f64, y: f64| x + (y - x) * t;
    let ambient = (mix(a.ambient, b.ambient) / 10.0).round() as i32 * 10;
    let tint = std::array::from_fn(|i| (mix(a.tint[i], b.tint[i]) / 10.0).round() as i32 * 10);
    DayLight {
        ambient_permille: ambient,
        tint,
    }
}

#[cfg(all(test, tests_app_presentation))]
mod tests {
    use super::*;

    #[test]
    fn noon_is_the_authored_map_and_midnight_is_dark_blue() {
        assert_eq!(light_at(12.0), DayLight::NEUTRAL);
        let night = light_at(0.0);
        assert!(night.ambient_permille < 500);
        assert!(night.tint[2] > night.tint[0]);
    }

    #[test]
    fn the_day_wraps_past_midnight() {
        let late = light_at(23.99);
        let early = light_at(0.0);
        assert!((late.ambient_permille - early.ambient_permille).abs() <= 10);
    }

    #[test]
    fn settings_parse_minutes_and_start_hour() {
        let cycle = DayNight::parse("4,18").unwrap();
        assert_eq!(cycle.hour(0), 18.0);
        assert_eq!(cycle.hour(4 * 60 * 15 / 2), 6.0);
        assert!(DayNight::parse("0").is_none());
        assert!(DayNight::parse("abc").is_none());
    }
}
