//! ⛔⛔ **The sensitivity curve — where Smooth listens harder, and where it leaves alone**
//! (TASK-631).
//!
//! ▶ Up to [`MAX_NODES`] nodes drawn over the display, each one of eight shapes. Raising a region
//! makes detection keener there (a resonance needs to stand out less before it is cut); lowering
//! it makes detection gentler; a cut's stop band switches detection off. Each node has its own
//! stereo lean (only the first channel at −1, only the second at +1, both at 0) and can be
//! listened to on its own: what is removed inside its region, or the dry signal there.
//!
//! ⚠ **Data a control cannot hold**, so it travels through [`crate::device::StockDevice::load_state`]
//! as JSON — `{"version":1,"nodes":[{"on":true,"shape":"bell","hz":3150,"db":6,"q":1,
//! "slope":24,"focus":0,"listen":"off"}]}` — whole or refused. An empty block is a flat curve.
//!
//! ⚠ **Every shape is the crate's one filter core's own response** ([`crate::filter::Band`]),
//! read at a bin's frequency: the curve is a picture of familiar EQ shapes laid over the
//! detection, never a filter in the signal path.

use crate::filter::{butterworth_q, Band, Shape};

/// ⛔ The most nodes a curve holds.
pub const MAX_NODES: usize = 8;
/// ⛔ The lowest a node can take sensitivity, dB: a cut's stop band, where nothing is detected.
pub const FLOOR_DB: f64 = -48.0;
/// The highest a node can raise it, dB.
pub const CEILING_DB: f64 = 24.0;

/// What one node draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeShape {
    /// Nothing detected below the node (its slope, 12–48 dB/oct).
    LowCut,
    /// Raised or lowered below the node.
    LowShelf,
    /// Raised or lowered above the node.
    HighShelf,
    /// Nothing detected above the node.
    HighCut,
    /// Raised or lowered around the node.
    Bell,
    /// Detection kept to a band around the node.
    BandPass,
    /// Detection taken out of a band around the node.
    BandReject,
    /// Lower on one side of the node, higher on the other.
    Tilt,
}

impl NodeShape {
    /// Every shape, in the order a face lists them.
    pub const ALL: [Self; 8] = [
        Self::LowCut,
        Self::LowShelf,
        Self::HighShelf,
        Self::HighCut,
        Self::Bell,
        Self::BandPass,
        Self::BandReject,
        Self::Tilt,
    ];

    /// The word the state block stores.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::LowCut => "low_cut",
            Self::LowShelf => "low_shelf",
            Self::HighShelf => "high_shelf",
            Self::HighCut => "high_cut",
            Self::Bell => "bell",
            Self::BandPass => "band_pass",
            Self::BandReject => "band_reject",
            Self::Tilt => "tilt",
        }
    }

    /// The shape a stored word names, or `None`.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|shape| shape.word() == word)
    }
}

/// What a node's listen plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Listen {
    /// The node is not being listened to.
    #[default]
    Off,
    /// Only what Smooth removes inside the node's region.
    Removed,
    /// The dry signal inside the node's region.
    Dry,
}

impl Listen {
    /// The word the state block stores.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Removed => "removed",
            Self::Dry => "dry",
        }
    }

    /// The listen a stored word names, or `None`.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        [Self::Off, Self::Removed, Self::Dry]
            .into_iter()
            .find(|listen| listen.word() == word)
    }
}

/// ⛔ **One node of the curve.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    /// Whether it draws anything.
    pub on: bool,
    /// Its shape.
    pub shape: NodeShape,
    /// Where, Hz.
    pub hz: f64,
    /// How much, dB (the shelves, the bell and the tilt; the cuts and the bands ignore it).
    pub db: f64,
    /// How wide (the bell, the bands, the shelves' knee).
    pub q: f64,
    /// A cut's slope, dB per octave: 12, 24, 36 or 48.
    pub slope: u32,
    /// ⛔ Its own stereo lean, −1 (the first channel only) … +1 (the second only).
    pub focus: f64,
    /// What its listen plays.
    pub listen: Listen,
}

impl Node {
    /// A bell, on, at `hz`, raising sensitivity by `db`.
    #[must_use]
    pub const fn bell(hz: f64, db: f64, q: f64) -> Self {
        Self {
            on: true,
            shape: NodeShape::Bell,
            hz,
            db,
            q,
            slope: 24,
            focus: 0.0,
            listen: Listen::Off,
        }
    }

    /// ⛔ **This node's contribution at `hz`, dB, before its stereo lean.**
    #[must_use]
    pub fn db_at(&self, hz: f64, rate: f64) -> f64 {
        if !self.on {
            return 0.0;
        }
        let at = |band: Band| band.response_at(hz, rate).abs();
        let db_of = |magnitude: f64| crate::level::to_db(magnitude).max(FLOOR_DB);
        let cut = |shape: Shape| {
            let sections = (self.slope / 12).clamp(1, 4) as usize;
            let product: f64 = (0..sections)
                .map(|index| {
                    at(Band {
                        shape,
                        freq_hz: self.hz,
                        q: butterworth_q(index, sections),
                        gain_db: 0.0,
                    })
                })
                .product();
            db_of(product)
        };
        let value = match self.shape {
            NodeShape::LowCut => cut(Shape::HighPass),
            NodeShape::HighCut => cut(Shape::LowPass),
            NodeShape::LowShelf => db_of(at(Band::low_shelf(self.hz, self.q, self.db))),
            NodeShape::HighShelf => db_of(at(Band::high_shelf(self.hz, self.q, self.db))),
            NodeShape::Bell => db_of(at(Band::bell(self.hz, self.q, self.db))),
            NodeShape::BandPass => db_of(at(Band::band_pass(self.hz, self.q))),
            NodeShape::BandReject => db_of(at(Band {
                shape: Shape::Notch,
                freq_hz: self.hz,
                q: self.q,
                gain_db: 0.0,
            })),
            NodeShape::Tilt => {
                let low = at(Band::low_shelf(self.hz, 0.5, -0.5 * self.db));
                let high = at(Band::high_shelf(self.hz, 0.5, 0.5 * self.db));
                db_of(low * high)
            }
        };
        value.clamp(FLOOR_DB, CEILING_DB)
    }

    /// ⛔ **How much of `hz` lies in this node's region, 0 … 1** — what its listen plays there:
    /// a band's around its centre, a low shape's below it, a high shape's above it, a tilt's
    /// everywhere. ⚠ Independent of the node's dB, so a bell drawn flat still has a region.
    #[must_use]
    pub fn region_at(&self, hz: f64, rate: f64) -> f64 {
        let power = |band: Band| band.response_at(hz, rate).norm_sqr();
        match self.shape {
            NodeShape::LowCut | NodeShape::LowShelf => power(Band::low_pass(self.hz, self.q)),
            NodeShape::HighCut | NodeShape::HighShelf => power(Band::high_pass(self.hz, self.q)),
            NodeShape::Bell | NodeShape::BandPass | NodeShape::BandReject => {
                power(Band::band_pass(self.hz, self.q))
            }
            NodeShape::Tilt => 1.0,
        }
        .clamp(0.0, 1.0)
    }

    /// ⛔ How much of this node reaches `channel` (0 or 1): its lean, as Smooth's own.
    #[must_use]
    pub fn reach(&self, channel: usize) -> f64 {
        super::lean_reach(self.focus, channel)
    }
}

/// ⛔⛔ **The whole curve.**
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Curve {
    /// The nodes, in the order they were drawn.
    nodes: [Option<Node>; MAX_NODES],
}

impl Curve {
    /// A curve of these nodes (the first [`MAX_NODES`]).
    #[must_use]
    pub fn of(nodes: &[Node]) -> Self {
        let mut curve = Self::default();
        for (slot, node) in curve.nodes.iter_mut().zip(nodes) {
            *slot = Some(*node);
        }
        curve
    }

    /// Its nodes.
    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.nodes.iter().flatten()
    }

    /// ⛔ Whether it draws nothing at all.
    #[must_use]
    pub fn is_flat(&self) -> bool {
        self.nodes().all(|node| !node.on)
    }

    /// ⛔ **The curve at `hz` for `channel`, dB**: every node's contribution scaled by how much
    /// of it reaches that channel, the sum held within [`FLOOR_DB`] … [`CEILING_DB`].
    #[must_use]
    pub fn db_at(&self, hz: f64, rate: f64, channel: usize) -> f64 {
        self.nodes()
            .map(|node| node.db_at(hz, rate) * node.reach(channel))
            .sum::<f64>()
            .clamp(FLOOR_DB, CEILING_DB)
    }

    /// ⛔ The node being listened to — the first one on with its listen on.
    #[must_use]
    pub fn listening(&self) -> Option<Node> {
        self.nodes()
            .find(|node| node.on && node.listen != Listen::Off)
            .copied()
    }

    /// ⛔ **The state block, read** — whole or refused. An empty block is a flat curve.
    #[must_use]
    pub fn read(state: &[u8]) -> Option<Self> {
        if state.iter().all(u8::is_ascii_whitespace) {
            return Some(Self::default());
        }
        let value: serde_json::Value = serde_json::from_slice(state).ok()?;
        if value.get("version")?.as_u64()? != 1 {
            return None;
        }
        let nodes = value.get("nodes")?.as_array()?;
        if nodes.len() > MAX_NODES {
            return None;
        }
        let mut curve = Self::default();
        for (slot, node) in curve.nodes.iter_mut().zip(nodes) {
            *slot = Some(read_node(node)?);
        }
        Some(curve)
    }

    /// ⛔ **The state block, written** — what [`Self::read`] reads back whole.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let nodes: Vec<serde_json::Value> = self
            .nodes()
            .map(|node| {
                serde_json::json!({
                    "on": node.on,
                    "shape": node.shape.word(),
                    "hz": node.hz,
                    "db": node.db,
                    "q": node.q,
                    "slope": node.slope,
                    "focus": node.focus,
                    "listen": node.listen.word(),
                })
            })
            .collect();
        serde_json::to_vec(&serde_json::json!({ "version": 1, "nodes": nodes })).unwrap_or_default()
    }
}

/// One node of a state block, or `None` for anything out of its range.
fn read_node(value: &serde_json::Value) -> Option<Node> {
    let number = |key: &str, low: f64, high: f64| -> Option<f64> {
        let read = value.get(key)?.as_f64()?;
        (read.is_finite() && (low..=high).contains(&read)).then_some(read)
    };
    let shape = NodeShape::from_word(value.get("shape")?.as_str()?)?;
    let on = match value.get("on") {
        None => true,
        Some(on) => on.as_bool()?,
    };
    let slope = match value.get("slope") {
        None => 24,
        Some(slope) => {
            let slope = u32::try_from(slope.as_u64()?).ok()?;
            [12, 24, 36, 48].contains(&slope).then_some(slope)?
        }
    };
    let focus = match value.get("focus") {
        None => 0.0,
        Some(_) => number("focus", -1.0, 1.0)?,
    };
    let listen = match value.get("listen") {
        None => Listen::Off,
        Some(listen) => Listen::from_word(listen.as_str()?)?,
    };
    Some(Node {
        on,
        shape,
        hz: number("hz", 10.0, 30_000.0)?,
        db: number("db", FLOOR_DB, CEILING_DB)?,
        q: number("q", 0.1, 40.0)?,
        slope,
        focus,
        listen,
    })
}
