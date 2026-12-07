//! The fretted models against their specs (PRD FR-056, FR-068): the manifest
//! `scripts/build-models.mjs` measures from each `.glb` holds, for every fretted
//! instrument on stage (and the bass guitars' 5-string, owner instruction 124), as many
//! frets as its spec, the 12th at half its scale, its nut's width, a string for every
//! note of its tuning, and its fret wire's crowns as `spec()` says — or, on a fretless
//! neck (the upright bass), no wire at all.
//!
//! ▶ **Changed in Phase M1 (TASK-315):** the manifest was `public/models/manifest.json`,
//! measured from the `.glb` models of Handscore's page. Handscore's page — whose mock these
//! goldens fed — comes into Wavelyne in Phase M2, so until then each golden is held here, in
//! `tests/page/`, taken from Handscore's `7949472` byte for byte: the core's output still has
//! its snapshot, and M2 moves it back beside the page's mock.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_score::instruments::ALL;

const MANIFEST: &str = include_str!("page/models-manifest.json");

/// Millimetres: the vitest's tolerances (frets 0.1 mm, crowns 0.05 mm).
const FRET_MM: f64 = 0.1;
const CROWN_MM: f64 = 0.05;

fn num(v: &serde_json::Value) -> f64 {
    v.as_f64().expect("a number")
}

#[test]
fn every_guitar_model_is_built_as_its_spec_says() {
    let manifest: serde_json::Value = serde_json::from_str(MANIFEST).expect("manifest.json reads");
    let mut seen = 0;
    let specs = ALL.into_iter().filter(|id| id.is_fretted()).flat_map(|id| {
        let five = id.has_five_strings().then(|| id.spec_strung(5));
        std::iter::once(id.spec()).chain(five)
    });
    for spec in specs {
        let fretted = spec
            .fretted
            .as_ref()
            .expect("a fretted instrument has a FrettedSpec");
        let entry = &manifest["models"][spec.model.as_str()];
        assert!(
            entry.is_object(),
            "{}: no {}.glb in the manifest",
            spec.id,
            spec.model
        );
        let measured = &entry["fretted"];
        let frets = measured["fretsMm"].as_array().expect("fretsMm");
        assert_eq!(
            frets.len(),
            fretted.frets as usize,
            "{}: its frets",
            spec.id
        );
        let scale = f64::from(fretted.scale_length_mm);
        assert!(
            (2.0 * num(&frets[11]) - scale).abs() <= 2.0 * FRET_MM,
            "{}: twice the 12th fret is {}, not the {scale} mm scale",
            spec.id,
            2.0 * num(&frets[11]),
        );
        for (i, x) in frets.iter().enumerate() {
            let n = i as f64 + 1.0;
            let want = scale - scale / 2f64.powf(n / 12.0);
            assert!(
                (num(x) - want).abs() <= FRET_MM,
                "{}: fret {n} at {x}, not {want:.3}",
                spec.id
            );
        }
        assert!(
            (num(&measured["nutWidthMm"]) - f64::from(fretted.nut_width_mm)).abs() <= FRET_MM,
            "{}: its nut is {} mm wide, not {}",
            spec.id,
            measured["nutWidthMm"],
            fretted.nut_width_mm,
        );
        assert_eq!(
            measured["strings"].as_array().expect("strings").len(),
            fretted.tuning.len(),
            "{}: a string for every note of its tuning",
            spec.id,
        );
        // Its own wire: the profile `spec()` names, in its metal, every crown its size.
        let Some(wire) = &fretted.fret_wire else {
            assert!(
                measured["wires"].as_object().is_some_and(|w| w.is_empty())
                    && measured["swatches"]
                        .as_object()
                        .is_some_and(|w| w.is_empty()),
                "{}: a fretless neck carries no fret wire",
                spec.id
            );
            seen += 1;
            continue;
        };
        let set = &measured["wires"][wire.profile.as_str()];
        assert!(
            set.is_object(),
            "{}: no frets_{} set",
            spec.id,
            wire.profile
        );
        assert_eq!(
            set["material"], "wire_nickelSilver",
            "{}: built in nickel-silver",
            spec.id
        );
        assert_eq!(
            measured["swatches"][wire.material.as_str()],
            format!("wire_{}", wire.material),
            "{}: its metal's swatch",
            spec.id,
        );
        let crowns = set["crownsMm"].as_array().expect("crownsMm");
        assert_eq!(
            crowns.len(),
            fretted.frets as usize,
            "{}: a crown per fret",
            spec.id
        );
        for (i, c) in crowns.iter().enumerate() {
            let (w, h) = (num(&c[1]), num(&c[2]));
            assert!(
                (w - f64::from(wire.crown_width_mm)).abs() <= CROWN_MM
                    && (h - f64::from(wire.crown_height_mm)).abs() <= CROWN_MM,
                "{}: fret {}'s crown is {w} × {h} mm, not {} × {}",
                spec.id,
                i + 1,
                wire.crown_width_mm,
                wire.crown_height_mm,
            );
        }
        seen += 1;
    }
    assert!(
        seen >= 4,
        "at least the four guitars: acoustic, nylon, electric and muted"
    );
}
