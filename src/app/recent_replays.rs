//! The local match history. Its files outlive rotation of diagnostic segments.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::app::scenario_catalog::{ScenarioCatalog, network_map_title};
use crate::sim::replay::ReplayLog;
use crate::sim::scenario_session::ScenarioGameMode;

pub const AVAILABLE: bool = !cfg!(all(target_arch = "wasm32", target_os = "unknown"));
/// How many of the matches the game recorded itself are kept and listed.
pub const KEPT_MATCHES: usize = 20;
const HISTORY: &str = "recent";
const RECORDING: &str = "match.json.gz";
type SortKey = (u64, u64, u64);

#[derive(Default)]
pub struct ReplayPage {
    recent: Vec<RecentReplay>,
    result: Option<PathBuf>,
    playing: bool,
    watched: Option<PathBuf>,
}
impl ReplayPage {
    pub fn entries(&self) -> &[RecentReplay] {
        &self.recent
    }
    pub fn open(&mut self, maps: &ScenarioCatalog) {
        self.recent = list(Path::new(REPLAYS_DIR), maps);
    }
    pub fn close(&mut self) {
        self.recent.clear();
    }
    pub fn record_result(&mut self, replay: Option<PathBuf>) {
        self.result = replay;
    }
    pub fn result(&self) -> Option<&Path> {
        self.result.as_deref()
    }
    pub fn playing(&self) -> bool {
        self.playing
    }
    /// The replay that plays, by its file.
    pub fn watched(&self) -> Option<&Path> {
        self.watched.as_deref()
    }
    pub fn begin_watch(&mut self, replay: PathBuf) {
        self.playing = true;
        self.watched = Some(replay);
    }
    pub fn end_watch(&mut self) {
        self.playing = false;
        self.watched = None;
    }
}

pub const REPLAYS_DIR: &str = "replays";

pub struct RecentReplay {
    pub path: PathBuf,
    map: String,
    mode: ScenarioGameMode,
    seconds: u64,
    length: Option<u64>,
}

impl RecentReplay {
    #[cfg(any(test, feature = "test-support"))]
    pub fn for_test(path: &str) -> Self {
        Self {
            path: path.into(),
            map: String::new(),
            mode: ScenarioGameMode::Skirmish,
            seconds: 0,
            length: None,
        }
    }

    /// The table's columns: the date, the kind of match, the map and the
    /// length.
    pub fn columns(&self, strings: &crate::app::strings::Strings) -> [String; 4] {
        let mode = mode_label(self.mode, strings);
        [self.date(), mode, self.map.clone(), self.length()]
    }

    /// The day and time of the match, as this system writes them, to the
    /// minute.
    pub fn date(&self) -> String {
        crate::util::time::UNIX_EPOCH
            .checked_add(crate::util::time::Duration::from_secs(self.seconds))
            .map(crate::map::rmg::saved_seeds::system_time_to_file_time)
            .and_then(crate::util::native_file_time::format_file_time_parts)
            .map_or_else(String::new, |(date, time)| format!("{date} {}", to_the_minute(&time)))
    }

    pub fn mode(&self) -> ScenarioGameMode {
        self.mode
    }

    /// The map's name, as Choose Map lists it.
    pub fn map(&self) -> &str {
        &self.map
    }

    /// The match's minutes and seconds, where the file says.
    pub fn length(&self) -> String {
        self.length
            .map_or_else(String::new, |s| format!("{:02}:{:02}", s / 60, s % 60))
    }
}

/// A written time without its seconds, where they follow the minutes as
/// `:55` or `.55`.
fn to_the_minute(time: &str) -> String {
    let mut groups = 0;
    let mut last = ' ';
    for (at, ch) in time.char_indices() {
        if ch.is_ascii_digit() && !last.is_ascii_digit() {
            groups += 1;
            if groups == 3 && matches!(last, ':' | '.') {
                let rest = time[at..].trim_start_matches(|ch: char| ch.is_ascii_digit());
                return format!("{}{rest}", &time[..at - 1]);
            }
        }
        last = ch;
    }
    time.to_owned()
}

/// The name of a recording's map: this game's own for that file, else the one
/// the map in the recording gives itself (a launcher starts every match from
/// a file of the same name), else the file's.
fn map_title(path: &Path, file: &str, maps: &ScenarioCatalog) -> String {
    let file = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let title = maps
        .records()
        .iter()
        .find(|record| record.file_name.eq_ignore_ascii_case(file))
        .map(|record| record.display_name.clone())
        .or_else(|| ReplayLog::recorded_map_title(path))
        .filter(|title| !title.eq_ignore_ascii_case(file));
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    network_map_title(title.as_deref().unwrap_or_default().trim(), stem)
}

/// The word for the kind of match.
pub fn mode_label(mode: ScenarioGameMode, strings: &crate::app::strings::Strings) -> String {
    match mode {
        ScenarioGameMode::Skirmish => strings.label("GUI:Skirmish", "Skirmish"),
        ScenarioGameMode::Lan => "LAN".to_owned(),
        ScenarioGameMode::Wol => crate::i18n::tr("VERA:ReplayOnline"),
        _ => String::new(),
    }
}

pub fn records_mode(mode: ScenarioGameMode) -> bool {
    matches!(
        mode,
        ScenarioGameMode::Skirmish | ScenarioGameMode::Lan | ScenarioGameMode::Wol
    )
}

/// Whether `path` names a `.vrep` file, which holds a whole match.
pub fn is_packed(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("vrep"))
}

pub fn list(root: &Path, maps: &ScenarioCatalog) -> Vec<RecentReplay> {
    if !AVAILABLE {
        return Vec::new();
    }
    // A match writes one `.vrep` file. Older builds stored plain and
    // compressed segments, and a history copy that takes precedence over them.
    // A converted recording has any name, so its file time orders it.
    let mut imported: Vec<(SortKey, PathBuf)> = Vec::new();
    let mut candidates: BTreeMap<_, _> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let entry = entry.ok()?;
            if let Some(key) = segment_age(entry.file_name().to_str()?) {
                let file = entry.file_type().ok()?.is_file();
                return file.then(|| (key, entry.path()));
            }
            if is_packed(&entry.path()) {
                if entry.file_type().ok()?.is_file() {
                    let modified = entry
                        .metadata()
                        .ok()?
                        .modified()
                        .ok()?
                        .duration_since(std::time::UNIX_EPOCH)
                        .ok()?
                        .as_secs();
                    imported.push(((modified, 0, 0), entry.path()));
                }
            }
            None
        })
        .collect();
    candidates.extend(
        archives(&root.join(HISTORY))
            .into_iter()
            .map(|(key, directory)| (key, directory.join(RECORDING))),
    );
    let row = |((seconds, tick, n), path): (SortKey, PathBuf)| {
        let summary = ReplayLog::inspect(&path).ok()?;
        records_mode(summary.mode).then_some((
            (seconds, tick, n),
            RecentReplay {
                map: map_title(&path, &summary.map_name, maps),
                path,
                mode: summary.mode,
                seconds,
                length: summary.seconds,
            },
        ))
    };
    imported.sort();
    newest_first(
        candidates.into_iter().rev().filter_map(row),
        imported.into_iter().filter_map(row).collect(),
    )
}

/// The limit belongs to the automatic history, which comes newest first. A
/// packed recording is the player's own file and stays listed however many
/// matches follow it.
fn newest_first<T>(
    automatic: impl Iterator<Item = (SortKey, T)>,
    packed: Vec<(SortKey, T)>,
) -> Vec<T> {
    let mut rows = packed;
    rows.extend(automatic.take(KEPT_MATCHES));
    rows.sort_by_key(|row| std::cmp::Reverse(row.0));
    rows.into_iter().map(|(_, row)| row).collect()
}

fn archives(history: &Path) -> BTreeMap<SortKey, PathBuf> {
    std::fs::read_dir(history)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name();
            let key = segment_age(&format!("{}.json", name.to_str()?))?;
            let path = entry.path();
            (entry.file_type().ok()?.is_dir() && path.join(RECORDING).is_file())
                .then_some((key, path))
        })
        .collect()
}

/// The history directory an older version of the game kept for a diagnostic
/// segment. It still owns the segment's name.
pub fn archive_directory(diagnostic: &Path) -> Option<PathBuf> {
    Some(
        diagnostic
            .parent()?
            .join(HISTORY)
            .join(diagnostic.file_stem()?),
    )
}

#[cfg(all(test, tests_app_leaf))]
mod tests {
    use super::*;

    #[test]
    fn a_match_file_is_ordered_by_its_name() {
        assert_eq!(segment_age("replay_tick9_70.vrep"), Some((70, 9, 0)));
        assert_eq!(segment_age("replay_tick9_70_2.vrep"), Some((70, 9, 2)));
        assert_eq!(segment_age("replay_tick9_70.json.gz"), Some((70, 9, 0)));
        assert_eq!(segment_age("my match.vrep"), None);
        assert_eq!(segment_age("replay_tick9_70.map"), None);
    }

    #[test]
    fn a_match_is_dated_to_the_minute() {
        for (written, short) in [
            ("12:21:55 PM", "12:21 PM"),
            ("03:48:49", "03:48"),
            ("3.48.49", "3.48"),
            ("上午 3:48:49", "上午 3:48"),
            ("12:21", "12:21"),
            ("3시 48분 49초", "3시 48분 49초"),
        ] {
            assert_eq!(to_the_minute(written), short);
        }
    }

    #[test]
    fn a_map_no_name_is_known_for_goes_by_its_file() {
        let maps = ScenarioCatalog::from_records(Vec::new());
        let title = |file| map_title(Path::new("no recording.json"), file, &maps);
        assert_eq!(title("XMP32S8.MAP"), "XMP32S8");
        assert_eq!(title("maps\\My map.yrm"), "My map");
    }

    #[test]
    fn packed_recordings_are_listed_beside_the_automatic_ones() {
        let automatic = |seconds| ((seconds, 0, 0), format!("match{seconds}"));
        let packed = |seconds| ((seconds, 0, 0), format!("packed{seconds}"));
        let newest = KEPT_MATCHES as u64 + 1;
        let listed = newest_first(
            (1..=newest).rev().map(automatic),
            vec![packed(0), packed(newest - 5)],
        );
        assert_eq!(listed.len(), KEPT_MATCHES + 2);
        assert_eq!(listed[0], format!("match{newest}"));
        assert_eq!(listed[5], format!("packed{}", newest - 5));
        assert_eq!(listed[6], format!("match{}", newest - 5));
        assert!(!listed.contains(&"match1".to_owned()));
        assert_eq!(listed.last().unwrap(), "packed0");
    }
}

/// The `(unix_secs, tick, n)` order key of a
/// `replay_tick{tick}_{secs}[_{n}]` name, a `.vrep`, `.json` or `.json.gz`
/// file; None for any other file.
pub fn segment_age(name: &str) -> Option<(u64, u64, u64)> {
    let stem = name.strip_prefix("replay_tick")?;
    let stem = [".vrep", ".json.gz", ".json"]
        .iter()
        .find_map(|extension| stem.strip_suffix(extension))?;
    let mut parts = stem.split('_').map(|part| part.parse::<u64>().ok());
    let tick = parts.next()??;
    let secs = parts.next()??;
    let n = parts.next().unwrap_or(Some(0))?;
    parts.next().is_none().then_some((secs, tick, n))
}
