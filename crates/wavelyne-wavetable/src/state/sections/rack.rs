//! `FXRK` — **the three effects racks** (TASK-671): what each holds, in order, as data.
//!
//! ▶ A rack is a list of **modules**. A module is one of Wavelyne's own devices, hosted inside
//! (its roster `type_id`, its controls positionally as a track keeps them, and its own data), or
//! one of the rack's units (`rack.split`, `rack.convolver`, `rack.shifter`, `rack.filter` — their
//! controls are the device crate's `devices::wavetable::rack::units`). ⛔ The engine cannot name
//! those devices (it sits below `wavelyne_dsp`), so here a kind is only a string; the device
//! builds what it names, and a kind this build does not have is kept and passes the sound
//! untouched — as a missing plugin keeps its place on a track.
//!
//! - **A splitter's bands** are racks of their own ([`Module::bands`]), ⛔ one level deep: a
//!   module inside a band carries no bands.
//! - **Modulation** ([`Route`]): any continuous control of a module moved by a macro, the mod
//!   wheel or channel pressure, by a fraction of the control's own travel.
//! - **Copy, paste and presets**: a whole rack ([`Chain::encode`]) or one module
//!   ([`Module::encode`]) is a blob of its own, read back by the same bounded readers.
//!
//! ⛔ **Untrusted** (a project file, a room peer): every count, length and id is bounded before
//! it is trusted, every number must be finite, and the whole payload is consumed or refused.
//! ⚠ A hosted device's own data is bounded by [`MAX_DATA`], and by the blob it rides in
//! (`crate::state::MAX_BYTES`).

use super::SectionError;

/// How many racks: the master's, bus 1's and bus 2's, in `crate::mixer::Bus::ALL`'s order.
pub const RACKS: usize = 3;

/// The most modules one rack holds.
pub const MAX_MODULES: usize = 16;

/// The most modules one band of a splitter holds.
pub const MAX_BAND_MODULES: usize = 8;

/// The most bands a splitter has.
pub const MAX_BANDS: usize = 3;

/// The longest kind id, in bytes.
pub const MAX_KIND: usize = 64;

/// The most controls one module carries — the project's own bound on a device's controls.
pub const MAX_CONTROLS: usize = 1_024;

/// The most modulation routes one module carries.
pub const MAX_ROUTES: usize = 16;

/// The most bytes of a hosted device's own data.
pub const MAX_DATA: usize = 32 * 1_024;

/// ⛔ The sources a route can read, in order: the eight macros, then the mod wheel, then
/// channel pressure. All `0 ..= 1`.
pub const SOURCES: &[&str] = &[
    "Macro 1",
    "Macro 2",
    "Macro 3",
    "Macro 4",
    "Macro 5",
    "Macro 6",
    "Macro 7",
    "Macro 8",
    "Mod Wheel",
    "Pressure",
];

/// The first macro's source index.
pub const SOURCE_MACRO1: u8 = 0;

/// The mod wheel's source index.
pub const SOURCE_MOD_WHEEL: u8 = 8;

/// Channel pressure's source index.
pub const SOURCE_PRESSURE: u8 = 9;

/// ⛔ This section's own layout: the first byte of its payload.
pub const LAYOUT: u8 = 1;

/// ⛔ **One modulation route**: a source moving one of a module's controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Route {
    /// Which control, by its position in the module's controls.
    pub control: u16,
    /// Which source ([`SOURCES`]).
    pub source: u8,
    /// How far, as a fraction of the control's own travel, at the source's full value:
    /// `-1 ..= 1`.
    pub amount: f64,
}

/// ⛔⛔ **One module of a rack.**
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Module {
    /// What it is: a roster `type_id`, or a rack unit's id (`rack.split`, …).
    pub kind: String,
    /// Whether it runs. ⚠ A module switched off is skipped, latency and all.
    pub on: bool,
    /// Its controls, by position, as a track keeps a device's (`Device::params`); a short list
    /// is completed with the defaults.
    pub controls: Vec<f64>,
    /// A hosted device's own data (`StockDevice::load_state`); empty for most.
    pub data: Vec<u8>,
    /// Its modulation routes.
    pub routes: Vec<Route>,
    /// ⛔ A splitter's bands, each a rack of its own; empty for everything else.
    pub bands: Vec<Chain>,
}

impl Module {
    /// ⛔ A module of `kind`, on, at its defaults.
    #[must_use]
    pub fn new(kind: &str) -> Self {
        Self {
            kind: kind.to_owned(),
            on: true,
            ..Self::default()
        }
    }

    /// ⛔ **One module as a blob of its own** — for copy and paste, and a module preset.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![LAYOUT];
        self.write(&mut out);
        out
    }

    /// ⛔ **One module read back whole, or refused.**
    ///
    /// # Errors
    ///
    /// Anything not whole, out of bounds, not finite, or a band inside a band.
    pub fn decode(bytes: &[u8]) -> Result<Self, SectionError> {
        let mut reader = Reader::layout(bytes)?;
        let module = reader.module(false)?;
        reader.finish()?;
        Ok(module)
    }

    /// Append this module's bytes.
    fn write(&self, out: &mut Vec<u8>) {
        let kind = self.kind.as_bytes();
        let kind = &kind[..kind.len().min(MAX_KIND)];
        out.push(u8::try_from(kind.len()).unwrap_or(0));
        out.extend_from_slice(kind);
        out.push(u8::from(self.on));
        let controls = &self.controls[..self.controls.len().min(MAX_CONTROLS)];
        out.extend_from_slice(&u16::try_from(controls.len()).unwrap_or(0).to_le_bytes());
        for value in controls {
            out.extend_from_slice(&value.to_le_bytes());
        }
        let data = &self.data[..self.data.len().min(MAX_DATA)];
        out.extend_from_slice(&u32::try_from(data.len()).unwrap_or(0).to_le_bytes());
        out.extend_from_slice(data);
        let routes = &self.routes[..self.routes.len().min(MAX_ROUTES)];
        out.push(u8::try_from(routes.len()).unwrap_or(0));
        for route in routes {
            out.extend_from_slice(&route.control.to_le_bytes());
            out.push(route.source);
            out.extend_from_slice(&route.amount.to_le_bytes());
        }
        let bands = &self.bands[..self.bands.len().min(MAX_BANDS)];
        out.push(u8::try_from(bands.len()).unwrap_or(0));
        for band in bands {
            band.write(out, MAX_BAND_MODULES);
        }
    }
}

/// ⛔⛔ **One rack**: its modules, in the order the sound passes through them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chain {
    /// The modules, first to last.
    pub modules: Vec<Module>,
}

impl Chain {
    /// ⛔ **A whole rack as a blob of its own** — for copy and paste, and a rack preset.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![LAYOUT];
        self.write(&mut out, MAX_MODULES);
        out
    }

    /// ⛔ **A rack read back whole, or refused.**
    ///
    /// # Errors
    ///
    /// Anything not whole, out of bounds or not finite.
    pub fn decode(bytes: &[u8]) -> Result<Self, SectionError> {
        let mut reader = Reader::layout(bytes)?;
        let chain = reader.chain(MAX_MODULES, true)?;
        reader.finish()?;
        Ok(chain)
    }

    /// Whether it holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }

    /// Append this rack's bytes, at most `limit` modules.
    fn write(&self, out: &mut Vec<u8>, limit: usize) {
        let modules = &self.modules[..self.modules.len().min(limit)];
        out.push(u8::try_from(modules.len()).unwrap_or(0));
        for module in modules {
            module.write(out);
        }
    }
}

/// ⛔⛔ **The three racks** — the master's, bus 1's and bus 2's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rack {
    /// In `crate::mixer::Bus::ALL`'s order.
    pub chains: [Chain; RACKS],
}

impl Rack {
    /// ⛔ Reads its payload whole, or refuses it. Empty is three empty racks.
    ///
    /// # Errors
    ///
    /// Anything not whole, out of bounds, not finite, or a band inside a band.
    pub fn decode(bytes: &[u8]) -> Result<Self, SectionError> {
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        let mut reader = Reader::layout(bytes)?;
        let mut rack = Self::default();
        for chain in &mut rack.chains {
            *chain = reader.chain(MAX_MODULES, true)?;
        }
        reader.finish()?;
        Ok(rack)
    }

    /// Its payload; nothing when every rack is empty.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        if self.chains.iter().all(Chain::is_empty) {
            return Vec::new();
        }
        let mut out = vec![LAYOUT];
        for chain in &self.chains {
            chain.write(&mut out, MAX_MODULES);
        }
        out
    }
}

/// A bounded reader over one payload.
struct Reader<'a> {
    /// The payload.
    bytes: &'a [u8],
    /// Where the next read starts.
    at: usize,
}

impl<'a> Reader<'a> {
    /// A reader past the layout byte, which must be this build's.
    fn layout(bytes: &'a [u8]) -> Result<Self, SectionError> {
        if bytes.first() != Some(&LAYOUT) {
            return Err(SectionError);
        }
        Ok(Self { bytes, at: 1 })
    }

    /// The next `count` bytes.
    fn take(&mut self, count: usize) -> Result<&'a [u8], SectionError> {
        let end = self.at.checked_add(count).ok_or(SectionError)?;
        let slice = self.bytes.get(self.at..end).ok_or(SectionError)?;
        self.at = end;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, SectionError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, SectionError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32, SectionError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// A finite `f64`, or refused.
    fn number(&mut self) -> Result<f64, SectionError> {
        let b = self.take(8)?;
        let value = f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
        if value.is_finite() {
            Ok(value)
        } else {
            Err(SectionError)
        }
    }

    /// One rack of at most `limit` modules; `bands` says whether its modules may carry bands.
    fn chain(&mut self, limit: usize, bands: bool) -> Result<Chain, SectionError> {
        let count = usize::from(self.u8()?);
        if count > limit {
            return Err(SectionError);
        }
        let mut modules = Vec::with_capacity(count);
        for _ in 0..count {
            modules.push(self.module(!bands)?);
        }
        Ok(Chain { modules })
    }

    /// One module; `inside_band` refuses bands of its own.
    fn module(&mut self, inside_band: bool) -> Result<Module, SectionError> {
        let length = usize::from(self.u8()?);
        if length == 0 || length > MAX_KIND {
            return Err(SectionError);
        }
        let kind = self.take(length)?;
        if !kind
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'@' | b'-'))
        {
            return Err(SectionError);
        }
        let kind = String::from_utf8(kind.to_vec()).map_err(|_| SectionError)?;
        let on = match self.u8()? {
            0 => false,
            1 => true,
            _ => return Err(SectionError),
        };
        let controls = usize::from(self.u16()?);
        if controls > MAX_CONTROLS {
            return Err(SectionError);
        }
        let controls = (0..controls)
            .map(|_| self.number())
            .collect::<Result<Vec<_>, _>>()?;
        let data = usize::try_from(self.u32()?).map_err(|_| SectionError)?;
        if data > MAX_DATA {
            return Err(SectionError);
        }
        let data = self.take(data)?.to_vec();
        let routes = usize::from(self.u8()?);
        if routes > MAX_ROUTES {
            return Err(SectionError);
        }
        let mut list = Vec::with_capacity(routes);
        for _ in 0..routes {
            let control = self.u16()?;
            let source = self.u8()?;
            let amount = self.number()?;
            if usize::from(source) >= SOURCES.len() || !(-1.0..=1.0).contains(&amount) {
                return Err(SectionError);
            }
            list.push(Route {
                control,
                source,
                amount,
            });
        }
        let band_count = usize::from(self.u8()?);
        if band_count > MAX_BANDS || (inside_band && band_count > 0) {
            return Err(SectionError);
        }
        let mut bands = Vec::with_capacity(band_count);
        for _ in 0..band_count {
            bands.push(self.chain(MAX_BAND_MODULES, false)?);
        }
        Ok(Module {
            kind,
            on,
            controls,
            data,
            routes: list,
            bands,
        })
    }

    /// ⛔ Every byte consumed, or refused.
    fn finish(&self) -> Result<(), SectionError> {
        if self.at == self.bytes.len() {
            Ok(())
        } else {
            Err(SectionError)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{PatchState, StateError};

    fn full() -> Rack {
        let mut split = Module::new("rack.split");
        split.controls = vec![1.0, 250.0, 2_500.0];
        let mut drive = Module::new("drive");
        drive.controls = vec![12.0, 0.5];
        drive.routes = vec![Route {
            control: 0,
            source: SOURCE_MACRO1,
            amount: 0.5,
        }];
        split.bands = vec![
            Chain {
                modules: vec![drive],
            },
            Chain::default(),
            Chain {
                modules: vec![Module::new("chorus")],
            },
        ];
        let mut eq = Module::new("eq");
        eq.on = false;
        eq.data = vec![1, 2, 3, 4];
        Rack {
            chains: [
                Chain {
                    modules: vec![split, eq],
                },
                Chain {
                    modules: vec![Module::new("reverb")],
                },
                Chain::default(),
            ],
        }
    }

    #[test]
    fn a_rack_round_trips_through_its_section_and_the_blob() {
        let rack = full();
        let bytes = rack.encode();
        assert_eq!(Rack::decode(&bytes), Ok(rack.clone()));
        assert!(
            Rack::default().encode().is_empty(),
            "empty racks write nothing"
        );
        assert_eq!(Rack::decode(&[]), Ok(Rack::default()));
        let state = PatchState {
            rack: rack.clone(),
            ..PatchState::default()
        };
        assert_eq!(PatchState::decode(&state.encode()), Ok(state));
        // ⛔ Copy and paste: a rack and a module each a blob of their own.
        let chain = &rack.chains[0];
        assert_eq!(Chain::decode(&chain.encode()).as_ref(), Ok(chain));
        let module = &chain.modules[0];
        assert_eq!(Module::decode(&module.encode()).as_ref(), Ok(module));
    }

    #[test]
    fn every_truncation_and_every_hostile_field_is_refused() {
        let bytes = full().encode();
        for cut in 1..bytes.len() {
            assert!(Rack::decode(&bytes[..cut]).is_err(), "cut at {cut}");
        }
        let mut long = bytes.clone();
        long.push(0);
        assert!(Rack::decode(&long).is_err(), "trailing bytes");
        let mut layout = bytes.clone();
        layout[0] = 9;
        assert!(
            Rack::decode(&layout).is_err(),
            "a layout this build does not read"
        );
        // A module whose id is not plain.
        let mut odd = Module::new("eq");
        odd.kind = "e q".to_owned();
        assert!(Module::decode(&odd.encode()).is_err());
        // A control that is not a number.
        let mut nan = Module::new("eq");
        nan.controls = vec![f64::NAN];
        assert!(Module::decode(&nan.encode()).is_err());
        // A route from nowhere, or past full travel.
        let mut route = Module::new("eq");
        route.routes = vec![Route {
            control: 0,
            source: 200,
            amount: 0.1,
        }];
        assert!(Module::decode(&route.encode()).is_err());
        route.routes[0].source = SOURCE_PRESSURE;
        route.routes[0].amount = 1.5;
        assert!(Module::decode(&route.encode()).is_err());
        // ⛔ A band inside a band.
        let mut inner = Module::new("rack.split");
        inner.bands = vec![Chain::default(), Chain::default()];
        let mut outer = Module::new("rack.split");
        outer.bands = vec![
            Chain {
                modules: vec![inner],
            },
            Chain::default(),
        ];
        assert!(Module::decode(&outer.encode()).is_err());
        // Too many modules, said by the count.
        let mut many = vec![LAYOUT, u8::try_from(MAX_MODULES + 1).expect("small")];
        many.extend_from_slice(&[0, 0]);
        assert!(Chain::decode(&many).is_err());
        // And the blob refuses the whole patch over a bad rack.
        let mut blob = PatchState {
            rack: full(),
            ..PatchState::default()
        }
        .encode();
        let last = blob.len() - 1;
        blob[last] = 7;
        assert!(matches!(
            PatchState::decode(&blob),
            Err(StateError::BadSection(_) | StateError::Truncated)
        ));
    }
}
