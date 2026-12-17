"""Export only the head and hair of three pinned MIT Rocketbox avatars.
Use Blender 4.3 with ImageMagick convert. Source paths and checksums are in
family-face-sources.json. No modern garments, skeleton or original animations
are shipped. Child objects retain the original age-specific anatomy.
"""
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile

import bpy

ROOT = Path(__file__).resolve().parents[2]
SOURCE = Path(os.environ["HAFTHI_FAMILY_FACE_SOURCE"])
MANIFEST = json.loads((Path(__file__).with_name("family-face-sources.json")).read_text())
NOTICE = (ROOT / "assets/licenses/Microsoft-Rocketbox-MIT.md").read_text()


def verified(entry):
    path = SOURCE / entry["local"]
    assert hashlib.sha256(path.read_bytes()).hexdigest() == entry["sha256"], path
    return path


def resize(source, output, size, normal=False, palette=False):
    # Use the pinned image's UV layout; only alter texel density.
    options = ["-set", "colorspace", "RGB"] if normal else []
    palette_args = ["+dither", "-colors", "224"] if palette else []
    destination = ("PNG8:" if palette else "") + str(output)
    subprocess.run(
        ["convert", str(source), *options, "-resize", f"{size}x{size}",
         "-strip", *palette_args, destination],
        check=True,
    )


def material(name, color, normal=None, hair=False):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nodes = m.node_tree.nodes
    links = m.node_tree.links
    bs = nodes.get("Principled BSDF")
    bs.inputs["Roughness"].default_value = 0.94 if hair else 0.78
    bs.inputs["Specular IOR Level"].default_value = 0.22 if hair else 0.3
    tex = nodes.new("ShaderNodeTexImage")
    tex.image = bpy.data.images.load(str(color))
    links.new(tex.outputs["Color"], bs.inputs["Base Color"])
    if normal:
        ntex = nodes.new("ShaderNodeTexImage")
        ntex.image = bpy.data.images.load(str(normal))
        ntex.image.colorspace_settings.name = "Non-Color"
        bump = nodes.new("ShaderNodeNormalMap")
        bump.inputs["Strength"].default_value = 0.48
        links.new(ntex.outputs["Color"], bump.inputs["Color"])
        links.new(bump.outputs["Normal"], bs.inputs["Normal"])
    if hair:
        links.new(tex.outputs["Alpha"], bs.inputs["Alpha"])
        m.surface_render_method = "DITHERED"
        m.use_backface_culling = False
    return m


def set_hair_mask(out):
    data = out.read_bytes()
    n = struct.unpack_from("<I", data, 12)[0]
    entry = json.loads(data[20:20+n])
    for m in entry["materials"]:
        if m["name"] == "Family hair":
            m["alphaMode"] = "MASK"
            m["alphaCutoff"] = 0.38
    blob = json.dumps(entry, separators=(",", ":"), ensure_ascii=True).encode()
    blob += b" " * (-len(blob) % 4)
    remaining = data[n+20:]
    out.write_bytes(struct.pack("<4sII", b"glTF", 2, 20+len(blob)+len(remaining))
                    + struct.pack("<I4s", len(blob), b"JSON") + blob + remaining)


def export(spec, temp):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)
    bpy.ops.import_scene.fbx(filepath=str(verified(spec["mesh"])), use_anim=False)
    src = next(o for o in bpy.context.scene.objects if o.type == "MESH")
    world = [src.matrix_world @ v.co for v in src.data.vertices]
    faces = [p for p in src.data.polygons if p.material_index == 1
             or ("hair" in spec and p.material_index == 2)]
    ids = sorted({i for p in faces for i in p.vertices})
    assert faces and ids and len(ids) < 4000, spec["name"]
    # Use the authored neck axis, not the lowest vertices: a long hairstyle
    # can contribute to the bottom rim far away from the actual collar.
    armature = next(o for o in bpy.context.scene.objects if o.type == "ARMATURE")
    neck = next(b for b in armature.data.bones if b.name.endswith(" Neck"))
    centre = armature.matrix_world @ neck.head_local
    low = min(world[i].z for i in ids)
    fit = float(spec["scale"])
    lookup = {id_: index for index, id_ in enumerate(ids)}
    points = [((world[i].x-centre.x)*fit,
               (world[i].y-centre.y)*fit,
               (world[i].z-low)*fit+1.23) for i in ids]

    mesh = bpy.data.meshes.new("Licensed face geometry")
    mesh.from_pydata(points, [], [tuple(lookup[v] for v in p.vertices) for p in faces])
    mesh.update()
    uv = mesh.uv_layers.new(name="Skin UV")
    obj = bpy.data.objects.new(spec["name"], mesh)
    bpy.context.collection.objects.link(obj)
    color = temp / (spec["name"]+"-color.png")
    normal = temp / (spec["name"]+"-normal.png")
    resize(verified(spec["color"]), color, 512, palette=True)
    resize(verified(spec["normal"]), normal, 256, normal=True)
    mesh.materials.append(material("Family skin", color, normal))
    if "hair" in spec:
        hair = temp / (spec["name"]+"-hair.png")
        resize(verified(spec["hair"]), hair, 256)
        mesh.materials.append(material("Family hair", hair, hair=True))
    for polygon, source in zip(mesh.polygons, faces):
        polygon.material_index = source.material_index - 1
        polygon.use_smooth = True
        for li, si in zip(polygon.loop_indices, source.loop_indices):
            uv.data[li].uv = src.data.uv_layers.active.data[si].uv

    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    out = ROOT / "assets/models" / (spec["name"]+".glb")
    bpy.ops.export_scene.gltf(
        filepath=str(out), export_format="GLB", use_selection=True,
        export_animations=False, export_skins=False, export_copyright=NOTICE,
        export_image_format="AUTO",
    )
    set_hair_mask(out)
    print(out.name, out.stat().st_size, flush=True)


with tempfile.TemporaryDirectory() as temp:
    for spec in MANIFEST["heads"]:
        export(spec, Path(temp))
