//! ⛔⛔ **THE BADGE: DO WE BOTH OWN THIS EXACT PACK?**
//!
//! ▶ **Owner, 2026-09-07:** *"can we check folders byte-by-byte to ensure that
//! sample packs match … put a symbol next to the sample packs that both of them
//! own that are the same?"*
//!
//! ⛔ **It marks and never moves.** The download half was considered and refused
//! the same day: byte-identical is what piracy *produces*, so a match can never
//! say how either person came by the bytes — and where it does match there is
//! nothing to send. See `wavelyne_explorer::pack` for the full reasoning.
//!
//! ## ⚠ What this file is really guarding
//!
//! The cheap pass is the one that will be tempting to stop at, and
//! [`a_pack_that_passes_the_cheap_pass_can_still_differ`] is why it must not be:
//! two different sounds trimmed to the same length have the same name and the
//! same size, and a badge that said *"the same pack"* over that would be telling
//! two producers something false about a licence.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use wavelyne_explorer::pack::{self, Verdict};

// ⚠ Workspace dependencies this test binary does not use directly.
use blake3 as _;
use serde as _;
use sha2 as _;
use ts_rs as _;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("wavelyne-pack-tests").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let Ok(()) = std::fs::create_dir_all(&dir) else {
        panic!("the fixture directory could not be made: {}", dir.display());
    };
    dir
}

/// Writes a float `.wav`, the way `peaks.rs`'s own tests do.
fn write_wav(path: &Path, samples: &[f32]) {
    if let Some(parent) = path.parent() {
        let Ok(()) = std::fs::create_dir_all(parent) else {
            panic!("the fixture directory could not be made");
        };
    }
    let data_bytes = (samples.len() * 4) as u32;
    let Ok(mut file) = File::create(path) else {
        panic!("the fixture wav could not be written: {}", path.display());
    };
    let mut header = Vec::new();
    header.extend_from_slice(b"RIFF");
    header.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    header.extend_from_slice(b"WAVEfmt ");
    header.extend_from_slice(&16_u32.to_le_bytes());
    header.extend_from_slice(&3_u16.to_le_bytes());
    header.extend_from_slice(&1_u16.to_le_bytes());
    header.extend_from_slice(&44_100_u32.to_le_bytes());
    header.extend_from_slice(&(44_100_u32 * 4).to_le_bytes());
    header.extend_from_slice(&4_u16.to_le_bytes());
    header.extend_from_slice(&32_u16.to_le_bytes());
    header.extend_from_slice(b"data");
    header.extend_from_slice(&data_bytes.to_le_bytes());
    let Ok(()) = file.write_all(&header) else {
        panic!("the fixture wav header could not be written");
    };
    for sample in samples {
        let Ok(()) = file.write_all(&sample.to_le_bytes()) else {
            panic!("the fixture wav body could not be written");
        };
    }
}

/// A pack of three samples in two folders, the way a real one nests.
fn build(root: &Path, third: &[f32]) {
    write_wav(
        &root.join("Kicks").join("VEC3 Kick 04.wav"),
        &[0.5, -0.5, 0.25],
    );
    write_wav(
        &root.join("Kicks").join("VEC3 Kick 05.wav"),
        &[0.1, 0.2, 0.3],
    );
    write_wav(&root.join("Snares").join("VEC3 Snare 01.wav"), third);
}

/// ⚠ The caller owns the hashing now — see `pack::contents`. In the product it
/// consults the browser's cache first; here the plain read is the whole story.
fn print_of(root: &Path) -> pack::Print {
    let mut hash = |path: &Path| wavelyne_explorer::peaks::data_sha256(path).ok().flatten();
    let Some(print) = pack::contents(root, &mut hash) else {
        panic!(
            "a pack of three wavs should fingerprint: {}",
            root.display()
        );
    };
    print
}

/// ⛔⛔ **BOTH BOUGHT IT. THE BADGE GOES ON.**
#[test]
fn the_same_pack_on_two_machines_reads_as_the_same() {
    // ⚠ Different parent folders on purpose: two producers do not keep their
    // libraries in the same place, and a fingerprint that depended on where the
    // pack sits would never match anybody.
    let mine = scratch("mine/Packs/Vengeance Essential House 3");
    let theirs = scratch("theirs/Audio/Samples/Vengeance Essential House 3");
    build(&mine, &[0.9, -0.9, 0.0]);
    build(&theirs, &[0.9, -0.9, 0.0]);

    let a = print_of(&mine);
    let b = print_of(&theirs);

    assert_eq!(
        a.against(&b),
        Verdict::Same,
        "⛔⛔ two identical packs in different folders must read as the same, or \
         the badge never appears for anybody"
    );
}

/// ⛔⛔ **THE CASE THE CHEAP PASS CANNOT SEE, AND THE REASON IT IS NOT ENOUGH.**
///
/// ⚠ Same file names, same byte sizes, **different audio**. A badge drawn on the
/// roster alone would say *"you both own this"* over two different records.
#[test]
fn a_pack_that_passes_the_cheap_pass_can_still_differ() {
    let mine = scratch("cheap/mine");
    let theirs = scratch("cheap/theirs");
    build(&mine, &[0.9, -0.9, 0.0]);
    // ⚠ Three samples again, so every file is byte-for-byte the same LENGTH.
    build(&theirs, &[0.1, -0.1, 0.7]);

    let cheap_mine = pack::roster(&mine).expect("a roster");
    let cheap_theirs = pack::roster(&theirs).expect("a roster");
    assert_eq!(
        cheap_mine.roster, cheap_theirs.roster,
        "the fixture is wrong: the cheap pass was supposed to agree here"
    );
    assert_eq!(
        cheap_mine.against(&cheap_theirs),
        Verdict::Probably,
        "⛔ with no contents on either side the answer must be `Probably` — \
         never `Same`. Names and sizes are not a licence."
    );

    let deep_mine = print_of(&mine);
    let deep_theirs = print_of(&theirs);
    assert_eq!(
        deep_mine.against(&deep_theirs),
        Verdict::Differs,
        "⛔⛔ THE BYTE-FOR-BYTE PASS IS BLIND. Two packs with identical names and \
         sizes but different audio read as the same, so the badge would tell two \
         producers they own the same sounds when they do not."
    );
}

/// ⛔ A pack with an extra sample in it is not the same pack.
#[test]
fn one_extra_sample_is_a_different_pack() {
    let mine = scratch("extra/mine");
    let theirs = scratch("extra/theirs");
    build(&mine, &[0.9, -0.9, 0.0]);
    build(&theirs, &[0.9, -0.9, 0.0]);
    write_wav(
        &theirs.join("Snares").join("VEC3 Snare 02.wav"),
        &[0.4, 0.4],
    );

    assert_eq!(
        print_of(&mine).against(&print_of(&theirs)),
        Verdict::Differs,
        "⛔ a pack with one more sample in it must not read as the same — and \
         that extra sample is exactly the one a transfer would have delivered"
    );
}

/// ⛔⛔ **THE DIGEST DOES NOT DEPEND ON THE ORDER THE DISK LISTED THE FILES.**
///
/// ⚠ A directory listing comes back in whatever order the file system feels
/// like, and it is not the same order on two machines. A digest taken over an
/// unstable order would produce a false *"you have different packs"* — the
/// failure that would be blamed on the producer's library rather than on this.
#[test]
fn the_fingerprint_does_not_depend_on_listing_order() {
    let first = scratch("order/first");
    let second = scratch("order/second");

    // ⚠ Written in opposite orders, so any reliance on creation order shows.
    write_wav(&first.join("a").join("one.wav"), &[0.1, 0.2]);
    write_wav(&first.join("b").join("two.wav"), &[0.3, 0.4]);
    write_wav(&first.join("c").join("three.wav"), &[0.5, 0.6]);

    write_wav(&second.join("c").join("three.wav"), &[0.5, 0.6]);
    write_wav(&second.join("b").join("two.wav"), &[0.3, 0.4]);
    write_wav(&second.join("a").join("one.wav"), &[0.1, 0.2]);

    let a = print_of(&first);
    let b = print_of(&second);
    assert_eq!(
        a.roster, b.roster,
        "⛔ the cheap pass depends on listing order"
    );
    assert_eq!(
        a.contents, b.contents,
        "⛔⛔ the byte-for-byte pass depends on listing order"
    );
}

/// ⚠ A pack the producer has and the other does not.
#[test]
fn a_pack_only_one_of_them_has_is_alone() {
    let mine = scratch("alone/mine");
    build(&mine, &[0.9, -0.9, 0.0]);
    let print = print_of(&mine);

    // ⛔ `Alone` is the room's answer when nobody else reported a pack of this
    // name at all — there is no second print to compare against, and that is a
    // different thing from two prints that disagree.
    assert_eq!(
        pack::roster(&scratch("alone/empty")),
        None,
        "⛔ a folder with no audio in it is not a pack and must not be printed"
    );
    assert!(print.contents.is_some(), "the deep pass ran");
}

/// ⛔ Non-audio is ignored, or two producers who both bought the pack disagree
/// over a `.DS_Store`.
#[test]
fn the_vendors_pdf_and_the_os_droppings_are_not_part_of_the_pack() {
    let mine = scratch("noise/mine");
    let theirs = scratch("noise/theirs");
    build(&mine, &[0.9, -0.9, 0.0]);
    build(&theirs, &[0.9, -0.9, 0.0]);

    let Ok(()) = std::fs::write(mine.join("Licence.pdf"), b"not the same bytes at all") else {
        panic!("the fixture pdf could not be written");
    };
    let Ok(()) = std::fs::write(theirs.join(".DS_Store"), b"macOS was here") else {
        panic!("the fixture dot-file could not be written");
    };
    let Ok(()) = std::fs::write(theirs.join("Read Me.txt"), b"thanks for buying") else {
        panic!("the fixture readme could not be written");
    };
    // ⛔ And an mp3, which is the case that used to disable the badge for ever:
    // `AUDIBLE` listed six formats and `peaks::scan` reads only WAVE, so one of
    // these made `contents` answer `None` for the whole pack.
    let Ok(()) = std::fs::write(theirs.join("bonus.mp3"), b"not a wave at all") else {
        panic!("the fixture mp3 could not be written");
    };

    assert_eq!(
        print_of(&mine).against(&print_of(&theirs)),
        Verdict::Same,
        "⛔ a pack must still match when the two copies carry different \
         paperwork — what is being asked is whether the SAMPLES match"
    );
}

/// ⛔⛔ **A PACK, NOT A SEARCH ROOT — AND THAT IS THE DIFFERENCE BETWEEN A BADGE
/// THAT APPEARS AND ONE THAT NEVER DOES.**
///
/// ▶ **Found by review.** The first draft fingerprinted each *root*, and a
/// producer's root is normally the parent of dozens of packs. `Verdict::Same`
/// then required two entire libraries to be byte-identical — and because the deep
/// pass only ran where the cheap one already agreed, it hashed tens of gigabytes
/// in exactly the case it was least useful and never ran in the case the owner
/// asked about.
#[test]
fn a_root_full_of_packs_is_fingerprinted_pack_by_pack() {
    let library = scratch("granularity/Samples");
    build(
        &library.join("Vengeance Essential House 3"),
        &[0.9, -0.9, 0.0],
    );
    build(&library.join("Loopmasters Deep House"), &[0.1, 0.2, 0.3]);

    let packs = pack::packs_under(&library);

    assert_eq!(
        packs.len(),
        2,
        "⛔⛔ a library of two packs must fingerprint as TWO packs, not as one          root — otherwise the badge needs both producers' whole libraries to          match before it ever appears. Got: {packs:?}"
    );
    assert!(packs.iter().all(|pack| pack != &library));

    // ⛔ Two producers who own ONE of the two packs in common still match on it.
    let theirs = scratch("granularity/Theirs");
    build(
        &theirs.join("Vengeance Essential House 3"),
        &[0.9, -0.9, 0.0],
    );
    build(&theirs.join("Something Else Entirely"), &[0.7, 0.7, 0.7]);

    let mine_prints: Vec<pack::Print> = packs.iter().map(|pack| print_of(pack)).collect();
    let their_prints: Vec<pack::Print> = pack::packs_under(&theirs)
        .iter()
        .map(|pack| print_of(pack))
        .collect();

    let best = mine_prints
        .iter()
        .flat_map(|mine| their_prints.iter().map(move |t| mine.against(t)))
        .max()
        .expect("there are prints on both sides");
    assert_eq!(
        best,
        Verdict::Same,
        "⛔⛔ two producers sharing ONE pack out of two must match on it"
    );
}

/// ⚠ `prints_under` is `packs_under` followed by `roster`, walked once.
#[test]
fn prints_under_is_packs_under_with_each_roster() {
    let library = scratch("prints/Samples");
    build(&library.join("Pack A"), &[0.9, -0.9, 0.0]);
    build(&library.join("Pack B"), &[0.1, 0.2, 0.3]);
    let Ok(()) = std::fs::create_dir_all(library.join("Empty")) else {
        panic!("the fixture directory could not be made");
    };
    write_wav(&library.join("loose.wav"), &[0.4, 0.4]);

    let separately: Vec<(PathBuf, pack::Print)> = pack::packs_under(&library)
        .into_iter()
        .filter_map(|pack| pack::roster(&pack).map(|print| (pack, print)))
        .collect();
    assert_eq!(
        separately.len(),
        3,
        "the root and its two packs: {separately:?}"
    );
    assert_eq!(pack::prints_under(&library), separately);
}

/// ⚠ A root that holds samples directly is itself a pack.
#[test]
fn a_root_that_is_itself_a_pack_is_one() {
    let one = scratch("direct/Vengeance Essential House 3");
    build(&one, &[0.9, -0.9, 0.0]);
    write_wav(&one.join("loose.wav"), &[0.4, 0.4]);

    let packs = pack::packs_under(&one);
    assert!(
        packs.contains(&one),
        "⛔ a producer who added a single pack as their root must get that pack"
    );
}
