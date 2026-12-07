//! The drum synthesizer's promises (PRD FR-086, FR-144, FR-145, FR-151):
//! every kit has its sounds on their notes; every sound of every kit, at
//! every perspective, passes its checks; a render is the same bytes every
//! time; and the sampler's filter and envelope behave as the sampler needs.

use wavelyne_drumsynth::dsp::{Ahdsr, Decay, Mode, Stage, Svf};
use wavelyne_drumsynth::{
    checks, each, each_sound, kit, kits, render, render_hit, render_sound, sound_for_note, wav,
    Perspective, Render, LAYERS, RATE, ROBINS,
};

// ⚠ The workspace denies `unused_crate_dependencies`, and a test binary links
// every dependency of its package: these three are the library's and the
// binary's.
use serde as _;
use sha2 as _;
use toml as _;

/// Every electronic kit's sounds: id, notes, choke group.
const ELECTRONIC: [(&str, &[u8], Option<u8>); 27] = [
    ("kick", &[36], None),
    ("kick2", &[35], None),
    ("snare", &[38, 34], None),
    ("snare2", &[40], None),
    ("rim", &[37], None),
    ("clap", &[39], None),
    ("hat_closed", &[42], Some(1)),
    ("hat_pedal", &[44], Some(1)),
    ("hat_open", &[46], Some(1)),
    ("tom_low", &[41, 43], None),
    ("tom_mid", &[45, 47], None),
    ("tom_high", &[48, 50], None),
    ("crash", &[49, 57, 52, 55], None),
    ("ride", &[51, 59], None),
    ("ride_bell", &[53], None),
    ("tambourine", &[54], None),
    ("cowbell", &[56], None),
    ("bongo", &[60, 61], None),
    ("conga", &[62, 63, 64], None),
    ("timbale", &[65, 66], None),
    ("claves", &[75], None),
    ("woodblock", &[76, 77], None),
    ("triangle", &[80, 81], None),
    ("shaker", &[82, 69, 70], None),
    ("riser", &[27], None),
    ("impact", &[28], None),
    ("reverse", &[29], None),
];

/// The Studio kit's sounds.
const STUDIO: [(&str, &[u8], Option<u8>); 29] = [
    ("kick", &[36, 35], None),
    ("snare", &[38, 34], None),
    ("rimshot", &[40, 39], None),
    ("cross_stick", &[37], None),
    ("snare_brush", &[], None),
    ("brush_sweep", &[], None),
    ("hat_closed", &[42], Some(1)),
    ("hat_open", &[46], Some(1)),
    ("hat_pedal", &[44], Some(1)),
    ("hat_splash", &[], Some(1)),
    ("tom1", &[50], None),
    ("tom2", &[48, 47], None),
    ("tom3", &[45, 43], None),
    ("tom4", &[41], None),
    ("crash_left", &[49], None),
    ("crash_right", &[57], None),
    ("ride", &[51, 59], None),
    ("ride_bell", &[53], None),
    ("china", &[52], None),
    ("splash", &[55], None),
    ("cowbell", &[56], None),
    ("tambourine", &[54], None),
    ("shaker", &[82, 69, 70], None),
    ("claves", &[75], None),
    ("bongo", &[60, 61], None),
    ("conga", &[62, 63, 64], None),
    ("timbale", &[65, 66], None),
    ("woodblock", &[76, 77], None),
    ("triangle", &[80, 81], None),
];

#[test]
fn every_kit_has_its_sounds_on_their_notes() {
    let ids: Vec<&str> = kits().iter().map(|k| k.id.as_str()).collect();
    assert_eq!(ids, ["sub", "floor", "neon", "wire", "studio"]);
    for k in kits() {
        let want: &[(&str, &[u8], Option<u8>)] = if k.acoustic { &STUDIO } else { &ELECTRONIC };
        assert_eq!(k.acoustic, k.id == "studio");
        let have: Vec<(&str, &[u8], Option<u8>)> = k
            .sounds
            .iter()
            .map(|s| (s.id.as_str(), s.notes.as_slice(), s.choke))
            .collect();
        assert_eq!(have, want, "{}'s sounds", k.id);
        if k.acoustic {
            assert!(k.sounds.iter().all(|s| !s.stereo), "the Close mic is mono");
            assert_eq!(k.perspectives(), Perspective::ALL);
        } else {
            assert_eq!(k.perspectives(), [Perspective::Close]);
        }
    }
}

#[test]
fn sound_for_note_covers_every_listed_note() {
    for k in kits() {
        for s in &k.sounds {
            for &n in &s.notes {
                assert_eq!(
                    sound_for_note(&k.id, n).map(|f| f.id.as_str()),
                    Some(s.id.as_str()),
                    "{} note {n}",
                    k.id
                );
            }
        }
        // A note no sound lists has none, and an unknown kit has nothing.
        assert!(sound_for_note(&k.id, 100).is_none());
    }
    assert!(sound_for_note("no-such-kit", 36).is_none());
}

#[test]
fn an_unknown_kit_sound_layer_or_perspective_renders_nothing() {
    assert!(render("no-such-kit", "kick", 0, 0, Perspective::Close).is_none());
    assert!(render("sub", "no-such-sound", 0, 0, Perspective::Close).is_none());
    assert!(render("sub", "kick", LAYERS, 0, Perspective::Close).is_none());
    assert!(render("sub", "kick", 0, ROBINS, Perspective::Close).is_none());
    assert!(render("sub", "kick", 0, 0, Perspective::Overheads).is_none());
    assert!(render("sub", "kick", 0, 0, Perspective::Room).is_none());
    assert!(render("studio", "kick", 0, 0, Perspective::Room).is_some());
    assert!(kit("studio").is_some_and(|k| k.sound("snare").is_some()));
}

#[test]
fn rendering_twice_gives_identical_bytes() {
    let cases = [
        ("sub", "kick"),
        ("sub", "clap"),
        ("floor", "hat_open"),
        ("neon", "snare"),
        ("wire", "crash"),
        ("studio", "snare"),
        ("studio", "ride"),
        ("studio", "tom3"),
    ];
    for (k, s) in cases {
        let persp = kit(k).unwrap().perspectives();
        for layer in [0, LAYERS - 1] {
            let robin = layer % ROBINS;
            let hit = render_hit(k, s, layer, robin).unwrap();
            assert_eq!(hit.len(), persp.len());
            for (p, r) in hit {
                let again = render(k, s, layer, robin, p).unwrap();
                assert_eq!(
                    wav::encode_24(&r),
                    wav::encode_24(&again),
                    "{k}/{s} v{layer} {p:?}: two renders differ"
                );
            }
        }
    }
}

#[test]
fn every_sound_of_every_kit_passes_its_checks() {
    let problems = each_sound(4, |k, s| {
        render_sound(k, s).expect("a listed sound").problems
    });
    let problems = problems.concat();
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// ⛔ **Every file is the bytes `kits/manifest.json` names** — the manifest
/// regenerated by the `drumsynth` binary itself and compared whole.
///
/// ▶ Written in Phase M1 (TASK-318) when the crate came from Freally Handscore:
/// there, the `drums:check` script gate held this promise on both CI legs, and
/// the script did not come with the crate. Run through the binary rather than
/// re-formatted here, so the manifest a person regenerates and the one this
/// test reads cannot be two different texts. ⚠ A changed recipe or a changed
/// render is a new manifest, committed with the change that made it.
#[test]
fn every_file_is_the_bytes_its_manifest_names() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_drumsynth"))
        .args(["manifest", "--jobs", "4"])
        .output()
        .expect("the drumsynth binary runs");
    assert!(
        out.status.success(),
        "drumsynth manifest failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let printed = String::from_utf8(out.stdout).expect("the manifest is UTF-8");
    // ⚠ Line endings normalised on both sides: `.gitattributes` checks the
    // manifest out LF, and the binary's `println!` is LF everywhere too, but a
    // checkout with `core.autocrlf` must not read as a changed sound.
    let committed = include_str!("../kits/manifest.json").replace("\r\n", "\n");
    assert!(
        printed.replace("\r\n", "\n").trim_end() == committed.trim_end(),
        "the rendered sounds are not kits/manifest.json: regenerate it with \
         `drumsynth manifest` and commit it with the change that moved them"
    );
}

#[test]
fn the_checks_catch_a_click_dc_a_cut_tail_and_twin_robins() {
    let good = render("sub", "snare", LAYERS - 1, 0, Perspective::Close).unwrap();
    let set = |r: &Render| -> [[Render; ROBINS]; LAYERS] {
        std::array::from_fn(|l| {
            std::array::from_fn(|k| {
                let mut x = r.clone();
                let g = [0.3f32, 0.55, 1.0][l] * if k == 0 { 1.0 } else { 0.97 };
                for c in &mut x.channels {
                    for (i, s) in c.iter_mut().enumerate() {
                        *s *= g;
                        if k == 1 && i % 7 == 0 {
                            *s *= 0.5;
                        }
                    }
                }
                x
            })
        })
    };
    assert_eq!(checks::check("good", &set(&good)), Vec::<String>::new());
    let mut click = good.clone();
    click.channels[0][0] = 0.5;
    assert!(checks::check("click", &set(&click))
        .join(" ")
        .contains("start"));
    let mut dc = good.clone();
    dc.channels[0].iter_mut().skip(100).for_each(|s| *s += 0.01);
    assert!(checks::check("dc", &set(&dc)).join(" ").contains("DC"));
    let mut cut = good.clone();
    let n = cut.frames();
    cut.channels[0].truncate(n / 8);
    assert!(checks::check("cut", &set(&cut))
        .join(" ")
        .contains("last 10 ms"));
    let twins: [[Render; ROBINS]; LAYERS] = std::array::from_fn(|l| {
        std::array::from_fn(|_| {
            let mut x = good.clone();
            x.channels[0]
                .iter_mut()
                .for_each(|s| *s *= [0.3, 0.55, 1.0][l]);
            x
        })
    });
    assert!(checks::check("twins", &twins)
        .join(" ")
        .contains("round robins"));
}

/// The steady-state gain of a filter for a sine at `hz`, in dB.
fn gain_db(f: &mut Svf, hz: f32) -> f64 {
    f.reset();
    let n = RATE as usize;
    let (mut inp, mut out) = (0.0f64, 0.0f64);
    for i in 0..n {
        let x = libm::sinf(core::f32::consts::TAU * hz * i as f32 / RATE as f32);
        let y = f.tick(x);
        if i >= n / 2 {
            inp += f64::from(x * x);
            out += f64::from(y * y);
        }
    }
    10.0 * (out / inp).log10()
}

#[test]
fn the_svf_low_pass_at_1khz_passes_100hz_and_cuts_10khz_by_24db() {
    let mut lp = Svf::new(Mode::Low);
    lp.set(1_000.0, 0.0, RATE as f32);
    let pass = gain_db(&mut lp, 100.0);
    let cut = gain_db(&mut lp, 10_000.0);
    assert!(pass.abs() < 0.5, "100 Hz: {pass:.2} dB");
    assert!(cut <= -24.0, "10 kHz: {cut:.2} dB");
    // The high-pass mirrors it; the band-pass is unity at its centre.
    let mut hp = Svf::new(Mode::High);
    hp.set(1_000.0, 0.0, RATE as f32);
    assert!(gain_db(&mut hp, 10_000.0).abs() < 0.5);
    assert!(gain_db(&mut hp, 100.0) <= -24.0);
    let mut bp = Svf::new(Mode::Band);
    bp.set(1_000.0, 0.8, RATE as f32);
    assert!(gain_db(&mut bp, 1_000.0).abs() < 0.5);
    // Resonance peaks at the cutoff.
    lp.set(1_000.0, 0.9, RATE as f32);
    assert!(gain_db(&mut lp, 1_000.0) > 9.0);
}

#[test]
fn the_ahdsr_lands_on_each_stage_boundary() {
    let rate = RATE as f32;
    let ms = |x: u32| x * RATE / 1000;
    let mut e = Ahdsr::new(rate);
    e.set(0.010, 0.005, 0.020, 0.5, 0.030, rate);
    assert!(e.is_idle());
    e.gate(true);
    // Attack: a straight line to 1 on its last sample.
    for i in 1..ms(10) {
        let y = e.tick();
        assert!(
            (y - i as f32 / ms(10) as f32).abs() < 1e-5,
            "attack {i}: {y}"
        );
    }
    assert_eq!(e.tick(), 1.0);
    assert_eq!(e.stage(), Stage::Hold);
    // Hold: at 1.
    for _ in 0..ms(5) {
        assert_eq!(e.tick(), 1.0);
    }
    assert_eq!(e.stage(), Stage::Decay);
    // Decay: falling, landing on the sustain level after its time.
    let mut last = 1.0;
    for _ in 1..ms(20) {
        let y = e.tick();
        assert!(y < last && y > 0.5);
        last = y;
    }
    assert!(
        (last - 0.5).abs() < 0.002,
        "the decay ends within 60 dB of the sustain"
    );
    assert_eq!(e.tick(), 0.5);
    assert_eq!(e.stage(), Stage::Sustain);
    for _ in 0..100 {
        assert_eq!(e.tick(), 0.5);
    }
    // Release: from the sustain to silence after its time, then idle.
    e.gate(false);
    for _ in 1..ms(30) {
        let y = e.tick();
        assert!(y > 0.0 && y < 0.5);
    }
    assert_eq!(e.tick(), 0.0);
    assert!(e.is_idle());
    // A retrigger rises from where it is, never jumping.
    e.gate(true);
    e.tick();
    e.gate(true);
    let before = e.level();
    assert!(e.tick() >= before);
    // A zero attack is at 1 at once; a sustain of 0 is a one-shot.
    let mut one = Ahdsr::new(rate);
    one.set(0.0, 0.0, 0.010, 0.0, 0.010, rate);
    one.gate(true);
    assert_eq!(one.tick(), 1.0);
    for _ in 0..ms(10) {
        one.tick();
    }
    assert!(one.is_idle());
    assert_eq!(one.tick(), 0.0);
}

#[test]
fn a_decay_falls_60db_in_its_time() {
    let mut d = Decay::new(0.5, RATE as f32);
    d.strike(1.0);
    assert_eq!(d.tick(), 1.0);
    let mut y = 1.0;
    for _ in 1..RATE / 2 {
        y = d.tick();
    }
    assert!((y - 0.001).abs() < 0.0001, "{y}");
}

/// ⛔ Gemini's review (2026-12-01), B-27: `each` over no work panicked (`jobs.clamp(1, 0)`, a
/// minimum over its maximum) instead of answering nothing.
#[test]
fn each_over_no_work_answers_nothing() {
    let none: [u32; 0] = [];
    assert!(each(&none, 4, |n| n * 2).is_empty());
    assert_eq!(each(&[1_u32, 2, 3], 8, |n| n * 2), vec![2, 4, 6]);
}
