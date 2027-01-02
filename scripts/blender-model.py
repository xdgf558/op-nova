"""Run via Blender in a fresh directory. Only validated part data comes from Codex."""
import json
import math
from pathlib import Path

import bpy
from mathutils import Matrix


def make_mesh(kind):
    mesh = bpy.ops.mesh
    if kind == "box":
        mesh.primitive_cube_add(size=1)
    elif kind == "cylinder":
        mesh.primitive_cylinder_add(vertices=32, radius=.5, depth=1)
    elif kind == "cone":
        mesh.primitive_cone_add(vertices=32, radius1=.5, radius2=0, depth=1)
    elif kind == "torus":
        mesh.primitive_torus_add(major_segments=32, minor_segments=12, major_radius=.35, minor_radius=.15)
    elif kind == "capsule":
        # Odd ring count leaves room for the straight section between the two caps.
        mesh.primitive_uv_sphere_add(segments=24, ring_count=15, radius=.5)
        for vertex in bpy.context.object.data.vertices:
            vertex.co.z = vertex.co.z * .5 + math.copysign(.25, vertex.co.z)
        bpy.context.object.data.update()
        bpy.context.view_layer.update()
    elif kind == "sphere":
        mesh.primitive_uv_sphere_add(segments=24, ring_count=12, radius=.5)
    else:
        raise ValueError("Unsupported solid")
    obj = bpy.context.object
    if kind != "box":
        for face in obj.data.polygons:
            face.use_smooth = len(face.vertices) <= 4
    return obj


def linear(channel):
    value = channel / 255
    return value / 12.92 if value <= .04045 else ((value + .055) / 1.055) ** 2.4


def material(part):
    mat = bpy.data.materials.new(part["id"])
    rgba = tuple(map(linear, bytes.fromhex(part["color"][1:]))) + (1.,)
    mat.diffuse_color = rgba
    mat.use_nodes = True
    shader = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = rgba
    shader.inputs["Metallic"].default_value = part["metallic"]
    shader.inputs["Roughness"].default_value = part["roughness"]
    if part["emission"]:
        shader.inputs["Emission Color"].default_value = rgba
        shader.inputs["Emission Strength"].default_value = part["emission"]
    return mat


def build():
    root = Path.cwd()
    parts = json.loads((root / "parts.json").read_text(encoding="utf-8"))
    bpy.ops.wm.read_factory_settings(use_empty=True)
    # Station Cat uses centimetres and Y up. Blender uses metres and Z up.
    basis = Matrix.Rotation(math.pi / 2, 3, "X")
    for part in parts:
        obj = make_mesh(part["kind"])
        obj.name = obj.data.name = part["id"]
        x, y, z = part["at"]
        obj.location = (x / 100, -z / 100, y / 100)
        sx, sy, sz = part["size"]
        obj.dimensions = (sx / 100, sz / 100, sy / 100)
        rotation = Matrix.Identity(3)
        for axis, degrees in zip("XYZ", part["rotate"]):
            rotation = rotation @ Matrix.Rotation(math.radians(degrees % 360), 3, axis)
        obj.rotation_euler = (basis @ rotation @ basis.transposed()).to_euler()
        obj.data.materials.append(material(part))
    bpy.ops.object.select_all(action="DESELECT")
    bpy.ops.wm.save_as_mainfile(filepath=str(root / "model.blend"), check_existing=False)
    bpy.ops.export_scene.gltf(filepath=str(root / "model.glb"), export_format="GLB",
                              export_yup=True, export_draco_mesh_compression_enable=False)


if __name__ == "__main__":
    build()
