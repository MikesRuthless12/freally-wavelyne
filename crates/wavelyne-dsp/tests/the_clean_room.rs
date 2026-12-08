//! ⛔⛔ **THE CLEAN-ROOM GATE, ITS RUST HALF** — TASK-603 (PRD FR-193; THE FLAGSHIP STANDARD
//! rules 1–2). Nobody else's name ships: not as a device's name, a control's label, a choice's
//! label (a mode), a factory preset's name, nor in what the browser says a device is.
//!
//! The list is private, for good (the owner, 2026-12-04: *"Keep that document in
//! freally-private-docs and ensure that it never goes public, never ever"*): it lives in
//! `freally-private-docs\Freally Wavelyne\clean-room-denylist.json` and is read from there here,
//! as `scripts/lib/private-docs.mjs` reads it (`FREALLY_PRIVATE_DOCS`, else a `freally-private-docs`
//! beside the checkout or a folder above it). Where it is absent these tests say SKIPPED on stderr
//! and the text half's gate reports `skip`. Its text half is `scripts/check-clean-room.mjs` (the
//! 18 UI catalogues and the docs site). Here the registry is read as values, not as source. The
//! three match kinds are the script's: a whole word, `anywhere` in any case and every scope,
//! `labels` in its own case in names and labels, `names` in its own case in names only.

#![allow(clippy::expect_used)]

use std::path::{Path, PathBuf};

use wavelyne_dsp::{factory, registry};

// ⚠ Named rather than the lint weakened — a gate binary has no use for these.
use freally_library as _;
use png as _;
use serde as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_tune as _;
use wavelyne_wavetable as _;

/// Where a text sits, which decides which marks reach it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Scope {
    Name,
    Label,
    Prose,
}

/// One mark of the list.
struct Mark {
    mark: String,
    kind: String,
    /// ⛔ **The places a generic word of ours is let through** (the legal check of 2026-12-07,
    /// c10): a `device.param` prefix where the word is the ordinary name of the thing (a
    /// *Ribbon* microphone, a decade among a device's eras), and nowhere else.
    except: Vec<String>,
}

impl Mark {
    fn reaches(&self, scope: Scope) -> bool {
        match self.kind.as_str() {
            "anywhere" => true,
            "labels" => scope != Scope::Prose,
            "names" => scope == Scope::Name,
            other => panic!(
                "{}: match {other:?} is not anywhere, labels or names",
                self.mark
            ),
        }
    }
}

/// ⛔ **Where the private list is**, or `None` where it is not on this machine: the folder
/// `FREALLY_PRIVATE_DOCS` names, else a `freally-private-docs` beside the checkout or beside a
/// folder above it (a worktree sits inside the main checkout).
fn denylist_path(named: Option<PathBuf>, from: &Path) -> Option<PathBuf> {
    let root = named.or_else(|| {
        from.ancestors().find_map(|dir| {
            let beside = dir.parent()?.join("freally-private-docs");
            beside.is_dir().then_some(beside)
        })
    })?;
    let path = root
        .join("Freally Wavelyne")
        .join("clean-room-denylist.json");
    path.is_file().then_some(path)
}

/// The list's marks, or `None` (said on stderr) where the private list is absent.
fn marks() -> Option<Vec<Mark>> {
    let Some(path) = denylist_path(
        std::env::var_os("FREALLY_PRIVATE_DOCS").map(PathBuf::from),
        Path::new(env!("CARGO_MANIFEST_DIR")),
    ) else {
        eprintln!(
            "the clean room: SKIPPED — the denylist is private \
             (freally-private-docs/Freally Wavelyne/clean-room-denylist.json) and not on this \
             machine; set FREALLY_PRIVATE_DOCS to the private docs' folder"
        );
        return None;
    };
    let text = std::fs::read_to_string(path).expect("the clean-room list");
    let list: serde_json::Value = serde_json::from_str(&text).expect("the list is JSON");
    Some(
        list["marks"]
            .as_array()
            .expect("a list of marks")
            .iter()
            .map(|entry| Mark {
                mark: entry["mark"].as_str().expect("a mark").to_owned(),
                kind: entry["match"].as_str().expect("its match").to_owned(),
                except: entry["except"]
                    .as_array()
                    .map(|places| {
                        places
                            .iter()
                            .map(|place| place.as_str().expect("a place").to_owned())
                            .collect()
                    })
                    .unwrap_or_default(),
            })
            .collect(),
    )
}

/// Letters, digits and `_`, in every script: what a whole word may not touch.
fn wordish(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// ⛔ **Whether `text` carries `mark` as a whole word** — its spaces matching any run of
/// whitespace, in any case or its own.
fn carries(text: &str, mark: &str, any_case: bool) -> bool {
    let fold = |s: &str| -> Vec<char> {
        let squeezed: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
        if any_case {
            squeezed.to_lowercase().chars().collect()
        } else {
            squeezed.chars().collect()
        }
    };
    let (hay, needle) = (fold(text), fold(mark));
    if needle.is_empty() || needle.len() > hay.len() {
        return false;
    }
    (0..=hay.len() - needle.len()).any(|at| {
        hay[at..at + needle.len()] == needle[..]
            && (at == 0 || !wordish(hay[at - 1]))
            && hay.get(at + needle.len()).is_none_or(|c| !wordish(*c))
    })
}

/// Every mark `text` (of `scope`) carries, found at `what` (`device.param label` or
/// `choice`): a mark the list lets through at that place ([`Mark::except`]) is not one.
fn hits_at<'m>(marks: &'m [Mark], scope: Scope, what: &str, text: &str) -> Vec<&'m str> {
    marks
        .iter()
        .filter(|m| m.reaches(scope) && carries(text, &m.mark, m.kind == "anywhere"))
        .filter(|m| {
            !m.except
                .iter()
                .any(|place| what.starts_with(place.as_str()))
        })
        .map(|m| m.mark.as_str())
        .collect()
}

/// Every mark `text` (of `scope`) carries.
fn hits<'m>(marks: &'m [Mark], scope: Scope, text: &str) -> Vec<&'m str> {
    marks
        .iter()
        .filter(|m| m.reaches(scope) && carries(text, &m.mark, m.kind == "anywhere"))
        .map(|m| m.mark.as_str())
        .collect()
}

/// ⛔⛔ **The roster, read as values**: every device's name and what the browser says it is,
/// every control's label and every choice's label — and every factory preset's name.
#[test]
fn nobody_elses_name_is_on_the_roster_or_in_a_factory_library() {
    let Some(marks) = marks() else { return };
    assert!(
        marks.len() > 150,
        "the list holds {} marks — read from the wrong place?",
        marks.len()
    );
    let mut found = Vec::new();
    let mut looked = 0;
    for spec in registry::ALL {
        let mut check = |scope: Scope, what: String, text: &str| {
            looked += 1;
            for mark in hits_at(&marks, scope, &what, text) {
                found.push(format!("{what}: \"{mark}\" in {text:?}"));
            }
        };
        check(Scope::Name, format!("{} name", spec.type_id), spec.name);
        check(
            Scope::Prose,
            format!("{} what-it-is", spec.type_id),
            spec.what_it_is,
        );
        for param in spec.params {
            check(
                Scope::Label,
                format!("{}.{} label", spec.type_id, param.id),
                param.name,
            );
            for choice in param.choices {
                check(
                    Scope::Label,
                    format!("{}.{} choice", spec.type_id, param.id),
                    choice,
                );
            }
        }
    }
    // ⛔ Wavelyne Wavetable's racks' own units (TASK-671): their names, labels and choices, and
    // the impulses made in code.
    for (id, name, params) in wavelyne_dsp::devices::wavetable::rack::units::UNITS {
        let mut check = |scope: Scope, what: String, text: &str| {
            looked += 1;
            for mark in hits_at(&marks, scope, &what, text) {
                found.push(format!("{what}: \"{mark}\" in {text:?}"));
            }
        };
        check(Scope::Name, format!("{id} name"), name);
        for param in *params {
            check(Scope::Label, format!("{id}.{} label", param.id), param.name);
            for choice in param.choices {
                check(Scope::Label, format!("{id}.{} choice", param.id), choice);
            }
        }
    }
    for library in factory::load().expect("every library parses") {
        for preset in &library.presets {
            looked += 1;
            for mark in hits(&marks, Scope::Name, &preset.name) {
                found.push(format!(
                    "{} preset: \"{mark}\" in {:?}",
                    library.id, preset.name
                ));
            }
        }
    }
    assert!(
        looked > 1_000,
        "looked at {looked} names and labels — the roster is not being read"
    );
    assert!(
        found.is_empty(),
        "somebody else's name ships:\n{}",
        found.join("\n")
    );
}

/// ⛔⛔ **TASK-603's Verify, its label half: a planted `Supermassive` mode name fails** — as a
/// choice among a device's modes it is a label, and the list reaches labels.
#[test]
fn a_planted_mode_name_a_preset_name_and_a_hardware_label_are_each_caught() {
    let Some(marks) = marks() else { return };
    let modes = ["Hall", "Supermassive", "Cloud"];
    let caught: Vec<&str> = modes
        .iter()
        .flat_map(|mode| hits(&marks, Scope::Label, mode))
        .collect();
    assert_eq!(caught, ["Supermassive"]);
    assert_eq!(hits(&marks, Scope::Name, "Pro-Q Smile"), ["Pro-Q"]);
    assert_eq!(hits(&marks, Scope::Label, "1176 Mode"), ["1176"]);
    // ⚠ And the ordinary words the list keeps to names alone pass as labels.
    assert!(hits(&marks, Scope::Label, "Bandwidth").is_empty());
    assert!(hits(&marks, Scope::Label, "Root C4").is_empty());
    assert_eq!(hits(&marks, Scope::Name, "Wide Bandwidth"), ["Bandwidth"]);
    assert!(hits(&marks, Scope::Prose, "a programming API").is_empty());
    // ⛔ c10 (2026-12-07): a generic word the list lets through at its own place (a *Ribbon*
    // microphone among a cabinet's microphones) is caught as the same word anywhere else.
    assert!(hits_at(&marks, Scope::Label, "cabinet.mic_type choice", "Ribbon").is_empty());
    assert_eq!(
        hits_at(&marks, Scope::Label, "chorus.mode choice", "Ribbon"),
        ["Ribbon"]
    );
    assert!(!carries("Moogish", "Moog", true));
    assert!(carries("a  pro-q curve", "Pro-Q", true));
}

/// ⛔ **The private list is found beside a checkout, or beside a folder above a worktree, and
/// never where it is not** (the owner, 2026-12-04).
#[test]
fn the_private_list_is_found_beside_the_checkout_or_not_at_all() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("after 1970")
        .as_nanos();
    let base =
        std::env::temp_dir().join(format!("wavelyne-clean-room-{}-{now}", std::process::id()));
    let project = base.join("Freally Wavelyne");
    let worktree = project
        .join(".claude")
        .join("worktrees")
        .join("integration");
    std::fs::create_dir_all(&worktree).expect("a scratch checkout");
    assert_eq!(denylist_path(None, &worktree), None, "no private docs yet");
    let folder = base.join("freally-private-docs").join("Freally Wavelyne");
    std::fs::create_dir_all(&folder).expect("the private docs");
    let list = folder.join("clean-room-denylist.json");
    std::fs::write(&list, "{\"marks\":[]}").expect("a list");
    assert_eq!(
        denylist_path(None, &project).as_deref(),
        Some(list.as_path())
    );
    assert_eq!(
        denylist_path(None, &worktree).as_deref(),
        Some(list.as_path())
    );
    assert_eq!(
        denylist_path(Some(base.join("elsewhere")), &project),
        None,
        "the variable wins, and names no list here"
    );
}
