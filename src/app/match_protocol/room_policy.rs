//! A VERA game room's room policy (docs/en/lobby-protocol.md "Room policy",
//! lobby feature `room_policy`): how its guests accept the host's options and
//! whether the host's game starts the match by itself. The lobby only relays
//! and limits it; each game readies itself and the host's game sends `start`.
//!
//! Every wire field is optional and an unknown value is ignored: a missing
//! one keeps the game's behaviour from before the feature, [`RoomPolicy::LEGACY`],
//! where every guest accepts by itself. A LAN room carries only its host's
//! Auto-ready switch ([`RoomPolicy::lan`]).

use serde_json::Value;

/// How a guest's game accepts the host's options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadyMode {
    /// The player presses Accept (the ready star on its own row).
    Manual,
    /// The game accepts each options revision as soon as it can.
    Auto,
    /// The same after `ready_delay_s`, unless the player declined first.
    AutoDelay,
}

impl ReadyMode {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "manual" => Some(Self::Manual),
            "auto" => Some(Self::Auto),
            "auto_delay" => Some(Self::AutoDelay),
            _ => None,
        }
    }

    pub fn wire(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Auto => "auto",
            Self::AutoDelay => "auto_delay",
        }
    }

    /// Whether the guest's game accepts without the player.
    pub fn automatic(self) -> bool {
        !matches!(self, Self::Manual)
    }
}

/// Whether a guest that was ready re-sends its ready for a new revision
/// without asking the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeepReady {
    /// Every new revision takes the ready back, as gamemd's own rooms do.
    Never,
    /// Only after a change the game counts as minor: one the material-change
    /// test (`0x005E3D10`) passes over.
    Minor,
    Always,
}

impl KeepReady {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "never" => Some(Self::Never),
            "minor" => Some(Self::Minor),
            "always" => Some(Self::Always),
            _ => None,
        }
    }
}

/// The ranges docs/en/lobby-protocol.md gives; a lobby may allow less.
pub const READY_DELAY_MAX: u8 = 30;
pub const AUTO_START_MAX: u8 = 10;

/// One room's policy, as far as a game acts on it. The ready reminder
/// (`ready_timeout_s`, `timeout_action`) is the lobby's alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomPolicy {
    pub ready_mode: ReadyMode,
    /// The `auto_delay` wait, in seconds.
    pub ready_delay_s: u8,
    pub keep_ready: KeepReady,
    /// The host's countdown after `start_due`; 0 is off.
    pub auto_start_s: u8,
    /// The server fixed `ready_mode` for this room: the host may not change it.
    pub ready_mode_locked: bool,
}

impl Default for RoomPolicy {
    fn default() -> Self {
        Self::LEGACY
    }
}

impl RoomPolicy {
    /// A game's behaviour before room policy: every guest accepts by itself.
    pub const LEGACY: Self = Self {
        ready_mode: ReadyMode::Auto,
        ready_delay_s: 0,
        keep_ready: KeepReady::Never,
        auto_start_s: 0,
        ready_mode_locked: false,
    };

    /// A LAN room, whose host's options carry only Auto-ready.
    pub const fn lan(auto_ready: bool) -> Self {
        Self {
            ready_mode: if auto_ready {
                ReadyMode::Auto
            } else {
                ReadyMode::Manual
            },
            ..Self::LEGACY
        }
    }

    /// A policy object off the wire: each field it carries and this game
    /// knows, clamped; the rest as [`Self::LEGACY`]. `None` when it is not an
    /// object.
    pub fn parse(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        let mut policy = Self::LEGACY;
        if let Some(mode) = object
            .get("ready_mode")
            .and_then(Value::as_str)
            .and_then(ReadyMode::parse)
        {
            policy.ready_mode = mode;
        }
        if let Some(keep) = object
            .get("keep_ready")
            .and_then(Value::as_str)
            .and_then(KeepReady::parse)
        {
            policy.keep_ready = keep;
        }
        if let Some(delay) = seconds(object.get("ready_delay_s"), READY_DELAY_MAX) {
            policy.ready_delay_s = delay;
        }
        if let Some(start) = seconds(object.get("auto_start_s"), AUTO_START_MAX) {
            policy.auto_start_s = start;
        }
        policy.ready_mode_locked = object
            .get("locked")
            .and_then(Value::as_array)
            .is_some_and(|locked| locked.iter().any(|field| field == "ready_mode"));
        Some(policy)
    }

    /// Whether a guest that was ready at the last revision sends its ready
    /// again for a new one by itself. `material` is the material-change
    /// test's answer; `start_resolution` says the new revision only settles
    /// what the host's Start resolves (Random sides, colours and starts),
    /// which no keep setting takes back: gamemd's guests never accept the
    /// host's final options again, and the lobby's start needs their ready.
    pub fn keeps_ready(&self, material: bool, start_resolution: bool) -> bool {
        start_resolution
            || match self.keep_ready {
                KeepReady::Never => false,
                KeepReady::Minor => !material,
                KeepReady::Always => true,
            }
    }
}

/// A whole number of seconds in `0..=max`; a fraction rounds as the lobby
/// rounds it. Anything but a finite number is ignored.
fn seconds(value: Option<&Value>, max: u8) -> Option<u8> {
    let value = value?.as_f64().filter(|value| value.is_finite())?;
    Some(value.round().clamp(0.0, f64::from(max)) as u8)
}

/// What the sign-in answer's `room_policy_limits` allow, as far as this game
/// offers the host a choice: the ready modes it knows, and each room kind's
/// starting policy. Both lobbies send only `custom` and `ranked`: a Quick
/// Match room has no policy, and any other kind is ignored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomPolicyLimits {
    pub ready_modes: Vec<ReadyMode>,
    pub custom: RoomPolicy,
    pub ranked: RoomPolicy,
}

impl Default for RoomPolicyLimits {
    /// A lobby that offers the feature but sends no limits: every mode, and
    /// each kind as before the feature.
    fn default() -> Self {
        Self {
            ready_modes: vec![ReadyMode::Manual, ReadyMode::Auto, ReadyMode::AutoDelay],
            custom: RoomPolicy::LEGACY,
            ranked: RoomPolicy::LEGACY,
        }
    }
}

impl RoomPolicyLimits {
    /// The limits a lobby's sign-in offers: `None` unless its `features`
    /// list `room_policy`. Malformed parts fall back to [`Self::default`]'s.
    pub fn from_sign_in(features: &[String], limits: Option<&Value>) -> Option<Self> {
        if !features.iter().any(|feature| feature == "room_policy") {
            return None;
        }
        let mut parsed = Self::default();
        let Some(limits) = limits.and_then(Value::as_object) else {
            return Some(parsed);
        };
        if let Some(modes) = limits.get("ready_modes").and_then(Value::as_array) {
            parsed.ready_modes = modes
                .iter()
                .filter_map(Value::as_str)
                .filter_map(ReadyMode::parse)
                .collect();
        }
        if let Some(kinds) = limits.get("kinds") {
            for (name, kind) in [
                ("custom", &mut parsed.custom),
                ("ranked", &mut parsed.ranked),
            ] {
                if let Some(policy) = kinds.get(name).and_then(RoomPolicy::parse) {
                    *kind = policy;
                }
            }
        }
        Some(parsed)
    }

    /// Whether the host may switch Auto-ready on and off at all.
    pub fn offers_auto_ready(&self) -> bool {
        [ReadyMode::Auto, ReadyMode::Manual]
            .iter()
            .all(|mode| self.ready_modes.contains(mode))
    }
}

/// The room list's short form on a channel object, `policy:{ready_mode}`:
/// `None` when the lobby sends none or one this game does not know.
pub fn listed_ready_mode(policy: Option<&Value>) -> Option<ReadyMode> {
    policy?
        .get("ready_mode")?
        .as_str()
        .and_then(ReadyMode::parse)
}

#[cfg(all(test, tests_app_match))]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_policy_keeps_what_it_knows_and_falls_back_for_the_rest() {
        let policy = RoomPolicy::parse(&json!({
            "ready_mode": "auto_delay", "ready_delay_s": 99.6, "keep_ready": "sometimes",
            "auto_start_s": 2.4, "locked": ["ready_mode", "timeout_action"], "vote": true
        }))
        .unwrap();
        assert_eq!(policy.ready_mode, ReadyMode::AutoDelay);
        assert_eq!(policy.ready_delay_s, READY_DELAY_MAX);
        assert_eq!(policy.keep_ready, KeepReady::Never);
        assert_eq!(policy.auto_start_s, 2);
        assert!(policy.ready_mode_locked);
        // A newer game's mode, or no policy at all, is the old behaviour.
        let newer = RoomPolicy::parse(&json!({"ready_mode": "vote"})).unwrap();
        assert_eq!(newer, RoomPolicy::LEGACY);
        assert_eq!(RoomPolicy::parse(&json!("auto")), None);
    }

    #[test]
    fn limits_need_the_feature_and_survive_a_bad_part() {
        let limits = json!({"ready_modes": ["manual", "auto", "later"],
            "kinds": {"ranked": {"ready_mode": "manual", "locked": ["ready_mode"]}, "custom": 7}});
        assert_eq!(RoomPolicyLimits::from_sign_in(&[], Some(&limits)), None);
        let features = vec!["visit_lobby".to_owned(), "room_policy".to_owned()];
        let parsed = RoomPolicyLimits::from_sign_in(&features, Some(&limits)).unwrap();
        assert_eq!(parsed.ready_modes, [ReadyMode::Manual, ReadyMode::Auto]);
        assert!(parsed.offers_auto_ready());
        assert!(parsed.ranked.ready_mode_locked);
        assert_eq!(parsed.custom, RoomPolicy::LEGACY);
        assert_eq!(
            RoomPolicyLimits::from_sign_in(&features, None),
            Some(RoomPolicyLimits::default())
        );
        // What both lobbies send: no `quick_match` kind, and one sent anyway
        // changes nothing.
        let sent = json!({"ready_modes": ["manual", "auto", "auto_delay"],
            "kinds": {"custom": {"ready_mode": "auto"}, "ranked": {"ready_mode": "manual"}}});
        let without = RoomPolicyLimits::from_sign_in(&features, Some(&sent)).unwrap();
        assert_eq!(without.ranked.ready_mode, ReadyMode::Manual);
        let mut with = sent.clone();
        with["kinds"]["quick_match"] = json!({"ready_mode": "manual"});
        assert_eq!(RoomPolicyLimits::from_sign_in(&features, Some(&with)), Some(without));
    }

    #[test]
    fn keep_ready_follows_the_change_and_the_start_always_keeps() {
        let mut policy = RoomPolicy::LEGACY;
        assert!(!policy.keeps_ready(false, false));
        assert!(policy.keeps_ready(true, true));
        policy.keep_ready = KeepReady::Minor;
        assert!(policy.keeps_ready(false, false));
        assert!(!policy.keeps_ready(true, false));
        policy.keep_ready = KeepReady::Always;
        assert!(policy.keeps_ready(true, false));
    }
}
