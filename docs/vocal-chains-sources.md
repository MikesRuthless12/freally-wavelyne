# The vocal chains' sources (TASK-679H)

The shelf's vocal chains (`crates/wavelyne-app/src/vocal_chains.rs`) set every figure from the ranges
below: published guidance from mix engineers, makers' guides and teaching pages, read on 2026-11-18.
⛔ The settings and the techniques are facts; no company's preset names or files are used.

Each row names a control the chains set (`device.control`, as `the_sources_cover_every_setting` reads
it), the range the chains keep to, and where the range comes from.

## Equalisation (`eq`)

| Control | The chains' range | Sources |
|---|---|---|
| `eq.shape1`, `eq.freq1` | A low cut at 70–150 Hz on a voice (120–250 Hz on doubles and stacks, so the lead keeps the low end); 300–500 Hz for a telephone, radio or megaphone | High-pass at 80–100 Hz, higher (≈120 Hz) for thin voices: [Vocalfy](https://vocalfy.com/blog/how-to-eq-vocals/), [RYSUP](https://rysupaudio.com/blogs/news/how-to-eq-vocals), [Violet Recording](https://violetrecording.com/how-to-eq-vocals/); telephone band below ≈300 Hz cut: [Audacity forum](https://forum.audacityteam.org/t/telephone-equalization-effect/50827), [pastpaperhero](https://www.pastpaperhero.com/resources/edexcel-a-level-music-technology-9mt0-effects-processing-telephone-effect) |
| `eq.shape2`, `eq.freq2`, `eq.gain2`, `eq.q2` | A broad cut of 1.5–4 dB at 250–500 Hz (the mud) | Mud and boxiness at 200–400 Hz, cut 2–4 dB: [Vocalfy](https://vocalfy.com/best-eq-settings-for-vocals-complete-guide), [Violet Recording](https://violetrecording.com/how-to-fix-muddy-vocals/), [Orphiq](https://orphiq.com/resources/vocal-eq-cheat-sheet) |
| `eq.shape3`, `eq.freq3`, `eq.gain3`, `eq.q3` | Presence +1–4 dB at 2.5–5 kHz (a cut of 1–2 dB there on backing voices, so they sit behind the lead); the telephone's and radio's +5–8 dB at 1.5–2 kHz | Presence at 3–5 kHz, +2–4 dB, more sounds harsh: [Vocalfy](https://vocalfy.com/blog/how-to-eq-vocals/), [RYSUP](https://rysupaudio.com/blogs/news/how-to-eq-vocals); contrast between lead and harmony: [iZotope](https://www.izotope.com/en/learn/tips-to-process-backing-vocals); telephone mid lift 1–3 kHz: [recording.org](https://recording.org/comment/telephone-mic-telephone-effect) |
| `eq.shape4`, `eq.freq4`, `eq.gain4` | Air: a high shelf +1–4 dB from 9–14 kHz; or a high cut at 3.4–10 kHz (telephone 3.4 kHz, radio 4.5 kHz, lo-fi and tape 5–10 kHz) | High shelf +1–3 dB from 10–12 kHz: [Vocalfy](https://vocalfy.com/blog/how-to-eq-vocals/), [Mixing Vocals cheat sheet](https://mixinggpt.com/blog/mixing-vocals-cheat-sheet-eq-compression-effects); telephone band to ≈3–3.4 kHz: [Audacity forum](https://forum.audacityteam.org/t/telephone-equalization-effect/50827), [pastpaperhero](https://www.pastpaperhero.com/resources/edexcel-a-level-music-technology-9mt0-effects-processing-telephone-effect) |

## De-essing (`de_esser`)

| Control | The chains' range | Sources |
|---|---|---|
| `de_esser.frequency` | 5.5–8 kHz (lower for low voices, 8 kHz for a whisper) | Sibilance mostly at 5–8 kHz, male ≈5–6, female ≈7–8: [Unison](https://unison.audio/what-is-a-de-esser/), [Splice](https://splice.com/blog/?p=23640), [Apple Logic Pro support](https://support.apple.com/en-in/102006) |
| `de_esser.range` | 4–9 dB | 3–8 dB of reduction suffices: [Unison](https://unison.audio/de-essing/); light de-essing, a lisp when overdone: [MasteringBOX](https://www.masteringbox.com/learn/podcast-mastering) |
| `de_esser.threshold` | −26 to −30 dB (triggering on the peaks only) | Around −18 to −20 dB on a typical recording, only on peaks: [Unison](https://unison.audio/de-essing/), [Antares](https://www.antarestech.com/blog/what-is-a-de-esser-how-it-works-and-how-to-use-one-on-vocals) |
| `de_esser.mode`, `de_esser.detection` | Split band, the voice detector | Split-band de-essing leaves the rest of the voice untouched: [Unison](https://unison.audio/what-is-a-de-esser/) |

## Compression (`compressor`)

| Control | The chains' range | Sources |
|---|---|---|
| `compressor.ratio` | The first stage 4:1–12:1 (rap and rock), the levelling stage 2:1–3:1; speech 2.5:1–4:1 | Rap 4:1–8:1, up to 10:1: [Hornet Plugins](https://www.hornetplugins.com/how-to-set-attack-and-release-when-compressing-rap-vocals/), [Music Guy Mixing](https://www.musicguymixing.com/?p=3233); 1176 8:1 up to all-buttons, before an LA-2A: [Sound On Sound](https://www.soundonsound.com/techniques/multi-stage-compression); podcasts 3:1–4:1: [MasteringBOX](https://www.masteringbox.com/learn/podcast-mastering), [Violet Recording](https://violetrecording.com/how-to-mix-a-podcast/) |
| `compressor.attack` | 1–5 ms on the fast stage, 10–20 ms on the levelling one | 1–3 ms to catch transients, or 10–30 ms to keep consonants: [Hornet Plugins](https://www.hornetplugins.com/how-to-set-attack-and-release-when-compressing-rap-vocals/), [Music Guy Mixing](https://www.musicguymixing.com/compressor-settings-for-vocals/) |
| `compressor.release` | 50–80 ms on the fast stage; 150–300 ms levelling | ≈50 ms for rap vocals: [Music Guy Mixing](https://www.musicguymixing.com/?p=3233), [eMastered](https://emastered.com/blog/compression-settings-for-vocals) |
| `compressor.threshold` | −14 to −24 dB (set for 3–6 dB of reduction on the peaks of a −18 dBFS voice) | 3–6 dB of gain reduction on the peaks; a copied threshold is meaningless at another level: [Unison](https://unison.audio/vocal-compressor-settings/), [Splice](https://splice.com/blog/?p=9294) |
| `compressor.makeup` | +1–7 dB, back to the dry level | Make up what the reduction took: [MasteringTheMix](https://masteringthemix.com/blogs/learn/how-to-compress-vocals-for-professional-results) |
| `compressor.cell` | FET first, optical second; VCA for clean speech | The faster compressor first, its threshold higher: [Sound On Sound](https://www.soundonsound.com/techniques/multi-stage-compression), [Sage Audio](https://www.sageaudio.com/articles/how-to-stack-compression), [UA on the 1176 and LA-2A](https://www.uaudio.com/blogs/ua/uad-spotlight-ua-1176-la-2a) |

## Saturation (`tube_saturator`)

| Control | The chains' range | Sources |
|---|---|---|
| `tube_saturator.drive` | 3–6 dB on a lead (8–12 dB on gritty, lo-fi and ad-lib voices; up to 20 dB on a megaphone) | Keep the drive low on a lead: [Unison](https://unison.audio/saturation-effects/), [Waves](https://www.waves.com/subtle-ways-to-use-distortion-in-your-mixes); push further for effect voices: [Violet Recording](https://violetrecording.com/how-to-use-saturation-in-a-mix/) |
| `tube_saturator.mix` | 20–50 % (60–80 % on effect voices) | Blend 30–50 % wet: [Violet Recording](https://violetrecording.com/how-to-use-saturation-in-a-mix/), [iZotope Nectar's saturation](https://help.izotope.com/nectar2/content/nectar%202%20help%20documentation/saturation%20module.htm) |
| `tube_saturator.auto_gain` | On | Saturation raises the loudness: match it: [Violet Recording](https://violetrecording.com/how-to-use-saturation-in-a-mix/) |

## Doubling (`doubler`)

| Control | The chains' range | Sources |
|---|---|---|
| `doubler.voices`, `doubler.detune`, `doubler.delay`, `doubler.spread`, `doubler.mix` | 2–4 voices, 8–20 cents, 15–30 ms apart, spread wide (80–100 %), 25–60 % on a lead's thickening, 100 % on a double track | Doubles panned hard, under the lead: [Audient](https://audient.com/tutorial/producing-vocal-layers-ad-libs-and-backing-vocals/), [Music Guy Mixing](https://www.musicguymixing.com/panning-backing-vocals/); delays under ≈40 ms double: [LEWITT](https://lewitt-audio.com/blog/5-tips-for-vocal-delay) |

## Delay (`delay`)

| Control | The chains' range | Sources |
|---|---|---|
| `delay.sync`, `delay.time` | Slapback 90–180 ms free (one repeat); throws on the quarter, the eighth, the dotted eighth or quarter | Slapback 80–120 ms, one repeat: [Waves](https://www.waves.com/tips-for-mixing-with-slap-delay), [Music Guy Mixing](https://www.musicguymixing.com/?p=3095), [MusicRadar](https://www.musicradar.com/how-to/short-delays); tempo-synced vocal delays: [Beat Kitchen](https://beatkitchen.io/guides/mixing-masterclass/08-delay-and-time-based-effects/), [Violet Recording](https://violetrecording.com/how-to-use-delay-on-vocals/) |
| `delay.feedback` | 0 % on a slap; 10–45 % on a throw | One repeat, no feedback on a slap: [Waves](https://www.waves.com/tips-for-mixing-with-slap-delay) |
| `delay.mix` | 6–35 % as an insert | Blend it low, judged in the mix: [LEWITT](https://lewitt-audio.com/blog/5-tips-for-vocal-delay), [SonicScoop](https://sonicscoop.com/?p=37681) |
| `delay.low_cut`, `delay.high_cut` | Repeats cut below 200–400 Hz and above 3.5–6 kHz | Filter the echoes so they sit behind the voice: [Violet Recording](https://violetrecording.com/how-to-add-delay-to-vocals/), [RYSUP](https://rysupaudio.com/blogs/news/how-to-use-delay-on-vocals) |

## Reverb (`plate`)

| Control | The chains' range | Sources |
|---|---|---|
| `plate.decay` | 0.9–2.2 s on pop, rap and rock leads; 2.4–3.6 s on ballads, choirs and pads; 4.5 s for a washed effect | Pop plate 1.2–1.8 s, longer for ballads: [UA](https://uaudio.com/blogs/ua/how-to-use-reverb-on-vocals), [Sage Audio](https://www.sageaudio.com/articles/top-10-vocal-reverb-tips), [Sonarworks](https://www.sonarworks.com/blog/learn/quick-tips-reverb-for-edm-and-pop) |
| `plate.predelay` | 20–50 ms (60 ms washed) | Pre-delay 20–40 ms keeps the words clear: [UA](https://www.uaudio.com/blogs/ua/peter-mokran-vocal-preset-uad-pure-plate), [CD Baby DIY Musician](https://diymusician.cdbaby.com/musician-tips/timing-vocal-reverb/) |
| `plate.mix` | 6–35 % as an insert | Reverb on a send at 100 % wet is the usual routing; as an insert, a little: [Violet Recording](https://violetrecording.com/how-to-add-reverb-to-vocals/) |
| `plate.low_cut`, `plate.high_cut` | Lows cut at 150–300 Hz, highs at 5–8 kHz | High-pass the reverb ≈200 Hz, roll off above 8–10 kHz: [Sage Audio](https://www.sageaudio.com/articles/top-10-vocal-reverb-tips), [reverb.com](https://reverb.com/news/how-to-use-reverb-plugins-on-your-vocal-tracks) |

## Loudness (`limiter`)

| Control | The chains' range | Sources |
|---|---|---|
| `limiter.ceiling`, `limiter.gain` | Last in every chain: a −1 dBTP ceiling catching the peaks the compressors let through, no gain (1–3 dB of reduction at most, on the peaks alone); on spoken word 3–5 dB in, toward −16 LUFS | A light limiter last in a vocal chain, peak protection only: [Waves](https://www.waves.com/control-peaks-boost-loudness-vocal-limiting-explained), [RYSUP](https://rysupaudio.com/blogs/news/how-to-use-limiter-on-vocals), [Slate Digital](https://slatedigital.com/how-to-build-the-perfect-vocal-chain-with-plugins/); −16 LUFS integrated (stereo), true peak ≤ −1 dBTP: [MasteringBOX](https://www.masteringbox.com/learn/podcast-mastering), [Violet Recording](https://violetrecording.com/how-to-master-a-podcast/), [Sage Audio](https://sageaudio.com/articles/mastering-dialogue-for-podcasts) |
