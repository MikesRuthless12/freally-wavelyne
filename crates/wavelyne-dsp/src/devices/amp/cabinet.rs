// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Cabinet
// ─────────────────────────────────────────────────────────────────────────────
//
// ⛔⛔ TASK-648 raised it to the amp-suite class: twenty-six modelled cabinets beside the
// panel's own (Custom), sixteen microphones at three positions on the speaker, up to eight
// microphones at once — each with its own cabinet, distance, level, pan, delay, polarity and
// solo — two rooms, and a bass and treble after it all. ⛔ **Still not an impulse response
// anywhere**: every cabinet is a driver, a box and a baffle written as filters from their
// sizes, and every microphone is its pattern, its presence and its top.

use super::{cabinet, FLAT_Q};
use crate::complex::Complex;
use crate::delay::{DelayLine, LagrangeKernel};
use crate::device::{Block, DeviceSpec, Idle, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::fdn::Fdn;
use crate::filter::{Band, Svf};
use crate::level;

// `Wavelyne Cabinet`'s control indices, in panel order.
/// How big the driver is.
pub(super) const DRIVER_SIZE: usize = 0;
/// Where the cone stops behaving like a piston.
pub(super) const BREAK_UP: usize = 1;
/// What kind of box.
pub(super) const ENCLOSURE: usize = 2;
/// Where the port is tuned, when there is one.
pub(super) const PORT_TUNE: usize = 3;
/// How tightly the driver is controlled.
pub(super) const DAMPING: usize = 4;
/// Which microphone.
pub(super) const MIC_TYPE: usize = 5;
/// How far away it is.
pub(super) const MIC_DISTANCE: usize = 6;
/// How far off the axis.
pub(super) const MIC_AXIS: usize = 7;
/// How much of the room is in it.
pub(super) const ROOM_BLEND: usize = 8;
/// Low cut.
pub(super) const LOW_CUT: usize = 9;
/// Output trim.
pub(super) const OUTPUT: usize = 10;
/// ⛔ TASK-648: which cabinet — the panel's own (Custom) or one of [`CABINETS`].
pub(super) const CABINET: usize = 11;
/// Where the first microphone points on the speaker.
pub(super) const MIC_POSITION: usize = 12;
/// The first microphone's level in the mix.
pub(super) const MIC_LEVEL: usize = 13;
/// Its pan.
pub(super) const MIC_PAN: usize = 14;
/// Its polarity.
pub(super) const MIC_POLARITY: usize = 15;
/// Its solo.
pub(super) const MIC_SOLO: usize = 16;
/// Which room.
pub(super) const ROOM: usize = 17;
/// The bass after it all.
pub(super) const BASS: usize = 18;
/// The treble after it all.
pub(super) const TREBLE: usize = 19;
/// The first of the extra microphones' controls; each has [`PER_MIC`], in [`EXTRA_MICS`]
/// groups.
pub(super) const EXTRA: usize = 20;
/// How many microphones there are beside the first.
pub(super) const EXTRA_MICS: usize = 7;
/// How many controls each extra microphone has.
pub(super) const PER_MIC: usize = 9;
/// Within an extra microphone's group: which microphone, or Off.
pub(super) const X_MIC: usize = 0;
/// Its cabinet: the same as the first's, or its own.
pub(super) const X_CABINET: usize = 1;
/// Its position on the speaker.
pub(super) const X_POSITION: usize = 2;
/// Its distance.
pub(super) const X_DISTANCE: usize = 3;
/// Its level.
pub(super) const X_LEVEL: usize = 4;
/// Its pan.
pub(super) const X_PAN: usize = 5;
/// Its delay (phase alignment).
pub(super) const X_DELAY: usize = 6;
/// Its polarity.
pub(super) const X_POLARITY: usize = 7;
/// Its solo.
pub(super) const X_SOLO: usize = 8;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = EXTRA + EXTRA_MICS * PER_MIC;

/// How many microphones in all.
const MICS_IN_ALL: usize = 1 + EXTRA_MICS;

/// The longest an extra microphone's delay reaches, milliseconds.
pub(crate) const MAX_MIC_DELAY_MS: f64 = 10.0;

/// ⛔ **The free-air resonance of a driver of a given size**, in hertz.
///
/// ▶ **A bigger cone is heavier and resonates lower**, which is the one
/// Thiele-Small fact a producer already knows: a 10-inch speaker has more low
/// end than a 12, and a 15 more than either. `fs ∝ 1/size` is the first-order
/// version of `fs = 1/(2π√(Mms·Cms))` with the moving mass going as the cone's
/// area and the compliance roughly constant.
///
/// ⚠ Calibrated so a 12-inch driver sits at 75 Hz, which is where a guitar
/// speaker of that size actually sits. § 2 asks for the resonance to be within
/// 3 Hz of the target, and `the_free_air_resonance_is_where_the_panel_says_it_is`
/// is that.
fn free_air_hz(inches: f64) -> f64 {
    75.0 * 12.0 / inches.max(1.0)
}

/// ⛔ **A bass driver resonates lower than a guitar driver of its size** (TASK-648): its
/// cone is heavier and its suspension looser, for the excursion a bass note asks, and
/// `fs = 1/(2π√(Mms·Cms))` falls with both. ▶ Without it a sealed 8×10 bass cabinet sat at
/// 120 Hz and the bass cabinets reached no lower than the guitar ones
/// (`every_cabinet_is_its_own_box`).
const BASS_DRIVER_FS: f64 = 0.6;

/// The enclosures `Wavelyne Cabinet` offers.
const ENCLOSURE_OPEN: usize = 0;

/// A sealed box.
const ENCLOSURE_CLOSED: usize = 1;

/// ⛔ **The microphones**, in the Mic Type selector's order.
///
/// ⚠ A dynamic is a rising midrange and an early top; a condenser is flatter and goes
/// higher; a ribbon is dark and smooth. Each is described by what its capsule does — no
/// claim to be a particular model.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Microphone {
    /// Its presence lift above 3.5 kHz, dB.
    presence_db: f64,
    /// Where its top rolls off, Hz.
    top_hz: f64,
    /// A bell of its own (Hz, dB): its capsule's character. Zero dB is none.
    bell: (f64, f64),
    /// How much proximity effect its pattern has: an omni none, a figure-eight the most.
    proximity: f64,
}

const fn mic(presence_db: f64, top_hz: f64, bell: (f64, f64), proximity: f64) -> Microphone {
    Microphone {
        presence_db,
        top_hz,
        bell,
        proximity,
    }
}

/// ⛔ The sixteen. The first three are the panel's original three, unchanged.
pub(crate) const MICROPHONES: [Microphone; 16] = [
    mic(4.5, 6_000.0, (1_000.0, 0.0), 1.0),
    mic(1.0, 16_000.0, (1_000.0, 0.0), 1.0),
    mic(-2.5, 9_000.0, (1_000.0, 0.0), 1.0),
    // Dynamic Bright: a sharper presence and an air bump.
    mic(6.0, 7_000.0, (5_000.0, 2.0), 1.0),
    // Dynamic Wide: a large-diaphragm dynamic, fuller and darker.
    mic(2.0, 8_000.0, (250.0, 1.5), 1.3),
    // Dynamic Broadcast: built to keep the proximity effect down.
    mic(1.5, 9_000.0, (150.0, 2.0), 0.6),
    // Dynamic Kick: a scooped low-frequency dynamic.
    mic(-1.0, 5_000.0, (400.0, -4.0), 1.2),
    // Small Condenser: a pencil, bright and fast.
    mic(1.5, 18_000.0, (10_000.0, 2.0), 0.8),
    // Large Condenser.
    mic(2.5, 15_000.0, (3_000.0, 1.5), 1.2),
    // Tube Condenser: warmer.
    mic(1.0, 13_000.0, (200.0, 1.0), 1.1),
    // Omni Condenser: no proximity effect at all.
    mic(0.5, 18_000.0, (1_000.0, 0.0), 0.0),
    // Ribbon Bright: an active ribbon, a figure-eight.
    mic(0.5, 14_000.0, (1_000.0, 0.0), 1.5),
    // Ribbon Dark.
    mic(-4.0, 7_000.0, (1_000.0, 0.0), 1.5),
    // Boundary: on the floor, its lows thinned.
    mic(1.0, 15_000.0, (120.0, -3.0), 0.0),
    // Measurement: flat, omni.
    mic(0.0, 20_000.0, (1_000.0, 0.0), 0.0),
    // Dynamic Vintage: a honky midrange.
    mic(3.5, 5_500.0, (900.0, 1.5), 1.0),
];

/// A position's colour against the cap: a high shelf (Hz, dB) and a second band (Hz, dB,
/// and whether it is a low shelf rather than a bell). `None` is the cap itself.
type Spot = Option<((f64, f64), (f64, f64, bool))>;

/// ⛔ **Where on the speaker a microphone points**, as (high shelf Hz, dB, second band): the
/// cap is the brightest, the cone's edge the darkest.
const POSITIONS: [Spot; 3] = [
    None,
    Some(((3_000.0, -2.5), (1_200.0, 1.0, false))),
    Some(((2_200.0, -6.0), (200.0, 1.5, true))),
];

/// ⛔ **A modelled cabinet**: its drivers, its box and its baffle.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CabinetDesign {
    /// Its plain name — the Cabinet selector's choice, held to it by
    /// `the_selectors_list_every_cabinet_and_microphone_in_order`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) name: &'static str,
    /// The drivers' size, inches.
    inches: f64,
    /// How many drivers (the baffle grows with them).
    count: u8,
    /// Open, closed or ported.
    enclosure: usize,
    /// Where the cone breaks up, kHz.
    break_up_khz: f64,
    /// How tightly the driver is held, 0..1.
    damping: f64,
    /// The port's tuning, Hz, for a ported box.
    port_hz: f64,
    /// How hard the cone breaks up, dB.
    cone_db: f64,
    /// Where the voice coil's inductance rolls the top off, Hz.
    coil_hz: f64,
    /// A bass cabinet.
    pub(crate) bass: bool,
}

#[allow(clippy::too_many_arguments)]
const fn cab(
    name: &'static str,
    inches: f64,
    count: u8,
    enclosure: usize,
    break_up_khz: f64,
    damping: f64,
    port_hz: f64,
    cone_db: f64,
    coil_hz: f64,
    bass: bool,
) -> CabinetDesign {
    CabinetDesign {
        name,
        inches,
        count,
        enclosure,
        break_up_khz,
        damping,
        port_hz,
        cone_db,
        coil_hz,
        bass,
    }
}

/// ⛔⛔ **THE TWENTY-SIX**, in the Cabinet selector's order after *Custom*.
pub(crate) const CABINETS: [CabinetDesign; 26] = [
    cab("1x8 Open", 8.0, 1, 0, 4.5, 0.3, 60.0, 4.0, 7_000.0, false),
    cab(
        "1x10 Open",
        10.0,
        1,
        0,
        4.0,
        0.35,
        60.0,
        5.0,
        6_500.0,
        false,
    ),
    cab("1x12 Open", 12.0, 1, 0, 3.5, 0.4, 60.0, 5.0, 6_000.0, false),
    cab(
        "1x12 Closed",
        12.0,
        1,
        1,
        3.5,
        0.5,
        60.0,
        5.0,
        6_000.0,
        false,
    ),
    cab("2x10 Open", 10.0, 2, 0, 4.4, 0.4, 60.0, 6.5, 6_500.0, false),
    cab(
        "2x12 Open",
        12.0,
        2,
        0,
        3.2,
        0.45,
        60.0,
        5.0,
        5_200.0,
        false,
    ),
    cab(
        "2x12 Closed",
        12.0,
        2,
        1,
        3.4,
        0.55,
        60.0,
        4.0,
        7_500.0,
        false,
    ),
    cab("4x10 Open", 10.0, 4, 0, 3.4, 0.4, 60.0, 6.0, 7_000.0, false),
    cab(
        "4x10 Closed",
        10.0,
        4,
        1,
        4.2,
        0.55,
        60.0,
        4.5,
        6_800.0,
        false,
    ),
    cab(
        "4x12 Closed",
        12.0,
        4,
        1,
        3.0,
        0.6,
        60.0,
        6.0,
        5_500.0,
        false,
    ),
    cab(
        "4x12 Slant",
        12.0,
        4,
        1,
        3.8,
        0.6,
        60.0,
        6.5,
        6_500.0,
        false,
    ),
    cab(
        "4x12 Vintage",
        12.0,
        4,
        1,
        2.6,
        0.5,
        60.0,
        7.0,
        5_000.0,
        false,
    ),
    cab(
        "4x12 Modern",
        12.0,
        4,
        1,
        3.6,
        0.7,
        60.0,
        4.5,
        6_000.0,
        false,
    ),
    cab(
        "1x15 Open",
        15.0,
        1,
        0,
        2.5,
        0.35,
        60.0,
        4.0,
        5_000.0,
        false,
    ),
    cab(
        "2x12 Alnico",
        12.0,
        2,
        0,
        3.0,
        0.35,
        60.0,
        6.0,
        6_500.0,
        false,
    ),
    cab(
        "1x12 Alnico",
        12.0,
        1,
        0,
        4.0,
        0.3,
        60.0,
        7.0,
        7_000.0,
        false,
    ),
    cab(
        "Small Practice",
        6.5,
        1,
        1,
        5.0,
        0.2,
        60.0,
        3.0,
        8_000.0,
        false,
    ),
    cab(
        "2x12 Ported",
        12.0,
        2,
        2,
        3.2,
        0.5,
        70.0,
        5.0,
        6_000.0,
        false,
    ),
    cab("1x15 Bass", 15.0, 1, 2, 2.0, 0.55, 45.0, 3.0, 4_500.0, true),
    cab("2x10 Bass", 10.0, 2, 2, 3.4, 0.6, 55.0, 3.0, 6_800.0, true),
    cab("4x10 Bass", 10.0, 4, 2, 3.0, 0.6, 50.0, 3.0, 4_800.0, true),
    cab("8x10 Bass", 10.0, 8, 1, 2.8, 0.65, 60.0, 3.0, 5_500.0, true),
    cab("2x15 Bass", 15.0, 2, 2, 1.6, 0.55, 40.0, 3.0, 4_000.0, true),
    cab("1x18 Bass", 18.0, 1, 2, 1.5, 0.5, 35.0, 2.5, 3_500.0, true),
    cab(
        "4x10 Bass Ported",
        10.0,
        4,
        2,
        4.0,
        0.6,
        40.0,
        4.0,
        8_500.0,
        true,
    ),
    cab(
        "1x12 Bass Ported",
        12.0,
        1,
        2,
        2.5,
        0.55,
        55.0,
        3.0,
        5_500.0,
        true,
    ),
];

/// ⛔ **A box, as filters**: the driver's resonance, the port, the cone's break-up, the
/// baffle's edge and the voice coil's roll-off.
#[derive(Clone, Copy, Debug)]
struct Speaker {
    driver: Band,
    port: Option<Band>,
    breakup: Band,
    edge: Band,
    coil: Option<Band>,
}

impl Speaker {
    /// The panel's own box (Custom) — the original model, exactly.
    fn from_knobs(params: &Params) -> Self {
        let inches = params.get(cabinet::DRIVER_SIZE);
        let enclosure = params.index_at(cabinet::ENCLOSURE);
        Self::shaped(
            free_air_hz(inches),
            enclosure,
            params.get(cabinet::DAMPING),
            params.get(cabinet::BREAK_UP) * 1_000.0,
            params.get(cabinet::PORT_TUNE),
            5.0,
            inches * 2.0,
            None,
        )
    }

    /// One of [`CABINETS`].
    fn from_design(design: &CabinetDesign) -> Self {
        // ⚠ The baffle grows with the drivers on it, so its edge step comes lower.
        let baffle = design.inches
            * match design.count {
                1 => 2.0,
                2 => 2.4,
                3..=4 => 2.8,
                _ => 3.2,
            };
        let fs = free_air_hz(design.inches) * if design.bass { BASS_DRIVER_FS } else { 1.0 };
        Self::shaped(
            fs,
            design.enclosure,
            design.damping,
            design.break_up_khz * 1_000.0,
            design.port_hz,
            design.cone_db,
            baffle,
            Some(design.coil_hz),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn shaped(
        fs: f64,
        enclosure: usize,
        damping: f64,
        breakup_hz: f64,
        port_hz: f64,
        cone_db: f64,
        baffle_inches: f64,
        coil_hz: Option<f64>,
    ) -> Self {
        // ⚠ A sealed box raises the resonance, because the trapped air is a
        // second spring. An open back does not.
        let corner = if enclosure == ENCLOSURE_OPEN {
            fs
        } else {
            fs * 1.35
        };
        // ⛔ **Damping is the Q of the resonance**, which is what a driver's
        // magnet and its box do together: loose is a bump before the roll-off,
        // tight is a clean second-order corner.
        let q = (1.6 - damping).clamp(0.4, 1.6);
        // ⚠ The baffle's edge: below the frequency whose half-wavelength is the
        // baffle's width, the cabinet radiates into a whole sphere rather than a
        // half one, and loses about 6 dB doing it.
        let edge_hz = (13_500.0 / baffle_inches).clamp(150.0, 2_000.0);
        Self {
            driver: Band::high_pass(corner, q),
            // ⚠ A ported box is a fourth-order alignment: the port takes over below
            // the driver's corner and gives out below its own tuning.
            port: (enclosure > ENCLOSURE_CLOSED)
                .then(|| Band::high_pass(port_hz.clamp(20.0, 200.0), 0.9)),
            breakup: Band::bell(breakup_hz, 2.2, cone_db),
            edge: Band::low_shelf(edge_hz, FLAT_Q, -5.0),
            coil: coil_hz.map(|hz| Band::low_pass(hz, FLAT_Q)),
        }
    }

    /// What it does to `freq_hz`.
    fn response_at(&self, freq_hz: f64, rate: f64) -> Complex {
        let mut h = self.driver.response_at(freq_hz, rate)
            * self.breakup.response_at(freq_hz, rate)
            * self.edge.response_at(freq_hz, rate);
        if let Some(port) = self.port {
            h = h * port.response_at(freq_hz, rate);
        }
        if let Some(coil) = self.coil {
            h = h * coil.response_at(freq_hz, rate);
        }
        h
    }
}

/// A box's running filters.
#[derive(Clone, Copy, Debug, Default)]
struct SpeakerState {
    driver: Svf,
    port: Svf,
    breakup: Svf,
    edge: Svf,
    coil: Svf,
}

impl SpeakerState {
    fn tune(&mut self, speaker: &Speaker, rate: f64) {
        self.driver
            .set_coefficients(speaker.driver.coefficients(rate));
        if let Some(port) = speaker.port {
            self.port.set_coefficients(port.coefficients(rate));
        }
        self.breakup
            .set_coefficients(speaker.breakup.coefficients(rate));
        self.edge.set_coefficients(speaker.edge.coefficients(rate));
        if let Some(coil) = speaker.coil {
            self.coil.set_coefficients(coil.coefficients(rate));
        }
    }

    /// ⚠ In the original's order — driver, port, break-up, edge — so the panel's own box
    /// is the sound it always was.
    #[inline]
    fn process(&mut self, speaker: &Speaker, x: f64) -> f64 {
        let mut signal = self.driver.process(x);
        if speaker.port.is_some() {
            signal = self.port.process(signal);
        }
        signal = self.breakup.process(signal);
        signal = self.edge.process(signal);
        if speaker.coil.is_some() {
            signal = self.coil.process(signal);
        }
        signal
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

/// ⛔ **A microphone, placed**: its proximity, its capsule and where it points.
#[derive(Clone, Copy, Debug)]
struct Placement {
    proximity: Band,
    presence: Band,
    top: Band,
    bell: Option<Band>,
    position: Option<(Band, Band)>,
}

impl Placement {
    /// Microphone `kind` at `distance_cm`, `axis_degrees` off axis, at `position`.
    fn new(kind: usize, distance_cm: f64, axis_degrees: f64, position: usize) -> Self {
        let capsule = MICROPHONES.get(kind).copied().unwrap_or(MICROPHONES[0]);
        let axis = axis_degrees.abs() / 90.0;
        let bell = (capsule.bell.1 != 0.0).then(|| Band::bell(capsule.bell.0, 1.0, capsule.bell.1));
        let position = POSITIONS.get(position).copied().flatten().map(
            |((shelf_hz, shelf_db), (hz, db, low))| {
                (
                    Band::high_shelf(shelf_hz, FLAT_Q, shelf_db),
                    if low {
                        Band::low_shelf(hz, FLAT_Q, db)
                    } else {
                        Band::bell(hz, 1.2, db)
                    },
                )
            },
        );
        Self {
            proximity: Band::low_shelf(
                180.0,
                FLAT_Q,
                proximity_db(distance_cm) * capsule.proximity,
            ),
            presence: Band::high_shelf(3_500.0, FLAT_Q, capsule.presence_db),
            // ⛔ Off-axis is darker, and that is the single most useful control
            // on a cabinet: it is how an engineer tames a bright speaker
            // without touching an equaliser.
            top: Band::low_pass((capsule.top_hz * (1.0 - axis * 0.6)).max(1_500.0), FLAT_Q),
            bell,
            position,
        }
    }

    fn response_at(&self, freq_hz: f64, rate: f64) -> Complex {
        let mut h = self.proximity.response_at(freq_hz, rate)
            * self.presence.response_at(freq_hz, rate)
            * self.top.response_at(freq_hz, rate);
        if let Some(bell) = self.bell {
            h = h * bell.response_at(freq_hz, rate);
        }
        if let Some((a, b)) = self.position {
            h = h * a.response_at(freq_hz, rate) * b.response_at(freq_hz, rate);
        }
        h
    }
}

/// ⛔ **The proximity lift a directional microphone gives at `distance_cm`**, in decibels.
///
/// ▶ A directional microphone lifts the bass as it gets close, and it is the
/// reason a cabinet miked at 5 cm sounds bigger than the same cabinet at a
/// metre. ⚠ One function, because the panel draws it and the audio applies
/// it — and they were two before, which is why the curve said −7.27 dB at
/// 80 Hz while the audio did +1.07. ⚠ Each microphone scales it by its pattern.
fn proximity_db(distance_cm: f64) -> f64 {
    (12.0 * (1.0 - (distance_cm / 30.0).min(1.0))).max(0.0)
}

/// A microphone's running filters and its air.
struct MicState {
    proximity: Svf,
    presence: Svf,
    top: Svf,
    bell: Svf,
    position: [Svf; 2],
    cut: Svf,
    air: DelayLine,
    /// ⚠ The air's read weights, kept while the distance holds ([`DelayLine::read_kept`],
    /// TASK-655): solving them was thirty divides a microphone a channel a frame.
    air_kernel: LagrangeKernel,
}

impl MicState {
    fn new(max_delay: usize) -> Self {
        Self {
            proximity: Svf::default(),
            presence: Svf::default(),
            top: Svf::default(),
            bell: Svf::default(),
            position: [Svf::default(); 2],
            cut: Svf::default(),
            air: DelayLine::new(max_delay),
            air_kernel: LagrangeKernel::new(),
        }
    }

    fn tune(&mut self, placement: &Placement, cut: &Band, rate: f64) {
        self.proximity
            .set_coefficients(placement.proximity.coefficients(rate));
        self.presence
            .set_coefficients(placement.presence.coefficients(rate));
        self.top.set_coefficients(placement.top.coefficients(rate));
        if let Some(bell) = placement.bell {
            self.bell.set_coefficients(bell.coefficients(rate));
        }
        if let Some((a, b)) = placement.position {
            self.position[0].set_coefficients(a.coefficients(rate));
            self.position[1].set_coefficients(b.coefficients(rate));
        }
        self.cut.set_coefficients(cut.coefficients(rate));
    }

    /// ⚠ In the original's order — proximity, presence, top, low cut, the air — so the
    /// panel's original three microphones at the cap are the sound they always were.
    #[inline]
    fn process(&mut self, placement: &Placement, x: f64, air_samples: f64) -> f64 {
        let mut signal = self.proximity.process(x);
        signal = self.presence.process(signal);
        signal = self.top.process(signal);
        if placement.bell.is_some() {
            signal = self.bell.process(signal);
        }
        if placement.position.is_some() {
            let first = self.position[0].process(signal);
            signal = self.position[1].process(first);
        }
        signal = self.cut.process(signal);
        self.air.write(signal);
        self.air
            .read_kept(air_samples.max(1.0), &mut self.air_kernel)
    }

    fn reset(&mut self) {
        self.proximity.reset();
        self.presence.reset();
        self.top.reset();
        self.bell.reset();
        for filter in &mut self.position {
            filter.reset();
        }
        self.cut.reset();
        self.air.reset();
    }
}

/// Everything `Wavelyne Cabinet` needs one of per channel.
struct CabinetChannel {
    /// The first microphone's box (every microphone set to *Same* hears it too).
    main: SpeakerState,
    /// The extra microphones' own boxes, when they have one.
    boxes: [SpeakerState; EXTRA_MICS],
    /// The microphones.
    mics: Vec<MicState>,
}

impl CabinetChannel {
    /// A channel sized for the rate.
    fn new(sample_rate: f64) -> Self {
        // ⚠ The air of the farthest microphone and the longest delay, with room to spare.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reach = ((0.01 + MAX_MIC_DELAY_MS / 1_000.0) * sample_rate) as usize + 64;
        Self {
            main: SpeakerState::default(),
            boxes: [SpeakerState::default(); EXTRA_MICS],
            mics: (0..MICS_IN_ALL).map(|_| MicState::new(reach)).collect(),
        }
    }

    /// Empty everything.
    fn reset(&mut self) {
        self.main.reset();
        for state in &mut self.boxes {
            state.reset();
        }
        for mic in &mut self.mics {
            mic.reset();
        }
    }
}

/// ⛔ **One microphone's settings this block**, as the audio and the curve both read them.
#[derive(Clone, Copy, Debug)]
struct Setup {
    /// Heard at all (on, and soloed if anything is).
    heard: bool,
    /// Its own box, or `None` for the first microphone's.
    speaker: Option<Speaker>,
    placement: Placement,
    /// Distance and delay, in samples.
    air_samples: f64,
    /// Level and polarity.
    gain: f64,
    /// The balance's left and right.
    pan: (f64, f64),
}

/// ⛔ **A chosen cabinet is its own speaker and box**: the Custom panel's knobs shape only the
/// Custom one ([`Speaker::from_knobs`]).
const CUSTOM_CABINET_ONLY: Idle = Idle {
    key: "customCabinetOnly",
    english: "Shapes the Custom cabinet. A chosen cabinet brings its own speaker and box.",
};
/// An open or closed box has no port to tune.
const PORTED_ONLY: Idle = Idle {
    key: "portedOnly",
    english: "Tunes a ported enclosure. This one has no port.",
};

/// ⛔⛔ **WHY CONTROL `index` DOES NOTHING, AS THE CABINET STANDS** — [`StockDevice::idle`], and
/// `registry::idle` for a rack card: one answer, from the controls alone.
pub(crate) fn idle_at(params: &Params, index: usize) -> Option<Idle> {
    let custom = params.index_at(cabinet::CABINET) == 0;
    match index {
        cabinet::DRIVER_SIZE
        | cabinet::BREAK_UP
        | cabinet::ENCLOSURE
        | cabinet::PORT_TUNE
        | cabinet::DAMPING
            if !custom =>
        {
            Some(CUSTOM_CABINET_ONLY)
        }
        cabinet::PORT_TUNE if params.index_at(cabinet::ENCLOSURE) <= ENCLOSURE_CLOSED => {
            Some(PORTED_ONLY)
        }
        _ => None,
    }
}

/// The two rooms.
const ROOMS: [(f64, f64, f64); 2] = [(0.3, 0.35, 5_000.0), (0.8, 0.9, 4_000.0)];

/// `Wavelyne Cabinet` — the modelled cabinet.
pub(crate) struct Cabinet {
    /// Its controls.
    params: Params,
    /// One of everything per channel.
    channels: Vec<CabinetChannel>,
    /// The room, as a short tank.
    room: Fdn,
    /// Which room it was last set to.
    room_kind: usize,
    /// Each microphone's level, smoothed.
    gains: [Smoothed; MICS_IN_ALL],
    /// The bass and treble after it all, both sides.
    after: [[Svf; 2]; CHANNELS],
    /// Output trim, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Cabinet {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: Vec::new(),
            room: Fdn::new(48_000.0),
            room_kind: 0,
            gains: [Smoothed::glide(1.0); MICS_IN_ALL],
            after: [[Svf::default(); 2]; CHANNELS],
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// The first microphone's box: the panel's own, or a design.
    fn main_speaker(&self) -> Speaker {
        match self.params.index_at(cabinet::CABINET) {
            0 => Speaker::from_knobs(&self.params),
            n => Speaker::from_design(&CABINETS[(n - 1).min(CABINETS.len() - 1)]),
        }
    }

    /// The first index of extra microphone `m`'s controls.
    const fn extra(m: usize) -> usize {
        EXTRA + m * PER_MIC
    }

    /// ⛔ **Every microphone's settings**, the same for the audio and the curve.
    fn setups(&self) -> [Option<Setup>; MICS_IN_ALL] {
        let p = &self.params;
        let rate = self.sample_rate;
        let air = |distance_cm: f64| distance_cm / 100.0 / 343.0 * rate;
        let polarity = |index: usize| if p.on(index) { -1.0 } else { 1.0 };
        let mut solo = p.on(cabinet::MIC_SOLO);
        for m in 0..EXTRA_MICS {
            let base = Self::extra(m);
            solo |= p.index_at(base + X_MIC) > 0 && p.on(base + X_SOLO);
        }
        let mut setups = [None; MICS_IN_ALL];
        setups[0] = Some(Setup {
            heard: !solo || p.on(cabinet::MIC_SOLO),
            speaker: None,
            placement: Placement::new(
                p.index_at(cabinet::MIC_TYPE),
                p.get(cabinet::MIC_DISTANCE),
                p.get(cabinet::MIC_AXIS),
                p.index_at(cabinet::MIC_POSITION),
            ),
            // ⚠ 343 m/s, so a centimetre is 29 microseconds.
            air_samples: air(p.get(cabinet::MIC_DISTANCE)),
            gain: level::from_db(p.get(cabinet::MIC_LEVEL)) * polarity(cabinet::MIC_POLARITY),
            pan: level::balance_gains(p.get(cabinet::MIC_PAN) / 100.0),
        });
        for m in 0..EXTRA_MICS {
            let base = Self::extra(m);
            let kind = p.index_at(base + X_MIC);
            if kind == 0 {
                continue;
            }
            let speaker = match p.index_at(base + X_CABINET) {
                0 => None,
                n => Some(Speaker::from_design(
                    &CABINETS[(n - 1).min(CABINETS.len() - 1)],
                )),
            };
            setups[m + 1] = Some(Setup {
                heard: !solo || p.on(base + X_SOLO),
                speaker,
                placement: Placement::new(
                    kind - 1,
                    p.get(base + X_DISTANCE),
                    0.0,
                    p.index_at(base + X_POSITION),
                ),
                air_samples: air(p.get(base + X_DISTANCE)) + p.get(base + X_DELAY) / 1_000.0 * rate,
                gain: level::from_db(p.get(base + X_LEVEL)) * polarity(base + X_POLARITY),
                pan: level::balance_gains(p.get(base + X_PAN) / 100.0),
            });
        }
        setups
    }

    /// Whether any extra microphone is on.
    fn extras_on(&self) -> bool {
        (0..EXTRA_MICS).any(|m| self.params.index_at(Self::extra(m) + X_MIC) > 0)
    }

    /// The bass and treble after it all, or `None` where flat.
    fn after_bands(&self) -> [Option<Band>; 2] {
        let bass = self.params.get(cabinet::BASS);
        let treble = self.params.get(cabinet::TREBLE);
        [
            (bass != 0.0).then(|| Band::low_shelf(120.0, FLAT_Q, bass)),
            (treble != 0.0).then(|| Band::high_shelf(3_000.0, FLAT_Q, treble)),
        ]
    }

    fn set_room(&mut self, kind: usize) {
        let (size, decay, damping) = ROOMS[kind.min(ROOMS.len() - 1)];
        self.room.set_size(size);
        self.room.set_decay(decay, self.sample_rate);
        self.room.set_damping(damping, self.sample_rate);
        self.room.set_low_decay(1.0, 250.0, self.sample_rate);
        self.room_kind = kind;
    }

    /// The response the panel draws at `freq_hz`, in decibels: every heard microphone's
    /// path, summed with its delay, level, polarity and the left side's balance.
    fn response_db_at(&self, freq_hz: f64) -> f64 {
        let rate = self.sample_rate;
        let main = self.main_speaker();
        let cut =
            Band::high_pass(self.params.get(cabinet::LOW_CUT), FLAT_Q).response_at(freq_hz, rate);
        let mut sum = Complex::ZERO;
        let extras = self.extras_on();
        for setup in self.setups().iter().flatten().filter(|s| s.heard) {
            let speaker = setup.speaker.unwrap_or(main);
            let mut h = speaker.response_at(freq_hz, rate)
                * setup.placement.response_at(freq_hz, rate)
                * cut;
            h = h * (setup.gain * setup.pan.0);
            if extras {
                // ⚠ Delays matter only between microphones: alone, a delay is phase.
                let delay = setup.air_samples.max(1.0);
                h = h * Complex::from_angle(-core::f64::consts::TAU * freq_hz / rate * delay);
            }
            sum = sum + h;
        }
        let magnitude = sum.abs();
        let mut total = if magnitude <= 1e-10 {
            -200.0
        } else {
            20.0 * magnitude.log10()
        };
        for band in self.after_bands().iter().flatten() {
            total += band.coefficients(rate).magnitude_db_at(freq_hz, rate);
        }
        total + self.params.get(cabinet::OUTPUT)
    }
}

impl StockDevice for Cabinet {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.channels = (0..CHANNELS)
            .map(|_| CabinetChannel::new(sample_rate))
            .collect();
        self.room = Fdn::new(sample_rate);
        let kind = self.params.index_at(cabinet::ROOM);
        self.set_room(kind);
        for gain in &mut self.gains {
            gain.prepare(sample_rate);
        }
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(cabinet::OUTPUT)));
        let setups = self.setups();
        for (gain, setup) in self.gains.iter_mut().zip(setups) {
            gain.jump(setup.map_or(0.0, |s| if s.heard { s.gain } else { 0.0 }));
        }
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **The microphone's distance is a real delay and it is NOT
        // latency.** It is the air between the speaker and the microphone,
        // which is the thing the control is for; compensating it would remove
        // exactly what was set. ⚠ A producer using two cabinets and wanting them
        // aligned moves the control, which is how it works in a room.
        0
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
        self.room.reset();
        for side in &mut self.after {
            for filter in side {
                filter.reset();
            }
        }
    }

    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        Some(self.response_db_at(freq_hz))
    }

    fn idle(&self, index: usize) -> Option<Idle> {
        idle_at(&self.params, index)
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.channels.len() < CHANNELS {
            return;
        }
        let rate = self.sample_rate;
        let main = self.main_speaker();
        let setups = self.setups();
        let extras = self.extras_on();
        let cut = Band::high_pass(self.params.get(cabinet::LOW_CUT), FLAT_Q);
        let room_kind = self.params.index_at(cabinet::ROOM);
        if room_kind != self.room_kind {
            self.set_room(room_kind);
        }
        let room = self.params.get(cabinet::ROOM_BLEND) / 100.0;
        let after = self.after_bands();

        // ⛔ **Every design once, for both channels** — the design is shared,
        // the state is not.
        for channel in &mut self.channels {
            channel.main.tune(&main, rate);
            for (m, setup) in setups.iter().enumerate() {
                let Some(setup) = setup else { continue };
                channel.mics[m].tune(&setup.placement, &cut, rate);
                if m > 0 {
                    if let Some(speaker) = &setup.speaker {
                        channel.boxes[m - 1].tune(speaker, rate);
                    }
                }
            }
        }
        for filters in &mut self.after {
            for (filter, band) in filters.iter_mut().zip(after) {
                if let Some(band) = band {
                    filter.set_coefficients(band.coefficients(rate));
                }
            }
        }
        for (gain, setup) in self.gains.iter_mut().zip(setups) {
            gain.set(setup.map_or(0.0, |s| if s.heard { s.gain } else { 0.0 }));
        }
        self.output
            .set(level::from_db(self.params.get(cabinet::OUTPUT)));

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let output = self.output.advance();
            let mut gains = [0.0; MICS_IN_ALL];
            for (gain, smoothed) in gains.iter_mut().zip(&mut self.gains) {
                *gain = smoothed.advance();
            }
            let mut pair = [left[index], right[index]];
            if extras {
                let input = pair;
                let mut mixed = [0.0; CHANNELS];
                for (side, channel) in self.channels.iter_mut().enumerate() {
                    let boxed = channel.main.process(&main, input[side]);
                    for (m, setup) in setups.iter().enumerate() {
                        let Some(setup) = setup else { continue };
                        let into = match (&setup.speaker, m) {
                            (Some(speaker), m) if m > 0 => {
                                channel.boxes[m - 1].process(speaker, input[side])
                            }
                            _ => boxed,
                        };
                        let heard =
                            channel.mics[m].process(&setup.placement, into, setup.air_samples);
                        let pan = if side == 0 { setup.pan.0 } else { setup.pan.1 };
                        mixed[side] += gains[m] * pan * heard;
                    }
                }
                pair = mixed;
            } else {
                // ⛔ One microphone: the original path, sample for sample.
                let first = setups[0].as_ref();
                for (side, (channel, sample)) in
                    self.channels.iter_mut().zip(pair.iter_mut()).enumerate()
                {
                    let Some(setup) = first else { continue };
                    let boxed = channel.main.process(&main, *sample);
                    let heard = channel.mics[0].process(&setup.placement, boxed, setup.air_samples);
                    let pan = if side == 0 { setup.pan.0 } else { setup.pan.1 };
                    *sample = gains[0] * pan * heard;
                }
            }
            if room > 1e-6 {
                let tank = self.room.process(pair, 0.0, 0.0);
                for (sample, wet) in pair.iter_mut().zip(tank) {
                    *sample = room.mul_add(wet - *sample, *sample);
                }
            }
            for (sample, filters) in pair.iter_mut().zip(&mut self.after) {
                for (filter, band) in filters.iter_mut().zip(&after) {
                    if band.is_some() {
                        *sample = filter.process(*sample);
                    }
                }
            }
            left[index] = pair[0] * output;
            right[index] = pair[1] * output;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{measure_db_at, GATE_RATE};

    fn fresh() -> Cabinet {
        let spec = registry::find("cabinet").expect("in the roster");
        let mut cabinet = Cabinet::new(spec);
        cabinet.prepare(GATE_RATE, 512);
        cabinet
    }

    #[test]
    fn the_free_air_resonance_is_where_the_panel_says_it_is() {
        // ⛔⛔ § 2: **within 3 Hz of the specified Thiele-Small target.** ⚠ The
        // target is the model's own — see `free_air_hz`, which is honest about
        // being a first-order law rather than a real driver's parameters — and
        // what is asserted is that the response actually resonates there.
        for inches in [8.0_f64, 10.0, 12.0, 15.0] {
            let mut cabinet = fresh();
            cabinet.set_param(cabinet::DRIVER_SIZE, inches);
            // ⚠ An open back, so the box does not move the corner, and loose
            // damping, so there is a peak to find.
            cabinet.set_param(cabinet::ENCLOSURE, 0.0);
            cabinet.set_param(cabinet::DAMPING, 0.0);
            let target = free_air_hz(inches);

            // ⛔ **A second-order high-pass PEAKS ABOVE ITS CORNER**, at
            // `f₀/√(1 − 1/(2Q²))`. At the Q loose damping gives, an 8-inch
            // driver's 112.5 Hz corner peaks at 125.4 — comparing that peak
            // against the corner is comparing two different numbers, which is
            // what this test did first.
            //
            // ⚠ **And it is measured on the DRIVER's section alone**, because
            // the composite curve has a baffle-edge shelf and a cone break-up
            // peak in it that pull the total's maximum somewhere else entirely.
            let q: f64 = 1.6;
            let expected = target / (1.0 - 1.0 / (2.0 * q * q)).sqrt();
            let driver = cabinet.main_speaker().driver;

            let mut best = (f64::NEG_INFINITY, 0.0);
            let mut probe = target * 0.5;
            while probe < target * 2.0 {
                let db = driver
                    .coefficients(GATE_RATE)
                    .magnitude_db_at(probe, GATE_RATE);
                if db > best.0 {
                    best = (db, probe);
                }
                probe += 0.05;
            }
            assert!(
                (best.1 - expected).abs() < 3.0,
                "a {inches}-inch driver peaked at {:.1} Hz where a {target:.1} Hz resonance at Q {q} puts it at {expected:.1}",
                best.1
            );
        }
    }

    #[test]
    fn a_bigger_cone_resonates_lower() {
        // ⚠ The Thiele-Small fact a producer already knows, and the one number
        // the model is calibrated on: a 12-inch guitar speaker sits at 75 Hz.
        assert!((free_air_hz(12.0) - 75.0).abs() < 1e-9);
        assert!(free_air_hz(15.0) < free_air_hz(12.0));
        assert!(free_air_hz(8.0) > free_air_hz(12.0));
    }

    #[test]
    fn the_selectors_list_every_cabinet_and_microphone_in_order() {
        let spec = registry::find("cabinet").expect("in the roster");
        let cabinets = spec.params[cabinet::CABINET].choices;
        assert_eq!(cabinets.len(), CABINETS.len() + 1);
        assert_eq!(cabinets[0], "Custom");
        for (index, design) in CABINETS.iter().enumerate() {
            assert_eq!(cabinets[index + 1], design.name);
        }
        let mics = spec.params[cabinet::MIC_TYPE].choices;
        assert_eq!(mics.len(), MICROPHONES.len());
        assert_eq!(&mics[..3], ["Dynamic", "Condenser", "Ribbon"]);
        for m in 0..EXTRA_MICS {
            let base = Cabinet::extra(m);
            let choices = spec.params[base + X_MIC].choices;
            assert_eq!(choices[0], "Off");
            assert_eq!(&choices[1..], mics, "Mic {}", m + 2);
            assert_eq!(
                spec.params[base + X_CABINET].choices.len(),
                CABINETS.len() + 1
            );
            assert_eq!(
                spec.params[base + X_POSITION].choices,
                spec.params[cabinet::MIC_POSITION].choices
            );
        }
        assert_eq!(CABINETS.iter().filter(|c| c.bass).count(), 8);
    }

    #[test]
    fn every_cabinet_is_its_own_box() {
        // ⛔ Twenty-six names over one curve would be a list: every pair differs by more
        // than a decibel somewhere between 60 Hz and 8 kHz.
        let probes = [60.0, 120.0, 400.0, 1_500.0, 3_000.0, 5_000.0, 8_000.0];
        let curves: Vec<Vec<f64>> = (0..CABINETS.len())
            .map(|n| {
                let mut cabinet = fresh();
                #[allow(clippy::cast_precision_loss)]
                cabinet.set_param(cabinet::CABINET, (n + 1) as f64);
                probes
                    .iter()
                    .map(|hz| cabinet.response_db_at(*hz))
                    .collect()
            })
            .collect();
        for a in 0..curves.len() {
            for b in a + 1..curves.len() {
                let apart = curves[a]
                    .iter()
                    .zip(&curves[b])
                    .fold(0.0_f64, |most, (x, y)| most.max((x - y).abs()));
                assert!(
                    apart > 1.0,
                    "{} and {} are one cabinet",
                    CABINETS[a].name,
                    CABINETS[b].name
                );
            }
        }
        // ⚠ And the bass cabinets reach lower than the guitar ones.
        let low = |n: usize| curves[n][0] - curves[n][3];
        let bass: f64 = (18..26).map(low).sum::<f64>() / 8.0;
        let guitar: f64 = (0..18).map(low).sum::<f64>() / 18.0;
        assert!(
            bass > guitar + 3.0,
            "bass {bass:.1} against guitar {guitar:.1}"
        );
    }

    #[test]
    fn the_cone_is_darker_than_the_cap() {
        let at = |position: f64| {
            let mut cabinet = fresh();
            cabinet.set_param(cabinet::MIC_POSITION, position);
            cabinet.response_db_at(5_000.0) - cabinet.response_db_at(500.0)
        };
        assert!(at(1.0) < at(0.0) - 1.0);
        assert!(at(2.0) < at(1.0) - 2.0);
    }

    #[test]
    fn two_microphones_comb_where_their_paths_differ_and_the_curve_says_so() {
        // ⛔⛔ A second microphone 0.5 ms behind the first, at the same level, cancels at
        // 1 kHz (half a cycle late) and doubles at 2 kHz — measured, and drawn.
        let mut cabinet = fresh();
        cabinet.set_param(cabinet::ROOM_BLEND, 0.0);
        let base = Cabinet::extra(0);
        cabinet.set_param(base + X_MIC, 1.0);
        cabinet.set_param(base + X_DISTANCE, 5.0);
        cabinet.set_param(base + X_DELAY, 0.5);
        cabinet.settle();
        let drawn_null = cabinet.response_db_at(1_000.0);
        let drawn_peak = cabinet.response_db_at(2_000.0);
        assert!(
            drawn_peak - drawn_null > 20.0,
            "drew {drawn_null:.1} and {drawn_peak:.1}"
        );
        let spec = registry::find("cabinet").expect("in the roster");
        let measure = |hz: f64| {
            let mut copy = registry::build("cabinet", GATE_RATE, 512).expect("built");
            for index in 0..spec.params.len() {
                copy.set_param(index, cabinet.param(index));
            }
            copy.settle();
            measure_db_at(copy.as_mut(), hz, GATE_RATE)
        };
        for hz in [700.0, 1_000.0, 1_500.0, 2_000.0] {
            let drawn = cabinet.response_db_at(hz);
            let heard = measure(hz);
            assert!(
                (drawn - heard).abs() < 1.5,
                "{hz} Hz: drew {drawn:.2}, heard {heard:.2}"
            );
        }
        // ⚠ Polarity: the second inverted, the null moves to where they were in phase.
        cabinet.set_param(base + X_POLARITY, 1.0);
        assert!(cabinet.response_db_at(2_000.0) < cabinet.response_db_at(1_000.0) - 20.0);
    }

    #[test]
    fn solo_hears_only_what_is_soloed() {
        let base = Cabinet::extra(2);
        let mut both = fresh();
        both.set_param(cabinet::ROOM_BLEND, 0.0);
        both.set_param(base + X_MIC, 8.0);
        both.set_param(base + X_DELAY, 0.5);
        let mut solo = fresh();
        solo.set_param(cabinet::ROOM_BLEND, 0.0);
        solo.set_param(base + X_MIC, 8.0);
        solo.set_param(base + X_DELAY, 0.5);
        solo.set_param(cabinet::MIC_SOLO, 1.0);
        let mut alone = fresh();
        alone.set_param(cabinet::ROOM_BLEND, 0.0);
        // ⚠ Soloing the first leaves its curve alone, with no comb in it.
        for hz in [500.0, 1_000.0, 3_000.0] {
            assert!((solo.response_db_at(hz) - alone.response_db_at(hz)).abs() < 1e-6);
        }
        assert!((both.response_db_at(1_000.0) - alone.response_db_at(1_000.0)).abs() > 3.0);
    }

    #[test]
    fn the_large_room_rings_longer_than_the_small() {
        let tail = |room: f64| {
            let mut cabinet = fresh();
            cabinet.set_param(cabinet::ROOM, room);
            cabinet.set_param(cabinet::ROOM_BLEND, 100.0);
            cabinet.prepare(GATE_RATE, 512);
            let mut input = vec![0.0; 48_000];
            input[0] = 1.0;
            let out = crate::testing::render(&mut cabinet, &input, 512);
            out[24_000..].iter().map(|v| v * v).sum::<f64>()
        };
        assert!(tail(1.0) > 10.0 * tail(0.0));
    }

    #[test]
    fn the_bass_and_treble_after_it_shelve_and_are_flat_at_zero() {
        let mut cabinet = fresh();
        let flat = (
            cabinet.response_db_at(80.0),
            cabinet.response_db_at(6_000.0),
        );
        cabinet.set_param(cabinet::BASS, 6.0);
        cabinet.set_param(cabinet::TREBLE, -6.0);
        assert!(cabinet.response_db_at(80.0) > flat.0 + 4.0);
        assert!(cabinet.response_db_at(6_000.0) < flat.1 - 4.0);
    }
}
