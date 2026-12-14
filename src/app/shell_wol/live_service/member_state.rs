//! The game's own room state for the other members' hourglass
//! (docs/en/lobby-protocol.md "Member fields and live updates"): `MapDownload`
//! while it downloads the room's map or rules, `Joining` while it loads into an
//! admitted match, sent only to a lobby that lists `room_member_fields`, and
//! only when the state changes.

use serde_json::json;

use super::LiveService;

impl LiveService {
    /// The sign-in's `room_member_fields`. A new session starts from no state.
    pub fn set_room_member_fields(&mut self, offered: bool) {
        self.room_member_fields = offered;
        self.reported_member_state = None;
    }

    /// Reports this game's room state when it changed. `loading` is a network
    /// match loading after the lobby admitted it.
    pub fn sync_member_state(&mut self, loading: bool) {
        let state = member_state(loading, self.maps.downloading());
        if !self.room_member_fields || state == self.reported_member_state {
            return;
        }
        self.reported_member_state = state;
        self.command("member_state", json!({ "state": state }));
    }
}

/// Loading wins: a match that loads has its map.
fn member_state(loading: bool, downloading: bool) -> Option<&'static str> {
    if loading {
        Some("Joining")
    } else if downloading {
        Some("MapDownload")
    } else {
        None
    }
}

#[cfg(all(test, tests_app_services))]
mod tests {
    use super::member_state;

    #[test]
    fn loading_wins_over_a_download_and_nothing_reports_none() {
        assert_eq!(member_state(true, true), Some("Joining"));
        assert_eq!(member_state(false, true), Some("MapDownload"));
        assert_eq!(member_state(false, false), None);
    }
}
