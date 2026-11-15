//! ⛔⛔ **What a project keeps for `Wavelyne Shaper` beyond its controls** — the chain's order,
//! every drawn curve (each kind's two lanes, each of its three bands) and the curve bank — and the
//! tables the audio thread reads them from (TASK-649).
//!
//! ▶ A control is a number and a curve is a list of points, so the curves travel in the device's
//! state block (`StockDevice::load_state`), as `Wavelyne Modelled Synth`'s drawn envelopes do:
//! plain JSON, refused whole when anything in it is unsound, never half-applied.
//!
//! ⚠ **An undrawn lane plays its kind's own default** (`shapes::default_a`/`default_b`), and an
//! undrawn band plays the band below it — so one curve drives all three bands until a band is
//! drawn on its own.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::controls::{KINDS, KIND_IDS};
use super::curve::{Curve, Point, Table};
use super::shapes;

/// Lanes per kind: A (every kind) and B (the second drawn control of five of them).
pub const LANES: usize = 2;
/// Bands per shaper.
pub const BANDS: usize = 3;
/// ⛔ The curve bank's slots — one per pitch class above C (C♯ to B); C itself restarts.
pub const BANK_SLOTS: usize = 11;
/// ⛔ The largest block read: every lane of every band of every kind at its most points, and a
/// full bank, fit in well under this; anything longer is refused before it is parsed.
pub const MAX_STATE_BYTES: usize = 512 * 1024;
/// The block's version. ⚠ A newer one is refused rather than half-read.
const STATE_VERSION: u32 = 1;

/// ⛔ **The chain's default order**: time and pitch first (they read the input's past), then the
/// tone (drive, crush, filter, comb), the noise, the level and place (volume, pan, width) and the
/// reverb last, so the volume gates the noise and the reverb hears everything.
pub const DEFAULT_ORDER: [usize; KINDS] = [4, 8, 7, 6, 3, 9, 5, 0, 1, 2, 10];

/// ⛔ **One slot of the curve bank**: a curve, and the shaper, lane and band it is loaded into
/// (`None`: every band).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BankSlot {
    /// Which kind.
    pub kind: usize,
    /// Which lane (0 is A).
    pub lane: usize,
    /// Which band, or every band.
    pub band: Option<usize>,
    /// The curve.
    pub curve: Curve,
}

/// ⛔ **Everything the state block holds**, decoded. ⚠ Large (every curve is a fixed array), so
/// it is kept boxed.
#[derive(Clone, Debug, PartialEq)]
pub struct ShaperState {
    /// The chain, first to last, as kinds.
    pub order: [usize; KINDS],
    /// Each kind's drawn curves, `[kind][lane][band]`; `None` plays the default.
    pub curves: [[[Option<Curve>; BANDS]; LANES]; KINDS],
    /// The bank.
    pub bank: [Option<BankSlot>; BANK_SLOTS],
}

impl Default for ShaperState {
    fn default() -> Self {
        Self {
            order: DEFAULT_ORDER,
            curves: [[[None; BANDS]; LANES]; KINDS],
            bank: [None; BANK_SLOTS],
        }
    }
}

impl ShaperState {
    /// ⛔ Whether anything in it is not the default — what a recipe line cannot carry.
    #[must_use]
    pub fn is_drawn(&self) -> bool {
        self.order != DEFAULT_ORDER
            || self.curves.iter().flatten().flatten().any(Option::is_some)
            || self.bank.iter().any(Option::is_some)
    }

    /// ⛔ **The curve band `band` of `kind`'s lane `lane` plays**: its own, else the band below's,
    /// else the kind's default.
    #[must_use]
    pub fn curve(&self, kind: usize, lane: usize, band: usize) -> Curve {
        let lanes = &self.curves[kind][lane];
        (0..=band.min(BANDS - 1))
            .rev()
            .find_map(|at| lanes[at])
            .unwrap_or_else(|| {
                if lane == 0 {
                    shapes::default_a(kind)
                } else {
                    shapes::default_b(kind)
                }
            })
    }
}

/// One curve as the block writes it.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct CurveJson {
    points: Vec<Point>,
}

/// One kind's lanes: each a band's curve, or none.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct LanesJson {
    a: Vec<Option<CurveJson>>,
    b: Vec<Option<CurveJson>>,
}

/// One bank slot as the block writes it.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct SlotJson {
    kind: String,
    #[serde(default)]
    lane: u8,
    #[serde(default)]
    band: Option<u8>,
    points: Vec<Point>,
}

/// ⛔ The whole block.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct StateJson {
    version: u32,
    #[serde(default)]
    order: Vec<String>,
    #[serde(default)]
    curves: BTreeMap<String, LanesJson>,
    #[serde(default)]
    bank: Vec<Option<SlotJson>>,
}

/// The kind an id names.
fn kind_of(id: &str) -> Option<usize> {
    KIND_IDS.iter().position(|known| *known == id)
}

/// ⛔⛔ **READ A STATE BLOCK — WHOLE, OR NOT AT ALL.** An empty block is the defaults. Anything
/// else must be this version's JSON, under [`MAX_STATE_BYTES`], every id one this build knows,
/// every curve sound ([`Curve::from_points`]); otherwise `None`, and the device keeps what it had.
/// ⚠ An order that leaves kinds out (a project from before they existed) gets them appended in
/// the default order; an order naming one twice is refused.
#[must_use]
pub fn decode(bytes: &[u8]) -> Option<Box<ShaperState>> {
    let mut state = Box::<ShaperState>::default();
    if bytes.is_empty() {
        return Some(state);
    }
    if bytes.len() > MAX_STATE_BYTES {
        return None;
    }
    let json: StateJson = serde_json::from_slice(bytes).ok()?;
    if json.version != STATE_VERSION {
        return None;
    }
    if !json.order.is_empty() {
        let mut seen = [false; KINDS];
        let mut order = [0_usize; KINDS];
        let mut count = 0;
        for id in &json.order {
            let kind = kind_of(id)?;
            if seen[kind] || count >= KINDS {
                return None;
            }
            seen[kind] = true;
            order[count] = kind;
            count += 1;
        }
        for kind in DEFAULT_ORDER {
            if !seen[kind] {
                order[count] = kind;
                count += 1;
            }
        }
        state.order = order;
    }
    for (id, lanes) in &json.curves {
        let kind = kind_of(id)?;
        for (lane, bands) in [&lanes.a, &lanes.b].into_iter().enumerate() {
            if bands.len() > BANDS {
                return None;
            }
            for (band, held) in bands.iter().enumerate() {
                if let Some(curve) = held {
                    state.curves[kind][lane][band] = Some(Curve::from_points(&curve.points)?);
                }
            }
        }
    }
    if json.bank.len() > BANK_SLOTS {
        return None;
    }
    for (at, held) in json.bank.iter().enumerate() {
        if let Some(slot) = held {
            let kind = kind_of(&slot.kind)?;
            let lane = usize::from(slot.lane);
            let band = slot.band.map(usize::from);
            if lane >= LANES || band.is_some_and(|band| band >= BANDS) {
                return None;
            }
            state.bank[at] = Some(BankSlot {
                kind,
                lane,
                band,
                curve: Curve::from_points(&slot.points)?,
            });
        }
    }
    Some(state)
}

/// ⛔ **Write a state block** — what [`decode`] reads back, exactly. ⚠ A state that is all
/// defaults is the empty block.
#[must_use]
pub fn encode(state: &ShaperState) -> Vec<u8> {
    if !state.is_drawn() {
        return Vec::new();
    }
    let lane_json = |bands: &[Option<Curve>; BANDS]| -> Vec<Option<CurveJson>> {
        let used = bands
            .iter()
            .rposition(Option::is_some)
            .map_or(0, |at| at + 1);
        bands[..used]
            .iter()
            .map(|held| {
                held.map(|curve| CurveJson {
                    points: curve.points().to_vec(),
                })
            })
            .collect()
    };
    let mut curves = BTreeMap::new();
    for (kind, lanes) in state.curves.iter().enumerate() {
        if lanes.iter().flatten().any(Option::is_some) {
            curves.insert(
                KIND_IDS[kind].to_owned(),
                LanesJson {
                    a: lane_json(&lanes[0]),
                    b: lane_json(&lanes[1]),
                },
            );
        }
    }
    let used = state
        .bank
        .iter()
        .rposition(Option::is_some)
        .map_or(0, |at| at + 1);
    let bank = state.bank[..used]
        .iter()
        .map(|held| {
            held.map(|slot| SlotJson {
                kind: KIND_IDS[slot.kind].to_owned(),
                #[allow(clippy::cast_possible_truncation)]
                lane: slot.lane as u8,
                #[allow(clippy::cast_possible_truncation)]
                band: slot.band.map(|band| band as u8),
                points: slot.curve.points().to_vec(),
            })
        })
        .collect();
    let json = StateJson {
        version: STATE_VERSION,
        order: state
            .order
            .iter()
            .map(|kind| KIND_IDS[*kind].to_owned())
            .collect(),
        curves,
        bank,
    };
    serde_json::to_vec(&json).unwrap_or_default()
}

/// ⛔⛔ **Every table the audio thread reads**, built whole off it from a [`ShaperState`] and
/// swapped in whole: each kind's lanes and bands, and the bank's slots.
#[derive(Clone, Debug)]
pub(crate) struct CurveSet {
    /// `[kind][lane][band]`, flattened.
    drawn: Box<[Table]>,
    /// ⛔ `[kind][lane][band]`, flattened: whether the band plays a curve somebody drew (its own or
    /// a band below's) rather than its kind's default.
    is_drawn: Box<[bool]>,
    /// The bank's slots.
    bank: Box<[Table]>,
}

impl CurveSet {
    /// ⛔ **The tables of `state`** — allocates, and fills about a hundred thousand cells: never on
    /// the audio thread.
    pub(crate) fn of(state: &ShaperState) -> Self {
        let mut drawn = vec![Table::flat(0.0); KINDS * LANES * BANDS].into_boxed_slice();
        let mut is_drawn = vec![false; KINDS * LANES * BANDS].into_boxed_slice();
        for kind in 0..KINDS {
            for lane in 0..LANES {
                for band in 0..BANDS {
                    let at = (kind * LANES + lane) * BANDS + band;
                    drawn[at].fill(&state.curve(kind, lane, band));
                    is_drawn[at] = state.curves[kind][lane][..=band]
                        .iter()
                        .any(Option::is_some);
                }
            }
        }
        let mut bank = vec![Table::flat(1.0); BANK_SLOTS].into_boxed_slice();
        for (table, slot) in bank.iter_mut().zip(&state.bank) {
            if let Some(slot) = slot {
                table.fill(&slot.curve);
            }
        }
        Self {
            drawn,
            is_drawn,
            bank,
        }
    }

    /// Kind `kind`'s lane `lane`, band `band`, as drawn.
    #[inline]
    pub(crate) fn drawn(&self, kind: usize, lane: usize, band: usize) -> &Table {
        &self.drawn[(kind * LANES + lane) * BANDS + band]
    }

    /// ⛔ Whether kind `kind`'s lane `lane`, band `band`, plays a drawn curve rather than its kind's
    /// default ([`ShaperState::curve`]).
    #[inline]
    pub(crate) fn is_drawn(&self, kind: usize, lane: usize, band: usize) -> bool {
        self.is_drawn[(kind * LANES + lane) * BANDS + band]
    }

    /// Bank slot `slot`.
    #[inline]
    pub(crate) fn bank(&self, slot: usize) -> &Table {
        &self.bank[slot.min(BANK_SLOTS - 1)]
    }
}

/// ⛔ **The sixteen duck shapes' tables**, built once for the whole process — they are the same
/// for every instance.
pub(crate) fn duck_tables() -> &'static [Table] {
    static TABLES: OnceLock<Box<[Table]>> = OnceLock::new();
    TABLES.get_or_init(|| {
        (0..shapes::DUCKS)
            .map(|index| Table::of(&shapes::duck(index)))
            .collect()
    })
}
