//! ⛔⛔ **THE LESSON BAR'S MONITOR SWITCH** — TASK-405, TASK-400's answer (owner, 2026-11-04):
//! *a Monitor switch in the lesson bar, off by default (a mic can't feed back through
//! speakers), remembered per course; guitar and bass go through the stock amp while it is on.*
//!
//! ▶ Hearing yourself is Wavelyne's own monitoring, not a path of listening's: the lesson's
//! scratch project's instrument track has the input patched in and its monitor switched on —
//! so the learner hears it through that track's chain and fader, as a producer hears a vocal
//! through its track — and, for the guitar and the bass, the stock Wavelyne Guitar Amp put on the chain
//! after the instrument (`chains::GUITAR_AMP`, Phase M3's amp), taken off again when it goes
//! off. ⛔ **One `Operation`**, through the bridge's commit, on the lesson's own track only:
//! never a producer's project (`Listening::set_lesson_track` names the one track it may touch).

use wavelyne_project::id::DeviceId;
use wavelyne_project::track::{Domain, Track};

/// The stock Wavelyne Guitar Amp's type id (TASK-379) — `chains`' own, named once.
pub const AMP: &str = crate::chains::GUITAR_AMP;

/// Whether a course's monitored input goes through the stock amp: the guitar's and the bass's
/// (owner, 2026-11-04). ⚠ Not the classical guitar's: a nylon-string instrument heard dry.
#[must_use]
pub fn amped(course: &str) -> bool {
    matches!(course, "guitar" | "bass")
}

/// What switching monitoring made of a track.
#[derive(Clone, Debug, PartialEq)]
pub struct Routed {
    /// The track as it is to be.
    pub track: Track,
    /// The amp listening put on it, while it is on (to take off when it goes off).
    pub amp: Option<DeviceId>,
}

/// ⛔ **`track` with the input on lane `lane` (0-based) monitored — or not**: on, the input
/// patched and monitored, and — `amp` asked for, no Wavelyne Guitar Amp already on it — a stock amp put
/// after its instrument; off, the patch and the monitor let go, and the amp `added` (the one
/// listening put on) taken off. `None` when the amp could not be made (it always can: the
/// roster has it).
#[must_use]
pub fn routed(
    track: &Track,
    lane: u16,
    on: bool,
    amp: bool,
    added: Option<DeviceId>,
) -> Option<Routed> {
    let mut next = track.clone();
    if on {
        next.input.device_input = Some(lane);
        next.monitor = true;
        let has_amp = next.chain.devices.iter().any(|d| {
            matches!(&d.kind, wavelyne_project::track::DeviceKind::Stock { type_id } if type_id == AMP)
        });
        let mut put = added.filter(|id| next.chain.devices.iter().any(|d| d.id == *id));
        if amp && !has_amp {
            let device = crate::plugins::stock_device(AMP)?;
            let at = next
                .chain
                .devices
                .iter()
                .rposition(|d| d.domain != Domain::Audio)
                .map_or(0, |i| i + 1);
            put = Some(device.id);
            next.chain.devices.insert(at, device);
        }
        Some(Routed {
            track: next,
            amp: put,
        })
    } else {
        next.input.device_input = None;
        next.monitor = false;
        if let Some(id) = added {
            next.chain.devices.retain(|d| d.id != id);
        }
        Some(Routed {
            track: next,
            amp: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::track::TrackKind;

    fn instrument_track() -> Track {
        let mut track = Track::new(TrackKind::Midi, "Guitar");
        if let Some(guitar) = crate::plugins::stock_device(crate::chains::DRY_ELECTRIC) {
            track.chain.devices.push(guitar);
        }
        track
    }

    #[test]
    fn on_patches_monitors_and_amps_a_guitar_and_off_puts_it_back() {
        let track = instrument_track();
        assert!(!track.monitor, "a track never monitors by default");
        let on = routed(&track, 1, true, true, None).expect("routed");
        assert_eq!(on.track.input.device_input, Some(1));
        assert!(on.track.monitor);
        let amp = on.amp.expect("the amp put on");
        let types: Vec<_> = on
            .track
            .chain
            .devices
            .iter()
            .map(|d| match &d.kind {
                wavelyne_project::track::DeviceKind::Stock { type_id } => type_id.as_str(),
                _ => "hosted",
            })
            .collect();
        assert_eq!(
            types,
            [crate::chains::DRY_ELECTRIC, AMP],
            "after the instrument"
        );
        let off = routed(&on.track, 1, false, true, Some(amp)).expect("routed");
        assert_eq!(
            off.track.chain.devices.len(),
            1,
            "the amp it put on comes off"
        );
        assert!(!off.track.monitor);
        assert_eq!(off.track.input.device_input, None);
    }

    #[test]
    fn a_piano_is_monitored_dry_and_an_amp_already_there_is_left_alone() {
        let track = instrument_track();
        let dry = routed(&track, 0, true, false, None).expect("routed");
        assert_eq!(dry.amp, None);
        assert_eq!(dry.track.chain.devices.len(), 1);
        let mut amped_already = track.clone();
        amped_already
            .chain
            .devices
            .push(crate::plugins::stock_device(AMP).expect("the amp"));
        let on = routed(&amped_already, 0, true, true, None).expect("routed");
        assert_eq!(on.amp, None, "its own amp is not listening's to take off");
        assert_eq!(on.track.chain.devices.len(), 2);
        assert!(amped("guitar") && amped("bass") && !amped("classicalguitar") && !amped("piano"));
    }
}
