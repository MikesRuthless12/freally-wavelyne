"""
Freally Wavelyne - one frame of a clip, zoomed on a point: to look at a detail.
================================================================================
Freally MIDI Master's tool (2026-11-14), ported for TASK-679B's check, *"each
clip watched frame by frame at its marks"*: where the drawn hand landed, whether
a caption is cut off, what a face's picture shows at the drop.

  blender --background --factory-startup --python scripts/crop-frame.py -- \
      <clip.mp4> <out.png> <seconds> <cx> <cy> <zoom>

`cx` and `cy` are shares of the frame, `cy` from the top. The sequencer ignores
a render border, so the strip itself is scaled and moved to put that point in
the middle.
"""
import sys

import bpy

argv = sys.argv[sys.argv.index("--") + 1:]
src, out, at = argv[0], argv[1], float(argv[2])
cx, cy, zoom = float(argv[3]), float(argv[4]), float(argv[5])

W, H = 1920, 1080
sc = bpy.context.scene
sc.display_settings.display_device = "sRGB"
sc.view_settings.view_transform = "Standard"
sc.view_settings.look = "None"
sc.render.use_sequencer = True
sc.render.use_compositing = False
sc.render.resolution_x, sc.render.resolution_y = W, H
sc.render.resolution_percentage = 100
ed = sc.sequence_editor_create()
strips = ed.strips if hasattr(ed, "strips") else ed.sequences      # 4.4+ renamed it
clip = strips.new_movie(name="Clip", filepath=src, channel=1, frame_start=1, fit_method="FIT")
fps = float(getattr(clip, "fps", 30) or 30)
t = clip.transform
t.scale_x = t.scale_y = zoom
t.offset_x = (0.5 - cx) * W * zoom
t.offset_y = (cy - 0.5) * H * zoom
sc.frame_set(1 + int(at * fps))
s = sc.render.image_settings
if hasattr(s, "media_type"):
    s.media_type = "IMAGE"
s.file_format = "PNG"
sc.render.filepath = out
bpy.ops.render.render(write_still=True)
print("CROP", out)
