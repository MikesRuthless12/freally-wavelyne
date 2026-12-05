/**
 * The locale parity gate.
 *
 * ⛔ This is the test that stops a language shipping 40 % translated. A missing
 * key does not throw — i18next renders the key itself — so nothing at runtime
 * will tell you. Only this file will.
 *
 * It asserts six things:
 *   1. the catalogs on disk are exactly the locales in `LOCALES`;
 *   2. exact key parity — same keys, every locale, in both directions;
 *   3. identical placeholders per key, so `{{version}}` cannot become `{{ver}}`;
 *   4. no mojibake — the signature of a catalog that went through a Latin-1 round trip;
 *   5. no untranslated English copies, except the ones registered below with a reason;
 *   6. every templated key group used in `src/` is registered in `TEMPLATED_GROUPS`.
 *
 * ⛔⛔ **Two namespaces, one gate** — TASK-354. Freally Handscore's eighteen
 * catalogues came in as the `score` namespace (`src/i18n/score/<code>.json`),
 * and every rule above holds for them exactly as it holds for `translation`:
 * the parity block runs once per namespace, not as a second copy that drifts
 * from the first. ▶ A registry entry, a templated group or a key in `src/`
 * that belongs to the second namespace is written the way i18next reads it —
 * `score:transport.play` — and a bare key is `translation`'s, except in a file
 * that asks for `useTranslation('score')`. `score.test.ts` holds what is
 * particular to the merge: what was left out, and the lines rewritten.
 */

import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { createInstance } from 'i18next';
import { describe, expect, it } from 'vitest';

import { SCALE_KEYS } from '../lib/notes';
import { SHORTCUTS } from '../lib/shortcuts';
import { isTestFile, walk } from '../test/files';

import { DEFAULT_LOCALE, LOCALES, LOCALE_CODES, PICKER_ORDER } from './locales';

const LOCALES_DIR = join(__dirname, 'locales');
const SRC_DIR = join(__dirname, '..');
/** ⛔ Handscore's catalogues, the `score` namespace — TASK-354. */
const SCORE_DIR = join(__dirname, 'score');
/**
 * The one JSON file in `score/` that is not a catalogue: the keys left out,
 * and why. ⚠ Named here and in `index.ts`'s glob, and nowhere else.
 */
const SCORE_NOT_A_CATALOGUE = 'left-out.json';

/**
 * ⛔ Keys whose value is the same string in **every** language by design —
 * proper nouns and technical terms that are genuinely not translated anywhere.
 *
 * ⚠ This list is for words, not for convenience. "MIDI" belongs here. A menu
 * item that nobody has got round to translating does not, and putting it here
 * is how a locale gate stops finding anything.
 */
const PRESERVED = new Set<string>([
  // ⛔ TASK-679H: *AM*, the radio band, is written AM in every language, as VU is.
  'chains.flavour.am',
  // ⛔ TASK-865: *VU* is the meter's name in every language, and a reading is
  // its number beside it (`{{value}} VU`): nothing in either is a word.
  'mixer.meterStyle.vu',
  // ⚠ A unit, like VU: sixty frames a second is written `60 fps` in every language.
  'settings.frameRateSixty',
  'mixer.vuReading',
  // ⛔ Wavelyne Shaper's slot line is only its three names joined by middle dots
  // (`{{name}} · {{lane}} · {{band}}`): nothing in it is a word to translate.
  'shaperFace.slotHolds',
  // ── The Factory Expansion shelves ───────────────────────────────
  //
  // ⛔ **These are PACK NAMES, not category names**, and that is the whole
  // distinction. `places.instruments` is a category and every catalogue
  // translates it; *Factory Expansion 2* is what the pack is called, in the same
  // way `Cello` and an artist's name are what they are called — and the
  // taxonomy's own proper nouns are already *"deliberately left untranslated"*
  // for exactly this reason.
  //
  // ▶ The numbering is the owner's, upstream, 2026-09-04: *"call them 'Factory
  // Expansion 2', 'Factory Expansion 3' and 'Factory Expansion 4'"* — the first
  // stays unnumbered and the rest count from two.
  //
  // ⚠ A producer who buys *Factory Expansion 3* and opens Wavelyne in Japanese has
  // to be able to find the thing they bought under the name they bought it
  // under. Translating the shelf would break that in seventeen languages at
  // once, and nothing would say so.
  'places.expansion',
  'places.expansion2',
  'places.expansion3',
  'places.expansion4',
  // ── TASK-097A's export section ──────────────────────────────────────────
  // ⚠ **MIDI is an acronym and a standard's name**, exactly as `settings.midi`
  // and `mixer.kind.midi` already record. It is "MIDI" in all eighteen.
  'export.write.midi',
  // ⚠ **"Master" and "Stems" are the studio's own words**, taken whole into
  // every language a DAW ships in — a German engineer says *Master* and
  // *Stems*, and a translation would be a word nobody uses for the thing.
  'export.write.master',
  'export.write.stems',
  // ⚠ **"Dither" is the audio term, untranslated** in German, Spanish,
  // Italian, Dutch, Turkish and Vietnamese. The concept arrived with the
  // English word and every one of those languages took it.
  'export.dither',
  // ⚠ **"Format" is a Latin loan every European language already had.** It is
  // identical in French, German, Dutch, Turkish and Indonesian, and
  // translating it would mean inventing a synonym.
  'export.format',
  // ⚠ **"Folder" in Polish is "Folder"** — the computing sense was borrowed
  // whole, and *"katalog"* means something narrower.
  'export.folder',
  // ⚠ **"Export" is a German noun** — *der Export* — and it is what every
  // German DAW puts on this menu. A translation would be a word nobody uses.
  'settings.export',

  'app.name', // "Freally Wavelyne" — the product's name, in every language.
  // ⚠ MIDI is an acronym and a standard's name. It is "MIDI" in all eighteen,
  // and `build-prompts-guide.md` names it as the example of what belongs here.
  'settings.midi',
  // ⚠ The same word, as the kind of track a producer picks in the mixer.
  'mixer.kind.midi',
  // ⚠ **"Echo" is the same word in German, Dutch and Polish**, and it is the
  // sound rack's name for the delay — `Freally MIDI Master`'s own catalogues
  // ship it identically in those three for the same reason. It is a Greek loan
  // word that every one of them took whole; a translator asked to "translate"
  // it would write `Echo`.
  'editor.sound.delay',
  // ⚠ **"Instrument" is the same word in German, French, Dutch and Polish**,
  // as the name of the middle group in a device rack. All four took it from the
  // same Latin root and spell it identically; a translator asked to render it
  // would write `Instrument`.
  'devices.groups.instrument',
  // ⚠ **"pads" is the word producers use in Spanish, French, Dutch and
  // Portuguese too.** It arrived with the MPC and the hardware it names, and it
  // stayed in English the way "sampler" and "loop" did — a translator asked to
  // render it would write `pads`. ⛔ Not a convenience: the four locales that
  // DO translate it (German `Pads` is capitalised, Polish inflects, and the
  // non-Latin scripts all have their own) are translated.
  // ⚠ Both counted forms (CRB15): Italian, Turkish and Polish write the
  // singular `pad` exactly as English does, too.
  'kits.pads_one',
  'kits.pads_other',
  // ⚠ **"CC 74" is what every manual and every synth calls it**, in every
  // language — "CC" is the MIDI standard's own abbreviation and the number is a
  // number. Translating it would invent a name no producer could look up.
  'editor.ccNumbered',
  // ⚠ **"+3"**: a multi-select's closed box counting the rest it does not name (TASK-437B) — a
  // sign and a number, the same in all eighteen.
  'kit.more',

  // ── The score namespace: Handscore's catalogues (TASK-354) ─────────────────
  //
  // ⛔ Named as `src/` asks for them, `score:…`, so an excuse here can never
  // cover the `translation` key of the same name. The reasons are Handscore's
  // own gate's, carried over with the strings; the full sentence for each is
  // under the same heading in `SAME_AS_ENGLISH` below.
  // ⚠ A key's legend, as the keyboard prints it. The same in all eighteen.
  'score:key.alt',
  'score:key.tab',
  // ⚠ A unit's symbol, a number and its sign. The same in all eighteen.
  'score:grade.score',
  'score:lessons.chart.tempo',
  // ⚠ A name, not a word. The same in all eighteen.
  'score:listen.tuner.a4',
  'score:import.mixParts',
  'score:lessons.word.aaba',
  // ⛔ TASK-654: the faces of Wavelyne Reverb, Plate and Room. **RT60 is the measure's own name**
  // (the time a sound takes to fall sixty decibels), written so in every studio and every standard.
  'm13bFaces.rt60',
  // ⛔ TASK-679C, the look samples: **RT60** as above, and **LFO** and **MIDI**, the names every
  // studio in every language writes for a low-frequency oscillator and the instrument protocol.
  'look.rt60',
  'look.pages.lfo',
  'look.pages.midi',
  // ⛔ TASK-481: **Wavelyne Retro Record is a product name**, the same in all eighteen — the
  // panel's title, its menu item (the title and an ellipsis) and the tray icon's tooltip.
  'retro.title',
  'retro.open',
  'retro.tray.tooltip',
  // ⛔ TASK-461: Wavelyne Siren's face. **Dub is a genre's own name** (reggae's dub, called so in
  // every language, written in each script's letters where it has its own), and **an LFO is an
  // LFO** in every studio — the matrix's three are named as the panel's LFO controls are.
  'siren.kinds.dub',
  'siren.sources.lfo1',
  'siren.sources.lfo2',
  'siren.sources.lfo3',
  // ⛔ TASK-448: Wavelyne Chord Trigger's face. **A pad's name is its root's letter, then the
  // device's own word for the chord** (the Shape control's, which the panel writes as the device
  // names it), in that order in every language; and **a user slot is named as the Shape control
  // names it** — *User 1* to *User 8* — so the slot on the face is the choice on the panel.
  'chordTrigger.padName',
  'chordTrigger.slot',
  // ⛔ TASK-654: Phase M13's faces (`components/devices/flagship/`). **LFO, ADSR and MIDI are
  // names, not words** — an oscillator's, an envelope's and a standard's — the same in all eighteen,
  // as `settings.midi` records.
  'm13Faces.lfo',
  'm13Faces.adsr',
  'm13Faces.midi',

  // ── Every device choice (charter rule 6, 2026-11-14) ─────────────────────
  //
  // ⚠ The same in all eighteen: a number, a ratio, a multiplier (`2x`, `x10`), a loudness step
  // (`+9 LU`), an acronym or a standard's name (*VCA*, *FET*, *RMS*, *LFO*, *MIDI*, *ADSR*, *RPN*,
  // *BBD*, *S&H*), a chord symbol (*Sus2*, *Sus4*), a function's name (*Tanh*, *Arctan*), an
  // alloy's (*B8*, *B20*), a tuning's (*DADGAD*) and a symbol (`÷3`, `×3`, *V*).
  'controlChoices.1',
  'controlChoices.10',
  'controlChoices.1024',
  'controlChoices.10To1',
  'controlChoices.11',
  'controlChoices.112',
  'controlChoices.12',
  'controlChoices.128',
  'controlChoices.13',
  'controlChoices.14',
  'controlChoices.15',
  'controlChoices.15Ips',
  'controlChoices.16',
  'controlChoices.16x',
  'controlChoices.18',
  'controlChoices.1Over2x',
  'controlChoices.1Over4x',
  'controlChoices.1x',
  'controlChoices.2',
  'controlChoices.20',
  'controlChoices.2048',
  'controlChoices.22',
  'controlChoices.24',
  'controlChoices.2Over3x',
  'controlChoices.2To1',
  'controlChoices.2x',
  'controlChoices.3',
  'controlChoices.30Ips',
  'controlChoices.32',
  'controlChoices.32x',
  'controlChoices.3Over2x',
  'controlChoices.4',
  'controlChoices.40',
  'controlChoices.4096',
  'controlChoices.48',
  'controlChoices.4To1',
  'controlChoices.4x',
  'controlChoices.5',
  'controlChoices.56',
  'controlChoices.6',
  'controlChoices.64',
  'controlChoices.7',
  'controlChoices.8',
  'controlChoices.80',
  'controlChoices.8x',
  'controlChoices.9',
  'controlChoices.96',
  'controlChoices.aDSR',
  'controlChoices.arctan',
  'controlChoices.b20',
  'controlChoices.b8',
  'controlChoices.bBD',
  'controlChoices.fET',
  'controlChoices.lFO',
  'controlChoices.mIDI',
  'controlChoices.plus18LU',
  'controlChoices.plus9LU',
  'controlChoices.rMS',
  'controlChoices.rPN',
  'controlChoices.sAndH',
  'controlChoices.sus2',
  'controlChoices.sus4',
  'controlChoices.tanh',
  'controlChoices.vCA',
  'controlChoices.x1',
  'controlChoices.x10',
  'controlChoices.x2',
  'controlChoices.x4',
  'controlChoices.x8',
  'controlChoices.dividedBy3',
  'controlChoices.times3',
  'controlChoices.v',
  'controlChoices.mIDI1',
  'controlChoices.mIDI2',
  'controlChoices.dADGAD',
]);

/**
 * Keys where one specific language's correct translation happens to be the
 * English word. Each entry names the languages and the reason.
 *
 * ⚠ Narrower than `PRESERVED` on purpose: it excuses one language for one key,
 * so the other sixteen are still checked.
 */
const SAME_AS_ENGLISH: Readonly<Record<string, readonly string[]>> = {
  // ── Settings ▸ Accessibility (TASK-1343) ──────────────────────────────────────
  // *Standard* is the German, French and Italian word for the unchanged palette (and *Monochrome* the
  // French for the last); *Normal* is the
  // word for normal contrast in these six; *Contrast* is the Dutch word.
  'settings.colorVisions.none': ['de', 'fr', 'it'],
  'settings.colorVisions.mono': ['fr'],
  'settings.contrasts.normal': ['de', 'es', 'fr', 'id', 'pt-BR', 'tr'],
  'settings.contrast': ['nl'],
  // ── The vocal chains' words (TASK-679H) ─────────────────────────────────────
  //
  // Genre and studio words a studio in these languages writes as English does (*rap*,
  // *trap*, *drill*, *punk*, *lo-fi*, *podcast*, *radio*, *plate*, *arena*…), or the same word in
  // both (German *warm*, Dutch *hard*, Spanish *natural*).
  'chains.flavour.arena': ['de', 'id', 'it', 'nl', 'pt-BR', 'tr'],
  'chains.flavour.ballad': ['vi'],
  'chains.flavour.boomBap': ['de', 'zh-CN'],
  'chains.flavour.drill': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'chains.flavour.echo': ['de', 'nl', 'pl'],
  'chains.flavour.hard': ['nl'],
  'chains.flavour.hype': ['de', 'nl'],
  'chains.flavour.loFi': ['de'],
  'chains.flavour.modern': ['de', 'id', 'nl', 'tr'],
  'chains.flavour.natural': ['es', 'pt-BR'],
  'chains.flavour.neoSoul': ['de'],
  'chains.flavour.oldSchool': ['de'],
  'chains.flavour.plate': ['de', 'vi'],
  'chains.flavour.punk': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'chains.flavour.rockabilly': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'chains.flavour.trailer': ['de', 'it', 'nl', 'pt-BR', 'vi'],
  'chains.flavour.trap': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'chains.flavour.vintage': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr'],
  'chains.flavour.warm': ['de', 'nl'],
  'chains.group.backing': ['de'],
  'chains.group.rap': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'chains.role.adLib': ['de'],
  'chains.role.audiobook': ['pl'],
  'chains.role.podcast': ['de', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'chains.role.radio': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'vi'],
  // ── The strip's Heat character (TASK-864) ────────────────────────────────
  //
  // Each language's own word for the device the character runs, taken from its
  // `controlChoices`: a Dutch studio says *Tape*, and a Brazilian one *Clip*
  // (`controlChoices.tape` and `controlChoices.clip` are excused the same way).
  'mixer.character.tape': ['nl'],
  // ── The Settings bar's OK (2026-11-17) ───────────────────────────────────
  //
  // *OK* is the button's own word in each of these languages' dialogs (Windows' and macOS's
  // own: German, French, Indonesian, Italian, Japanese, Dutch, Polish, Brazilian Portuguese
  // and Vietnamese dialogs say *OK*).
  'settings.ok': ['de', 'fr', 'id', 'it', 'ja', 'nl', 'pl', 'pt-BR', 'vi'],
  // ── The VU meters (TASK-865) ─────────────────────────────────────────────
  //
  // A Dutch mixer's *meters* are *meters* (its own `mixer.knobsHint` says
  // *faders en meters*).
  'mixer.meters': ['nl'],
  // ⚠ TASK-866: *Simple* is the Spanish and the French word for the mixer's simple view.
  'mixer.viewStyle.simple': ['es', 'fr'],
  'mixer.character.clip': ['pt-BR'],
  // ── The strip compressor's sources (TASK-867) ────────────────────────────
  //
  // Each language's own word for the source, taken from its catalogue (`controlChoices.general`,
  // `.guitar` and `.drums`, `suggest.role.bass`, `wavetable.matrix.source`), each excused there
  // the same way; and a Vietnamese producer's synthesizer is a *synth*, as their guitar is a
  // *guitar*.
  'mixer.compSource.general': ['es'],
  'mixer.compSource.guitar': ['vi'],
  'mixer.compSource.bass': ['de', 'id', 'vi'],
  'mixer.compSource.synth': ['vi'],
  'mixer.compSource.drums': ['de', 'nl'],
  'mixer.comp.source': ['fr'],
  // ── Headphone correction (TASK-868) ──────────────────────────────────────
  //
  // *Phase* is the German and the French word for it.
  'mixer.headphones.phase': ['de', 'fr'],
  // ── Phase M12's band and gate faces (TASK-635) ───────────────────────────
  //
  // *Band* is the word in German, Dutch, Turkish and Indonesian studios (their catalogues' own
  // `controlLabels.band1Gap` read *Band 1 …*), and a bell's *Q* is written Q in every Latin
  // script.
  'faceParts.bandN': ['de', 'id', 'nl', 'tr'],
  'multibandFace.controls.q': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  // ── Wavelyne Stutter's face (TASK-654, fragment faces-m13-c.json) ────────
  //
  // *Phaser* is the effect's own name in these languages, as their producers write it on a
  // stompbox and in a DAW.
  'm13cFaces.stutter.lanes.phaser': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  // ── Wavelyne Shaper's face (TASK-654, review of M12–M14's gates) ───────────────────────
  //
  // Each of these is the word that language's producers use on a panel: the same word
  // (*Filter*, *Volume*, *Triangle*, *Centre*) or the studio loanword (*Drive*, *Crush*,
  // *Cutoff*, *Send*, *Return*, *Feedback*, *Gain*, *Slot*, *Timing*), kept by its translator;
  // `{{hz}} Hz` keeps the unit symbol where that script writes Hz.
  'shaperFace.automation.cycles': ['fr'],
  'shaperFace.band': ['de', 'nl'],
  'shaperFace.kinds.crush': [
    'de',
    'es',
    'fr',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
  ],
  'shaperFace.kinds.drive': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pt-BR', 'tr', 'vi'],
  'shaperFace.kinds.filter': ['de', 'id', 'nl'],
  'shaperFace.kinds.pan': ['id', 'it', 'pt-BR', 'tr', 'vi'],
  'shaperFace.kinds.reverb': ['es', 'pt-BR', 'tr'],
  'shaperFace.kinds.volume': ['fr', 'id', 'it', 'nl', 'pt-BR'],
  'shaperFace.lane': ['nl'],
  'shaperFace.lanes.combA': ['fr'],
  'shaperFace.lanes.combB': ['de', 'it', 'nl'],
  'shaperFace.lanes.crushA': ['de', 'es', 'fr', 'nl', 'pt-BR'],
  'shaperFace.lanes.crushB': ['de', 'nl'],
  'shaperFace.lanes.driveA': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pt-BR', 'tr', 'vi'],
  'shaperFace.lanes.filterA': ['de', 'id', 'nl'],
  'shaperFace.lanes.noiseA': ['id'],
  'shaperFace.lanes.reverbA': ['de', 'nl'],
  'shaperFace.lanes.reverbB': ['de', 'nl'],
  'shaperFace.lanes.volumeA': ['fr', 'id', 'nl'],
  'shaperFace.live.cutoff': ['de', 'id', 'nl'],
  'shaperFace.live.gain': ['fr', 'id', 'nl'],
  'shaperFace.live.hit': ['pl'],
  'shaperFace.live.pan': ['id', 'it', 'pt-BR', 'tr', 'vi'],
  'shaperFace.live.slot': ['de', 'id', 'it', 'pl', 'pt-BR'],
  'shaperFace.segments.sCurve': ['nl'],
  'shaperFace.shapes.triangle': ['fr'],
  'shaperFace.slotEditing': ['de', 'id', 'it', 'pl', 'pt-BR'],
  'shaperFace.tabs.follower': ['de', 'it'],
  'shaperFace.tabs.timing': ['de', 'nl'],
  'shaperFace.tabs.triggers': ['nl'],
  'shaperFace.tapped': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'shaperFace.tools.point': ['fr'],
  // ── Wavelyne Wavetable's face (TASK-674) ───────────────────────────────────────────────
  //
  // The synth panel's own words where a producer reads them in English in the languages named
  // (*Glide*, *Swing*, *Unison*, *Master*, *Matrix*, *Morph*, *Mixer* …), and the words those
  // languages spell as English does (*Phase*, *Instrument*, *Variation*, *Audio* …).
  'wavetable.dock.macros': ['es', 'fr', 'pt-BR'],
  'wavetable.editor.audio': ['de', 'es', 'fr', 'id', 'it', 'nl'],
  'wavetable.editor.expression': ['fr'],
  'wavetable.editor.formula': ['it'],
  'wavetable.editor.frameN': ['de', 'es', 'it', 'nl'],
  'wavetable.editor.frames': ['de', 'es', 'nl'],
  'wavetable.editor.keyframe': ['de'],
  'wavetable.editor.morph': ['de', 'it', 'nl', 'pt-BR'],
  'wavetable.editor.morphs.spectral': ['fr'],
  'wavetable.effects.master': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'wavetable.groups.buses': ['es'],
  'wavetable.groups.glide': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'wavetable.groups.grains': ['fr'],
  'wavetable.groups.loop': ['it', 'pt-BR'],
  'wavetable.groups.mixer': ['de', 'it', 'nl', 'pt-BR'],
  'wavetable.groups.morph': ['de', 'it', 'nl', 'pt-BR'],
  'wavetable.groups.notes': ['fr'],
  'wavetable.groups.phase': ['de', 'fr'],
  'wavetable.groups.swing': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'wavetable.groups.timing': ['de', 'nl', 'pl'],
  'wavetable.groups.type': ['fr', 'nl'],
  'wavetable.groups.unison': ['id', 'tr', 'vi'],
  'wavetable.groups.velocity': ['id'],
  'wavetable.groups.zones': ['fr', 'nl'],
  'wavetable.matrix.curve': ['nl'],
  'wavetable.matrix.source': ['fr'],
  'wavetable.motion.label': ['fr'],
  'wavetable.motion.matrix': ['de', 'nl'],
  'wavetable.motion.trackerN': ['de', 'it', 'pl'],
  'wavetable.motion.variation': ['de', 'fr'],
  'wavetable.multisample.instrument': ['de', 'fr', 'nl', 'pl'],
  'wavetable.multisample.takes': ['nl'],
  'wavetable.sample.normalise': ['id'],
  'wavetable.sections.sources': ['fr'],
  'wavetable.sequence.arp': ['de', 'nl', 'pl'],
  'wavetable.sequence.clip': ['de', 'es', 'fr', 'it', 'nl'],
  'wavetable.sequence.lanes.octave': ['fr'],
  'wavetable.sequence.lanes.trigger': ['nl'],
  'wavetable.sequence.lanes.velocity': ['id'],
  'wavetable.sequence.note': ['fr'],
  'wavetable.sequence.pattern': ['it'],
  'wavetable.view.frame': ['de', 'es', 'it', 'nl'],
  // ── Its second half (TASK-674: the node editor, the drawn curves, the waveform, the mask) ──
  //
  // A frequency and a file's length read as numbers and their units (*Hz*, *s*) wherever the
  // studio keeps the Latin symbol; and the words those languages spell as English does
  // (*Position*, *Point*, *Segment*, *Gain*, *Level*, *Curve*, *Velocity*).
  'wavetable.clip.velocity': ['id'],
  'wavetable.draw.along': ['de', 'fr'],
  'wavetable.draw.level': ['id'],
  'wavetable.draw.point': ['fr'],
  'wavetable.mask.at': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'wavetable.mask.gain': ['fr'],
  'wavetable.mask.point': ['fr'],
  'wavetable.mseg.curve': ['nl'],
  'wavetable.mseg.kind': ['de', 'fr', 'nl', 'pl', 'tr'],
  'wavetable.mseg.kinds.sCurve': ['nl'],
  'wavetable.mseg.level': ['id'],
  'wavetable.wave.file': ['de', 'es', 'fr', 'hi', 'it', 'nl', 'pl', 'pt-BR', 'vi'],
  // ── Wavelyne Wavetable (TASK-661) ───────────────────────────────────────
  //
  // A synth panel's words as each studio uses them: *Osc*, *LFO*, *Macro*, *Bus*, *Pan*, *Unison*,
  // *Detune*, *Drive*, *Mix* and *Cutoff* are kept in English on synth panels in the languages
  // named (the producer's own vocabulary there), and French spells *Phase*, *Table*, *Position*,
  // *Octave* and *Mode* as English does. The number is the oscillator's, filter's or macro's.
  'controlLabels.filter1Cutoff': ['de', 'id'],
  'controlLabels.filter1Drive': ['de', 'id'],
  'controlLabels.filter1Mix': ['de', 'id'],
  'controlLabels.filter1Bus1': ['de', 'id'],
  'controlLabels.filter1Bus2': ['de', 'id'],
  'controlLabels.filter2Cutoff': ['de', 'id'],
  'controlLabels.filter2Drive': ['de', 'id'],
  'controlLabels.filter2Mix': ['de', 'id'],
  'controlLabels.filter2Bus1': ['de', 'id'],
  'controlLabels.filter2Bus2': ['de', 'id'],
  'controlLabels.lFO1Phase': ['de', 'fr'],
  'controlLabels.osc1': ['es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.osc1Bus1': ['es', 'fr', 'id', 'it', 'pt-BR', 'tr', 'vi'],
  'controlLabels.osc1Bus2': ['es', 'fr', 'id', 'it', 'pt-BR', 'tr', 'vi'],
  'controlLabels.osc2': ['es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.osc2Bus1': ['es', 'fr', 'id', 'it', 'pt-BR', 'tr', 'vi'],
  'controlLabels.osc2Bus2': ['es', 'fr', 'id', 'it', 'pt-BR', 'tr', 'vi'],
  'controlLabels.osc3': ['es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.osc3Bus1': ['es', 'fr', 'id', 'it', 'pt-BR', 'tr', 'vi'],
  'controlLabels.osc3Bus2': ['es', 'fr', 'id', 'it', 'pt-BR', 'tr', 'vi'],
  'controlLabels.macro1': ['es', 'fr', 'it', 'nl', 'pt-BR', 'vi'],
  'controlLabels.macro2': ['es', 'fr', 'it', 'nl', 'pt-BR', 'vi'],
  'controlLabels.macro3': ['es', 'fr', 'it', 'nl', 'pt-BR', 'vi'],
  'controlLabels.macro4': ['es', 'fr', 'it', 'nl', 'pt-BR', 'vi'],
  'controlLabels.macro5': ['es', 'fr', 'it', 'nl', 'pt-BR', 'vi'],
  'controlLabels.macro6': ['es', 'fr', 'it', 'nl', 'pt-BR', 'vi'],
  'controlLabels.macro7': ['es', 'fr', 'it', 'nl', 'pt-BR', 'vi'],
  'controlLabels.macro8': ['es', 'fr', 'it', 'nl', 'pt-BR', 'vi'],
  'controlLabels.osc1Table': ['fr'],
  'controlLabels.osc1Position': ['fr'],
  'controlLabels.osc1Octave': ['fr'],
  'controlLabels.osc1Phase': ['fr'],
  'controlLabels.osc2Table': ['fr'],
  'controlLabels.osc2Position': ['fr'],
  'controlLabels.osc2Octave': ['fr'],
  'controlLabels.osc2Phase': ['fr'],
  'controlLabels.osc3Table': ['fr'],
  'controlLabels.osc3Position': ['fr'],
  'controlLabels.osc3Octave': ['fr'],
  'controlLabels.osc3Phase': ['fr'],
  'controlLabels.lFO1Mode': ['fr', 'id'],
  'controlLabels.osc1Warp1': ['id'],
  'controlLabels.osc1Warp2': ['id'],
  'controlLabels.osc1Level': ['id'],
  'controlLabels.osc1Pan': ['id', 'vi'],
  'controlLabels.osc1Unison': ['id', 'tr', 'vi'],
  'controlLabels.osc1Detune': ['id'],
  'controlLabels.osc1Output': ['id'],
  'controlLabels.osc2Warp1': ['id'],
  'controlLabels.osc2Warp2': ['id'],
  'controlLabels.osc2Level': ['id'],
  'controlLabels.osc2Pan': ['id', 'vi'],
  'controlLabels.osc2Unison': ['id', 'tr', 'vi'],
  'controlLabels.osc2Detune': ['id'],
  'controlLabels.osc2Output': ['id'],
  'controlLabels.osc3Warp1': ['id'],
  'controlLabels.osc3Warp2': ['id'],
  'controlLabels.osc3Level': ['id'],
  'controlLabels.osc3Pan': ['id', 'vi'],
  'controlLabels.osc3Unison': ['id', 'tr', 'vi'],
  'controlLabels.osc3Detune': ['id'],
  'controlLabels.osc3Output': ['id'],
  'controlLabels.filter1Level': ['id'],
  'controlLabels.filter1Pan': ['id'],
  'controlLabels.filter2Level': ['id'],
  'controlLabels.filter2Pan': ['id'],
  'controlLabels.bus1Level': ['id'],
  'controlLabels.bus2Level': ['id'],
  'controlLabels.bus1Output': ['id'],
  'controlLabels.osc1Fine': ['it'],
  'controlLabels.osc2Fine': ['it'],
  'controlLabels.osc3Fine': ['it'],
  // ── Wavelyne Echo Reverb's face (TASK-654) ──────────────────────────────
  //
  // *Modulation* is the German and French word, as their synth panels write it; Indonesian
  // producers say *Detail* and *Output*, as the catalogue's own `controlLabels.output` does.
  'echoReverbFace.sections.modulation': ['de', 'fr'],
  'echoReverbFace.detail': ['id'],
  'echoReverbFace.sections.output': ['id'],
  // ── The low-end pair (TASK-611) ──────────────────────────────────────────
  //
  // *Sub 1* and *Sub 2* are what the generators are called in every Latin-script language: *sub*
  // is the producer's word for the sub-bass everywhere, and the number is the generator's. The
  // other scripts write it in their own letters (Саб, サブ, 서브, सब, جهير, 超低音). *Stereo* is the
  // German, Indonesian, Italian, Dutch, Polish and Turkish word.
  'controlLabels.sub1': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.sub2': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'lowEnd.sub1': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'lowEnd.sub2': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.stereo': ['de', 'id', 'it', 'nl', 'pl', 'tr'],
  // ── The faces of Wavelyne Reverb and Room (TASK-654) ───────────────────────
  //
  // An equaliser's *Band* is the German studio word, as `controlLabels.band1Gain` writes it.
  'm13bFaces.band': ['de'],
  // ── The look samples (TASK-679C) ─────────────────────────────────────────
  //
  // Each a studio's own word in that language, as the control labels already write it: *L* and
  // *R* (German, Dutch; Polish *L* for lewy), *Feedback*, *Presets*, *EQ*, *Modulation*,
  // *Stereo*, *Balance*, *Gate*, *Bypass*, *Filter*, *Slot*, *Taps*, *Macro*, *Sections*,
  // *Pre-delay*, *Pattern*, *Timing* and *Envelope* where the studio says them so.
  'look.left': ['de', 'nl', 'pl'],
  'look.right': ['de', 'nl'],
  'look.feedback': ['de'],
  'look.presets': ['de', 'es', 'nl', 'pt-BR'],
  'look.presetsOf': ['de', 'es', 'nl', 'pt-BR'],
  'look.sections.eq': ['de', 'es', 'nl'],
  'look.sections.modulation': ['de', 'fr'],
  // ⚠ Copied from `editor.cc.expression`, the same word in German and French (TASK-679L).
  'look.expression': ['de', 'fr'],
  'look.sections.taps': ['es'],
  'look.sections.filters': ['nl'],
  'look.sectionsLabel': ['fr'],
  // ⚠ German's and French's word for a note is English's; German and Dutch say Release.
  'look.noteTitle': ['de', 'fr'],
  'look.release': ['de', 'nl'],
  'look.clusters.stereo': ['de', 'id', 'pl', 'tr'],
  'look.clusters.balance': ['de', 'es', 'fr'],
  'look.clusters.gate': ['de', 'it', 'nl', 'pt-BR'],
  'look.clusters.bypass': ['de', 'es', 'pt-BR'],
  'look.clusters.feedback': ['de'],
  'look.clusters.gap': ['it'],
  'look.clusters.pattern': ['it'],
  'look.clusters.timing': ['nl'],
  'look.pages.filter': ['de', 'id', 'nl'],
  'look.pages.slot': ['de', 'id', 'it', 'pt-BR'],
  'look.pages.macro': ['es', 'fr', 'it', 'nl', 'pt-BR', 'vi'],
  'look.pages.envelope': ['pt-BR'],
  // ⚠ TASK-992: a low-end device's *Sub* is the studio's word in most languages, as the control
  // choices write it (`controlChoices.sub`); Indonesian's word for a unit is *Unit*.
  'look.pages.sub': ['ar', 'de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'look.pages.unit': ['id'],
  // ⚠ TASK-991, the titles of the looks written by hand: each the catalogue's own word for
  // that part of a device (most copied from the control labels, where a studio's word in a
  // language is often English's: *Drive*, *Fuzz*, *Wah*, *Chorus*, *Delay*, *Sub 1*).
  'look.sections.subs': ['de', 'es', 'fr', 'nl', 'pt-BR'],
  'look.sections.drive': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'look.sections.compressor': ['nl', 'pt-BR'],
  'look.sections.gate': ['de', 'it', 'nl', 'pt-BR'],
  'look.sections.tape': ['nl'],
  'look.sections.volume': ['fr', 'id', 'it', 'nl', 'pt-BR'],
  'look.sections.filter': ['de', 'id', 'nl'],
  'look.sections.pan': ['id', 'vi'],
  'look.sections.pattern': ['it'],
  'look.clusters.tremolo': ['de', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'look.clusters.tuner': ['id', 'pl'],
  'look.clusters.compressor': ['nl', 'pt-BR'],
  'look.clusters.wah': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'look.clusters.octave': ['fr'],
  'look.clusters.boost': ['es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'look.clusters.drive': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'look.clusters.fuzz': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'look.clusters.chorus': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'look.clusters.doubler': ['de', 'id', 'it', 'nl', 'tr', 'vi'],
  'look.clusters.delay': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'look.clusters.reverb': ['es', 'id', 'pt-BR', 'tr'],
  'look.clusters.routing': ['de', 'pl'],
  'look.clusters.console': ['fr', 'it', 'pt-BR'],
  'look.clusters.convolution': ['fr'],
  'look.clusters.filter': ['de', 'id', 'nl'],
  'look.clusters.air': ['fr'],
  'look.clusters.envelope': ['pt-BR'],
  'look.clusters.envelopeTwo': ['id', 'nl', 'pt-BR', 'vi'],
  'look.clusters.subOne': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'look.clusters.subTwo': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'look.clusters.wind': ['de', 'nl'],
  'look.clusters.phase': ['de', 'fr'],
  'look.pages.pad': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  // ── Final check's layout (TASK-437C) ─────────────────────────────────────
  //
  // "Masters" is the studio's word in French, Dutch and Brazilian Portuguese (les masters, de
  // masters, os masters); "Source" is the French word; "Target" the Indonesian; "File" the
  // Italian computing word.
  'finalcheck.layout.tabMasters': ['fr', 'nl', 'pt-BR'],
  'finalcheck.layout.colSource': ['fr'],
  'finalcheck.layout.colTarget': ['id'],
  'finalcheck.layout.colFile': ['it'],
  // ── The strip's Echo knob ────────────────────────────────────────────────
  //
  // ⛔ Freally Flipcopy's own translations, taken as they are (owner,
  // 2026-10-06: the same controls in every Freally app): "Echo" is the word in
  // German, Dutch and Polish.
  'mixer.knob.echo': ['de', 'nl', 'pl'],
  // ⛔ TASK-423: Freally Handscore's own words for its Granular knob and its
  // strip compressor, brought with them (`score:mixer.*` registers the same).
  'mixer.knob.granular': ['de', 'es', 'id', 'pl', 'pt-BR'],
  'editor.parameters.granular': ['de', 'es', 'id', 'pl', 'pt-BR'],
  'mixer.comp.attack': ['de', 'nl'],
  'mixer.comp.release': ['de', 'nl'],
  'mixer.comp.ratio': ['de', 'fr', 'nl'],
  // "Compressor" is the word in Dutch and in Brazilian Portuguese.
  'editor.parameters.compressorOn': ['nl', 'pt-BR'],
  'editor.parameters.echo': ['de', 'nl', 'pl'],
  // ── The menu titles that keep their English word ─────────────────────────
  //
  // ⛔ Same decision as the control labels below, applied to the menu bar added
  // on 2026-09-09. **`Transport` is the DAW word**, not a translation gap: it
  // is what Cubase, Studio One and Reaper put on that menu in German, French,
  // Dutch, Polish, Turkish and Vietnamese, and what a producer in those
  // languages already reads everywhere else.
  //
  // ⚠ Latin-script only, exactly as below. Japanese gets `トランスポート`,
  // Korean `트랜스포트`, Russian `Транспорт`, Chinese `走带` — none of them keeps
  // the Latin text, and none of them is listed here.
  // ⛔ **`Pattern` IS THE DAW WORD** — OWNER-B3. ⚠ German, Italian, Polish,
  // Turkish and Vietnamese producers all say *Pattern* for this, and their own
  // DAWs print it: a `Muster`, a `Modello` or a `Wzór` button would be a word
  // nobody in a studio uses. ▶ Only the numbered NAME keeps it — the panel
  // title, the hints and the sentences around it are all translated, which is
  // the difference between a loanword and a gap.
  //
  // ⚠ Latin-script only, exactly as the entries around it: Russian gets
  // `Паттерн`, Japanese `パターン`, Korean `패턴`, Chinese `样式` — none of them is
  // listed here.
  'patterns.newName': ['de', 'it', 'pl', 'tr', 'vi'],
  // ⛔ TASK-387C, FL Studio's PAT/SONG switch — the same loanword on its
  // Pattern side, in the same five languages; and **`Song` is the German
  // DAW word** for the other side (Cubase's, FL's, Ableton's German
  // interfaces print it). ⚠ Everywhere else both sides are translated.
  'transport.listen.pattern': ['de', 'it', 'pl', 'tr', 'vi'],
  'transport.listen.song': ['de'],
  // ⛔ TASK-437S: **`Arrangement` is the word** in German (the DAW word —
  // Cubase's, FL's and Ableton's German interfaces print it), in French (the
  // ordinary French noun) and in Dutch (the ordinary Dutch noun). ⚠ Only the
  // name itself, its numbered default and the launcher's word for a track on
  // its timeline; every sentence around them is translated.
  'arrangements.label': ['de', 'fr', 'nl'],
  'arrangements.numbered': ['de', 'fr', 'nl'],
  'launch.state.song': ['de', 'fr', 'nl'],
  // ⛔ **`Repitch` IS THE DAW WORD** — the tape-machine behaviour, where pitch
  // follows speed. ⚠ Ableton prints *Repitch* in its German, French, Spanish,
  // Italian, Dutch and Polish interfaces, and a `Neu tonhöhen` or a `Ponowna
  // wysokość` button would be a phrase nobody in a studio says.
  //
  // ⚠ Latin-script only, exactly as the entries around it: Russian gets
  // `Репитч`, Ukrainian `Репітч`, and Japanese, Korean and Chinese are all
  // translated — none of them is listed here.
  'editor.fitRepitch': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'menu.transport': ['de', 'fr', 'id', 'nl', 'pl', 'tr', 'vi'],
  // ⚠ `Track` is the same jargon call; Dutch and Vietnamese both use it.
  'menu.track': ['nl', 'vi'],
  // ⚠ Indonesian genuinely uses `Edit`; it is the ordinary Indonesian verb, not
  // an untranslated string.
  'menu.edit': ['id'],
  // ⚠ Dutch uses `Help` for exactly this menu, as Windows itself does in Dutch.
  'menu.help': ['nl'],

  // ⛔⛔ **`Kumite` IS THE WORD, IN EVERY LATIN-SCRIPT LANGUAGE.** ※手 — the
  // karate term for sparring — is a Japanese loanword that entered German,
  // Spanish, French, Italian, Dutch, Polish, Portuguese, Turkish, Indonesian and
  // Vietnamese unchanged, because every one of those markets learned it from the
  // dojo rather than translating it. ▶ A `Sparring` or a `Combate` button would
  // be dictionary work that no practitioner would recognise.
  //
  // ⚠ **The four non-Latin catalogues do NOT keep it and are not listed here**,
  // which is what makes this a real decision rather than ten catalogues nobody
  // got round to: Japanese has the original `組手`, Chinese `组手`, Korean
  // `쿠미테` and Russian `Кумитэ`. ⛔ The other Kumite keys — the rule
  // sentence, the hint, the buttons — are ordinary prose and ARE translated in
  // all eighteen, so this entry covers exactly the proper noun.
  'room.kumite': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],

  // ⛔ **`Updates` IS the German and the Dutch word for this**, and it is the
  // word on that menu in Windows' own German and Dutch builds, in Ableton's,
  // and in every installer either market has ever run. ▶ `Aktualisierungen` and
  // `Bijwerkingen` are dictionary answers — and the Dutch one is worse than
  // unidiomatic, because *bijwerkingen* is what a pharmacist calls side effects.
  //
  // ⚠ **The other sixteen catalogues all differ**, including Spanish
  // `Actualizaciones`, Turkish `Güncellemeler` and Japanese `アップデート`, so
  // this is a decision about two languages rather than a gap in eighteen. ⛔ And
  // it covers exactly the section's name: every one of the twenty `updates.*`
  // strings under it is ordinary prose and is translated in all eighteen.
  'settings.updates': ['de', 'nl'],

  // ⚠ `Camera` is the ordinary word in Dutch and Vietnamese — both spell it
  // exactly this way — so it is a real translation rather than a gap. ▶ Same
  // call as `menu.transport` above: the other sixteen catalogues all differ,
  // including `Kamera`, `Cámara` and `カメラ`, so this is not a catalogue nobody
  // has got round to.
  'room.cameraOn': ['nl', 'vi'],

  // ── The control labels that keep their English word ──────────────────────
  //
  // ⛔ **ONE decision, not 106 excuses: pro audio is an English-jargon field.**
  // Cubase and Studio One ship German panels that say `Gain`, `Attack`,
  // `Threshold` and `Low Cut`, and a German producer reads those words on every
  // other DAW they have ever opened. Translating them to `Verstärkung`,
  // `Ansprechzeit` and `Schwellwert` is correct German and wrong for the
  // audience — the panel would be *more* foreign, not less.
  //
  // ⚠ **It applies to the Latin-script languages only, and that is the whole
  // point.** Japanese, Korean, Chinese, Russian, Ukrainian, Arabic and Hindi do
  // not keep Latin text in an interface — they use katakana, hangul, a real
  // translation or a transliteration — so **not one of them appears in a list
  // below**, and every one of them is still checked. The same convention gives
  // different answers because the markets' own DAWs do.
  //
  // ⛔ **What is NOT here is the test of it.** `Frequency`, `Level`, `Width`,
  // `Length`, `Size`, `Depth`, `Noise`, `Material` and two hundred more are
  // plainly descriptive words, and every catalog translates them.
  // ── The word French and English genuinely share ──────────────────────────
  //
  // ⚠ **`Octaves` IS the French word**, and so is `{{octaves}} octaves`. The gate is right to be suspicious of a
  // string identical to English, and wrong here — French, like English, took it
  // from the Latin *octava*. ⛔ Translating it to anything else would be
  // inventing a word to satisfy a test, which is the failure this registry
  // exists to make impossible: the exemption is one line, it names the locale,
  // and `has no SAME_AS_ENGLISH entry that is no longer true` deletes it the day
  // somebody translates the key properly.
  // ⚠ **`Loop` is the word Italian and Brazilian Portuguese producers use.**
  // Both markets' own DAWs say it, and a `Ciclo` or a `Laço` button would be
  // correct dictionary work and wrong for somebody who has looped a bar in
  // every other program they own. ⛔ The other fifteen catalogues translate it,
  // including Spanish and French, because those markets did not borrow it.
  // ⚠ **`Pause` IS the German and the French word**, from the same Latin
  // *pausa* English took it from. ⛔ Translating it to `Anhalten` or `Suspendre`
  // would be inventing a word to satisfy a test — the failure this registry
  // exists to make deliberate rather than silent.
  // ⚠ **`Browser` is the loanword these three markets use**, and it is what
  // Ableton's own German, Italian and Dutch builds say. ⛔ `Durchsuchen`,
  // `Sfogliatore` and `Bladeraar` are dictionary answers to a question nobody
  // asked — a producer reads `Browser` in every other DAW they own.
  // ⛔ **A percentage is a number and a sign, not a sentence** — TASK-099A's
  // conversion bar. In Dutch, Polish, Brazilian Portuguese, Indonesian,
  // Vietnamese, Hindi, Japanese, Korean and Chinese the sign follows the digits
  // with no space, exactly as in English, and writing anything else would be
  // inventing a convention to satisfy a test.
  //
  // ⚠ **The locales that DO differ are not here and are still checked**, which
  // is what makes this exemption a claim rather than a blanket: German,
  // Spanish, French, Italian, Russian and Ukrainian take a space before the
  // sign, Turkish puts it in front of the number, and Arabic uses ٪.
  'convert.percent': ['hi', 'id', 'ja', 'ko', 'nl', 'pl', 'pt-BR', 'vi', 'zh-CN'],
  // ⚠ **`Radar` IS the word in these eight**, spelled identically — it is an
  // international loanword from the same acronym, and every one of these markets
  // writes it exactly so. Translating it would be inventing a word to satisfy a
  // test. ⛔ The other nine are NOT here and are still checked: Japanese,
  // Korean, Chinese, Russian, Ukrainian, Arabic and Hindi write it in their own
  // scripts, and Vietnamese hyphenates it as `Ra-đa`.
  // ⚠ **`dB` is an SI-derived unit SYMBOL, not a word.** It is written `dB` in
  // every Latin-script locale here, exactly as `Hz` and `kHz` are, and inventing
  // a local spelling would be wrong on every other meter a producer owns.
  // ⛔ The locales that DO write it differently are not here and are still
  // checked: Russian and Ukrainian take `дБ`, and Arabic spells it out.
  'mixer.loudnessChange': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  // ⚠ **`Service` IS the French word**, spelled identically, and **`Target` IS
  // the Indonesian one** — both borrowed and in everyday use. ⛔ Every other
  // locale is not here and is still checked.
  'mixer.loudnessPlatform': ['fr'],
  'mixer.loudnessTarget': ['id'],
  'mixer.radar': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr'],
  // ⚠ **`Slot` is the word Indonesian and Italian use for it**, borrowed and
  // spelled identically. ⛔ The other fifteen are NOT here and are still checked —
  // German takes `Platz`, French `Emplacement`, Turkish `Yuva`, and the
  // non-Latin scripts all write their own.
  'mixer.radarSlot': ['id', 'it'],
  'browser.title': ['de', 'it', 'nl'],
  // ⚠ **`Instruments` IS the French word**, spelled identically. Translating
  // it to anything else would be inventing a word to satisfy a test.
  'places.instruments': ['fr'],
  'preview.pause': ['de', 'fr'],
  'preview.loop': ['it', 'pt-BR'],
  'editor.keys.octaves': ['fr'],
  'editor.keys.range': ['fr'],
  // ⚠ `Action` is the French word too — same Latin root, and it is what a
  // French DAW panel says.
  'controlLabels.action': ['fr'],
  'controlLabels.accent': ['fr', 'nl'],
  'controlLabels.detune': ['id'],
  'controlLabels.pad10Choke': ['de'],
  'controlLabels.pad11Choke': ['de'],
  'controlLabels.pad12Choke': ['de'],
  'controlLabels.pad13Choke': ['de'],
  'controlLabels.pad14Choke': ['de'],
  'controlLabels.pad15Choke': ['de'],
  'controlLabels.pad16Choke': ['de'],
  'controlLabels.pad1Choke': ['de'],
  'controlLabels.pad2Choke': ['de'],
  'controlLabels.pad3Choke': ['de'],
  'controlLabels.pad4Choke': ['de'],
  'controlLabels.pad5Choke': ['de'],
  'controlLabels.pad6Choke': ['de'],
  'controlLabels.pad7Choke': ['de'],
  'controlLabels.pad8Choke': ['de'],
  'controlLabels.pad9Choke': ['de'],
  'controlLabels.pan': ['id', 'vi'],
  'controlLabels.pattern': ['it'],
  // ⚠ `Position` is the German and the French word too — same Latin root, and
  // it is what Cubase's own German panel says.
  'controlLabels.position': ['de', 'fr'],
  'controlLabels.register': ['id'],
  // ⚠ `Round Robin` is what a German sampler panel says — Kontakt's own, and
  // every library built for it. ⛔ `Rundlauf` is correct German and would
  // read as a networking term to the audience this panel has.
  'controlLabels.roundRobin': ['de'],
  'controlLabels.slots': ['de', 'nl'],
  'controlLabels.start': ['de'],
  'controlLabels.reverb': ['es', 'id', 'pt-BR', 'tr'],
  'controlLabels.absorption': ['de', 'fr'],
  'controlLabels.air': ['fr'],
  'controlLabels.attack': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  // ⚠ **`Bend`, `Timbre` and `Zone` are MPE's own vocabulary**, and the MPE
  // specification is in English. Cubase, Bitwig and Logic all say "Bend" on
  // their German, Spanish and French panels, and a producer setting up an
  // Expressive E or a Seaboard has read the word in every manual they own.
  // ⛔ `Tonhöhenbeugung` is correct German and would leave them looking for
  // the control they came for.
  'controlLabels.bend1': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr'],
  'controlLabels.bend2': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr'],
  'controlLabels.bend3': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr'],
  'controlLabels.bend4': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr'],
  // ⚠ `Timbre` came into English from French and went on into Spanish,
  // Portuguese, Dutch and Indonesian unchanged.
  'controlLabels.timbre1': ['es', 'fr', 'id', 'nl', 'pt-BR'],
  'controlLabels.timbre2': ['es', 'fr', 'id', 'nl', 'pt-BR'],
  'controlLabels.timbre3': ['es', 'fr', 'id', 'nl', 'pt-BR'],
  'controlLabels.timbre4': ['es', 'fr', 'id', 'nl', 'pt-BR'],
  'controlLabels.zone': ['de', 'fr', 'nl'],
  // ⚠ `Formant` is the phonetics term, and phonetics wrote it in Latin. Every
  // one of these languages uses it unchanged in an acoustics textbook.
  'controlLabels.formant': ['de', 'fr', 'nl', 'pl', 'tr', 'vi'],
  // ⚠ `Target` is the word Indonesian uses — an English loan that is standard
  // in Indonesian technical writing.
  'controlLabels.targetA': ['id'],
  'controlLabels.targetB': ['id'],
  'controlLabels.balance': ['de', 'es', 'fr'],
  'controlLabels.band1Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band1Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band2Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band2Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band3Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band3Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band4Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band4Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.bass': ['de', 'id', 'vi'],
  // ⚠ TASK-420: the role a track is heard as — the same word as the control,
  // for the same reason. ⛔ And `Compressor` IS the Dutch and the Brazilian
  // Portuguese word, spelled identically; the other fifteen are checked.
  'suggest.role.bass': ['de', 'id', 'vi'],
  'suggest.compressor': ['nl', 'pt-BR'],
  'controlLabels.beats': ['de'],
  'controlLabels.bias': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.ceiling': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.centre': ['fr'],
  'controlLabels.compander': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.crossover': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.crossover1': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.crossover2': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.crossover3': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.curve': ['nl'],
  'controlLabels.cutoff': ['de', 'id', 'it', 'nl'],
  'controlLabels.decay': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.delay': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.diffusion': ['de', 'fr'],
  'controlLabels.diode': ['de', 'fr', 'nl', 'vi'],
  'controlLabels.direction': ['fr'],
  'controlLabels.dispersion': ['de', 'fr'],
  'controlLabels.dither': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.drip': ['de'],
  'controlLabels.drive': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.duck': ['de'],
  'controlLabels.engine': ['de', 'nl', 'vi'],
  'controlLabels.feedback': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.filter': ['de', 'id', 'nl'],
  'controlLabels.floor': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.flutter': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.formulation': ['fr'],
  'controlLabels.gain': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.gate': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.glide': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.headBump': ['de', 'id'],
  'controlLabels.highCut': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.highPass': ['de', 'id', 'tr', 'vi'],
  'controlLabels.highShelf': ['de', 'id', 'nl', 'pl', 'tr', 'vi'],
  'controlLabels.hold': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.input': ['id'],
  'controlLabels.interval': ['id', 'nl'],
  'controlLabels.jitter': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.knee': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.landing': ['nl'],
  'controlLabels.latch': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.level': ['id'],
  'controlLabels.lookahead': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lowCut': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lowShelf': ['de', 'id', 'nl', 'pl', 'tr', 'vi'],
  'controlLabels.makeup': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.manual': ['es', 'id', 'pt-BR'],
  'controlLabels.master': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.material': ['de', 'es', 'id', 'pt-BR'],
  'controlLabels.max': ['de', 'fr', 'it', 'nl'],
  'controlLabels.mid': ['id'],
  'controlLabels.midQ': ['id'],
  'controlLabels.min': ['de', 'fr', 'id', 'it', 'nl', 'pl', 'tr'],
  'controlLabels.mix': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.mode': ['fr', 'id'],
  'controlLabels.model': ['id', 'nl', 'pl', 'tr'],
  'controlLabels.modes': ['fr'],
  'controlLabels.modulation': ['de', 'fr'],
  'controlLabels.object': ['nl'],
  'controlLabels.octaves': ['fr'],
  'controlLabels.offset': ['id', 'it', 'nl'],
  'controlLabels.output': ['id'],
  'controlLabels.oversample': ['id', 'vi'],
  'controlLabels.pitch': ['id', 'pt-BR'],
  'controlLabels.pitchBend': ['de', 'id'],
  'controlLabels.preDelay': ['de', 'id'],
  'controlLabels.presence': ['de', 'id', 'nl', 'pl', 'tr', 'vi'],
  'controlLabels.range': ['de', 'it'],
  'controlLabels.rate': ['de'],
  'controlLabels.ratio': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.ratioA': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.ratioB': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.ratioC': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.ratioD': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.ratioDown': ['de'],
  'controlLabels.ratioUp': ['de'],
  'controlLabels.release': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.sag': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.saturation': ['fr'],
  'controlLabels.sidechainHPF': ['tr'],
  'controlLabels.sidechainLPF': ['tr'],
  'controlLabels.squelch': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.subdivision': ['fr'],
  'controlLabels.sustain': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.swing': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.sync': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.tension': ['fr'],
  'controlLabels.threshold': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.tilt': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr'],
  'controlLabels.timing': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'vi'],
  'controlLabels.treble': ['id', 'vi'],
  'controlLabels.velocity': ['de', 'es', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.wow': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  // ── Wavelyne Grain Layers (TASK-464–466) ────────────────────────────────
  //
  // ⛔ Each the same reason as the lone word it is built on, registered above: "Kernel" and
  // "Erosion" are the German words; "Rate" is the German control's word (`controlLabels.rate`)
  // and "Sync" every Latin-script language's (`controlLabels.sync`), so "LFO 1 Rate" and
  // "LFO 1 Sync" read as English does; "Source" is the French word (`finalcheck.layout.colSource`),
  // so "Mod 1 Source" too. ⚠ Every other language and every other label of the device is checked.
  'controlLabels.kernel': ['de'],
  'controlLabels.erosion': ['de'],
  'controlLabels.lFO1Rate': ['de'],
  'controlLabels.lFO2Rate': ['de'],
  'controlLabels.lFO3Rate': ['de'],
  'controlLabels.lFO4Rate': ['de'],
  'controlLabels.lFO1Sync': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO2Sync': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO3Sync': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO4Sync': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.mod1Source': ['fr'],
  'controlLabels.mod2Source': ['fr'],
  'controlLabels.mod3Source': ['fr'],
  'controlLabels.mod4Source': ['fr'],
  'controlLabels.mod5Source': ['fr'],
  'controlLabels.mod6Source': ['fr'],
  'controlLabels.mod7Source': ['fr'],
  'controlLabels.mod8Source': ['fr'],
  'controlLabels.mod9Source': ['fr'],
  'controlLabels.mod10Source': ['fr'],
  'controlLabels.mod11Source': ['fr'],
  'controlLabels.mod12Source': ['fr'],
  'controlLabels.mod13Source': ['fr'],
  'controlLabels.mod14Source': ['fr'],
  'controlLabels.mod15Source': ['fr'],
  'controlLabels.mod16Source': ['fr'],
  // ⚠ The face's three group names that are the French words themselves.
  'grainLayers.grains': ['fr'],
  'grainLayers.expression': ['fr'],
  'grainLayers.modulation': ['fr'],
  // ⚠ French spells "moment"/"moments" exactly as English does, and Dutch the
  // singular (its plural is `momenten`).
  'history.moments_one': ['fr', 'nl'],
  'history.moments_other': ['fr'],
  // ⛔ **"±24 dB" is a number and a unit, and `dB` is on the PRESERVED list.**
  // ⚠ So the whole string is identical in every language that writes the unit
  // in Latin script — there is nothing in it to translate. Russian and
  // Ukrainian write "дБ" and Arabic writes it in its own script; those three
  // are still checked.
  'devices.curveRange': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  // ⛔ **"Clip" is the studio word for a piece of audio or MIDI on a timeline**,
  // and German, Spanish, French, Italian and Dutch audio software all write it
  // exactly as English does — it is what Ableton, Logic and Cubase say in each
  // of them. ⚠ Not a shortcut: the other twelve translate or transliterate it —
  // Polish "Klip", Vietnamese "Đoạn", Chinese "片段" — and they are still
  // checked.
  'editor.tabs.clip': ['de', 'es', 'fr', 'it', 'nl'],
  // ⛔ **"samples" and "ms" are both the Dutch words**, so the whole readout is
  // spelled identically. ⚠ Every other language renders at least one of the two
  // differently — "muestras", "campioni", "сэмплов", "サンプル" — and all
  // seventeen are still checked.
  'devices.latency': ['nl'],
  // ⛔ **"Kata" is a JAPANESE word this product borrowed**, and it stays the
  // word in every language that took it from Japanese unchanged — which is
  // every one that writes in Latin script. ⚠ The others transliterate it, and
  // Japanese and Chinese write the character it came from.
  'editor.kata': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  // ⛔ **"Take" is the studio word, borrowed unchanged.** German, Indonesian,
  // Italian, Dutch and Brazilian Portuguese all say *take* in a studio — it is
  // what is written on the track sheet and what an engineer says out loud.
  // ⚠ The other thirteen translate it, and they are still checked.
  'editor.takeLane': ['de', 'id', 'it', 'nl', 'pt-BR'],
  // ⛔ **The automation vocabulary, where the word is genuinely the same.**
  // ⚠ Every one of these was checked against what the language actually
  // writes, not waved through: German and French both spell "Automation"; Dutch
  // uses the English "Curve" in audio software; "Parameter" is the Indonesian
  // word; and Italian and Brazilian Portuguese both write "Volume". The other
  // twelve languages translate all of them and are still checked.
  'editor.automation': ['de', 'fr'],
  'editor.parameter': ['de', 'id', 'nl'],
  'editor.parameters.volume': ['fr', 'id', 'it', 'nl', 'pt-BR'],
  'editor.parameters.pan': ['id'],
  'editor.autoTools.curve': ['nl'],
  'editor.automationModes.latch': ['de'],
  'editor.automationModes.touch': ['de'],
  // ⛔ **"Legato" is ITALIAN, and every one of these took it unchanged.** It is
  // the word printed on the score in all of them — a "translation" like German
  // *Bindebogen* names the slur mark rather than the articulation, and would be
  // a worse word for the button than the one a musician already reads.
  // ⚠ Not a shortcut: Arabic, Hindi, Japanese, Korean, Russian, Ukrainian and
  // Chinese all transliterate or translate it, and they are still checked.
  'editor.transforms.legato': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'shortcuts.editor.legato': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  // "Editor" is the ordinary word for one in all five, and it is what every
  // other DAW's localised UI uses. ⚠ Not a shortcut: Indonesian, Polish,
  // Turkish and the rest are translated, and they are still checked.
  'panels.editor': ['de', 'es', 'it', 'nl', 'pt-BR'],
  // Italian and Brazilian Portuguese both use the English word for a mixing
  // desk in a studio context — "mixer" is what the hardware is called there.
  'panels.mixer': ['it', 'pt-BR'],
  // ⚠ Italian writes "File" exactly as English does — it is the word on every
  // Italian application's menu bar, and "Archivio" would read as an archive
  // rather than as the File menu.
  'project.file': ['it'],
  // "Arrangement" is the ordinary word in German, French and Dutch — all three
  // borrowed it from the same place English did.
  'regions.arrangement': ['de', 'fr', 'nl'],
  // "System" is the German word, spelled identically.
  'theme.system': ['de'],
  // "Audio" is the ordinary word in six of them — it is Latin, and they all
  // took it unchanged.
  'settings.audio': ['de', 'es', 'fr', 'id', 'it', 'nl'],
  // Same story for "Plugins", which is English borrowed wholesale.
  'settings.plugins': ['de', 'es', 'fr', 'pt-BR'],
  // French spells "Action", "Collaboration" and "Version" exactly as English does.
  'settings.action': ['fr'],
  'settings.collaboration': ['fr'],
  'settings.version': ['de', 'fr'],
  // "General" is the Spanish word too, spelled identically.
  'settings.general': ['es'],
  // ⚠ "Track" is the ordinary word in Dutch and is the borrowed one every
  // Vietnamese producer uses — Vietnamese music software says "track", not
  // "bản nhạc", which means a piece of music rather than a channel.
  'mixer.newTrack': ['nl', 'vi'],
  // ⚠ **And the session card's counted forms.** Dutch pluralises "track" exactly
  // as English does. ⛔ Vietnamese is NOT here: it has no plural inflection, so
  // it carries only `_other` — the category English spells "tracks" — and the
  // two differ. Listing it would name a form Vietnamese does not have.
  'sessionCard.tracks_one': ['nl'],
  'sessionCard.tracks_other': ['nl'],
  // ⚠ **"Clip" is the studio's word in four of them**, taken whole — Spanish,
  // French and Dutch pluralise it English's way too, and Italian leaves it
  // uninflected (so only its singular matches). ⛔ German capitalises the noun
  // and Portuguese says *clipe*, so neither is here and both are still checked.
  'sessionCard.clips_one': ['es', 'fr', 'it', 'nl'],
  'sessionCard.clips_other': ['es', 'fr', 'nl'],
  // ⚠ "Expression" is the German and the French word, spelled as English
  // spells it — and it is what the MIDI standard calls controller 11.
  'editor.cc.expression': ['de', 'fr'],
  // ⛔ **The church modes are Greek proper nouns**, and music theory borrows
  // them unchanged almost everywhere. Vietnamese theory writes all five exactly
  // as English does; Indonesian adapts four of them and leaves Dorian alone.
  // ⚠ Translating a mode name into something a musician does not use would be
  // worse than leaving it — this is the case the list exists for.
  'editor.kinds.dorian': ['id', 'vi'],
  'editor.kinds.phrygian': ['vi'],
  'editor.kinds.lydian': ['vi'],
  'editor.kinds.mixolydian': ['vi'],
  'editor.kinds.locrian': ['vi'],
  // ⚠ "Minor" is Indonesian's word for it, spelled identically.
  'editor.kinds.minor': ['id'],
  // ⚠ And "bar" is the borrowed one every Indonesian producer uses for a
  // musical bar — the same story as "Solo" below.
  'editor.snaps.bar': ['id'],
  // "Solo" is Indonesian's word for it too, borrowed with the rest of the
  // studio vocabulary.
  // ⚠ Vietnamese borrows it too, for the same reason.
  'mixer.solo': ['id', 'vi'],
  // ⛔ `kHz` is an SI unit symbol, and it is written identically in every
  // Latin-script language and in Japanese, Korean and Chinese technical text.
  // ⚠ It is **not** in `PRESERVED`, because four of the eighteen genuinely do
  // translate it — Arabic, Hindi, Russian and Ukrainian all render it in their
  // own script — and marking it preserved would stop those four being checked.
  // "Audio" is Latin and six of them took it unchanged — the same list
  // `settings.audio` already carries, for the same word.
  'mixer.kind.audio': ['de', 'es', 'fr', 'id', 'it', 'nl'],
  // ⚠ "Zoom" is the ordinary word in all six. It is not in PRESERVED because
  // the other twelve genuinely do translate it, and marking it preserved would
  // stop those twelve being checked.
  'arrangement.zoom': ['de', 'es', 'fr', 'it', 'nl', 'pt-BR'],
  // ⚠ "Tempo" is Italian, and Italian is where the other five borrowed it from.
  'arrangement.tempo': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'tr'],
  // ⚠ "Marker" is the word in German and Dutch, and Polish took it too.
  'arrangement.markerName': ['de', 'nl'],
  // ⛔ The four fractional grid values are NUMERALS, and a numeral is not a
  // translation. ⚠ Six of the eighteen do render them differently — Arabic and
  // Hindi in their own digits, Japanese, Korean and Chinese as "2分" and the
  // like — which is exactly why these are per-locale exemptions rather than
  // PRESERVED entries.
  'snap.half': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'ru', 'tr', 'uk', 'vi'],
  'snap.quarter': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'ru', 'tr', 'uk', 'vi'],
  'snap.eighth': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'ru', 'tr', 'uk', 'vi'],
  'snap.sixteenth': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'ru', 'tr', 'uk', 'vi'],
  // ⚠ And the thirty-second FL Studio's snap offers (TASK-437S), the same numeral.
  'snap.thirtysecond': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'ru', 'tr', 'uk', 'vi'],
  // ⛔⛔ **`Sus4` IS A CHORD SYMBOL, NOT A WORD** — B5-5. ▶ It is written
  // exactly this way on every lead sheet, in every chord chart and in every DAW,
  // in every one of these languages. ⚠ Translating it into something a musician
  // does not read would be worse than leaving it, which is the case this list
  // exists for — the same argument the church modes above make.
  'editor.chords.sus4': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'ru', 'tr', 'uk', 'vi'],
  // ⚠ "Augmented" is the word Indonesian music theory uses, spelled as English
  // spells it — the same story as `editor.kinds.dorian` above.
  'editor.chords.aug': ['id'],
  // ⚠ "Flam" is the drum rudiment's name, and Indonesian percussion writing
  // takes it unchanged — the same story as the church modes.
  'editor.tools.flam': ['id'],
  // ⚠ "Minor" is Indonesian's word for it too, exactly as `editor.kinds.minor`
  // above already records for the scale of the same name.
  'editor.chords.minor': ['id'],
  // ⚠ "Octave" is the French word, and French is where English took it from.
  'editor.chords.octave': ['fr'],
  'status.sampleRate': [
    'de',
    'es',
    'fr',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],

  // ── The score namespace: Handscore's catalogues (TASK-354) ─────────────────
  //
  // ⛔ Each entry names a `score:` key and exactly the languages its line is
  // English in, as every entry above does — computed from the catalogues, not
  // copied from Handscore's looser "may be English anywhere" list, so the other
  // languages of each key are still checked and `has no SAME_AS_ENGLISH entry
  // that is no longer true` deletes an excuse the day its line is translated.
  // ⚠ **A key's legend, as the keyboard prints it.** Ctrl, Shift, Esc, Tab and
  // PgUp are Latin on a Japanese, an Arabic or a Russian keyboard, so the
  // shortcut sheet prints them that way. ⛔ Where a language's keyboards print
  // their own — German `Strg` and `Umschalt`, French `Entrée` — the catalogue
  // translates it, is not listed, and is still checked.
  'score:key.ctrl': [
    'ar',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'score:key.delete': [
    'ar',
    'hi',
    'id',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'score:key.end': [
    'ar',
    'hi',
    'id',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'score:key.enter': [
    'ar',
    'hi',
    'id',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'score:key.esc': [
    'ar',
    'de',
    'es',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'score:key.home': [
    'ar',
    'hi',
    'id',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'score:key.pageDown': [
    'ar',
    'hi',
    'id',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'score:key.pageUp': [
    'ar',
    'hi',
    'id',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'score:key.shift': [
    'ar',
    'hi',
    'id',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  // ⚠ **A unit's symbol, a number and its sign.** `ms`, `Hz`, `%`, a score out
  // of 100, a tempo mark (`♩ = 120`) and the clock's `d h min s` are written the
  // same wherever a language does not write its own — and the ones that do
  // (`мс`, `٪`, `Гц`) are not listed and are still checked.
  'score:envelope.ms': ['de', 'es', 'fr', 'it', 'ja', 'ko', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'score:settings.latency.value': ['de', 'es', 'fr', 'it', 'ja', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'score:listen.tuner.a4Value': [
    'ar',
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'score:songTools.prosody': [
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'uk',
    'vi',
    'zh-CN',
  ],
  'score:lessons.clock.time': ['es', 'pl', 'pt-BR'],
  // ⚠ **A name, not a word.** A4 is the reference note, MIDI the protocol, PDF
  // the format and AABA a song form's letters; a chord's name is two slots the
  // app's own words fill (`{{root}} {{quality}}`).
  'score:listen.chord.named': [
    'ar',
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  // ⚠ **The musical term itself.** Tempo, Legato and Solo are Italian, and
  // every Latin-script catalogue here writes them as Italian does.
  'score:chips.tempo': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'tr'],
  'score:pdf.tempo': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'tr'],
  'score:envelope.triggers.legato': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr'],
  'score:tabs.soloKey': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr'],
  // ⛔ **The studio's own words, decided as this file's control labels are.**
  // Mixer, Master, Arrangement, Attack, Release, Ratio, Mix, Pan, Gate, EQ,
  // Echo, Granular, Audio and Sample are what a producer in these languages
  // reads on every other DAW. ⚠ The non-Latin catalogues write their own and
  // are not listed: every one of them is still checked.
  'score:tabs.mixer': ['de', 'id', 'it', 'nl', 'pt-BR'],
  'score:shortcuts.groups.mixer': ['de', 'id', 'it', 'nl', 'pt-BR'],
  'score:lessons.make.tool.mixer': ['de', 'id', 'it', 'nl', 'pt-BR'],
  'score:mixer.master': ['de', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR'],
  'score:tabs.arrangement': ['de', 'fr', 'nl'],
  'score:shortcuts.groups.song': ['de', 'fr', 'nl'],
  'score:grade.group.arrangement': ['de', 'fr', 'nl'],
  'score:lessons.make.tool.song': ['de', 'fr', 'nl'],
  'score:mixer.comp.attack': ['de', 'nl'],
  'score:mixer.comp.release': ['de', 'nl'],
  'score:mixer.comp.ratio': ['de', 'fr', 'nl'],
  'score:mixer.comp.mix': ['de', 'it', 'nl', 'pt-BR'],
  'score:mixer.knob.pan': ['de', 'fr', 'id', 'it', 'nl', 'pt-BR'],
  'score:envelope.kind.pan': ['fr', 'id', 'it', 'nl', 'pt-BR'],
  'score:envelope.shapes.gate': ['de', 'id', 'it', 'nl', 'pt-BR'],
  'score:mixer.cant.eq': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'tr', 'vi'],
  'score:mixer.knob.echo': ['de', 'nl', 'pl'],
  'score:mixer.cant.echo': ['nl', 'pl'],
  'score:lessons.word.echo': ['de'],
  'score:mixer.knob.granular': ['de', 'es', 'id', 'pl', 'pt-BR'],
  'score:envelope.kind.granular': ['de', 'es', 'id', 'pl', 'pt-BR'],
  'score:import.mix': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl'],
  'score:import.mixAudio': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl'],
  'score:import.mixValue': ['id', 'it', 'nl', 'pl'],
  'score:credits.sampleName': ['de', 'nl'],
  'score:pdf.samples': ['de', 'nl'],
  'score:pdf.credits': ['nl'],
  // ⚠ **The language's own word, spelled as English spells it**, each named
  // for exactly the languages where it is: Volume, Filter, Piano and Pianos;
  // Instrument in German, French, Dutch and Polish; Bass in German; Pause in
  // German and French; Instruments, Basses, Notes, Licence, Versions,
  // Suggestions, additive, Assonance and Consonance in French; Week, Start,
  // Stop, Half and Beginner in Dutch; minor in Indonesian. ⛔ Handscore's own
  // gate named each of these, language by language, and not one is excused
  // anywhere else.
  'score:envelope.kind.amp': ['fr', 'id', 'it', 'nl', 'pt-BR'],
  'score:envelope.kind.filter': ['de', 'id', 'nl'],
  'score:lessons.course.piano': ['es', 'fr', 'id', 'nl', 'pt-BR'],
  'score:picker.family.pianos': ['es', 'fr', 'pt-BR'],
  'score:picker.family.basses': ['fr'],
  'score:lessons.course.bass': ['de'],
  'score:sheets.short.bass': ['de'],
  'score:settings.sections.instrument': ['de', 'fr', 'nl', 'pl'],
  'score:mode.instruments': ['fr'],
  'score:pdf.instruments': ['fr'],
  'score:pdf.notes': ['fr'],
  'score:credits.licence': ['fr'],
  'score:transport.pause': ['de', 'fr'],
  'score:readAloud.pause': ['de', 'fr'],
  'score:readAloud.stop': ['nl'],
  'score:lessons.start': ['nl'],
  'score:lessons.week': ['nl'],
  'score:lessons.section.beginner': ['nl'],
  'score:grade.outcome.partly': ['nl'],
  'score:listen.chord.quality.min': ['id'],
  'score:lyrics.offers': ['fr'],
  'score:lessons.word.additive': ['fr'],
  'score:songTools.versions': ['fr'],
  'score:songTools.rhyme.assonance': ['fr'],
  'score:songTools.rhyme.consonance': ['fr'],
  // ⚠ **A proper name**: a raga's, a Japanese or a gamelan scale's, the blues —
  // and a fret wire's trade size, as the fret makers print it.
  'score:scale.bhairav': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'score:scale.blues': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pt-BR', 'tr', 'vi'],
  'score:scale.hirajoshi': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'score:scale.in_sen': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'score:scale.iwato': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'score:scale.kumoi': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'score:scale.pelog_selisir': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'score:scale.pelog_tembung': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'score:settings.fretWire.jumbo': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'score:settings.fretWire.mediumJumbo': ['es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'score:settings.fretWire.vintage': [
    'de',
    'es',
    'fr',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
  ],
  // ⚠ **A song section's name, borrowed as it is** — Intro, Outro, Bridge,
  // Pre-Chorus — and `Mel.`, the abbreviation a score prints over the melody.
  'score:song.kind.intro': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR'],
  'score:song.kind.outro': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR'],
  'score:song.kind.bridge': ['de'],
  'score:song.kind.preChorus': ['de'],
  'score:lessons.word.intro': ['es', 'fr', 'id', 'it', 'pt-BR'],
  'score:lessons.word.outro': ['es', 'fr', 'id', 'it', 'pt-BR'],
  'score:sheets.short.melody': ['de', 'es', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr'],
  // ── The Final check window (Phase M6) ────────────────────────────────────
  //
  // ⛔ A song's parts as the staircase names them: *Intro*, *Bridge* and
  // *Outro* are the studio words in German and Dutch, as `score:song.kind`
  // above already has them. French says *Destination*, *Section* and *Source*;
  // Indonesian says *Target*.
  'finalcheck.staircase.kind.intro': ['de', 'nl'],
  'finalcheck.staircase.kind.bridge': ['de'],
  'finalcheck.staircase.kind.outro': ['de', 'nl'],
  'finalcheck.masters.destination': ['fr'],
  'finalcheck.staircase.section': ['fr'],
  'finalcheck.report.source': ['fr'],
  'finalcheck.spec.target': ['id'],
  'finalcheck.report.target': ['id'],
  // ── Wavelyne Retro Record (TASK-481) ────────────────────────────────────
  //
  // "Controller" is the German, Italian and Dutch studio word for a MIDI controller; Indonesian
  // takes "Input" and "Level" as its own words for an interface's input and a signal's level.
  'retro.footswitchLearned': ['de', 'it', 'nl'],
  'retro.level': ['id'],
  'retro.input': ['id'],
  'retro.inputOne': ['id'],
  // ── Wavelyne Storm (TASK-467) ───────────────────────────────────────────
  //
  // "Wind" is the German and the Dutch word for wind; "zone" is the French and the Dutch word for
  // a zone, so a zone's name reads the same in both.
  'controlLabels.wind': ['de', 'nl'],
  'storm.zone': ['fr', 'nl'],
  // ── Wavelyne Siren (TASK-461) ───────────────────────────────────────────
  //
  // "Rotor" is the German, Spanish, French, Indonesian, Dutch, Brazilian Portuguese and Turkish
  // word for a rotor. "Envelope" is the Indonesian, Dutch, Brazilian Portuguese and Vietnamese
  // studio word (as their Pitch Envelope controls already say), and "Velocity" is the studio word
  // the catalogues already use for `controlLabels.velocity`, in the same nine languages.
  'controlLabels.rotor': ['de', 'es', 'fr', 'id', 'nl', 'pt-BR', 'tr'],
  'siren.sources.env1': ['id', 'nl', 'pt-BR', 'vi'],
  'siren.sources.env2': ['id', 'nl', 'pt-BR', 'vi'],
  'siren.sources.velocity': ['de', 'es', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],

  // ── The titlebar's performance meter (TASK-638) ─────────────────────────
  //
  // ⚠ **"CPU" and "RAM" are the acronyms every DAW's meter prints** — Live's,
  // Cubase's, FL Studio's — in these languages, and the compact line's labels
  // are those words. ⛔ Not PRESERVED: Russian and Ukrainian write ЦП and
  // ОЗУ/ОЗП, Arabic and Hindi their own words, and Japanese, Korean and Chinese
  // say "memory" (メモリ, 메모리, 内存) where English says RAM — and those are
  // still checked.
  'perf.cpu': ['de', 'es', 'fr', 'id', 'it', 'ja', 'ko', 'nl', 'pl', 'pt-BR', 'tr', 'vi', 'zh-CN'],
  'perf.ram': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  // ⚠ "Buffer" is the studio's word in Indonesian, Italian, Dutch and Brazilian Portuguese,
  // taken whole with the audio interface it names; and Dutch says "samples" as English does.
  'perf.detail.buffer': ['id', 'it', 'nl', 'pt-BR'],
  'perf.detail.samples': ['nl'],
  // ⚠ "Thread" is the computing word in German, Indonesian, Italian, Dutch and Brazilian
  // Portuguese, spelled as English spells it; a number and a percentage follow it.
  'perf.detail.thread': ['de', 'id', 'it', 'nl', 'pt-BR'],

  // ── Wavelyne Compressor and Bus Compressor (TASK-622/623) ──────────────
  //
  // ⚠ Bands 5 and 6 of the side-chain EQ say what bands 1 to 4 say above, for the same reason:
  // *Band* is the German, Dutch, Indonesian and Turkish word, *Gain* and *Q* the jargon those
  // panels keep. "Limit" is the German, Polish and Turkish word for a limit; "Trigger" the word
  // German, Italian and Dutch studio panels print for what sets a compressor off; "Fade" the
  // word these eight catalogues already keep for a fade (`fadeTime`, `fadeDepth`, `fadeRate`);
  // "Style" the French word; and "Target" the Indonesian loan, as `targetA` says above.
  'controlLabels.band5Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band5Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band6Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band6Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.limit': ['de', 'pl', 'tr'],
  'controlLabels.trigger': ['de', 'it', 'nl'],
  'controlLabels.fade': ['de', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.style': ['fr'],
  'controlLabels.target': ['id'],
  // ── Wavelyne Wavetable's effects racks and filters (TASK-671, TASK-668) ─
  //
  // Indonesian takes "Level" as its own word (as `osc1Level` above); "Retrigger" is the German
  // synth panel's word; "Filter" and "Stereo" are German and Indonesian words (as `filter1Cutoff`
  // above), and "Morph" is the word the German catalogue already prints (`filterMorph`).
  'controlLabels.band1Level': ['id'],
  'controlLabels.band2Level': ['id'],
  'controlLabels.band3Level': ['id'],
  'controlLabels.retrigger': ['de'],
  'controlLabels.filter1Stereo': ['de', 'id'],
  'controlLabels.filter2Stereo': ['de', 'id'],
  'controlLabels.filter1Morph': ['de'],
  'controlLabels.filter2Morph': ['de'],
  // ── Wavelyne Wavetable's arpeggiator and clip sequencer (TASK-670) ─────
  //
  // "Arp" is the abbreviation a synth panel prints in these languages, ahead of the word each
  // already keeps above for the same control on its own: Gate, Latch, Mode, Interval, Velocity,
  // Offset, Pattern and Loop as `gate`, `latch`, `mode`, `interval`, `velocity`, `offset`,
  // `pattern` and `preview.loop` say, French's *Octaves* as `editor.keys.octaves` says, and
  // "Restart" a word Polish took whole.
  'controlLabels.arpGate': ['es', 'fr', 'id', 'it', 'pt-BR', 'tr', 'vi'],
  'controlLabels.arpLatch': ['es', 'fr', 'id', 'it', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.arpMode': ['fr', 'id'],
  'controlLabels.arpOctaves': ['fr'],
  'controlLabels.arpInterval': ['id'],
  'controlLabels.arpVelocity': ['id', 'it', 'tr'],
  'controlLabels.arpOffset': ['id', 'it'],
  'controlLabels.arpPattern': ['it'],
  'controlLabels.clipLoop': ['it'],
  'controlLabels.arpRestart': ['pl'],
  // ── Wavelyne EQ's 24 bands (TASK-621) ─────────────────────────────────
  //
  // ⚠ Every band's Gain and Q, and its dynamics' Threshold, Ratio, Attack and Release, say what
  // bands 1 to 4's Gain and Q say above, for the same reason: *Band* is the German, Dutch,
  // Indonesian and Turkish word, and the rest the jargon those panels keep (as `attack`, `gain`
  // and the others plain in the list above). German keeps *Range* too, as its `range` does.
  'controlLabels.band1Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band1Range': ['de'],
  'controlLabels.band1Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band1Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band1Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band2Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band2Range': ['de'],
  'controlLabels.band2Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band2Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band2Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band3Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band3Range': ['de'],
  'controlLabels.band3Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band3Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band3Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band4Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band4Range': ['de'],
  'controlLabels.band4Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band4Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band4Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band5Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band5Range': ['de'],
  'controlLabels.band5Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band5Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band5Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band6Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band6Range': ['de'],
  'controlLabels.band6Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band6Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band6Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band7Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band7Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band7Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band7Range': ['de'],
  'controlLabels.band7Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band7Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band7Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band8Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band8Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band8Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band8Range': ['de'],
  'controlLabels.band8Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band8Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band8Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band9Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band9Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band9Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band9Range': ['de'],
  'controlLabels.band9Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band9Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band9Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band10Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band10Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band10Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band10Range': ['de'],
  'controlLabels.band10Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band10Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band10Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band11Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band11Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band11Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band11Range': ['de'],
  'controlLabels.band11Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band11Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band11Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band12Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band12Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band12Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band12Range': ['de'],
  'controlLabels.band12Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band12Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band12Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band13Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band13Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band13Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band13Range': ['de'],
  'controlLabels.band13Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band13Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band13Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band14Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band14Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band14Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band14Range': ['de'],
  'controlLabels.band14Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band14Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band14Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band15Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band15Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band15Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band15Range': ['de'],
  'controlLabels.band15Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band15Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band15Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band16Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band16Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band16Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band16Range': ['de'],
  'controlLabels.band16Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band16Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band16Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band17Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band17Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band17Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band17Range': ['de'],
  'controlLabels.band17Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band17Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band17Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band18Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band18Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band18Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band18Range': ['de'],
  'controlLabels.band18Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band18Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band18Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band19Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band19Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band19Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band19Range': ['de'],
  'controlLabels.band19Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band19Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band19Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band20Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band20Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band20Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band20Range': ['de'],
  'controlLabels.band20Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band20Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band20Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band21Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band21Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band21Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band21Range': ['de'],
  'controlLabels.band21Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band21Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band21Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band22Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band22Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band22Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band22Range': ['de'],
  'controlLabels.band22Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band22Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band22Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band23Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band23Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band23Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band23Range': ['de'],
  'controlLabels.band23Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band23Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band23Release': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band24Gain': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band24Q': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band24Threshold': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band24Range': ['de'],
  'controlLabels.band24Ratio': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band24Attack': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band24Release': ['de', 'id', 'nl', 'tr'],
  // ── Wavelyne Wavetable's modulation (TASK-669) ─────────────────────────
  //
  // LFOs 2 to 10 and the trackers say what LFO 1 and the plain controls already say above, in
  // the same languages: *Rate* (German) and *Sync* as `lFO1Rate` and `lFO1Sync`, *Phase* as
  // `lFO1Phase`, *Mode* as `lFO1Mode`, *Swing* and *Glide* as `swing` and `glide`, and French's
  // *Direction* as `direction`. The number is the LFO's or the tracker's.
  'controlLabels.lFO1Swing': ['de', 'es', 'fr', 'id', 'it', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO2Phase': ['de', 'fr'],
  'controlLabels.lFO2Swing': ['de', 'es', 'fr', 'id', 'it', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO3Phase': ['de', 'fr'],
  'controlLabels.lFO3Swing': ['de', 'es', 'fr', 'id', 'it', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO4Phase': ['de', 'fr'],
  'controlLabels.lFO4Swing': ['de', 'es', 'fr', 'id', 'it', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO5Rate': ['de'],
  'controlLabels.lFO5Sync': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO5Phase': ['de', 'fr'],
  'controlLabels.lFO5Swing': ['de', 'es', 'fr', 'id', 'it', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO6Rate': ['de'],
  'controlLabels.lFO6Sync': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO6Phase': ['de', 'fr'],
  'controlLabels.lFO6Swing': ['de', 'es', 'fr', 'id', 'it', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO7Rate': ['de'],
  'controlLabels.lFO7Sync': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO7Phase': ['de', 'fr'],
  'controlLabels.lFO7Swing': ['de', 'es', 'fr', 'id', 'it', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO8Rate': ['de'],
  'controlLabels.lFO8Sync': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO8Phase': ['de', 'fr'],
  'controlLabels.lFO8Swing': ['de', 'es', 'fr', 'id', 'it', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO9Rate': ['de'],
  'controlLabels.lFO9Sync': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO9Phase': ['de', 'fr'],
  'controlLabels.lFO9Swing': ['de', 'es', 'fr', 'id', 'it', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO10Rate': ['de'],
  'controlLabels.lFO10Sync': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.lFO10Phase': ['de', 'fr'],
  'controlLabels.lFO10Swing': ['de', 'es', 'fr', 'id', 'it', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.tracker1Glide': ['de', 'it', 'pl'],
  'controlLabels.tracker2Glide': ['de', 'it', 'pl'],
  'controlLabels.tracker3Glide': ['de', 'it', 'pl'],
  'controlLabels.tracker4Glide': ['de', 'it', 'pl'],
  'controlLabels.lFO1Direction': ['fr'],
  'controlLabels.lFO2Mode': ['fr', 'id'],
  'controlLabels.lFO2Direction': ['fr'],
  'controlLabels.lFO3Mode': ['fr', 'id'],
  'controlLabels.lFO3Direction': ['fr'],
  'controlLabels.lFO4Mode': ['fr', 'id'],
  'controlLabels.lFO4Direction': ['fr'],
  'controlLabels.lFO5Mode': ['fr', 'id'],
  'controlLabels.lFO5Direction': ['fr'],
  'controlLabels.lFO6Mode': ['fr', 'id'],
  'controlLabels.lFO6Direction': ['fr'],
  'controlLabels.lFO7Mode': ['fr', 'id'],
  'controlLabels.lFO7Direction': ['fr'],
  'controlLabels.lFO8Mode': ['fr', 'id'],
  'controlLabels.lFO8Direction': ['fr'],
  'controlLabels.lFO9Mode': ['fr', 'id'],
  'controlLabels.lFO9Direction': ['fr'],
  'controlLabels.lFO10Mode': ['fr', 'id'],
  'controlLabels.lFO10Direction': ['fr'],
  // ── Wavelyne Limiter (TASK-624) ────────────────────────────────────────
  //
  // *Crossover 4* says what `crossover1` to `crossover3` say above; "Multiband" is the German,
  // Dutch and Indonesian studio word (as their compressors' panels print it); and "Meter" is the
  // Indonesian word for a meter.
  'controlLabels.multiband': ['de', 'id', 'nl'],
  'controlLabels.crossover4': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.meter': ['id'],
  // ── Wavelyne Tape and Wavelyne Clipper (TASK-641) ─────────────────────
  //
  // *Headroom* and *Varispeed* are the studio's and the tape machine's jargon these panels keep
  // (the convention above); German writes *Pre-Emphasis* as its broadcast engineers do;
  // *Encoder* and *Decoder* are the German, Indonesian, Italian and Dutch words; *Echo* the
  // German, Dutch and Polish word; *Transport* the French and Dutch word; and Indonesian keeps
  // *Soft Clip* as its clippers print it.
  'controlLabels.headroom': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.preEmphasis': ['de'],
  'controlLabels.varispeed': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.encoder': ['de', 'id', 'it', 'nl'],
  'controlLabels.decoder': ['de', 'id', 'it', 'nl'],
  'controlLabels.echo': ['de', 'nl', 'pl'],
  'controlLabels.transport': ['fr', 'nl'],
  'controlLabels.softClip': ['id'],
  // ── Wavelyne Multiband and Wavelyne De-Esser (TASK-625, TASK-626) ──────
  //
  // Bands 5 and 6 and each band's appended controls say what the plain words say above, in the
  // same languages: *Crossover 5* as `crossover3`; *Band* the German, Dutch, Indonesian and
  // Turkish word (as `band1Gain`), with *Knee* and *Lookahead* as `knee` and `lookahead`;
  // German's *Ratio Down* and *Ratio Up* as `ratioDown` and `ratioUp`; and Indonesian's *Mode*
  // as `mode`, with *Mid/Side* the stereo jargon it keeps.
  'controlLabels.crossover5': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.band5RatioDown': ['de'],
  'controlLabels.band5RatioUp': ['de'],
  'controlLabels.band5': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band6RatioDown': ['de'],
  'controlLabels.band6RatioUp': ['de'],
  'controlLabels.band6': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band1Knee': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band1Lookahead': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band2Knee': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band2Lookahead': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band3Knee': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band3Lookahead': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band4Knee': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band4Lookahead': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band5Knee': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band5Lookahead': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band6Knee': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band6Lookahead': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band1Mode': ['id'],
  'controlLabels.band1MidSide': ['id'],
  'controlLabels.band2Mode': ['id'],
  'controlLabels.band2MidSide': ['id'],
  'controlLabels.band3Mode': ['id'],
  'controlLabels.band3MidSide': ['id'],
  'controlLabels.band4Mode': ['id'],
  'controlLabels.band4MidSide': ['id'],
  'controlLabels.band5Mode': ['id'],
  'controlLabels.band5MidSide': ['id'],
  'controlLabels.band6Mode': ['id'],
  'controlLabels.band6MidSide': ['id'],
  // ── The modulation effects and Wavelyne Filter (TASK-644, TASK-645) ────
  //
  // *Ensemble* is the effect's own name in these languages, as the string machines' panels print
  // it; *Drift* is the German, Dutch and Indonesian studio word and *Routing* the German and
  // Polish one; filters 1 to 4 say what `filter1Drive`, `filter1Level` and `filter1Pan` say above
  // (*Filter* the German and Indonesian word, *Delay* and *Drive* the jargon `delay` and `drive`
  // keep), and Indonesian takes *Offset* whole, as `offset` does.
  'controlLabels.drift': ['de', 'id', 'nl'],
  'controlLabels.routing': ['de', 'pl'],
  'controlLabels.ensemble1': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.ensemble2': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.ensemble3': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.ensemble4': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.filter1Delay': ['de', 'id'],
  'controlLabels.filter2Delay': ['de', 'id'],
  'controlLabels.filter3Drive': ['de', 'id'],
  'controlLabels.filter3Delay': ['de', 'id'],
  'controlLabels.filter4Drive': ['de', 'id'],
  'controlLabels.filter4Delay': ['de', 'id'],
  'controlLabels.filter1Offset': ['id'],
  'controlLabels.filter2Offset': ['id'],
  'controlLabels.filter3Offset': ['id'],
  'controlLabels.filter3Level': ['id'],
  'controlLabels.filter3Pan': ['id'],
  'controlLabels.filter4Offset': ['id'],
  'controlLabels.filter4Level': ['id'],
  'controlLabels.filter4Pan': ['id'],
  // ── Phase M13's faces (TASK-654) ─────────────────────────────────────────
  //
  // *Echo* is the German, Dutch and Polish word; *Modulation* the German and French; *Filter* the
  // German, Dutch and Indonesian studio word (as `controlLabels.filter1Delay` records), *Filters*
  // the Dutch plural. The number is the filter's.
  'm13Faces.echo': ['de', 'nl', 'pl'],
  'm13Faces.modulation': ['de', 'fr'],
  'm13Faces.filters': ['nl'],
  'm13Faces.filter1': ['de', 'id', 'nl'],
  'm13Faces.filter2': ['de', 'id', 'nl'],
  'm13Faces.filter3': ['de', 'id', 'nl'],
  'm13Faces.filter4': ['de', 'id', 'nl'],
  // ── The flagship reverbs (TASK-643) ─────────────────────────────────────
  //
  // *Chorus* is the effect's own name in these languages (Wavelyne Chorus's panel says it);
  // *Analog* the German, Indonesian, Polish, Turkish and Vietnamese spelling; *Sweep* the German,
  // Italian and Dutch studio word; *Compression* and *Era* the French and the Indonesian and
  // Brazilian Portuguese words; the decay-rate EQ's *Q* the jargon Indonesian and Turkish keep (as
  // `band1Q`); and Indonesian takes *Preamp*, *Speaker* and *Bell* whole, with Vietnamese's *Bell*
  // the filter shape's studio name.
  'controlLabels.analog': ['de', 'id', 'pl', 'tr', 'vi'],
  'controlLabels.sweep': ['de', 'it', 'nl'],
  'controlLabels.chorus': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.compression': ['fr'],
  'controlLabels.era': ['id', 'pt-BR'],
  'controlLabels.decayEQ1Q': ['id', 'tr'],
  'controlLabels.decayEQ2Q': ['id', 'tr'],
  'controlLabels.decayEQ3Q': ['id', 'tr'],
  'controlLabels.decayEQ4Q': ['id', 'tr'],
  'controlLabels.decayEQ5Q': ['id', 'tr'],
  'controlLabels.decayEQ6Q': ['id', 'tr'],
  'controlLabels.preamp': ['id'],
  'controlLabels.speaker': ['id'],
  'controlLabels.bell': ['id', 'vi'],
  // ── Wavelyne Echo Reverb (TASK-651) ─────────────────────────────────────
  //
  // *Shimmer* is the effect's own name in these languages (a pitched reverb's, as the pedals
  // print it); *Warp* the word German, Indonesian, Dutch, Polish and Vietnamese synth panels
  // keep, as the wavetable's warp slots say it.
  'controlLabels.warp': ['de', 'id', 'nl', 'pl', 'vi'],
  'controlLabels.shimmer': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  // ── Every device choice (charter rule 6, 2026-11-14) ─────────────────────
  //
  // ⛔ `controlChoices`: the roster's choices, one key per meaning (`ParamSpec::choice_key`). Each
  // group's reason covers every key in it.
  //
  // A numbered unit, named as the panel already names its controls (`controlLabels.osc1`, `macro1`,
  // `lFO1Rate`): the word these languages keep for it, then its number. *Rack*, *Vibe*, *Pedal* and
  // *Modern* are style families; *Phaser* and *Bus* the studio's own words.
  'controlChoices.bus2': ['de', 'es', 'fr', 'id', 'it', 'nl', 'tr', 'vi'],
  'controlChoices.filter1': ['de', 'id', 'nl'],
  'controlChoices.filter2': ['de', 'id', 'nl'],
  'controlChoices.lFO1': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO10': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO10X': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO1X': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO2': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO2X': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO3': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO3X': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO4': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO4X': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO5': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO5X': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO6': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO6X': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO7': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO7X': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO8': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO8X': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO9': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.lFO9X': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.macro1': ['es', 'fr', 'it', 'nl', 'pt-BR', 'vi'],
  'controlChoices.macro2': ['es', 'fr', 'it', 'nl', 'pt-BR', 'vi'],
  'controlChoices.macro3': ['es', 'fr', 'it', 'nl', 'pt-BR', 'vi'],
  'controlChoices.macro4': ['es', 'fr', 'it', 'nl', 'pt-BR', 'vi'],
  'controlChoices.macro5': ['es', 'fr', 'it', 'nl', 'pt-BR', 'vi'],
  'controlChoices.macro6': ['es', 'fr', 'it', 'nl', 'pt-BR', 'vi'],
  'controlChoices.macro7': ['es', 'fr', 'it', 'nl', 'pt-BR', 'vi'],
  'controlChoices.macro8': ['es', 'fr', 'it', 'nl', 'pt-BR', 'vi'],
  'controlChoices.math1': ['fr'],
  'controlChoices.math2': ['fr'],
  'controlChoices.math3': ['fr'],
  'controlChoices.math4': ['fr'],
  'controlChoices.modern1': ['de', 'id', 'nl', 'tr'],
  'controlChoices.modern10': ['de', 'id', 'nl', 'tr'],
  'controlChoices.modern11': ['de', 'id', 'nl', 'tr'],
  'controlChoices.modern12': ['de', 'id', 'nl', 'tr'],
  'controlChoices.modern13': ['de', 'id', 'nl', 'tr'],
  'controlChoices.modern14': ['de', 'id', 'nl', 'tr'],
  'controlChoices.modern15': ['de', 'id', 'nl', 'tr'],
  'controlChoices.modern16': ['de', 'id', 'nl', 'tr'],
  'controlChoices.modern17': ['de', 'id', 'nl', 'tr'],
  'controlChoices.modern2': ['de', 'id', 'nl', 'tr'],
  'controlChoices.modern3': ['de', 'id', 'nl', 'tr'],
  'controlChoices.modern4': ['de', 'id', 'nl', 'tr'],
  'controlChoices.modern5': ['de', 'id', 'nl', 'tr'],
  'controlChoices.modern6': ['de', 'id', 'nl', 'tr'],
  'controlChoices.modern7': ['de', 'id', 'nl', 'tr'],
  'controlChoices.modern8': ['de', 'id', 'nl', 'tr'],
  'controlChoices.modern9': ['de', 'id', 'nl', 'tr'],
  'controlChoices.osc1': ['es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.osc2': ['es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.osc3': ['es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pedal1': ['de', 'es', 'id', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pedal10': ['de', 'es', 'id', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pedal11': ['de', 'es', 'id', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pedal12': ['de', 'es', 'id', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pedal13': ['de', 'es', 'id', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pedal14': ['de', 'es', 'id', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pedal15': ['de', 'es', 'id', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pedal16': ['de', 'es', 'id', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pedal2': ['de', 'es', 'id', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pedal3': ['de', 'es', 'id', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pedal4': ['de', 'es', 'id', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pedal5': ['de', 'es', 'id', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pedal6': ['de', 'es', 'id', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pedal7': ['de', 'es', 'id', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pedal8': ['de', 'es', 'id', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pedal9': ['de', 'es', 'id', 'pt-BR', 'tr', 'vi'],
  'controlChoices.poly8': ['de', 'fr', 'nl'],
  'controlChoices.rack1': ['de', 'es', 'fr', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.rack10': ['de', 'es', 'fr', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.rack11': ['de', 'es', 'fr', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.rack12': ['de', 'es', 'fr', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.rack2': ['de', 'es', 'fr', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.rack3': ['de', 'es', 'fr', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.rack4': ['de', 'es', 'fr', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.rack5': ['de', 'es', 'fr', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.rack6': ['de', 'es', 'fr', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.rack7': ['de', 'es', 'fr', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.rack8': ['de', 'es', 'fr', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.rack9': ['de', 'es', 'fr', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.tracker1': ['de', 'it', 'nl', 'pl'],
  'controlChoices.tracker2': ['de', 'it', 'nl', 'pl'],
  'controlChoices.tracker3': ['de', 'it', 'nl', 'pl'],
  'controlChoices.tracker4': ['de', 'it', 'nl', 'pl'],
  'controlChoices.vibe1': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.vibe2': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.vibe3': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.vibe4': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.vibe5': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.vibe6': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.phaser2': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.phaser4': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.phaser6': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.phaser8': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.band1': ['de', 'nl'],
  'controlChoices.band1Balance': ['de'],
  'controlChoices.band1Bass': ['de', 'id'],
  'controlChoices.band1Drive': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band1Feedback': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band1Level': ['id'],
  'controlChoices.band1Mid': ['id'],
  'controlChoices.band1Mix': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band1Presence': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band1Tilt': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band1Treble': ['id'],
  'controlChoices.band2': ['de', 'nl'],
  'controlChoices.band2Balance': ['de'],
  'controlChoices.band2Bass': ['de', 'id'],
  'controlChoices.band2Drive': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band2Feedback': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band2Level': ['id'],
  'controlChoices.band2Mid': ['id'],
  'controlChoices.band2Mix': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band2Presence': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band2Tilt': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band2Treble': ['id'],
  'controlChoices.band3': ['de', 'nl'],
  'controlChoices.band3Balance': ['de'],
  'controlChoices.band3Bass': ['de', 'id'],
  'controlChoices.band3Drive': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band3Feedback': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band3Level': ['id'],
  'controlChoices.band3Mid': ['id'],
  'controlChoices.band3Mix': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band3Presence': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band3Tilt': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band3Treble': ['id'],
  'controlChoices.band4': ['de', 'nl'],
  'controlChoices.band4Balance': ['de'],
  'controlChoices.band4Bass': ['de', 'id'],
  'controlChoices.band4Drive': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band4Feedback': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band4Level': ['id'],
  'controlChoices.band4Mid': ['id'],
  'controlChoices.band4Mix': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band4Presence': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band4Tilt': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band4Treble': ['id'],
  'controlChoices.band5': ['de', 'nl'],
  'controlChoices.band5Balance': ['de'],
  'controlChoices.band5Bass': ['de', 'id'],
  'controlChoices.band5Drive': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band5Feedback': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band5Level': ['id'],
  'controlChoices.band5Mid': ['id'],
  'controlChoices.band5Mix': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band5Presence': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band5Tilt': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band5Treble': ['id'],
  'controlChoices.band6': ['de', 'nl'],
  'controlChoices.band6Balance': ['de'],
  'controlChoices.band6Bass': ['de', 'id'],
  'controlChoices.band6Drive': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band6Feedback': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band6Level': ['id'],
  'controlChoices.band6Mid': ['id'],
  'controlChoices.band6Mix': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band6Presence': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band6Tilt': ['de', 'id', 'nl', 'tr'],
  'controlChoices.band6Treble': ['id'],
  'controlChoices.crossover1': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.crossover2': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.crossover3': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.crossover4': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.crossover5': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.filter1Cutoff': ['de', 'id'],
  'controlChoices.filter1Stereo': ['de', 'id'],
  'controlChoices.filter2Cutoff': ['de', 'id'],
  'controlChoices.filter2Stereo': ['de', 'id'],
  'controlChoices.filter3Cutoff': ['de', 'id'],
  'controlChoices.filter3Stereo': ['de', 'id'],
  'controlChoices.filter4Cutoff': ['de', 'id'],
  'controlChoices.filter4Stereo': ['de', 'id'],
  'controlChoices.filter5Cutoff': ['de', 'id'],
  'controlChoices.filter5Stereo': ['de', 'id'],
  'controlChoices.filter6Cutoff': ['de', 'id'],
  'controlChoices.filter6Stereo': ['de', 'id'],
  //
  // A note's letter name, by the locale's own convention: these languages name notes by letter
  // (German, Dutch and Polish write `H`, `Cis`, `Dis` for the rest), the others by syllable.
  'controlChoices.a': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'pl', 'vi', 'zh-CN'],
  'controlChoices.aSharp': ['hi', 'id', 'ja', 'ko', 'vi', 'zh-CN'],
  'controlChoices.b': ['hi', 'id', 'ja', 'ko', 'nl', 'vi', 'zh-CN'],
  'controlChoices.c': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'pl', 'vi', 'zh-CN'],
  'controlChoices.c0': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'pl', 'vi', 'zh-CN'],
  'controlChoices.c1': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'pl', 'vi', 'zh-CN'],
  'controlChoices.c2': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'pl', 'vi', 'zh-CN'],
  'controlChoices.c3': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'pl', 'vi', 'zh-CN'],
  'controlChoices.c4': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'pl', 'vi', 'zh-CN'],
  'controlChoices.c5': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'pl', 'vi', 'zh-CN'],
  'controlChoices.c6': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'pl', 'vi', 'zh-CN'],
  'controlChoices.c7': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'pl', 'vi', 'zh-CN'],
  'controlChoices.c8': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'pl', 'vi', 'zh-CN'],
  'controlChoices.c9': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'pl', 'vi', 'zh-CN'],
  'controlChoices.cMinus1': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'pl', 'vi', 'zh-CN'],
  'controlChoices.cSharp': ['hi', 'id', 'ja', 'ko', 'vi', 'zh-CN'],
  'controlChoices.d': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'pl', 'vi', 'zh-CN'],
  'controlChoices.dSharp': ['hi', 'id', 'ja', 'ko', 'vi', 'zh-CN'],
  'controlChoices.e': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'pl', 'vi', 'zh-CN'],
  'controlChoices.f': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'pl', 'vi', 'zh-CN'],
  'controlChoices.fSharp': ['hi', 'id', 'ja', 'ko', 'vi', 'zh-CN'],
  'controlChoices.g': ['de', 'hi', 'id', 'ja', 'ko', 'nl', 'pl', 'vi', 'zh-CN'],
  'controlChoices.gSharp': ['hi', 'id', 'ja', 'ko', 'vi', 'zh-CN'],
  //
  // A note value written as the locale's snap grid writes it (`snap.quarter`): the fraction itself
  // in these languages.
  'controlChoices.1Over1': [
    'de',
    'es',
    'fr',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
  ],
  'controlChoices.1Over16': [
    'de',
    'es',
    'fr',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
  ],
  'controlChoices.1Over2': [
    'de',
    'es',
    'fr',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
  ],
  'controlChoices.1Over32': [
    'de',
    'es',
    'fr',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
  ],
  'controlChoices.1Over4': [
    'de',
    'es',
    'fr',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
  ],
  'controlChoices.1Over64': [
    'de',
    'es',
    'fr',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
  ],
  'controlChoices.1Over8': [
    'de',
    'es',
    'fr',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
  ],
  'controlChoices.1Over128': [
    'de',
    'es',
    'fr',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
  ],
  //
  // A number and a unit's symbol, in the locale's own convention: these languages write `Hz`, `kHz`,
  // `ms`, `dB`, `dB/oct` and `ips` as English does (Russian and Ukrainian write `Гц`, `мс`, `дБ`;
  // Arabic its own words), with the decimal mark their own.
  'controlChoices.0DB': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.0Ms': ['de', 'es', 'fr', 'hi', 'it', 'ja', 'ko', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.0Point1S': ['hi'],
  'controlChoices.0Point3S': ['hi'],
  'controlChoices.0Point6S': ['hi'],
  'controlChoices.100Hz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.10KHz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.10Ms': [
    'de',
    'es',
    'fr',
    'hi',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
  ],
  'controlChoices.12DBOct': ['es', 'fr', 'hi', 'ja', 'ko', 'nl', 'vi', 'zh-CN'],
  'controlChoices.12KHz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.16KHz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.18DBOct': ['es', 'fr', 'hi', 'ja', 'ko', 'nl', 'vi', 'zh-CN'],
  'controlChoices.1Point2KHz': ['hi', 'ja', 'ko', 'zh-CN'],
  'controlChoices.1Point2S': ['hi'],
  'controlChoices.20Hz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.20KHz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.20Ms': [
    'de',
    'es',
    'fr',
    'hi',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
  ],
  'controlChoices.24DBOct': ['es', 'fr', 'hi', 'ja', 'ko', 'nl', 'vi', 'zh-CN'],
  'controlChoices.30Hz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.36DBOct': ['es', 'fr', 'hi', 'ja', 'ko', 'nl', 'vi', 'zh-CN'],
  'controlChoices.3DBOct': ['es', 'fr', 'hi', 'ja', 'ko', 'nl', 'vi', 'zh-CN'],
  'controlChoices.3KHz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.400Hz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.40Ms': [
    'de',
    'es',
    'fr',
    'hi',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
  ],
  'controlChoices.48DBOct': ['es', 'fr', 'hi', 'ja', 'ko', 'nl', 'vi', 'zh-CN'],
  'controlChoices.4KHz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.5KHz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.5Ms': ['de', 'es', 'fr', 'hi', 'it', 'ja', 'ko', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.60Hz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.6DBOct': ['es', 'fr', 'hi', 'ja', 'ko', 'nl', 'vi', 'zh-CN'],
  'controlChoices.72DBOct': ['es', 'fr', 'hi', 'ja', 'ko', 'nl', 'vi', 'zh-CN'],
  'controlChoices.7Point5Ips': ['ar', 'hi', 'ja', 'ko', 'zh-CN'],
  'controlChoices.80Ms': [
    'de',
    'es',
    'fr',
    'hi',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
  ],
  'controlChoices.8KHz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.96DBOct': ['es', 'fr', 'hi', 'ja', 'ko', 'nl', 'vi', 'zh-CN'],
  'controlChoices.add9': [
    'de',
    'es',
    'fr',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
  ],
  'controlChoices.drop2': [
    'ar',
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.hz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.minor6': ['id'],
  'controlChoices.minor7': ['id'],
  'controlChoices.minor7Drop2': ['id'],
  'controlChoices.minor7Drop3': ['id'],
  'controlChoices.minor9': ['id'],
  'controlChoices.notch12': ['es', 'it', 'nl', 'pt-BR'],
  'controlChoices.notch24': ['es', 'it', 'nl', 'pt-BR'],
  'controlChoices.peak12': ['de'],
  'controlChoices.peak24': ['de'],
  'controlChoices.plus6DB': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.2Point5Ms': ['hi', 'ja', 'ko'],
  'controlChoices.1Ms': ['de', 'es', 'fr', 'hi', 'it', 'ja', 'ko', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.25Ms': [
    'de',
    'es',
    'fr',
    'hi',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
  ],
  'controlChoices.33Rpm': ['es', 'id', 'pt-BR'],
  'controlChoices.45Rpm': ['es', 'id', 'pt-BR'],
  'controlChoices.50Hz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.78Rpm': ['es', 'id', 'pt-BR'],
  'controlChoices.8Ms': ['de', 'es', 'fr', 'hi', 'it', 'ja', 'ko', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.1KHz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.1Point5KHz': ['hi', 'ja', 'ko', 'zh-CN'],
  'controlChoices.200Hz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.2KHz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.2Point3KHz': ['hi', 'ja', 'ko', 'zh-CN'],
  'controlChoices.300Hz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.3Point5KHz': ['hi', 'ja', 'ko', 'zh-CN'],
  'controlChoices.40KHz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.500Hz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.5Point6KHz': ['hi', 'ja', 'ko', 'zh-CN'],
  'controlChoices.700Hz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.7KHz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.plus2DB': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.plus4DB': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.proportional3Band': ['de'],
  'controlChoices.1x12Alnico': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.1x15Bass': ['de'],
  'controlChoices.1x18Bass': ['de'],
  'controlChoices.2x10Bass': ['de'],
  'controlChoices.2x12Alnico': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.2x15Bass': ['de'],
  'controlChoices.4x10Bass': ['de'],
  'controlChoices.4x12Vintage': ['de'],
  'controlChoices.8x10Bass': ['de'],
  //
  // The same word in these languages, or the studio's own English word their producers use for it:
  // an effect's or a genre's name (*Chorus*, *Flanger*, *Phaser*, *Wah*, *Fuzz*, *Crunch*,
  // *Backbeat*, *Boom Bap*, *Shuffle*, *Two-Step*, *Dub*), a studio term (*Sync*, *Sidechain*,
  // *Drive*, *Mix*, *Solo*, *Mono*, *Stereo*, *Bypass*, *Legato*, *Tempo*, *Vintage*, *Wavetable*),
  // a proper name (*Hann*, *Tukey*, *Blackman*, *Bézier*, *Alnico*, a mode's name), or a word the
  // language shares with English (*Normal*, *Modal*, *Tonal*, *Digital*, *Radio*, *Arena*).
  'controlChoices.aftertouch': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.amplitude': ['de', 'fr', 'nl', 'pt-BR'],
  'controlChoices.auto': ['de', 'es', 'fr', 'it', 'nl', 'pl', 'pt-BR'],
  'controlChoices.backbeat': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.balance': ['de', 'es', 'fr'],
  'controlChoices.bezier': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.blackman': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.blues': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.boomBap': [
    'de',
    'es',
    'fr',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.bus': ['de', 'es', 'fr', 'id', 'it', 'nl', 'tr', 'vi'],
  'controlChoices.bypass': ['es', 'it', 'pt-BR'],
  'controlChoices.centre': ['fr'],
  'controlChoices.chorus': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'vi'],
  'controlChoices.circuit': ['fr'],
  'controlChoices.clap': ['de', 'fr'],
  'controlChoices.clip': ['pt-BR'],
  'controlChoices.controller': ['de', 'it', 'nl'],
  'controlChoices.crossfade': ['nl', 'pt-BR'],
  'controlChoices.crunch': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.curve': ['nl'],
  'controlChoices.cutoff': ['de', 'id', 'it', 'nl'],
  'controlChoices.cycle': ['fr'],
  'controlChoices.dense': ['fr'],
  'controlChoices.digital': ['de', 'es', 'id', 'pt-BR'],
  'controlChoices.diode': ['de', 'fr', 'nl'],
  'controlChoices.direct': ['fr', 'nl'],
  'controlChoices.dorian': ['id', 'vi'],
  'controlChoices.drift': ['de', 'nl'],
  'controlChoices.drive': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.dub': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi', 'zh-CN'],
  'controlChoices.eco': ['de', 'es', 'it', 'nl', 'pt-BR'],
  'controlChoices.ensemble': ['de', 'fr', 'it', 'nl'],
  'controlChoices.erosion': ['de'],
  'controlChoices.expander': ['de', 'nl'],
  'controlChoices.fine': ['it'],
  'controlChoices.flatTop': ['de'],
  'controlChoices.fourOnTheFloor': ['de'],
  'controlChoices.gate': ['de', 'it', 'nl', 'pt-BR'],
  'controlChoices.germanium': ['de', 'fr', 'id', 'nl'],
  'controlChoices.granular': ['de', 'es', 'id', 'pt-BR'],
  'controlChoices.guitar': ['vi'],
  'controlChoices.hann': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.hard': ['nl'],
  'controlChoices.hardClip': ['de'],
  'controlChoices.hardSync': ['de'],
  'controlChoices.harp': ['nl'],
  'controlChoices.hiHat': ['de'],
  'controlChoices.image': ['fr'],
  'controlChoices.insert': ['de', 'fr', 'it', 'nl', 'pl', 'tr'],
  'controlChoices.jitter': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.keyboardSplit': ['de', 'it', 'nl'],
  'controlChoices.kick': ['id', 'tr'],
  'controlChoices.lED': [
    'ar',
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.ladder': ['it', 'nl'],
  'controlChoices.ladderNotch': ['it', 'nl', 'pt-BR'],
  'controlChoices.legato': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.level': ['id'],
  'controlChoices.linear': ['de', 'id', 'pt-BR'],
  'controlChoices.locrian': ['vi'],
  'controlChoices.long': ['fr'],
  'controlChoices.loop': ['it', 'pt-BR'],
  'controlChoices.loudness': ['de', 'it', 'pt-BR'],
  'controlChoices.lydian': ['vi'],
  'controlChoices.manual': ['es', 'id', 'pt-BR'],
  'controlChoices.master': ['de', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.mastering': ['de', 'fr', 'id', 'it', 'nl', 'pl', 'tr', 'vi'],
  'controlChoices.maximumOf': ['de', 'fr', 'nl'],
  'controlChoices.membrane': ['fr'],
  'controlChoices.minimumOf': ['de', 'fr', 'id', 'nl', 'pl'],
  'controlChoices.minor': ['id'],
  'controlChoices.minorChord': ['id'],
  'controlChoices.mixolydian': ['vi'],
  'controlChoices.modal': ['de', 'es', 'fr', 'id', 'pt-BR', 'tr'],
  'controlChoices.modern': ['de', 'id', 'nl', 'tr'],
  'controlChoices.mono': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.monoLegato': ['de'],
  'controlChoices.monotone': ['fr'],
  'controlChoices.multiband': ['de', 'nl'],
  'controlChoices.multisample': ['de', 'nl'],
  'controlChoices.neutral': ['de'],
  'controlChoices.normal': ['de', 'es', 'fr', 'id', 'pt-BR', 'tr'],
  'controlChoices.note': ['de', 'fr'],
  'controlChoices.notes': ['fr'],
  'controlChoices.octaves': ['fr'],
  'controlChoices.offset': ['id', 'it', 'nl'],
  'controlChoices.open': ['nl'],
  'controlChoices.openBack': ['nl'],
  'controlChoices.opto': ['de', 'fr', 'nl'],
  'controlChoices.overdrive': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pad': ['id', 'it', 'nl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.pan': ['id', 'vi'],
  'controlChoices.parallel': ['de', 'nl'],
  'controlChoices.pause': ['de', 'fr'],
  'controlChoices.peakFilter': ['de'],
  'controlChoices.pentode': ['de', 'fr', 'nl', 'vi'],
  'controlChoices.phrygian': ['vi'],
  'controlChoices.piano': ['es', 'fr', 'id', 'nl', 'pt-BR', 'vi'],
  'controlChoices.pingPong': ['de'],
  'controlChoices.pitch': ['id', 'pt-BR'],
  'controlChoices.poly': ['de', 'fr', 'nl'],
  'controlChoices.positive': ['fr'],
  'controlChoices.preDelay': ['de', 'id'],
  'controlChoices.proportional': ['de'],
  'controlChoices.rate': ['de'],
  'controlChoices.rectangular': ['es'],
  'controlChoices.sample': ['de', 'nl'],
  'controlChoices.shuffle': [
    'de',
    'es',
    'fr',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.sidechain': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.slap': ['id', 'tr', 'vi'],
  'controlChoices.slide': ['de', 'it', 'nl', 'pl'],
  'controlChoices.snare': ['de', 'id', 'nl'],
  'controlChoices.softClip': ['de'],
  'controlChoices.softSync': ['de'],
  'controlChoices.solo': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.spectral': ['fr'],
  'controlChoices.spectrum': ['nl'],
  'controlChoices.spiral': ['id'],
  'controlChoices.stereo': ['de', 'id', 'it', 'nl', 'pl', 'tr', 'vi'],
  'controlChoices.stop': ['it', 'nl', 'pl'],
  'controlChoices.sub': ['ar', 'de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.sweep': ['de', 'it', 'nl'],
  'controlChoices.sync': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.table': ['fr'],
  'controlChoices.tape': ['nl'],
  'controlChoices.tempo': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'tr'],
  'controlChoices.tilt': ['de'],
  'controlChoices.tom': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr'],
  'controlChoices.tonal': ['de', 'es', 'fr', 'id', 'pt-BR', 'tr'],
  'controlChoices.transient': ['de'],
  'controlChoices.transistor': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pt-BR'],
  'controlChoices.transparent': ['de', 'fr'],
  'controlChoices.triangular': ['es', 'pt-BR'],
  'controlChoices.trigger': ['nl'],
  'controlChoices.triode': ['de', 'fr', 'nl', 'vi'],
  'controlChoices.tukey': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.turbine': ['de', 'fr', 'nl'],
  'controlChoices.twoStep': [
    'de',
    'es',
    'fr',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
    'zh-CN',
  ],
  'controlChoices.typeI': ['fr', 'nl'],
  'controlChoices.typeII': ['fr', 'nl'],
  'controlChoices.typeIV': ['fr', 'nl'],
  'controlChoices.ultra': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr'],
  'controlChoices.velocity': ['de', 'es', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.vintage': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr'],
  'controlChoices.warm': ['de', 'nl'],
  'controlChoices.wavetable': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.wild': ['de', 'nl'],
  'controlChoices.wind': ['de', 'nl'],
  'controlChoices.air': ['fr'],
  'controlChoices.audio': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl'],
  'controlChoices.brush': ['nl'],
  'controlChoices.cabasa': ['de', 'es', 'fr', 'it', 'nl', 'vi'],
  'controlChoices.detector': ['es', 'nl', 'pt-BR'],
  'controlChoices.drums': ['de', 'nl'],
  'controlChoices.fan': ['tr'],
  'controlChoices.flanger': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.general': ['es'],
  'controlChoices.half': ['nl'],
  'controlChoices.hats': ['de', 'nl'],
  'controlChoices.metalNoise': ['es', 'pl', 'pt-BR', 'tr'],
  'controlChoices.oneCycle': ['fr'],
  'controlChoices.radio': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'vi'],
  'controlChoices.shaker': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.song': ['de', 'nl'],
  'controlChoices.standard': ['de', 'fr', 'it'],
  'controlChoices.surface': ['fr'],
  'controlChoices.violet': ['fr', 'nl'],
  'controlChoices.abrupt': ['de', 'nl'],
  'controlChoices.arena': ['de', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr'],
  'controlChoices.dryPlusWet': ['de'],
  'controlChoices.filter': ['de', 'id', 'nl'],
  'controlChoices.fuzz': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.garage': ['de', 'fr', 'it', 'nl'],
  'controlChoices.grains': ['de', 'fr', 'nl'],
  'controlChoices.hand': ['de', 'nl'],
  'controlChoices.host': ['de', 'id', 'it', 'nl', 'pl', 'pt-BR'],
  'controlChoices.output': ['id'],
  'controlChoices.phaser': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.reverb': ['es', 'id', 'pt-BR', 'vi'],
  'controlChoices.shaper': ['de', 'it'],
  'controlChoices.shifter': ['de', 'it'],
  'controlChoices.silo': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pt-BR', 'tr'],
  'controlChoices.start': ['de', 'nl', 'pl'],
  'controlChoices.tunnel': ['de', 'fr', 'it', 'nl'],
  'controlChoices.unison': ['id', 'tr'],
  'controlChoices.broadcast': ['it'],
  'controlChoices.classA': ['de'],
  'controlChoices.clipper': ['de', 'it', 'nl', 'pt-BR'],
  'controlChoices.compressor': ['nl', 'pt-BR'],
  'controlChoices.evenHarmonics': ['nl'],
  'controlChoices.filters': ['nl'],
  'controlChoices.inverse': ['fr'],
  'controlChoices.openSound': ['nl'],
  'controlChoices.shelf': ['es', 'id', 'it', 'nl', 'pt-BR', 'vi'],
  'controlChoices.airBody': ['id'],
  'controlChoices.airTop': ['id'],
  'controlChoices.bias': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.bipolar': ['de', 'es', 'id', 'pt-BR'],
  'controlChoices.convolutionX': ['fr'],
  'controlChoices.convolutionY': ['fr'],
  'controlChoices.line': ['de', 'id', 'vi'],
  'controlChoices.mix': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.unipolar': ['de', 'es', 'id', 'pt-BR'],
  'controlChoices.cluster': ['de', 'nl'],
  'controlChoices.diffusion': ['de', 'fr'],
  'controlChoices.dip': ['nl'],
  'controlChoices.fade': ['nl', 'pt-BR'],
  'controlChoices.loFi': ['de'],
  'controlChoices.machine': ['fr', 'nl'],
  'controlChoices.serial': ['id'],
  'controlChoices.cone': ['pt-BR'],
  'controlChoices.dropD': [
    'ar',
    'de',
    'es',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.metal': ['de', 'es', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlChoices.octave': ['fr'],
  'controlChoices.openD': [
    'ar',
    'de',
    'es',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.openG': [
    'ar',
    'de',
    'es',
    'id',
    'it',
    'nl',
    'pl',
    'pt-BR',
    'ru',
    'tr',
    'uk',
    'vi',
    'zh-CN',
  ],
  'controlChoices.pedal': ['de', 'es', 'id', 'pt-BR', 'tr', 'vi'],
  'controlChoices.treble': ['id'],
  'controlChoices.wah': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  // ── Wavelyne Pitch Delay, Lo-Fi and Stutter (TASK-646, 647, 652) ───────
  //
  // *Gate*, *Duck* and *Morph* are the studio's jargon these panels keep (as `gate`, `duck` and
  // `filterMorph`), the X and Y a pad's axes; *Codec* the technical word these languages take
  // whole; German keeps *Splice*, *Drift*, *Crush*, *Ambience*, *Glue* and *Shuffle* as its
  // producers say them; French's *Octave* and *Surface*, Dutch's *Effect* and the Dutch and
  // Brazilian Portuguese *Compressor* are their own words (as `suggest.compressor` says).
  'controlLabels.splice': ['de'],
  'controlLabels.gateDuck': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.morphX': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.morphY': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.driftStereo': ['de'],
  'controlLabels.crush': ['de'],
  'controlLabels.ambience': ['de'],
  'controlLabels.codec': ['de', 'fr', 'id', 'it', 'nl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.glue': ['de'],
  'controlLabels.shuffleMin': ['de'],
  'controlLabels.shuffleMax': ['de'],
  'controlLabels.octave': ['fr'],
  'controlLabels.surface': ['fr'],
  'controlLabels.effect1': ['nl'],
  'controlLabels.effect2': ['nl'],
  'controlLabels.compressor': ['nl', 'pt-BR'],
  // ── Wavelyne Program EQ, Channel Strip and Utility (TASK-628, 629, 633) ─
  //
  // *Variation* is the German and the French word; *Expander* and *Gate* the jargon these panels
  // keep (as `gate`); *Console* the French, Italian and Brazilian Portuguese word for a mixing
  // desk; and Dutch takes *Dip* whole.
  'controlLabels.variation': ['de', 'fr'],
  'controlLabels.expanderGate': ['de', 'id', 'it', 'tr', 'vi'],
  'controlLabels.console': ['fr', 'it', 'pt-BR'],
  'controlLabels.dip': ['nl'],
  // ── Wavelyne Saturator, Drive and Tube Saturator (TASK-641) ─────────────
  //
  // The Saturator's bands, LFOs, followers and modulation slots say what the plain controls say
  // above, in the same languages, with their number: *Band* is the German, Dutch, Indonesian and
  // Turkish word (as `band1Gain`) and *Drive*, *Mix*, *Solo*, *Feedback*, *Presence* and *Tilt*
  // the jargon these panels keep (as `drive`, `feedback`, `presence`, `tilt`); German and Dutch
  // keep *Mute*; *Bass* and *Balance* as `bass` and `balance`; Indonesian takes *Treble*, *Mid*,
  // *Level*, *Air Top* and *Air Body* whole (as `treble`, `mid`, `level`); an LFO's *Offset* and
  // *Balance* as `offset` and `balance`; Italian keeps the envelope *Follower*'s *Attack*,
  // *Release* and *Gain* as its studios say them; *Source*, *Circuit* and *Convolution* are
  // French words (as `finalcheck.report.source`), and *Controller* the German and Italian studio
  // word for a MIDI controller (as `retro.footswitchLearned`).
  'controlLabels.band1Drive': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band1Mix': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band1Solo': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band1Mute': ['de', 'nl'],
  'controlLabels.band1Feedback': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band1Bass': ['de', 'id'],
  'controlLabels.band1Presence': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band1Balance': ['de'],
  'controlLabels.band1Tilt': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band2Drive': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band2Mix': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band2Solo': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band2Mute': ['de', 'nl'],
  'controlLabels.band2Feedback': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band2Bass': ['de', 'id'],
  'controlLabels.band2Presence': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band2Balance': ['de'],
  'controlLabels.band2Tilt': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band3Drive': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band3Mix': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band3Solo': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band3Mute': ['de', 'nl'],
  'controlLabels.band3Feedback': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band3Bass': ['de', 'id'],
  'controlLabels.band3Presence': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band3Balance': ['de'],
  'controlLabels.band3Tilt': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band4Drive': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band4Mix': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band4Solo': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band4Mute': ['de', 'nl'],
  'controlLabels.band4Feedback': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band4Bass': ['de', 'id'],
  'controlLabels.band4Presence': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band4Balance': ['de'],
  'controlLabels.band4Tilt': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band5Drive': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band5Mix': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band5Solo': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band5Mute': ['de', 'nl'],
  'controlLabels.band5Feedback': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band5Bass': ['de', 'id'],
  'controlLabels.band5Presence': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band5Balance': ['de'],
  'controlLabels.band5Tilt': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band6Drive': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band6Mix': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band6Solo': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band6Mute': ['de', 'nl'],
  'controlLabels.band6Feedback': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band6Bass': ['de', 'id'],
  'controlLabels.band6Presence': ['de', 'id', 'nl', 'tr'],
  'controlLabels.band6Balance': ['de'],
  'controlLabels.band6Tilt': ['de', 'id', 'nl', 'tr'],
  'controlLabels.lFO1Balance': ['de', 'es', 'fr'],
  'controlLabels.lFO2Balance': ['de', 'es', 'fr'],
  'controlLabels.lFO3Balance': ['de', 'es', 'fr'],
  'controlLabels.lFO4Balance': ['de', 'es', 'fr'],
  'controlLabels.mIDI1Controller': ['de', 'it'],
  'controlLabels.mIDI2Controller': ['de', 'it'],
  'controlLabels.convolution': ['fr'],
  'controlLabels.convolutionX': ['fr'],
  'controlLabels.convolutionY': ['fr'],
  'controlLabels.mIDI1Source': ['fr'],
  'controlLabels.mIDI2Source': ['fr'],
  'controlLabels.mod17Source': ['fr'],
  'controlLabels.mod18Source': ['fr'],
  'controlLabels.mod19Source': ['fr'],
  'controlLabels.mod20Source': ['fr'],
  'controlLabels.mod21Source': ['fr'],
  'controlLabels.mod22Source': ['fr'],
  'controlLabels.mod23Source': ['fr'],
  'controlLabels.mod24Source': ['fr'],
  'controlLabels.mod25Source': ['fr'],
  'controlLabels.mod26Source': ['fr'],
  'controlLabels.mod27Source': ['fr'],
  'controlLabels.mod28Source': ['fr'],
  'controlLabels.mod29Source': ['fr'],
  'controlLabels.mod30Source': ['fr'],
  'controlLabels.mod31Source': ['fr'],
  'controlLabels.mod32Source': ['fr'],
  'controlLabels.mod33Source': ['fr'],
  'controlLabels.mod34Source': ['fr'],
  'controlLabels.mod35Source': ['fr'],
  'controlLabels.mod36Source': ['fr'],
  'controlLabels.mod37Source': ['fr'],
  'controlLabels.mod38Source': ['fr'],
  'controlLabels.mod39Source': ['fr'],
  'controlLabels.mod40Source': ['fr'],
  'controlLabels.mod41Source': ['fr'],
  'controlLabels.mod42Source': ['fr'],
  'controlLabels.mod43Source': ['fr'],
  'controlLabels.mod44Source': ['fr'],
  'controlLabels.mod45Source': ['fr'],
  'controlLabels.mod46Source': ['fr'],
  'controlLabels.mod47Source': ['fr'],
  'controlLabels.mod48Source': ['fr'],
  'controlLabels.mod49Source': ['fr'],
  'controlLabels.mod50Source': ['fr'],
  'controlLabels.circuit': ['fr'],
  'controlLabels.airBody': ['id'],
  'controlLabels.airTop': ['id'],
  'controlLabels.band1Mid': ['id'],
  'controlLabels.band1Treble': ['id'],
  'controlLabels.band2Mid': ['id'],
  'controlLabels.band2Treble': ['id'],
  'controlLabels.band3Mid': ['id'],
  'controlLabels.band3Treble': ['id'],
  'controlLabels.band4Level': ['id'],
  'controlLabels.band4Mid': ['id'],
  'controlLabels.band4Treble': ['id'],
  'controlLabels.band5Level': ['id'],
  'controlLabels.band5Mid': ['id'],
  'controlLabels.band5Treble': ['id'],
  'controlLabels.band6Level': ['id'],
  'controlLabels.band6Mid': ['id'],
  'controlLabels.band6Treble': ['id'],
  'controlLabels.lFO1Offset': ['id', 'it'],
  'controlLabels.lFO2Offset': ['id', 'it'],
  'controlLabels.lFO3Offset': ['id', 'it'],
  'controlLabels.lFO4Offset': ['id', 'it'],
  'controlLabels.follower1Attack': ['it'],
  'controlLabels.follower1Release': ['it'],
  'controlLabels.follower1Gain': ['it'],
  'controlLabels.follower2Attack': ['it'],
  'controlLabels.follower2Release': ['it'],
  'controlLabels.follower2Gain': ['it'],
  // ── Boost and Limiter (the amp suite's words, TASK-648; first used by the saturators) ──
  //
  // *Limiter* and *Boost* are the studio's jargon these panels keep, as `limiter` names the
  // device class in these languages and a pedal's *Boost* is printed on it.
  'controlLabels.limiter': ['de', 'id', 'it', 'nl', 'pl', 'tr', 'vi'],
  'controlLabels.boost': ['es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  // ── Wavelyne Tape Echo and Wavelyne Delay (TASK-642) ───────────────────
  //
  // *Groove* is the studio's word for a rhythm's feel in these languages; German keeps *Lo-Fi*
  // as its producers say it; and filters 3 to 6 say what filters 1 and 2 say above (`filter1Cutoff`,
  // `filter1Stereo`): *Filter*, *Cutoff* and *Stereo* the German and Indonesian words.
  'controlLabels.groove': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.loFi': ['de'],
  'controlLabels.filter3Cutoff': ['de', 'id'],
  'controlLabels.filter4Cutoff': ['de', 'id'],
  'controlLabels.filter5Cutoff': ['de', 'id'],
  'controlLabels.filter6Cutoff': ['de', 'id'],
  'controlLabels.filter3Stereo': ['de', 'id'],
  'controlLabels.filter4Stereo': ['de', 'id'],
  'controlLabels.filter5Stereo': ['de', 'id'],
  'controlLabels.filter6Stereo': ['de', 'id'],
  // ── The amp line and Wavelyne Doubler's Voices mode (TASK-648) ─────────
  //
  // A pedalboard's names as the pedals print them: *Wah* and *Fuzz* are the effects' own names in
  // these languages, *Noise Gate* the German and Indonesian studio words (as `gate`), *Doubler* and
  // *Tuner* the words these studios keep; *EQ* and a band's frequency are an abbreviation and a
  // number with its unit (Hindi, Japanese and Korean write `kHz` as English does, the decimal mark
  // their own); *Ripple* is the Italian and Brazilian Portuguese electronics word; and Turkish
  // keeps a shelf's *Low Shelf* and *High Shelf* with its *Gain* (as `lowShelf`).
  'controlLabels.noiseGate': ['de', 'id'],
  'controlLabels.wah': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.fuzz': ['de', 'es', 'fr', 'id', 'it', 'nl', 'pl', 'pt-BR', 'tr', 'vi'],
  'controlLabels.doubler': ['de', 'id', 'it', 'nl', 'tr', 'vi'],
  'controlLabels.eQ100Hz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
  ],
  'controlLabels.eQ200Hz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
  ],
  'controlLabels.eQ400Hz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
  ],
  'controlLabels.eQ800Hz': [
    'de',
    'es',
    'fr',
    'hi',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt-BR',
    'tr',
    'vi',
  ],
  'controlLabels.eQ16KHz': ['hi', 'ja', 'ko'],
  'controlLabels.eQ32KHz': ['hi', 'ja', 'ko'],
  'controlLabels.eQ64KHz': ['hi', 'ja', 'ko'],
  'controlLabels.tuner': ['id', 'pl'],
  'controlLabels.ripple': ['it', 'pt-BR'],
  'controlLabels.lowShelfGain': ['tr'],
  'controlLabels.highShelfGain': ['tr'],
};

/**
 * ⛔ **Every device choice's key**, as English holds them — the roster's, by
 * `the_english_catalog_names_every_choice_in_the_roster` (`wavelyne-app`). ⚠ An empty list when
 * English has no `controlChoices` at all, which `every device choice, in every language` fails
 * loudly rather than this file failing to load.
 */
const CHOICE_KEYS: readonly string[] = Object.keys(
  (
    JSON.parse(readFileSync(join(LOCALES_DIR, 'en.json'), 'utf8')) as {
      controlChoices?: Record<string, string>;
    }
  ).controlChoices ?? {},
);

/**
 * Templated key groups — `` t(`theme.${choice}`) `` — that are built at runtime
 * and are therefore invisible to any "is this key used?" scan.
 *
 * ⛔ A templated group that is not registered here renders a missing string as
 * its own key, in silence. Each entry names the prefix **and every suffix that
 * can actually be asked for**, so the test can prove each one resolves — which
 * a prefix on its own cannot.
 */
const TEMPLATED_GROUPS: Readonly<Record<string, readonly string[]>> = {
  // ⛔ TASK-679H, the Chains shelf: a chain's group, and a vocal chain's words.
  'chains.group': ['guitars', 'rap', 'singing', 'backing', 'spoken', 'effects'],
  'chains.role': [
    'rapLead',
    'adLib',
    'rapDouble',
    'rapHook',
    'melodicRap',
    'popLead',
    'rnbLead',
    'rockLead',
    'soulLead',
    'countryLead',
    'balladLead',
    'jazzLead',
    'folkLead',
    'gospelLead',
    'edmLead',
    'indieLead',
    'breathyLead',
    'beltLead',
    'falsettoLead',
    'backingDouble',
    'harmony',
    'stack',
    'padVoices',
    'gangVocals',
    'adLibStack',
    'podcast',
    'voiceOver',
    'audiobook',
    'telephone',
    'radio',
    'megaphone',
    'wideVoice',
    'whisper',
    'tapeVoice',
    'dreamVoice',
    'slapVoice',
    'throwVoice',
    'darkVoice',
  ],
  'chains.flavour': [
    'clean',
    'hard',
    'trap',
    'boomBap',
    'drill',
    'dark',
    'bright',
    'smooth',
    'aggressive',
    'oldSchool',
    'loFi',
    'intimate',
    'echo',
    'wide',
    'telephone',
    'hype',
    'background',
    'tight',
    'big',
    'melodic',
    'airy',
    'modern',
    'silky',
    'neoSoul',
    'ballad',
    'classic',
    'gritty',
    'arena',
    'warm',
    'plate',
    'hall',
    'natural',
    'power',
    'controlled',
    'soft',
    'dry',
    'punk',
    'vintage',
    'blend',
    'choir',
    'oohs',
    'shout',
    'whisper',
    'deep',
    'guest',
    'broadcast',
    'documentary',
    'trailer',
    'am',
    'loud',
    'doubled',
    'close',
    'washed',
    'rockabilly',
    'quarter',
    'low',
  ],
  // ⛔ TASK-679C, the look samples (`devices/look/`): a picture's bands, and a look face's
  // sections, their clusters and its runs of alike units (`layouts.ts`).
  'look.band': ['low', 'mid', 'high'],
  'look.sections': [
    'space',
    'early',
    'colour',
    'dynamics',
    'echoes',
    'filters',
    'eq',
    'output',
    'lines',
    'character',
    'taps',
    'chop',
    'modulation',
    // ⛔ TASK-992, the look worked out from a device's own controls (`auto.ts`).
    'controls',
    'more',
    'units',
    // ⛔ TASK-991, the looks written by hand for the large devices (`layouts.ts`).
    'amp',
    'pedals',
    'subs',
    'drive',
    'effects',
    'cabinet',
    'mics',
    'tone',
    'graphic',
    'compressor',
    'gate',
    'tape',
    'voices',
    'bands',
    'volume',
    'filter',
    'pitch',
    'pan',
    'envelopes',
    'pattern',
  ],
  'look.clusters': [
    'decay',
    'density',
    'lowEnd',
    'stereo',
    'balance',
    'walls',
    'character',
    'movement',
    'grit',
    'duck',
    'squeeze',
    'gate',
    'tailShape',
    'gap',
    'inputEchoes',
    'outputEchoes',
    'cuts',
    'sweep',
    'post',
    'trim',
    'image',
    'bypass',
    'link',
    'lineTwo',
    'timing',
    'feedback',
    'filterPath',
    'pitch',
    'pattern',
    'tapTone',
    'chop',
    'controls',
    'tremolo',
    'micOne',
    'response',
    'power',
    'tuner',
    'compressor',
    'wah',
    'octave',
    'boost',
    'drive',
    'fuzz',
    'graphic',
    'chorus',
    'doubler',
    'delay',
    'reverb',
    'cabinet',
    'output',
    'room',
    'tone',
    'low',
    'mid',
    'high',
    'routing',
    'sidechain',
    'console',
    'machine',
    'wobble',
    'direct',
    'harmonics',
    'quality',
    'split',
    'convolution',
    'filter',
    'air',
    'envelope',
    'envelopeTwo',
    'subOne',
    'subTwo',
    'rain',
    'wind',
    'thunder',
    'depth',
    'phase',
  ],
  'look.pages': [
    'decayBand',
    'postBand',
    'filter',
    'lfo',
    'envelope',
    'follower',
    'midi',
    'macro',
    'slot',
    'band',
    'voice',
    'mic',
    'chain',
    'sub',
    'dynamics',
    'unit',
    'pad',
  ],
  // ⛔ TASK-638: Settings ▸ Appearance's switch for each of the performance
  // meter's three figures, and its line (`AppearanceSection.tsx`).
  // ⛔ TASK-1343: Settings ▸ Accessibility's palettes and contrast choices (`AccessibilitySection.tsx`).
  'settings.colorVisions': ['none', 'red-green', 'blue-yellow', 'mono'],
  'settings.contrasts': ['system', 'normal', 'high'],
  'settings.perfFigures': [
    'audio',
    'audioDescription',
    'cpu',
    'cpuDescription',
    'ram',
    'ramDescription',
  ],
  // ⛔ **The drum machine's face** — TASK-380 (`DrumMachineFace.tsx`): a kit
  // sound by its id (the four kits share these 27), a pad knob, a filter type,
  // a one-shots group.
  'score:drums.sound': [
    'kick',
    'kick2',
    'snare',
    'snare2',
    'rim',
    'clap',
    'hat_closed',
    'hat_pedal',
    'hat_open',
    'tom_low',
    'tom_mid',
    'tom_high',
    'crash',
    'ride',
    'ride_bell',
    'tambourine',
    'cowbell',
    'bongo',
    'conga',
    'timbale',
    'claves',
    'woodblock',
    'triangle',
    'shaker',
    'riser',
    'impact',
    'reverse',
  ],
  'score:drums.pad.knob': [
    'tune',
    'pitchAmount',
    'pitchDecay',
    'attackMs',
    'holdMs',
    'decayMs',
    'sustain',
    'releaseMs',
    'pan',
    'cutoff',
    'resonance',
    'envAmount',
    'envDecay',
  ],
  'score:drums.pad.filters': ['off', 'lowPass', 'highPass', 'bandPass'],
  // ⛔ **The Drum Map** — TASK-380B (`DrumMapPanel.tsx`): a note's General MIDI
  // name (27–87, Handscore's table), what a row plays — a kit piece, or not
  // on the kit, or the bassline's.
  'score:drums.map.gm': Array.from({ length: 61 }, (_, at) => String(27 + at)),
  'score:drums.map.piece': [
    'kick',
    'snare',
    'crossStick',
    'rimshot',
    'hatClosed',
    'hatOpen',
    'hatPedal',
    'tom1',
    'tom2',
    'tom3',
    'tom4',
    'crashLeft',
    'crashRight',
    'ride',
    'rideBell',
    'china',
    'splash',
    'cowbell',
  ],
  'score:drums.map.target': ['notOnKit', 'bassline'],
  // ⛔ **The pad controller's layouts** — TASK-380C (`PadController.tsx`).
  'score:pads.layouts': ['default', 'performance'],
  'score:drums.oneShots.groups': [
    'kicks',
    'snares',
    'hats',
    'toms',
    'cymbals',
    'percussion',
    'effects',
  ],
  // ⛔⛔ **WHY A ROOM CODE COULD NOT BE MADE** — TASK-101. `RoomPanel` draws
  // `t(problem)` where `problem` is whichever key `state/room.ts` set, so a
  // fourth failure added there and not translated would put the literal string
  // `room.problem.whatever` on screen in the middle of the panel.
  // ⚠ The three here are every arm of that function that sets one.
  // ⚠ The four here are every arm of `PeerProblem`, which `state/room.ts`
  // re-exports as `RoomProblem`. ⛔ `badSdp` is TASK-102's: a *joiner* can be
  // handed a code that is well formed and carries something that is not an
  // offer, which is a failure the host's half could not have.
  'room.problem': ['gathering', 'noOffer', 'noWebrtc', 'badSdp', 'projectFailed'],
  // ⛔⛔ **WHY A MICROPHONE DID NOT OPEN** — TASK-109, FR-C06. `Voice.tsx` draws
  // `` t(`room.voiceProblem.${problem}`) `` where `problem` is whichever arm of
  // `VoiceProblem` `problemFor` returned. ⚠ Every one of the six is here, and a
  // seventh added there without a translation would put the literal key on
  // screen at the moment a producer most needs a sentence.
  //
  // ⛔ `unavailable` is the one that matters most: it means the INSTALLED build
  // cannot reach `navigator.mediaDevices` at all — the packaging, not the
  // machine — and telling somebody "no microphone" there would send them to buy
  // hardware they already own.
  'room.voiceProblem': ['refused', 'noDevice', 'inUse', 'unsupported', 'unavailable', 'unknown'],
  // ⛔ **The camera and the screen name their own device.** They used to render
  // the microphone's sentences — "no microphone" for a camera that would not
  // open — because every slot read `room.voiceProblem`. ⚠ Same six arms of
  // `VoiceProblem`, drawn per slot in `Voice.tsx`.
  'room.cameraProblem': ['refused', 'noDevice', 'inUse', 'unsupported', 'unavailable', 'unknown'],
  'room.screenProblem': ['refused', 'noDevice', 'inUse', 'unsupported', 'unavailable', 'unknown'],
  // ⛔⛔ **WHAT WAVELYNE'S OWN PERMISSION HANDLER DID** — TASK-109A. ⚠ Only the two
  // states that are BUGS are drawn: `unasked`, `allowed` and `denied` are
  // ordinary and need no sentence, and a message beside every normal session
  // would train a producer to stop reading this line.
  'room.consent': ['handlerNeverRan', 'runtimeTooOld'],
  // ⛔⛔ **WHAT THIS WEBVIEW CANNOT DO AT ALL** — PRE-9.5-PROBE. `Voice.tsx`
  // draws `` t(`room.mediaGap.${gap}`) `` above every control, because a camera
  // button over a build with no `mediaDevices` is a button that can only fail.
  // ⚠ The three arms are every member of `MediaGap`, and the order they are
  // decided in matters: the fact that EXPLAINS the others wins.
  'room.mediaGap': ['insecureContext', 'noMediaDevices', 'noWebrtc'],
  // ⛔⛔ **WHY A CONNECTION DID NOT FORM** — TASK-104, FR-C09. `RoomPanel` draws
  // `` t(`room.cause.${diagnosis.cause}`) `` where the cause crosses the pipe
  // from `wavelyne_link::diagnose::Cause`. ▶ A seventh cause added in Rust would
  // otherwise render as `room.cause.whatever` in the middle of the panel, and
  // nothing on this side would notice — the same trap `audio.reasons` carries.
  // ⚠ The nine are Rust's six plus the three this side can decide alone.
  'room.cause': [
    'connected',
    'noNetwork',
    'noStun',
    'symmetricNat',
    'unreachable',
    'relaying',
    'gathering',
    'noWebrtc',
    'unknown',
  ],
  // ⛔⛔ **WHICH PART OF A CLIP CONVERSION IS RUNNING** — TASK-099A. `ConvertBar`
  // builds `` t(`convert.${step}`) `` from `Step`, which is a Rust enum crossing
  // the seam: a fifth step added in `clipconvert.rs` would render as
  // `convert.polishing` in the middle of the arrangement, and nothing on this
  // side would notice. ⚠ The six here are `Step::ALL` — the last two a clip's
  // rendition (TASK-412's pitch move, TASK-413's stretch).
  convert: ['reading', 'hearing', 'rendering', 'writing', 'shifting', 'stretching'],
  // ⛔ **Settings ▸ Audio's three rungs** — TASK-097B. `AudioSection` builds
  // `` t(`audio.modes.${mode}`) `` from a tuple of three, so a missing member is
  // a picker option reading `audio.modes.exclusive` in the middle of Settings.
  'audio.modes': ['lowLatencyShared', 'exclusive', 'shared'],
  // ⛔ **And what was GRANTED**, which is not always what was asked: the panel
  // renders `` t(`audio.granted.${granted.mode}`) `` from whatever the engine
  // answered, so all three have to exist.
  'audio.granted': ['lowLatencyShared', 'exclusive', 'shared'],
  // ⛔⛔ **AND WHY** — `ModeReason`'s five variants. ⚠ This is the group most
  // likely to rot: a sixth reason added in `device.rs` would render as
  // `audio.reasons.somethingNew` under the picker, and nothing else would
  // notice. The gate is what makes adding a reason also mean writing it in
  // eighteen languages.
  'audio.reasons': [
    'lowLatencyOffered',
    'lowLatencyOpened',
    'lowLatencyTooSlow',
    'lowLatencyUnknown',
    // ⛔ **The sixth, added the same day the gate was** — TASK-097B. Wavelyne can
    // decide the low-latency rung and cannot open it, and saying so is the whole
    // reason `negotiate` is separate from `offered`.
    'lowLatencyNotBuilt',
    'exclusiveAsked',
    // ⛔ **The seventh.** Asking for exclusive is decided and cannot be opened
    // either — the twin of `lowLatencyNotBuilt`, and it was missing.
    'exclusiveNotBuilt',
    'shared',
  ],
  // ⛔ **What a bounce writes** — TASK-097A. `ExportSection` builds
  // `` t(`export.write.${what}`) `` from a tuple of three, so a missing member
  // is a checkbox labelled `export.write.stems` in the middle of Settings.
  //
  // ⚠ **All three listed**, and `midi` is the one worth naming: it is the
  // member a reader skims past, and it is also in `PRESERVED` — so without
  // this entry it would be unchecked from both directions at once.
  'export.write': ['master', 'stems', 'midi'],
  // ⛔⛔ **THE SAMPLE PACK BADGE** — TASK-106C. `Browser` builds
  // `` t(`folders.pack.${verdict}`) `` from a verdict the BACKEND computed, so a
  // missing member is the literal string `folders.pack.differs` sitting beside a
  // folder name.
  //
  // ⚠ **All four, and `probably` is the one worth naming**: it is the state a
  // reader skims past as "not a real answer", and it is the one a producer sees
  // first — the byte-for-byte pass has not finished yet.
  'folders.pack': ['same', 'probably', 'differs', 'alone'],
  // ⛔ **Every stock device's control label** — `DevicePanel` builds
  // `` t(`controlLabels.${param.labelKey}`) `` from a key the BACKEND computed,
  // so a typo here is a panel reading `controlLabels.lowMidRatioUp` in the
  // middle of a compressor.
  //
  // ⚠ **Read from English rather than pasted**, which is only safe because
  // `wavelyne-app`'s `the_english_catalog_names_every_control_in_the_roster`
  // holds English to the registry itself. Those two gates together mean the
  // chain runs registry → English → the other seventeen with nothing able to
  // drift in between; either one alone would be vacuous.
  controlLabels: Object.keys(
    (
      JSON.parse(readFileSync(join(LOCALES_DIR, 'en.json'), 'utf8')) as {
        controlLabels: Record<string, string>;
      }
    ).controlLabels,
  ),
  // ⛔⛔ **Every stock device's choices** — `choices.ts` builds
  // `` t(`controlChoices.${key}`) `` from `PanelParam.choiceKeys`, which the BACKEND computed
  // (`ParamSpec::choice_key`). ⚠ Read from English for the labels' reason: `wavelyne-app`'s
  // `the_english_catalog_names_every_choice_in_the_roster` holds English to the registry, and
  // `every device choice, in every language` below holds the other seventeen to English.
  controlChoices: CHOICE_KEYS,
  // `TransportBar` builds `transport.state.<state>` from what the ENGINE
  // published, not from what was clicked. ⛔ All four are listed because
  // `countingIn` is the one that matters most and the easiest to leave out: it
  // is a state of its own, and during it the metronome clicks while the
  // recorder does not write. A missing member would render the key itself in
  // the one readout that says whether a take is being captured.
  'transport.state': ['stopped', 'playing', 'recording', 'countingIn'],
  // `ThemeToggle` and Settings → Appearance build `theme.<choice>` from the
  // current choice. ⚠ `system` joined the group at TASK-019: it has a name of
  // its own now, because "Theme" told the user nothing about what pressing the
  // button would do next.
  theme: ['dark', 'light', 'system'],
  // Settings → Shortcuts builds `shortcuts.<id>` for every row in the registry.
  // ⛔ Every id, and it is **read from the registry** rather than listed here
  // — see the `shortcuts:` entry below for why.
  // The mixer's *Add track* picker builds `mixer.kind.<kind>` from the three
  // kinds a producer can create. ⛔ All three listed: a missing one renders as
  // its own key inside the picker that decides what a new track IS.
  'mixer.kind': ['audio', 'midi', 'group'],
  // ⛔ The piano roll's three pickers — TASK-055. All members listed, for the
  // reason the others are: a prefix cannot prove each member resolves, and a
  // missing one renders as its own key inside a control a producer is reading
  // to decide what a gesture will do.
  // ⛔ **The Editor region's two tabs** — TASK-071A. Both members, for the
  // reason every other group lists all of its: a prefix cannot prove each one
  // resolves, and a missing one renders as its own key on the tab a producer is
  // pressing.
  'editor.tabs': ['clip', 'rack'],
  // ⛔⛔ **THE SOUND RACK'S VOCABULARY** — TASK-195 § 4. `MacroRow` builds
  // `` t(`editor.sound.${word}`) `` from its own `MACROS` table.
  //
  // ⚠ **A group of its own, deliberately separate from `controlLabels`.** These
  // are `Freally MIDI Master`'s plain-language words for the rack — `reverb`
  // reads *Room* and `drive` reads *Heat* — and renaming `controlLabels.reverb`
  // to match would have renamed the Reverb control on all twenty-eight effect
  // devices too. ⛔ All six listed, for the reason every group here lists all of
  // its: a missing one renders as its own key on a knob above the keyboard.
  'editor.sound': ['reverb', 'delay', 'drive', 'gain', 'pan', 'pitchMod'],
  // ⛔ **The device rack's group headings.** `DeviceRack` builds
  // `` t(`devices.groups.${card.domain}`) `` from the domain the BACKEND
  // computed, which is § 2.4a's own three. ⚠ All three listed, for the reason
  // every group here lists all of its: a missing one renders as its own key as
  // the heading over a producer's effects.
  'devices.groups': ['note', 'instrument', 'audio'],
  'editor.tools': ['select', 'draw', 'erase'],
  // ⛔ TASK-437T: and the roll's own finer snap and its two magnets (`RollToolbar`'s `SNAPS`;
  // the thirty-second and the sixth of a step are the shared table's, said by `snap.*`).
  'editor.snaps': [
    'bar',
    'half',
    'quarter',
    'eighth',
    'sixteenth',
    'triplet',
    'sixthBeat',
    'events',
    'markers',
    'off',
  ],
  // ⛔ TASK-437T: `CcLane` draws `` t(`editor.lfo.waves.${wave}`) `` for each of `LFO_WAVES`.
  'editor.lfo.waves': ['sine', 'triangle', 'square', 'saw'],
  // ⛔ TASK-437T: `NoteProperties` labels each of `NOTE_NUMBERS` `` t(`editor.props.${field}`) ``.
  'editor.props': [
    'start',
    'length',
    'pitch',
    'velocity',
    'release',
    'chance',
    'deviation',
    'pan',
    'fine',
    'modX',
    'modY',
    'colour',
  ],
  // ⛔⛔ **WHAT IS DRAWN BEHIND THE NOTES** — B5-1. `Editor.tsx` draws
  // `` t(`editor.ghostModes.${mode}`) `` for each of `GHOST_MODES`. ⚠ The two
  // here are that whole array; a third mode added there without a translation
  // would put the literal key into the toolbar's own picker.
  'editor.ghostModes': ['none', 'rack'],
  // ⛔⛔ **THE CHORD STAMP'S SHAPES** — B5-5. `Editor.tsx` draws
  // `` t(`editor.chords.${shape.key}`) `` for each of `CHORDS`. ⚠ The eight here
  // are that whole array; a ninth added there without a translation would put
  // the literal key into the picker.
  'editor.chords': ['major', 'minor', 'dim', 'aug', 'sus4', 'seventh', 'minorSeventh', 'octave'],
  // ⚠ **`editor.kinds` is not here any more, and that is not a gap.** The scale
  // names are no longer a template: `Editor.tsx` and the session card both look
  // them up through `SCALE_KEYS` in `lib/notes.ts`, so the table IS the list.
  // ▶ `every scale kind's name resolves` below checks that table directly.
  // ⛔ **The note transforms** — TASK-056. Every one of the seven, including
  // the two the toolbar reaches and the keyboard cannot.
  'editor.transforms': [
    'quantize',
    'humanize',
    'legato',
    'reverse',
    'toScale',
    'invert',
    'stretch',
  ],
  // ⛔ **The automation lane's three pickers** — TASK-058. Every member, for
  // the reason the others are: a prefix cannot prove each one resolves.
  'editor.parameters': [
    'volume',
    'pan',
    'mute',
    'eqLowDb',
    'eqMidDb',
    'eqHighDb',
    'room',
    'echo',
    'heat',
    'pitchMod',
    // ⛔ TASK-423: Granular and the strip compressor's lanes.
    'granular',
    'compressorOn',
    'compressorThresholdDb',
    'compressorRatio',
    'compressorAttackMs',
    'compressorReleaseMs',
    'compressorMakeupDb',
    // ⛔ TASK-864: Heat's character's lane.
    'heatCharacter',
    // ⛔ TASK-867: the compressor's source's lane, and Tame's.
    'compressorSource',
    'tame',
  ],
  // ⛔ TASK-865: what the mixer's meters are (`preferences.ts`'s `METER_STYLES`).
  'mixer.meterStyle': ['peak', 'vu', 'both'],
  // ⛔ TASK-866: the mixer's two views (`state/mixerView.ts`'s `MIXER_VIEWS`).
  'mixer.viewStyle': ['simple', 'full'],
  // ⛔ TASK-864: what the strip's Heat is made of (`stripFx.ts`'s `HEAT_CHARACTERS`).
  'mixer.character': ['heat', 'tape', 'tube', 'soft', 'clip'],
  // ⛔ TASK-867: what the strip compressor is compressing (`stripFx.ts`'s
  // `COMPRESSOR_SOURCES`).
  'mixer.compSource': ['general', 'vocal', 'guitar', 'bass', 'synth', 'drums'],
  // ⛔ TASK-868: the headphone correction's two phases (`HeadphonesDialog.tsx`'s `PHASES`).
  'mixer.headphones.phaseStyle': ['zero', 'linear'],
  // ⛔ The strip's knob grid (Freally Flipcopy's, owner 2026-10-06): each knob's
  // name under its cap, `ChannelStrip.tsx`'s `STRIP_FX` and its pan — and
  // Handscore's Granular since TASK-423.
  'mixer.knob': ['low', 'mid', 'high', 'room', 'echo', 'heat', 'pitchMod', 'granular', 'pan'],
  // ⛔ TASK-423: the strip compressor's five, under its row (`COMPRESSOR_FX`).
  'mixer.comp': ['threshold', 'ratio', 'attack', 'release', 'makeup'],
  'editor.autoTools': ['draw', 'pencil', 'line', 'curve'],
  'editor.automationModes': ['read', 'write', 'latch', 'touch', 'off'],
  // The arrangement's snap picker. ⚠ Every member, for the same reason.
  // ⛔ TASK-437S: FL Studio's finer snaps and its snap to events joined the one table.
  snap: [
    'adaptive',
    'bar',
    'half',
    'quarter',
    'eighth',
    'sixteenth',
    'triplet',
    'thirtysecond',
    'sixthStep',
    'events',
    'off',
  ],
  // ⛔ TASK-437S, the clip launcher (`launch/Launcher.tsx`): where a launch
  // lands (Rust's `launch::Quantize::word`), what a track plays now
  // (`Plays::word`), and a slot's state (`state/launch.ts`'s `slotState`, its
  // `idle` drawn with no word).
  'launch.on': ['bar', 'beat', 'off'],
  'launch.state': ['song', 'clip', 'silence'],
  'launch.slot': ['playing', 'queued'],
  // ⛔ TASK-437S's second round: a scene's follow action (Rust's
  // `project::FollowAction`, serde's camelCase words; `state/launch.ts`'s
  // `FOLLOW`), the scene row's dropdown.
  'launch.follow': ['none', 'next', 'previous', 'first', 'any', 'stop'],
  // The arrangement's tool row. ⛔ Paint, erase, mute and slip joined at
  // TASK-437O/437Q.
  tool: ['pointer', 'blade', 'draw', 'paint', 'erase', 'mute', 'slip', 'audition'],
  // ⛔ The arrangement's picker: what kind each entry is (TASK-437O).
  'arrangement.pickerKind': ['rack', 'pattern', 'audio'],
  // ⛔ The arrange menu's track size presets (TASK-437Q).
  'arrangement.arrange.size': ['small', 'medium', 'large'],
  // ⛔ TASK-437S: the picker's type and order dropdowns, and a marker's actions in the ruler's
  // menu — each the whole list the control offers.
  'arrangement.pickerFilters': ['all', 'rack', 'pattern', 'audio'],
  'arrangement.pickerSorts': ['project', 'name', 'length', 'uses'],
  'arrangement.rulerMenu.action': ['none', 'start', 'loop', 'skip', 'pause'],
  // Settings → Recording's count-in picker. ⛔ The list IS the owner's
  // requirement — off, 3–5 seconds, or 1–4 bars — so every member is named.
  countIn: ['off', 'seconds-3', 'seconds-4', 'seconds-5', 'bars-1', 'bars-2', 'bars-3', 'bars-4'],
  // ⛔⛔ **THE LESSONS PANEL** — Phase M5, TASK-401 to TASK-408 (`components/lessons/`,
  // `lessons/feedback.ts`): Handscore's own lesson strings, each group with every member the
  // bridge can send — the fifteen courses (`score/state/lessons.ts`' `COURSES`), the sections
  // and their levels, a Day's step kinds, the hands, the feedback's shapes and its good news, a
  // making step's tools, its findings and the words in them, the diff's section kinds and parts,
  // the passages and the pads' pieces.
  'score:lessons.course': [
    'piano',
    'reading',
    'rhythm',
    'ear',
    'theory',
    'songwriting',
    'lyrics',
    'rap',
    'arrangement',
    'mixing',
    'fingerdrumming',
    'drumkit',
    'guitar',
    'classicalguitar',
    'bass',
  ],
  'score:lessons.section': ['beginner', 'elementary', 'intermediate'],
  'score:lessons.level': ['beginner', 'elementary', 'intermediate'],
  // ⛔ TASK-437H: the course map's legend, one per mark a Day can carry.
  'score:lessons.legendKind': ['passed', 'today', 'review', 'checkpoint', 'ahead'],
  'score:lessons.kind': [
    'read',
    'watch',
    'try',
    'timed',
    'perform',
    'review',
    'break',
    'free',
    'ask',
    'make',
    'chart',
  ],
  'score:lessons.hands': ['both', 'right', 'left'],
  'score:lessons.fb': [
    'crescendo',
    'diminuendo',
    'swell',
    'echo',
    'allNotes',
    'mostNotes',
    'steady',
    'keptGoing',
  ],
  'score:lessons.make.tool': ['song', 'lyrics', 'flow', 'mixer', 'notebook'],
  'score:lessons.found': [
    'bars',
    'chordTones',
    'cliches',
    'comp',
    'dropOut',
    'endsHome',
    'energy',
    'eqBoost',
    'eqCut',
    'fits',
    'form',
    'fours',
    'has',
    'intro',
    'items',
    'lead',
    'lines',
    'lufs',
    'melody',
    'moreParts',
    'multis',
    'muted',
    'noMix',
    'noPrint',
    'noSection',
    'noSong',
    'noTitle',
    'noWords',
    'onFour',
    'pan',
    'parts',
    'peak',
    'peakDb',
    'phrases',
    'pocket',
    'pov',
    'range',
    'rapNotHeard',
    'rhyme',
    'scheme',
    'sections',
    'send',
    'silent',
    'song',
    'stress',
    'syllables',
    'syllablesOff',
    'timer',
    'title',
    'truePeak',
    'words',
  ],
  'score:lessons.word': [
    'aaba',
    'additive',
    'assonance',
    'bass',
    'blues',
    'bridge',
    'centre',
    'chords',
    'consonance',
    'counter',
    'drums',
    'echo',
    'family',
    'first',
    'high',
    'hook',
    'intro',
    'left',
    'low',
    'melody',
    'mid',
    'none',
    'outro',
    'perfect',
    'place-first',
    'place-hook',
    'place-last',
    'pre-chorus',
    'right',
    'room',
    'second',
    'subtractive',
    'third',
    'verse',
    'verse-chorus',
    'verse-chorus-bridge',
    'wide',
  ],
  'score:song.kind': ['intro', 'verse', 'preChorus', 'hook', 'bridge', 'outro'],
  'score:tabs': ['melody', 'chords', 'counter', 'bass'],
  'score:passage': ['arpeggio', 'crossing', 'scale', 'two-five-one'],
  'score:pads.piece': ['kick', 'snare', 'clap', 'closedHat', 'openHat', 'tom', 'cymbal', 'perc'],
  // ⛔⛔ **READ FROM `SHORTCUTS`, NOT RETYPED FROM IT.**
  //
  // ⛔ This was a hand-maintained list, and the comment above it has always
  // claimed *"every id is listed"*. It has been wrong twice. The first time,
  // six `project.*` bindings were missing — found by accident while adding the
  // arrangement's two. The second time it was **eighteen**: `panel.patterns`,
  // `project.sessionCard`, `transport.playPause`, the pencil, the five roll
  // toggles and all nine of TASK-054's gesture bindings.
  //
  // ▶ So `shortcuts.panel.patterns` was absent from all eighteen catalogues,
  // and Settings ▸ Shortcuts drew the literal string `shortcuts.panel.patterns`
  // as that row's action name — in the one table a producer opens *to learn the
  // bindings*, and in the `aria-label` of its rebind button.
  //
  // ⚠ A list that has to be kept in step by hand is a second place that knows
  // the shape. Mapping the registry makes a new binding's missing translation a
  // **failure of this gate on the commit that adds it**, which is the whole
  // point of having the gate.
  shortcuts: SHORTCUTS.map((shortcut) => shortcut.id),
  // ⛔⛔ **The Final check window** — Phase M6 (`components/finalcheck/`,
  // `finalcheck/report.ts`): a check's readings and advice, a speaker, a
  // section's kind and step, a Spec Gate rule, its verdict, a shipped target's
  // name, a report's kind, and an edited rule's number.
  'finalcheck.checks.reading': [
    'bassHarmonics',
    'correlation',
    'monoLoss',
    'lowEndSide',
    'boom',
    'lowMids',
  ],
  'finalcheck.checks.advice': [
    'addBassHarmonics',
    'fixPhase',
    'narrowLowEnd',
    'cutBoom',
    'cutLowMids',
  ],
  'finalcheck.speakers.speaker': ['flat', 'phone', 'car', 'laptop', 'smallSpeaker', 'earbuds'],
  'finalcheck.staircase.kind': [
    'intro',
    'verse',
    'preChorus',
    'chorus',
    'bridge',
    'outro',
    'other',
  ],
  'finalcheck.staircase.steps': ['on', 'over', 'under', 'unmeasured'],
  'finalcheck.rule': [
    'integratedLufs',
    'shortTermMax',
    'momentaryMax',
    'rangeMax',
    'truePeakMax',
    'samplePeakMax',
    'sampleRate',
    'bitDepth',
    'channels',
    'length',
    'leadingSilenceMax',
    'trailingSilenceMax',
    'clippingRunMax',
  ],
  'finalcheck.status': ['pass', 'fail', 'warn', 'notAvailable'],
  'finalcheck.targets': [
    'stream-loud',
    'stream-quiet',
    'ebu-r128',
    'us-broadcast',
    'cd',
    'distributor-wav',
    'custom',
  ],
  'finalcheck.report.save': ['html', 'json', 'pdf'],
  'finalcheck.spec': ['target', 'tolerance', 'max'],
  // ⛔ TASK-467–469 — Wavelyne Storm's eight surfaces (`StormSurface`) and its presets' three
  // kinds, each a word on its face (`StormFace.tsx`).
  'storm.surfaces': [
    'leaf',
    'tinRoof',
    'puddle',
    'window',
    'umbrella',
    'woodDeck',
    'concrete',
    'pond',
  ],
  'storm.kinds': ['rain', 'thunder', 'fullStorm'],
  // ⛔ TASK-448 — Wavelyne Chord Trigger's control-zone keys (`ChordControl`), its editor's three
  // rows of notes, and the scan's switches (`SwitchRole`), each a word on its face.
  'chordTrigger.controls': [
    'voiceLed',
    'rootPosition',
    'first',
    'second',
    'third',
    'latch',
    'letGo',
  ],
  'chordTrigger.rows': ['0', '1', '2'],
  'chordTrigger.switches': ['single', 'next', 'select'],
  // ⛔ TASK-449 — Wavelyne Glide's three lane steps (`LaneStep`), each said on its step.
  'glide.steps': ['slide', 'hold', 'skip'],
  // ⛔ TASK-420 — a suggestion's reasons (`WhyKind`) and the roles a track is
  // heard as (`Role`), each a sentence or a word in `Suggestion.tsx`.
  'suggest.reason': [
    'silent',
    'taste',
    'fine',
    'resonance',
    'rumble',
    'mud',
    'reduction',
    'sibilance',
    'noSibilance',
    'gate',
    'noGap',
    'limit',
    'clip',
    'punch',
    'tame',
    'levelMatch',
    'echo',
    'space',
    'rate',
    'polarity',
    'width',
    'lowEnd',
    'doubleWide',
    'doubleNarrow',
    'duck',
    'noKey',
    'noise',
    'boom',
    'dull',
    'harsh',
  ],
  'suggest.role': [
    'vocal',
    'backing',
    'kick',
    'snare',
    'percussion',
    'drums',
    'bass',
    'lead',
    'keys',
    'pad',
    'effects',
    'other',
  ],
  // ⛔ TASK-481: **Retro Record's refusals** (`retro/state.ts`'s `refusalOf`): the backend sends
  // `retro.<name>`, and the page says `retro.refused.<name>` — every name in `REFUSALS`.
  'retro.refused': [
    'notConsented',
    'nothingHeld',
    'nothingInRange',
    'overwritten',
    'noFolder',
    'notWritten',
    'notLanded',
    'unavailable',
    'noWorker',
    'rateChanged',
    'outOfMemory',
    'rate',
    'notRemembered',
    'hotkeyUnavailable',
    'hotkeyUnreadable',
    'hotkeyTaken',
    'trayUnavailable',
  ],
  // ⛔ **Wavelyne Siren's face** — TASK-461, TASK-463 (`SirenFace.tsx`): a sound's kind beside its
  // name, and the matrix's sources and destinations (`SirenSource`, `SirenDestination`).
  'siren.kinds': ['siren', 'dub', 'raveStab', 'zap', 'spring'],
  'siren.sources': [
    'none',
    'lfo1',
    'lfo2',
    'lfo3',
    'env1',
    'env2',
    'modSeq',
    'velocity',
    'modWheel',
    'pressure',
    'key',
    'random',
  ],
  'siren.destinations': [
    'none',
    'pitch',
    'range',
    'interval',
    'lfo1Rate',
    'lfo2Rate',
    'lfo3Rate',
    'tone',
    'level',
    'spinDown',
    'pitchEnv',
  ],
  // ⛔ TASK-654: Phase M13's faces — a layout's rails, tabs and sections, each named by its key
  // (`flagship/ControlFace.tsx`); a part named by a mode's own choice takes no key.
  m13Faces: [
    'adsr',
    'character',
    'chorusDetail',
    'chorusVoices',
    'detector',
    'drive',
    'echo',
    'echoTone',
    'equalisation',
    'filter1',
    'filter2',
    'filter3',
    'filter4',
    'filterCircuit',
    'filterPlacement',
    'filterShape',
    'filterTone',
    'filters',
    'follower',
    'heads',
    'hiss',
    'lfo',
    'lfoShape',
    'machine',
    'midi',
    'modAmounts',
    'modulation',
    'noise',
    'noiseReduction',
    'randomWalk',
    'rhythm',
    'rhythmSteps',
    'stepSequence',
    'styleEditor',
    'sweep',
    'tapeDetail',
    'tapeMotion',
    'tone',
    'transport',
    'voiceDelays',
    'wowFlutter',
  ],
  // ⛔ TASK-654 — Wavelyne Shaper's face (`devices/shaper/`): each kind's name, each kind's lane
  // names (A, and B where it draws a second curve), the three bands and every band, the quick
  // shapes, and the nine segment shapes.
  'shaperFace.kinds': [
    'volume',
    'pan',
    'width',
    'filter',
    'time',
    'noise',
    'crush',
    'drive',
    'pitch',
    'comb',
    'reverb',
  ],
  'shaperFace.lanes': [
    'volumeA',
    'panA',
    'widthA',
    'filterA',
    'filterB',
    'timeA',
    'noiseA',
    'noiseB',
    'crushA',
    'crushB',
    'driveA',
    'pitchA',
    'combA',
    'combB',
    'reverbA',
    'reverbB',
  ],
  'shaperFace.bands': ['low', 'mid', 'high', 'every'],
  'shaperFace.shapes': [
    'rampUp',
    'rampDown',
    'triangle',
    'square',
    'pump',
    'swell',
    'wave',
    'steps',
    'full',
  ],
  'shaperFace.segments': [
    'curve',
    'sCurve',
    'hold',
    'power',
    'stairs',
    'smoothStairs',
    'pulse',
    'wave',
    'halfSine',
  ],
  // ── For src/i18n/locales.test.ts › TEMPLATED_GROUPS (amp-fixes; merge with fragment amp-fixes.json) ──
  //
  // ⛔⛔ **Why a device control does nothing as its device stands** — `useIdle`
  // (`src/components/devices/idle.ts`) builds `` t(`controlIdle.${param.idleKey}`) `` from a key
  // the BACKEND computed (`StockDevice::idle`, carried as `PanelParam.idleKey`). Every key a
  // device can report: Wavelyne Guitar Amp's (`guitar_amp.rs`), Wavelyne Cabinet's
  // (`cabinet.rs`) and Wavelyne Doubler's (`doubler.rs`), each an `Idle` const there. ⚠ A key
  // missing from a catalogue reads its English (`defaultValue`), never the key itself.
  controlIdle: [
    'pairedCabinetFixed',
    'noCabinet',
    'headsOnly',
    'wahAutoOnly',
    'customCabinetOnly',
    'portedOnly',
    'voicesModeOnly',
    'seededModeOnly',
    'monoNoPan',
  ],
};

/** Flattens a nested catalog to `a.b.c` → value. */
function flatten(value: unknown, prefix = ''): Map<string, string> {
  const out = new Map<string, string>();
  if (typeof value === 'string') {
    out.set(prefix, value);
    return out;
  }
  if (value !== null && typeof value === 'object') {
    for (const [key, child] of Object.entries(value)) {
      const path = prefix === '' ? key : `${prefix}.${key}`;
      for (const [k, v] of flatten(child, path)) out.set(k, v);
    }
  }
  return out;
}

function loadCatalog(code: string, dir = LOCALES_DIR): Map<string, string> {
  const raw = readFileSync(join(dir, `${code}.json`), 'utf8');
  return flatten(JSON.parse(raw));
}

/** Every `{{placeholder}}` in a string, sorted, so order is not part of the check. */
function placeholders(value: string): string[] {
  return [...value.matchAll(/\{\{\s*([\w.-]+)\s*\}\}/g)]
    .map((m) => m[1] ?? '')
    .sort((a, b) => a.localeCompare(b));
}

/**
 * Does this string carry the signature of a UTF-8 catalog that was read back as
 * Latin-1 or cp1252?
 *
 * The shapes that survive that round trip, by code point:
 *   U+FFFD                    the replacement character, left by a lossy decode
 *   U+00C3 + U+0080..U+00BF   where a single accented Latin letter belonged
 *   U+00C2 + U+00A0..U+00BF   where a non-breaking space or a symbol belonged
 *   U+00E2 + U+0080 or U+20AC the lead byte of a curly quote, dash or ellipsis
 *
 * @remarks
 * Written as code-point arithmetic rather than as a regex full of accented
 * characters, on purpose. A literal pattern makes this file's own encoding part
 * of the test — one bad save and the gate is testing for the wrong bytes, in
 * silence — and it is unreadable besides.
 *
 * ⚠ Every pair requires the **second** code point to be in the Latin-1
 * supplement, and that is what keeps real text safe: the accented capitals that
 * open Portuguese and French words are followed by ASCII letters, so they never
 * match.
 */
function hasMojibake(value: string): boolean {
  for (let i = 0; i < value.length; i += 1) {
    const first = value.charCodeAt(i);
    if (first === 0xfffd) return true;

    const second = i + 1 < value.length ? value.charCodeAt(i + 1) : -1;
    if ((first === 0x00c3 || first === 0x00c2) && second >= 0x0080 && second <= 0x00bf) {
      return true;
    }
    if (first === 0x00e2 && (second === 0x0080 || second === 0x20ac)) return true;
  }
  return false;
}

const catalogs = new Map(LOCALE_CODES.map((code) => [code, loadCatalog(code)]));
const english = catalogs.get(DEFAULT_LOCALE);
if (english === undefined) throw new Error(`no ${DEFAULT_LOCALE} catalog`);

/** ⛔ The `score` namespace's eighteen, read the same way — TASK-354. */
const scoreCatalogs = new Map(LOCALE_CODES.map((code) => [code, loadCatalog(code, SCORE_DIR)]));
const scoreEnglish = scoreCatalogs.get(DEFAULT_LOCALE);
if (scoreEnglish === undefined) throw new Error(`no ${DEFAULT_LOCALE} score catalog`);

describe('the shipped locales', () => {
  it('ships exactly 18', () => {
    expect(LOCALES).toHaveLength(18);
  });

  it('has one catalog file per locale and no orphans', () => {
    const onDisk = readdirSync(LOCALES_DIR)
      .filter((f) => f.endsWith('.json'))
      .map((f) => f.replace(/\.json$/, ''))
      .sort((a, b) => a.localeCompare(b));
    const declared = [...LOCALE_CODES].sort((a, b) => a.localeCompare(b));
    expect(onDisk).toEqual(declared);
  });

  it('has one score catalog file per locale and no orphans', () => {
    // ⛔ The same both-directions check for the second namespace: a nineteenth
    // file would be globbed into the bundle by `index.ts` as a "locale" nobody
    // declared, and a missing one renders that language's score views in
    // English. ⚠ The left-out list is the one JSON file there that is not a
    // catalogue, and it is named rather than pattern-matched.
    const onDisk = readdirSync(SCORE_DIR)
      .filter((f) => f.endsWith('.json') && f !== SCORE_NOT_A_CATALOGUE)
      .map((f) => f.replace(/\.json$/, ''))
      .sort((a, b) => a.localeCompare(b));
    const declared = [...LOCALE_CODES].sort((a, b) => a.localeCompare(b));
    expect(onDisk).toEqual(declared);
  });

  it('puts English first in the picker and the other 17 alphabetically', () => {
    // ⛔ Charter rule 6. Asserted here rather than trusted to the array literal.
    expect(PICKER_ORDER[0]?.code).toBe(DEFAULT_LOCALE);
    const rest = PICKER_ORDER.slice(1).map((l) => l.code);
    expect(rest).toEqual([...rest].sort((a, b) => a.localeCompare(b)));
    expect(rest).toHaveLength(17);
    expect(rest).not.toContain(DEFAULT_LOCALE);
  });

  it('gives every locale a native name and a direction', () => {
    for (const locale of LOCALES) {
      expect(locale.nativeName.trim(), locale.code).not.toBe('');
      expect(['ltr', 'rtl'], locale.code).toContain(locale.dir);
    }
  });

  it('marks Arabic as the RTL locale', () => {
    // ⚠ RTL is real. If a second RTL language is added, this is the test that
    // says so out loud rather than letting it be discovered in a screenshot.
    const rtl = LOCALES.filter((l) => l.dir === 'rtl').map((l) => l.code);
    expect(rtl).toEqual(['ar']);
  });
});

/**
 * ⛔⛔ **A COUNTED KEY DOES NOT HAVE THE SAME KEYS IN EVERY LANGUAGE, AND THE
 * PARITY GATE USED TO DEMAND THAT IT DID.**
 *
 * ▶ Russian, Ukrainian and Polish resolve a count through **four** CLDR
 * categories (`one`, `few`, `many`, `other`); Arabic through **six**; Japanese
 * through **one**. A gate asserting every catalogue carries exactly English's
 * keys therefore forbids the only correct shape — so `sessionCard.tracks`
 * shipped as `_one`/`_other`, and **i18next does not fall back to `_other`
 * within the language: it falls through to ENGLISH.** A Russian producer's
 * shared card read *"12 tracks · 48 clips"* for every count but one.
 *
 * ⚠ Verified by running the shipped i18next against these catalogues, not
 * reasoned about — see `resolves every counted key in every language`.
 */
const PLURAL_SUFFIXES = ['zero', 'one', 'two', 'few', 'many', 'other'] as const;

/** The categories a locale actually uses, from the platform's own CLDR data. */
function categoriesFor(code: string): string[] {
  return [...new Intl.PluralRules(code).resolvedOptions().pluralCategories];
}

/** `a.b_many` → `a.b`; anything else unchanged. */
function baseKey(key: string): string {
  for (const suffix of PLURAL_SUFFIXES) {
    if (key.endsWith(`_${suffix}`)) return key.slice(0, -(suffix.length + 1));
  }
  return key;
}

/**
 * ⛔ The counted keys, by base name — anything English carries a plural form of.
 *
 * ⚠ Derived, never listed. A list would be a fourth place to forget a key.
 */
const COUNTED = new Set([...english.keys()].filter((key) => baseKey(key) !== key).map(baseKey));

/**
 * ⛔⛔ **ONE NAMESPACE, AS EVERY GATE BELOW SEES IT** — TASK-354.
 *
 * ▶ The parity block, the counted-key check and the registries all run once per
 * entry here. ⚠ `qualify` is how `src/` and the registries name a key of it:
 * bare for `translation`, which is i18next's default namespace, and `score:…`
 * for the second — i18next's own `nsSeparator` spelling, so a registry entry
 * reads exactly like the `t()` call it excuses.
 */
interface Namespace {
  readonly name: 'translation' | 'score';
  readonly dir: string;
  readonly qualify: (key: string) => string;
  readonly catalogs: ReadonlyMap<string, Map<string, string>>;
  readonly english: Map<string, string>;
  /** Every base key English carries a plural form of. ⚠ Derived, never listed. */
  readonly counted: ReadonlySet<string>;
}

const TRANSLATION: Namespace = {
  name: 'translation',
  dir: LOCALES_DIR,
  qualify: (key) => key,
  catalogs,
  english,
  counted: COUNTED,
};

const SCORE: Namespace = {
  name: 'score',
  dir: SCORE_DIR,
  qualify: (key) => `score:${key}`,
  catalogs: scoreCatalogs,
  english: scoreEnglish,
  counted: new Set([...scoreEnglish.keys()].filter((key) => baseKey(key) !== key).map(baseKey)),
};

const NAMESPACES: readonly Namespace[] = [TRANSLATION, SCORE];

/** `score:a.b` → the score namespace and `a.b`; a bare key is `translation`'s. */
function unqualify(qualified: string): { space: Namespace; key: string } {
  return qualified.startsWith('score:')
    ? { space: SCORE, key: qualified.slice('score:'.length) }
    : { space: TRANSLATION, key: qualified };
}

describe('counted keys resolve, in the language, at every count', () => {
  /**
   * ⛔⛔ **THE GATE THAT WOULD HAVE CAUGHT IT, AND THE ONLY ONE THAT COULD.**
   *
   * ▶ `sessionCard.tracks` shipped with `_one` and `_other` only. Every static
   * check passed: the key existed everywhere, both forms were present, the
   * placeholders matched, nothing was untranslated. ⛔ And a Russian producer's
   * shared card read **"12 tracks · 48 clips"** in English, because i18next
   * resolves a count of 12 in Russian through the `many` category, does **not**
   * fall back to `_other` within the language, and falls through to English
   * instead.
   *
   * ⚠ **So this runs the shipped i18next**, at real counts, in every language.
   * A declared plural form is not a resolved one —
   * [[ronin-declared-number-is-not-a-measurement]] applies to a catalogue
   * exactly as it applies to a gate.
   *
   * ⛔ **`fallbackLng: false` is what makes the answer unambiguous.** Comparing
   * against the English string cannot tell a fallback from a loanword: Dutch
   * really does say *"12 tracks"*. With no fallback, a category the locale does
   * not carry comes back as the key itself.
   */
  const COUNTS = [0, 1, 2, 3, 5, 11, 12, 21, 48, 101, 1_000];

  // ⛔ Both namespaces' counted keys, each asked for the way `src/` asks:
  // `score:tray.unreachable`, not `tray.unreachable` (TASK-354).
  const counted = NAMESPACES.flatMap((space) => [...space.counted].map(space.qualify));

  it('there are counted keys to check', () => {
    // ⚠ Anti-vacuity: if the derivation breaks, this gate must fail rather than
    // sweep an empty list and report success.
    expect(counted.length).toBeGreaterThan(0);
    for (const space of NAMESPACES) {
      expect(space.counted.size, `${space.name} has no counted key`).toBeGreaterThan(0);
    }
  });

  for (const code of LOCALE_CODES) {
    it(`${code} resolves every counted key at every count`, async () => {
      const resources = Object.fromEntries(
        LOCALE_CODES.map((each) => [
          each,
          Object.fromEntries(
            NAMESPACES.map((space) => [
              space.name,
              // ⚠ Typed rather than `any`: a catalogue is a nested tree of
              // strings, and saying so keeps the lint that catches a genuine
              // untyped parse elsewhere.
              JSON.parse(readFileSync(join(space.dir, `${each}.json`), 'utf8')) as Record<
                string,
                unknown
              >,
            ]),
          ),
        ]),
      );
      const i18n = createInstance();
      await i18n.init({
        lng: code,
        fallbackLng: false,
        resources,
        ns: NAMESPACES.map((space) => space.name),
        defaultNS: TRANSLATION.name,
      });

      for (const key of counted) {
        for (const count of COUNTS) {
          const rendered = i18n.t(key, { count });
          expect(rendered, `${code} · ${key} · ${count} did not resolve`).not.toBe(key);
          // ⚠ i18next hands a missing namespaced key back without its prefix.
          expect(rendered, `${code} · ${key} · ${count} did not resolve`).not.toBe(
            unqualify(key).key,
          );
          expect(
            rendered,
            `${code} · ${key} · ${count} left its placeholder unfilled`,
          ).not.toContain('{{count}}');
          expect(rendered.trim(), `${code} · ${key} · ${count} rendered empty`).not.toBe('');
          expect(rendered, `${code} · ${key} · ${count} did not put the number in`).toContain(
            String(count),
          );
        }
      }
    });
  }
});

/**
 * ⛔ **The parity gate, for one namespace.** Run below for `translation` and
 * for `score` — one body, so a rule tightened for one is tightened for both.
 */
function catalogParity(space: Namespace): void {
  // ⚠ Shadows the module's `catalogs` and `english` on purpose: the body below
  // is the one `translation` always ran, word for word, now for either.
  const { catalogs, english } = space;
  // ⚠ **BASE keys.** A counted key contributes its base once, whatever set of
  // categories the language needs — see `PLURAL_SUFFIXES` above.
  const englishKeys = [...new Set([...english.keys()].map(baseKey))].sort((a, b) =>
    a.localeCompare(b),
  );

  it('English has keys at all', () => {
    expect(englishKeys.length).toBeGreaterThan(0);
  });

  for (const code of LOCALE_CODES) {
    if (code === DEFAULT_LOCALE) continue;
    const catalog = catalogs.get(code);

    it(`${code} has exactly the same keys as English`, () => {
      expect(catalog).toBeDefined();
      const keys = [...new Set([...(catalog?.keys() ?? [])].map(baseKey))].sort((a, b) =>
        a.localeCompare(b),
      );
      // Both directions: a missing key AND a key nobody else has.
      expect(keys).toEqual(englishKeys);
    });

    it(`${code} carries exactly the plural forms its language uses`, () => {
      // ⛔⛔ **NOT English's forms — its OWN.** Too few and i18next falls through
      // to English at the counts the missing category covers; too many is dead
      // weight the next translator will try to keep in step. ⚠ The list comes
      // from `Intl.PluralRules`, so a language whose rules change gets the truth
      // rather than whatever somebody typed in 2026.
      const wanted = categoriesFor(code).sort();
      for (const base of [...space.counted].sort()) {
        const have = PLURAL_SUFFIXES.filter(
          (suffix) => catalog?.get(`${base}_${suffix}`) !== undefined,
        ).sort();
        expect(have, `${code} · ${base}`).toEqual(wanted);
        expect(
          catalog?.get(base),
          `${code} · ${base} exists unsuffixed as well as counted, which shadows the forms`,
        ).toBeUndefined();
      }
    });

    it(`${code} uses the same placeholders as English in every key`, () => {
      // ⚠ **Driven from the LOCALE's keys, not English's.** A counted key does
      // not have the same categories in both — Japanese carries only `_other`
      // where English carries `_one` and `_other` — so looking English's keys up
      // here reported every language that needs fewer forms as having lost its
      // placeholders. ▶ Every string the locale actually ships is still checked,
      // and `has exactly the same keys as English` is what proves none is
      // missing.
      for (const [key, translated] of catalog ?? []) {
        // ⛔ `_other` is the form every language has, so it is the one English
        // is guaranteed to be able to answer with.
        const englishValue =
          english.get(key) ??
          english.get(`${baseKey(key)}_other`) ??
          english.get(baseKey(key)) ??
          '';
        expect(placeholders(translated), `${code} · ${key}`).toEqual(placeholders(englishValue));
      }
    });

    it(`${code} has no empty strings`, () => {
      for (const [key, value] of catalog ?? []) {
        expect(value.trim(), `${code} · ${key}`).not.toBe('');
      }
    });

    it(`${code} has no mojibake`, () => {
      for (const [key, value] of catalog ?? []) {
        expect(hasMojibake(value), `${code} · ${key} · ${value}`).toBe(false);
      }
    });

    it(`${code} is actually translated`, () => {
      for (const [key, englishValue] of english) {
        // ⚠ The registries name a key as `src/` does — `score:…` for the
        // second namespace — so one excuse can never cover two keys.
        const named = space.qualify(key);
        if (PRESERVED.has(named)) continue;
        if (SAME_AS_ENGLISH[named]?.includes(code) === true) continue;
        expect(catalog?.get(key), `${code} · ${named} is still the English string`).not.toBe(
          englishValue,
        );
      }
    });
  }
}

describe('catalog parity', () => {
  catalogParity(TRANSLATION);
});

describe('catalog parity — the score namespace (TASK-354)', () => {
  catalogParity(SCORE);
});

describe('a control label and its status-bar hint', () => {
  // ⛔⛔ **THEY WERE TRANSPOSED, IN ALL EIGHTEEN CATALOGS, AND SHIPPED.**
  //
  // ▶ `arrangement.metre` held *"The project's time signature — how many beats
  // a bar has, and what a beat is worth."* and `hints.metre` held *"Metre"*.
  // So the arrangement toolbar drew a wrapped sentence where a one-word label
  // belongs, and the status bar said "Metre" where the sentence belongs — the
  // owner found it by looking at the running application.
  //
  // ⚠ **Nothing could have caught it before this.** Both strings existed, both
  // were translated, the parity gate compared catalogs to each other and every
  // one of them was wrong in the same way. What distinguishes them is not
  // presence but SHAPE: a label is a word, a hint is a sentence.
  //
  // ⚠ **English only, on purpose.** The gate is about length, and length is
  // not comparable across scripts — a Japanese hint is legitimately shorter
  // than an English label. The other seventeen inherit the structure through
  // `has exactly the same keys as English`.
  it('gives every hint a longer string than the label it explains', () => {
    const pairs = [...english.keys()]
      .filter((key) => key.startsWith('hints.'))
      .map((key) => key.slice('hints.'.length))
      .filter((name) => english.has(`arrangement.${name}`));

    // ⛔ The presence half: a gate over an empty list is green for ever.
    expect(pairs.length).toBeGreaterThan(4);

    for (const name of pairs) {
      const label = english.get(`arrangement.${name}`) ?? '';
      const hint = english.get(`hints.${name}`) ?? '';
      expect(
        hint.length,
        `hints.${name} (${hint}) should explain arrangement.${name} (${label}), not the other way round`,
      ).toBeGreaterThan(label.length);
    }
  });

  it('keeps every toolbar label short enough to sit beside its control', () => {
    // ⚠ **A label that wraps is the visible symptom**, and it is what the
    // owner actually saw. Twenty characters is comfortably more than any real
    // one — `Snap`, `Tempo`, `Metre` — and far less than a sentence.
    for (const [key, value] of english) {
      if (!key.startsWith('arrangement.')) continue;
      if (!english.has(`hints.${key.slice('arrangement.'.length)}`)) continue;
      expect(value.length, `${key} is a sentence, not a label: ${value}`).toBeLessThan(24);
    }
  });
});

describe('the registries', () => {
  it('has no PRESERVED entry for a key that no longer exists', () => {
    // ⛔ An exemption that outlives its key is an exemption that silently
    // covers the next key somebody names the same thing.
    for (const named of PRESERVED) {
      const { space, key } = unqualify(named);
      expect(space.english.has(key), `PRESERVED names a key that is gone: ${named}`).toBe(true);
    }
  });

  it('has no SAME_AS_ENGLISH entry for a key that no longer exists, or for a locale that does not ship', () => {
    for (const [named, codes] of Object.entries(SAME_AS_ENGLISH)) {
      const { space, key } = unqualify(named);
      expect(space.english.has(key), `SAME_AS_ENGLISH names a key that is gone: ${named}`).toBe(
        true,
      );
      for (const code of codes) {
        expect(LOCALE_CODES, `SAME_AS_ENGLISH names an unshipped locale: ${code}`).toContain(code);
      }
    }
  });

  it('has no SAME_AS_ENGLISH entry that is no longer true', () => {
    // If somebody translates the string properly, the excuse should go with it.
    // ⚠ A counted key's entry names a form the locale actually carries; a
    // language that does not use that category has nothing to excuse, and
    // `carries exactly the plural forms its language uses` is what checks that.
    for (const [named, codes] of Object.entries(SAME_AS_ENGLISH)) {
      const { space, key } = unqualify(named);
      for (const code of codes) {
        expect(
          space.catalogs.get(code)?.get(key),
          `${code} · ${named} is now translated — remove it from SAME_AS_ENGLISH`,
        ).toBe(space.english.get(key));
      }
    }
  });

  /**
   * ⛔ **A counted key resolves through its plural forms, not through itself.**
   *
   * ▶ i18next looks `t('a.b', { count })` up as `a.b_one` or `a.b_other` and
   * never as `a.b`, so a gate that only looked for the bare key would call a
   * correctly-declared plural missing. ⚠ **BOTH forms are required**: a key with
   * only `_other` renders as the key itself for a count of one, which is the
   * exact failure this gate exists for, only harder to notice because it needs
   * the singular case to show it.
   */
  function isPlural(key: string, space: Namespace = TRANSLATION): boolean {
    // ⚠ `_other` is the one category EVERY language has, so it is the honest
    // test for "this key is counted". ⛔ It used to require `_one` **and**
    // `_other` and nothing else — which is exactly the two-form shape that
    // breaks Russian, Ukrainian, Polish and Arabic. The per-locale category set
    // is gated in `catalog parity`.
    return space.english.get(`${key}_other`) !== undefined;
  }

  /**
   * ⛔ **Where `src/` reads a key from** — TASK-354. `score:…` is the score
   * namespace's; a bare key is `translation`'s, except in a file that asks for
   * `useTranslation('score')`, where it may be either (that file can still hold
   * a second, unscoped `t`). ⚠ Without this the first page file that came over
   * from Handscore would read as forty missing keys.
   */
  function namespacesFor(key: string, source: string): { spaces: Namespace[]; key: string } {
    const { space, key: bare } = unqualify(key);
    if (space !== TRANSLATION) return { spaces: [space], key: bare };
    const scoped = /useTranslation\(\s*['"]score['"]/.test(source);
    return { spaces: scoped ? [TRANSLATION, SCORE] : [TRANSLATION], key: bare };
  }

  /**
   * Every non-test `.ts`/`.tsx` file under `src/`, with its text — read once
   * and shared by the two scans below.
   *
   * ⚠ **Lazily**, so the walk lands inside the first test that asks for it —
   * under that test's timeout — rather than at collection, where a slow disk
   * would fail the whole file before any test had run.
   */
  let sources: readonly { readonly file: string; readonly source: string }[] | undefined;
  function productionSources(): readonly { readonly file: string; readonly source: string }[] {
    sources ??= walk(SRC_DIR)
      .filter((file) => /\.(ts|tsx)$/.test(file) && !isTestFile(file))
      .map((file) => ({ file, source: readFileSync(file, 'utf8') }));
    return sources;
  }

  // ⛔ **15 s, because five is where this one actually lands.** ▶ It walks every
  // file in `src/` for literal keys and resolves each through i18next, and it
  // measured **5 089 ms** in a full parallel run — 89 ms past vitest's default,
  // on a machine with nothing else on it. ⚠ A gate that fails on load rather
  // than on content is a gate people learn to re-run, and a re-run that passes
  // teaches them the suite is unreliable rather than that the code is fine.
  // ⚠ The walk is `productionSources`, shared with the case below — this one
  // runs first and pays for it.
  it('resolves every literal key used in src/', { timeout: 15_000 }, () => {
    // ⛔ **A `t()` key that does not exist renders as the key itself.** Nothing
    // throws, nothing warns, and `transport.showTakes` sits in the middle of a
    // toolbar looking like a bug somebody else introduced. This gate did not
    // exist until two keys shipped missing and every other check stayed green.
    //
    // ⚠ Only LITERAL keys. Templated ones are `TEMPLATED_GROUPS`' business and
    // are checked, member by member, by the two cases below.
    const missing: string[] = [];
    for (const { file, source } of productionSources()) {
      for (const match of source.matchAll(/\bt\(\s*'([^']+)'/g)) {
        const key = match[1] ?? '';
        // ⚠ A key with no dot is not one of ours — `t` is a common name.
        if (!key.includes('.')) continue;
        const { spaces, key: bare } = namespacesFor(key, source);
        const found = spaces.some(
          (space) => space.english.get(bare) !== undefined || isPlural(bare, space),
        );
        if (!found) missing.push(`${key} (${file})`);
      }
    }
    expect(missing).toEqual([]);
  });

  /**
   * ⛔⛔ **A KEY A COUNT IS PASSED TO MUST BE A COUNTED KEY.** (CRB15)
   *
   * ▶ Thirteen keys — `status.xruns`, `history.moments`, `kits.pads`, the
   * recovery sentences — shipped as ONE bare string and were called as
   * `t(key, { count })`. i18next finds no `_one`/`_few`, falls back to the bare
   * key, and prints *"1 dropouts"*, *"Моментов: 1"*, *"1 pads"* — in every
   * language, at every count the bare string does not happen to fit. ⚠ Every
   * gate above was green: the key existed, it was translated, the placeholder
   * matched, and the per-locale plural check only looks at keys English already
   * pluralises. So neither half could see a count key that was never counted.
   */
  it('⛔ passes a count only to a key that has plural forms', { timeout: 15_000 }, () => {
    const bare: string[] = [];
    for (const { file, source } of productionSources()) {
      for (const match of source.matchAll(/\bt\(\s*'([^']+)'\s*,\s*\{([^}]*)\}/g)) {
        const key = match[1] ?? '';
        if (!key.includes('.')) continue;
        // ⚠ `count` as a PROPERTY (`count: n` or shorthand `count`), not as a
        // value — `{ number: count + 1 }` names a track, it counts nothing.
        if (!/(?:^|,)\s*count\s*(?::|,|$)/.test(match[2] ?? '')) continue;
        const { spaces, key: name } = namespacesFor(key, source);
        if (!spaces.some((space) => isPlural(name, space))) bare.push(`${key} (${file})`);
      }
    }
    expect(bare).toEqual([]);
  });

  it('⛔ interpolates {{count}} only in a counted key', () => {
    // ⚠ The catalogue half of the same rule, so a key that is called through a
    // variable — invisible to the scan above — is still caught by its string.
    // ⛔ In both namespaces: Handscore's catalogues had thirteen such lines —
    // *"Shared by {{count}} sections"*, *"{{count}} cents sharp"* — and came
    // in as counted keys, in each language's own forms (TASK-354).
    const bare = NAMESPACES.flatMap((space) =>
      [...space.english.keys()]
        .filter(
          (key) =>
            baseKey(key) === key && placeholders(space.english.get(key) ?? '').includes('count'),
        )
        .map(space.qualify),
    );
    expect(bare).toEqual([]);
  });

  it('registers every templated key group used in src/', () => {
    // ⛔ `` t(`theme.${choice}`) `` is invisible to any "is this key used" scan,
    // so a typo in the group prefix renders the key itself and nothing complains.
    const found = new Set<string>();
    for (const { source } of productionSources()) {
      for (const match of source.matchAll(/\bt\(\s*`([^`$]*)\$\{/g)) {
        const prefix = (match[1] ?? '').replace(/\.$/, '');
        if (prefix !== '') found.add(prefix);
      }
    }
    expect([...found].sort((a, b) => a.localeCompare(b))).toEqual(
      Object.keys(TEMPLATED_GROUPS).sort((a, b) => a.localeCompare(b)),
    );
  });

  it("resolves every scale kind's name, in every locale", () => {
    // ⛔ **The scale picker and the session card read `SCALE_KEYS`, not a
    // template**, so neither scan above sees these keys. A kind whose key is
    // missing in one catalogue would put the literal key into the picker.
    const keys = Object.values(SCALE_KEYS);
    expect(keys.length).toBeGreaterThan(0);
    for (const key of keys) {
      for (const code of LOCALE_CODES) {
        expect(catalogs.get(code)?.get(key), `${code} · ${key}`).toBeTypeOf('string');
      }
    }
  });

  it('resolves every member of every templated group, in every locale', () => {
    for (const [prefix, suffixes] of Object.entries(TEMPLATED_GROUPS)) {
      expect(suffixes.length, `${prefix} registers no members`).toBeGreaterThan(0);
      // ⚠ A group of the score namespace is registered as `src/` builds it —
      // `` t(`score:listen.tuner.${mode}`) `` registers `score:listen.tuner`.
      const { space, key: group } = unqualify(prefix);
      for (const suffix of suffixes) {
        const key = `${group}.${suffix}`;
        for (const code of LOCALE_CODES) {
          expect(space.catalogs.get(code)?.get(key), `${code} · ${prefix}.${suffix}`).toBeTypeOf(
            'string',
          );
        }
      }
    }
  });
});

/**
 * ⛔ **A menu item must never read as a sentence with its subject removed.**
 *
 * ⚠ `project.undo` names a gesture — `"Undo {{gesture}}"`, `"Отменить: {{gesture}}"`,
 * `"{{gesture}} を元に戻す"`. With an empty log there is no gesture to name, and
 * the File menu draws `project.undoPlain` instead.
 *
 * ⛔ **This exists because two wrong versions shipped past the parity gate.**
 * The first rendered `project.undo` with no interpolation at all, so a producer
 * read a literal `Undo {{gesture}}`. The second interpolated an empty string and
 * collapsed the whitespace, which reads correctly in English and leaves
 * `"Отменить:"` in Russian, `"Скасувати:"` in Ukrainian and `"を元に戻す"` in
 * Japanese. ⚠ Key parity was green through both: the keys were all present, and
 * what they *rendered* was nobody's assertion.
 */
/**
 * ⛔⛔ **EVERY DEVICE CHOICE, IN EVERY LANGUAGE** — charter rule 6. Every stock device's modes,
 * styles, types and shapes read in English in all eighteen until the choices had keys
 * (`ParamSpec::choice_key`, `choices.ts`). ▶ The chain is the labels': `wavelyne-dsp`'s
 * `every_choice_has_a_key` (the keys, one per meaning), `wavelyne-app`'s
 * `the_catalogs_name_every_choice` (English is exactly the roster's), and this (the other
 * seventeen resolve each one, and none is still the English without a reason in
 * `SAME_AS_ENGLISH` or `PRESERVED`, which `catalog parity` checks).
 */
describe('every device choice, in every language', () => {
  it('has the roster’s choices to check at all', () => {
    // ⚠ Without this, an English that lost its `controlChoices` would pass every case below over
    // an empty list.
    expect(CHOICE_KEYS.length).toBeGreaterThan(1000);
  });

  it('resolves every choice key in all 18 catalogues, as a string of its own', () => {
    const missing: string[] = [];
    for (const key of CHOICE_KEYS) {
      for (const code of LOCALE_CODES) {
        const value = catalogs.get(code)?.get(`controlChoices.${key}`);
        if (typeof value !== 'string' || value.trim() === '') missing.push(`${code} · ${key}`);
      }
    }
    expect(missing).toEqual([]);
  });

  it('gives every choice key a usable shape — letters and digits, nothing a lookup would split', () => {
    // ⚠ A dot would split i18next's path and land the lookup somewhere nobody put a string.
    expect(CHOICE_KEYS.filter((key) => !/^[A-Za-z0-9]+$/.test(key))).toEqual([]);
  });
});

describe('the standalone undo and redo labels', () => {
  const PLAIN_KEYS = ['project.undoPlain', 'project.redoPlain'] as const;

  it('exists in every catalogue', () => {
    for (const key of PLAIN_KEYS) {
      for (const code of LOCALE_CODES) {
        expect(catalogs.get(code)?.get(key), `${code} · ${key}`).toBeTypeOf('string');
      }
    }
  });

  it('⛔ names no placeholder — it is the label with nothing to name', () => {
    for (const key of PLAIN_KEYS) {
      for (const code of LOCALE_CODES) {
        expect(catalogs.get(code)?.get(key) ?? '', `${code} · ${key}`).not.toContain('{{');
      }
    }
  });

  it('⛔ is a whole label, not the leftovers of one', () => {
    for (const key of PLAIN_KEYS) {
      for (const code of LOCALE_CODES) {
        const value = catalogs.get(code)?.get(key) ?? '';
        expect(value.length, `${code} · ${key} is empty`).toBeGreaterThan(0);
        expect(value, `${code} · ${key} is not trimmed`).toBe(value.trim());
        // ⚠ A trailing colon, comma or Japanese particle is what is left when a
        // templated sentence has its placeholder cut out of it — the exact
        // shape of the bug this file's block comment describes.
        expect(value, `${code} · ${key} ends in dangling punctuation`).not.toMatch(
          /[:：,、，\-–—]$/u,
        );
      }
    }
  });
});
