#!/usr/bin/env python3
"""
Blender 4.5 Sculpted 3D Stylized Miniature Tank & Diorama Asset Factory
Faithfully translates the 9 hand-painted concept illustrations of 《铁履逐星 3D》
into separate hull & turret game-ready GLB assets with beveled armor, road wheels,
rivets, emissive cores, and baked cavity AO + edge-wear vertex shading.

Coordinate convention (Blender -> glTF export_yup=True):
  Blender +X = glTF +X (Tank FORWARD)
  Blender +Z = glTF +Y (UP, tracks rest at Z = 0)
  Blender +Y = glTF -Z (Tank LEFT; symmetric across Y = 0)
"""
import math
import os
import sys
from pathlib import Path

import bpy
import bmesh
from mathutils import Euler, Matrix, Vector

OUT_DIR = Path(__file__).resolve().parent.parent / "models"
OUT_DIR.mkdir(parents=True, exist_ok=True)


# ---------------------------------------------------------------------------
# Color & Material Helpers (with glTF PBR metallic/roughness/emissive export)
# ---------------------------------------------------------------------------
def hex_to_linear(h: str):
    h = h.lstrip("#")
    r = int(h[0:2], 16) / 255.0
    g = int(h[2:4], 16) / 255.0
    b = int(h[4:6], 16) / 255.0
    def to_lin(c):
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
    return (to_lin(r), to_lin(g), to_lin(b), 1.0)


MAT_CACHE = {}


def make_mat(name: str, hex_col: str, metallic=0.18, roughness=0.58, emissive_hex=None, emissive_strength=0.0):
    if name in MAT_CACHE:
        return MAT_CACHE[name]
    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    nt = mat.node_tree
    bsdf = nt.nodes.get("Principled BSDF")
    col = hex_to_linear(hex_col)
    bsdf.inputs["Base Color"].default_value = col
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = roughness
    if emissive_hex and emissive_strength > 0:
        ecol = hex_to_linear(emissive_hex)
        if "Emission Color" in bsdf.inputs:
            bsdf.inputs["Emission Color"].default_value = ecol
            bsdf.inputs["Emission Strength"].default_value = emissive_strength
    MAT_CACHE[name] = mat
    return mat


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    MAT_CACHE.clear()


# ---------------------------------------------------------------------------
# High-Craft BMesh Primitives (Beveled Boxes, Sloped Hulls, Rivets, Wheels)
# ---------------------------------------------------------------------------
def new_obj(name: str, bm: bmesh.types.BMesh, mat, smooth=False):
    mesh = bpy.data.meshes.new(name)
    bm.normal_update()
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    if mat:
        obj.data.materials.append(mat)
    if smooth:
        for p in obj.data.polygons:
            p.use_smooth = True
    return obj


def add_bevel_box(name, loc, size, mat, bevel=0.028, segs=1, rot=(0, 0, 0), slope_front=0.0, slope_back=0.0, taper_top=1.0):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    sx, sy, sz = size
    for v in bm.verts:
        x, y, z = v.co.x * sx, v.co.y * sy, v.co.z * sz
        if z > 0:
            x *= taper_top
            y *= taper_top
            if x > 0 and slope_front != 0.0:
                x -= slope_front
            if x < 0 and slope_back != 0.0:
                x += slope_back
        v.co = Vector((x, y, z))
    if bevel > 0 and min(sx, sy, sz) > bevel * 2.4:
        bmesh.ops.bevel(
            bm,
            geom=list(bm.edges),
            offset=bevel,
            segments=segs,
            affect="EDGES",
            clamp_overlap=True,
        )
    obj = new_obj(name, bm, mat, smooth=False)
    obj.location = loc
    obj.rotation_euler = Euler(rot, "XYZ")
    return obj


def add_cyl(name, loc, radius, depth, mat, verts=20, rot=(0, 0, 0), bevel=0.0, top_scale=1.0, smooth=True):
    bm = bmesh.new()
    bmesh.ops.create_cone(
        bm,
        cap_ends=True,
        cap_tris=False,
        segments=verts,
        radius1=radius,
        radius2=radius * top_scale,
        depth=depth,
    )
    if bevel > 0:
        cap_edges = [e for e in bm.edges if len(e.link_faces) == 2 and abs(e.link_faces[0].normal.z - e.link_faces[1].normal.z) > 0.5]
        if cap_edges:
            bmesh.ops.bevel(bm, geom=cap_edges, offset=bevel, segments=1, affect="EDGES", clamp_overlap=True)
    obj = new_obj(name, bm, mat, smooth=smooth)
    obj.location = loc
    obj.rotation_euler = Euler(rot, "XYZ")
    return obj


def add_sphere(name, loc, radius, mat, segs=16, rings=10, scale=(1, 1, 1), half_top=False):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=segs, v_segments=rings, radius=radius)
    if half_top:
        for v in bm.verts:
            if v.co.z < 0:
                v.co.z = 0
    for v in bm.verts:
        v.co.x *= scale[0]
        v.co.y *= scale[1]
        v.co.z *= scale[2]
    obj = new_obj(name, bm, mat, smooth=True)
    obj.location = loc
    return obj


def add_rivets_line(prefix, p0, p1, count, radius, mat):
    objs = []
    v0, v1 = Vector(p0), Vector(p1)
    for k in range(count):
        t = k / max(1, count - 1) if count > 1 else 0.5
        pos = v0.lerp(v1, t)
        objs.append(add_sphere(f"{prefix}_{k}", pos, radius, mat, segs=6, rings=4))
    return objs


# ---------------------------------------------------------------------------
# Hand-Painted Stylized Vertex Shading (Baked Cavity AO + Edge-Wear + Sun Gradient)
# ---------------------------------------------------------------------------
def bake_stylized_vertex_colors(objs):
    """
    Computes a subtle warm-lit vertical gradient, crevice darkening near floor/joints,
    and sharp-edge wear highlights into each mesh's COLOR_0 attribute.
    glTF multiplies BaseColorFactor * COLOR_0, giving rich hand-painted miniature depth!
    """
    # Compute global bounding box of the whole assembly
    min_z = 1e9
    max_z = -1e9
    for o in objs:
        if o.type != "MESH":
            continue
        mw = o.matrix_world
        for v in o.data.vertices:
            wz = (mw @ v.co).z
            min_z = min(min_z, wz)
            max_z = max(max_z, wz)
    span_z = max(0.05, max_z - min_z)

    for o in objs:
        if o.type != "MESH":
            continue
        mesh = o.data
        # Check if emissive material -> keep bright pure white vertex color
        is_emissive = False
        if mesh.materials and mesh.materials[0]:
            bsdf = mesh.materials[0].node_tree.nodes.get("Principled BSDF")
            if bsdf and "Emission Strength" in bsdf.inputs and bsdf.inputs["Emission Strength"].default_value > 0.2:
                is_emissive = True

        # Estimate per-vertex convexity (sharp outer corners get slight weathered highlight!)
        bm = bmesh.new()
        bm.from_mesh(mesh)
        bm.normal_update()
        edge_boost = [0.0] * len(bm.verts)
        for v in bm.verts:
            if not v.link_edges:
                continue
            sharp = 0.0
            for e in v.link_edges:
                if len(e.link_faces) == 2:
                    ang = e.calc_face_angle(0.0)
                    if ang > 0.65:
                        sharp = max(sharp, min(1.0, (ang - 0.65) / 0.9))
            edge_boost[v.index] = sharp
        bm.free()

        attr = mesh.color_attributes.new(name="Color", type="BYTE_COLOR", domain="CORNER")
        mw = o.matrix_world
        rot_mat = mw.to_3x3()
        for poly in mesh.polygons:
            for li in poly.loop_indices:
                vi = mesh.loops[li].vertex_index
                v = mesh.vertices[vi]
                if is_emissive:
                    attr.data[li].color = (1.0, 1.0, 1.0, 1.0)
                    continue
                wp = mw @ v.co
                wn = (rot_mat @ v.normal).normalized()
                # Vertical stylized miniature lighting ramp (grounded dark base -> bright sunlit crown)
                h_norm = max(0.0, min(1.0, (wp.z - min_z) / span_z))
                ao_ground = 0.68 + 0.32 * (h_norm ** 0.55)
                # Upward faces catch warm sunlit highlight; downward undersides darken coolly
                up_factor = 0.88 + 0.14 * max(-0.6, wn.z)
                # Subtle edge wear highlight on chamfered armor corners
                wear = 1.0 + 0.11 * edge_boost[vi] * (0.4 + 0.6 * h_norm)
                val = max(0.50, min(1.12, ao_ground * up_factor * wear))
                # Slight warm top / cool shadow tint
                r = min(1.0, val * (1.02 if wn.z > 0.2 else 0.95))
                g = min(1.0, val * 1.00)
                b = min(1.0, val * (0.97 if wn.z > 0.2 else 1.05))
                attr.data[li].color = (r, g, b, 1.0)


def export_glb(filename: str, pivot_z_offset: float = 0.0):
    bpy.context.view_layer.update()
    objs = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    # Apply transforms cleanly & optional Z shift (so turret ring sits at local origin!)
    if pivot_z_offset != 0.0:
        for o in objs:
            o.location.z += pivot_z_offset
        bpy.context.view_layer.update()

    bake_stylized_vertex_colors(objs)

    bpy.ops.object.select_all(action="SELECT")
    out_path = str(OUT_DIR / filename)
    bpy.ops.export_scene.gltf(
        filepath=out_path,
        export_format="GLB",
        export_yup=True,
        export_apply=True,
        export_normals=True,
        export_materials="EXPORT",
        export_vertex_color="ACTIVE",
        export_texcoords=False,
        export_lights=False,
        export_cameras=False,
        export_animations=False,
    )
    size_kb = os.path.getsize(out_path) / 1024.0
    print(f"Exported {filename:26s} ({size_kb:6.1f} KB, {len(objs):2d} parts)")


# ---------------------------------------------------------------------------
# Shared Track & Road-Wheel Assembly (Matches Hand-Painted Concept Art!)
# ---------------------------------------------------------------------------
def build_tracks(length=1.42, track_y=0.52, track_w=0.28, track_h=0.34, num_wheels=5, skirt_mat=None, trim_mat=None, heavy=False):
    m_rubber = make_mat("track_rubber", "#22262f", metallic=0.15, roughness=0.78)
    m_cleat = make_mat("track_cleat", "#363c48", metallic=0.45, roughness=0.55)
    m_steel = make_mat("wheel_steel", "#5c6472", metallic=0.65, roughness=0.42)
    m_hub = make_mat("wheel_hub", "#8d96a6", metallic=0.72, roughness=0.35)
    m_dark = make_mat("track_dark", "#181c24", metallic=0.25, roughness=0.70)

    r_wheel = track_h * 0.36
    z_wheel = r_wheel + 0.03
    inner_len = length - track_h * 0.72

    for side in (-1, 1):
        y = side * track_y
        # Dark recessed inner bogie frame
        add_bevel_box(f"bogie_{side}", (0, y, track_h * 0.52), (inner_len * 0.96, track_w * 0.65, track_h * 0.62), m_dark, bevel=0.02)
        # Continuous rubber belt top & bottom runs
        add_bevel_box(f"belt_bot_{side}", (0, y, 0.042), (inner_len, track_w, 0.078), m_rubber, bevel=0.015)
        add_bevel_box(f"belt_top_{side}", (0, y, track_h - 0.02), (length * 0.92, track_w, 0.072), m_rubber, bevel=0.015)
        # Front & rear curved track wrap drums (sprocket + idler)
        for end in (-1, 1):
            ex = end * (inner_len * 0.5)
            ez = track_h * 0.54
            add_cyl(f"sprocket_tire_{side}_{end}", (ex, y, ez), track_h * 0.44, track_w * 1.02, m_rubber, verts=16, rot=(math.pi * 0.5, 0, 0), bevel=0.014)
            add_cyl(f"sprocket_rim_{side}_{end}", (ex, y + side * 0.015, ez), track_h * 0.30, track_w * 1.06, m_steel, verts=14, rot=(math.pi * 0.5, 0, 0))
            add_cyl(f"sprocket_hub_{side}_{end}", (ex, y + side * 0.028, ez), track_h * 0.14, track_w * 1.12, m_hub, verts=10, rot=(math.pi * 0.5, 0, 0))

        # Individual road wheels along bottom run
        for w in range(num_wheels):
            t = (w / max(1, num_wheels - 1)) - 0.5
            wx = t * (inner_len * 0.78)
            add_cyl(f"rwheel_t_{side}_{w}", (wx, y, z_wheel), r_wheel, track_w * 0.92, m_rubber, verts=14, rot=(math.pi * 0.5, 0, 0))
            add_cyl(f"rwheel_r_{side}_{w}", (wx, y + side * 0.015, z_wheel), r_wheel * 0.66, track_w * 0.98, m_steel, verts=12, rot=(math.pi * 0.5, 0, 0))
            add_cyl(f"rwheel_h_{side}_{w}", (wx, y + side * 0.026, z_wheel), r_wheel * 0.30, track_w * 1.05, m_hub, verts=8, rot=(math.pi * 0.5, 0, 0))

        # Sculpted horizontal tread cleats on front/rear/top slopes for unmistakable caterpillar silhouette!
        cleat_n = 7 if heavy else 6
        for k in range(cleat_n):
            cx = ((k / (cleat_n - 1)) - 0.5) * (length * 0.84)
            add_bevel_box(f"cleat_t_{side}_{k}", (cx, y, track_h + 0.022), (0.055, track_w * 1.05, 0.028), m_cleat, bevel=0.005)
        for end in (-1, 1):
            for ang in (-0.55, 0.0, 0.55):
                ex = end * (inner_len * 0.5 + math.cos(ang) * track_h * 0.45)
                ez = track_h * 0.54 + math.sin(ang) * track_h * 0.45
                add_bevel_box(f"cleat_e_{side}_{end}_{ang:.1f}", (ex, y, ez), (0.04, track_w * 1.05, 0.055), m_cleat, bevel=0.005, rot=(0, -end * ang, 0))

        # Armored mudguard fender + riveted side skirt
        if skirt_mat:
            add_bevel_box(f"fender_{side}", (0, y + side * 0.02, track_h + 0.065), (length * 1.02, track_w * 1.18, 0.065), skirt_mat, bevel=0.016)
            # Segmented armored side skirt hanging over upper half of wheels
            add_bevel_box(f"skirt_{side}", (0, y + side * (track_w * 0.52), track_h * 0.78), (length * 0.78, 0.055, track_h * 0.42), skirt_mat, bevel=0.012)
            if trim_mat:
                add_rivets_line(f"sk_riv_{side}", (-length * 0.33, y + side * (track_w * 0.56), track_h * 0.90), (length * 0.33, y + side * (track_w * 0.56), track_h * 0.90), 5, 0.018, trim_mat)


# ---------------------------------------------------------------------------
# 1. LT-01 山猫轻坦 (Scout Tank — Emerald Teal + Tactical Yellow + Twin Missile Pods)
# ---------------------------------------------------------------------------
def build_scout():
    # --- HULL ---
    reset_scene()
    m_body = make_mat("scout_body", "#2c9e76", metallic=0.22, roughness=0.52)
    m_dark = make_mat("scout_dark", "#1e634c", metallic=0.28, roughness=0.56)
    m_yel = make_mat("scout_yel", "#f2c230", metallic=0.25, roughness=0.44)
    m_iron = make_mat("scout_iron", "#3d4656", metallic=0.65, roughness=0.45)
    m_brass = make_mat("scout_brass", "#b88a44", metallic=0.72, roughness=0.38)
    m_lamp = make_mat("scout_lamp", "#fff4c0", metallic=0.1, roughness=0.2, emissive_hex="#ffe896", emissive_strength=1.2)

    build_tracks(length=1.42, track_y=0.50, track_w=0.26, track_h=0.34, num_wheels=5, skirt_mat=m_body, trim_mat=m_iron)
    # Main sloped armored hull
    add_bevel_box("hull_main", (-0.04, 0, 0.43), (1.30, 0.82, 0.32), m_body, bevel=0.045, segs=2, slope_front=0.18, taper_top=0.92)
    # Front sloped glacis plate + bold tactical yellow hazard stripes
    add_bevel_box("glacis", (0.56, 0, 0.42), (0.34, 0.74, 0.22), m_body, bevel=0.025, rot=(0, 0.38, 0))
    for s in (-0.18, 0.02, 0.22):
        add_bevel_box(f"stripe_{s}", (0.64, s, 0.49), (0.19, 0.08, 0.025), m_yel, bevel=0.005, rot=(0, 0.38, 0.35))
    # Driver viewport + front tow hooks + twin headlights
    add_bevel_box("driver_hood", (0.36, 0.14, 0.59), (0.20, 0.20, 0.10), m_dark, bevel=0.018)
    for side in (-1, 1):
        add_cyl(f"headlight_{side}", (0.62, side * 0.34, 0.50), 0.05, 0.08, m_iron, verts=12, rot=(0, math.pi * 0.5, 0))
        add_sphere(f"lamp_{side}", (0.66, side * 0.34, 0.50), 0.038, m_lamp, segs=10, rings=6)
        add_bevel_box(f"tow_{side}", (0.72, side * 0.22, 0.31), (0.08, 0.04, 0.08), m_iron, bevel=0.01)
    # Side stowage toolboxes
    for side in (-1, 1):
        add_bevel_box(f"stow_{side}", (-0.12, side * 0.48, 0.50), (0.46, 0.16, 0.16), m_dark, bevel=0.02)
    # Rear engine grill + curved exhaust pipes & muffler drums
    add_bevel_box("eng_deck", (-0.48, 0, 0.56), (0.38, 0.62, 0.12), m_dark, bevel=0.02)
    add_bevel_box("eng_grill", (-0.50, 0, 0.625), (0.24, 0.42, 0.025), m_iron, bevel=0.006)
    for side in (-1, 1):
        add_cyl(f"muffler_{side}", (-0.44, side * 0.46, 0.56), 0.065, 0.28, m_brass, verts=12, rot=(0, math.pi * 0.5, 0), bevel=0.01)
        add_cyl(f"exhaust_{side}", (-0.70, side * 0.22, 0.58), 0.04, 0.24, m_iron, verts=10, rot=(0, -0.55, 0))
    # Turret ring collar
    add_cyl("turret_ring", (0.02, 0, 0.60), 0.38, 0.06, m_iron, verts=20)
    export_glb("tank_scout_hull.glb")

    # --- TURRET (Pivot at (0, 0, 0), mounted at world z=0.62) ---
    reset_scene()
    m_tur = make_mat("scout_tur", "#36b888", metallic=0.22, roughness=0.48)
    m_dark = make_mat("scout_dark2", "#1e634c", metallic=0.28, roughness=0.55)
    m_yel = make_mat("scout_yel2", "#f6c938", metallic=0.25, roughness=0.42)
    m_gun = make_mat("scout_gun", "#a9b7c8", metallic=0.78, roughness=0.30)
    m_iron = make_mat("scout_iron2", "#343d4d", metallic=0.65, roughness=0.45)
    m_warhead = make_mat("scout_warhead", "#ff5244", metallic=0.3, roughness=0.4, emissive_hex="#ff4433", emissive_strength=0.6)

    # Rounded-bevel sculpted turret body
    add_bevel_box("tur_body", (-0.04, 0, 0.19), (0.76, 0.68, 0.36), m_tur, bevel=0.08, segs=2, slope_front=0.08, taper_top=0.88)
    # Armored gun mantlet
    add_bevel_box("mantlet", (0.36, 0, 0.19), (0.20, 0.34, 0.22), m_dark, bevel=0.04, segs=2)
    # Brushed steel main barrel + sleeve + heavy slotted muzzle brake
    add_cyl("barrel_base", (0.50, 0, 0.20), 0.085, 0.24, m_dark, verts=16, rot=(0, math.pi * 0.5, 0), bevel=0.012)
    add_cyl("barrel_main", (0.82, 0, 0.20), 0.062, 0.66, m_gun, verts=18, rot=(0, math.pi * 0.5, 0))
    add_cyl("muzzle_brake", (1.16, 0, 0.20), 0.092, 0.20, m_iron, verts=16, rot=(0, math.pi * 0.5, 0), bevel=0.018)
    # Hinged yellow commander cupola hatch + optics + whip antenna
    add_cyl("cupola", (-0.12, -0.06, 0.40), 0.18, 0.11, m_yel, verts=18, bevel=0.02)
    add_bevel_box("optics", (0.14, 0.14, 0.40), (0.11, 0.10, 0.10), m_dark, bevel=0.015)
    add_cyl("antenna", (-0.30, -0.22, 0.54), 0.012, 0.42, m_iron, verts=6)
    # Twin side 6-tube micro-missile pods (matching concept art!)
    for side in (-1, 1):
        py = side * 0.44
        add_bevel_box(f"pod_{side}", (-0.04, py, 0.24), (0.38, 0.20, 0.24), m_iron, bevel=0.025)
        for rz in (-0.05, 0.05):
            for ry in (-0.045, 0.0, 0.045):
                add_cyl(f"tube_{side}_{rz}_{ry}", (0.15, py + ry, 0.24 + rz), 0.020, 0.04, m_warhead, verts=8, rot=(0, math.pi * 0.5, 0))
    export_glb("tank_scout_turret.glb")


# ---------------------------------------------------------------------------
# 2. FT-06 熔岩喷火 (Flame Tank — Crimson + Brass + Twin Fuel Tanks + Flame Shroud)
# ---------------------------------------------------------------------------
def build_flame():
    # --- HULL ---
    reset_scene()
    m_red = make_mat("flame_red", "#cf3832", metallic=0.22, roughness=0.52)
    m_dark = make_mat("flame_dark", "#782020", metallic=0.30, roughness=0.58)
    m_brass = make_mat("flame_brass", "#c8953a", metallic=0.78, roughness=0.34)
    m_fuel = make_mat("flame_fuel", "#ee7622", metallic=0.28, roughness=0.40)
    m_iron = make_mat("flame_iron", "#323844", metallic=0.68, roughness=0.46)

    build_tracks(length=1.46, track_y=0.53, track_w=0.28, track_h=0.35, num_wheels=5, skirt_mat=m_red, trim_mat=m_brass, heavy=True)
    # Bulky riveted crimson hull with brass trim plates
    add_bevel_box("hull_main", (-0.02, 0, 0.45), (1.34, 0.86, 0.34), m_red, bevel=0.045, segs=2, slope_front=0.20, taper_top=0.90)
    add_bevel_box("glacis", (0.58, 0, 0.43), (0.34, 0.78, 0.24), m_red, bevel=0.025, rot=(0, 0.40, 0))
    add_bevel_box("front_visor", (0.48, 0.0, 0.56), (0.18, 0.28, 0.12), m_dark, bevel=0.02)
    for side in (-1, 1):
        # Brass fender edge trim
        add_bevel_box(f"btrim_{side}", (0.52, side * 0.53, 0.44), (0.30, 0.32, 0.04), m_brass, bevel=0.008)
        # Twin chunky pressurized orange fuel canisters strapped to rear flanks!
        fy = side * 0.56
        add_cyl(f"fuel_cyl_{side}", (-0.30, fy, 0.56), 0.145, 0.50, m_fuel, verts=18, rot=(0, math.pi * 0.5, 0), bevel=0.02)
        for bx in (-0.44, -0.16):
            add_cyl(f"fuel_band_{side}_{bx}", (bx, fy, 0.56), 0.155, 0.045, m_brass, verts=18, rot=(0, math.pi * 0.5, 0))
        add_sphere(f"fuel_capF_{side}", (-0.04, fy, 0.56), 0.135, m_fuel, segs=12, rings=8, scale=(0.55, 1, 1))
        add_sphere(f"fuel_capB_{side}", (-0.56, fy, 0.56), 0.135, m_fuel, segs=12, rings=8, scale=(0.55, 1, 1))
        # Curved brass feed pipe into turret deck
        add_cyl(f"pipe_{side}", (-0.08, side * 0.40, 0.56), 0.036, 0.30, m_brass, verts=10, rot=(math.pi * 0.5, 0, 0.4 * side))
        # Twin vertical exhaust pipes at rear
        add_cyl(f"exh_{side}", (-0.68, side * 0.24, 0.62), 0.042, 0.26, m_iron, verts=10, rot=(0, -0.35, 0))
    add_cyl("turret_ring", (0.02, 0, 0.63), 0.42, 0.06, m_iron, verts=20)
    export_glb("tank_flame_hull.glb")

    # --- TURRET ---
    reset_scene()
    m_cast = make_mat("flame_cast", "#4b5362", metallic=0.55, roughness=0.48)
    m_brass = make_mat("flame_brass2", "#d49e3c", metallic=0.80, roughness=0.32)
    m_iron = make_mat("flame_iron2", "#2b303a", metallic=0.68, roughness=0.45)
    m_glow = make_mat("flame_glow", "#ff7422", metallic=0.1, roughness=0.2, emissive_hex="#ff6618", emissive_strength=2.2)
    m_dial = make_mat("flame_dial", "#f4eedc", metallic=0.1, roughness=0.3)

    # Rounded cast-iron furnace drum turret
    add_cyl("tur_drum", (-0.02, 0, 0.22), 0.44, 0.40, m_cast, verts=22, bevel=0.055, top_scale=0.92)
    add_cyl("tur_hatch", (-0.12, -0.06, 0.44), 0.18, 0.09, m_iron, verts=16, bevel=0.018)
    # Pressure gauges & brass valves on turret flanks
    for side in (-1, 1):
        add_cyl(f"gauge_rim_{side}", (0.04, side * 0.43, 0.24), 0.08, 0.05, m_brass, verts=14, rot=(math.pi * 0.5, 0, 0))
        add_cyl(f"gauge_face_{side}", (0.04, side * 0.455, 0.24), 0.06, 0.02, m_dial, verts=12, rot=(math.pi * 0.5, 0, 0))
    # Heavy brass flamethrower mantlet + wide perforated nozzle shroud + glowing orange core!
    add_bevel_box("mantlet", (0.38, 0, 0.22), (0.24, 0.36, 0.26), m_brass, bevel=0.035)
    add_cyl("pipe_main", (0.64, 0, 0.22), 0.11, 0.40, m_iron, verts=18, rot=(0, math.pi * 0.5, 0))
    add_cyl("nozzle_shroud", (0.94, 0, 0.22), 0.17, 0.34, m_brass, verts=18, rot=(0, math.pi * 0.5, 0), bevel=0.025)
    add_cyl("nozzle_core", (1.08, 0, 0.22), 0.11, 0.10, m_glow, verts=16, rot=(0, math.pi * 0.5, 0))
    # Pilot flame collar ring
    add_cyl("nozzle_lip", (1.10, 0, 0.22), 0.185, 0.055, m_iron, verts=18, rot=(0, math.pi * 0.5, 0))
    export_glb("tank_flame_turret.glb")


# ---------------------------------------------------------------------------
# 3. ML-09 铁砧布雷 (Minelayer — Indigo + Dozer Plow + Cyan EM Coils + Rear Mine Drum)
# ---------------------------------------------------------------------------
def build_mine():
    # --- HULL ---
    reset_scene()
    m_ind = make_mat("mine_ind", "#5c48b8", metallic=0.24, roughness=0.50)
    m_dark = make_mat("mine_dark", "#362b6e", metallic=0.30, roughness=0.55)
    m_iron = make_mat("mine_iron", "#4e5666", metallic=0.68, roughness=0.44)
    m_yel = make_mat("mine_yel", "#ebb828", metallic=0.35, roughness=0.45)
    m_cyan = make_mat("mine_cyan", "#2cecff", metallic=0.2, roughness=0.2, emissive_hex="#18e4ff", emissive_strength=2.2)

    build_tracks(length=1.48, track_y=0.56, track_w=0.30, track_h=0.36, num_wheels=5, skirt_mat=m_iron, trim_mat=m_ind, heavy=True)
    add_bevel_box("hull_main", (-0.04, 0, 0.46), (1.36, 0.92, 0.34), m_ind, bevel=0.045, segs=2, slope_front=0.18, taper_top=0.92)
    add_bevel_box("glacis", (0.58, 0, 0.44), (0.34, 0.84, 0.24), m_ind, bevel=0.025, rot=(0, 0.42, 0))
    # Heavy angled toothed front dozer plow blade with yellow hazard stripes!
    add_bevel_box("plow_blade", (0.96, 0, 0.26), (0.10, 1.38, 0.44), m_iron, bevel=0.02, rot=(0, -0.34, 0))
    for s in (-0.42, -0.14, 0.14, 0.42):
        add_bevel_box(f"plow_stripe_{s}", (1.01, s, 0.28), (0.03, 0.11, 0.34), m_yel, bevel=0.005, rot=(0, -0.34, 0))
    for k in range(6):
        ty = -0.55 + k * 0.22
        add_bevel_box(f"plow_tooth_{k}", (1.08, ty, 0.07), (0.14, 0.08, 0.08), m_iron, bevel=0.015)
    for side in (-1, 1):
        add_bevel_box(f"plow_arm_{side}", (0.76, side * 0.32, 0.26), (0.42, 0.09, 0.10), m_iron, bevel=0.015)
    # Rear mounted electromagnetic mine-layer drum roller glowing cyan!
    add_cyl("mine_drum", (-0.82, 0, 0.62), 0.22, 0.74, m_iron, verts=20, rot=(math.pi * 0.5, 0, 0), bevel=0.025)
    for by in (-0.22, 0.22):
        add_cyl(f"mine_glow_{by}", (-0.82, by, 0.62), 0.23, 0.055, m_cyan, verts=20, rot=(math.pi * 0.5, 0, 0))
    for side in (-1, 1):
        add_bevel_box(f"drum_arm_{side}", (-0.68, side * 0.44, 0.56), (0.36, 0.08, 0.14), m_iron, bevel=0.015, rot=(0, -0.35, 0))
    add_cyl("turret_ring", (0.02, 0, 0.64), 0.42, 0.06, m_dark, verts=20)
    export_glb("tank_mine_hull.glb")

    # --- TURRET ---
    reset_scene()
    m_ind = make_mat("mine_ind2", "#6854c8", metallic=0.24, roughness=0.48)
    m_dark = make_mat("mine_dark2", "#352a6b", metallic=0.35, roughness=0.52)
    m_iron = make_mat("mine_iron2", "#505a6c", metallic=0.72, roughness=0.38)
    m_cyan = make_mat("mine_cyan2", "#2cecff", metallic=0.2, roughness=0.2, emissive_hex="#18e4ff", emissive_strength=2.4)

    # Hexagonal armored turret
    add_cyl("tur_hex", (-0.02, 0, 0.21), 0.46, 0.38, m_ind, verts=8, bevel=0.045, top_scale=0.88, smooth=False)
    add_cyl("hatch", (-0.08, 0, 0.42), 0.18, 0.08, m_dark, verts=14, bevel=0.015)
    # Glowing cyan electromagnetic ribbed coils on BOTH cheeks!
    for side in (-1, 1):
        cy = side * 0.44
        add_cyl(f"coil_core_{side}", (0.04, cy, 0.22), 0.095, 0.36, m_cyan, verts=16, rot=(0, math.pi * 0.5, 0))
        for rx in (-0.12, -0.04, 0.04, 0.12):
            add_cyl(f"coil_rib_{side}_{rx}", (0.04 + rx, cy, 0.22), 0.112, 0.032, m_iron, verts=16, rot=(0, math.pi * 0.5, 0))
    # Heavy stout mortar cannon
    add_bevel_box("mantlet", (0.38, 0, 0.21), (0.20, 0.34, 0.24), m_dark, bevel=0.03)
    add_cyl("mortar_barrel", (0.72, 0, 0.21), 0.125, 0.58, m_iron, verts=18, rot=(0, math.pi * 0.5, 0), bevel=0.02)
    export_glb("tank_mine_turret.glb")


# ---------------------------------------------------------------------------
# 4. RG-04 苍穹磁轨 (Railgun — Ceramic White + Slate Titanium + Twin Cyan Rails)
# ---------------------------------------------------------------------------
def build_rail():
    # --- HULL ---
    reset_scene()
    m_white = make_mat("rail_white", "#dfe7f2", metallic=0.20, roughness=0.38)
    m_slate = make_mat("rail_slate", "#343e52", metallic=0.62, roughness=0.44)
    m_cyan = make_mat("rail_cyan", "#00ebff", metallic=0.15, roughness=0.2, emissive_hex="#00e4ff", emissive_strength=2.5)

    build_tracks(length=1.56, track_y=0.52, track_w=0.26, track_h=0.33, num_wheels=5, skirt_mat=m_slate, trim_mat=m_white)
    # Sleek extended ceramic-white beveled sniper hull
    add_bevel_box("hull_main", (-0.02, 0, 0.42), (1.48, 0.84, 0.30), m_white, bevel=0.045, segs=2, slope_front=0.24, slope_back=0.10, taper_top=0.90)
    add_bevel_box("glacis", (0.64, 0, 0.40), (0.38, 0.78, 0.20), m_white, bevel=0.025, rot=(0, 0.34, 0))
    add_bevel_box("front_visor", (0.42, 0, 0.54), (0.18, 0.24, 0.08), m_slate, bevel=0.015)
    add_bevel_box("front_glow", (0.50, 0, 0.54), (0.04, 0.14, 0.04), m_cyan, bevel=0.006)
    # Rear dark vents & exhaust
    add_bevel_box("rear_vent", (-0.60, 0, 0.52), (0.28, 0.62, 0.12), m_slate, bevel=0.02)
    add_cyl("turret_ring", (-0.04, 0, 0.58), 0.40, 0.05, m_slate, verts=20)
    export_glb("tank_rail_hull.glb")

    # --- TURRET ---
    reset_scene()
    m_white = make_mat("rail_white2", "#e8effa", metallic=0.22, roughness=0.36)
    m_slate = make_mat("rail_slate2", "#3a455b", metallic=0.72, roughness=0.36)
    m_steel = make_mat("rail_steel2", "#8e9eb8", metallic=0.80, roughness=0.28)
    m_cyan = make_mat("rail_cyan2", "#00f0ff", metallic=0.15, roughness=0.15, emissive_hex="#00ecff", emissive_strength=2.8)
    m_amber = make_mat("rail_amber", "#ffae24", metallic=0.2, roughness=0.2, emissive_hex="#ff9900", emissive_strength=1.5)

    # Low-profile swept angular sniper turret
    add_bevel_box("tur_main", (-0.10, 0, 0.18), (0.94, 0.74, 0.32), m_white, bevel=0.06, segs=2, slope_front=0.14, slope_back=0.12, taper_top=0.84)
    # Glowing electric-cyan plasma capacitor spine along roof!
    add_bevel_box("cap_housing", (-0.14, 0, 0.35), (0.58, 0.24, 0.07), m_slate, bevel=0.015)
    add_bevel_box("cap_core", (-0.14, 0, 0.385), (0.50, 0.14, 0.045), m_cyan, bevel=0.01)
    # Cheek tri-lens optical targeting pod!
    add_bevel_box("opt_pod", (-0.04, -0.44, 0.20), (0.34, 0.18, 0.22), m_slate, bevel=0.025)
    add_cyl("opt_lens1", (0.14, -0.44, 0.24), 0.045, 0.04, m_cyan, verts=12, rot=(0, math.pi * 0.5, 0))
    add_cyl("opt_lens2", (0.14, -0.44, 0.15), 0.032, 0.04, m_amber, verts=10, rot=(0, math.pi * 0.5, 0))
    # Long twin parallel superconducting railgun barrels + glowing cyan energy channels!
    add_bevel_box("rail_base", (0.44, 0, 0.18), (0.28, 0.42, 0.22), m_slate, bevel=0.025)
    for side in (-1, 1):
        ry = side * 0.145
        # Upper & lower rail bars framing glowing plasma core
        add_bevel_box(f"rail_top_{side}", (1.04, ry, 0.235), (1.16, 0.095, 0.055), m_slate, bevel=0.01)
        add_bevel_box(f"rail_bot_{side}", (1.04, ry, 0.125), (1.16, 0.095, 0.055), m_slate, bevel=0.01)
        add_bevel_box(f"rail_glow_{side}", (0.98, ry, 0.18), (0.96, 0.055, 0.065), m_cyan, bevel=0.008)
        # Precision slotted rail muzzle tip
        add_bevel_box(f"rail_tip_{side}", (1.58, ry, 0.18), (0.16, 0.12, 0.17), m_steel, bevel=0.015)
    export_glb("tank_rail_turret.glb")


# ---------------------------------------------------------------------------
# 5. DR-12 蜂后母车 (Drone Carrier — Royal Plum + Antique Gold + Honeycomb Flight Deck)
# ---------------------------------------------------------------------------
def build_drone_carrier():
    # --- HULL ---
    reset_scene()
    m_plum = make_mat("dr_plum", "#8c3d7c", metallic=0.26, roughness=0.48)
    m_dark = make_mat("dr_dark", "#4b1f47", metallic=0.35, roughness=0.52)
    m_gold = make_mat("dr_gold", "#e4b23c", metallic=0.80, roughness=0.32)
    m_deck = make_mat("dr_deck", "#383e4e", metallic=0.55, roughness=0.48)

    build_tracks(length=1.58, track_y=0.58, track_w=0.28, track_h=0.35, num_wheels=5, skirt_mat=m_plum, trim_mat=m_gold, heavy=True)
    # Wide prestige armored carrier hull
    add_bevel_box("hull_main", (-0.02, 0, 0.46), (1.48, 0.98, 0.36), m_plum, bevel=0.05, segs=2, slope_front=0.22, taper_top=0.92)
    # Sloped gold-trimmed front glacis
    add_bevel_box("glacis", (0.64, 0, 0.44), (0.36, 0.88, 0.24), m_plum, bevel=0.025, rot=(0, 0.40, 0))
    for side in (-1, 1):
        add_bevel_box(f"g_rail_{side}", (0.10, side * 0.48, 0.65), (0.58, 0.04, 0.04), m_gold, bevel=0.008)
        add_bevel_box(f"bay_{side}", (-0.18, side * 0.52, 0.50), (0.48, 0.16, 0.20), m_dark, bevel=0.02)
        add_bevel_box(f"bay_trim_{side}", (-0.18, side * 0.59, 0.50), (0.44, 0.03, 0.05), m_gold, bevel=0.006)
    # Rear gold-trimmed hexagonal honeycomb drone launch deck!
    add_bevel_box("deck_frame", (-0.42, 0, 0.65), (0.58, 0.72, 0.06), m_gold, bevel=0.015)
    add_bevel_box("deck_pad", (-0.42, 0, 0.675), (0.50, 0.64, 0.03), m_deck, bevel=0.006)
    for gx in (-0.54, -0.42, -0.30):
        for gy in (-0.20, 0.0, 0.20):
            add_cyl(f"hex_{gx}_{gy}", (gx, gy, 0.692), 0.068, 0.016, m_gold, verts=6, smooth=False)
    add_cyl("turret_ring", (0.20, 0, 0.65), 0.36, 0.06, m_gold, verts=20)
    export_glb("tank_drone_hull.glb")

    # --- TURRET (Pivot at (0, 0, 0), mounted slightly forward at x=+0.20, z=0.66) ---
    reset_scene()
    m_plum = make_mat("dr_plum2", "#9e488d", metallic=0.26, roughness=0.46)
    m_gold = make_mat("dr_gold2", "#efc044", metallic=0.82, roughness=0.28)
    m_gun = make_mat("dr_gun", "#7c889e", metallic=0.78, roughness=0.32)
    m_amber = make_mat("dr_amber", "#ffbe2e", metallic=0.15, roughness=0.2, emissive_hex="#ffaa14", emissive_strength=2.2)

    add_cyl("tur_base", (0, 0, 0.18), 0.36, 0.32, m_plum, verts=18, bevel=0.04, top_scale=0.84)
    # Ornate golden radar command dome on top
    add_sphere("tur_dome", (0, 0, 0.32), 0.25, m_gold, segs=18, rings=10, scale=(1, 1, 0.72), half_top=True)
    # Glowing amber optics pods
    for side in (-1, 1):
        add_cyl(f"opt_h_{side}", (0.10, side * 0.32, 0.20), 0.08, 0.08, m_gold, verts=12, rot=(math.pi * 0.5, 0, 0))
        add_sphere(f"opt_g_{side}", (0.14, side * 0.35, 0.20), 0.055, m_amber, segs=10, rings=6)
    # Golden mantlet + compact defense cannon
    add_cyl("mantlet", (0.32, 0, 0.19), 0.10, 0.18, m_gold, verts=14, rot=(0, math.pi * 0.5, 0), bevel=0.015)
    add_cyl("barrel", (0.64, 0, 0.19), 0.055, 0.54, m_gun, verts=14, rot=(0, math.pi * 0.5, 0))
    add_cyl("muzzle", (0.90, 0, 0.19), 0.075, 0.12, m_gold, verts=14, rot=(0, math.pi * 0.5, 0), bevel=0.012)
    export_glb("tank_drone_turret.glb")

    # --- AUTONOMOUS ORBITING 3D HEX DRONE ---
    reset_scene()
    m_plum = make_mat("du_plum", "#a24ec4", metallic=0.35, roughness=0.42)
    m_gold = make_mat("du_gold", "#f5c844", metallic=0.85, roughness=0.25)
    m_glow = make_mat("du_glow", "#ffe470", metallic=0.1, roughness=0.2, emissive_hex="#ffd030", emissive_strength=2.4)
    add_cyl("core", (0, 0, 0), 0.24, 0.10, m_plum, verts=6, bevel=0.015, smooth=False)
    add_sphere("eye", (0, 0, 0.06), 0.11, m_glow, segs=12, rings=8)
    for k in range(3):
        ang = k * math.tau / 3.0
        add_bevel_box(f"wing_{k}", (math.cos(ang) * 0.24, math.sin(ang) * 0.24, 0), (0.20, 0.09, 0.04), m_gold, bevel=0.008, rot=(0, 0, ang))
    export_glb("drone_unit.glb")


# ---------------------------------------------------------------------------
# 6. Ironclad Enemy Assault Tank (Crimson + Forged Iron + Spiked Ram + Red Visor)
# ---------------------------------------------------------------------------
def build_enemy_tank():
    # --- HULL ---
    reset_scene()
    m_red = make_mat("en_red", "#b82c32", metallic=0.25, roughness=0.52)
    m_iron = make_mat("en_iron", "#3b424f", metallic=0.68, roughness=0.44)
    m_dark = make_mat("en_dark", "#262b34", metallic=0.55, roughness=0.52)

    build_tracks(length=1.40, track_y=0.50, track_w=0.26, track_h=0.34, num_wheels=5, skirt_mat=m_iron, trim_mat=m_red)
    add_bevel_box("hull_main", (-0.02, 0, 0.44), (1.28, 0.82, 0.34), m_red, bevel=0.045, segs=2, slope_front=0.22, taper_top=0.88)
    add_bevel_box("glacis", (0.56, 0, 0.42), (0.32, 0.74, 0.22), m_red, bevel=0.02, rot=(0, 0.42, 0))
    # Forged-iron armored side chevrons
    for side in (-1, 1):
        add_bevel_box(f"armor_{side}", (0.04, side * 0.44, 0.46), (0.68, 0.08, 0.22), m_iron, bevel=0.015)
    # Aggressive spiked iron front bumper!
    add_bevel_box("bumper", (0.76, 0, 0.22), (0.14, 0.86, 0.16), m_iron, bevel=0.02)
    for k in range(5):
        sy = -0.34 + k * 0.17
        add_cyl(f"spike_{k}", (0.88, sy, 0.22), 0.06, 0.18, m_iron, verts=6, rot=(0, math.pi * 0.5, 0), top_scale=0.1, smooth=False)
    # Vertical rear exhaust chimney
    add_cyl("chimney", (-0.64, -0.30, 0.64), 0.05, 0.40, m_dark, verts=10, rot=(0, -0.18, 0))
    add_cyl("turret_ring", (0.0, 0, 0.61), 0.38, 0.06, m_dark, verts=18)
    export_glb("enemy_tank_hull.glb")

    # --- TURRET ---
    reset_scene()
    m_red = make_mat("en_red2", "#c83238", metallic=0.25, roughness=0.50)
    m_iron = make_mat("en_iron2", "#3e4654", metallic=0.70, roughness=0.42)
    m_visor = make_mat("en_visor", "#ff2626", metallic=0.1, roughness=0.15, emissive_hex="#ff1e22", emissive_strength=3.0)

    add_bevel_box("tur_body", (-0.04, 0, 0.20), (0.76, 0.70, 0.36), m_red, bevel=0.06, segs=2, slope_front=0.14, taper_top=0.82)
    # Sinister glowing red optical visor slits on turret cheeks!
    for side in (-1, 1):
        add_bevel_box(f"visor_f_{side}", (0.16, side * 0.35, 0.21), (0.28, 0.06, 0.11), m_iron, bevel=0.01)
        add_bevel_box(f"visor_g_{side}", (0.17, side * 0.375, 0.21), (0.22, 0.03, 0.05), m_visor, bevel=0.005)
    add_cyl("hatch", (-0.10, 0, 0.40), 0.16, 0.07, m_red, verts=14, bevel=0.014)
    # Heavy gunmetal cannon & muzzle brake
    add_bevel_box("mantlet", (0.34, 0, 0.20), (0.20, 0.34, 0.22), m_iron, bevel=0.03)
    add_cyl("barrel", (0.74, 0, 0.20), 0.078, 0.66, m_iron, verts=16, rot=(0, math.pi * 0.5, 0))
    add_cyl("muzzle", (1.08, 0, 0.20), 0.105, 0.18, m_iron, verts=16, rot=(0, math.pi * 0.5, 0), bevel=0.018)
    export_glb("enemy_tank_turret.glb")


# ---------------------------------------------------------------------------
# 7. Starfall Dreadnought Boss Tank (Obsidian + Crimson + Brass Siege Ram + Twin Cannons + Molten Core)
# ---------------------------------------------------------------------------
def build_boss_tank():
    # --- HULL ---
    reset_scene()
    m_obs = make_mat("boss_obs", "#303848", metallic=0.45, roughness=0.48)
    m_red = make_mat("boss_red", "#c83236", metallic=0.25, roughness=0.50)
    m_gold = make_mat("boss_gold", "#cf9d3a", metallic=0.78, roughness=0.34)
    m_dark = make_mat("boss_dark", "#1e232e", metallic=0.55, roughness=0.52)

    build_tracks(length=1.84, track_y=0.66, track_w=0.34, track_h=0.42, num_wheels=6, skirt_mat=m_obs, trim_mat=m_gold, heavy=True)
    # Massive layered fortress hull
    add_bevel_box("hull_low", (-0.04, 0, 0.50), (1.68, 1.06, 0.38), m_obs, bevel=0.055, segs=2, slope_front=0.20, taper_top=0.92)
    add_bevel_box("hull_up", (-0.08, 0, 0.72), (1.28, 0.94, 0.20), m_obs, bevel=0.04, slope_front=0.14)
    # Crimson war-paint chevron stripes
    for side in (-1, 1):
        add_bevel_box(f"stripe_{side}", (0.48, side * 0.30, 0.66), (0.36, 0.12, 0.03), m_red, bevel=0.005, rot=(0, 0.25, side * 0.35))
        add_bevel_box(f"side_red_{side}", (0.40, side * 0.82, 0.36), (0.32, 0.06, 0.24), m_red, bevel=0.01)
    # Heavy brass-trimmed spiked siege ram at front!
    add_bevel_box("ram_main", (1.02, 0, 0.28), (0.18, 1.24, 0.42), m_obs, bevel=0.025, rot=(0, -0.32, 0))
    add_bevel_box("ram_top", (1.02, 0, 0.48), (0.22, 1.28, 0.06), m_gold, bevel=0.012, rot=(0, -0.32, 0))
    for k in range(6):
        sy = -0.45 + k * 0.18
        add_cyl(f"ram_spike_{k}", (1.16, sy, 0.14), 0.065, 0.24, m_gold, verts=6, rot=(0, math.pi * 0.5, 0), top_scale=0.15, smooth=False)
    # Rear twin exhaust stacks & fuel drum
    add_cyl("rear_drum", (-0.92, 0, 0.58), 0.15, 0.78, m_dark, verts=16, rot=(math.pi * 0.5, 0, 0), bevel=0.02)
    for side in (-1, 1):
        add_cyl(f"exh_{side}", (-0.82, side * 0.30, 0.84), 0.055, 0.36, m_dark, verts=10, rot=(0, -0.25, 0))
    add_cyl("turret_ring", (-0.04, 0, 0.84), 0.50, 0.07, m_dark, verts=22)
    export_glb("boss_tank_hull.glb")

    # --- TURRET ---
    reset_scene()
    m_obs = make_mat("boss_obs2", "#343d50", metallic=0.48, roughness=0.45)
    m_red = make_mat("boss_red2", "#d2363a", metallic=0.25, roughness=0.48)
    m_gold = make_mat("boss_gold2", "#dfa938", metallic=0.82, roughness=0.30)
    m_gun = make_mat("boss_gun2", "#6c768a", metallic=0.80, roughness=0.32)
    m_core = make_mat("boss_core", "#ffad22", metallic=0.1, roughness=0.15, emissive_hex="#ff9610", emissive_strength=3.0)

    # Towering bunker turret with crimson stripes
    add_bevel_box("tur_main", (-0.08, 0, 0.26), (1.02, 0.94, 0.48), m_obs, bevel=0.07, segs=2, slope_front=0.14, taper_top=0.84)
    add_bevel_box("tur_stripe", (0.14, 0, 0.51), (0.48, 0.16, 0.03), m_red, bevel=0.005)
    # Glowing molten-amber ribbed reactor dome on top!
    add_cyl("core_collar", (-0.12, 0, 0.52), 0.28, 0.08, m_gold, verts=20, bevel=0.015)
    add_sphere("core_dome", (-0.12, 0, 0.54), 0.24, m_core, segs=18, rings=10, half_top=True)
    # Massive twin parallel brass-ringed siege cannons!
    add_bevel_box("mantlet", (0.46, 0, 0.24), (0.28, 0.58, 0.30), m_obs, bevel=0.035)
    for side in (-1, 1):
        by = side * 0.17
        add_cyl(f"b_base_{side}", (0.64, by, 0.24), 0.105, 0.28, m_gold, verts=16, rot=(0, math.pi * 0.5, 0), bevel=0.015)
        add_cyl(f"b_mid_{side}", (1.02, by, 0.24), 0.085, 0.72, m_gun, verts=18, rot=(0, math.pi * 0.5, 0))
        add_cyl(f"b_ring_{side}", (1.12, by, 0.24), 0.102, 0.09, m_gold, verts=16, rot=(0, math.pi * 0.5, 0), bevel=0.012)
        add_cyl(f"b_muz_{side}", (1.42, by, 0.24), 0.118, 0.24, m_obs, verts=16, rot=(0, math.pi * 0.5, 0), bevel=0.02)
    export_glb("boss_tank_turret.glb")


# ---------------------------------------------------------------------------
# 8. Sculpted Diorama Props: Hazard Barrel, Supply Crate, Stylized Pine, Boulders
# ---------------------------------------------------------------------------
def build_props():
    # --- High-Explosive Red Hazard Oil Barrel ---
    reset_scene()
    m_red = make_mat("bar_red", "#d6322c", metallic=0.35, roughness=0.45)
    m_yel = make_mat("bar_yel", "#f6c634", metallic=0.22, roughness=0.42)
    m_iron = make_mat("bar_iron", "#48505e", metallic=0.72, roughness=0.40)
    m_blk = make_mat("bar_blk", "#22262f", metallic=0.25, roughness=0.60)

    add_cyl("drum", (0, 0, 0.50), 0.36, 1.00, m_red, verts=24, bevel=0.02)
    # Twin bright yellow horizontal hazard bands
    for hz in (0.22, 0.78):
        add_cyl(f"band_{hz}", (0, 0, hz), 0.368, 0.14, m_yel, verts=24)
    # Raised dark-iron reinforcing ribs & top/bottom rims
    for rz in (0.04, 0.36, 0.64, 0.96):
        add_cyl(f"rib_{rz}", (0, 0, rz), 0.386, 0.055, m_iron, verts=24, bevel=0.01)
    # Vertical bolted iron seam bar
    add_bevel_box("seam", (0, 0.365, 0.50), (0.06, 0.05, 0.96), m_iron, bevel=0.01)
    # Detailed top fuel cap & vent plug
    add_cyl("cap", (0.12, -0.10, 1.03), 0.085, 0.08, m_iron, verts=14, bevel=0.015)
    add_cyl("vent", (-0.14, 0.10, 1.015), 0.045, 0.04, m_iron, verts=10)
    # Diamond yellow warning emblem on sides
    for ang in (0.0, math.pi * 0.5, math.pi, -math.pi * 0.5):
        ex, ey = math.cos(ang) * 0.365, math.sin(ang) * 0.365
        add_bevel_box(f"warn_{ang:.1f}", (ex, ey, 0.50), (0.03, 0.18, 0.18), m_yel, bevel=0.005, rot=(math.pi * 0.25, 0, ang))
        add_bevel_box(f"warn_in_{ang:.1f}", (math.cos(ang) * 0.376, math.sin(ang) * 0.376, 0.50), (0.015, 0.08, 0.08), m_blk, bevel=0.003, rot=(math.pi * 0.25, 0, ang))
    export_glb("prop_barrel.glb")

    # --- Tactical Wooden Military Supply Crate ---
    reset_scene()
    m_wood = make_mat("cr_wood", "#b5763c", metallic=0.05, roughness=0.72)
    m_wood_d = make_mat("cr_wood_d", "#8a5628", metallic=0.05, roughness=0.76)
    m_iron = make_mat("cr_iron", "#434a58", metallic=0.70, roughness=0.42)
    m_brass = make_mat("cr_brass", "#d4a43e", metallic=0.80, roughness=0.32)

    # Recessed inner wooden core
    add_bevel_box("core", (0, 0, 0.44), (1.06, 0.86, 0.80), m_wood_d, bevel=0.02)
    # Outer raised timber perimeter rails + diagonal X-braces on front/back/top
    for sz in (0.08, 0.80):
        add_bevel_box(f"rim_z_{sz}", (0, 0, sz), (1.14, 0.94, 0.11), m_wood, bevel=0.018)
    for sx in (-0.51, 0.51):
        for sy in (-0.41, 0.41):
            add_bevel_box(f"post_{sx}_{sy}", (sx, sy, 0.44), (0.12, 0.12, 0.84), m_wood, bevel=0.018)
    # Diagonal oak cross-bracing on front, back, and lid
    for side in (-1, 1):
        add_bevel_box(f"diag1_{side}", (0, side * 0.44, 0.44), (0.98, 0.06, 0.10), m_wood, bevel=0.012, rot=(0, 0.62, 0))
        add_bevel_box(f"diag2_{side}", (0, side * 0.44, 0.44), (0.98, 0.06, 0.10), m_wood, bevel=0.012, rot=(0, -0.62, 0))
    add_bevel_box("top_d1", (0, 0, 0.85), (0.96, 0.10, 0.05), m_wood, bevel=0.01, rot=(0, 0, 0.62))
    add_bevel_box("top_d2", (0, 0, 0.85), (0.96, 0.10, 0.05), m_wood, bevel=0.01, rot=(0, 0, -0.62))
    # 8 bolted dark-iron corner brackets!
    for sx in (-0.52, 0.52):
        for sy in (-0.42, 0.42):
            for sz in (0.09, 0.79):
                add_bevel_box(f"brk_{sx}_{sy}_{sz}", (sx, sy, sz), (0.18, 0.18, 0.16), m_iron, bevel=0.015)
    # Twin front brass latches
    for lx in (-0.28, 0.28):
        add_bevel_box(f"latch_{lx}", (lx, -0.47, 0.68), (0.10, 0.06, 0.20), m_brass, bevel=0.012)
    export_glb("prop_crate.glb")

    # --- Sculpted Stylized Multi-Tiered Pine Tree ---
    reset_scene()
    m_bark = make_mat("pine_bark", "#6b482e", metallic=0.02, roughness=0.85)
    m_leaf1 = make_mat("pine_l1", "#205e3a", metallic=0.04, roughness=0.72)
    m_leaf2 = make_mat("pine_l2", "#2c7c48", metallic=0.04, roughness=0.68)
    m_leaf3 = make_mat("pine_l3", "#3ca15c", metallic=0.04, roughness=0.62)

    add_cyl("trunk", (0, 0, 0.36), 0.16, 0.72, m_bark, verts=10, top_scale=0.72)
    # 4 sculpted lobed star-bough tiers (organic miniature model tree, NOT smooth cone!)
    tiers = [
        (0.86, 0.78, 0.72, m_leaf1, 0.0),
        (1.38, 0.62, 0.68, m_leaf2, 0.42),
        (1.84, 0.46, 0.62, m_leaf2, 0.85),
        (2.22, 0.30, 0.52, m_leaf3, 1.25),
    ]
    for idx, (tz, rad, h, mat, twist) in enumerate(tiers):
        bm = bmesh.new()
        segs = 14
        bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=segs, radius1=rad, radius2=0.04, depth=h)
        for v in bm.verts:
            if v.co.z < 0:
                ang = math.atan2(v.co.y, v.co.x)
                # 7 scalloped pine bough lobes!
                lobe = 0.84 + 0.24 * math.sin(ang * 7.0 + twist)
                v.co.x *= lobe
                v.co.y *= lobe
                v.co.z -= 0.06 * max(0.0, math.sin(ang * 7.0 + twist))
        obj = new_obj(f"tier_{idx}", bm, mat, smooth=False)
        obj.location = (0, 0, tz)
        obj.rotation_euler = Euler((0, 0, twist), "XYZ")
    export_glb("prop_pine.glb")

    # --- Chiseled Multi-Faceted Diorama Boulder Cluster ---
    reset_scene()
    m_rock = make_mat("rock_main", "#6c7686", metallic=0.10, roughness=0.80)
    m_rock2 = make_mat("rock_sub", "#566070", metallic=0.10, roughness=0.84)

    def make_boulder(name, loc, scale, mat, seed):
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=2, radius=0.55)
        for v in bm.verts:
            n = (
                math.sin(v.co.x * 5.1 + seed) * 0.14
                + math.cos(v.co.y * 4.7 - seed) * 0.12
                + math.sin(v.co.z * 6.3 + seed * 1.7) * 0.10
            )
            v.co *= 1.0 + n
            v.co.x *= scale[0]
            v.co.y *= scale[1]
            v.co.z *= scale[2]
            if v.co.z < -0.18 * scale[2]:
                v.co.z = -0.18 * scale[2]
        obj = new_obj(name, bm, mat, smooth=False)
        obj.location = loc

    make_boulder("rock_a", (-0.12, -0.05, 0.34), (1.15, 0.92, 0.92), m_rock, 1.3)
    make_boulder("rock_b", (0.42, 0.24, 0.22), (0.72, 0.65, 0.62), m_rock2, 4.1)
    make_boulder("rock_c", (-0.42, 0.30, 0.16), (0.48, 0.44, 0.44), m_rock2, 7.8)
    export_glb("prop_rock.glb")


def main():
    print(f"Building high-craft miniature GLB models into {OUT_DIR} ...")
    build_scout()
    build_flame()
    build_mine()
    build_rail()
    build_drone_carrier()
    build_enemy_tank()
    build_boss_tank()
    build_props()
    print("ALL 19 BLENDER GLB ASSETS BUILT SUCCESSFULLY!")


if __name__ == "__main__":
    main()
