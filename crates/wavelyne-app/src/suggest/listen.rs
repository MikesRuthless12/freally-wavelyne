//! ⛔⛔ **WHAT A CARD IS GIVEN, RENDERED** — TASK-420.
//!
//! ▶ A card suggests from **what it is given**: the sound arriving at it, before it does anything.
//! That is the track's part through the devices ahead of this one and nothing else — not its
//! strip's knobs, its fader, its pan, its group, its sends, the master, or any other track. So the
//! project is copied, the copy's track is cut down to exactly that and soloed, and the copy is
//! rendered offline through the product's one renderer (`bounce::render_streaming`) at
//! [`RATE`], whatever the session's rate: **the same mix renders the same samples**, so the same
//! suggestion comes back every time.
//!
//! ⛔ **The producer's project is never touched**: every edit here lands on the copy, which is
//! thrown away. ⚠ What is held is at most [`HELD_SECONDS`] of the part, **from where it starts
//! playing** (a part that comes in at the second chorus is heard from there, not as ninety
//! seconds of silence); the render stops there. A part's loudness is measured over all of it
//! ([`loudness`]), held nowhere.

use wavelyne_audio::mixer::Mixer;
use wavelyne_project::automation::AutomationTarget;
use wavelyne_project::id::DeviceId;
use wavelyne_project::op::OpKind;
use wavelyne_project::project::Project;
use wavelyne_project::track::{DeviceChain, StripFx};
use wavelyne_project::{ops, TrackId};

use crate::bounce::{self, BounceError, Plugins, Reading};
use crate::mixer::Projection;
use crate::playback::Playback;

/// ⛔ **The rate every suggestion listens at**, whatever the session's: the same mix, the same
/// samples, the same suggestion.
pub const RATE: u32 = 48_000;

/// [`RATE`] as the meters and the measurements take it.
#[allow(clippy::cast_precision_loss)]
pub const RATE_F32: f32 = RATE as f32;

/// ⛔ **The most of a part held and measured**, seconds, from where it starts playing.
pub const HELD_SECONDS: u32 = 90;

/// A sample under this (−100 dBFS) is not the part playing yet.
const STARTS_AT: f32 = 1e-5;

/// The sentence a render stopped on purpose ends with, never shown.
const ENOUGH: &str = "suggest: enough heard";

/// ⛔ **Where on a track to listen.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Point {
    /// What arrives at this device: the devices ahead of it, the strip at rest.
    Before(DeviceId),
    /// What leaves this device: the devices up to and with it, the strip at rest.
    After(DeviceId),
    /// What arrives at the strip's knobs: the whole chain, the strip at rest.
    Strip,
    /// ⛔ The part as the mix hears it before its fader: the chain and the strip as they are,
    /// its pan kept, its fader at 0 dB — what *Mix it for me* levels.
    Part,
}

/// ⛔ **A part, heard**: interleaving undone, at [`RATE`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    /// The left channel.
    pub left: Vec<f32>,
    /// The right channel.
    pub right: Vec<f32>,
}

/// ⛔⛔ **THE COPY, CUT DOWN TO WHAT `point` HEARS** — `None` when the track or the device is not
/// in the project. See the module note.
#[must_use]
pub fn isolate(project: &Project, track: TrackId, point: Point) -> Option<Project> {
    let held = project.track(track)?;
    let mut next = held.clone();
    let keep = match point {
        Point::Before(device) => next.chain.devices.iter().position(|d| d.id == device)?,
        Point::After(device) => next.chain.devices.iter().position(|d| d.id == device)? + 1,
        Point::Strip | Point::Part => next.chain.devices.len(),
    };
    next.chain.devices.truncate(keep);
    next.parent_id = None;
    next.sends.clear();
    next.muted = false;
    next.soloed = false;
    next.gain_db = 0.0;
    next.locked = false;
    let whole = matches!(point, Point::Part);
    if !whole {
        next.pan = 0.0;
        next.fx = StripFx::default();
    }
    // ⚠ Lanes that would move what was set at rest above: the fader always; the pan and the
    // strip's knobs too, unless the part is heard whole.
    next.automation.retain(|lane| match lane.target {
        AutomationTarget::Volume | AutomationTarget::Mute => false,
        AutomationTarget::Device { .. } | AutomationTarget::Send { .. } => true,
        _ => whole,
    });
    // ⚠ Without the producer's history (425.2, G-R5): the copy is cut, rendered and thrown away,
    // and nothing in it is ever undone.
    let mut copy = project.without_history();
    let mut edits = ops::replace_track(next).1;
    for (_, more) in [
        ops::set_master_gain(0.0),
        ops::set_master_pan(0.0),
        ops::set_master_granular(0.0),
        ops::set_master_chain(DeviceChain::default()),
    ] {
        edits.extend(more);
    }
    // ⚠ A copy that refuses its own cut is a copy nothing can be heard from.
    copy.commit((OpKind::EditProject, edits), 0).ok()?;
    Some(copy)
}

/// ⛔ **A project wired the way the application wires it**, at [`RATE`].
#[must_use]
pub fn wired(project: &Project) -> (Mixer, Projection) {
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(project, &mut mixer);
    let mut playback = Playback::new(RATE);
    playback.reproject(project);
    projection.wire_streams(project, &mut mixer, &playback);
    (mixer, projection)
}

/// ⛔⛔ **RENDER `project` (SOLOED ON `solo`, OR WHOLE) AND HOLD WHAT IT PLAYS** — at most
/// [`HELD_SECONDS`].
///
/// # Errors
/// [`BounceError`] — an empty arrangement, the graph's, the renderer's.
pub fn render(
    project: &Project,
    solo: Option<TrackId>,
    plugins: &mut dyn Plugins,
    report: crate::exporting::Permille<'_>,
) -> Result<Heard, BounceError> {
    let (mixer, projection) = wired(project);
    let most = (HELD_SECONDS * RATE) as usize;
    let mut heard = Heard {
        left: Vec::with_capacity(most.min(1 << 22)),
        right: Vec::with_capacity(most.min(1 << 22)),
    };
    let rendered = bounce::render_streaming(
        project,
        &mixer,
        &projection,
        RATE,
        solo,
        Reading::Audible,
        0,
        plugins,
        report,
        &mut |block| {
            // ⚠ Nothing held before the part's first sound: a part that starts late is heard
            // from where it starts.
            if heard.left.is_empty() && block.iter().all(|x| x.abs() < STARTS_AT) {
                return Ok(());
            }
            for frame in block.chunks_exact(2) {
                if heard.left.len() >= most {
                    return Err(BounceError::Write(ENOUGH.to_owned()));
                }
                heard.left.push(frame[0]);
                heard.right.push(frame[1]);
            }
            Ok(())
        },
    );
    match rendered {
        Ok(_) => Ok(heard),
        Err(BounceError::Write(why)) if why == ENOUGH => Ok(heard),
        Err(error) => Err(error),
    }
}

/// ⛔⛔ **WHAT `point` ON `track` MEASURES, OVER ALL OF IT** — [`isolate`], rendered soloed on
/// it to a meter as it goes (BS.1770-5), held nowhere: what *Mix it for me* levels a part by.
/// `None` when the track or the device is not in the project.
///
/// # Errors
/// [`BounceError`] — see [`render`].
pub fn loudness(
    project: &Project,
    track: TrackId,
    point: Point,
    plugins: &mut dyn Plugins,
) -> Result<Option<wavelyne_studio::loudness::LoudnessReport>, BounceError> {
    let Some(copy) = isolate(project, track, point) else {
        return Ok(None);
    };
    let (mixer, projection) = wired(&copy);
    let mut meter = wavelyne_studio::loudness::PrintMeter::new(RATE_F32);
    let (mut left, mut right) = (Vec::new(), Vec::new());
    bounce::render_streaming(
        &copy,
        &mixer,
        &projection,
        RATE,
        Some(track),
        Reading::Audible,
        0,
        plugins,
        crate::exporting::silent(),
        &mut |block| {
            crate::finalcheck::split(block, &mut left, &mut right);
            meter.push(&left, &right);
            Ok(())
        },
    )?;
    Ok(Some(meter.finish()))
}

/// ⛔⛔ **WHAT `point` ON `track` HEARS** — [`isolate`], then [`render`] soloed on it. `None`
/// when the track or the device is not in the project.
///
/// # Errors
/// [`BounceError`] — see [`render`].
pub fn listen(
    project: &Project,
    track: TrackId,
    point: Point,
    plugins: &mut dyn Plugins,
    report: crate::exporting::Permille<'_>,
) -> Result<Option<Heard>, BounceError> {
    let Some(copy) = isolate(project, track, point) else {
        return Ok(None);
    };
    render(&copy, Some(track), plugins, report).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::track::{Device, DeviceKind, Domain, Track, TrackKind};
    use wavelyne_project::AuthorId;

    fn stock(type_id: &str) -> Device {
        Device {
            id: DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: type_id.to_owned(),
            },
            domain: Domain::Audio,
            enabled: true,
            params: Vec::new(),
            group: None,
            preset_name: None,
            state: Vec::new(),
            latency_samples: 0,
            samples: Vec::new(),
        }
    }

    #[test]
    fn a_card_hears_the_devices_ahead_of_it_and_nothing_after() {
        let mut project = Project::new(AuthorId::nil(), "Isolated", 0);
        let mut track = Track::new(TrackKind::Audio, "Vox");
        let (first, second, third) = (stock("channel_strip"), stock("compressor"), stock("reverb"));
        let ids = (first.id, second.id, third.id);
        track.chain.devices = vec![first, second, third];
        track.gain_db = -9.0;
        track.pan = 0.5;
        track.fx.eq_low_db = 6.0;
        track.muted = true;
        let id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("the track is added");
        project
            .commit(ops::set_master_gain(-12.0), 2)
            .expect("the master moves");

        let before = isolate(&project, id, Point::Before(ids.1)).expect("isolated");
        let cut = before.track(id).expect("still there");
        assert_eq!(
            cut.chain.devices.iter().map(|d| d.id).collect::<Vec<_>>(),
            vec![ids.0]
        );
        assert!(!cut.muted);
        assert!(cut.gain_db.abs() < f32::EPSILON && cut.pan.abs() < f32::EPSILON);
        assert!(cut.fx.is_default());
        assert!(before.master_gain_db().abs() < f32::EPSILON);

        let after = isolate(&project, id, Point::After(ids.1)).expect("isolated");
        assert_eq!(after.track(id).expect("there").chain.devices.len(), 2);

        let part = isolate(&project, id, Point::Part).expect("isolated");
        let whole = part.track(id).expect("there");
        assert_eq!(whole.chain.devices.len(), 3);
        assert!(
            (whole.pan - 0.5).abs() < f32::EPSILON,
            "the part keeps its pan"
        );
        assert!(
            (whole.fx.eq_low_db - 6.0).abs() < f32::EPSILON,
            "and its knobs"
        );
        assert!(whole.gain_db.abs() < f32::EPSILON, "but not its fader");

        // ⛔ The producer's project is untouched.
        let original = project.track(id).expect("there");
        assert_eq!(original.chain.devices.len(), 3);
        assert!(original.muted);
        assert!((project.master_gain_db() + 12.0).abs() < f32::EPSILON);
        assert_eq!(isolate(&project, id, Point::Before(DeviceId::new())), None);
    }

    /// ⛔ 425.2 (G-R5): every render cut a copy of the WHOLE project — every operation the
    /// producer ever made among it — to throw it away. The copy carries none of that history:
    /// only its own cut, the same author's.
    #[test]
    fn the_copy_carries_none_of_the_producers_history() {
        let author = AuthorId::new();
        let mut project = Project::new(author, "Isolated", 0);
        let track = Track::new(TrackKind::Audio, "Vox");
        let id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("the track is added");
        // ⚠ Each its own gesture: further apart than one drag's frames.
        for (at, gain) in [(10_000, -12.0), (20_000, -9.0), (30_000, -6.0)] {
            project
                .commit(ops::set_master_gain(gain), at)
                .expect("the master moves");
        }
        assert_eq!(project.log().len(), 4);

        let copy = isolate(&project, id, Point::Part).expect("isolated");
        assert_eq!(
            copy.log().len(),
            1,
            "⛔ the producer's history came along with the copy"
        );
        assert_eq!(copy.author(), author);
        assert_eq!(project.log().len(), 4, "the producer's own is untouched");
    }
}
