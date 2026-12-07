//! ⛔⛔ **PRODUCER-DEFINED GROUPS OVER A DEVICE CHAIN** — TASK-102.
//!
//! ▶ **Owner, 2026-09-04:** *"you need to be able to group them together, save
//! the groups, delete them, add an effect to a group, etc., collapse them by
//! their groups, etc., just like Ableton"* — and, on the switch: *"when you
//! group the effects/plugins together that it's just one dot that fills and is
//! hollow when it is on and off for the entire group."*
//!
//! # ⛔ A group is a NAME OVER A RUN, not a box around one
//!
//! See [`crate::track::DeviceGroup`] for why membership beats nesting. What that
//! buys is written here as a rule: **a group's members are always contiguous.**
//!
//! ⚠ **Contiguity is not decoration.** A group is what a producer switches off
//! as one thing, and a group scattered through a chain — reverb, *EQ*, delay,
//! *compressor* — would switch off two devices with something else between them
//! that is still on. That is not a group; it is a multi-selection wearing a
//! header. ▶ So [`group_devices`] **moves the members together**, in one
//! operation, and every other function preserves the run.

use crate::id::DeviceId;
use crate::op::{Edit, OpKind};
use crate::ops;
use crate::project::Project;
use crate::track::{Device, DeviceGroup, DeviceGroupId, Track};
use crate::TrackId;

/// ⛔ **The most groups one chain may carry.**
///
/// ⚠ **A bound against a hostile `.wavelyne`, not a product rule** — the same
/// distinction `MAX_CHAIN_LENGTH` and `MAX_ROOTS_CARRIED` draw. A file claiming
/// ten thousand groups over a chain of eight is ten thousand headers to draw.
pub const MAX_GROUPS: usize = 64;

/// ⛔ **The longest a group's name may be.**
///
/// ⚠ Bounded for the reason a track's name is: it is drawn in a header a few
/// centimetres wide, and a megabyte of it in a project file is not a name.
pub const MAX_GROUP_NAME: usize = 64;

/// Why a grouping was refused, in the producer's terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupRefusal {
    /// There is no such track.
    NoSuchTrack,
    /// ⚠ A group of nothing, or of one device, is not a group.
    TooFew,
    /// The chain already carries [`MAX_GROUPS`].
    TooMany,
    /// ⛔ One of the devices named is not on this track.
    NotOnThisTrack,
    /// There is no such group.
    NoSuchGroup,
}

impl GroupRefusal {
    /// What the seam says. ⚠ A sentence rather than a key, like every other
    /// command error — the page's own refusals are drawn before the press.
    #[must_use]
    pub const fn message(&self) -> &'static str {
        match self {
            Self::NoSuchTrack => "that track is not there any more",
            Self::TooFew => "a group needs at least two devices",
            Self::TooMany => "that track already has as many groups as Wavelyne allows",
            Self::NotOnThisTrack => "one of those devices is not on that track",
            Self::NoSuchGroup => "that group is not there any more",
        }
    }
}

/// ⛔⛔ **THE NEXT FREE ID — ONE PAST ANYTHING THAT STILL NAMES ONE.**
///
/// ⚠ **Its own gate caught this.** The first version counted only the groups
/// that exist, so ungrouping and grouping again handed out the same id — and a
/// device left naming the old one, which a corrupt or hand-edited `.wavelyne` can
/// carry, would have been **silently absorbed into the new group**. ▶ Counting
/// the memberships as well makes that impossible: an id in use anywhere, by a
/// header or by a device, is never handed out again.
fn next_id(track: &Track) -> DeviceGroupId {
    let highest_group = track.device_groups.iter().map(|group| group.id).max();
    let highest_member = track
        .chain
        .devices
        .iter()
        .filter_map(|device| device.group)
        .max();
    highest_group
        .max(highest_member)
        .map_or(0, |highest| highest.saturating_add(1))
}

/// ⛔ **A name, trimmed and bounded.** ⚠ An empty one is refused by being
/// replaced rather than by refusing the whole gesture: a producer who pressed
/// *Group* meant to group something.
fn clean_name(name: &str) -> String {
    let trimmed = name.trim();
    let fallback = "Group";
    let chosen = if trimmed.is_empty() {
        fallback
    } else {
        trimmed
    };
    chosen.chars().take(MAX_GROUP_NAME).collect()
}

/// ⛔⛔ **GROUP THESE DEVICES, MOVING THEM TOGETHER** — TASK-102.
///
/// The members end up **contiguous**, in the order they had in the chain, at the
/// position of the earliest of them.
///
/// ⚠ **One `Gesture`, so it is one undo press.** A producer who groups four
/// devices and presses `Ctrl+Z` means *"not grouped"*, not *"un-move the last
/// one"*.
///
/// # Errors
/// [`GroupRefusal`], one variant per reason.
pub fn group_devices(
    project: &Project,
    track_id: TrackId,
    members: &[DeviceId],
    name: &str,
) -> Result<(OpKind, Vec<Edit>), GroupRefusal> {
    let track = project.track(track_id).ok_or(GroupRefusal::NoSuchTrack)?;
    if members.len() < 2 {
        return Err(GroupRefusal::TooFew);
    }
    if track.device_groups.len() >= MAX_GROUPS {
        return Err(GroupRefusal::TooMany);
    }
    for id in members {
        if !track.chain.devices.iter().any(|device| device.id == *id) {
            return Err(GroupRefusal::NotOnThisTrack);
        }
    }

    let id = next_id(track);
    let mut moved = track.clone();

    // ⛔ **The run lands where the FIRST member was.** Grouping must not move a
    // producer's devices further than it has to: everything before the earliest
    // member keeps its place, and everything after closes up behind the run.
    let at = moved
        .chain
        .devices
        .iter()
        .position(|device| members.contains(&device.id))
        .unwrap_or(0);

    let (mut taken, rest): (Vec<Device>, Vec<Device>) = moved
        .chain
        .devices
        .drain(..)
        .partition(|device| members.contains(&device.id));
    for device in &mut taken {
        device.group = Some(id);
    }

    let mut devices = rest;
    // ⚠ `at` counted positions in the ORIGINAL list; after the partition the
    // list is shorter, so it is clamped rather than trusted.
    let at = at.min(devices.len());
    for (offset, device) in taken.into_iter().enumerate() {
        devices.insert(at + offset, device);
    }
    moved.chain.devices = devices;

    moved.device_groups.push(DeviceGroup {
        id,
        name: clean_name(name),
        // ⚠ A group is born switched on: it is made of devices that were making
        // sound a moment ago.
        enabled: true,
        collapsed: false,
    });

    Ok(ops::replace_track(moved))
}

/// ⛔ **Take a group apart, leaving its devices exactly where they are.**
///
/// ⚠ **Ungrouping is not removing.** The devices keep their order, their state
/// and their own on/off switches; what goes is the header over them.
///
/// # Errors
/// [`GroupRefusal`].
pub fn ungroup(
    project: &Project,
    track_id: TrackId,
    group: DeviceGroupId,
) -> Result<(OpKind, Vec<Edit>), GroupRefusal> {
    let track = project.track(track_id).ok_or(GroupRefusal::NoSuchTrack)?;
    if !track.device_groups.iter().any(|held| held.id == group) {
        return Err(GroupRefusal::NoSuchGroup);
    }
    let mut changed = track.clone();
    for device in &mut changed.chain.devices {
        if device.group == Some(group) {
            device.group = None;
        }
    }
    changed.device_groups.retain(|held| held.id != group);
    Ok(ops::replace_track(changed))
}

/// ⛔ **Switch a whole group off, or back on** — the owner's one dot.
///
/// ⚠ **It writes the GROUP's switch and never the members'.** A producer who
/// switches a group off and on again gets back exactly what they had, including
/// the one device inside it they had bypassed on purpose.
///
/// # Errors
/// [`GroupRefusal`].
pub fn set_group_enabled(
    project: &Project,
    track_id: TrackId,
    group: DeviceGroupId,
    enabled: bool,
) -> Result<(OpKind, Vec<Edit>), GroupRefusal> {
    with_group(project, track_id, group, |held| held.enabled = enabled)
}

/// Fold a group, or unfold it.
///
/// # Errors
/// [`GroupRefusal`].
pub fn set_group_collapsed(
    project: &Project,
    track_id: TrackId,
    group: DeviceGroupId,
    collapsed: bool,
) -> Result<(OpKind, Vec<Edit>), GroupRefusal> {
    with_group(project, track_id, group, |held| held.collapsed = collapsed)
}

/// Rename a group.
///
/// # Errors
/// [`GroupRefusal`].
pub fn rename_group(
    project: &Project,
    track_id: TrackId,
    group: DeviceGroupId,
    name: &str,
) -> Result<(OpKind, Vec<Edit>), GroupRefusal> {
    let cleaned = clean_name(name);
    with_group(project, track_id, group, move |held| {
        held.name = cleaned.clone();
    })
}

/// ⛔ **Put a device that is already on the track INTO a group** — *"add an
/// effect to a group"*.
///
/// ⚠ **It moves the device to the end of the group's run**, because a group is
/// contiguous — see the module note. A device already in another group leaves
/// that one.
///
/// # Errors
/// [`GroupRefusal`].
pub fn add_to_group(
    project: &Project,
    track_id: TrackId,
    device: DeviceId,
    group: DeviceGroupId,
) -> Result<(OpKind, Vec<Edit>), GroupRefusal> {
    let track = project.track(track_id).ok_or(GroupRefusal::NoSuchTrack)?;
    if !track.device_groups.iter().any(|held| held.id == group) {
        return Err(GroupRefusal::NoSuchGroup);
    }
    let from = track
        .chain
        .devices
        .iter()
        .position(|held| held.id == device)
        .ok_or(GroupRefusal::NotOnThisTrack)?;

    let mut changed = track.clone();
    let mut moving = changed.chain.devices.remove(from);
    moving.group = Some(group);

    // ⚠ One past the last member of the run, in the list as it is NOW — the
    // removal above may have shifted it.
    let at = changed
        .chain
        .devices
        .iter()
        .rposition(|held| held.group == Some(group))
        .map_or(changed.chain.devices.len(), |last| last + 1);
    changed.chain.devices.insert(at, moving);

    Ok(ops::replace_track(changed))
}

/// ⛔ **Whether this device is silenced by the group it is in.**
///
/// ⚠ **The one place that question is answered**, so the mixer, the rack and the
/// bounce cannot disagree about it. ▶ Build Philosophy § 5.
#[must_use]
pub fn silenced_by_group(track: &Track, device: &Device) -> bool {
    device.group.is_some_and(|id| {
        track
            .device_groups
            .iter()
            .any(|group| group.id == id && !group.enabled)
    })
}

/// Applies a change to one group, as a whole-track replacement.
fn with_group(
    project: &Project,
    track_id: TrackId,
    group: DeviceGroupId,
    change: impl FnOnce(&mut DeviceGroup),
) -> Result<(OpKind, Vec<Edit>), GroupRefusal> {
    let track = project.track(track_id).ok_or(GroupRefusal::NoSuchTrack)?;
    let mut changed = track.clone();
    let held = changed
        .device_groups
        .iter_mut()
        .find(|held| held.id == group)
        .ok_or(GroupRefusal::NoSuchGroup)?;
    change(held);
    Ok(ops::replace_track(changed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::DeviceKind;
    use crate::track::{Domain, TrackKind};
    use crate::AuthorId;

    fn device(name: &str) -> Device {
        Device {
            id: DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: name.to_owned(),
            },
            domain: Domain::Audio,
            enabled: true,
            state: Vec::new(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        }
    }

    /// A project with one track carrying four audio devices.
    fn a_rack() -> (Project, TrackId, Vec<DeviceId>) {
        let mut project = Project::new(AuthorId::new(), "Groups", 0);
        let mut track = Track::new(TrackKind::Audio, "Drums");
        let devices: Vec<Device> = ["eq", "comp", "delay", "verb"]
            .iter()
            .map(|name| device(name))
            .collect();
        let ids: Vec<DeviceId> = devices.iter().map(|device| device.id).collect();
        track.chain.devices = devices;
        let track_id = track.id;
        project
            .commit(ops::add_track(track), 0)
            .expect("a track is addable");
        (project, track_id, ids)
    }

    fn chain_ids(project: &Project, track: TrackId) -> Vec<DeviceId> {
        project
            .track(track)
            .map(|track| track.chain.devices.iter().map(|d| d.id).collect())
            .unwrap_or_default()
    }

    #[test]
    fn a_group_of_two_names_a_run_and_is_one_undo() {
        let (mut project, track, ids) = a_rack();
        let before = project.log().len();

        let gesture = group_devices(&project, track, &[ids[0], ids[1]], "Front").expect("groups");
        project.commit(gesture, 0).expect("it applies");

        let held = project.track(track).expect("the track");
        assert_eq!(held.device_groups.len(), 1);
        assert_eq!(held.device_groups[0].name, "Front");
        assert!(held.device_groups[0].enabled, "a group is born switched on");
        assert_eq!(
            project.log().len(),
            before + 1,
            "grouping cost more than one undo press"
        );
    }

    #[test]
    fn the_members_end_up_contiguous_even_when_they_were_not() {
        // ⛔⛔ **The rule the whole module rests on.** A group scattered through
        // a chain would switch off two devices with something else between them
        // that is still on — which is not a group, it is a multi-selection
        // wearing a header.
        let (mut project, track, ids) = a_rack();

        // The first and the THIRD, with one between them.
        let gesture = group_devices(&project, track, &[ids[0], ids[2]], "Split").expect("groups");
        project.commit(gesture, 0).expect("it applies");

        let held = project.track(track).expect("the track");
        let positions: Vec<usize> = held
            .chain
            .devices
            .iter()
            .enumerate()
            .filter(|(_, device)| device.group.is_some())
            .map(|(at, _)| at)
            .collect();
        assert_eq!(positions, vec![0, 1], "the run is not contiguous");
        // ⚠ And nothing was lost on the way.
        assert_eq!(held.chain.devices.len(), 4);
    }

    #[test]
    fn a_group_of_one_is_refused_rather_than_made() {
        let (project, track, ids) = a_rack();
        assert_eq!(
            group_devices(&project, track, &[ids[0]], "Solo"),
            Err(GroupRefusal::TooFew)
        );
    }

    #[test]
    fn a_device_from_another_track_is_refused() {
        let (project, track, _) = a_rack();
        let stranger = DeviceId::new();
        assert_eq!(
            group_devices(&project, track, &[stranger, DeviceId::new()], "No"),
            Err(GroupRefusal::NotOnThisTrack)
        );
    }

    #[test]
    fn switching_a_group_off_does_not_touch_its_members_own_switches() {
        // ⚠ A producer who switches a group off and on again must get back the
        // one device inside it they had bypassed on purpose.
        let (mut project, track, ids) = a_rack();
        let gesture = group_devices(&project, track, &[ids[0], ids[1]], "Front").expect("groups");
        project.commit(gesture, 0).expect("it applies");

        // Bypass one member by hand.
        let mut with_bypass = project.track(track).expect("the track").clone();
        with_bypass.chain.devices[1].enabled = false;
        project
            .commit(ops::replace_track(with_bypass), 0)
            .expect("it applies");

        let id = project.track(track).expect("the track").device_groups[0].id;
        let off = set_group_enabled(&project, track, id, false).expect("switches");
        project.commit(off, 0).expect("it applies");
        let on = set_group_enabled(&project, track, id, true).expect("switches");
        project.commit(on, 0).expect("it applies");

        let held = project.track(track).expect("the track");
        assert!(held.chain.devices[0].enabled, "the first came back on");
        assert!(
            !held.chain.devices[1].enabled,
            "the member the producer had bypassed was switched back on"
        );
    }

    #[test]
    fn a_device_in_a_switched_off_group_is_silenced_by_it() {
        let (mut project, track, ids) = a_rack();
        let gesture = group_devices(&project, track, &[ids[0], ids[1]], "Front").expect("groups");
        project.commit(gesture, 0).expect("it applies");
        let id = project.track(track).expect("the track").device_groups[0].id;
        let off = set_group_enabled(&project, track, id, false).expect("switches");
        project.commit(off, 0).expect("it applies");

        let held = project.track(track).expect("the track");
        let silenced: Vec<bool> = held
            .chain
            .devices
            .iter()
            .map(|device| silenced_by_group(held, device))
            .collect();
        assert_eq!(
            silenced,
            vec![true, true, false, false],
            "the group's switch reached the wrong devices"
        );
    }

    #[test]
    fn ungrouping_keeps_every_device_and_its_order() {
        let (mut project, track, ids) = a_rack();
        let gesture = group_devices(&project, track, &[ids[0], ids[1]], "Front").expect("groups");
        project.commit(gesture, 0).expect("it applies");
        let order = chain_ids(&project, track);

        let id = project.track(track).expect("the track").device_groups[0].id;
        let apart = ungroup(&project, track, id).expect("ungroups");
        project.commit(apart, 0).expect("it applies");

        let held = project.track(track).expect("the track");
        assert!(held.device_groups.is_empty(), "the header survived");
        assert_eq!(chain_ids(&project, track), order, "the devices moved");
        assert!(
            held.chain
                .devices
                .iter()
                .all(|device| device.group.is_none()),
            "a device still names a group that is gone"
        );
    }

    #[test]
    fn adding_to_a_group_moves_the_device_into_the_run() {
        let (mut project, track, ids) = a_rack();
        let gesture = group_devices(&project, track, &[ids[0], ids[1]], "Front").expect("groups");
        project.commit(gesture, 0).expect("it applies");
        let id = project.track(track).expect("the track").device_groups[0].id;

        // The LAST device joins the group, which is at the front of the chain.
        let joined = add_to_group(&project, track, ids[3], id).expect("joins");
        project.commit(joined, 0).expect("it applies");

        let held = project.track(track).expect("the track");
        let grouped: Vec<usize> = held
            .chain
            .devices
            .iter()
            .enumerate()
            .filter(|(_, device)| device.group == Some(id))
            .map(|(at, _)| at)
            .collect();
        assert_eq!(grouped, vec![0, 1, 2], "the run is not contiguous any more");
        assert_eq!(
            held.chain.devices[2].id, ids[3],
            "it joined at the wrong end"
        );
    }

    #[test]
    fn a_name_is_trimmed_and_an_empty_one_becomes_a_name() {
        let (mut project, track, ids) = a_rack();
        let gesture = group_devices(&project, track, &[ids[0], ids[1]], "   ").expect("groups");
        project.commit(gesture, 0).expect("it applies");
        assert_eq!(
            project.track(track).expect("the track").device_groups[0].name,
            "Group"
        );
    }

    #[test]
    fn a_stale_membership_is_never_absorbed_by_a_new_group() {
        // ⛔⛔ **THIS TEST FOUND A REAL DEFECT IN ITS OWN MODULE.** `next_id`
        // counted only the groups that exist, so an id came back around — and a
        // device still naming the old one, which a corrupt or hand-edited
        // `.wavelyne` can carry, joined the new group without anybody asking.
        let (mut project, track, ids) = a_rack();
        let first = group_devices(&project, track, &[ids[0], ids[1]], "One").expect("groups");
        project.commit(first, 0).expect("it applies");
        let one = project.track(track).expect("the track").device_groups[0].id;

        // The header goes and ONE device is left naming it — the shape a file
        // written by something other than Wavelyne has.
        let mut stale = project.track(track).expect("the track").clone();
        stale.device_groups.clear();
        stale.chain.devices[0].group = Some(one);
        stale.chain.devices[1].group = None;
        project
            .commit(ops::replace_track(stale), 0)
            .expect("it applies");

        let second = group_devices(&project, track, &[ids[2], ids[3]], "Two").expect("groups");
        project.commit(second, 0).expect("it applies");

        let held = project.track(track).expect("the track");
        let two = held.device_groups[0].id;
        assert_ne!(one, two, "the id came back around");
        let members: Vec<DeviceId> = held
            .chain
            .devices
            .iter()
            .filter(|device| device.group == Some(two))
            .map(|device| device.id)
            .collect();
        assert_eq!(
            members,
            vec![ids[2], ids[3]],
            "a device with a stale membership was absorbed into the new group"
        );
    }
}
