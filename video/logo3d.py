# Blue's mark in 3D: the tile and the husky extruded, beveled and lit, flying in with a light sweep.
# Run headless: blender -b -P logo3d.py -- <out_dir>   (writes PNG frames with alpha)
import bpy, bmesh, math, sys, os
from mathutils import Vector

out = sys.argv[sys.argv.index("--") + 1] if "--" in sys.argv else "//frames"
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.resolution_x, scene.render.resolution_y = 1920, 1080
scene.render.fps = 30
scene.frame_start, scene.frame_end = 1, 96
scene.render.film_transparent = True
# Standard view: the brand blues stay saturated (AgX would wash them out).
scene.view_settings.view_transform = "Standard"
scene.render.image_settings.file_format = "PNG"
scene.render.image_settings.color_mode = "RGBA"
scene.render.filepath = os.path.join(out, "logo_")
for eng in ("BLENDER_EEVEE_NEXT", "BLENDER_EEVEE"):
    try:
        scene.render.engine = eng
        break
    except TypeError:
        pass
try:
    scene.eevee.taa_render_samples = 32
except Exception:
    pass

def mat(name, color, metal=0.0, rough=0.35, emit=0.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Metallic"].default_value = metal
    b.inputs["Roughness"].default_value = rough
    if emit > 0:
        b.inputs["Emission Color"].default_value = (*color, 1)
        b.inputs["Emission Strength"].default_value = emit
    return m

def srgb(h):
    c = [((h >> s) & 255) / 255 for s in (16, 8, 0)]
    return tuple(x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c)

tile_m = mat("tile", srgb(0x1E5BD8), metal=0.35, rough=0.3, emit=0.12)
edge_m = mat("edge", srgb(0x5CC6F5), metal=0.8, rough=0.15, emit=0.8)
# Eyes: pure glow in the logo's ice blue, no reflection, so the key light never turns them white.
eye_m = mat("eye", (0, 0, 0), rough=1.0)
_b = next(n for n in eye_m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
_b.inputs["Emission Color"].default_value = (*srgb(0x22B8FF), 1)
_b.inputs["Emission Strength"].default_value = 1.0
_b.inputs["Specular IOR Level"].default_value = 0.0
white_m = mat("white", srgb(0xF6FAFD), metal=0.0, rough=0.28)
hole_m = mat("hole", srgb(0x0B2766), metal=0.2, rough=0.5)

root = bpy.data.objects.new("Blue", None)
scene.collection.objects.link(root)

def prism(name, pts, z0, depth, material, bevel=0.012):
    """A flat polygon (x right, y down, in tile units) extruded from z0 toward the camera by depth."""
    me = bpy.data.meshes.new(name)
    bm = bmesh.new()
    verts = [bm.verts.new((x - 0.5, -(y - 0.5), z0)) for x, y in pts]
    face = bm.faces.new(verts)
    bmesh.ops.recalc_face_normals(bm, faces=[face])
    if face.normal.z < 0:
        face.normal_flip()
    r = bmesh.ops.extrude_face_region(bm, geom=[face])
    top = [e for e in r["geom"] if isinstance(e, bmesh.types.BMVert)]
    bmesh.ops.translate(bm, vec=Vector((0, 0, depth)), verts=top)
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(name, me)
    ob.data.materials.append(material)
    ob.parent = root
    scene.collection.objects.link(ob)
    if bevel > 0:
        m = ob.modifiers.new("bevel", "BEVEL")
        m.width, m.segments = bevel, 3
        m.limit_method = "ANGLE"
    return ob

# Tile with cut corners, and a thin bright rim behind it.
cut = 0.18
tile = [(cut, 0), (1, 0), (1, 1 - cut), (1 - cut, 1), (0, 1), (0, cut)]
prism("rim", [(x * 1.04 - 0.02, y * 1.04 - 0.02) for x, y in tile], -0.10, 0.09, edge_m, 0.01)
prism("tile", tile, -0.08, 0.10, tile_m, 0.02)

# The husky, same geometry as the app (draw.rs): center (0.5, 0.54), radius 0.36.
cx, cy, r = 0.5, 0.54, 0.36
def at(v): return [(cx + x * r, cy + y * r) for x, y in v]
def mirror(v): return [(-x, y) for x, y in v]
ear = [(-0.90, -0.10), (-0.76, -1.08), (-0.22, -0.56)]
head = [(-0.60, -0.58), (0.60, -0.58), (0.92, -0.08), (0.74, 0.44), (0.0, 1.02), (-0.74, 0.44), (-0.92, -0.08)]
for i, v in enumerate([ear, mirror(ear), head]):
    prism(f"husky{i}", at(v), 0.02, 0.06, white_m, 0.008)
holes = {
    "inner": [(-0.70, -0.36), (-0.68, -0.82), (-0.42, -0.55)],
    "brow": [(-0.22, -0.27), (-0.60, -0.43), (-0.62, -0.36), (-0.24, -0.21)],
    "eye": [(-0.62, -0.06), (-0.44, -0.21), (-0.18, -0.12), (-0.36, 0.01)],
}
for n, v in holes.items():
    for side, poly in (("L", v), ("R", mirror(v))):
        prism(f"{n}{side}", at(poly), 0.075, 0.012, hole_m if n != "eye" else eye_m, 0.0)
prism("blaze", at([(0.0, -0.52), (0.09, -0.24), (0.0, -0.06), (-0.09, -0.24)]), 0.075, 0.012, hole_m, 0.0)
prism("nose", at([(-0.16, 0.40), (0.16, 0.40), (0.0, 0.60)]), 0.075, 0.012, hole_m, 0.0)

# Fly-in: far and turned, then a slight overshoot, then a slow drift.
root.scale = (1, 1, 1)
for f, loc, rot in [(1, (0, 0, -6), (math.radians(-25), math.radians(75), 0)), (30, (0, 0, 0.25), (math.radians(4), math.radians(-8), 0)),
                    (42, (0, 0, 0), (0, math.radians(2), 0)), (96, (0, 0, 0.12), (math.radians(-3), math.radians(-6), 0))]:
    root.location = loc
    root.rotation_euler = rot
    root.keyframe_insert("location", frame=f)
    root.keyframe_insert("rotation_euler", frame=f)

cam_data = bpy.data.cameras.new("cam")
cam_data.lens = 50
cam = bpy.data.objects.new("cam", cam_data)
cam.location = (0, -0.0, 4.2)
cam.rotation_euler = (0, 0, 0)
scene.collection.objects.link(cam)
scene.camera = cam

def light(name, kind, loc, energy, color=(1, 1, 1), size=1.0):
    d = bpy.data.lights.new(name, kind)
    d.energy, d.color = energy, color
    if kind == "AREA":
        d.size = size
    o = bpy.data.objects.new(name, d)
    o.location = loc
    scene.collection.objects.link(o)
    o.rotation_euler = (Vector((0, 0, 0)) - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
    return o

light("key", "AREA", (-2.5, 2.0, 3.0), 110, size=2.5)
light("fill", "AREA", (2.8, -1.0, 2.0), 35, color=(0.6, 0.8, 1.0), size=3.0)
light("rim", "AREA", (0, 3.0, -1.0), 200, color=(0.4, 0.75, 1.0), size=2.0)
# The light sweep: a narrow bright strip crossing the logo after it lands.
sweep = light("sweep", "AREA", (-4, 0, 2.2), 0)
sweep.data.shape = "RECTANGLE"
sweep.data.size, sweep.data.size_y = 0.25, 6.0
for f, x, e in [(34, -4, 0), (40, -2.5, 450), (60, 2.5, 450), (66, 4, 0)]:
    sweep.location.x = x
    sweep.data.energy = e
    sweep.keyframe_insert("location", frame=f)
    sweep.data.keyframe_insert("energy", frame=f)

world = bpy.data.worlds.new("w")
world.use_nodes = True
bg = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
bg.inputs["Color"].default_value = (0.01, 0.015, 0.03, 1)
bg.inputs["Strength"].default_value = 0.4
scene.world = world

if "--still" in sys.argv:
    scene.frame_set(48)
    scene.render.filepath = os.path.join(out, "still.png")
    bpy.ops.render.render(write_still=True)
else:
    bpy.ops.render.render(animation=True)
print("DONE", scene.render.engine)
