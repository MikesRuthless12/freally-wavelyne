/**
 * ⛔ **Wavelyne Room's factory library** — its primary reference's count, 50 (the register's
 * `abbey-road` row, primary for this device; **provisional**: the reference's own count is
 * unpublished, 50 is the bar until the owner counts its browser). Families: **small rooms**,
 * **medium rooms** and **large spaces** built in metres (length, width, height, shape, surfaces,
 * air), the three **echo chambers** with their loudspeaker and microphones placed, **tape into
 * the chamber** (the echo before the room, its repeats feeding it), and **special** rooms.
 * Rendered through the vocal phrase, whose gaps let a tail be heard.
 *
 * ⚠ Choice controls are set by their index. Shape: Box 0, Vault 1, Corridor 2. Chamber: Your
 * Room 0, Large Tiled 1, Small Bright 2, Small Dark 3. Speaker: Old Monitor 0, Flat Monitor 1.
 * Speaker facing: Into Room 0, At Wall 1. Mic type: Bright 0, Flat 1. Mic position: Facing
 * Speaker 0, Rear Wall 1, Behind Pillar 2. Mics: Three 0, Centre 1. Sync: Free 0, 1/64T 1, 1/64 2,
 * 1/32T 3, 1/32 4, 1/16T 5, 1/16 6, 1/8T 7, 1/16D 8, 1/8 9, 1/8D 10. Bell frequency: 400 Hz 0,
 * 1.2 kHz 1, 3 kHz 2. Switches Off 0, On 1.
 */

import { knob, row } from './row.mjs';

const DECAY = knob('Decay', 'decay');
const ABSORB = knob('Absorption', 'absorption');
const PRE = knob('Pre-Delay', 'predelay');
const EARLY = knob('Early / Late', 'early_late');
const MIX = knob('Mix', 'mix');
const SCALE = knob('Decay Scale', 'decay_scale');
const ECHO_TIME = knob('Echo Time', 'echo_time');
const ECHO_FB = knob('Repeats', 'echo_feedback');
const BLEND = knob('Echo Blend', 'echo_blend');

/** A room built in metres. */
// ⛔ No Length, Width or Height: retired 2026-12-05 (the owner: no live patent in any app; `ParamSpec::retired`).
const ROOM = [DECAY, PRE, ABSORB, EARLY, MIX];
/** A chamber. */
const CHAMBER = [SCALE, PRE, MIX];
/** Tape into the chamber. */
const TAPE = [ECHO_TIME, ECHO_FB, BLEND, MIX];

/**
 * ⛔ **A room described in metres (length, width, height), heard through what the device has.**
 * Its dimensions were retired on 2026-12-05 (no live patent: a room-size control that moves a
 * reverb's lines is claimed), so the room it describes is carried by its pre-delay: the old
 * first reflection's arrival from its nearest wall, a third of the way in, at 343 m/s — unless
 * the preset sets its own. Its surfaces, air and decay are its own, as before.
 */
const metres = (length, width, height, set) => {
  const nearest = Math.min(length, width, height) * 0.66;
  return { predelay: Math.round((nearest / 343) * 10000) / 10, ...set };
};

export default {
  device: 'room',
  category: 'vocal',
  count: 50,
  note: "Wavelyne Room's factory library (TASK-653; the gate: TASK-604, crate::factory::gate). Its bar (50) is provisional: see the register's abbey-road row.",
  level: { param: 'output', min: -48, max: 18 },
  presets: [
    // ── Small rooms ─────────────────────────────────────────────────────────────────────
    row(
      'Dead Vocal Booth',
      ['small room', 'vocal'],
      'pop',
      'dry',
      ROOM,
      metres(2.2, 1.8, 2.4, {
        absorption: 85,
        decay: 0.25,
        early_late: 85,
        mix: 16,
      }),
    ),
    row(
      'Tiled Bathroom',
      ['small room', 'vocal'],
      'indie',
      'ringing',
      ROOM,
      metres(3, 2.2, 2.5, {
        absorption: 5,
        air: 16,
        decay: 1.1,
        mix: 20,
      }),
    ),
    row(
      'Clothes Closet',
      ['small room', 'vocal'],
      'lo-fi',
      'boxy',
      ROOM,
      metres(1.5, 1.2, 2.2, {
        absorption: 70,
        air: 4,
        decay: 0.3,
        early_late: 90,
        mix: 22,
      }),
    ),
    row(
      'Small Studio Dead',
      ['small room', 'vocal'],
      'r&b',
      'tight',
      ROOM,
      metres(4, 3.5, 2.8, {
        // ⚠ Re-voiced 2026-12-05: its dimensions retired (no live patent), it is told from the booth by a narrower image and more of its tail.
        absorption: 70,
        decay: 0.4,
        early_late: 40,
        width_percent: 60,
        mix: 18,
      }),
    ),
    row(
      'Small Studio Live',
      ['small room', 'drums'],
      'rock',
      'lively',
      ROOM,
      metres(5, 4, 3, {
        absorption: 25,
        decay: 0.7,
        mix: 22,
      }),
    ),
    row(
      'Concrete Garage',
      ['small room', 'drums'],
      'garage rock',
      'hard',
      ROOM,
      metres(6, 3.5, 2.6, {
        absorption: 10,
        air: 10,
        decay: 1.2,
        mix: 22,
      }),
    ),
    row(
      'Bedroom Corner',
      ['small room', 'acoustic guitar'],
      'bedroom pop',
      'intimate',
      ROOM,
      metres(4, 3.5, 2.5, {
        absorption: 55,
        air: 6,
        decay: 0.5,
        mix: 18,
      }),
    ),
    row(
      'Car Interior',
      ['small room', 'vocal'],
      'experimental',
      'cramped',
      ROOM,
      metres(1.8, 1.4, 1.5, {
        absorption: 80,
        air: 3,
        decay: 0.2,
        early_late: 95,
        mix: 26,
      }),
    ),
    row(
      'Kitchen Tiles',
      ['small room', 'percussion'],
      'folk',
      'bright',
      ROOM,
      metres(4.5, 3.5, 2.6, {
        absorption: 15,
        air: 14,
        decay: 0.8,
        mix: 20,
      }),
    ),
    row(
      'Stairwell',
      ['small room', 'vocal'],
      'hip-hop',
      'echoey',
      ROOM,
      metres(12, 2.5, 9, {
        shape: 2,
        absorption: 8,
        decay: 1.8,
        mix: 22,
      }),
    ),
    // ── Medium rooms ────────────────────────────────────────────────────────────────────
    row(
      'Studio Live Room',
      ['medium room', 'drums'],
      'rock',
      'natural',
      ROOM,
      metres(9, 7, 4, {
        // ⚠ Re-voiced 2026-12-05: its dimensions retired (no live patent), a natural drum room
        // heard wide and dense, more of its tail.
        absorption: 35,
        decay: 1,
        early_late: 50,
        diffusion: 90,
        width_percent: 130,
        mix: 22,
      }),
    ),
    row(
      'Wood Panel Room',
      ['medium room', 'strings'],
      'folk',
      'warm',
      ROOM,
      metres(8, 6, 3.5, {
        absorption: 40,
        air: 5,
        decay: 1.1,
        mix: 22,
      }),
    ),
    row(
      'Drum Room Bright',
      ['medium room', 'drums'],
      'pop',
      'bright',
      ROOM,
      metres(10, 8, 4.5, {
        absorption: 20,
        air: 14,
        decay: 1.2,
        early_late: 40,
        mix: 24,
      }),
    ),
    row(
      'Rehearsal Space',
      ['medium room', 'band'],
      'punk',
      'raw',
      ROOM,
      metres(8, 5, 3, {
        // ⚠ Re-voiced 2026-12-05: its dimensions retired (no live patent), raw: bright air and a narrower image.
        absorption: 30,
        air: 14,
        decay: 0.9,
        early_late: 70,
        width_percent: 80,
        mix: 22,
      }),
    ),
    row(
      'Empty Classroom',
      ['medium room', 'vocal'],
      'indie',
      'plain',
      ROOM,
      metres(10, 7, 3.2, {
        absorption: 18,
        decay: 1.4,
        mix: 22,
      }),
    ),
    row(
      'Small Club Stage',
      ['medium room', 'band'],
      'jazz',
      'intimate',
      ROOM,
      metres(12, 9, 4, {
        // ⚠ Re-voiced 2026-12-05: its dimensions retired (no live patent), a stage heard by its
        // early reflections, a little wider.
        absorption: 45,
        air: 7,
        decay: 1,
        early_late: 80,
        width_percent: 110,
        mix: 20,
      }),
    ),
    row(
      'Little Chapel',
      ['medium room', 'choir'],
      'sacred',
      'reverent',
      ROOM,
      metres(16, 8, 9, {
        shape: 1,
        absorption: 12,
        decay: 2.6,
        predelay: 20,
        mix: 24,
      }),
    ),
    row(
      'Quiet Library',
      ['medium room', 'piano'],
      'classical',
      'soft',
      ROOM,
      metres(14, 10, 5, {
        // ⚠ Re-voiced 2026-12-05: its dimensions retired (no live patent), its size heard as a wide, dark, mostly late field.
        absorption: 65,
        air: 4,
        decay: 0.9,
        early_late: 30,
        width_percent: 150,
        mix: 20,
      }),
    ),
    row(
      'Gallery Hall',
      ['medium room', 'strings'],
      'chamber music',
      'open',
      ROOM,
      metres(18, 9, 6, {
        absorption: 15,
        decay: 2,
        mix: 22,
      }),
    ),
    row(
      'Vaulted Attic',
      ['medium room', 'acoustic guitar'],
      'americana',
      'woody',
      ROOM,
      metres(9, 6, 5, {
        // ⚠ Re-voiced 2026-12-05: its dimensions retired (no live patent), its height heard as a wide, dense, later field.
        shape: 1,
        absorption: 35,
        air: 6,
        decay: 1.2,
        early_late: 35,
        diffusion: 90,
        width_percent: 140,
        mix: 22,
      }),
    ),
    // ── Large spaces ────────────────────────────────────────────────────────────────────
    row(
      'Concert Hall Stalls',
      ['large space', 'orchestra'],
      'orchestral',
      'grand',
      ROOM,
      metres(40, 25, 15, {
        absorption: 30,
        decay: 2.4,
        predelay: 30,
        mix: 24,
      }),
    ),
    row(
      'Stone Church Nave',
      ['large space', 'choir'],
      'sacred',
      'vast',
      ROOM,
      metres(50, 15, 18, {
        shape: 1,
        absorption: 8,
        decay: 5,
        predelay: 40,
        mix: 24,
      }),
    ),
    row(
      'Empty Warehouse',
      ['large space', 'drums'],
      'industrial',
      'cavernous',
      ROOM,
      metres(45, 30, 10, {
        absorption: 10,
        air: 7,
        decay: 3.5,
        mix: 22,
      }),
    ),
    row(
      'School Gymnasium',
      ['large space', 'drums'],
      'indie',
      'boomy',
      ROOM,
      metres(35, 20, 9, {
        absorption: 12,
        decay: 2.6,
        mix: 22,
      }),
    ),
    row(
      'Parking Garage',
      ['large space', 'vocal'],
      'trap',
      'concrete',
      ROOM,
      metres(55, 18, 3, {
        shape: 2,
        absorption: 6,
        air: 9,
        decay: 3,
        mix: 22,
      }),
    ),
    row(
      'Cathedral Dome',
      ['large space', 'choir'],
      'cinematic',
      'endless',
      ROOM,
      metres(60, 35, 20, {
        shape: 1,
        absorption: 5,
        decay: 8,
        predelay: 60,
        mix: 24,
      }),
    ),
    row(
      'Arena Floor',
      ['large space', 'vocal'],
      'stadium rock',
      'huge',
      ROOM,
      metres(60, 40, 18, {
        absorption: 40,
        decay: 3.2,
        predelay: 70,
        mix: 22,
      }),
    ),
    row(
      'Aircraft Hangar',
      ['large space', 'synth'],
      'ambient',
      'metallic',
      ROOM,
      metres(60, 40, 16, {
        shape: 1,
        absorption: 3,
        air: 18,
        decay: 6,
        mix: 22,
      }),
    ),
    // ── The echo chambers ───────────────────────────────────────────────────────────────
    row('Large Tiled Chamber', ['chamber', 'vocal'], 'pop', 'classic', CHAMBER, {
      chamber: 1,
      mix: 22,
    }),
    row('Large Tiled At The Wall', ['chamber', 'vocal'], 'soul', 'diffuse', CHAMBER, {
      chamber: 1,
      speaker_facing: 1,
      mic_position: 1,
      decay_scale: 120,
      predelay: 25,
      mix: 24,
    }),
    row('Large Tiled Long', ['chamber', 'strings'], 'orchestral', 'long', CHAMBER, {
      chamber: 1,
      decay_scale: 145,
      predelay: 30,
      mix: 22,
    }),
    row('Large Tiled Behind Pillar', ['chamber', 'drums'], 'rock', 'shadowed', CHAMBER, {
      chamber: 1,
      mic_position: 2,
      mics: 1,
      decay_scale: 80,
      room_eq: 1,
      high_cut: 6000,
      mix: 24,
    }),
    row('Small Bright Chamber', ['chamber', 'vocal'], 'pop', 'bright', CHAMBER, {
      chamber: 2,
      mix: 20,
    }),
    row('Small Bright Flat Mics', ['chamber', 'snare'], 'funk', 'even', CHAMBER, {
      chamber: 2,
      mic_type: 1,
      speaker: 1,
      mix: 22,
    }),
    row('Small Bright Short', ['chamber', 'guitar'], 'rockabilly', 'short', CHAMBER, {
      chamber: 2,
      decay_scale: 55,
      mix: 22,
    }),
    row('Small Bright Rear Wall', ['chamber', 'piano'], 'jazz', 'open', CHAMBER, {
      chamber: 2,
      mic_position: 1,
      speaker_facing: 1,
      decay_scale: 125,
      predelay: 18,
      mix: 24,
    }),
    row('Small Dark Chamber', ['chamber', 'vocal'], 'soul', 'dark', CHAMBER, {
      chamber: 3,
      mix: 22,
    }),
    row('Small Dark Old Monitor', ['chamber', 'drums'], 'sixties pop', 'vintage', CHAMBER, {
      chamber: 3,
      speaker: 0,
      mics: 1,
      decay_scale: 120,
      mix: 24,
    }),
    row('Small Dark Long', ['chamber', 'strings'], 'cinematic', 'brooding', CHAMBER, {
      chamber: 3,
      decay_scale: 150,
      predelay: 25,
      mix: 22,
    }),
    row('Small Dark Flat Monitor', ['chamber', 'keys'], 'neo-soul', 'smooth', CHAMBER, {
      chamber: 3,
      speaker: 1,
      mic_type: 1,
      decay_scale: 85,
      mix: 24,
    }),
    // ── Tape into the chamber ───────────────────────────────────────────────────────────
    row('Slapback Chamber', ['tape chamber', 'vocal'], 'rockabilly', 'slapback', TAPE, {
      chamber: 1,
      echo: 1,
      echo_time: 120,
      echo_blend: 40,
      mix: 24,
    }),
    row('Dub Chamber Eighths', ['tape chamber', 'snare'], 'dub', 'repeating', TAPE, {
      chamber: 3,
      echo: 1,
      sync: 9,
      echo_feedback: 60,
      loop_high_cut: 4500,
      loop_low_cut: 250,
      echo_blend: 50,
      mix: 26,
    }),
    row('Warm Tape Feed Room', ['tape chamber', 'vocal'], 'soul', 'saturated', TAPE, {
      chamber: 2,
      echo: 1,
      echo_time: 90,
      echo_feedback: 25,
      loop_drive: 9,
      echo_blend: 35,
      mix: 22,
    }),
    row('Wobbling Echo Room', ['tape chamber', 'guitar'], 'psychedelic', 'wobbling', TAPE, {
      echo: 1,
      echo_time: 220,
      echo_feedback: 45,
      pitch_mod: 45,
      rate: 0.8,
      echo_blend: 40,
      mix: 24,
    }),
    row('Wide Offset Echo Room', ['tape chamber', 'synth'], 'synthpop', 'wide', TAPE, {
      chamber: 1,
      echo: 1,
      sync: 10,
      echo_offset: 30,
      echo_feedback: 35,
      echo_blend: 45,
      mix: 24,
    }),
    row('Runaway Tape Room', ['tape chamber', 'fx'], 'dub', 'runaway', TAPE, {
      chamber: 3,
      echo: 1,
      echo_time: 330,
      echo_feedback: 105,
      loop_high_cut: 3500,
      loop_low_cut: 400,
      loop_drive: 6,
      echo_blend: 55,
      mix: 18,
    }),
    // ── Special ─────────────────────────────────────────────────────────────────────────
    row(
      'Telephone Room',
      ['special', 'vocal'],
      'alternative',
      'narrow',
      ROOM,
      metres(5, 4, 3, {
        room_eq: 1,
        low_cut: 600,
        high_cut: 3500,
        bell: 6,
        bell_frequency: 1,
        decay: 0.9,
        mix: 30,
      }),
    ),
    row('Tremolo Room', ['special', 'guitar'], 'surf', 'pulsing', [...TAPE.slice(2), DECAY], {
      echo: 1,
      echo_time: 1,
      amp_mod: 70,
      rate: 5,
      echo_blend: 60,
      mix: 28,
    }),
    row(
      'Open Courtyard',
      ['special', 'vocal'],
      'world',
      'open',
      ROOM,
      metres(30, 30, 20, {
        absorption: 90,
        air: 12,
        decay: 1.5,
        early_late: 20,
        predelay: 50,
        mix: 22,
      }),
    ),
    row(
      'Long Corridor Flutter',
      ['special', 'percussion'],
      'experimental',
      'fluttering',
      ROOM,
      metres(40, 2, 2.5, {
        shape: 2,
        absorption: 4,
        air: 15,
        decay: 2.5,
        mix: 24,
      }),
    ),
  ],
};
