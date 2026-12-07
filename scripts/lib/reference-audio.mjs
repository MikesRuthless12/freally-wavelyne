/**
 * ⛔⛔ **NO REFERENCE RECORDING EVER ENTERS THE REPOSITORY** (the owner, 2026-12-04, late;
 * the legal register's *tuning constants* flag). Brought from Freally MIDI Master with its
 * crates (TASK-1340.9).
 *
 * MIDI Master's tuning constants (now `crates/midi-master/`) were measured again on
 * 2026-12-05 against two outside libraries: VCSL (CC0) and E-GMD (CC BY 4.0, credited).
 * Their recordings are downloaded outside this tree, only to measure (`FREALLY_REFERENCES`,
 * read by the `#[ignore]`d `reference_*` tests); what is committed is the numbers. That
 * keeps the code under the AGPL holding numbers only. ⚠ The Salamander piano was dropped
 * from the list (its CC BY 3.0 could not be confirmed compatible with the GPL), and its file
 * names are still refused here, so none of it arrives by mistake; Freesound's naming is
 * refused too, should a CC0 sound ever be measured.
 *
 * Audio in the tree is the project's own: the default kits (`src-tauri/assets/kits/<style>-
 * default/`, and MIDI Master's in `crates/midi-master/data/kits/`) and the interface sounds (`public/ui/sfx/ui/`). Anything else that is audio, and
 * anything named like one of the libraries' files, is a stray.
 */

/** File types that carry audio, or an instrument mapping onto audio. */
const AUDIO = /\.(wav|flac|ogg|oga|aif|aiff|mp3|m4a|aac|opus|wv|sfz)$/i;

/** Where the project's own audio lives. */
const OWN_AUDIO = [
  /^src-tauri\/assets\/kits\/[a-z0-9-]+-default\//,
  // MIDI Master's own default kits, rendered by its kit generator (its dataset, TASK-1340.4).
  /^crates\/midi-master\/data\/kits\/[a-z0-9-]+-default\//,
  /^public\/ui\/sfx\/ui\//,
];

/**
 * How the reference libraries (and the dropped Salamander piano) name their files and
 * folders.
 *
 * ⚠ **Paths, never contents**: the register, the roadmap and the measuring tests name the
 * libraries, and must.
 */
const REFERENCE = [
  /salamander/i,
  /(^|\/)vcsl(\/|$)/i,
  /(^|\/)e-?gmd/i,
  /(^|\/)drummer\d+\/session\d+\//i,
  // Freesound's own naming: `<sound id>__<uploader>__<title>`.
  /(^|\/)\d+__[^/]+__[^/]+$/,
];

/**
 * The paths (repository-relative, `/`-separated) that break the rule.
 *
 * @param {string[]} paths
 * @returns {string[]}
 */
export function strayReferenceAudio(paths) {
  return paths.filter((path) => {
    if (REFERENCE.some((pattern) => pattern.test(path))) return true;
    return AUDIO.test(path) && !OWN_AUDIO.some((own) => own.test(path));
  });
}
