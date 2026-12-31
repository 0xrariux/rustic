"""Run under Blender on the saved file. No render, network or file changes."""
from pathlib import Path
import runpy
import struct
import xml.etree.ElementTree as ET

import bpy
import numpy as np
from bpy_extras.object_utils import world_to_camera_view

HERE = Path(__file__).resolve().parent
ASSETS = HERE.parents[1] / 'assets/brand'
gen = runpy.run_path(str(HERE/'build_logo.py'))
gen["inspect"]()
logo, card = bpy.data.scenes
assert [s.name for s in bpy.data.scenes] == ['01 · Monogram','02 · Social card']
assert not bpy.utils.blend_paths(packed=False)
assert not bpy.utils.blend_paths(absolute=False, packed=False)
assert all(f.filepath.startswith("//fonts/") for f in bpy.data.fonts if f.packed_file)
assert len([f for f in bpy.data.fonts if f.packed_file]) == 2
assert all(s.render.engine == 'CYCLES' and s.display_settings.display_device == 'sRGB'
           for s in (logo, card))
assert len([o for o in logo.objects if o.type=='MESH'])==2
for name, path in zip(("Bowl and leg","Chevron stem"),gen["PATHS"]):
    o = logo.objects[name]
    assert card.objects[name] == o
    pts = gen["contour"](path)
    assert len(o.data.vertices)==len(pts)*2
    for v in o.data.vertices:
        x,y = pts[v.index%len(pts)]
        assert abs(v.co.x-x)+abs(v.co.y-y)+abs(abs(v.co.z)-.82)<1e-5
    assert abs(o.modifiers[0].width-.095)<1e-6 and o.modifiers[0].segments==5
assert {o.data.body for o in card.objects if o.type=='FONT'}=={
    "Rustic", "v0.1.0", "Embeddable scripting for Rust"}
bpy.context.window.scene = card
bpy.context.view_layer.update()
for obj in card.objects:
    if obj.type not in ('MESH','FONT') or obj.name=='Graphite':
        continue
    pts = [world_to_camera_view(card, card.camera, obj.matrix_world @ v.co)
           for v in obj.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh().vertices]
    left = min(p.x for p in pts)*1280
    right = (1-max(p.x for p in pts))*1280
    bottom = min(p.y for p in pts)*640
    top = (1-max(p.y for p in pts))*640
    print(obj.name,"minimum card margin",round(min(left,right,bottom,top),1))
    assert min(left,right,bottom,top)>=64
for filename, expected in [('rustic.png',(1024,1024,8,6)),('rustic-social.png',(1280,640,8,2))]:
    file=ASSETS/filename
    assert struct.unpack('>IIBB',file.read_bytes()[16:26])==expected
    image=bpy.data.images.load(str(file))
    pixels=np.empty(len(image.pixels),dtype=np.float32)
    image.pixels.foreach_get(pixels)
    alpha=pixels.reshape(image.size[1],image.size[0],4)[:,:,3]
    if filename=='rustic.png':
        assert max(alpha[:32].max(),alpha[-32:].max(),alpha[:,:32].max(),alpha[:,-32:].max())==0
        assert .36<(alpha>.5).mean()<.55
        assert alpha[650,420]==0 and alpha[810,420]==1
    else:
        assert file.stat().st_size < 1_000_000 and alpha.min()==1
    print(filename, expected, file.stat().st_size,"bytes")
svg=ET.parse(ASSETS/'rustic.svg').getroot()
assert svg.attrib=={'viewBox':'0 0 100 100','fill':'#ED5B25'}
assert [p.attrib for p in svg]==[{'d':d} for d in gen["PATHS"]]
assert all(p.tag=='{http://www.w3.org/2000/svg}path' and len(p)==0 for p in svg)
print("Brand checks passed")
