/**
 * ⛔⛔ Freally Wavelyne's intro: the hands play (the owner, 2026-11-17: "for "Freally Wavelyne"
 * using this image instead for it's icon and the hands actually playing the music"; "like the
 * hands starting where they are on the exact icon, then starting to play some chords, that it
 * actually plays a trap beat dark chord and melody, and then the hands go back to the original
 * position of the icon"; "but the hands are actually playing the piano part"; "don't forget to
 * have the Piano's hammers moving with the right keys in the background").
 *
 * The picture is the app's icon (Handscore's, 1254 × 1254). Everything that moves is driven by
 * the ONE note list (`music.json`), the same notes Wavelyne's engine rendered for the sound:
 * each piano note lifts and strikes its finger and presses and lights its key, strikes its
 * hammer (the strings above it flash), and throws sparks; the 808 breathes the neon and the bars,
 * the hats flick the bars' outer edges, the crashes flash it all. ⛔ The icon stays the same size
 * in the same place throughout (the owner: "do not do a closeup"). At its first frame and its
 * last, nothing is moved: the icon as it is.
 *
 * ⛔ Synced into the app, never edited there (check-intro-kit.mjs).
 */

/** The picture's side, px: Freally Handscore's `images/freally-icon.png`. */
export const FACE = 1254;

/** The fingertips (source px), the icon's own pose: L thumb…pinky, then R thumb…pinky. */
export const TIPS = Object.freeze([
  [532, 990],
  [500, 925],
  [352, 845],
  [290, 870],
  [230, 907],
  [725, 1025],
  [752, 920],
  [815, 872],
  [905, 868],
  [975, 893],
]);
/** Where each hand comes from (its wrist), so a finger bends from its knuckle toward its tip. */
export const WRISTS = Object.freeze([
  [330, 1090],
  [880, 1090],
]);
/**
 * ⛔⛔ HOW FAR EACH HAND RISES ONTO THE KEYS WHILE IT PLAYS (source px; up is −y), the whole hand,
 * never a longer finger (the owner, 2026-11-22: "the thumbs play in front of the piano keys … it
 * needs to actually only play the piano, you can move the hands a little if you need to, just do
 * not try to only make the thumbs longer"). In the icon's own pose the right thumb hangs over the
 * black rail below the keys and the left thumb rests on the keys' front edge: each lift is the
 * least that puts its thumb's strike on a key. The hands rise before the first note and are back
 * in the icon's pose by the last frame.
 */
export const LIFTS = Object.freeze([
  [0, -18],
  [0, -40],
]);
/**
 * Each sleeve, as an ellipse [centre x, centre y, half width, half height] (source px): a hand
 * rises less toward its cuff and not at all at it, so the hand stays on its arm.
 */
export const SLEEVES = Object.freeze([
  [250, 1110, 130, 110],
  [990, 1110, 150, 90],
]);
/** The white keys' front edge (y, source px): a key dips above it; the black rail below it stays. */
export const KEY_FRONT = 1007;
/**
 * Each hand's outline (source px, 48 points: left, then right), traced from the icon by
 * `tools/trace-hands-wavelyne.mjs`: what a risen hand carries with it. ⚠ Traced, never edited by
 * hand: run the tool again if the icon changes.
 */
export const HANDS = Object.freeze([
  [
    [350, 828],
    [397, 839],
    [413, 831],
    [434, 834],
    [462, 858],
    [469, 881],
    [478, 878],
    [498, 884],
    [511, 911],
    [494, 919],
    [468, 947],
    [456, 967],
    [452, 998],
    [462, 1001],
    [498, 975],
    [525, 970],
    [545, 983],
    [547, 1000],
    [555, 1001],
    [550, 1012],
    [484, 1068],
    [434, 1084],
    [399, 1086],
    [372, 1101],
    [358, 1093],
    [333, 1048],
    [303, 1024],
    [269, 1011],
    [215, 1007],
    [210, 1001],
    [219, 1000],
    [215, 993],
    [227, 967],
    [225, 943],
    [211, 916],
    [218, 898],
    [230, 890],
    [250, 891],
    [265, 907],
    [274, 872],
    [281, 863],
    [298, 858],
    [309, 864],
    [323, 856],
    [335, 834],
    [335, 834],
    [335, 834],
    [335, 834],
  ],
  [
    [850, 843],
    [872, 846],
    [881, 859],
    [890, 856],
    [900, 862],
    [913, 858],
    [930, 860],
    [943, 870],
    [948, 881],
    [963, 886],
    [983, 885],
    [1000, 897],
    [1004, 907],
    [1000, 954],
    [1006, 968],
    [1004, 997],
    [1013, 1001],
    [1017, 1010],
    [1015, 1027],
    [1001, 1035],
    [956, 1042],
    [921, 1057],
    [889, 1079],
    [852, 1120],
    [842, 1124],
    [827, 1117],
    [806, 1120],
    [761, 1103],
    [719, 1065],
    [705, 1029],
    [716, 1007],
    [724, 1001],
    [764, 1001],
    [775, 1009],
    [774, 1001],
    [782, 1000],
    [773, 954],
    [746, 925],
    [746, 907],
    [756, 897],
    [773, 892],
    [832, 918],
    [835, 886],
    [829, 877],
    [823, 875],
    [809, 887],
    [799, 876],
    [820, 851],
  ],
]);

/** The hammer heads visible in the open piano (x, source px), left to right. */
export const HAMMERS = Object.freeze([
  131, 147, 162, 172, 186, 201, 217, 232, 249, 265, 278, 525, 539, 553, 567, 581, 596, 612, 626,
  645, 659, 677, 695, 960, 975, 983, 1000, 1017, 1032, 1047, 1077, 1086, 1095,
]);
/** The waveform bars beside the F: [centre x, centre y, half width, how far out (0 inner, 1 outer)]. */
export const BARS = Object.freeze([
  [162, 416, 7, 1],
  [191, 417, 8, 0.8],
  [223, 423, 9, 0.6],
  [257, 429, 9, 0.4],
  [293, 434, 10, 0.2],
  [852, 388, 7, 0],
  [884, 405, 10, 0.14],
  [921, 359, 10, 0.29],
  [960, 426, 10, 0.43],
  [997, 422, 10, 0.57],
  [1032, 418, 9, 0.71],
  [1065, 412, 8, 0.86],
  [1092, 409, 7, 1],
]);

const ease = (x) => (x <= 0 ? 0 : x >= 1 ? 1 : x * x * (3 - 2 * x));
const easeOut = (x) => (x <= 0 ? 0 : x >= 1 ? 1 : 1 - (1 - x) ** 3);
const lerp = (a, b, x) => a + (b - a) * x;

/** The fingers' index (0–9) of a piano note: L thumb…pinky are 0–4, R thumb…pinky 5–9. */
export const fingerOf = (note) => (note.hand === 'R' ? 5 : 0) + (note.finger - 1);

/**
 * Which hammer each piano pitch strikes: in pitch order, the left hand's (the bass side and the
 * middle) and the right hand's (the treble side), spread across the heads the picture shows.
 */
export function hammerMap(pianoNotes) {
  const low = [...new Set(pianoNotes.filter((n) => n.hand === 'L').map((n) => n.pitch))].sort((a, b) => a - b);
  const high = [...new Set(pianoNotes.filter((n) => n.hand === 'R').map((n) => n.pitch))].sort((a, b) => a - b);
  const map = new Map();
  const spread = (pitches, from, to) =>
    pitches.forEach((pitch, rank) => {
      const at = pitches.length === 1 ? from : from + Math.round((rank * (to - from)) / (pitches.length - 1));
      map.set(pitch, at);
    });
  spread(low, 0, 22);
  spread(high, 23, HAMMERS.length - 1);
  return map;
}

/**
 * ⛔ A FINGER'S PRESS at `ms` from its notes' windows: it lifts just before its note (−0.35),
 * strikes (1), holds a little lower than the strike, and lets go. 0 between notes: the icon's pose.
 */
export function pressAt(windows, ms) {
  let value = 0;
  for (const [start, end] of windows) {
    if (ms < start - 120 || ms > end + 160) continue;
    if (ms < start) value = -0.35 * ease((ms - (start - 120)) / 120);
    else if (ms < start + 40) value = lerp(-0.35, 1, easeOut((ms - start) / 40));
    else if (ms < end) value = lerp(1, 0.72, ease((ms - start - 40) / Math.max(1, end - start - 40)));
    else value = lerp(0.72, 0, ease((ms - end) / 160));
  }
  return value;
}

/** A key's light at `ms`: bright at the strike, held softer, gone after the release. */
export function glowAt(windows, ms) {
  let value = 0;
  for (const [start, end] of windows) {
    if (ms < start || ms > end + 260) continue;
    const held = ms < end ? lerp(1, 0.45, ease((ms - start) / Math.max(1, end - start))) : 0.45 * (1 - ease((ms - end) / 260));
    value = Math.max(value, held);
  }
  return value;
}

/** A hammer's lift at `ms`: up to its string at the strike (fast), and back (slower). */
export function liftAt(starts, ms) {
  let value = 0;
  for (const start of starts) {
    const t = ms - start;
    if (t < -30 || t > 200) continue;
    value = Math.max(value, t < 0 ? easeOut((t + 30) / 30) * 0.9 : t < 20 ? 1 : 1 - ease((t - 20) / 180));
  }
  return value;
}

/** A struck envelope at `ms` over `hits` ([start, strength]): instant up, falling by `fall` ms. */
export function envelopeAt(hits, ms, fall) {
  let value = 0;
  for (const [start, strength] of hits) {
    const t = ms - start;
    if (t < 0 || t > fall * 6) continue;
    value = Math.max(value, strength * Math.exp(-t / fall));
  }
  return value;
}

/** A small seeded random, so every launch's sparks are the same sparks. */
function seeded(seed) {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** The face's fragment shader: the icon, its fingers, keys, hammers, strings, bars and neon. */
export const SHADER = `#version 300 es
precision highp float;
in vec2 vUv;
out vec4 outColor;
uniform sampler2D uImage;
uniform vec2 uSize;
uniform vec4 uFinger[10];
uniform vec2 uWrist[2];
uniform vec2 uHand[2];
uniform vec4 uSleeve[2];
uniform vec2 uOutline[96];
uniform vec2 uHammer[33];
uniform vec4 uBar[13];
uniform float uLow;
uniform float uFlash;

float luma(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }
bool skin(vec3 c) { return c.r > c.g * 1.02 && c.r > c.b * 1.12 && c.r > 0.22; }

const float KEY_FRONT = ${KEY_FRONT}.0;

// How far inside a hand's outline a point is, 0 (out) to 1 (in), soft over 2 px of its edge.
float handCover(vec2 at, int h) {
  int base = h * 48;
  bool inside = false;
  float d = 1e9;
  for (int i = 0; i < 48; i++) {
    vec2 a = uOutline[base + i];
    vec2 b = uOutline[base + (i + 1) % 48];
    if ((a.y > at.y) != (b.y > at.y) && at.x < (b.x - a.x) * (at.y - a.y) / (b.y - a.y) + a.x) inside = !inside;
    vec2 ab = b - a;
    float k = clamp(dot(at - a, ab) / max(dot(ab, ab), 0.0001), 0.0, 1.0);
    d = min(d, length(at - a - ab * k));
  }
  float edge = smoothstep(0.0, 2.0, d);
  return inside ? 0.5 + 0.5 * edge : 0.5 - 0.5 * edge;
}
// How far out of its sleeve's ellipse a point is: 1 on the cuff's edge.
float sleeveOut(vec2 at, int h) {
  vec4 s = uSleeve[h];
  return length((at - s.xy) / s.zw);
}
// What a risen hand leaves where it was: what is beside it, outside its outline, the nearer side.
vec2 behind(vec2 at, int h) {
  for (int s = 1; s <= 60; s++) {
    vec2 a = at - vec2(3.0 * float(s), 0.0);
    if (handCover(a, h) < 0.02) return a;
    vec2 b = at + vec2(3.0 * float(s), 0.0);
    if (handCover(b, h) < 0.02) return b;
  }
  return at;
}

void main() {
  vec2 p = vUv * uSize;
  vec2 q = p;

  // 1. the fingers: a soft capsule from the knuckle to the tip, struck down toward the key
  for (int i = 0; i < 10; i++) {
    vec4 f = uFinger[i];
    if (abs(f.z) < 0.001 && f.w < 0.001) continue;
    vec2 tip = f.xy;
    vec2 wrist = uWrist[i < 5 ? 0 : 1];
    vec2 dir = normalize(tip - wrist);
    vec2 base = tip - dir * 170.0;
    vec2 ba = tip - base;
    float h = clamp(dot(p - base, ba) / dot(ba, ba), 0.0, 1.0);
    float d = length(p - (base + ba * h));
    float w = smoothstep(54.0, 20.0, d) * h * h;
    q -= vec2(-dir.x * 0.18, 1.0) * 13.0 * f.z * w;
    // its key goes down a little, under and in front of the tip, and only the key: the black
    // rail below the keys' front edge stays where it is
    float dx = abs(p.x - tip.x);
    if (dx < 28.0 && p.y > tip.y - 10.0 && p.y < KEY_FRONT)
      q.y -= 3.5 * f.w * smoothstep(28.0, 16.0, dx) * smoothstep(KEY_FRONT, KEY_FRONT - 8.0, p.y);
  }

  // 2. the hammers: a struck head jumps up toward its string and falls back
  float strings = 0.0;
  if (p.y > 470.0 && p.y < 660.0) {
    for (int j = 0; j < 33; j++) {
      vec2 hm = uHammer[j];
      if (hm.y < 0.001) continue;
      float dx = abs(p.x - hm.x);
      if (dx < 8.0 && p.y > 590.0) q.y += 11.0 * hm.y * smoothstep(8.0, 4.5, dx);
      if (dx < 16.0 && p.y < 622.0) strings += hm.y * smoothstep(16.0, 0.0, dx) * smoothstep(470.0, 600.0, p.y);
    }
  }

  // 3. the bars: each stretched about its own centre line
  for (int b = 0; b < 13; b++) {
    vec4 bar = uBar[b];
    if (abs(p.x - bar.x) < bar.z + 3.0 && abs(p.y - bar.y) < 150.0) q.y = bar.y + (q.y - bar.y) / bar.w;
  }

  // 0. the hands, risen onto the keys while they play: each samples its hand from below, less
  // toward its cuff and nothing at it, so it stays on its arm; where a hand was and is no more,
  // what was behind it (the rail, the keys)
  vec2 handFrom = q;
  float handOver = 0.0;
  if (q.y > 790.0) {
    int h = q.x < 630.0 ? 0 : 1;
    vec2 lift = uHand[h];
    if (dot(lift, lift) > 0.0001) {
      float t = smoothstep(1.05, 1.9, sleeveOut(q, h));
      handFrom = q - lift * t;
      handOver = handCover(handFrom, h);
      if (handOver < 0.98 && handCover(q, h) > 0.02) q = behind(q, h);
    }
  }

  vec4 c = texture(uImage, q / uSize);
  if (handOver > 0.0) c = mix(c, texture(uImage, handFrom / uSize), handOver);

  // 4. the key under each finger, lit green where it shows, and the light under the finger
  for (int i = 0; i < 10; i++) {
    vec4 f = uFinger[i];
    if (f.w < 0.001) continue;
    vec2 tip = f.xy;
    float dx = abs(p.x - tip.x);
    if (dx < 30.0 && p.y > tip.y - 20.0 && p.y < KEY_FRONT) {
      vec3 col = c.rgb / max(c.a, 0.001);
      if (!skin(col) && luma(col) > 0.33) {
        float k = f.w * smoothstep(30.0, 17.0, dx);
        c.rgb = mix(c.rgb, c.rgb * vec3(0.8, 1.0, 0.78) + vec3(0.32, 0.9, 0.1) * 0.6 * c.a, k);
      }
    }
    vec2 r = (p - tip - vec2(0.0, 22.0)) / vec2(62.0, 40.0);
    c.rgb += vec3(0.45, 1.0, 0.18) * f.w * 0.26 * exp(-dot(r, r) * 2.2) * c.a * smoothstep(KEY_FRONT + 6.0, KEY_FRONT - 6.0, p.y);
  }

  // 5. the strings flash warm where the hammers strike
  c.rgb += vec3(1.0, 0.8, 0.42) * min(strings, 1.0) * 0.6 * c.a * smoothstep(0.06, 0.3, luma(c.rgb));

  // 6. the neon breathes with the 808 and flashes on the crash
  vec3 col = c.rgb / max(c.a, 0.001);
  float neon = smoothstep(0.42, 0.8, col.g) * step(col.r * 1.12, col.g) * step(col.b * 1.6, col.g);
  c.rgb = min(c.rgb + c.rgb * neon * (0.3 * uLow + 0.5 * uFlash), vec3(c.a));
  outColor = c;
}`;

/**
 * ⛔⛔ THE SCENE, from its music (`music.json`). `canvas`: the window's square, CSS px; `fit`: the
 * icon's share of it at rest.
 */
export function wavelyneScene(music, { canvas = 560, fit = 0.84 } = {}) {
  const beatMs = 60000 / music.bpm;
  const at = (beat) => music.leadInMs + beat * beatMs;
  const duration = Math.round(at(music.endBeat));
  const part = (id) => music.tracks.find((track) => track.id === id)?.notes ?? [];
  const piano = part('piano');

  const fingerWindows = Array.from({ length: 10 }, () => []);
  for (const note of piano) fingerWindows[fingerOf(note)].push([at(note.beat), at(note.beat + note.len)]);
  const hammerOf = hammerMap(piano);
  const hammerStarts = HAMMERS.map(() => []);
  for (const note of piano) hammerStarts[hammerOf.get(note.pitch)].push(at(note.beat));

  // ⛔⛔ The hands rise onto the keys before the first note and are back in the icon's pose by
  // the last frame (the owner: "you can move the hands a little").
  const firstDown = Math.min(...piano.map((note) => at(note.beat)));
  const lastUp = Math.max(...piano.map((note) => at(note.beat + note.len)));
  const back = Math.min(lastUp, duration - 180);
  const risen = (ms) =>
    ms <= back ? ease((ms - 40) / Math.max(1, firstDown - 60 - 40)) : 1 - ease((ms - back) / Math.max(1, duration - back));
  // ⚠ Exactly the icon's pose at rest (never −0).
  const handNow = (ms) => {
    const k = risen(ms);
    return LIFTS.map(([x, y]) => (k === 0 ? [0, 0] : [x * k, y * k]));
  };

  const hits = (id, scale = 1) => part(id).map((note) => [at(note.beat), (note.vel / 127) * scale]);
  const low = hits('808');
  const claps = [...hits('clap'), ...hits('snare', 0.7)];
  const hats = [...hits('hats'), ...hits('openhat')];
  const crashes = hits('crash');
  const pianoHits = piano.map((note) => [at(note.beat), note.vel / 127]);

  // the sparks: each piano note throws a few from its key, the same every launch
  const random = seeded(0x05c1);
  const throws = piano.map((note) => {
    const finger = fingerOf(note);
    const lift = LIFTS[finger < 5 ? 0 : 1];
    const tip = [TIPS[finger][0] + lift[0], TIPS[finger][1] + lift[1]];
    return {
      start: at(note.beat),
      sparks: Array.from({ length: 9 }, () => ({
        x: tip[0] + (random() - 0.5) * 34,
        y: tip[1] + 6 + random() * 16,
        vx: (random() - 0.5) * 260,
        vy: -(300 + random() * 420),
        life: 520 + random() * 520,
        size: 7 + random() * 9,
        warm: random(),
      })),
    };
  });

  // ⛔⛔ THE CAMERA STANDS STILL (the owner, 2026-11-17, having watched it: "i do not want a
  // closeup, only for the icon to stay the same size"; "do not do a closeup"). The icon is the
  // same size, in the same place, from the first frame to the last: no push-in, no pan, no tilt,
  // no pulse. Only what is in it moves. It fades in where it stands.
  const camera = (ms) => ({
    focus: [0.5, 0.5],
    scale: 1,
    tilt: 0,
    opacity: ease(ms / 420),
    edge: 0,
  });

  return {
    canvas,
    face: FACE,
    fit,
    duration,
    still: 0,
    shader: SHADER,
    /** The sound's beats, for a test: when each piano note starts, ms. */
    pianoStarts: piano.map((note) => at(note.beat)),
    frame(ms) {
      const hands = handNow(ms);
      // ⚠ A finger presses only as far as its hand is risen, and lets go a little ahead of it: as
      // the hands go back after the last chord, the fingers come off the keys first, never
      // pressing in front of the keys.
      const up = risen(ms) ** 2;
      const fingers = TIPS.map((tip, i) => {
        const [dx, dy] = hands[i < 5 ? 0 : 1];
        return [tip[0] + dx, tip[1] + dy, pressAt(fingerWindows[i], ms) * up, glowAt(fingerWindows[i], ms)];
      });
      const hammers = HAMMERS.map((x, j) => [x, liftAt(hammerStarts[j], ms)]);
      const lowNow = envelopeAt(low, ms, 220);
      const highNow = envelopeAt(hats, ms, 70);
      const midNow = envelopeAt(pianoHits, ms, 260);
      const clapNow = envelopeAt(claps, ms, 160);
      const flash = envelopeAt(crashes, ms, 380);
      const playing = ms > at(0) - 20 && ms < at(music.endBeat) ? 1 : 0;
      const settle = 1 - ease((ms - at(music.finalBeat + 1)) / Math.max(1, at(music.endBeat) - at(music.finalBeat + 1)));
      const bars = BARS.map(([x, y, half, out]) => {
        const drive = lowNow * (1 - out) * 0.9 + midNow * 0.35 + highNow * out * 0.9 + clapNow * 0.3;
        return [x, y, half, 1 + playing * Math.max(0, settle) * (drive * 0.42 - 0.08)];
      });
      const sparks = [];
      for (const thrown of throws) {
        const t = ms - thrown.start;
        if (t < 0 || t > 1100) continue;
        for (const spark of thrown.sparks) {
          if (t > spark.life) continue;
          const s = t / 1000;
          const fade = 1 - t / spark.life;
          sparks.push({
            x: spark.x + spark.vx * s,
            y: spark.y + spark.vy * s + 260 * s * s,
            size: spark.size * (0.6 + 0.4 * fade),
            alpha: fade * fade * 0.9,
            color: spark.warm > 0.7 ? [1, 0.86, 0.45] : [0.62, 1, 0.3],
          });
        }
      }
      const sweepIn = ms < 900 ? lerp(-0.4, 1.8, ease((ms - 80) / 760)) : -9;
      const sweepOut = ms > at(music.finalBeat + 0.6) ? lerp(-0.4, 1.8, ease((ms - at(music.finalBeat + 0.6)) / (at(music.endBeat) - at(music.finalBeat + 0.6)))) : -9;
      return {
        face: {
          uFinger: fingers,
          uWrist: WRISTS,
          uHand: hands,
          uSleeve: SLEEVES,
          uOutline: HANDS,
          uHammer: hammers,
          uBar: bars,
          uLow: lowNow,
          uFlash: flash,
        },
        sparks,
        camera: camera(ms),
        sweep: ms < 900 ? sweepIn : sweepOut,
        bloom: 0.28 + 0.22 * lowNow + 0.45 * flash + 0.08 * clapNow,
        bloomThreshold: 0.74 - 0.08 * flash,
      };
    },
  };
}
