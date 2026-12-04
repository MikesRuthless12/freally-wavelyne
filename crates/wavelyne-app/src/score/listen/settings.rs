//! ⛔ **What live listening keeps on this machine** — `listen.json` in Wavelyne's data folder
//! (TASK-405; Handscore's `listen.json`, FR-165): ⛔ **numbers and names only, never a sound** —
//! the input lane chosen, A4 and the tuner's strings, each course's Listen and Monitor switches,
//! and each input's calibrated latency.
//!
//! ⚠ **The device is not here.** Handscore's standalone chose its own capture device; Wavelyne's
//! lessons hear the device Wavelyne records from, chosen in Settings ▸ Audio — so only the
//! lane of it is kept.
//!
//! ⛔⛔ **A file that cannot be read is never written over** (`store::read_document_whole`'s
//! rule): it reads as the defaults, and the next change is kept in memory and refused on disk
//! rather than replacing what is there.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use wavelyne_score::listen::tuner::{Strings, A4, A4_RANGE};

/// The file, in Wavelyne's data folder.
pub const FILE: &str = "listen.json";
/// ⛔ The most of the file ever read.
const MAX_FILE_BYTES: usize = 256 * 1024;
/// The format this build writes.
const VERSION: u32 = 1;
/// The highest lane a lesson listens to (1-based): every lane of the widest interface.
pub const MAX_CHANNEL: u16 = 64;
/// The most inputs whose latency is kept.
pub const MAX_LATENCIES: usize = 64;
/// The longest input key (`device:<name>#<lanes>@<rate>/<block>`).
const MAX_KEY: usize = 600;
/// The most courses a switch map holds.
pub const MAX_COURSES: usize = 64;

/// One input's latency, as a calibration measured it (FR-162).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Latency {
    /// The round trip, ms.
    pub ms: f32,
    /// The spread of the delays kept, ms.
    pub spread_ms: f32,
    /// How it was measured.
    pub method: Method,
    /// The day it was measured (days since 1970 in the learner's time zone).
    pub day: u32,
}

/// How a latency was measured (FR-162).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Method {
    /// A click looped back from the output to the input.
    #[serde(rename = "loop")]
    Loopback,
    /// The learner playing along with a click.
    PlayAlong,
}

/// What listening keeps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ListenSettings {
    /// The format's version.
    pub version: u32,
    /// The first lane listened to, from 1 (`None`: every lane, mixed).
    pub channel: Option<u16>,
    /// ⛔ Wavelyne's: that lane and the next as a stereo pair, mixed.
    pub pair: bool,
    /// A4 (Hz), within [`A4_RANGE`].
    pub a4: f32,
    /// Whose open strings the tuner names (`None`: only the note).
    pub strings: Option<Strings>,
    /// Listen switched on, per course (on, or not there).
    pub courses: BTreeMap<String, bool>,
    /// ⛔ Wavelyne's (TASK-400's answer): the lesson bar's Monitor switch, per course (on, or
    /// not there — off by default: a microphone must never feed back through the speakers).
    pub monitor: BTreeMap<String, bool>,
    /// Each input's calibrated latency, by its key.
    pub latency: BTreeMap<String, Latency>,
}

impl Default for ListenSettings {
    fn default() -> Self {
        Self {
            version: VERSION,
            channel: None,
            pair: false,
            a4: A4,
            strings: None,
            courses: BTreeMap::new(),
            monitor: BTreeMap::new(),
            latency: BTreeMap::new(),
        }
    }
}

/// Whether `id` is one of the lessons' courses.
pub fn is_course(id: &str) -> bool {
    wavelyne_score::lessons::course(id).is_some()
}

impl ListenSettings {
    /// Kept to its bounds: a lane out of range back to every lane, A4 out of range back to 440,
    /// a course no longer offered and a latency that is not a number dropped, the most kept.
    #[must_use]
    pub fn bounded(mut self) -> Self {
        self.channel = self.channel.filter(|c| (1..=MAX_CHANNEL).contains(c));
        self.pair &= self.channel.is_some();
        if !self.a4.is_finite() || !(A4_RANGE.0..=A4_RANGE.1).contains(&self.a4) {
            self.a4 = A4;
        }
        self.courses.retain(|id, on| *on && is_course(id));
        self.monitor.retain(|id, on| *on && is_course(id));
        self.latency.retain(|key, l| {
            key.chars().count() <= MAX_KEY
                && !key.chars().any(char::is_control)
                && l.ms.is_finite()
                && (0.0..=2_000.0).contains(&l.ms)
                && l.spread_ms.is_finite()
                && l.spread_ms >= 0.0
        });
        while self.latency.len() > MAX_LATENCIES && self.drop_oldest(None) {}
        self
    }

    /// `kept` kept for `input`: past the most kept, those measured longest ago let go.
    pub fn keep_latency(&mut self, input: &str, kept: Latency) {
        while self.latency.len() >= MAX_LATENCIES
            && !self.latency.contains_key(input)
            && self.drop_oldest(Some(input))
        {}
        self.latency.insert(input.to_owned(), kept);
    }

    /// The latency measured longest ago let go, never `but`'s: whether one was.
    fn drop_oldest(&mut self, but: Option<&str>) -> bool {
        let oldest = self
            .latency
            .iter()
            .filter(|(key, _)| Some(key.as_str()) != but)
            .min_by(|a, b| a.1.day.cmp(&b.1.day))
            .map(|(key, _)| key.clone());
        oldest.is_some_and(|key| self.latency.remove(&key).is_some())
    }

    /// What the page reads of them, `device` being the input Wavelyne has open (Handscore's
    /// shape, with Wavelyne's `pair` and `monitor`).
    #[must_use]
    pub fn view(&self, device: Option<&str>) -> Value {
        json!({
            "device": device,
            "channel": self.channel,
            "pair": self.pair,
            "a4": self.a4,
            "strings": self.strings,
            "courses": self.courses,
            "monitor": self.monitor,
            "latency": self.latency,
        })
    }
}

/// ⛔ **The settings, in memory and — with a folder — in `listen.json` there.**
pub struct Store {
    dir: Option<PathBuf>,
    held: Mutex<ListenSettings>,
    /// ⛔ The file was there and could not be read: it is never written over.
    unreadable: bool,
}

impl Store {
    /// The settings kept in `dir` (`None`: in memory only — the tests'), read now.
    #[must_use]
    pub fn at(dir: Option<PathBuf>) -> Self {
        let (held, unreadable) = match dir.as_deref() {
            None => (ListenSettings::default(), false),
            Some(dir) => match crate::store::read_document_whole_in(dir, FILE, MAX_FILE_BYTES) {
                Ok(None) => (ListenSettings::default(), false),
                Ok(Some(text)) => match serde_json::from_str::<ListenSettings>(&text) {
                    Ok(read) if read.version <= VERSION => (read.bounded(), false),
                    _ => (ListenSettings::default(), true),
                },
                Err(_) => (ListenSettings::default(), true),
            },
        };
        Self {
            dir,
            held: Mutex::new(held),
            unreadable,
        }
    }

    /// `f` over the settings, read only.
    pub fn with<R>(&self, f: impl FnOnce(&ListenSettings) -> R) -> R {
        f(&self.held.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// `f` over the settings, changed — then bounded and kept, in memory and in the file.
    /// ⚠ A file that could not be written leaves the change in memory for this session.
    pub fn update<R>(&self, f: impl FnOnce(&mut ListenSettings) -> R) -> R {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let answer = f(&mut held);
        *held = std::mem::take(&mut *held).bounded();
        held.version = VERSION;
        if let (Some(dir), false) = (self.dir.as_deref(), self.unreadable) {
            if let Ok(text) = serde_json::to_string_pretty(&*held) {
                let _ = crate::store::update_document_whole_in(dir, FILE, MAX_FILE_BYTES, |_| {
                    Some(text)
                });
            }
        }
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_read_back_within_their_bounds() {
        let mut settings = ListenSettings {
            channel: Some(0),
            pair: true,
            a4: 9_000.0,
            ..ListenSettings::default()
        };
        settings.courses.insert("piano".into(), true);
        settings.courses.insert("gone".into(), true);
        settings.monitor.insert("guitar".into(), false);
        settings.latency.insert(
            "device:Mic#1@48000/480".into(),
            Latency {
                ms: f32::NAN,
                spread_ms: 0.0,
                method: Method::Loopback,
                day: 1,
            },
        );
        let read = settings.bounded();
        assert_eq!(read.channel, None);
        assert!(!read.pair, "a pair needs its first lane");
        assert_eq!(read.a4, A4);
        assert_eq!(read.courses.keys().collect::<Vec<_>>(), ["piano"]);
        assert!(
            read.monitor.is_empty(),
            "off is not kept: it is the default"
        );
        assert!(read.latency.is_empty());
    }

    #[test]
    fn past_the_most_latencies_the_oldest_goes() {
        let measured = |day| Latency {
            ms: 10.0,
            spread_ms: 0.5,
            method: Method::Loopback,
            day,
        };
        let mut settings = ListenSettings::default();
        for i in 0..MAX_LATENCIES {
            settings
                .latency
                .insert(format!("device:Zoom {i}#1@48000/480"), measured(100));
        }
        settings.keep_latency("device:AudioBox#1@48000/480", measured(200));
        assert_eq!(settings.latency.len(), MAX_LATENCIES);
        assert!(settings.latency.contains_key("device:AudioBox#1@48000/480"));
    }
}
