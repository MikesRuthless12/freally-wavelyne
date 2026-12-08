"""
Freally Wavelyne - a promo clip's frames around its drop, for the GIF.
=======================================================================
Freally MIDI Master's tool (2026-11-14), ported for TASK-679B (*"GIFs of each
clip's opening as well, where the tools allow"*). Blender decodes the finished
H.264 with its own FFmpeg; the colour handling is `scripts/promo-mux.py`'s, so
the frames are the clip's own colours. `scripts/gif-write.mjs` writes the GIF.
`npm run promo` runs both, per clip:

  blender --background --factory-startup --python scripts/gif-frames.py -- \
      <clip.webm> <out dir> 12 960 15 BMP <drop - 2 s>

  <clip.webm> <out dir> <seconds> <width> <fps> [BMP|PNG] [start seconds]
"""
import sys

import bpy

argv = sys.argv[sys.argv.index("--") + 1:]
src, out_dir, seconds, width, fps = argv[0], argv[1], float(argv[2]), int(argv[3]), float(argv[4])
file_format = argv[5] if len(argv) > 5 else "BMP"
start_s = float(argv[6]) if len(argv) > 6 else 0.0

sc = bpy.context.scene
sc.display_settings.display_device = "sRGB"
sc.view_settings.view_transform = "Standard"
sc.view_settings.look = "None"
try:
    sc.sequencer_colorspace_settings.name = "sRGB"
except Exception:
    pass
sc.render.use_sequencer = True
sc.render.use_compositing = False

# The size BEFORE the strip: a movie strip is fitted to the scene's size when it
# is made, and set after, the frames were the middle of the clip at full size
# (MIDI Master's fix, 2026-11-14).
sc.render.resolution_x = width
sc.render.resolution_y = round(width * 9 / 16 / 2) * 2
sc.render.resolution_percentage = 100

ed = sc.sequence_editor_create()
strips = ed.strips if hasattr(ed, "strips") else ed.sequences      # 4.4+ renamed it
clip = strips.new_movie(name="Clip", filepath=src, channel=1, frame_start=1, fit_method="FIT")
src_fps = float(getattr(clip, "fps", 30) or 30)

sc.render.fps = round(src_fps)
sc.frame_start = 1 + int(start_s * src_fps)
sc.frame_end = min(clip.frame_final_duration, sc.frame_start - 1 + int(seconds * src_fps))
sc.frame_step = max(1, round(src_fps / fps))

s = sc.render.image_settings
if hasattr(s, "media_type"):
    s.media_type = "IMAGE"
s.file_format = file_format
s.color_mode = "RGB"
sc.render.filepath = out_dir.rstrip("/\\") + "/f_"
bpy.ops.render.render(animation=True)
print("GIF_FRAMES", sc.frame_start, sc.frame_end, sc.frame_step, src_fps)
