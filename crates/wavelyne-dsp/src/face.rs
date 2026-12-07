//! ⛔⛔ **EVERY DEVICE DECLARES ITS OWN FACE** — TASK-101.
//!
//! ▶ **Owner, 2026-09-04:** *"you cannot have the same type of UI card for every
//! Audio Effect/MIDI effect, like the Limiter has to have it's own, the stock EQ
//! has to have it's own, etc., like Ableton's"*, and *"it should look just as
//! good, if not better than Ableton's UI cards"*.
//!
//! ⛔ **NOT 75 BESPOKE REACT COMPONENTS.** That is Ableton's literal approach
//! and it is the wrong shape here: 75 hand-built faces drift, and this project
//! has one pair of hands. **Each device declares what its face IS; one renderer
//! draws it.**
//!
//! # ⚠ Why this is `visual` + `width` + `headline` and not a list of groups
//!
//! The roadmap sketched `groups: &'static [Group]` beside the other two. ⛔ **A
//! group needs a NAME**, and naming every one of 75 devices' control groups is a
//! question the specs do not answer — inventing 75 sets of names would be
//! guessing, in eighteen languages. ▶ What the specs **do** answer is the
//! ordering: [`crate::device::DeviceSpec::params`] is written headline-first, so
//! *"where the headline stops"* is the one boundary the data really carries.
//! That is [`Face::headline`], and it is what makes a card show a Limiter's
//! threshold rather than its fifth control.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// ⛔ **The picture a device draws above its controls.**
///
/// ⚠ **Every variant is fed by something the DSP already measures** — a curve,
/// a gain reduction, a correlation. ▶ § 3.5: *"these are measurements, not
/// decorations, and the difference is the whole section."* A visual with no
/// measurement behind it would be an animation, which is the thing this rule
/// exists to forbid.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS,
)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum Visual {
    /// ⛔ **No picture at all** — and that is a face too.
    ///
    /// ⚠ A note effect has no waveform, no response and no reduction: drawing an
    /// empty box for one would be worse than drawing nothing.
    #[default]
    None,
    /// The response it applies, on a calibrated frequency axis. ⚠ Fed by
    /// `DevicePanelView::curve`.
    EqCurve,
    /// How much it is taking off, right now. ⚠ Fed by
    /// `DevicePanelView::reduction_db` — the gain the DSP **applied**, never one
    /// computed from the controls.
    GainReduction,
    /// In against out, for a device whose whole character is that shape.
    TransferCurve,
    /// What is there, by frequency.
    Spectrum,
    /// What is there, over time.
    Scope,
    /// Where it is, across the stereo field. ⚠ Fed by
    /// `DevicePanelView::correlation`.
    StereoField,
    /// ⛔ **Its envelopes, each as a voice runs it** — TASK-378, `Wavelyne Modelled Synth`'s
    /// Volume, Filter, Pitch and Pan envelopes. ⚠ Fed by
    /// `DevicePanelView::envelopes`: `crate::contour::trace`, the very runtime
    /// that plays a note, stepped through a held one — never a line drawn from
    /// the controls.
    Envelope,
}

/// ⛔ **How much room the face wants.**
///
/// ⚠ **Three, not a pixel count.** A device that named its own width in pixels
/// would break the rack's layout the first time somebody changed a token, and
/// the panel is themed from tokens for exactly that reason.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS,
)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum Width {
    /// A utility or a note effect — a few controls and no picture.
    Compact,
    /// Most devices.
    #[default]
    Normal,
    /// An analyser, a multiband, a sampler — something with a lot to show.
    Wide,
}

/// ⛔⛔ **WHAT A DEVICE LOOKS LIKE, DECLARED BY THE DEVICE.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Face {
    /// The picture above the controls.
    pub visual: Visual,
    /// How much room it wants.
    pub width: Width,
    /// ⛔ **How many of its controls are the ones a producer reaches for
    /// first**, drawn on the card; the rest live on the panel.
    ///
    /// ⚠ **A count and not a list, because the order is already the answer.**
    /// § 3.4: *"the Controls column of every spec row is the layout"*, written
    /// headline-first — `cutoff` before `keytrack`, `threshold` before `knee`.
    /// ⛔ It must never exceed the device's own control count, and
    /// `every_device_declares_a_face_that_fits_its_controls` is what keeps that
    /// true across seventy-five of them.
    pub headline: u8,
}

impl Face {
    /// ⚠ **The face a device gets when it has nothing particular to show** — no
    /// picture, ordinary width, three headline controls.
    pub const PLAIN: Self = Self {
        visual: Visual::None,
        width: Width::Normal,
        headline: 3,
    };

    /// A face with a picture, at ordinary width.
    #[must_use]
    pub const fn showing(visual: Visual, headline: u8) -> Self {
        Self {
            visual,
            width: Width::Normal,
            headline,
        }
    }

    /// The same, in a wide panel.
    #[must_use]
    pub const fn wide(visual: Visual, headline: u8) -> Self {
        Self {
            visual,
            width: Width::Wide,
            headline,
        }
    }

    /// A small face — a note effect or a utility.
    #[must_use]
    pub const fn compact(headline: u8) -> Self {
        Self {
            visual: Visual::None,
            width: Width::Compact,
            headline,
        }
    }
}
