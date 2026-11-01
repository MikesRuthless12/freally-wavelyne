//! ⛔⛔ **THE SYNTHESISABLE SUBSET OF EBU TECH 3341/3342 — AND THAT NAME IS THE
//! POINT.**
//!
//! § F-17 asks for *"measured values match a reference meter within 0.1 LU on the
//! EBU test set"* and says *"that comparison is the test, not a code review"*.
//! ⛔ **That test cannot exist in this tree and this file does not pretend to be
//! it.** There is no second meter here to compare against, and EBU Tech 3341's
//! material is a set of WAV files that cannot be committed.
//!
//! ▶ **What CAN be done, and is done here**, is the part of the standard whose
//! signals are generated in code and whose expected values the standard states
//! outright:
//!
//! | case | signal | expected |
//! |---|---|---|
//! | 3341 case 1 | 1 kHz sine, −23 dBFS, stereo | −23.0 LUFS-I ± 0.1 |
//! | 3341 case 2 | 1 kHz sine, −33 dBFS, stereo | −33.0 LUFS-I ± 0.1 |
//! | 3341 case 3-ish | −23 LUFS tone beside a −70 LUFS tone | still −23, by the absolute gate |
//! | 3341 case 4-ish | a −23 tone and a tone 20 LU under it | the quiet part is gated out |
//! | true peak | a tone whose inter-sample peaks exceed its samples | dBTP > dBFS |
//! | 3342 | a programme alternating loud and quiet | a range that is neither 0 nor absurd |
//!
//! ⛔ **What is NOT covered, said out loud so nobody reads coverage into
//! silence:** every case defined over real programme material, and **every
//! multichannel case** — EBU 3341's five-channel weighting test needs the
//! +1.5 dB surround weighting and `level.rs` is hard stereo, so the code cannot
//! answer it at all.

// ⚠ The workspace denies `unused_crate_dependencies` and a test binary links
// every dev-dependency. Same stanza as `the_gate_suite.rs`.
use freally_library as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use ts_rs as _;

use wavelyne_dsp::analysis::loudness::{LoudnessRange, TruePeak};
use wavelyne_dsp::level::{to_db, LoudnessMeter};

const RATE: f64 = 48_000.0;

/// A stereo 1 kHz sine at `db` full scale, `seconds` long, pushed through a real
/// [`LoudnessMeter`].
fn integrated_of(db: f64, seconds: f64, hz: f64) -> f64 {
    let mut meter = LoudnessMeter::new(RATE);
    let amplitude = 10.0_f64.powf(db / 20.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (RATE * seconds) as usize;
    for n in 0..frames {
        #[allow(clippy::cast_precision_loss)]
        let phase = std::f64::consts::TAU * hz * n as f64 / RATE;
        let sample = amplitude * phase.sin();
        meter.push([sample, sample]);
    }
    meter.integrated_lufs()
}

#[test]
fn a_minus_twenty_three_tone_reads_minus_twenty_three() {
    // ⛔ EBU Tech 3341 case 1. The number the whole standard is anchored on: a
    // −23 dBFS 1 kHz sine is −23.0 LUFS, because K-weighting is flat at 1 kHz
    // and the −0.691 offset is chosen to make it so.
    let measured = integrated_of(-23.0, 5.0, 1_000.0);
    assert!(
        (measured - -23.0).abs() <= 0.1,
        "a -23 dBFS 1 kHz sine read {measured} LUFS, outside the 0.1 LU tolerance"
    );
}

#[test]
fn a_minus_thirty_three_tone_reads_minus_thirty_three() {
    // ⛔ Case 2 — the anti-vacuity control for case 1. A meter that returned
    // −23 for everything would pass the test above and fail this one.
    let measured = integrated_of(-33.0, 5.0, 1_000.0);
    assert!(
        (measured - -33.0).abs() <= 0.1,
        "a -33 dBFS 1 kHz sine read {measured} LUFS, outside the 0.1 LU tolerance"
    );
}

#[test]
fn silence_beside_a_tone_does_not_drag_the_integrated_figure_down() {
    // ⛔ THE ABSOLUTE GATE, −70 LUFS. Ten seconds of −23 followed by ten of
    // silence must still read −23: an ungated mean would read about −26, and a
    // producer would be told their master is quieter than it is.
    let mut meter = LoudnessMeter::new(RATE);
    let amplitude = 10.0_f64.powf(-23.0 / 20.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (RATE * 10.0) as usize;
    for n in 0..frames {
        #[allow(clippy::cast_precision_loss)]
        let phase = std::f64::consts::TAU * 1_000.0 * n as f64 / RATE;
        let sample = amplitude * phase.sin();
        meter.push([sample, sample]);
    }
    for _ in 0..frames {
        meter.push([0.0, 0.0]);
    }
    let measured = meter.integrated_lufs();
    // ⚠ **It reads −23.07, and −23.07 is the standard's answer.** BS.1770-4's
    // gating blocks are 400 ms overlapped by 75 %, so three of them straddle
    // the moment the tone stops — three quarters, a half and a quarter of it —
    // and all three are over both gates. Their mean against 97 whole blocks
    // is 0.985 of the tone's power: −0.066 dB, most of this tolerance, and not
    // the absolute gate failing. The gate failing reads −26.
    assert!(
        (measured - -23.0).abs() <= 0.1,
        "silence dragged the integrated figure to {measured} LUFS; the absolute gate is not working"
    );
}

#[test]
fn a_part_twenty_five_decibels_down_is_gated_out() {
    // ⛔ THE RELATIVE GATE, 10 LU below the ungated mean. A loud passage beside a
    // much quieter one measures the loud passage.
    let mut meter = LoudnessMeter::new(RATE);
    let loud = 10.0_f64.powf(-23.0 / 20.0);
    let quiet = 10.0_f64.powf(-48.0 / 20.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (RATE * 10.0) as usize;
    for (amplitude, count) in [(loud, frames), (quiet, frames)] {
        for n in 0..count {
            #[allow(clippy::cast_precision_loss)]
            let phase = std::f64::consts::TAU * 1_000.0 * n as f64 / RATE;
            let sample = amplitude * phase.sin();
            meter.push([sample, sample]);
        }
    }
    let measured = meter.integrated_lufs();
    assert!(
        (measured - -23.0).abs() <= 0.5,
        "the quiet half pulled the reading to {measured} LUFS; the relative gate is not working"
    );
}

#[test]
fn true_peak_sees_what_sample_peak_cannot() {
    // ⛔⛔ THE WHOLE REASON THE MODULE EXISTS, and it is a MEASUREMENT rather than
    // a constant: a 997 Hz tone at 48 kHz does not land on its own crests, so the
    // reconstructed waveform rises ABOVE the highest sample. A meter reading
    // sample peak calls that headroom; a limiter set by it clips on playback.
    //
    // ⚠ 997 Hz is the standard's own choice precisely because it is prime-ish
    // against 48 kHz and never repeats a sample phase.
    let amplitude = 10.0_f64.powf(-0.5 / 20.0);
    let mut samples = Vec::with_capacity(4_800);
    let mut sample_peak = 0.0_f64;
    for n in 0..4_800 {
        #[allow(clippy::cast_precision_loss)]
        let phase = std::f64::consts::TAU * 997.0 * n as f64 / RATE;
        let value = amplitude * phase.sin();
        sample_peak = sample_peak.max(value.abs());
        #[allow(clippy::cast_possible_truncation)]
        samples.push(value as f32);
    }

    let mut detector = TruePeak::new(1_024);
    for block in samples.chunks(1_024) {
        detector.push(block);
    }

    let true_peak_db = detector.peak_dbtp();
    let sample_peak_db = to_db(sample_peak);
    assert!(
        true_peak_db > sample_peak_db,
        "true peak {true_peak_db} dBTP did not exceed sample peak {sample_peak_db} dBFS — \
         the oversampling is not reaching the inter-sample peaks"
    );
    // ⚠ And it is not absurd: a sine's true peak is its amplitude, so the reading
    // must land close to the tone's actual level rather than overshooting wildly.
    assert!(
        (true_peak_db - -0.5).abs() < 0.6,
        "true peak read {true_peak_db} dBTP for a -0.5 dBFS tone"
    );
}

#[test]
fn true_peak_reads_silence_as_silence() {
    // ⛔ The anti-vacuity control: a detector that returned a large number
    // unconditionally would pass the test above.
    let mut detector = TruePeak::new(512);
    detector.push(&[0.0_f32; 512]);
    assert!(
        detector.peak_dbtp() < -100.0,
        "silence measured {} dBTP",
        detector.peak_dbtp()
    );
}

#[test]
fn a_programme_that_moves_has_a_range_and_a_flat_one_does_not() {
    // ⛔ EBU Tech 3342. Not an absolute value — the standard's own LRA cases are
    // defined over programme material this tree cannot hold — but the property
    // that makes the number worth showing: a master whose loudness moves has a
    // range, and one that does not have has none.
    let mut flat = LoudnessRange::new();
    for _ in 0..200 {
        flat.push_short_term(-23.0);
    }
    assert!(
        flat.lra() < 0.1,
        "a perfectly flat programme reported a range of {} LU",
        flat.lra()
    );

    let mut moving = LoudnessRange::new();
    for step in 0..200 {
        moving.push_short_term(if step % 2 == 0 { -18.0 } else { -28.0 });
    }
    let range = moving.lra();
    assert!(
        range > 5.0,
        "a programme alternating over 10 LU reported a range of {range} LU"
    );
    assert!(
        range < 15.0,
        "the range came back at {range} LU, far wider than the signal's own spread"
    );
}

#[test]
fn the_range_gate_is_twenty_lu_and_not_ten() {
    // ⛔⛔ THE CLASSIC ERROR, PINNED. EBU 3342's relative gate is −20 LU below the
    // ungated mean; BS.1770's integrated gate is −10 LU. Using −10 here throws
    // away the quiet part of a programme and reports every master as flatter
    // than it is.
    //
    // ⚠ **The first version of this test was wrong and the code was right**, which
    // is worth recording. It used a tail of ten readings in a hundred and expected
    // a wide range — but LRA trims the bottom **10 %** by construction, so a tail
    // that is exactly a tenth is exactly what the percentile removes. The range
    // came back 1.5 LU and that was correct.
    //
    // ▶ **This signal discriminates the two gates sharply.** Thirty readings in a
    // hundred sit 15 LU under the rest, so the ungated power mean is ≈ −21.5:
    //   · a **−10 LU** gate cuts at ≈ −31.5 and DELETES the quiet thirty, leaving a
    //     flat programme and a range of ≈ 0;
    //   · a **−20 LU** gate cuts at ≈ −41.5, keeps them, and the 10th percentile
    //     lands in the quiet group for a range of ≈ 15 LU.
    let mut range = LoudnessRange::new();
    for _ in 0..70 {
        range.push_short_term(-20.0);
    }
    for _ in 0..30 {
        range.push_short_term(-35.0);
    }
    let lra = range.lra();
    assert!(
        lra > 10.0,
        "the quiet third was gated out and the range collapsed to {lra} LU —          the relative gate is -10 LU where EBU 3342 says -20"
    );
}
