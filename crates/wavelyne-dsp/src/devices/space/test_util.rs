//! Test helpers shared by more than one file's tests in `space`.

use crate::device::StockDevice;
use crate::registry;
use crate::testing::GATE_RATE;

/// One of the two, prepared at the gate rate.
pub(super) fn device(type_id: &str) -> Box<dyn StockDevice> {
    registry::build(type_id, GATE_RATE, 512).expect("built")
}

/// ⛔ **How much silence a burst waits before it starts.**
///
/// ▶ **Every dry/wet control in this crate is smoothed**, so a device set to
/// 100 % wet takes a few blocks to get there — and for those blocks its
/// output is mostly the DRY input. A measurement that started at sample zero
/// read that ramp: `Wavelyne Room`'s "first reflection" arrived at sample 3 in a
/// 40-metre room and a 3-metre one alike, because what it found was the
/// input leaking through the smoother.
pub(super) const SETTLE: usize = 4_096;

/// ⛔⛔ **Asserts `type_id` at `settings` sounds as it did before TASK-643** —
/// both sides' energy and ten samples of the host's test signal through it,
/// against the same render on the tree as it stood then, to a part in a billion.
pub(super) fn assert_unchanged(
    type_id: &str,
    settings: &[(usize, f64)],
    energies: (f64, f64),
    picks: &[f64],
) {
    let mut device = registry::build(type_id, GATE_RATE, 512).expect("built");
    for (index, value) in settings {
        device.set_param(*index, *value);
    }
    device.settle();
    let (left, right) = crate::testing::host_signal(96_000);
    let (l, r) = crate::testing::render_stereo(device.as_mut(), &left, &right, 480);
    let energy = |lane: &[f64]| lane.iter().map(|s| s * s).sum::<f64>();
    for (was, now) in [(energies.0, energy(&l)), (energies.1, energy(&r))] {
        assert!(
            ((now - was) / was).abs() < 1e-9,
            "{type_id} {settings:?}: energy {now} where it was {was}"
        );
    }
    let got = [1_000_usize, 20_000, 40_000, 70_000, 90_000]
        .iter()
        .flat_map(|at| [l[*at], r[*at]]);
    for (index, (was, now)) in picks.iter().zip(got).enumerate() {
        assert!(
            (now - was).abs() < 1e-9,
            "{type_id} {settings:?}: sample {index} is {now} where it was {was}"
        );
    }
}
