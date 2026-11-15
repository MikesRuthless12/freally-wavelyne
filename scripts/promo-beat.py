"""
Freally Wavelyne - the promo stories' beat (TASK-679B; the owner, 2026-11-14:
*"ensure that you create a demo video like Freally MIDI Master just got done
doing for Wavelyne"*).
================================================================================
A dark trap beat written from code - classic synthesis only (sines, squares,
saws, noise, one-pole and biquad filters; no samples, no AI) - laid on a filmed
take's own clock. It is the clip's whole sound track: the take is the window's
pictures alone, and the app was muted while it was filmed (`scripts/showcase.mjs`).

  blender -b --factory-startup --python scripts/promo-beat.py -- \
      --score <take-score.json> --out <beat.wav>

**What plays when** is the score, written by `scripts/promo.mjs` from the take's
marks with `scripts/lib/promo-score.mjs` (held there by its tests): every hit,
chord, 808 note and lead phrase, the intro's filter sweep and where the 808
ducks under the kick. **How each sounds** is here. The kit is Freally Flipcopy's
promo beat (`art/blender/promo_beat.py`; owner 2026-10-11: a deep 808, a hard
punchy kick, metallic hats, no bell) made darker by Freally MIDI Master (its
`scripts/promo-beat.py`, 2026-10-12), with its legato synth lead (*"a synth lead
or something"*). Blender is a build tool here and never ships; its Python brings
numpy.
"""
import json
import math
import sys
import wave

import numpy as np

ARGS = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []


def arg(name, default=None):
    if "--" + name in ARGS:
        i = ARGS.index("--" + name)
        return ARGS[i + 1] if i + 1 < len(ARGS) else default
    return default


SR = 48000
RNG = np.random.default_rng(1404)          # seeded: the same beat every time


# ------------------------------------------------------------------ building blocks
def secs(n):
    return np.arange(n) / SR


def note(name):
    """'F1', 'Ab2', 'C#3' - equal temperament, A4 = 440."""
    steps = {"C": -9, "D": -7, "E": -5, "F": -4, "G": -2, "A": 0, "B": 2}
    letter, rest = name[0], name[1:]
    acc = 0
    while rest and rest[0] in "#b":
        acc += 1 if rest[0] == "#" else -1
        rest = rest[1:]
    return 440.0 * 2 ** ((steps[letter] + acc + 12 * (int(rest) - 4)) / 12)


def osc_sine(freq):
    return np.sin(2 * np.pi * np.cumsum(freq) / SR)


def one_pole_lp(x, cutoff):
    a = math.exp(-2 * math.pi * cutoff / SR)
    y = np.empty_like(x)
    acc = 0.0
    for i, v in enumerate(x):
        acc = (1 - a) * v + a * acc
        y[i] = acc
    return y


def sweep_lp(x, f_from, f_to, over):
    """Two one-poles (12 dB/oct) on stereo `x`, the cutoff gliding f_from -> f_to
    over its first `over` samples, then staying open."""
    k = np.minimum(np.arange(len(x)) / max(1, over), 1.0)
    a = np.exp(-2 * np.pi * f_from * (f_to / f_from) ** k / SR)
    y = np.empty_like(x)
    p1 = np.zeros(x.shape[1])
    p2 = np.zeros(x.shape[1])
    for i in range(len(x)):
        p1 = (1 - a[i]) * x[i] + a[i] * p1
        p2 = (1 - a[i]) * p1 + a[i] * p2
        y[i] = p2
    return y


def biquad(x, kind, f0, q=0.707):
    """RBJ cookbook biquad (lp, hp or a 0 dB band-pass) - for short sounds."""
    w0 = 2 * math.pi * f0 / SR
    alpha = math.sin(w0) / (2 * q)
    cw = math.cos(w0)
    if kind == "lp":
        b = [(1 - cw) / 2, 1 - cw, (1 - cw) / 2]
    elif kind == "hp":
        b = [(1 + cw) / 2, -(1 + cw), (1 + cw) / 2]
    else:
        b = [alpha, 0.0, -alpha]
    a0, a1, a2 = 1 + alpha, -2 * cw, 1 - alpha
    b0, b1, b2 = (v / a0 for v in b)
    a1, a2 = a1 / a0, a2 / a0
    y = np.empty_like(x)
    x1 = x2 = y1 = y2 = 0.0
    for i, v in enumerate(x):
        out = b0 * v + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2
        x2, x1, y2, y1 = x1, v, y1, out
        y[i] = out
    return y


def noise(n):
    return RNG.uniform(-1.0, 1.0, n)


def sat(x, drive):
    return np.tanh(drive * x) / math.tanh(drive)


def peak1(x):
    return x / (np.abs(x).max() + 1e-12)


def tail(x, seconds=0.015):
    """Every sound ends at zero: a short linear release over its last samples."""
    m = min(len(x), int(seconds * SR))
    x[-m:] *= np.linspace(1.0, 0.0, m)
    return x


# ------------------------------------------------------------------ the kit
def bass_808(f0, dur, f1=None, decay=1.8):
    """The deep 808: a clean sine held long under a low-passed driven copy (its
    odd harmonics are what a phone plays). Given `f1`, it slides there."""
    n = int((dur + 0.03) * SR)
    t = secs(n)
    f = np.full(n, f0)
    if f1:
        k = np.clip((t / dur - 0.3) / 0.45, 0, 1)
        f = f0 * (f1 / f0) ** (k * k * (3 - 2 * k))
    f = f * (1 + 0.3 * np.exp(-t / 0.03))
    sub = osc_sine(f)
    grit = one_pole_lp(np.tanh(3.4 * sub), 620)
    amp = np.minimum(t / 0.004, 1) * np.exp(-t / decay)
    amp *= np.clip((dur + 0.03 - t) / 0.03, 0, 1)
    return (sub + 0.5 * grit) * amp


def kick():
    n = int(0.34 * SR)
    t = secs(n)
    body = osc_sine(50 + 180 * np.exp(-t / 0.018))
    amp = np.where(t < 0.025, 1.0, np.exp(-(t - 0.025) / 0.08))
    click = biquad(noise(n) * np.exp(-t / 0.0015), "hp", 3000)
    blip = np.sin(2 * np.pi * 3800 * t) * np.exp(-t / 0.001)
    return tail(peak1(sat(body * amp + 0.55 * click + 0.35 * blip, 4.0)), 0.03)


HAT_HZ = (205.3, 304.4, 369.6, 522.7, 540.0, 800.0)          # the TR-808's six oscillators


def hat(open_=False, pitch=1.0):
    decay = 0.2 if open_ else 0.028
    n = int(min(decay * 6, 1.3) * SR)
    t = secs(n)
    sq = [np.sign(np.sin(2 * np.pi * f * pitch * t + RNG.uniform(0, 2 * np.pi))) for f in HAT_HZ]
    metal = 0.55 * sum(sq) / 6 + 0.45 * (sq[0] * sq[5] + sq[1] * sq[4] + sq[2] * sq[3]) / 3
    x = biquad(biquad(metal + 0.06 * noise(n), "bp", 9500 * pitch, q=1.1), "hp", 6500)
    x = x + 0.6 * biquad(x, "bp", 8300 * pitch, q=6)
    env = np.minimum(t / 0.0004, 1) * np.exp(-t / decay)
    return tail(peak1(x * env))


def clap():
    n = int(0.42 * SR)
    t = secs(n)
    env = np.zeros(n)
    for start in (0.0, 0.009, 0.018, 0.026):
        k = t >= start
        env[k] += np.exp(-(t[k] - start) / 0.007)
    env += 0.55 * np.exp(-t / 0.16) * (t >= 0.026)
    x = biquad(noise(n) * env, "bp", 1500, q=0.9)
    return tail(peak1(sat(1.8 * x, 1.4)))


def snare():
    n = int(0.26 * SR)
    t = secs(n)
    tone = osc_sine(185 * (1 + 0.4 * np.exp(-t / 0.01))) * np.exp(-t / 0.05)
    hiss = biquad(noise(n), "hp", 1800) * np.exp(-t / 0.07)
    return tail(peak1(sat(0.6 * tone + 0.9 * hiss, 2.0)))


def crash():
    n = int(2.2 * SR)
    t = secs(n)
    return tail(peak1(biquad(noise(n), "hp", 4500) * np.exp(-t / 0.55)), 0.2)


def pad(freqs, dur, cutoff=900):
    """Detuned saws, softened: the dark chord under everything."""
    n = int(dur * SR)
    t = secs(n)
    x = np.zeros(n)
    for f in freqs:
        for det in (-0.1, 0.0, 0.1):
            x += 2 * ((f * 2 ** (det / 12) * t) % 1.0) - 1
    x /= 3 * len(freqs)
    env = np.minimum(t / 0.35, 1) * np.clip((dur - t) / 0.25, 0, 1)
    return one_pole_lp(x * env, cutoff)


def lead_line(events, n):
    """The melody: one dark mono synth lead - two detuned saws and a sub sine,
    legato, gliding into a note that follows straight on, under a 2-pole
    low-pass that opens on each attack and settles warm, with a late vibrato.
    `events` are (start s, Hz, seconds) in time order; `n` samples, mono."""
    f = np.zeros(n)
    gate = np.zeros(n)
    since = np.full(n, 10.0)
    cut = np.full(n, 700.0)
    for k, (at, hz, length) in enumerate(events):
        i = int(at * SR)
        if i >= n:
            break
        nxt = events[k + 1][0] if k + 1 < len(events) else at + length + 1.0
        j = min(n, int(nxt * SR))
        if j <= 0:                                  # wholly before the take starts
            continue
        t = secs(j - i)[max(0, -i):]                # the intro's first bar can start early
        i = max(0, i)
        legato = i > 0 and k > 0 and abs(events[k - 1][0] + events[k - 1][2] - at) < 1e-3
        if legato:                                  # glide from the last note, 40 ms
            g = np.minimum(t / 0.04, 1)
            f[i:j] = f[i - 1] * (hz / f[i - 1]) ** (g * g * (3 - 2 * g))
        else:
            f[i:j] = hz
        held = length if abs(nxt - at - length) < 1e-3 else 0.9 * length
        gate[i:j] = t < held
        since[i:j] = t
        cut[i:j] = (650 + 2300 * np.exp(-t / 0.2)) * (hz / 350) ** 0.4
    f[f == 0] = events[0][1] if events else 220.0
    vib = 1 + 0.0035 * np.sin(2 * np.pi * 5.3 * secs(n)) * np.clip((since - 0.18) / 0.25, 0, 1)
    ph = np.cumsum(f * vib) / SR
    x = 0.42 * (2 * ((ph * 2 ** (0.08 / 12)) % 1.0) - 1) \
        + 0.42 * (2 * ((ph * 2 ** (-0.08 / 12) + 0.37) % 1.0) - 1) \
        + 0.45 * np.sin(np.pi * ph)
    # the amp follows the gate (6 ms up, 140 ms down) and the filter moves with it
    up, down = 1 - math.exp(-1 / (0.006 * SR)), 1 - math.exp(-1 / (0.14 * SR))
    a = np.exp(-2 * np.pi * np.minimum(cut, 0.45 * SR) / SR).tolist()
    xs, gs = x.tolist(), gate.tolist()
    y = [0.0] * n
    env = p1 = p2 = 0.0
    for i in range(n):
        env += (gs[i] - env) * (up if gs[i] > env else down)
        p1 = (1 - a[i]) * xs[i] + a[i] * p1
        p2 = (1 - a[i]) * p1 + a[i] * p2
        y[i] = p2 * env
    return sat(np.array(y), 1.4)


def wide(mono, s16):
    """The lead's space, all delays: a Haas spread, a dotted-eighth ping-pong
    and a few short room taps - softened so the repeats sit behind it."""
    n = len(mono)
    out = np.zeros((n, 2))

    def at(x, seconds):
        d = int(seconds * SR)
        return np.concatenate([np.zeros(d), x[: n - d]]) if d < n else np.zeros(n)

    soft = np.convolve(mono, np.ones(6) / 6, mode="same")
    out[:, 0] += mono
    out[:, 1] += at(mono, 0.011)
    for k in range(1, 4):                               # ping-pong, 3 sixteenths apart
        side = k % 2
        out[:, side] += 0.42 ** k * at(soft, 3 * s16 * k)
    for k, d in enumerate((0.029, 0.041, 0.053, 0.067, 0.083)):
        out[:, k % 2] += 0.16 * 0.8 ** k * at(soft, d)
    return out


def riser(dur):
    n = int(dur * SR)
    k = secs(n) / dur
    x = np.zeros(n)
    bands = [300, 700, 1500, 3200, 6500]
    for i, f in enumerate(bands):
        x += biquad(noise(n), "bp", f, q=1.4) * np.clip(1 - abs(k * (len(bands) - 1) - i), 0, 1)
    x += 0.25 * osc_sine(180 * 2 ** (3 * k))
    return peak1(x * k ** 1.6)


# ------------------------------------------------------------------ the score, played
def place(buf, sound, at, gain=1.0, pan=0.0):
    i = int(round(at * SR))
    if i >= len(buf) or i + len(sound) <= 0:
        return
    s = sound[max(0, -i):]
    i = max(0, i)
    s = s[: len(buf) - i]
    left, right = math.cos((pan + 1) * math.pi / 4), math.sin((pan + 1) * math.pi / 4)
    buf[i:i + len(s), 0] += s * gain * left * math.sqrt(2)
    buf[i:i + len(s), 1] += s * gain * right * math.sqrt(2)


def sound_of(hit, kit):
    """One hit of the score as samples: the kit's one-shots made once, the rest per hit."""
    kind = hit["sound"]
    if kind in kit:
        return kit[kind]
    if kind == "pad":
        return pad([note(n) for n in hit["notes"]], hit["length"], hit.get("cutoff", 900))
    if kind == "808":
        slide = hit.get("slideTo")
        return bass_808(note(hit["note"]), hit["length"], note(slide) if slide else None,
                        hit.get("decay", 1.8))
    if kind == "riser":
        return riser(hit["length"])
    raise SystemExit(f"promo-beat: the score asks for a sound this kit has not got: {kind}")


def beat(score):
    seconds = float(score["seconds"])
    s16 = 60.0 / float(score["bpm"]) / 4
    n = int(seconds * SR)
    buses = {name: np.zeros((n, 2)) for name in ("drums", "bass", "keys", "intro", "lead")}
    kit = {"kick": kick(), "clap": clap(), "snare": snare(), "crash": crash(),
           "hat": hat(), "hatUp": hat(pitch=1.12), "openHat": hat(open_=True)}

    for hit in score["hits"]:
        place(buses[hit["bus"]], sound_of(hit, kit), hit["at"], hit["gain"], hit.get("pan", 0.0))
    for phrase in score["phrases"]:
        events = [(e["at"], note(e["note"]), e["length"]) for e in phrase["notes"]]
        if events:
            buses[phrase["bus"]] += phrase["gain"] * wide(lead_line(events, n), s16)

    # the intro under its filter, opening from the take's start to the build
    sweep = score["sweep"]
    buses["keys"] += sweep_lp(buses["intro"], sweep["from"], sweep["to"], int(sweep["over"] * SR))

    # the 808 gets out of the kick's way: ducked under each, for ~0.1 s
    duck = np.ones(n)
    for tk in score["duck"]:
        i = int(tk * SR)
        m = min(n - i, int(0.25 * SR))
        if m > 0:
            duck[i:i + m] = np.minimum(duck[i:i + m], 1 - 0.65 * np.exp(-np.arange(m) / (0.045 * SR)))
    buses["bass"] *= duck[:, None]

    music = 1.0 * buses["drums"] + 0.95 * buses["bass"] + 0.5 * buses["keys"] + 0.55 * buses["lead"]
    music = sat(peak1(music) * 1.3, 1.6)                        # glued, loud
    fade = int(0.8 * SR)
    music[-fade:] *= np.linspace(1, 0, fade)[:, None] ** 1.5
    return music


def write_wav(path, stereo):
    pcm = (np.clip(stereo, -1.0, 1.0) * 32767.0).astype("<i2")
    with wave.open(path, "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(pcm.tobytes())


def main():
    path, out = arg("score"), arg("out")
    if not (path and out):
        raise SystemExit("promo-beat: --score <take-score.json> --out <beat.wav>")
    with open(path, encoding="utf-8") as f:
        score = json.load(f)
    if score.get("version") != 1:
        raise SystemExit(f"promo-beat: {path} is a score this script cannot read")
    music = peak1(beat(score)) * 0.89                           # -1 dBFS
    write_wav(out, music)
    rms = 20 * math.log10(math.sqrt(float(np.mean(np.square(music)))) + 1e-12)
    print("PROMO_BEAT", out, f"{score['seconds']:.2f} s", f"drop {score['drop']:.2f} s",
          f"{score['bpm']:g} BPM", f"{rms:.1f} dB RMS")


main()
