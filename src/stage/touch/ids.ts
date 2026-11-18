/**
 * ⛔ The touched families' models — ⛔ **without three** (as `pianos/ids.ts`): the stage's follow
 * names one before anything has loaded (Phase M14.2, TASK-950).
 */

/** The mallets (TASK-956), in the picker's order. */
export const MALLET_MODELS = [
  'marimba',
  'xylophone',
  'vibraphone',
  'glockenspiel',
  // ⛔ TASK-956: the rest of the tuned percussion.
  'tubularbells',
  'timpani',
  'steelpan',
  'gong',
  'kalimba',
] as const;
/** The brass (TASK-959), in the picker's order. */
export const BRASS_MODELS = ['trumpet', 'trombone', 'frenchhorn', 'tuba'] as const;
/** The woodwinds (TASK-958), in the picker's order. */
export const WIND_MODELS = [
  'flute',
  'piccolo',
  'clarinet',
  'oboe',
  'englishhorn',
  'bassoon',
  'saxophone',
  'recorder',
  'panflute',
  'ocarina',
  'shakuhachi',
  'whistle',
] as const;
/** The free reeds (TASK-953), in the picker's order. */
export const REED_MODELS = ['accordion', 'bandoneon', 'melodica', 'harmonica'] as const;
/**
 * The hand percussion (TASK-960), in the picker's order: the drums, and the table every small
 * instrument stands on.
 */
export const HAND_MODELS = [
  'congas',
  'bongos',
  'djembe',
  'tabla',
  'cajon',
  'darbuka',
  'framedrum',
  'handpan',
  'perctable',
] as const;
/** The other strings (TASK-954, TASK-955, TASK-957), in the picker's order. */
export const STRUNG_MODELS = [
  'ukulele',
  'mandolin',
  'banjo',
  'dulcimer',
  'sitar',
  'koto',
  'harp',
  'violin',
  'viola',
  'cello',
  'doublebass',
  'erhu',
] as const;
export type TouchModelId =
  | (typeof STRUNG_MODELS)[number]
  | (typeof MALLET_MODELS)[number]
  | (typeof BRASS_MODELS)[number]
  | (typeof WIND_MODELS)[number]
  | (typeof REED_MODELS)[number]
  | (typeof HAND_MODELS)[number];

/**
 * ⛔ The percussion table's instruments (TASK-960): each its own instrument (its asset id, what
 * the picker asks for), all standing on the one model, `perctable`.
 */
export const SMALL_PERCUSSION = [
  'woodblock',
  'claves',
  'triangle',
  'tambourine',
  'cowbell',
  'agogo',
  'guiro',
  'shaker',
  'castanets',
  'vibraslap',
  'sleighBells',
  'fingerCymbals',
  'bellTree',
  'templeBlocks',
  'timbales',
] as const;
export type SmallPercussionId = (typeof SMALL_PERCUSSION)[number];

/** Whether `asset` is one of the table's instruments. */
export const isSmallPercussion = (asset: string): asset is SmallPercussionId =>
  (SMALL_PERCUSSION as readonly string[]).includes(asset);

/** Each by its instrument's own name (MIDI Master's), never translated. */
export const SMALL_NAMES: Readonly<Record<SmallPercussionId, string>> = {
  woodblock: 'Woodblock',
  claves: 'Claves',
  triangle: 'Triangle',
  tambourine: 'Tambourine',
  cowbell: 'Acoustic Cowbell',
  agogo: 'Agogo',
  guiro: 'Guiro',
  shaker: 'Acoustic Shaker',
  castanets: 'Castanets',
  vibraslap: 'Vibraslap',
  sleighBells: 'Sleigh Bells',
  fingerCymbals: 'Finger Cymbals',
  bellTree: 'Bell Tree',
  templeBlocks: 'Temple Blocks',
  timbales: 'Timbale',
};

/** Every touched model the stage has. */
export const TOUCH_MODELS: readonly TouchModelId[] = [
  ...MALLET_MODELS,
  ...BRASS_MODELS,
  ...WIND_MODELS,
  ...REED_MODELS,
  ...HAND_MODELS,
  ...STRUNG_MODELS,
];

/** Whether a stand's model (`StageStand.model`) is one the stage has. */
export const isTouchModel = (id: string): id is TouchModelId =>
  (TOUCH_MODELS as readonly string[]).includes(id);

/**
 * ⛔ Each by its instrument's own name — MIDI Master's (`wavelyne-score`'s
 * `InstrumentId::display_name`), never translated: it is the instrument's name.
 */
export const TOUCH_NAMES: Readonly<Record<TouchModelId, string>> = {
  marimba: 'Marimba',
  xylophone: 'Xylophone',
  vibraphone: 'Vibraphone',
  glockenspiel: 'Glockenspiel',
  tubularbells: 'Tubular Bells',
  timpani: 'Timpani',
  steelpan: 'Steelpan',
  gong: 'Gong',
  kalimba: 'Kalimba',
  trumpet: 'Trumpet',
  trombone: 'Trombone',
  frenchhorn: 'French Horn',
  tuba: 'Tuba',
  flute: 'Flute',
  piccolo: 'Piccolo',
  clarinet: 'Clarinet',
  oboe: 'Oboe',
  englishhorn: 'English Horn',
  bassoon: 'Bassoon',
  saxophone: 'Saxophone',
  recorder: 'Recorder',
  panflute: 'Pan Flute',
  ocarina: 'Ocarina',
  shakuhachi: 'Shakuhachi',
  whistle: 'Whistle',
  accordion: 'Accordion',
  bandoneon: 'Bandoneon',
  melodica: 'Melodica',
  harmonica: 'Harmonica',
  congas: 'Conga',
  bongos: 'Bongo',
  djembe: 'Djembe',
  tabla: 'Tabla',
  cajon: 'Cajon',
  darbuka: 'Darbuka',
  framedrum: 'Frame Drum',
  handpan: 'Handpan',
  perctable: 'Percussion Table',
  ukulele: 'Ukulele',
  mandolin: 'Mandolin',
  banjo: 'Banjo',
  dulcimer: 'Dulcimer',
  sitar: 'Sitar',
  koto: 'Koto',
  harp: 'Harp',
  violin: 'Violin',
  viola: 'Viola',
  cello: 'Cello',
  doublebass: 'Double Bass',
  erhu: 'Erhu',
};
