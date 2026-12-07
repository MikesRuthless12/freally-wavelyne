//! Test helpers shared by more than one file's tests in `reverb`.

use crate::device::StockDevice;
use crate::registry;
use crate::testing::GATE_RATE;

/// One of the three, prepared at the gate rate.
pub(super) fn reverb(type_id: &str) -> Box<dyn StockDevice> {
    registry::build(type_id, GATE_RATE, 512).expect("built")
}

/// ⛔ **A device's output as a few numbers** — the energy of each side and
/// ten samples — over the host's test signal, two seconds at 480 frames.
fn fingerprint(type_id: &str, settings: &[(usize, f64)]) -> (f64, f64, Vec<f64>) {
    let mut device = registry::build(type_id, GATE_RATE, 512).expect("built");
    for (index, value) in settings {
        device.set_param(*index, *value);
    }
    device.settle();
    let (left, right) = crate::testing::host_signal(96_000);
    let (l, r) = crate::testing::render_stereo(device.as_mut(), &left, &right, 480);
    let energy = |lane: &[f64]| lane.iter().map(|s| s * s).sum::<f64>();
    let picks = [1_000_usize, 20_000, 40_000, 70_000, 90_000]
        .iter()
        .flat_map(|at| [l[*at], r[*at]])
        .collect();
    (energy(&l), energy(&r), picks)
}

/// ⛔⛔ **Asserts `type_id` at `settings` sounds as it did before TASK-643** —
/// the fingerprint recorded by the same render on the tree as it stood then.
///
/// ⚠ A part in a billion: libm's last bit across platforms is far under it,
/// and any change to the sound is far over it.
pub(super) fn assert_unchanged(
    type_id: &str,
    settings: &[(usize, f64)],
    energies: (f64, f64),
    picks: &[f64],
) {
    let (left, right, got) = fingerprint(type_id, settings);
    for (was, now) in [(energies.0, left), (energies.1, right)] {
        assert!(
            ((now - was) / was).abs() < 1e-9,
            "{type_id} {settings:?}: energy {now} where it was {was}"
        );
    }
    for (index, (was, now)) in picks.iter().zip(&got).enumerate() {
        assert!(
            (now - was).abs() < 1e-9,
            "{type_id} {settings:?}: sample {index} is {now} where it was {was}"
        );
    }
}
