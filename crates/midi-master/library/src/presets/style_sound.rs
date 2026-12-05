//! An artist's **sound**, not only an artist's notes (TASK-156).
//!
//! Picking Trap 2010s · 140 BPM · pad should load a bass, a lead and a keys patch alongside
//! the style, so the plugin generates a record that is recognisable before a
//! producer has chosen anything.
//!
//! ## ⛔⛔ DERIVED WITH AN OVERRIDE, NEVER HAND-AUTHORED PER ARTIST
//!
//! There are **1,565** models. A `sounds` block written into each of them is
//! 1,565 edits that rot the first time the taxonomy is re-balanced, and it is
//! precisely the "authored key nothing reads" failure this repository has hit
//! repeatedly — most recently as `drums.percs`, which fifteen shipped models
//! wrote and nothing consumed.
//!
//! So the default is a **rule**: the model's own genre picks the taxonomy genre,
//! and [`super::super::library::random_for_role`] picks an instrument suited to
//! each part, seeded by the model's id. That makes it
//!
//! - **total** — every model on the roster has a sound from the day it lands,
//! - **stable** — the same artist always resolves to the same patch, because the
//!   seed is their id rather than a clock or a counter, and
//! - **distinct** — two trap artists draw different instruments from the same
//!   pool, which is what stops the whole roster sounding like one preset.
//!
//! ⚠ **An authored `sounds` block still wins**, per part, for the cases the rule
//! gets wrong. That is the shape TASK-191 states for instrument roles and the
//! shape this file follows deliberately: the override table is what a human
//! maintains, and the rule covers the rest.
//!
//! ## ⚠ The genre table is the work, and it is small
//!
//! The imported library has 69 genres of its own and this project has 73 style
//! models; they are two vocabularies for one idea. [`taxonomy_genre`] is the
//! table between them, and `every_shipped_genre_reaches_the_taxonomy` walks
//! `data/genres/` so a genre added without a row fails the build rather than
//! silently losing its sound.

use engine::StyleModel;

use super::taxonomy::{Family, Genre, Instrument, Role};
use super::{index_of_genre, VARIATIONS_PER_COMBO};
use crate::library::{format_id, parse_id, signature_for_role};

/// The taxonomy genre a style model's genre means.
///
/// ⛔ **`None` rather than a default.** Quietly answering `HipHop` for an
/// unmapped genre would give a bluegrass model a trap sub and look deliberate —
/// the readout-that-lies failure this project keeps paying for. The gate below
/// is what makes `None` unreachable for anything shipped.
#[must_use]
pub fn taxonomy_genre(id: &str) -> Option<Genre> {
    // ⚠ **Normalised, because the two fields spell a genre differently.**
    // `relatedGenres` carries ids (`boom-bap`) and `genres` carries the labels a
    // producer reads (`boom bap`); both mean the same style, and a table keyed on
    // only one of them would answer for half the roster.
    let id = id.trim().to_ascii_lowercase().replace([' ', '_'], "-");
    Some(match id.as_str() {
        // ── The ones that are the same word ──────────────────────────────
        "afro-house" => Genre::AfroHouse,
        "afrobeats" => Genre::Afrobeats,
        "amapiano" => Genre::Amapiano,
        "dancehall" => Genre::Dancehall,
        "disco" => Genre::Disco,
        "funk" => Genre::Funk,
        "future-bass" => Genre::FutureBass,
        "house" => Genre::House,
        "jazz" => Genre::Jazz,
        "jungle" => Genre::Jungle,
        "liquid-dnb" => Genre::LiquidDnb,
        "lofi-hiphop" => Genre::LoFiHipHop,
        "metal" => Genre::Metal,
        "neurofunk" => Genre::Neurofunk,
        "phonk" => Genre::Phonk,
        "reggaeton" => Genre::Reggaeton,
        "rock" => Genre::Rock,
        "techno" => Genre::Techno,
        "trap" => Genre::Trap,
        "uk-garage" => Genre::UkGarage,

        // ── Trap and its dialects ────────────────────────────────────────
        //
        // ⚠ These read as one genre to the *synth* and as several to the
        // generator, which is the right split: what separates rage from plugg is
        // the beat, not which oscillator plays the lead.
        "atl-swag-rap" | "bouncy-trap" | "dark-plugg" | "dark-trap" | "edm-rage" | "edm-trap"
        | "lowend" | "plugg" | "rage" => Genre::Trap,

        // ── Rap that is not trap ─────────────────────────────────────────
        "boom-bap"
        | "bop"
        | "chicago-bounce"
        | "cloud-rap"
        | "crunk"
        | "detroit-bounce"
        | "atlanta-organic-funk-rap"
        | "emo-rap"
        | "g-funk"
        | "houston-screw"
        | "hyphy"
        | "jerk"
        | "michigan-offgrid"
        | "nola-bounce"
        | "ringtone-club-rap"
        | "west-coast-club" => Genre::HipHop,
        "memphis-rap" => Genre::Phonk,
        "uk-underground" => Genre::Grime,

        // ── Drill ────────────────────────────────────────────────────────
        "chicago-drill" | "ny-drill" | "sexy-drill" | "uk-drill" => Genre::Drill,

        // ── R&B and soul ─────────────────────────────────────────────────
        "pluggnb" | "rnb-2000s" | "trap-soul" => Genre::Rnb,
        "neo-soul" => Genre::Soul,

        // ── Pop ──────────────────────────────────────────────────────────
        //
        // ⚠ **Country lands on Pop and Blues rather than on nothing.** The
        // taxonomy has no country genre, and the honest reading is which of its
        // 69 a country record is nearest: a country-pop production is a pop
        // production, and a shuffle or a train beat is a blues one.
        "country-pop" | "dance-pop" | "pop-2000s" | "pop-2020s" | "pop-60s-70s" => Genre::Pop,
        "country-shuffle" | "country-train" => Genre::Blues,
        "digicore" => Genre::Hyperpop,
        "prog-rock" => Genre::Rock,

        // ── Drum and bass ────────────────────────────────────────────────
        "jump-up-dnb" | "pop-dnb" => Genre::DrumAndBass,

        // ── Club, and the regional house lanes ───────────────────────────
        "baltimore-club" | "jersey-club" | "philly-club" => Genre::Breakbeat,
        "bassline" => Genre::UkGarage,

        // ── The global lane ──────────────────────────────────────────────
        "afroswing" => Genre::Afrobeats,
        "baile-funk" => Genre::Latin,
        "dominican-dembow" => Genre::Reggaeton,

        _ => return None,
    })
}

/// The taxonomy genre this model belongs to.
///
/// ⛔ **In the order the dataset actually answers the question**, which is not
/// the order the fields are declared in:
///
/// 1. **The model's own id.** A *genre* model has no `genres` list naming
///    itself — `boom-bap.json` says `["rap", "boom bap"]`, which are the labels
///    a producer reads. Its id is the genre.
/// 2. **`extends`.** An artist's authored parent is the strongest statement in
///    the file about what they sound like: `g-funk-1990s-92-portamento-worm-lead-8th-note-hats` extends `g-funk`, and its
///    `genres` open with the broader `"rap"`.
/// 3. **`genres`**, then **`relatedGenres`** — the labels and the cross-filter.
///
/// ⚠ **The first entry that MAPS wins, not the first entry.** A model naming a
/// genre this table does not carry falls through to the next one it does, rather
/// than losing its sound over the order somebody listed them in.
#[must_use]
pub fn genre_of(model: &StyleModel) -> Option<Genre> {
    std::iter::once(&model.id)
        .chain(model.extends.iter())
        .chain(model.genres.iter())
        .chain(model.related_genres.iter())
        .find_map(|genre| taxonomy_genre(genre))
}

/// A stable seed for one model's sounds.
///
/// ⛔ **The model's id, not a clock and not a counter.** The same artist has to
/// resolve to the same patch every time the plugin loads them, or a project
/// reopened tomorrow sounds different from the one saved today — and nothing on
/// screen would say why.
fn seed_of(model: &StyleModel) -> u64 {
    engine::rng::derive_seed(0, &format!("style.sound:{}", model.id))
}

/// The four sounds this model means, as addresses the page can load.
///
/// The tuple is `(part, address)` in `Role::PARTS` order, and a part the rule
/// cannot answer for is simply absent rather than carrying a wrong sound.
#[must_use]
pub fn sounds_for(model: &StyleModel) -> Vec<(&'static str, String)> {
    let Some(genre) = genre_of(model) else {
        return Vec::new();
    };
    let genre_index = index_of_genre(genre);
    let seed = seed_of(model);
    let authored = model.blocks.get("sounds");

    let mut out = Vec::new();
    // ⚠ What the melody landed on, because one counter style is defined in terms
    // of it — see [`counter_families`]. Melody is resolved first for that reason
    // and no other; nothing else here reads it.
    let mut melody: Option<Instrument> = None;
    for role in [Role::Melody, Role::Counter, Role::Bass, Role::Chords] {
        let Some(part) = role.part() else { continue };
        // ⛔⛔ **NO BASS INSTRUMENT WHEN THE 808 IS THE BASSLINE** (Mike,
        // 2026-08-30, on Dark Trap 2010s · 140 BPM · church organ being handed a Pluck Bass). 360 of the
        // 2,151 shipped models author `drums.bass808.role: "bassline"`, and
        // `bridge::generate` refuses the Bass part for exactly those — *"their
        // 808 is the bassline — it plays in the drums, so there is no separate
        // bass part to generate"*. Loading an instrument onto a part the app
        // will not write is a control describing something that cannot sound.
        if role == Role::Bass && engine::generators::bass::eight_o_eight_is_the_bass(model) {
            continue;
        }
        // ⛔ **The authored block wins, per part.** A model that names a lead and
        // says nothing about its bass gets its own lead and a derived bass —
        // never all-or-nothing, which would make one override cost the other
        // three.
        if let Some(id) = authored
            .and_then(|block| block.get(part))
            .and_then(|sound| override_id(sound, genre))
        {
            // ⛔ Written down here too (found by the RC mark, 2026-11-12), or an
            // octave-echo counter cannot echo a melody the model named.
            if role == Role::Melody {
                melody = parse_id(&id).map(|preset| preset.instrument);
            }
            out.push((part, id));
            continue;
        }
        // ⛔⛔ **THE MODEL'S OWN RESEARCH, WHICH NOTHING READ UNTIL 2026-08-29.**
        // `melody.timbreHint` is authored 1,966 times and was drawn over by the
        // seeded pick below on every single one of them — Trap 2000s · 140 BPM · soft keys says
        // `soft_keys` and was given a **Hand Bell**. `super::timbre` is the
        // reader and its header carries the measurements.
        //
        // ⚠ **Between the authored block and the draw, deliberately.** An
        // authored `sounds` block is somebody naming a preset; a `timbreHint` is
        // the research describing a sound. The first is more specific, so it
        // still wins; the second beats a dice roll, which is what it always
        // should have done.
        if let Some((instrument, id)) = hinted(model, role, genre) {
            if role == Role::Melody {
                melody = Some(instrument);
            }
            out.push((part, id));
            continue;
        }
        // ⛔⛔ **AND FOR BASS, THE PLAYING IS THE ONLY RESEARCH THERE IS.** No
        // model authors `bassline.timbreHint` — not one of the 1,136 that carry
        // a `bassline` block at all — so the branch above can never fire for
        // this part and every bass in the library came off the dice below.
        // `bassline.rhythm` is authored 914 times and genuinely says something:
        // a walking line is an upright, one that mirrors the kick is a sub, and
        // an independent riff is a Reese in drum and bass. See
        // [`bass_from_playing`].
        if role == Role::Bass {
            if let Some(instrument) = bass_from_playing(model, genre) {
                out.push((
                    part,
                    format_id(&super::PresetId::new(instrument, genre, SIGNATURE)),
                ));
                continue;
            }
        }
        // ⚠ **A domain per role**, so a change to how many instruments suit one
        // part cannot move which instrument another part gets — the rule
        // `random_for_role`'s own note states, applied one level up.
        // ⛔⛔ **BOUNDED BY THE GENRE, AND AT THE SIGNATURE VARIATION.** The
        // unbounded draw gave Trap 2000s · 140 BPM · soft keys a Recorder; drawing a variation 0..23 as
        // well gave every artist an outlier of whatever it landed on. Mike:
        // *"the instruments should also be at a realistic preset … and they
        // should load into the artist/producer's instruments and sound real
        // from the start"*. See `library::signature_for_role`.
        // ⛔⛔ **WHAT THE MODEL'S OWN BLOCK SAYS THE LAYER IS.** Only the melody
        // carries a `timbreHint` — 1,899 of 2,116 — so before this the other
        // three parts of **every** model came from a genre shortlist and nothing
        // else. They are not silent about themselves: a countermelody authors
        // its `styles`, and a chords block authors its extensions and its
        // harmonic rhythm. See [`counter_families`] and [`chord_families`].
        // ⛔ **An octave echo is answered before the draw, not inside it.** It is
        // the melody an octave away — the same instrument — and a *family*
        // preference could only ever get near that: the melody's family is often
        // not on the genre's counter shelf at all (a Brass melody in a hip-hop
        // model), and `preferring` then falls back to the whole shelf and echoes
        // a horn with a bell. Measured on the shipped roster: 68 models.
        if role == Role::Counter {
            if let Some(instrument) = echoes_the_melody(model, melody) {
                out.push((
                    part,
                    format_id(&super::PresetId::new(instrument, genre, SIGNATURE)),
                ));
                continue;
            }
        }
        let prefer = match role {
            Role::Counter => counter_families(model),
            Role::Chords => chord_families(model),
            _ => Vec::new(),
        };
        // ⛔⛔ **THE GENRE'S APPROVED DEFAULT, IN PLACE OF THE DICE** (TASK-234;
        // the owner, 2026-11-02: *"they all sound good"*). ⚠ Unless the model's
        // own blocks ask for a family it is not: a counter that says it is a
        // pad, or seventh chords that want keys, still narrow the choice.
        if let Some(instrument) = super::genre_defaults::default_for(genre, role)
            .filter(|instrument| prefer.is_empty() || prefer.contains(&instrument.family()))
        {
            if role == Role::Melody {
                melody = Some(instrument);
            }
            out.push((
                part,
                format_id(&super::PresetId::new(instrument, genre, SIGNATURE)),
            ));
            continue;
        }
        if let Some(id) = signature_for_role(
            genre_index,
            role,
            engine::rng::derive_seed(seed, part),
            &prefer,
        ) {
            if role == Role::Melody {
                melody = parse_id(&id).map(|preset| preset.instrument);
            }
            out.push((part, id));
        }
    }
    out
}

/// The melody's own instrument, when the counter is an octave echo of it.
///
/// ⚠ **`None` for every other style**, including a block that lists `octave_echo`
/// beside something more specific: `bell_echo` and `sustain_pad` describe a
/// layer of their own, and the order they are read in is [`counter_families`]'.
fn echoes_the_melody(model: &StyleModel, melody: Option<Instrument>) -> Option<Instrument> {
    let melody = melody?;
    let named = counter_styles(model);
    let more_specific = ["bell_echo", "sustain_pad", "arp"];
    if named.iter().any(|style| more_specific.contains(style)) {
        return None;
    }
    named.contains(&"octave_echo").then_some(melody)
}

/// The style names a countermelody block authors, in any of the three shapes
/// `data/` writes them in.
fn counter_styles(model: &StyleModel) -> Vec<&str> {
    match model
        .blocks
        .get("countermelody")
        .and_then(|block| block.get("styles"))
    {
        Some(serde_json::Value::String(one)) => vec![one.as_str()],
        Some(serde_json::Value::Array(all)) => all.iter().filter_map(|v| v.as_str()).collect(),
        Some(serde_json::Value::Object(weighted)) => weighted
            .get("values")
            .and_then(serde_json::Value::as_array)
            .map(|all| all.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// The families a countermelody's own `styles` block asks for.
///
/// ⛔ **`styles` is authored on 1,876 models and said nothing about the sound
/// until now.** It is the one thing every counter block states about itself:
/// `answer_lick` 1,314, `octave_echo` 869, `sustain_pad` 655, `arp` 654,
/// `bell_echo` 294.
///
/// ⚠ **`octave_echo` is the melody's own instrument**, not a family — an octave
/// echo *is* the melody, an octave away, and giving it a different voice is a
/// second line rather than an echo. It is the only place in this module where
/// one part's sound depends on another's, and it is the definition of the layer
/// rather than a preference.
fn counter_families(model: &StyleModel) -> Vec<Family> {
    let named = counter_styles(model);

    // ⚠ **The most specific wins**, in this order: a block that lists both
    // `bell_echo` and `answer_lick` is telling us about a bell.
    if named.contains(&"bell_echo") {
        return vec![Family::Mallet];
    }
    if named.contains(&"sustain_pad") {
        return vec![Family::Pad, Family::Orchestral, Family::Vocal];
    }
    if named.contains(&"arp") {
        return vec![Family::Plucked, Family::Lead];
    }
    // ⚠ `octave_echo` never reaches here — [`echoes_the_melody`] answers it with
    // the instrument itself, above the draw.
    if named.contains(&"answer_lick") {
        return vec![Family::Lead, Family::Keys, Family::Plucked, Family::Vocal];
    }
    Vec::new()
}

/// The families a chords block's own harmony asks for.
///
/// ⛔ **Read from what the model authored about its harmony**, which is the only
/// thing it says about the chords at all: 696 models are seventh-dominant and 96
/// ninth-dominant — jazz, soul and R&B harmony, which is played on keys and not
/// on a saw pad — and 1,530 hold a chord for two bars, which is a sustained
/// layer whatever the genre.
///
/// ⚠ **Order matters and the extensions win.** A ninth chord held for two bars
/// is still a Rhodes; a triad held for two bars is a pad.
fn chord_families(model: &StyleModel) -> Vec<Family> {
    let chords = model.blocks.get("chords");
    let number = |key: &str| {
        chords
            .and_then(|block| block.get("extensions"))
            .and_then(|ext| ext.get(key))
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0)
    };
    let triad = number("triad");
    if number("seventh").max(number("ninth")) > triad {
        return vec![Family::Keys];
    }

    let rhythm = chords.and_then(|block| block.get("harmonicRhythm"));
    let values: Vec<&str> = match rhythm {
        Some(serde_json::Value::String(one)) => vec![one.as_str()],
        Some(serde_json::Value::Object(weighted)) => weighted
            .get("values")
            .and_then(serde_json::Value::as_array)
            .map(|all| all.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    // ⚠ A vamp or a syncopated cell is somebody comping, which is keys or a
    // plucked instrument — never a pad, which cannot articulate a rhythm.
    if values
        .iter()
        .any(|v| *v == "vamp" || *v == "syncopated_cell")
    {
        return vec![Family::Keys, Family::Plucked];
    }
    if values.contains(&"2_bars_per_chord") {
        return vec![Family::Pad, Family::Orchestral];
    }
    Vec::new()
}

/// The signature variation: the instrument as itself, before any exploration.
///
/// ⚠ Named rather than written as `0` at three call sites, because it is a
/// decision — see `presets/mod.rs`, which states it for the whole library.
const SIGNATURE: usize = 0;

/// The bass instrument the model's own **playing** implies, when it authors no
/// timbre for it.
///
/// ⛔⛔ **THE RESEARCH DESCRIBES HOW THE BASS PLAYS AND NEVER WHAT IT IS.** The
/// `bassline` block is authored on 1,136 models and carries `rhythm` (914),
/// `register` (967), `glideProb` (902), `followRootsProb` (1,031),
/// `passingTones` (906) and `anticipationProb` (1,055) — and `timbreHint`
/// **zero** times. So every bass in the library came off the seeded draw, and
/// Mike's question was the right one: *"if the baseline for an artist/producer
/// calls for a reese bass, can we use that ... in the artist's/producer's
/// generations that actually need them."*
///
/// ▶ **`rhythm` is the signal, and it is real.** A walking line is an upright by
/// definition; one that mirrors the kick is a sub locked under it; offbeat
/// eighths are the house and disco electric-bass idiom; and an independent riff
/// is where the genre decides — a Reese in drum and bass, an acid line in
/// techno, a slap in funk.
///
/// ⚠ **Derived, never authored over.** This runs only when the model names no
/// bass sound and no bass hint, so a future `bassline.timbreHint` outranks it
/// without any change here.
fn bass_from_playing(model: &StyleModel, genre: Genre) -> Option<Instrument> {
    let authored = model.blocks.get("bassline")?.get("rhythm")?;
    // ⚠ **A rhythm is a word or a weighted choice between words.** Fifteen
    // models author `{"values": [...], "weights": [...]}` — Jazz 1950s · 93 BPM · acoustic piano picks
    // between `pedal_vamp` and `walking` at 5 to 3 — and reading only the string
    // form dropped every one of them back onto the dice, which is the same
    // silent miss `timbreHint` cost before anything read it.
    let rhythm = match authored.as_str() {
        Some(word) => word,
        None => {
            let values = authored.get("values")?.as_array()?;
            let weights = authored.get("weights").and_then(|w| w.as_array());
            let best = weights.map_or(0, |weights| {
                weights
                    .iter()
                    .enumerate()
                    .max_by(|a, b| {
                        a.1.as_f64()
                            .unwrap_or(0.0)
                            .total_cmp(&b.1.as_f64().unwrap_or(0.0))
                    })
                    .map_or(0, |(at, _)| at)
            });
            values.get(best).or_else(|| values.first())?.as_str()?
        }
    };
    Some(match rhythm {
        // An upright is what "walking" means; nothing else walks.
        "walking" | "boom_chick" => Instrument::UprightBass,
        // ⛔ Locked to the kick on a traditional country or bluegrass record is
        // the upright's boom, not a synth sub (Mike, 2026-11-15): Country (Train Beat) 1990s · 140 BPM · acoustic guitar twang guitar, 4th-note hats,
        // Country (Train Beat) 1990s · 137 BPM · fiddle and steel and Country Pop 1990s · 91 BPM · mandolin and fiddle were each given a Sub Bass.
        "mirror_kick" | "pedal_vamp" if traditional_country(model) => Instrument::UprightBass,
        // Locked to the kick: a sub sits under it rather than beside it.
        "mirror_kick" | "pedal_vamp" => Instrument::SubBass,
        "offbeat_8ths" => match genre {
            Genre::Disco | Genre::Funk | Genre::Soul => Instrument::SlapBass,
            _ => Instrument::PluckBass,
        },
        // An independent riff is the case where the genre carries the meaning.
        _ => match genre {
            Genre::DrumAndBass | Genre::Neurofunk | Genre::LiquidDnb | Genre::Jungle => {
                Instrument::ReeseBass
            }
            Genre::Dubstep | Genre::Riddim | Genre::MelodicDubstep => Instrument::WobbleBass,
            Genre::Techno | Genre::MinimalTechno | Genre::IndustrialTechno => Instrument::AcidBass,
            Genre::Hardstyle | Genre::Hardcore => Instrument::HardBass,
            Genre::Funk | Genre::Disco => Instrument::SlapBass,
            Genre::Jazz | Genre::Blues => Instrument::UprightBass,
            Genre::BigRoom | Genre::FutureBass => Instrument::GrowlBass,
            _ => return None,
        },
    })
}

/// A traditional country or bluegrass style: its genres name the shuffle or
/// the train beat, or bluegrass.
///
/// ⚠ **Its own genres, not its related ones.** A country-pop artist relates
/// to the train beat too, and a pop production is not a traditional one.
fn traditional_country(model: &StyleModel) -> bool {
    std::iter::once(&model.id)
        .chain(model.genres.iter())
        .map(|genre| genre.trim().to_ascii_lowercase().replace([' ', '_'], "-"))
        .any(|genre| {
            genre == "country-shuffle" || genre == "country-train" || genre.contains("bluegrass")
        })
}

/// What this model's own `timbreHint` names for one part, as an address.
///
/// ⛔ **The dataset's block names, not the taxonomy's part names.** They differ
/// on two of the four — `countermelody` and `bassline` in `data/`, `counter` and
/// `bass` in `Role::part` — and reading the wrong one would silently find
/// nothing for half the parts, which is indistinguishable from a model that
/// authored no hint.
fn hinted(model: &StyleModel, role: Role, genre: Genre) -> Option<(Instrument, String)> {
    let block = match role {
        Role::Melody => "melody",
        Role::Counter => "countermelody",
        Role::Bass => "bassline",
        Role::Chords => "chords",
        _ => return None,
    };
    let hint = model.blocks.get(block)?.get("timbreHint")?.as_str()?;
    let (instrument, tone) = super::timbre::resolve(hint)?;
    // ⛔⛔ **PITCHED IS THE ONLY BAR A HINT HAS TO CLEAR, AND THE ROLE TABLE IS
    // NOT IT.** `roles()` says a Vocal-family instrument serves Counter and
    // Chords, so checking it here threw away West Coast Club 2010s · 95 BPM · pitched vocal chop's own
    // `pitched_vocal_chop` and left him a **Harpsichord** — the research
    // outranks a general table about what usually plays what, because it is
    // about *this* artist.
    //
    // ⚠ **What is still refused is what plays no notes**: risers, textures and
    // percussion. The arp, stab, chord synth and drone are pitched, so a model
    // whose research names one gets it (TASK-232), though the dice never deal
    // them — see `timbre::plays_a_part`.
    if !super::timbre::plays_a_part(instrument) {
        return None;
    }
    Some((
        instrument,
        format_id(&super::PresetId::new(instrument, genre, SIGNATURE).with_tone(tone)),
    ))
}

/// One authored `sounds.<part>` entry, as an address.
///
/// ⛔ **Refused rather than coerced.** An instrument name the taxonomy does not
/// carry — a typo, or a name from a build that had more of them — must not
/// quietly become the first instrument in the list, which is the same silent
/// wrong sound `library::parse_id` refuses. It falls back to the derived pick,
/// and `dataset:validate` is what says so at build time.
fn override_id(sound: &serde_json::Value, genre: Genre) -> Option<String> {
    let wanted = sound.get("instrument")?.as_str()?;
    let instrument = *Instrument::ALL
        .iter()
        .find(|instrument| instrument.name().eq_ignore_ascii_case(wanted))?;
    // ⚠ Absent is variation 0, which is a real choice rather than a default: a
    // model naming an instrument and no variation means "that instrument".
    let variation = sound
        .get("variation")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0) as usize;
    if variation >= VARIATIONS_PER_COMBO {
        return None;
    }
    Some(format_id(&super::PresetId::new(
        instrument, genre, variation,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::generators::bass;

    fn shipped() -> std::collections::BTreeMap<String, StyleModel> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("data");
        let scan = engine::dataset::files::scan(&dir).expect("data/ must be readable");
        let (models, errors) = engine::dataset::registry_from(scan.files).resolve_all();
        assert!(errors.is_empty(), "the dataset must resolve: {errors:#?}");
        models
    }

    /// ⛔⛔ **THE MODEL'S OWN RESEARCH IS WHAT IT SOUNDS LIKE.** Trap 2000s · 140 BPM · soft keys's file
    /// says `melody.timbreHint: "soft_keys"` and he was given a **Hand Bell**
    /// until 2026-08-29, because nothing on either side of the bridge read the
    /// field. This is the gate on that never happening quietly again.
    #[test]
    #[ignore = "needs MIDI Master's style dataset, which comes into Wavelyne after the genre fold (roadmap TASK-1340.9)"]
    fn an_artist_gets_the_instrument_their_research_names() {
        let models = shipped();
        let checks: [(&str, &str, Instrument); 4] = [
            (
                "trap-2000s-140-soft-keys",
                "melody",
                Instrument::ElectricPiano,
            ),
            (
                "west-coast-club-2010s-95-pitched-vocal-chop",
                "melody",
                Instrument::VoxChop,
            ),
            ("trap-2010s-138-bright-bell", "melody", Instrument::Bell),
            (
                "pop-2010s-105-warm-grand-piano",
                "melody",
                Instrument::GrandPiano,
            ),
        ];
        for (id, part, want) in checks {
            let Some(model) = models.get(id) else {
                continue; // a roster this build does not ship
            };
            let sounds = sounds_for(model);
            let (_, address) = sounds
                .iter()
                .find(|(name, _)| *name == part)
                .unwrap_or_else(|| panic!("{id} has no {part}"));
            let preset = crate::library::parse_id(address).expect("a valid address");
            assert_eq!(preset.instrument, want, "{id}'s {part}");
        }
    }

    /// ⛔ **The signature, not one of the twenty-four.** Mike, 2026-08-29: *"the
    /// instruments should also be at a realistic preset … and they should load
    /// into the artist/producer's instruments and sound real from the start"*.
    #[test]
    #[ignore = "needs MIDI Master's style dataset, which comes into Wavelyne after the genre fold (roadmap TASK-1340.9)"]
    fn every_default_sound_is_the_signature_variation() {
        let models = shipped();
        let mut wrong = Vec::new();
        for (id, model) in &models {
            if id.starts_with('_') {
                continue;
            }
            for (part, address) in sounds_for(model) {
                let Some(preset) = crate::library::parse_id(&address) else {
                    continue;
                };
                if preset.variation != SIGNATURE {
                    wrong.push(format!("{id}/{part} at variation {}", preset.variation));
                }
            }
        }
        assert!(wrong.is_empty(), "not the signature patch: {wrong:?}");
    }

    /// ⛔⛔ **NO INSTRUMENT ON A PART THE APP REFUSES TO WRITE.** 360 shipped
    /// models author `drums.bass808.role: "bassline"`, and `bridge::generate`
    /// answers those with *"their 808 is the bassline — it plays in the drums,
    /// so there is no separate bass part to generate"*. Mike found the other
    /// half of that on Dark Trap 2010s · 140 BPM · church organ: a **Pluck Bass** loaded onto the lane, named
    /// in the panel, and unreachable by any sound.
    /// ⛔ **The bass a model's own playing implies**, which was a dice roll for
    /// every model in the library until 2026-09-01. Mike: *"if the baseline for
    /// an artist/producer calls for a reese bass, can we use that in there as
    /// well instead of always using just 808s."*
    #[test]
    fn a_walking_line_is_an_upright_and_a_dnb_riff_is_a_reese() {
        let walking = model_with_bass_rhythm("walking");
        assert_eq!(
            bass_from_playing(&walking, Genre::Jazz),
            Some(Instrument::UprightBass),
            "nothing else walks"
        );

        // ⚠ Locked to the kick means it sits *under* the kick, not beside it.
        let mirrored = model_with_bass_rhythm("mirror_kick");
        assert_eq!(
            bass_from_playing(&mirrored, Genre::Trap),
            Some(Instrument::SubBass)
        );

        // The case Mike named: an independent riff, where the genre decides.
        let riff = model_with_bass_rhythm("independent_riff");
        assert_eq!(
            bass_from_playing(&riff, Genre::DrumAndBass),
            Some(Instrument::ReeseBass)
        );
        assert_eq!(
            bass_from_playing(&riff, Genre::Neurofunk),
            Some(Instrument::ReeseBass)
        );
        assert_eq!(
            bass_from_playing(&riff, Genre::Funk),
            Some(Instrument::SlapBass)
        );

        // ⚠ And a genre with no idiom of its own says nothing rather than
        // guessing — the seeded draw is a better answer than a wrong opinion.
        assert_eq!(bass_from_playing(&riff, Genre::Ambient), None);
    }

    /// ⛔ **A traditional country or bluegrass record is played on an upright
    /// or a pluck** (Mike, 2026-11-15). Country (Train Beat) 1990s · 140 BPM · acoustic guitar twang guitar, 4th-note hats, Country (Train Beat) 1990s · 137 BPM · fiddle and steel and Country Pop 1990s · 91 BPM · mandolin and fiddle
    /// were given a Sub Bass, a synth sub under the kick.
    #[test]
    #[ignore = "needs MIDI Master's style dataset, which comes into Wavelyne after the genre fold (roadmap TASK-1340.9)"]
    fn a_traditional_country_or_bluegrass_bass_is_an_upright_or_a_pluck() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("data");
        let scan = engine::dataset::files::scan(&dir).expect("data/ must be readable");
        let registry = engine::dataset::registry_from(scan.files);
        let (models, _) = registry.resolve_all();
        let (mut checked, mut wrong) = (0usize, Vec::new());
        for (id, model) in &models {
            if id.starts_with('_') || !registry.raw(id).is_some_and(traditional) {
                continue;
            }
            let Some((_, address)) = sounds_for(model)
                .into_iter()
                .find(|(part, _)| *part == "bass")
            else {
                continue;
            };
            checked += 1;
            let bass = crate::library::parse_id(&address)
                .expect("a valid address")
                .instrument;
            if !matches!(bass, Instrument::UprightBass | Instrument::PluckBass) {
                wrong.push(format!("{id}: {}", bass.name()));
            }
        }
        assert!(checked > 30, "{checked} traditional styles with a bass");
        assert!(wrong.is_empty(), "{} of {checked}: {wrong:?}", wrong.len());
    }

    /// A traditional country or bluegrass style, read off its own file the way
    /// the roster (and the app leg's spec) reads it: built on a shuffle or a
    /// train beat, or naming a bluegrass genre.
    fn traditional(own: &serde_json::Value) -> bool {
        let words = |key: &str| -> Vec<String> {
            own.get(key)
                .and_then(serde_json::Value::as_array)
                .map(|all| {
                    all.iter()
                        .filter_map(|v| v.as_str().map(str::to_ascii_lowercase))
                        .collect()
                })
                .unwrap_or_default()
        };
        words("extends")
            .first()
            .is_some_and(|base| base == "country-shuffle" || base == "country-train")
            || words("genres")
                .iter()
                .any(|genre| genre.contains("bluegrass"))
    }

    /// ⚠ A model that authors no `bassline.rhythm` is left to the draw.
    #[test]
    fn a_model_with_no_bass_rhythm_is_left_alone() {
        assert_eq!(
            bass_from_playing(&model_json(None), Genre::DrumAndBass),
            None
        );
    }

    fn model_with_bass_rhythm(rhythm: &str) -> StyleModel {
        model_json(Some(rhythm))
    }

    /// ⚠ **Built through serde rather than a struct literal**, because
    /// `StyleModel::blocks` is `#[serde(flatten)]` — the part blocks are
    /// *top-level* keys in the file, and a literal would be asserting a shape
    /// the loader does not actually produce.
    fn model_json(rhythm: Option<&str>) -> StyleModel {
        let mut value = serde_json::json!({
            "id": "test",
            "type": "artist",
            "name": "Test",
        });
        if let Some(rhythm) = rhythm {
            value["bassline"] = serde_json::json!({ "rhythm": rhythm });
        }
        serde_json::from_value(value).expect("a minimal model")
    }

    /// ▶ How much of the roster this actually reaches, as a number rather than a
    /// hope: a rule that fires on a handful of models is not worth the code.
    #[test]
    #[ignore = "needs MIDI Master's style dataset, which comes into Wavelyne after the genre fold (roadmap TASK-1340.9)"]
    fn the_playing_decides_the_bass_for_most_of_the_roster() {
        let models = shipped();
        let (mut derived, mut drawn) = (0usize, 0usize);
        for (id, model) in &models {
            if id.starts_with('_') || bass::eight_o_eight_is_the_bass(model) {
                continue;
            }
            if let Some(genre) = genre_of(model) {
                if bass_from_playing(model, genre).is_some() {
                    derived += 1;
                } else {
                    drawn += 1;
                }
            }
        }
        assert!(
            derived > drawn,
            "the research should decide more basses than the dice: \
             {derived} derived against {drawn} drawn"
        );
    }

    #[test]
    #[ignore = "needs MIDI Master's style dataset, which comes into Wavelyne after the genre fold (roadmap TASK-1340.9)"]
    fn a_model_whose_808_is_the_bass_gets_no_bass_instrument() {
        let models = shipped();
        let mut wrong = Vec::new();
        let mut checked = 0usize;
        for (id, model) in &models {
            if id.starts_with('_') || !bass::eight_o_eight_is_the_bass(model) {
                continue;
            }
            checked += 1;
            if sounds_for(model).iter().any(|(part, _)| *part == "bass") {
                wrong.push(id.clone());
            }
        }
        assert!(checked > 100, "the fixture roster lost the 808 models");
        assert!(wrong.is_empty(), "given a bass they cannot play: {wrong:?}");
    }

    /// ⚠ …and the models that *do* write a bass still get one, or the rule above
    /// would be satisfied by giving nobody anything.
    #[test]
    #[ignore = "needs MIDI Master's style dataset, which comes into Wavelyne after the genre fold (roadmap TASK-1340.9)"]
    fn a_model_that_writes_a_bass_still_gets_one() {
        let models = shipped();
        let mut without = Vec::new();
        for (id, model) in &models {
            if id.starts_with('_')
                || bass::eight_o_eight_is_the_bass(model)
                || !model.blocks.contains_key("bassline")
            {
                continue;
            }
            if !sounds_for(model).iter().any(|(part, _)| *part == "bass") {
                without.push(id.clone());
            }
        }
        assert!(without.is_empty(), "no bass instrument at all: {without:?}");
    }

    /// ⛔⛔ **A COUNTERMELODY'S OWN `styles` DECIDES WHAT IT IS.** It is authored
    /// on 1,876 models — `answer_lick` 1,314, `octave_echo` 869, `sustain_pad`
    /// 655, `arp` 654, `bell_echo` 294 — and until 2026-08-30 the counter of
    /// every model came from a genre shortlist that had never read it.
    #[test]
    #[ignore = "needs MIDI Master's style dataset, which comes into Wavelyne after the genre fold (roadmap TASK-1340.9)"]
    fn a_counter_that_says_it_is_a_pad_is_not_given_a_bell() {
        let models = shipped();
        let mut pads = 0usize;
        let mut wrong = Vec::new();
        for (id, model) in &models {
            if id.starts_with('_') {
                continue;
            }
            // Only the models whose block says `sustain_pad` and nothing more
            // specific — `bell_echo` outranks it, by `counter_families`' order.
            let styles = model
                .blocks
                .get("countermelody")
                .and_then(|block| block.get("styles"))
                .map(|v| v.to_string())
                .unwrap_or_default();
            if !styles.contains("sustain_pad") || styles.contains("bell_echo") {
                continue;
            }
            // …and that authored no `timbreHint`, which outranks the style.
            if model
                .blocks
                .get("countermelody")
                .and_then(|block| block.get("timbreHint"))
                .is_some()
            {
                continue;
            }
            let Some((_, address)) = sounds_for(model)
                .into_iter()
                .find(|(part, _)| *part == "counter")
            else {
                continue;
            };
            let Some(preset) = crate::library::parse_id(&address) else {
                continue;
            };
            pads += 1;
            // A sustained layer: a pad, an orchestral instrument or a voice.
            if !matches!(
                preset.instrument.family(),
                Family::Pad | Family::Orchestral | Family::Vocal
            ) {
                wrong.push(format!("{id} -> {}", preset.instrument.name()));
            }
        }
        assert!(pads > 50, "the fixture roster lost the sustain_pad models");
        assert!(
            wrong.is_empty(),
            "a `sustain_pad` counter that is not sustained: {wrong:?}"
        );
    }

    /// ⛔ **An octave echo is the melody, an octave away.** Giving it a different
    /// voice makes it a second line rather than an echo — the one place in this
    /// module where one part's sound is defined by another's.
    #[test]
    #[ignore = "needs MIDI Master's style dataset, which comes into Wavelyne after the genre fold (roadmap TASK-1340.9)"]
    fn an_octave_echo_answers_in_the_melody_s_own_family() {
        let models = shipped();
        let mut checked = 0usize;
        let mut wrong = Vec::new();
        for (id, model) in &models {
            if id.starts_with('_') {
                continue;
            }
            let styles = model
                .blocks
                .get("countermelody")
                .and_then(|block| block.get("styles"))
                .map(|v| v.to_string())
                .unwrap_or_default();
            // The bare case: an octave echo and nothing more specific beside it.
            if !styles.contains("octave_echo")
                || styles.contains("bell_echo")
                || styles.contains("sustain_pad")
                || styles.contains("arp")
            {
                continue;
            }
            // …and no researched counter instrument, which outranks the style
            // the way it does in `a_counter_that_says_it_is_a_pad_is_not_given_a_bell`:
            // R&B 2000s · 108 BPM · tine e-piano's research names a falsetto stack (TASK-231).
            if model
                .blocks
                .get("countermelody")
                .and_then(|block| block.get("timbreHint"))
                .is_some()
            {
                continue;
            }
            let sounds = sounds_for(model);
            let read = |want: &str| {
                sounds
                    .iter()
                    .find(|(part, _)| *part == want)
                    .and_then(|(_, address)| crate::library::parse_id(address))
            };
            let (Some(melody), Some(counter)) = (read("melody"), read("counter")) else {
                continue;
            };
            checked += 1;
            if melody.instrument.family() != counter.instrument.family() {
                wrong.push(format!(
                    "{id}: melody {} echoed by {}",
                    melody.instrument.name(),
                    counter.instrument.name()
                ));
            }
        }
        assert!(
            checked > 20,
            "the fixture roster lost the octave_echo models"
        );
        assert!(wrong.is_empty(), "an echo in another voice: {wrong:?}");
    }

    /// Every `timbreHint` a model authors, with where: the four part blocks at
    /// the top level and in every mode.
    fn authored_hints(model: &StyleModel) -> Vec<(String, Role, String)> {
        const PARTS: [(&str, Role); 4] = [
            ("melody", Role::Melody),
            ("countermelody", Role::Counter),
            ("chords", Role::Chords),
            ("bassline", Role::Bass),
        ];
        let read = |blocks: &serde_json::Map<String, serde_json::Value>, at: &str| {
            PARTS
                .iter()
                .filter_map(|(block, role)| {
                    let hint = blocks.get(*block)?.get("timbreHint")?.as_str()?;
                    Some((format!("{at}{block}"), *role, hint.to_owned()))
                })
                .collect::<Vec<_>>()
        };
        let top: serde_json::Map<_, _> = model
            .blocks
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut out = read(&top, "");
        for mode in model
            .blocks
            .get("modes")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(blocks) = mode.as_object() {
                let name = mode.get("name").and_then(|n| n.as_str()).unwrap_or("?");
                out.extend(read(blocks, &format!("modes[{name}].")));
            }
        }
        out
    }

    /// ⛔⛔ **TASK-232: EVERY RESEARCHED INSTRUMENT RESOLVES, NONE MISSING, NONE
    /// THAT ERRORS.** A hint the reader cannot answer used to fall back to the
    /// dice in silence: the *"authored key nothing reads"* failure this repo
    /// keeps paying for. Now it fails the build, naming the model and the part.
    ///
    /// For each authored `timbreHint`, at the top level and in every mode:
    /// - it resolves to an instrument (every instrument is on a factory shelf:
    ///   *Instruments* or Factory Expansion 1–4);
    /// - that instrument serves a pitched part (not a riser, a texture or a drum);
    /// - a bass hint lands on a bass, and a model whose 808 IS the bassline
    ///   names an 808 or a sub, or its research contradicts its own drums;
    /// - its address survives the round trip the plugin loads it by;
    /// - it renders above the silence floor in the model's genre.
    #[test]
    #[ignore = "needs MIDI Master's style dataset, which comes into Wavelyne after the genre fold (roadmap TASK-1340.9)"]
    fn every_researched_part_resolves_to_a_factory_instrument() {
        let models = shipped();
        let mut wrong = Vec::new();
        let mut to_render = std::collections::BTreeSet::new();
        let mut hints = 0usize;
        for (id, model) in &models {
            if id.starts_with('_') {
                continue;
            }
            let Some(genre) = genre_of(model) else {
                continue; // `every_shipped_genre_reaches_the_taxonomy` owns this
            };
            for (at, role, hint) in authored_hints(model) {
                hints += 1;
                if super::super::timbre::names_no_instrument(&hint) {
                    continue; // a decision, written down in `NOT_AN_INSTRUMENT`
                }
                let Some((instrument, tone)) = super::super::timbre::resolve(&hint) else {
                    wrong.push(format!(
                        "{id} {at}: {hint:?} names no instrument (teach `timbre.rs` the \
                         noun, or put it on `NOT_AN_INSTRUMENT` if it truly names none)"
                    ));
                    continue;
                };
                if !super::super::timbre::plays_a_part(instrument) {
                    wrong.push(format!(
                        "{id} {at}: {hint:?} is {}, which plays no pitched part",
                        instrument.name()
                    ));
                    continue;
                }
                if role == Role::Bass {
                    if instrument.family() != Family::Bass {
                        wrong.push(format!(
                            "{id} {at}: {hint:?} is {}, not a bass",
                            instrument.name()
                        ));
                    } else if engine::generators::bass::eight_o_eight_is_the_bass(model)
                        && !matches!(instrument, Instrument::Sub808 | Instrument::SubBass)
                    {
                        wrong.push(format!(
                            "{id} {at}: its 808 is the bassline, but {hint:?} is {}",
                            instrument.name()
                        ));
                    }
                }
                let preset =
                    super::super::PresetId::new(instrument, genre, SIGNATURE).with_tone(tone);
                let address = format_id(&preset);
                if parse_id(&address) != Some(preset) {
                    wrong.push(format!("{id} {at}: {address} does not load back"));
                    continue;
                }
                to_render.insert(address);
            }
        }
        assert!(hints > 2_000, "the fixture roster lost its hints: {hints}");

        // ⚠ Each distinct sound once, short and at a low rate: the question is
        // silence, not quality (the realism gates own quality).
        let mut engine = synth::engine::SynthEngine::new(22_050.0);
        for address in &to_render {
            let preset = parse_id(address).expect("checked above");
            let peak = crate::slot::render_slot_held(&mut engine, preset, 0.35, 0.15).map_or(
                0.0,
                |slot| {
                    slot.samples
                        .iter()
                        .fold(0.0f32, |peak, s| peak.max(s.abs()))
                },
            );
            if peak < 1e-3 {
                wrong.push(format!("{address} renders silent (peak {peak:.5})"));
            }
        }
        assert!(
            wrong.is_empty(),
            "{} researched part(s) do not resolve to a sounding factory instrument:\n  {}",
            wrong.len(),
            wrong.join("\n  ")
        );
    }

    #[test]
    #[ignore = "needs MIDI Master's style dataset, which comes into Wavelyne after the genre fold (roadmap TASK-1340.9)"]
    fn every_shipped_genre_reaches_the_taxonomy() {
        // ⛔⛔ THE GATE THAT STOPS THE TABLE ROTTING. A genre added to `data/`
        // without a row here would lose its sound silently — every artist under
        // it would fall through to whatever else they happened to list, or to
        // nothing at all, and no readout would say so.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("data")
            .join("genres");
        let mut missing = Vec::new();
        for entry in std::fs::read_dir(&dir).expect("data/genres must be readable") {
            let path = entry.expect("a readable entry").path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let id = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .expect("a genre file has a stem")
                .to_owned();
            if taxonomy_genre(&id).is_none() {
                missing.push(id);
            }
        }
        assert!(
            missing.is_empty(),
            "these genres have no taxonomy row and would lose their sound: {missing:?}"
        );
    }

    #[test]
    #[ignore = "needs MIDI Master's style dataset, which comes into Wavelyne after the genre fold (roadmap TASK-1340.9)"]
    fn every_model_on_the_roster_gets_a_sound_for_every_pitched_part() {
        // ▶ Totality is the whole reason the default is a rule rather than
        // authored data: 1,565 models, and a hand-written block would have
        // covered whichever handful somebody got to.
        let models = shipped();
        let mut without = Vec::new();
        for (id, model) in &models {
            // ⚠ `_defaults` is the inheritance root rather than a style: it is
            // not selectable, names no genre, and having no sound is correct.
            if id.starts_with('_') {
                continue;
            }
            // ⚠ **Three for a model whose 808 is the bassline**, which is the
            // rule `a_model_whose_808_is_the_bass_gets_no_bass_instrument`
            // states: there is no separate bass part to give a sound to.
            let want = if bass::eight_o_eight_is_the_bass(model) {
                3
            } else {
                4
            };
            let sounds = sounds_for(model);
            if sounds.len() != want {
                without.push((id.clone(), sounds.len()));
            }
        }
        assert!(
            without.is_empty(),
            "these models resolve fewer than four sounds: {:?}",
            &without[..without.len().min(20)]
        );
    }

    #[test]
    #[ignore = "needs MIDI Master's style dataset, which comes into Wavelyne after the genre fold (roadmap TASK-1340.9)"]
    fn an_artist_always_resolves_to_the_same_patch() {
        // ⛔ A project reopened tomorrow must sound like the one saved today.
        let models = shipped();
        let soft_keys = models
            .get("trap-2000s-140-soft-keys")
            .expect("trap-2000s-140-soft-keys is on the roster");
        assert_eq!(sounds_for(soft_keys), sounds_for(soft_keys));
    }

    #[test]
    #[ignore = "needs MIDI Master's style dataset, which comes into Wavelyne after the genre fold (roadmap TASK-1340.9)"]
    fn two_artists_in_one_genre_do_not_share_one_preset() {
        // ▶ Distinct by construction, which is what stops the roster sounding
        // like a single patch. Not a floor: two artists *may* collide on one
        // part, and that is fine — what must not happen is all four matching.
        let models = shipped();
        let soft_keys = models
            .get("trap-2000s-140-soft-keys")
            .expect("trap-2000s-140-soft-keys is on the roster");
        let bright_bell = models
            .get("trap-2010s-138-bright-bell")
            .expect("trap-2010s-138-bright-bell is on the roster");
        assert_ne!(sounds_for(soft_keys), sounds_for(bright_bell));
    }

    #[test]
    #[ignore = "needs MIDI Master's style dataset, which comes into Wavelyne after the genre fold (roadmap TASK-1340.9)"]
    fn a_model_naming_its_own_lead_keeps_its_derived_bass() {
        // ⛔ Per part, never all-or-nothing: one override must not cost the
        // other three.
        let models = shipped();
        let mut model = models
            .get("trap-2000s-140-soft-keys")
            .expect("trap-2000s-140-soft-keys is on the roster")
            .clone();
        let derived = sounds_for(&model);
        model.blocks.insert(
            "sounds".into(),
            serde_json::json!({ "melody": { "instrument": "Flute Lead" } }),
        );
        let with = sounds_for(&model);

        assert_eq!(with.len(), derived.len());
        let named = |sounds: &[(&'static str, String)], part: &str| {
            sounds
                .iter()
                .find(|(name, _)| *name == part)
                .map(|(_, id)| id.clone())
        };
        assert_ne!(named(&with, "melody"), named(&derived, "melody"));
        assert_eq!(named(&with, "bass"), named(&derived, "bass"));
        assert_eq!(named(&with, "chords"), named(&derived, "chords"));
    }

    /// ⛔ **An octave echo echoes the melody the model named** (found by the RC
    /// mark, 2026-11-12). The authored branch was the one road that did not
    /// write down what the melody landed on, so a model naming its own lead
    /// had its octave-echo counter drawn from the genre instead.
    #[test]
    fn an_octave_echo_echoes_an_authored_melody() {
        let model: StyleModel = serde_json::from_value(serde_json::json!({
            "id": "test",
            "type": "artist",
            "name": "Test",
            "genres": ["trap"],
            "sounds": { "melody": { "instrument": "Flute Lead" } },
            "countermelody": { "styles": "octave_echo" },
        }))
        .expect("a minimal model");
        let sounds = sounds_for(&model);
        let counter = sounds
            .iter()
            .find(|(part, _)| *part == "counter")
            .and_then(|(_, address)| parse_id(address))
            .expect("a counter sound");
        assert_eq!(counter.instrument, Instrument::FluteLead, "{sounds:?}");
    }

    #[test]
    #[ignore = "needs MIDI Master's style dataset, which comes into Wavelyne after the genre fold (roadmap TASK-1340.9)"]
    fn an_instrument_the_taxonomy_does_not_carry_falls_back_rather_than_loading_something_else() {
        // ⛔ The same refusal `parse_id` makes. A typo becoming "the first
        // instrument in the list" is a wrong sound that looks deliberate.
        let models = shipped();
        let mut model = models
            .get("trap-2000s-140-soft-keys")
            .expect("trap-2000s-140-soft-keys is on the roster")
            .clone();
        let derived = sounds_for(&model);
        model.blocks.insert(
            "sounds".into(),
            serde_json::json!({ "melody": { "instrument": "Nonesuch Lead" } }),
        );
        assert_eq!(sounds_for(&model), derived);
    }
}
