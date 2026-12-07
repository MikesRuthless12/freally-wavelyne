//! ⛔⛔ **THE FAMILY'S LOOK, COMPILED INTO THE SIDECAR.**
//!
//! ▶ The owner, 2026-10-06: *"take the buttons/mixer/knobs/sliders/on & off
//! toggles from Freally Flipcopy because all my apps will have the same exact
//! blender based controls across all aspects of my Freally Products"*, and then
//! *"that same mixer/knobs/buttons/etc. all go to MixSir as well"*. So the phone
//! page draws with the Freally playbook's Blender renders (`public/ui/fader/`)
//! and wears the Freally UI kit (`src/ui-kit/theme.css`) — the same files
//! Wavelyne's own window draws with, not a second copy that could drift.
//!
//! ## ⛔ Compiled in, never read at runtime
//!
//! ⚠ **The same argument [`crate::page`] makes for the page itself.** The
//! sidecar ships as one binary; a file it read at runtime is a file a bundle can
//! lose, and a request path mapped onto a directory is the class of bug
//! `SECURITY.md` is about. Each file below is `include_bytes!`-ed from the
//! repository and answers **one exact request path** — the router compares the
//! whole string against this table and nothing else (see [`find`]).
//!
//! ⚠ **Only what the page draws.** The knob (cap atlas, pointer, shadow), the
//! command key, the toggle key and the on/off switch, in both themes, and the
//! kit's sheet. MixSir has no fader and no slider, so their renders are not
//! carried — `every_served_asset_is_one_the_page_uses` holds the table to the
//! page in both directions.
//!
//! ⛔ **These files are synced, never edited here.** `sync-fader-art.mjs --check`
//! holds the renders byte for byte and `check-ui-kit.mjs` holds the kit; this
//! table only points at them, and `every_asset_is_the_repository_file_byte_for_byte`
//! proves the compiled bytes are those files.

/// The content type a rendered layer is served with.
const WEBP: &str = "image/webp";

/// The content type the kit's sheet is served with.
const CSS: &str = "text/css; charset=utf-8";

/// ⛔ **One compiled-in file and the one request path that reaches it.**
pub struct Asset {
    /// The exact request path it answers — compared whole, never parsed.
    pub path: &'static str,
    /// What it is served as.
    pub content_type: &'static str,
    /// Its bytes, as they are in the repository.
    pub bytes: &'static [u8],
}

/// ⚠ **The path, not the bytes.** Printing a 100 KB atlas into a test failure
/// helps nobody; the path says which file it was.
impl std::fmt::Debug for Asset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Asset")
            .field("path", &self.path)
            .field("content_type", &self.content_type)
            .field("bytes", &self.bytes.len())
            .finish()
    }
}

/// Two assets are the same asset when they answer the same path — the table
/// holds each path once (`every_path_is_answered_once`).
impl PartialEq for Asset {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path
    }
}

impl Eq for Asset {}

/// ⛔⛔ **EVERY FILE THE SIDECAR SERVES BESIDE THE PAGE.** Fixed, literal, and
/// the whole list: a path that is not written here is not a route.
pub static ASSETS: &[Asset] = &[
    // ── The kit: both themes on Freally green, dark on `:root` ────────────────
    Asset {
        path: "/ui-kit/theme.css",
        content_type: CSS,
        bytes: include_bytes!("../../../src/ui-kit/theme.css"),
    },
    // ── The hardware set, rendered on the dark ground ─────────────────────────
    Asset {
        path: "/ui/fader/dark/button_atlas.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/dark/button_atlas.webp"),
    },
    Asset {
        path: "/ui/fader/dark/knob_atlas.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/dark/knob_atlas.webp"),
    },
    Asset {
        path: "/ui/fader/dark/knob_pointer.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/dark/knob_pointer.webp"),
    },
    Asset {
        path: "/ui/fader/dark/knob_shadow.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/dark/knob_shadow.webp"),
    },
    Asset {
        path: "/ui/fader/dark/switch_knob.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/dark/switch_knob.webp"),
    },
    Asset {
        path: "/ui/fader/dark/switch_knob_shadow.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/dark/switch_knob_shadow.webp"),
    },
    Asset {
        path: "/ui/fader/dark/switch_track_off.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/dark/switch_track_off.webp"),
    },
    Asset {
        path: "/ui/fader/dark/switch_track_on.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/dark/switch_track_on.webp"),
    },
    Asset {
        path: "/ui/fader/dark/toggle_atlas.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/dark/toggle_atlas.webp"),
    },
    // ── The same set, rendered on the light ground ────────────────────────────
    Asset {
        path: "/ui/fader/light/button_atlas.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/light/button_atlas.webp"),
    },
    Asset {
        path: "/ui/fader/light/knob_atlas.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/light/knob_atlas.webp"),
    },
    Asset {
        path: "/ui/fader/light/knob_pointer.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/light/knob_pointer.webp"),
    },
    Asset {
        path: "/ui/fader/light/knob_shadow.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/light/knob_shadow.webp"),
    },
    Asset {
        path: "/ui/fader/light/switch_knob.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/light/switch_knob.webp"),
    },
    Asset {
        path: "/ui/fader/light/switch_knob_shadow.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/light/switch_knob_shadow.webp"),
    },
    Asset {
        path: "/ui/fader/light/switch_track_off.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/light/switch_track_off.webp"),
    },
    Asset {
        path: "/ui/fader/light/switch_track_on.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/light/switch_track_on.webp"),
    },
    Asset {
        path: "/ui/fader/light/toggle_atlas.webp",
        content_type: WEBP,
        bytes: include_bytes!("../../../public/ui/fader/light/toggle_atlas.webp"),
    },
];

/// ⛔ **The asset a request path names, or `None`.**
///
/// ⚠ **A whole-string comparison against [`ASSETS`], and nothing else.** No
/// prefix is stripped, nothing is decoded, no `..` is resolved — so a request
/// can only ever reach a file somebody wrote into the table above.
#[must_use]
pub fn find(path: &str) -> Option<&'static Asset> {
    ASSETS.iter().find(|asset| asset.path == path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where an asset lives in the repository: the kit under `src/`, the
    /// renders under `public/` — the same addresses Wavelyne's window uses.
    fn repository_file(path: &str) -> std::path::PathBuf {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let tree = if path.starts_with("/ui-kit/") {
            "src"
        } else {
            "public"
        };
        root.join(tree).join(path.trim_start_matches('/'))
    }

    #[test]
    fn every_asset_is_the_repository_file_byte_for_byte() {
        // ⛔ The compiled bytes ARE the synced files — the renders
        // `sync-fader-art.mjs --check` holds and the kit `check-ui-kit.mjs`
        // holds — so the phone draws exactly what Wavelyne's window draws.
        for asset in ASSETS {
            let file = repository_file(asset.path);
            let on_disk = std::fs::read(&file)
                .unwrap_or_else(|why| panic!("{} is not in the repository: {why}", file.display()));
            assert!(
                asset.bytes == on_disk.as_slice(),
                "{} does not serve {}",
                asset.path,
                file.display()
            );
        }
    }

    #[test]
    fn every_render_is_a_webp_and_the_kit_is_css() {
        // ⚠ A phone handed `text/plain` for an image draws nothing, and the
        // failure looks like missing art rather than a wrong header.
        for asset in ASSETS {
            if asset.path.ends_with(".webp") {
                assert_eq!(asset.content_type, "image/webp", "{}", asset.path);
                assert_eq!(&asset.bytes[0..4], b"RIFF", "{} is not RIFF", asset.path);
                assert_eq!(&asset.bytes[8..12], b"WEBP", "{} is not WebP", asset.path);
            } else {
                assert_eq!(asset.path, "/ui-kit/theme.css");
                assert_eq!(asset.content_type, "text/css; charset=utf-8");
                assert!(
                    std::str::from_utf8(asset.bytes).is_ok(),
                    "the kit is not UTF-8"
                );
            }
        }
    }

    #[test]
    fn every_path_is_answered_once() {
        for (at, asset) in ASSETS.iter().enumerate() {
            assert!(
                ASSETS[at + 1..]
                    .iter()
                    .all(|other| other.path != asset.path),
                "{} is in the table twice",
                asset.path
            );
        }
    }

    #[test]
    fn both_themes_carry_the_same_set() {
        // ⛔ Dark and light are both first-class (§ 6): a layer drawn in one
        // theme and missing from the other is a control that vanishes on a
        // theme switch.
        let dark: Vec<&str> = ASSETS
            .iter()
            .filter_map(|a| a.path.strip_prefix("/ui/fader/dark/"))
            .collect();
        let light: Vec<&str> = ASSETS
            .iter()
            .filter_map(|a| a.path.strip_prefix("/ui/fader/light/"))
            .collect();
        assert!(!dark.is_empty());
        assert_eq!(dark, light);
    }

    #[test]
    fn only_an_exact_path_finds_an_asset() {
        // ⛔⛔ The class of bug `SECURITY.md` is about. Nothing here is a
        // directory a request can walk.
        assert!(find("/ui/fader/dark/knob_atlas.webp").is_some());
        assert!(find("/ui-kit/theme.css").is_some());
        for hostile in [
            "/ui/fader/dark/../../../Cargo.toml",
            "/ui/fader/dark/",
            "/ui/fader/dark/knob_atlas.webp/",
            "/ui/fader/dark//knob_atlas.webp",
            "/UI/FADER/DARK/KNOB_ATLAS.WEBP",
            "/ui/fader/dark/knob_atlas.webp%00",
            "/ui/fader/dark/knob_atlas",
            "/ui/fader/sepia/knob_atlas.webp",
            "/ui/fader/dark/fader_track.webp",
            "/ui/fader/dark/hardware.json",
            "/ui-kit/manifest.json",
            "ui-kit/theme.css",
            "/ui-kit/theme.css.map",
            "",
        ] {
            assert!(find(hostile).is_none(), "{hostile} found an asset");
        }
    }
}
