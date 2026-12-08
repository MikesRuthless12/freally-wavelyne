"""
Freally Wavelyne - a promo clip's picture and sound, put together.
===================================================================
TASK-679B's third stage (Freally MIDI Master's `scripts/promo-mux.py`, ported;
its shape is Freally Flipcopy's `art/blender/promo_composite.py`). The filmed
take (`npm run showcase -- promo`: a VP8 WebM of the real release window, which
carries no sound of its own) fitted into a 1920 x 1080 frame over a flat ground,
with the beat under it (`scripts/promo-beat.py`), encoded to VP9 + Opus 192k in a
WebM at 30 fps in Blender's video sequencer. (H.264 and AAC until 2026-12-07: both
need paid patent-pool licences, and VP9 and Opus are licensed royalty-free to
everyone; c5 of M12-M14's legal check.) Blender carries its own FFmpeg, so nothing
else needs installing; it is a build tool here and never ships.

  blender -b --factory-startup --python scripts/promo-mux.py -- --video <take.webm>
      --audio <beat.wav> --out <clip.webm> [--bg "#0b0e0b"] [--fps 30]
"""
import sys

import bpy

ARGS = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []


def arg(name, default=None):
    if "--" + name in ARGS:
        i = ARGS.index("--" + name)
        return ARGS[i + 1] if i + 1 < len(ARGS) else default
    return default


def srgb(hex_):
    h = hex_.lstrip("#")
    return tuple(int(h[i:i + 2], 16) / 255 for i in (0, 2, 4))


def strips_of(sc):
    ed = sc.sequence_editor_create()
    return ed.strips if hasattr(ed, "strips") else ed.sequences      # 4.4+ renamed it


def new_effect(strips, name, kind, channel, length):
    try:
        return strips.new_effect(name=name, type=kind, channel=channel, frame_start=1,
                                 frame_end=1 + length)
    except TypeError:
        return strips.new_effect(name=name, type=kind, channel=channel, frame_start=1,
                                 length=length)


def main():
    video, audio, out = arg("video"), arg("audio"), arg("out")
    if not (video and audio and out):
        raise SystemExit("promo-mux: --video <take.webm> --audio <beat.wav> --out <clip.webm>")
    fps = int(arg("fps", 30))
    sc = bpy.context.scene
    # The size before the strip: a movie strip is fitted to the scene's size when it is made.
    sc.render.resolution_x, sc.render.resolution_y = 1920, 1080
    sc.render.resolution_percentage = 100
    sc.render.fps = fps
    sc.display_settings.display_device = "sRGB"
    sc.view_settings.view_transform = "Standard"
    sc.view_settings.look = "None"
    try:
        sc.sequencer_colorspace_settings.name = "sRGB"
    except Exception:
        pass
    sc.render.use_sequencer = True
    sc.render.use_compositing = False

    strips = strips_of(sc)
    take = strips.new_movie(name="Take", filepath=video, channel=2, frame_start=1,
                            fit_method="FIT")
    length = take.frame_final_duration
    ground = new_effect(strips, "Ground", "COLOR", 1, length)
    ground.color = srgb(arg("bg", "#0b0e0b"))
    strips.new_sound(name="Beat", filepath=audio, channel=3, frame_start=1)
    sc.frame_start, sc.frame_end = 1, length

    s = sc.render.image_settings
    if hasattr(s, "media_type"):
        s.media_type = "VIDEO"
    s.file_format = "FFMPEG"
    f = sc.render.ffmpeg
    f.format = "WEBM"
    f.codec = "WEBM"  # VP9 in Blender's FFmpeg settings
    f.constant_rate_factor = "HIGH"
    f.ffmpeg_preset = "GOOD"
    f.audio_codec = "OPUS"
    f.audio_bitrate = 192
    f.audio_channels = "STEREO"
    f.audio_mixrate = 48000
    sc.render.filepath = out
    bpy.ops.render.render(animation=True)
    print("PROMO_MUX", out, f"{length} frames at {fps} fps")


main()
