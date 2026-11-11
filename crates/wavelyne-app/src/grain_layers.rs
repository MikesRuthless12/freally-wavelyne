//! ⛔⛔ **WAVELYNE GRAIN LAYERS' FILES** — TASK-466 (Freally Stratum's plan, FR-018, FR-019,
//! FR-021): what its face shows of its eight layers, and the edits it makes to them.
//!
//! - **Taken from the explorer or the system's dialog**: through [`crate::samples`], the one
//!   road a file takes to a sampler — scanned, decoded off the lock, one undo step — with the
//!   **1 GiB budget** asked before it goes on ([`fits`]), so a file that would take the layers
//!   past it is refused in words and never put on. ⚠ Asked of its decoded length, so it is read
//!   (two minutes at most, `crate::samples::MAX_SECONDS`) before it is refused.
//! - **Found again when it moved** ([`find_again`]): a layer whose file is gone is looked for
//!   in the producer's own folders by its name, and taken only when its bytes hash the same —
//!   relink's own rule (`crate::relink`), never a guess by name.
//! - ⛔⛔ **Embedded in the project's own chunks** ([`chunks_for_save`], [`prime`]): a layer
//!   marked *inside the project* is written into the `.wavelyne` file as one `Audio` chunk of
//!   its decoded audio, keyed by its source's content hash, every save; opening the file puts
//!   it back in the app's decoded cache before anything asks the disk, so the project plays
//!   on a machine — or a profile — that never had the file. ⚠ The mark is the device's own data
//!   (`{"embed":[…]}`), so embedding is an undo step and makes the project unsaved. ⚠ A file
//!   written before this, or with nothing marked, has no such chunk and opens exactly as it
//!   did; a chunk this build cannot read is kept, byte for byte, as every unknown chunk is.
//! - **Its factory presets** ([`preset_gesture`]): the controls and the layers, one undo step.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use ts_rs::TS;

use wavelyne_dsp::devices::grain_layers::{bytes_for, controls, presets, MAX_BYTES};
use wavelyne_dsp::sample::SampleData;
use wavelyne_project::file::{ChunkKind, KeptChunk};
use wavelyne_project::id::{AudioSourceId, DeviceId, TrackId};
use wavelyne_project::op::OpKind;
use wavelyne_project::ops::Gesture;
use wavelyne_project::project::Project;
use wavelyne_project::track::{Device, Track};

use crate::arrangement::EditError;

/// The device's `type_id`.
pub const TYPE_ID: &str = "grain_layers";

/// ⛔ **The first bytes of an embedded layer's chunk** — and the version after them.
const MAGIC: &[u8; 8] = b"OSCGRAIN";
/// The layout this build writes.
const VERSION: u32 = 1;
/// Bytes before the samples: magic, version, hash, rate, frames.
const HEADER: usize = 8 + 4 + 32 + 4 + 8;

/// ⛔ **One layer, as the face shows it.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct GrainLayer {
    /// Its slot, `0 ..= 7`.
    pub slot: u32,
    /// The file on it, by the name the project keeps — `None`: empty, or the preset's.
    pub file: Option<String>,
    /// ⛔ Its file is not on this machine, and its audio is nowhere else either.
    pub missing: bool,
    /// ⛔ Marked to travel inside the project.
    pub embedded: bool,
    /// ⛔ No file of its own: the factory preset's layer sounds here.
    pub factory: bool,
    /// ⛔⛔ **Something sounds on it** — C6 (488.2): its own file's audio (on this machine, or
    /// held), else the factory preset's layer under it, which the device plays wherever it has
    /// no audio of its own. ⚠ A missing file with no factory layer under it sounds nothing, so
    /// the face's cross-section draws no layer there and weighs the others without it.
    pub sounds: bool,
    /// What it costs the budget, in bytes.
    #[ts(type = "number")]
    pub bytes: u64,
}

/// ⛔ **One factory preset**, for the menu.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct GrainPreset {
    /// Its stable id.
    pub id: String,
    /// What the menu calls it — a product's name, never translated.
    pub name: String,
}

/// ⛔⛔ **WHAT THE FACE DRAWS OF ITS LAYERS** — every slot, the budget, the preset.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct GrainLayersView {
    /// The eight layers, top to bottom.
    pub layers: Vec<GrainLayer>,
    /// ⛔ What they hold, in bytes.
    #[ts(type = "number")]
    pub used: u64,
    /// ⛔ The budget: 1 GiB.
    #[ts(type = "number")]
    pub limit: u64,
    /// The factory preset whose layers lie under the producer's own, if any.
    pub preset: Option<String>,
    /// Every factory preset.
    pub presets: Vec<GrainPreset>,
}

/// ⛔ **The device's own data**: which preset's layers lie under the files, and which layers
/// travel inside the project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    /// The factory preset, by id.
    pub factory: Option<String>,
    /// The slots marked to travel inside the project, ascending.
    pub embed: Vec<usize>,
}

impl Kept {
    /// ⛔ **Read from the device's state** — leniently: anything it cannot read is nothing.
    #[must_use]
    pub fn read(state: &[u8]) -> Self {
        let Ok(serde_json::Value::Object(read)) =
            serde_json::from_slice::<serde_json::Value>(state)
        else {
            return Self::default();
        };
        let factory = read
            .get("factory")
            .and_then(serde_json::Value::as_str)
            .filter(|id| presets::find(id).is_some())
            .map(str::to_owned);
        let mut embed: Vec<usize> = read
            .get("embed")
            .and_then(serde_json::Value::as_array)
            .map(|slots| {
                slots
                    .iter()
                    .filter_map(serde_json::Value::as_u64)
                    .filter_map(|slot| usize::try_from(slot).ok())
                    .filter(|slot| *slot < controls::LAYERS)
                    .collect()
            })
            .unwrap_or_default();
        embed.sort_unstable();
        embed.dedup();
        Self { factory, embed }
    }

    /// ⛔ **Written as the device reads it.**
    #[must_use]
    pub fn write(&self) -> Vec<u8> {
        let mut out = serde_json::Map::new();
        if let Some(id) = &self.factory {
            out.insert("factory".to_owned(), serde_json::Value::String(id.clone()));
        }
        if !self.embed.is_empty() {
            out.insert(
                "embed".to_owned(),
                serde_json::Value::Array(
                    self.embed
                        .iter()
                        .map(|slot| serde_json::Value::from(*slot as u64))
                        .collect(),
                ),
            );
        }
        serde_json::Value::Object(out).to_string().into_bytes()
    }
}

/// The Grain Layers `device` on `track`, or a sentence.
fn found(
    project: &Project,
    track: TrackId,
    device: DeviceId,
) -> Result<(&Track, &Device), EditError> {
    let held = project
        .track(track)
        .ok_or_else(|| "there is no such track".to_owned())?;
    let found = crate::plugins::stock_device_in(
        held,
        device,
        TYPE_ID,
        "that device is not Wavelyne Grain Layers",
    )?;
    Ok((held, found))
}

/// ⛔ The frames a source's file is decoded to — its own, past two minutes cut there.
fn decoded_frames(project: &Project, id: AudioSourceId) -> u64 {
    project.audio_source(id).map_or(0, |source| {
        source
            .frames
            .min(u64::from(source.sample_rate).saturating_mul(crate::samples::MAX_SECONDS))
    })
}

/// ⛔ What a factory layer costs: its four seconds at 48 kHz.
fn factory_bytes() -> u64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (presets::RATE * 4.0) as u64;
    bytes_for(frames)
}

/// ⛔ **Each slot's cost**, in bytes: its file's, else its factory layer's, else nothing.
fn costs(project: &Project, device: &Device, kept: &Kept) -> [u64; controls::LAYERS] {
    let preset = kept.factory.as_deref().and_then(presets::find);
    let mut costs = [0; controls::LAYERS];
    for (slot, cost) in costs.iter_mut().enumerate() {
        *cost = match device.samples.get(slot).copied().flatten() {
            Some(id) => bytes_for(decoded_frames(project, id)),
            None if preset.is_some_and(|preset| slot < preset.layers.len()) => factory_bytes(),
            None => 0,
        };
    }
    costs
}

/// ⛔⛔ **WHETHER A LAYER'S FILE IS ON THIS MACHINE** — R5-5 (488.2), SEC-F1's rule
/// (`SECURITY.md`): the path's SHAPE first (`peaks::is_local_file`, which touches nothing), and
/// only then the disk (`look`). ▶ The path came out of a `.wavelyne` file or a peer's operation,
/// and this asked `is_file()` of it straight away: on Windows the first `metadata` of
/// `\\host\share\x.wav` is an SMB request that hands the producer's NetNTLMv2 hash to whoever
/// named the share, so opening a hostile project's Grain Layers face sent it.
fn on_this_machine(path: &str, look: impl Fn(&Path) -> bool) -> bool {
    let path = Path::new(path);
    wavelyne_explorer::peaks::is_local_file(path) && look(path)
}

/// ⛔⛔ **THE FACE'S VIEW OF ITS LAYERS.** `held` says whether a source's audio is decoded on
/// this machine already (the app's cache) — a moved file whose audio is held is not missing.
///
/// # Errors
/// No such track or device, or not Grain Layers.
pub fn view(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    held: impl Fn(AudioSourceId) -> bool,
) -> Result<GrainLayersView, EditError> {
    let (_, device) = found(project, track, device)?;
    let kept = Kept::read(&device.state);
    let costs = costs(project, device, &kept);
    let preset = kept.factory.as_deref().and_then(presets::find);
    let layers = (0..controls::LAYERS)
        .map(|slot| {
            let source = device.samples.get(slot).copied().flatten();
            let record = source.and_then(|id| project.audio_source(id));
            let missing = source.is_some_and(|id| {
                !held(id)
                    && record
                        .and_then(|record| record.path.as_deref())
                        .is_none_or(|path| !on_this_machine(path, Path::is_file))
            });
            let covered = preset.is_some_and(|preset| slot < preset.layers.len());
            GrainLayer {
                slot: u32::try_from(slot).unwrap_or(u32::MAX),
                file: record.map(|record| record.name.clone()),
                missing,
                embedded: source.is_some() && kept.embed.contains(&slot),
                factory: source.is_none() && covered,
                // ⚠ Its own audio where it is had, else the preset's under it (the device's
                // `data`: its own, else the factory layer's).
                sounds: (source.is_some() && !missing) || covered,
                bytes: costs[slot],
            }
        })
        .collect();
    Ok(GrainLayersView {
        layers,
        used: costs.iter().sum(),
        limit: MAX_BYTES,
        preset: kept.factory,
        presets: presets::PRESETS
            .iter()
            .map(|preset| GrainPreset {
                id: preset.id.to_owned(),
                name: preset.name.to_owned(),
            })
            .collect(),
    })
}

/// ⛔⛔ **WHETHER A FILE OF `frames` FITS ON `slot` WITHIN THE BUDGET** — asked before a file
/// is taken: what the other layers hold, with this one's in place of the slot's.
///
/// # Errors
/// No such device or slot, or the sentence the face shows when it would not fit.
pub fn fits(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    slot: usize,
    frames: u64,
) -> Result<(), EditError> {
    let (_, device) = found(project, track, device)?;
    if slot >= controls::LAYERS {
        return Err("that layer is not there".to_owned());
    }
    let costs = costs(project, device, &Kept::read(&device.state));
    let others: u64 = costs
        .iter()
        .enumerate()
        .filter(|(at, _)| *at != slot)
        .map(|(_, cost)| cost)
        .sum();
    if others.saturating_add(bytes_for(frames)) > MAX_BYTES {
        return Err("that file would take the layers past their 1 GiB budget".to_owned());
    }
    Ok(())
}

/// ⛔⛔ **A FILE READ FOR A LAYER, PUT ON WITHIN THE BUDGET — ASKED AND DONE IN ONE HOLD** — C7
/// (488.2). `session` is the caller's one hold on the session, so the budget ([`fits`]) is asked
/// of the layers as they stand at the commit; the file goes on through the one road
/// ([`crate::samples::assign_gesture`], one undo step), and its audio is kept only once it has
/// landed (S4-3). ▶ The seam asked `fits` under one hold and committed under another, so two
/// picks racing onto two slots were each asked against the layers as they stood before either
/// landed, and together took them past their 1 GiB by a file.
///
/// # Errors
/// No such device or slot, the budget's sentence, or a refused commit.
pub fn put_on(
    session: &mut crate::session::Session,
    track: TrackId,
    device: DeviceId,
    slot: usize,
    prepared: crate::samples::Prepared,
    now: i64,
) -> Result<(), EditError> {
    let frames = u64::try_from(prepared.decoded.frames()).unwrap_or(u64::MAX);
    fits(session.project(), track, device, slot, frames)?;
    let (id, sample) = prepared.kept();
    let gesture =
        crate::samples::assign_gesture(session.project(), track, device, slot, vec![prepared])?;
    session
        .commit(gesture, now)
        .map_err(|error| error.to_string())?;
    crate::samples::remember(id, sample);
    Ok(())
}

/// ⛔⛔ **A FACTORY PRESET PUT ON — ONE UNDO STEP**: its controls, its layers (the device's own
/// data), and every slot emptied so the preset is heard as it was made. ⚠ Undo puts the files
/// back.
///
/// # Errors
/// No such device, or no such preset.
pub fn preset_gesture(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    id: &str,
) -> Result<Gesture, EditError> {
    let (held, _) = found(project, track, device)?;
    let preset = presets::find(id).ok_or_else(|| "there is no such preset".to_owned())?;
    let (kind, mut edits) = wavelyne_project::chain::set_params(held, device, preset.values())
        .ok_or_else(|| "that device cannot take those controls".to_owned())?;
    let kept = Kept {
        factory: Some(preset.id.to_owned()),
        embed: Vec::new(),
    };
    edits.push(
        wavelyne_project::chain::set_device_state(held, device, kept.write())
            .ok_or_else(|| "that device cannot keep its preset".to_owned())?,
    );
    edits.push(
        wavelyne_project::chain::set_device_samples(held, device, vec![None; controls::LAYERS])
            .ok_or_else(|| "that device cannot change its layers".to_owned())?,
    );
    Ok((kind, edits))
}

/// ⛔⛔ **A LAYER MARKED TO TRAVEL INSIDE THE PROJECT, OR NOT — ONE UNDO STEP.**
///
/// # Errors
/// No such device or slot, or a slot with no file of its own to embed.
pub fn embed_gesture(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    slot: usize,
    embed: bool,
) -> Result<Gesture, EditError> {
    let (held, found) = found(project, track, device)?;
    if slot >= controls::LAYERS {
        return Err("that layer is not there".to_owned());
    }
    if embed && found.samples.get(slot).copied().flatten().is_none() {
        return Err("that layer has no file of its own to keep".to_owned());
    }
    let mut kept = Kept::read(&found.state);
    kept.embed.retain(|at| *at != slot);
    if embed {
        kept.embed.push(slot);
        kept.embed.sort_unstable();
    }
    let edit = wavelyne_project::chain::set_device_state(held, device, kept.write())
        .ok_or_else(|| "that device cannot keep that".to_owned())?;
    Ok((OpKind::EditDeviceParam, vec![edit]))
}

/// ⛔ **An embedded layer's chunk**: its source's hash, rate and frames, then both lanes as
/// little-endian `f32` — the decoded audio itself, so reopening reads no decoder.
#[must_use]
pub fn encode(sha256: [u8; 32], data: &SampleData) -> Vec<u8> {
    let frames = data.frames();
    let mut out = Vec::with_capacity(HEADER + frames * 8);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&sha256);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let rate = data.source_rate().round().clamp(1.0, f64::from(u32::MAX)) as u32;
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(frames as u64).to_le_bytes());
    for lane in 0..2 {
        for sample in data.lane(lane) {
            out.extend_from_slice(&sample.to_le_bytes());
        }
    }
    out
}

/// ⛔⛔ **AN EMBEDDED LAYER, READ BACK** — or `None` for a chunk that is not one, or does not
/// hold what it says. ⛔ **Untrusted** (it is a file's): nothing is allocated from a length the
/// file claims before the claim is checked against the bytes really there.
#[must_use]
pub fn decode(payload: &[u8]) -> Option<([u8; 32], SampleData)> {
    if payload.len() < HEADER || &payload[..8] != MAGIC {
        return None;
    }
    let word = |at: usize| u32::from_le_bytes(payload[at..at + 4].try_into().unwrap_or([0; 4]));
    if word(8) != VERSION {
        return None;
    }
    let mut sha256 = [0; 32];
    sha256.copy_from_slice(&payload[12..44]);
    let rate = word(44);
    let frames = u64::from_le_bytes(payload[48..56].try_into().unwrap_or([0; 8]));
    if rate == 0 || rate > crate::samples::MAX_RATE {
        return None;
    }
    let body = payload.len() - HEADER;
    let frames = usize::try_from(frames)
        .ok()
        .filter(|frames| frames.checked_mul(8) == Some(body))?;
    let lane = |index: usize| -> Vec<f32> {
        payload[HEADER + index * frames * 4..HEADER + (index + 1) * frames * 4]
            .chunks_exact(4)
            .map(|bytes| f32::from_le_bytes(bytes.try_into().unwrap_or([0; 4])))
            .collect()
    };
    Some((
        sha256,
        SampleData::from_lanes(lane(0), lane(1), f64::from(rate)),
    ))
}

/// The chunk id an embedded layer is kept under: its hash's first four bytes.
fn chunk_id(sha256: &[u8; 32]) -> u32 {
    u32::from_le_bytes([sha256[0], sha256[1], sha256[2], sha256[3]])
}

/// Whether a kept chunk is an embedded layer's.
fn is_ours(chunk: &KeptChunk) -> bool {
    chunk.kind == ChunkKind::Audio && chunk.payload.starts_with(MAGIC)
}

/// ⛔⛔ **THE CHUNKS A SAVE WRITES** — every chunk the file held that is not an embedded layer,
/// byte for byte, then one for every layer marked to travel: encoded from its audio decoded
/// here (`decoded`), or — a layer whose file was never on this machine — the chunk the file
/// already held for it. ⚠ A layer no longer marked, or no longer on a slot, is not written.
#[must_use]
pub fn chunks_for_save(
    project: &Project,
    kept: &[KeptChunk],
    decoded: impl Fn(&Device) -> Vec<Option<Arc<SampleData>>>,
) -> Vec<KeptChunk> {
    let mut out: Vec<KeptChunk> = kept
        .iter()
        .filter(|chunk| !is_ours(chunk))
        .cloned()
        .collect();
    let mut written: Vec<[u8; 32]> = Vec::new();
    for track in project.tracks() {
        for device in &track.chain.devices {
            if !crate::plugins::is_stock(device, TYPE_ID) {
                continue;
            }
            let marked = Kept::read(&device.state).embed;
            if marked.is_empty() {
                continue;
            }
            let audio = decoded(device);
            for slot in marked {
                let Some(source) = device
                    .samples
                    .get(slot)
                    .copied()
                    .flatten()
                    .and_then(|id| project.audio_source(id))
                else {
                    continue;
                };
                if written.contains(&source.sha256) {
                    continue;
                }
                let payload = audio
                    .get(slot)
                    .cloned()
                    .flatten()
                    .map(|data| encode(source.sha256, &data))
                    .or_else(|| {
                        kept.iter()
                            .filter(|chunk| is_ours(chunk))
                            .find(|chunk| chunk.payload.get(12..44) == Some(&source.sha256[..]))
                            .map(|chunk| chunk.payload.clone())
                    });
                if let Some(payload) = payload {
                    out.push(KeptChunk {
                        kind: ChunkKind::Audio,
                        id: chunk_id(&source.sha256),
                        payload,
                    });
                    written.push(source.sha256);
                }
            }
        }
    }
    out
}

/// ⛔⛔ **AN OPENED FILE'S EMBEDDED LAYERS, PUT WHERE THE PLAYER LOOKS FIRST** — each chunk
/// decoded and handed to `remember` for every source with its hash, so not one disk read is
/// asked for it. ⚠ Answers how many sources were primed.
pub fn prime(
    project: &Project,
    chunks: &[KeptChunk],
    mut remember: impl FnMut(AudioSourceId, Arc<SampleData>),
) -> usize {
    let mut primed = 0;
    for chunk in chunks.iter().filter(|chunk| is_ours(chunk)) {
        let Some((sha256, data)) = decode(&chunk.payload) else {
            continue;
        };
        let data = Arc::new(data);
        for source in project
            .audio_sources()
            .filter(|source| source.sha256 == sha256)
        {
            remember(source.id, Arc::clone(&data));
            primed += 1;
        }
    }
    primed
}

/// ⛔ How many entries a search may look at, and how deep — relink's own bounds.
const MAX_VISITED: usize = crate::relink::MAX_VISITED;
const MAX_DEPTH: usize = crate::relink::MAX_DEPTH;
const MAX_HASHED: usize = crate::relink::MAX_HASHED;

/// ⛔⛔ **A MOVED LAYER'S FILE, FOUND AGAIN** in `roots` (the producer's own folders): a file of
/// the same name whose bytes hash to the source's own — or `None`. ⚠ Off every lock: it walks
/// the disk, within relink's bounds.
///
/// # Errors
/// No such device or slot, or a slot with no file.
pub fn find_again(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    slot: usize,
    roots: &[PathBuf],
) -> Result<Option<(AudioSourceId, PathBuf)>, EditError> {
    let (_, found) = found(project, track, device)?;
    let id = found
        .samples
        .get(slot)
        .copied()
        .flatten()
        .ok_or_else(|| "that layer has no file".to_owned())?;
    let source = project
        .audio_source(id)
        .ok_or_else(|| "that layer's file is not in the project".to_owned())?;
    let wanted = source
        .path
        .as_deref()
        .and_then(|path| Path::new(path).file_name())
        .map_or_else(
            || source.name.clone(),
            |name| name.to_string_lossy().into_owned(),
        )
        .to_lowercase();
    let sha256 = source.sha256;
    let mut visited = 0;
    let mut hashed = 0;
    let mut stack: Vec<(PathBuf, usize)> = roots.iter().map(|root| (root.clone(), 0)).collect();
    while let Some((folder, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            visited += 1;
            if visited > MAX_VISITED || hashed >= MAX_HASHED {
                return Ok(None);
            }
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if depth < MAX_DEPTH {
                    stack.push((path, depth + 1));
                }
            } else if kind.is_file() && entry.file_name().to_string_lossy().to_lowercase() == wanted
            {
                hashed += 1;
                if wavelyne_explorer::peaks::data_sha256(&path).ok().flatten() == Some(sha256) {
                    return Ok(Some((id, path)));
                }
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(frames: usize) -> SampleData {
        let left: Vec<f32> = (0..frames).map(|n| (n as f32 * 0.01).sin()).collect();
        let right: Vec<f32> = (0..frames).map(|n| (n as f32 * 0.02).cos()).collect();
        SampleData::from_lanes(left, right, 44_100.0)
    }

    #[test]
    fn an_embedded_layer_reads_back_as_it_was_written() {
        let data = tone(1_234);
        let payload = encode([7; 32], &data);
        let (sha, back) = decode(&payload).expect("it reads");
        assert_eq!(sha, [7; 32]);
        assert_eq!(back, data);
    }

    #[test]
    fn a_chunk_that_lies_about_its_length_is_refused_rather_than_read() {
        let mut payload = encode([1; 32], &tone(100));
        // ⛔ A claim of four billion frames over 800 bytes: refused, never allocated.
        payload[48..56].copy_from_slice(&u64::from(u32::MAX).to_le_bytes());
        assert!(decode(&payload).is_none());
        let mut short = encode([1; 32], &tone(100));
        short.truncate(short.len() - 3);
        assert!(decode(&short).is_none());
        assert!(decode(b"OSCGRAIN").is_none());
        assert!(decode(&[0; 80]).is_none());
        let mut wrong = encode([1; 32], &tone(10));
        wrong[8] = 9;
        assert!(decode(&wrong).is_none());
    }

    #[test]
    fn the_kept_state_reads_what_it_writes_and_nothing_it_cannot() {
        let kept = Kept {
            factory: Some("deep-time".to_owned()),
            embed: vec![0, 3],
        };
        assert_eq!(Kept::read(&kept.write()), kept);
        assert_eq!(Kept::read(b"{}"), Kept::default());
        assert_eq!(Kept::read(b"nonsense"), Kept::default());
        assert_eq!(
            Kept::read(br#"{"factory":"none-such","embed":[9,2,2,"x"]}"#),
            Kept {
                factory: None,
                embed: vec![2],
            }
        );
        // ⚠ What the device itself reads it as: the same preset.
        assert!(presets::find("deep-time").is_some());
    }

    /// ⛔⛔ **R5-5 (488.2): A LAYER'S PATH ON ANOTHER MACHINE IS NEVER ASKED ABOUT** — SEC-F1's
    /// rule (`peaks::is_local_file`, `SECURITY.md`).
    ///
    /// ▶ The face's view asked `is_file()` of every layer's path the cache did not hold, and that
    /// path comes out of a `.wavelyne` file or a peer's operation. On Windows the first
    /// `metadata` of `\\host\share\x.wav` is an SMB request the redirector authenticates on its
    /// own, so opening a hostile project's Grain Layers sent this producer's NetNTLMv2 hash to
    /// whoever named the share. ⚠ The probe stands in for the file system: it records every path
    /// it is asked about.
    #[test]
    fn a_layer_path_on_another_machine_is_never_asked_about() {
        for hostile in [
            r"\\attacker.example\share\layer.wav",
            r"\\?\UNC\attacker.example\share\layer.wav",
            r"\\.\PhysicalDrive0",
            "Samples/layer.wav",
        ] {
            let asked = std::cell::RefCell::new(Vec::new());
            let there = on_this_machine(hostile, |path| {
                asked.borrow_mut().push(path.to_path_buf());
                true
            });
            assert!(!there, "{hostile} was taken for a file on this machine");
            assert!(
                asked.borrow().is_empty(),
                "⛔ {hostile} reached the file system: {:?}",
                asked.borrow()
            );
        }
        // ⚠ The negative control: a local path IS asked about, or the probe proves nothing.
        let local = std::env::temp_dir().join("layer.wav");
        let asked = std::cell::Cell::new(0);
        assert!(on_this_machine(&local.to_string_lossy(), |_| {
            asked.set(asked.get() + 1);
            true
        }));
        assert_eq!(asked.get(), 1);
    }

    use crate::samples::Prepared;
    use crate::session::Session;
    use wavelyne_project::id::AuthorId;
    use wavelyne_project::template::Template;
    use wavelyne_project::track::TrackKind;
    use wavelyne_project::AudioSource;

    /// A session with a MIDI track holding Wavelyne Grain Layers: the track and the device.
    fn with_grain_layers() -> (Session, TrackId, DeviceId) {
        let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
        session
            .commit(
                wavelyne_project::ops::add_new_track(TrackKind::Midi, "Grains"),
                1,
            )
            .unwrap_or_else(|error| panic!("a track: {error}"));
        let track = session
            .project()
            .tracks()
            .into_iter()
            .find(|track| track.name == "Grains")
            .map(|track| track.id)
            .unwrap_or_else(|| panic!("the track is there"));
        let device = crate::plugins::stock_device(TYPE_ID)
            .unwrap_or_else(|| panic!("Grain Layers is a stock device"));
        let id = device.id;
        let held = session
            .project()
            .track(track)
            .unwrap_or_else(|| panic!("the track"))
            .clone();
        let gesture = wavelyne_project::chain::add_device(&held, device, 0)
            .unwrap_or_else(|error| panic!("it goes on a MIDI track: {error:?}"));
        session
            .commit(gesture, 2)
            .unwrap_or_else(|error| panic!("the device: {error}"));
        (session, track, id)
    }

    /// ⚠ A file's record and a little of its audio, as `samples::prepare` makes them — its
    /// record's `path`, `rate` and `frames` the test's to choose, so a layer can be missing or
    /// cost what the budget needs without a file of that size.
    fn prepared(path: Option<String>, rate: u32, frames: u64, sha: u8) -> Prepared {
        Prepared {
            source: AudioSource {
                id: wavelyne_project::AudioSourceId::new(),
                name: format!("layer-{sha}"),
                path,
                embedded: false,
                channels: 2,
                sample_rate: rate,
                frames,
                peaks_chunk: None,
                sha256: [sha; 32],
                need: None,
                recorded: false,
            },
            decoded: Arc::new(tone(1_000)),
        }
    }

    /// `file` onto `slot`, through the one road, committed.
    fn on(session: &mut Session, track: TrackId, device: DeviceId, slot: usize, file: Prepared) {
        let gesture =
            crate::samples::assign_gesture(session.project(), track, device, slot, vec![file])
                .unwrap_or_else(|error| panic!("the file goes on: {error}"));
        session
            .commit(gesture, 3)
            .unwrap_or_else(|error| panic!("committed: {error}"));
    }

    /// ⛔⛔ **C6 (488.2): A LAYER SOUNDS ONLY WHERE THE DEVICE HAS AUDIO FOR IT.**
    ///
    /// ▶ The face drew a layer wherever a file was named or a factory layer lay
    /// (`file !== null || factory`), so a layer whose file is gone, with no factory layer under it,
    /// stood in the cross-section and shifted every other layer's weight — though the device plays
    /// nothing there. ⚠ And a gone file over a factory layer DOES sound: the device plays the
    /// preset's layer wherever it has no audio of its own (`GrainLayers::data`).
    #[test]
    fn a_layer_sounds_only_where_the_device_has_audio_for_it() {
        let (mut session, track, device) = with_grain_layers();
        // ⚠ Ochre Voices lays five factory layers, on slots 0 to 4.
        let preset = preset_gesture(session.project(), track, device, "ochre-voices")
            .unwrap_or_else(|error| panic!("a preset: {error}"));
        session
            .commit(preset, 3)
            .unwrap_or_else(|error| panic!("committed: {error}"));
        let dir =
            std::env::temp_dir().join(format!("wavelyne-grain-sounds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|error| panic!("a folder: {error}"));
        let here = dir.join("here.wav");
        std::fs::write(&here, b"RIFF").unwrap_or_else(|error| panic!("a file: {error}"));
        let gone = |name: &str| Some(dir.join(name).to_string_lossy().into_owned());
        // Slot 0: a gone file over a factory layer. Slot 2: a file on this machine.
        // Slot 6: a gone file with nothing under it. Slots 1 and 7: no file, a factory layer or not.
        on(
            &mut session,
            track,
            device,
            0,
            prepared(gone("gone-0.wav"), 48_000, 1_000, 1),
        );
        on(
            &mut session,
            track,
            device,
            2,
            prepared(Some(here.to_string_lossy().into_owned()), 48_000, 1_000, 2),
        );
        on(
            &mut session,
            track,
            device,
            6,
            prepared(gone("gone-6.wav"), 48_000, 1_000, 3),
        );
        let view = view(session.project(), track, device, |_| false)
            .unwrap_or_else(|error| panic!("a view: {error}"));
        let sounds: Vec<bool> = view.layers.iter().map(|layer| layer.sounds).collect();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(view.layers[0].missing && view.layers[6].missing, "{view:?}");
        assert_eq!(
            sounds,
            [true, true, true, true, true, false, false, false],
            "⛔ which layers sound: {view:?}"
        );
    }

    /// ⛔⛔ **C7 (488.2): THE BUDGET IS ASKED UNDER THE HOLD THAT PUTS THE FILE ON.**
    ///
    /// ▶ The seam (`src-tauri/src/grain_layers.rs`' `put_on`) asked [`fits`] under one hold of
    /// the session and committed under another, so two picks racing onto two slots were each
    /// asked against the layers as they stood before either landed, and both went on, the layers
    /// a file past their 1 GiB. ⚠ The race itself is two window commands interleaving between
    /// two lock holds, which no test can schedule; what removes it is that the door which commits
    /// asks the budget itself, of the layers as they stand then. So: the layers one file from
    /// full, two files for two slots, each alone within the budget, through the door one after
    /// the other: the first goes on, and the second is refused and never put on.
    #[test]
    fn the_door_that_puts_a_layer_on_asks_the_budget_of_the_layers_as_they_stand() {
        let (mut session, track, device) = with_grain_layers();
        let file = bytes_for(1_000);
        // ⚠ Slot 0 holds all but a file and a half of the budget: the most frames that cost no
        // more (`bytes_for` only grows).
        let room = MAX_BYTES - file - file / 2;
        let (mut low, mut high) = (0_u64, 1_u64 << 40);
        while low + 1 < high {
            let mid = low + (high - low) / 2;
            if bytes_for(mid) <= room {
                low = mid;
            } else {
                high = mid;
            }
        }
        // ⚠ At the highest rate a file may have, so two minutes of it are past the frames asked.
        on(
            &mut session,
            track,
            device,
            0,
            prepared(None, crate::samples::MAX_RATE, low, 1),
        );
        assert!(fits(session.project(), track, device, 1, 1_000).is_ok());
        assert!(fits(session.project(), track, device, 2, 1_000).is_ok());

        put_on(
            &mut session,
            track,
            device,
            1,
            prepared(None, 48_000, 1_000, 2),
            4,
        )
        .unwrap_or_else(|error| panic!("the first file fits: {error}"));
        let refused = put_on(
            &mut session,
            track,
            device,
            2,
            prepared(None, 48_000, 1_000, 3),
            5,
        );
        let view = view(session.project(), track, device, |_| true)
            .unwrap_or_else(|error| panic!("a view: {error}"));
        assert_eq!(
            refused,
            Err("that file would take the layers past their 1 GiB budget".to_owned()),
            "⛔ the second file went on past the budget: {view:?}"
        );
        assert!(
            view.used <= view.limit,
            "⛔ the layers hold {} of {}",
            view.used,
            view.limit
        );
        assert!(
            view.layers[1].file.is_some() && view.layers[2].file.is_none(),
            "{view:?}"
        );
    }
}
