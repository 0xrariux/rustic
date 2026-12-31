"""Rebuild Rustic's editable mark and social card in Blender 5.3, without add-ons."""
import math
import re
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PREVIEW = "--preview" in sys.argv
DEST = ROOT / ("target/brand-preview" if PREVIEW else "assets/brand")
DEST.mkdir(parents=True, exist_ok=True)
PATHS = (
    "M8 6 L58 6 C78 6 90 17 90 35 C90 48 83 57 71 61 L94 94 L67 94 "
    "L32 44 L57 44 C64 44 68 41 68 35 C68 29 64 26 57 26 L8 26 Z",
    "M8 33 L17 33 L31 53 L31 94 L8 94 L8 75 L21 56 L8 38 Z",
)
CAM = Vector((6.3, -7.3, 36))
Z = CAM.normalized()
X = Vector((0, 1, 0)).cross(Z).normalized()
Y = Z.cross(X)
FRAME = Matrix((X, Y, Z)).transposed()
CARD_SCALE = 24.0
PIXEL = CARD_SCALE / 1280


def rgba(code):
    def linear(channel):
        v = channel / 255
        return v / 12.92 if v <= .04045 else ((v + .055) / 1.055) ** 2.4
    return (*(linear(n) for n in bytes.fromhex(code)), 1.0)


def contour(path):
    tokens = iter(re.findall(r"[MLCZ]|\d+", path))
    def point():
        return Vector(((float(next(tokens)) - 50) / 10, (50 - float(next(tokens))) / 10))
    pts = []
    for op in tokens:
        if op in ("M", "L"):
            pts.append(point())
        elif op == "C":
            a, b, c, d = pts[-1], point(), point(), point()
            for j in range(1, 33):
                t = j / 32
                u = 1 - t
                pts.append(u**3*a + 3*u*u*t*b + 3*u*t*t*c + t**3*d)
        else:
            assert op == "Z"
    if sum(pts[i-1].cross(p) for i, p in enumerate(pts)) < 0:
        pts.reverse()
    return pts


def node(mat, kind, pos):
    n = mat.node_tree.nodes.new(kind)
    n.location = pos
    return n


def material(name):
    mat = bpy.data.materials.new(name)
    mat.node_tree.nodes.clear()
    node(mat, "ShaderNodeOutputMaterial", (600, 0))
    return mat


def link(mat, start, end):
    mat.node_tree.links.new(start, end)


def ramp(mat, source, stops):
    r = node(mat, "ShaderNodeValToRGB", (-50, 0))
    r.color_ramp.interpolation = 'EASE'
    r.color_ramp.elements.remove(r.color_ramp.elements[1])
    for i, (p, col) in enumerate(stops):
        element = r.color_ramp.elements.new(p) if i else r.color_ramp.elements[0]
        element.position = p
        element.color = rgba(col)
    link(mat, source, r.inputs['Fac'])
    return r.outputs[0]


def copper(name, palette):
    mat = material(name)
    mat.diffuse_color = rgba(palette[1])
    tc = node(mat, 'ShaderNodeTexCoord', (-770, 0))
    sep = node(mat, 'ShaderNodeSeparateXYZ', (-565, 0))
    # Object space keeps the gradient aligned across the two solids.
    link(mat, tc.outputs['Object'], sep.inputs[0])
    remap = node(mat, 'ShaderNodeMapRange', (-355, 0))
    remap.inputs['From Min'].default_value = -4.4
    remap.inputs['From Max'].default_value = 4.4
    link(mat, sep.outputs['Y'], remap.inputs[0])
    color = ramp(mat, remap.outputs[0], list(zip((0, .56, 1), palette)))
    shader = node(mat, 'ShaderNodeBsdfPrincipled', (240, 0))
    shader.inputs['Metallic'].default_value = .46
    shader.inputs['Roughness'].default_value = .32
    link(mat, color, shader.inputs['Base Color'])
    link(mat, shader.outputs[0], mat.node_tree.nodes.get('Material Output').inputs[0])
    return mat


def mark(scene, title, path, face, edge):
    pts = contour(path)
    n = len(pts)
    mesh = bpy.data.meshes.new(title)
    coords = [(v.x, v.y, z) for z in (-.82, .82) for v in pts]
    sides = [(i, (i+1) % n, (i+1) % n + n, i+n) for i in range(n)]
    mesh.from_pydata(coords, [], [tuple(reversed(range(n))), tuple(range(n, 2*n)), *sides])
    mesh.materials.append(face)
    mesh.materials.append(edge)
    assert not mesh.validate()
    mesh.update()
    assert mesh.polygons[0].normal.z < -.999 and mesh.polygons[1].normal.z > .999
    for polygon in list(mesh.polygons)[2:]:
        polygon.material_index = 1
        polygon.use_smooth = True
    mesh.set_sharp_from_angle(angle=math.radians(24))
    obj = bpy.data.objects.new(title, mesh)
    scene.collection.objects.link(obj)
    bevel = obj.modifiers.new("Satin edge · 0.095", 'BEVEL')
    bevel.width = .095
    bevel.segments = 5
    bevel.limit_method = 'ANGLE'
    bevel.angle_limit = math.radians(24)
    bevel.harden_normals = True
    bevel.material = 0
    normal = obj.modifiers.new("Weighted face normals", 'WEIGHTED_NORMAL')
    normal.keep_sharp = True
    return obj


def studio(scene, social):
    world = bpy.data.worlds.new("Graphite studio" if social else "Transparent studio")
    world.node_tree.nodes.get("Background").inputs[0].default_value = (.31, .34, .42, 1)
    world.node_tree.nodes.get("Background").inputs[1].default_value = .64
    scene.world = world
    camera = bpy.data.cameras.new("Orthographic")
    cam = bpy.data.objects.new("Camera", camera)
    scene.collection.objects.link(cam)
    cam.location = CAM
    cam.rotation_euler = FRAME.to_euler()
    camera.type = 'ORTHO'
    camera.ortho_scale = CARD_SCALE if social else 10.82
    camera.shift_x = -.25 if social else 0
    scene.camera = cam
    for name, pos, power, size, tint in (
        ("Softbox", (-5.4, 8, 9), 1420, 12, (1, .82, .71)),
        ("Cool fill", (6, -3, 7), 780, 7, (.72, .83, 1)),
        ("Grazing strip", (5, 5, 1.2), 940, 4, (1, .76, .52)),
        ("Lower bounce", (-5, -4, 3.5), 500, 5, (1, .58, .38)),
    ):
        light = bpy.data.lights.new(name, 'AREA')
        obj = bpy.data.objects.new(name, light)
        scene.collection.objects.link(obj)
        obj.location = pos
        obj.rotation_euler = (-Vector(pos)).to_track_quat('-Z','Y').to_euler()
        light.shape = 'DISK'
        light.color = tint
        light.energy = power
        light.size = size
    scene.render.engine = 'CYCLES'
    scene.cycles.device = 'CPU'
    scene.cycles.use_denoising = True
    scene.cycles.samples = 5 if PREVIEW else 48
    scene.cycles.seed = 101
    # Blender normally records the absolute .blend filename in PNG text chunks.
    for field in ("filename", "date", "time", "frame", "camera", "scene", "render_time", "memory"):
        setattr(scene.render, "use_stamp_" + field, False)
    scene.render.film_transparent = not social
    scene.render.resolution_x, scene.render.resolution_y = (1280,640) if social else (1024,1024)
    scene.render.resolution_percentage = 50 if PREVIEW else 100
    scene.render.image_settings.file_format = 'PNG'
    scene.render.image_settings.color_mode = 'RGB' if social else 'RGBA'
    scene.render.image_settings.color_depth = '8'
    scene.render.image_settings.compression = 100
    scene.render.dither_intensity = .36
    scene.display_settings.display_device = 'sRGB'
    scene.view_settings.view_transform = 'Standard'
    scene.render.filepath = "//../../assets/brand/" + ("rustic-social.png" if social else "rustic.png")


def flat(name, hex_color=None):
    mat = material(name)
    emission = node(mat, 'ShaderNodeEmission', (280, 0))
    if hex_color:
        emission.inputs['Color'].default_value = rgba(hex_color)
    else:
        tc = node(mat, 'ShaderNodeTexCoord', (-520, 0))
        dist = node(mat, 'ShaderNodeVectorMath', (-320, 0))
        dist.operation = 'DISTANCE'
        dist.inputs[1].default_value = (.80, .66, .5)
        link(mat, tc.outputs['Generated'], dist.inputs[0])
        color = ramp(mat, dist.outputs["Value"], [(0,"4B2C23"),(.42,"1A191C"),(.86,"101318")])
        link(mat, color, emission.inputs[0])
    link(mat, emission.outputs[0], mat.node_tree.nodes.get('Material Output').inputs[0])
    return mat


def card(scene):
    bg = bpy.data.meshes.new("Background")
    bg.from_pydata([(x, y, 0) for x,y in [(-12.2,-6.1),(12.2,-6.1),(12.2,6.1),(-12.2,6.1)]],
                   [], [(0,1,2,3)])
    bg.materials.append(flat("Graphite · copper reflection"))
    panel = bpy.data.objects.new("Graphite",bg)
    scene.collection.objects.link(panel)
    panel.location = FRAME @ Vector((-6,0,-6))
    panel.rotation_euler = FRAME.to_euler()
    panel.visible_shadow = False
    panel.visible_diffuse = False
    panel.visible_glossy = False
    fonts = {}
    for weight in ("Medium","Bold"):
        path = HERE / "fonts" / f"SpaceGrotesk-{weight}.ttf"
        font = bpy.data.fonts.load(str(path))
        font.pack()
        font.filepath = "//fonts/"+path.name
        fonts[weight] = font
    for title, body, font, col, left, top, width in (
        ("Version", "v0.1.0", "Medium", "FF9159", 88, 161, 108),
        ("Name", "Rustic", "Bold", "FFF9F2", 86, 225, 490),
        ("Tagline", "Embeddable scripting for Rust", "Medium", "D4D8DD", 88, 414, 547),
    ):
        curve = bpy.data.curves.new(title, type='FONT')
        curve.body = body
        curve.font = fonts[font]
        curve.resolution_u = 28
        curve.materials.append(flat(title+" · ink",col))
        item = bpy.data.objects.new(title,curve)
        scene.collection.objects.link(item)
        bpy.context.view_layer.update()
        bounds = item.bound_box
        x1 = min(p[0] for p in bounds)
        x2 = max(p[0] for p in bounds)
        y2 = max(p[1] for p in bounds)
        scale = width*PIXEL/(x2-x1)
        item.scale = (scale,)*3
        item.rotation_euler = FRAME.to_euler()
        item.location = FRAME @ Vector(((left-960)*PIXEL-x1*scale, (320-top)*PIXEL-y2*scale, 0))
        item.visible_shadow = False
        item.visible_glossy = False
        item.visible_diffuse = False


def inspect():
    assert len(bpy.data.scenes)==2
    for scene in bpy.data.scenes:
        bpy.context.window.scene = scene
        bpy.context.view_layer.update()
        dg = bpy.context.evaluated_depsgraph_get()
        for obj in scene.objects:
            if obj.type=='FONT':
                assert obj.data.font.packed_file
                continue
            if obj.type!='MESH' or obj.name.startswith("Graphite"):
                continue
            assert [m.type for m in obj.modifiers] == ["BEVEL","WEIGHTED_NORMAL"]
            for mesh in (obj.data, obj.evaluated_get(dg).data):
                bm = bmesh.new()
                bm.from_mesh(mesh)
                assert all(e.is_manifold and e.is_contiguous for e in bm.edges)
                assert all(f.calc_area()>1e-10 for f in bm.faces)
                assert bm.calc_volume(signed=True)>0
                print("Verified", obj.name, len(bm.faces), "faces, volume",round(bm.calc_volume(),3))
                bm.free()


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.preferences.filepaths.save_version = 0
    mark_scene = bpy.context.scene
    mark_scene.name = "01 · Monogram"
    face = copper("Satin copper", ("D83D11", "FA6827", "FF9448"))
    edge = copper("Burnished sides", ("6D3532", "834030", "B54D22"))
    parts = [mark(mark_scene, name, path, face, edge)
             for name, path in zip(("Bowl and leg","Chevron stem"),PATHS)]
    studio(mark_scene, False)
    social = bpy.data.scenes.new("02 · Social card")
    bpy.context.window.scene = social
    for obj in parts:
        social.collection.objects.link(obj)
    studio(social, True)
    card(social)
    inspect()
    svg = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" fill="#ED5B25">']
    svg += [f'  <path d="{path}"/>' for path in PATHS]
    (DEST/"rustic.svg").write_text("\n".join(svg+['</svg>','']))
    bpy.context.window.scene = mark_scene
    for screen in bpy.data.screens:
        for area in screen.areas:
            # The factory Shading workspace otherwise stores the user's home folder.
            for space in area.spaces:
                if space.type == 'FILE_BROWSER' and space.params:
                    # Blender only overwrites the prefix of this fixed-length field.
                    space.params.directory = b"//" + b"./" * 480
                    space.params.directory = b"//"
            if area.type == 'VIEW_3D':
                area.spaces.active.region_3d.view_perspective = 'CAMERA'
                area.spaces.active.overlay.show_overlays = False
    if not PREVIEW:
        bpy.ops.wm.save_as_mainfile(filepath=str(HERE/"rustic.blend"), compress=True, relative_remap=False)
        bpy.ops.wm.open_mainfile(filepath=str(HERE/"rustic.blend"))
        inspect()
    for scene in bpy.data.scenes:
        scene.render.filepath = str(DEST/Path(scene.render.filepath).name)
        bpy.ops.render.render(scene=scene.name, write_still=True)
    print("Rustic artwork complete", bpy.app.version_string)


if __name__=="__main__":
    main()
