#!/usr/bin/env python3
"""Bedrock .geo.json -> Minecraft/Horizon item model JSON (elements).

Donusum kurallari engine/src/geo.rs ile AYNI:
  * kup:   from.x = -(origin.x + size.x), from.y = origin.y, from.z = origin.z (inflate eklenir)
  * pivot: (-px, py, pz)
  * rotasyon (derece): (-rx, -ry, rz), matris = Rz * Ry * Rx
  * kemik pivotlari mutlak; dunya = ebeveyn_dunya o kemik_yerel; kup = kemik_dunya o kup_yerel
  * yuz adlari (north=-z, east=+x, ...) ve UV koseleri geo.rs ile ayni (Java uzayinda).

Her kup TEK element olur: kutu, kupun donusmus merkezine oturtulur ve
"rotation": {"origin": merkez, "x","y","z"} (Horizon EulerXyz = Rz*Ry*Rx, keyfi aci;
bkz horizon-assets/src/model.rs:487-507, bake.rs:82-95) ile dondurulur. Tek eksenli
rotasyonlar klasik {"axis","angle"} bicimiyle yazilir.

GeckoLib esitligi: GeoItemRenderer modeli (0.5, 0.51, 0.5) blok kaydirarak cizer;
bu yuzden piksel koordinatlarina (8, 8.16, 8) eklenir ve SBW'nin display
degerleri (models/displaysettings/<gun>.item.json) aynen kullanilabilir.

Kullanim:
  python3 tools/geo_to_item_model.py GEO.json OUT.json --texture sbw:item/ak_47_model \
      [--display displaysettings.json] [--keep-all] [--hide BONE ...]
Yalnizca python3 standart kutuphanesi.
"""
import argparse, copy, json, math, re, sys

OFFSET = (8.0, 8.16, 8.0)  # GeckoLib GeoItemRenderer.preRender: translate(0.5, 0.51, 0.5)
FACES = ["north", "east", "south", "west", "up", "down"]
ATTACH = re.compile(r"^(Scope|Magazine|Barrel|Stock|Grip)(\d+)$")
SLOT_MAP = {"Scope": "scope", "Barrel": "barrel", "Magazine": "mag", "Stock": "stock", "Grip": "grip"}


# ---------------------------------------------------------------- matematik
def mat_mul(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3)] for i in range(3)]

def mat_vec(m, v):
    return [m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2] for i in range(3)]

def rot_matrix(r):  # radyan, Rz*Ry*Rx (geo.rs rotation_matrix)
    sx, cx = math.sin(r[0]), math.cos(r[0])
    sy, cy = math.sin(r[1]), math.cos(r[1])
    sz, cz = math.sin(r[2]), math.cos(r[2])
    rx = [[1, 0, 0], [0, cx, -sx], [0, sx, cx]]
    ry = [[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]]
    rz = [[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]]
    return mat_mul(rz, mat_mul(ry, rx))

ID = ([[1, 0, 0], [0, 1, 0], [0, 0, 1]], [0.0, 0.0, 0.0])

def about(pivot, rot):
    if rot == [0.0, 0.0, 0.0]:
        return ID
    m = rot_matrix(rot)
    mp = mat_vec(m, pivot)
    return (m, [pivot[i] - mp[i] for i in range(3)])

def then_after(a, b):  # a(b(p))
    m = mat_mul(a[0], b[0])
    t0 = mat_vec(a[0], b[1])
    return (m, [t0[i] + a[1][i] for i in range(3)])

def apply(a, p):
    r = mat_vec(a[0], p)
    return [r[i] + a[1][i] for i in range(3)]

def b2j_rot(r):
    return [-math.radians(r[0]), -math.radians(r[1]), math.radians(r[2])]

def b2j_pt(p):
    return [-p[0], p[1], p[2]]

def euler_xyz(m):
    """m = Rz(z)*Ry(y)*Rx(x) icin (x, y, z) derece."""
    sy = max(-1.0, min(1.0, -m[2][0]))
    y = math.asin(sy)
    if abs(sy) < 0.999999:
        x = math.atan2(m[2][1], m[2][2])
        z = math.atan2(m[1][0], m[0][0])
    else:  # gimbal kilidi: z=0 sec
        z = 0.0
        x = math.atan2(-m[1][2], m[1][1])
    return [math.degrees(x), math.degrees(y), math.degrees(z)]

def is_identity(m, eps=1e-6):
    return all(abs(m[i][j] - (1.0 if i == j else 0.0)) < eps for i in range(3) for j in range(3))


# ---------------------------------------------------------------- Horizon bake taklidi (dogrulama)
CORNERS = {  # bake.rs corners()
    "down": [[0, 0, 1], [0, 0, 0], [1, 0, 0], [1, 0, 1]],
    "up": [[0, 1, 0], [0, 1, 1], [1, 1, 1], [1, 1, 0]],
    "north": [[1, 1, 0], [1, 0, 0], [0, 0, 0], [0, 1, 0]],
    "south": [[0, 1, 1], [0, 0, 1], [1, 0, 1], [1, 1, 1]],
    "west": [[0, 1, 0], [0, 0, 0], [0, 0, 1], [0, 1, 1]],
    "east": [[1, 1, 1], [1, 0, 1], [1, 0, 0], [1, 1, 0]],
}

def horizon_face(el, face):
    """Elementin yuzunu Horizon bake.rs gibi kurar: [(pos_px, (u,v)_0..16)]*4."""
    f, t = el["from"], el["to"]
    pos = [[f[i] if s[i] == 0 else t[i] for i in range(3)] for s in CORNERS[face]]
    rot = el.get("rotation")
    if rot:
        if "axis" in rot:
            r = [0.0, 0.0, 0.0]
            r["xyz".index(rot["axis"])] = math.radians(rot["angle"])
        else:
            r = [math.radians(rot.get(k, 0.0)) for k in "xyz"]
        m = rot_matrix(r)
        o = rot["origin"]
        pos = [[a + b for a, b in zip(mat_vec(m, [p[i] - o[i] for i in range(3)]), o)] for p in pos]
    u1, v1, u2, v2 = el["faces"][face]["uv"]
    uvs = [(u1, v1), (u1, v2), (u2, v2), (u2, v1)]  # corner i (rotation 0)
    return list(zip(pos, uvs))


# ---------------------------------------------------------------- ana is
def hidden_by_default(name, extra):
    if name in extra:
        return True
    m = ATTACH.match(name)
    return bool(m) and int(m.group(2)) != 0  # ItemModelHelper: index != secili(0) -> gizli

def _prepare_bones(geo):
    g = geo["minecraft:geometry"][0]
    d = g.get("description", {})
    tw, th = float(d.get("texture_width", 64)), float(d.get("texture_height", 64))
    bones = g.get("bones", [])
    byname = {b["name"]: i for i, b in enumerate(bones)}
    local = [about(b2j_pt(b.get("pivot", [0, 0, 0])), b2j_rot(b.get("rotation", [0, 0, 0]))) for b in bones]
    world = [None] * len(bones)

    def resolve(i, depth=0):
        if world[i] is None:
            p = byname.get(bones[i].get("parent"))
            if p is None or depth > len(bones):
                world[i] = local[i]
            else:
                world[i] = then_after(resolve(p, depth + 1), local[i])
        return world[i]

    return tw, th, bones, byname, resolve


def _build_element(b, bw, c, tw, th, st, verify):
    o, s = c["origin"], c["size"]
    inf = float(c.get("inflate", 0.0))
    lo = [-(o[0] + s[0]) - inf, o[1] - inf, o[2] - inf]
    hi = [-o[0] + inf, o[1] + s[1] + inf, o[2] + s[2] + inf]
    pivot = b2j_pt(c.get("pivot", b.get("pivot", [0, 0, 0])))
    ca = about(pivot, b2j_rot(c.get("rotation", [0, 0, 0])))
    xf = then_after(bw, ca)
    m = xf[0]
    half = [(hi[i] - lo[i]) / 2 for i in range(3)]
    cl = [(hi[i] + lo[i]) / 2 for i in range(3)]
    cw = apply(xf, cl)
    C = [cw[i] + OFFSET[i] for i in range(3)]
    el = {"from": [round(C[i] - half[i], 5) for i in range(3)],
          "to": [round(C[i] + half[i], 5) for i in range(3)]}
    if is_identity(m):
        st["rot_none"] += 1
    else:
        ang = euler_xyz(m)
        nz = [k for k in range(3) if abs(ang[k]) > 1e-4]
        if abs(abs(-m[2][0]) - 1) < 1e-6:
            st["gimbal"] += 1
        rot = {"origin": [round(v, 5) for v in C]}
        if len(nz) == 1:
            st["rot_single"] += 1
            rot["axis"] = "xyz"[nz[0]]
            rot["angle"] = round(ang[nz[0]], 5)
        else:
            st["rot_multi"] += 1
            for k in range(3):
                rot["xyz"[k]] = round(ang[k], 5)
        el["rotation"] = rot
    if any(not (-16.0 <= v <= 32.0) for v in el["from"] + el["to"]):
        st["out_of_bounds"] += 1  # Horizon model.rs:397-399 reddeder
    faces = {}
    uv = c.get("uv")
    if isinstance(uv, dict):
        for fn in FACES:
            fu = uv.get(fn)
            if not fu or "uv" not in fu:
                continue
            u, v = fu["uv"]
            w, h = fu.get("uv_size", [0, 0])
            faces[fn] = [u, v, w, h]
    else:  # kutu UV (geo.rs box_uv_rects)
        u, v = (uv or [0, 0])
        W, H, D = (math.floor(x) for x in s)
        r = {"north": [u + D, v + D, W, H], "east": [u, v + D, D, H],
             "south": [u + D + W + D, v + D, W, H], "west": [u + D + W, v + D, D, H],
             "up": [u + D, v, W, D], "down": [u + D + W, v + D, W, -D]}
        if c.get("mirror"):
            r["east"], r["west"] = r["west"], r["east"]
            for k in r:
                r[k] = [r[k][0] + r[k][2], r[k][1], -r[k][2], r[k][3]]
        faces = r
    el["faces"] = {fn: {"uv": [round(u * 16 / tw, 5), round(v * 16 / th, 5),
                               round((u + w) * 16 / tw, 5), round((v + h) * 16 / th, 5)],
                        "texture": "#tex"} for fn, (u, v, w, h) in faces.items()}
    if not el["faces"]:
        return None
    st["faces"] += len(el["faces"])
    if verify:  # geo.rs kosesi == Horizon bake kosesi mi?
        for fn in el["faces"]:
            sel = CORNERS[fn]
            for (p, _), s3 in zip(horizon_face(el, fn), sel):
                loc = [hi[i] if s3[i] else lo[i] for i in range(3)]
                q = apply(xf, loc)
                e = max(abs(p[i] - (q[i] + OFFSET[i])) for i in range(3))
                st["max_err"] = max(st["max_err"], e)
    return el


def _vsub(a, b):
    return [a[0] - b[0], a[1] - b[1], a[2] - b[2]]


def _vdot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def _vcross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def _vnorm(a):
    l = math.sqrt(_vdot(a, a))
    return [a[0] / l, a[1] / l, a[2] / l] if l > 1e-8 else None


def _build_poly_mesh_elements(b, bw, tw, th, st):
    """Bedrock `poly_mesh` (AC-130H burnu, Kirov, FH-77BW, A-10A, J-16 vb.) ince yönlendirilmiş levhalara çevrilir."""
    pm = b.get("poly_mesh")
    if not pm:
        return []
    positions = pm.get("positions") or []
    uvs = pm.get("uvs") or []
    polys = pm.get("polys") or []
    norm_uv = bool(pm.get("normalized_uvs", False))
    out = []
    for poly in polys:
        if not isinstance(poly, list) or len(poly) < 3:
            continue
        pts = []
        p_uvs = []
        valid = True
        for vert in poly:
            pi = vert[0] if isinstance(vert, list) else vert
            ui = vert[2] if isinstance(vert, list) and len(vert) > 2 else pi
            if pi < 0 or pi >= len(positions):
                valid = False
                break
            q = apply(bw, b2j_pt(positions[pi]))
            pts.append([q[0] + OFFSET[0], q[1] + OFFSET[1], q[2] + OFFSET[2]])
            if 0 <= ui < len(uvs):
                u, v = uvs[ui][0], uvs[ui][1]
                if norm_uv:
                    p_uvs.append((u * 16.0, (1.0 - v) * 16.0))
                else:
                    p_uvs.append((u * 16.0 / tw, v * 16.0 / th))
        if not valid or len(pts) < 3:
            continue
        e1 = _vsub(pts[1], pts[0])
        u_ax = _vnorm(e1)
        if u_ax is None:
            continue
        n_ax = None
        for k in range(2, len(pts)):
            n_ax = _vnorm(_vcross(e1, _vsub(pts[k], pts[0])))
            if n_ax is not None:
                break
        if n_ax is None:
            continue
        v_ax = _vcross(n_ax, u_ax)
        m = [
            [u_ax[0], v_ax[0], n_ax[0]],
            [u_ax[1], v_ax[1], n_ax[1]],
            [u_ax[2], v_ax[2], n_ax[2]],
        ]
        p0 = pts[0]
        us = [_vdot(_vsub(p, p0), u_ax) for p in pts]
        vs = [_vdot(_vsub(p, p0), v_ax) for p in pts]
        u0, u1 = min(us), max(us)
        v0, v1 = min(vs), max(vs)
        hu, hv = (u1 - u0) * 0.5, (v1 - v0) * 0.5
        if hu < 1e-4 or hv < 1e-4:
            continue
        cu, cv = (u0 + u1) * 0.5, (v0 + v1) * 0.5
        C = [p0[i] + u_ax[i] * cu + v_ax[i] * cv for i in range(3)]
        hn = 0.04
        el = {
            "from": [round(C[0] - hu, 5), round(C[1] - hv, 5), round(C[2] - hn, 5)],
            "to": [round(C[0] + hu, 5), round(C[1] + hv, 5), round(C[2] + hn, 5)],
        }
        if not is_identity(m):
            ang = euler_xyz(m)
            nz = [k for k in range(3) if abs(ang[k]) > 1e-4]
            rot = {"origin": [round(v, 5) for v in C]}
            if len(nz) == 1:
                st["rot_single"] += 1
                rot["axis"] = "xyz"[nz[0]]
                rot["angle"] = round(ang[nz[0]], 5)
            else:
                st["rot_multi"] += 1
                for k in range(3):
                    rot["xyz"[k]] = round(ang[k], 5)
            el["rotation"] = rot
        else:
            st["rot_none"] += 1
        if p_uvs:
            umin = max(0.0, min(16.0, min(p[0] for p in p_uvs)))
            umax = max(0.0, min(16.0, max(p[0] for p in p_uvs)))
            vmin = max(0.0, min(16.0, min(p[1] for p in p_uvs)))
            vmax = max(0.0, min(16.0, max(p[1] for p in p_uvs)))
        else:
            umin, vmin, umax, vmax = 0.0, 0.0, 1.0, 1.0
        uv_rect = [round(umin, 5), round(vmin, 5), round(umax, 5), round(vmax, 5)]
        el["faces"] = {
            "south": {"uv": uv_rect, "texture": "#tex"},
            "north": {"uv": uv_rect, "texture": "#tex"},
        }
        st["faces"] += 2
        out.append(el)
    return out


def _scale_elements(element_lists, s):
    for lst in element_lists:
        for el in lst:
            el["from"] = [round(8.0 + (v - 8.0) * s, 5) for v in el["from"]]
            el["to"] = [round(8.0 + (v - 8.0) * s, 5) for v in el["to"]]
            if "rotation" in el and "origin" in el["rotation"]:
                el["rotation"]["origin"] = [round(8.0 + (v - 8.0) * s, 5) for v in el["rotation"]["origin"]]


def convert(geo, texture, display, keep_all, extra_hide, verify=True):
    tw, th, bones, byname, resolve = _prepare_bones(geo)

    def is_hidden(i):
        seen = 0
        while i is not None and seen <= len(bones):
            if hidden_by_default(bones[i]["name"], extra_hide):
                return True
            i = byname.get(bones[i].get("parent"))
            seen += 1
        return False

    st = dict(cubes=0, skipped_hidden=0, elements=0, faces=0, rot_none=0, rot_single=0,
              rot_multi=0, out_of_bounds=0, max_err=0.0, gimbal=0)
    elements = []
    for bi, b in enumerate(bones):
        bw = resolve(bi)
        hide = (not keep_all) and is_hidden(bi)
        for c in b.get("cubes", []):
            st["cubes"] += 1
            if hide:
                st["skipped_hidden"] += 1
                continue
            el = _build_element(b, bw, c, tw, th, st, verify)
            if el is not None:
                elements.append(el)

    st["auto_scale"] = 1.0
    if elements:
        d_max = max(abs(v - 8.0) for el in elements for v in el["from"] + el["to"])
        if d_max > 23.5:
            s = 23.5 / d_max
            st["auto_scale"] = round(s, 5)
            _scale_elements([elements], s)
            if display:
                for ctx in display.values():
                    old_scale = ctx.get("scale", [1.0, 1.0, 1.0])
                    ctx["scale"] = [min(4.0, round(v / s, 5)) for v in old_scale]
            st["out_of_bounds"] = sum(
                1 for el in elements if any(not (-16.0 <= v <= 32.0) for v in el["from"] + el["to"])
            )
    st["elements"] = len(elements)
    model = {"textures": {"tex": texture, "particle": texture}, "elements": elements}
    if display:
        model["display"] = display
    return model, st


def convert_split(geo, texture, display, extra_hide, verify=True):
    """Silah geometrisini ana govde + eklenti parcalarina ayirir (tek ortak auto-scale ve k_fp)."""
    tw, th, bones, byname, resolve = _prepare_bones(geo)

    def classify(i):
        chain = []
        seen = 0
        while i is not None and seen <= len(bones):
            chain.append(bones[i]["name"])
            i = byname.get(bones[i].get("parent"))
            seen += 1
        if any(name in extra_hide for name in chain):
            return None
        for name in chain:
            m = ATTACH.match(name)
            if m:
                return (SLOT_MAP[m.group(1)], int(m.group(2)))
        if any(name in ("Sight", "ironSight") for name in chain):
            return ("scope", 0)
        return "base"

    st = dict(cubes=0, skipped_hidden=0, elements=0, faces=0, rot_none=0, rot_single=0,
              rot_multi=0, out_of_bounds=0, max_err=0.0, gimbal=0, auto_scale=1.0, k_fp=1.0)
    base_elements = []
    parts = {}
    for bi, b in enumerate(bones):
        bw = resolve(bi)
        bucket = classify(bi)
        for c in b.get("cubes", []):
            st["cubes"] += 1
            if bucket is None:
                st["skipped_hidden"] += 1
                continue
            el = _build_element(b, bw, c, tw, th, st, verify)
            if el is None:
                continue
            if bucket == "base":
                base_elements.append(el)
            else:
                parts.setdefault(bucket, []).append(el)
        if bucket is not None and "poly_mesh" in b:
            pm_els = _build_poly_mesh_elements(b, bw, tw, th, st)
            if pm_els:
                if bucket == "base":
                    base_elements.extend(pm_els)
                else:
                    parts.setdefault(bucket, []).extend(pm_els)

    all_lists = [base_elements, *parts.values()]
    d_max = max(
        (abs(v - 8.0) for lst in all_lists for el in lst for v in el["from"] + el["to"]),
        default=0.0,
    )
    s = 23.5 / d_max if d_max > 23.5 else 1.0
    st["auto_scale"] = round(s, 5)
    if s < 1.0:
        _scale_elements(all_lists, s)

    k_fp = 1.0
    disp_out = None
    if display:
        disp_out = copy.deepcopy(display)
        H = [0.56, -0.52, -0.72]
        if "firstperson_righthand" in disp_out and isinstance(disp_out["firstperson_righthand"], dict):
            fp = disp_out["firstperson_righthand"]
            S_orig = fp.get("scale", [1.0, 1.0, 1.0])
            T_orig = fp.get("translation", [0.0, 0.0, 0.0])
            if max(S_orig) / s > 3.8:
                k_fp = min(1.0, 3.6 * s / max(S_orig))
                fp["scale"] = [round(v * k_fp / s, 5) for v in S_orig]
                fp["translation"] = [
                    round(16.0 * (k_fp * (H[i] + T_orig[i] / 16.0) - H[i]), 4)
                    for i in range(3)
                ]
            else:
                fp["scale"] = [round(v / s, 5) for v in S_orig]
        for ctx_name, ctx in disp_out.items():
            if ctx_name == "firstperson_righthand" or not isinstance(ctx, dict):
                continue
            ctx["scale"] = [min(4.0, round(v / s, 5)) for v in ctx.get("scale", [1.0, 1.0, 1.0])]

    st["k_fp"] = k_fp
    st["out_of_bounds"] = sum(
        1 for lst in all_lists for el in lst if any(not (-16.0 <= v <= 32.0) for v in el["from"] + el["to"])
    )
    st["elements"] = sum(len(lst) for lst in all_lists)

    def make_model(els):
        m = {"textures": {"tex": texture, "particle": texture}, "elements": els}
        if disp_out:
            m["display"] = copy.deepcopy(disp_out)
        return m

    base_model = make_model(base_elements)
    parts_models = {k: make_model(els) for k, els in sorted(parts.items()) if els}
    return base_model, parts_models, st



def convert_parts(geo, texture, extra_hide, groups, verify=True):
    """Arac geometrisini govde + hareketli parcalara (tekerlek, direksiyon) ayirir.
    groups: {kemik_adi: parca_adi}. Donus: (govde, {parca: model}, {parca: pivot_px}, st).
    Pivotlar govdeyle ayni olcekte model pikseli (Horizon element uzayi)."""
    tw, th, bones, byname, resolve = _prepare_bones(geo)

    def classify(i):
        seen = 0
        while i is not None and seen <= len(bones):
            name = bones[i]["name"]
            if hidden_by_default(name, extra_hide):
                return None
            if name in groups:
                return groups[name]
            i = byname.get(bones[i].get("parent"))
            seen += 1
        return "base"

    st = dict(cubes=0, skipped_hidden=0, elements=0, faces=0, rot_none=0, rot_single=0,
              rot_multi=0, out_of_bounds=0, max_err=0.0, gimbal=0, auto_scale=1.0)
    lists = {"base": []}
    for bi, b in enumerate(bones):
        bucket = classify(bi)
        for c in b.get("cubes", []):
            st["cubes"] += 1
            if bucket is None:
                st["skipped_hidden"] += 1
                continue
            el = _build_element(b, resolve(bi), c, tw, th, st, verify)
            if el is not None:
                lists.setdefault(bucket, []).append(el)
        if bucket is not None and "poly_mesh" in b:
            pm_els = _build_poly_mesh_elements(b, resolve(bi), tw, th, st)
            if pm_els:
                lists.setdefault(bucket, []).extend(pm_els)
    pivots = {}
    for bone, part in groups.items():
        i = byname.get(bone)
        if i is not None:
            w = apply(resolve(i), b2j_pt(bones[i].get("pivot", [0, 0, 0])))
            pivots[part] = [w[k] + OFFSET[k] for k in range(3)]
    all_lists = list(lists.values())
    d_max = max((abs(v - 8.0) for lst in all_lists for el in lst for v in el["from"] + el["to"]), default=0.0)
    s = 23.5 / d_max if d_max > 23.5 else 1.0
    st["auto_scale"] = round(s, 5)
    if s < 1.0:
        _scale_elements(all_lists, s)
    pivots = {k: [round(8.0 + (v - 8.0) * s, 5) for v in p] for k, p in pivots.items()}
    st["out_of_bounds"] = sum(1 for lst in all_lists for el in lst
                              if any(not (-16.0 <= v <= 32.0) for v in el["from"] + el["to"]))
    st["elements"] = sum(len(lst) for lst in all_lists)
    mk = lambda els: {"textures": {"tex": texture, "particle": texture}, "elements": els}
    return mk(lists.pop("base")), {k: mk(v) for k, v in lists.items()}, pivots, st

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("geo")
    ap.add_argument("out")
    ap.add_argument("--texture", required=True)
    ap.add_argument("--display", help="SBW displaysettings json (display blogu alinir)")
    ap.add_argument("--keep-all", action="store_true", help="eklenti/kol kemiklerini gizleme")
    ap.add_argument("--hide", nargs="*", default=["Hidden", "Righthand", "Lefthand", "humu2", "shell"],
                    help="ayrica gizlenecek kemikler (alt agaciyla)")
    a = ap.parse_args()
    geo = json.load(open(a.geo, encoding="utf-8"))
    display = None
    if a.display:
        display = json.load(open(a.display, encoding="utf-8")).get("display")
        if display:
            # SBW sol eli scale 0 ile gizliyor (kendi renderer'i ciziyor); biz sag elin aynasini istiyoruz
            for k in ("firstperson_lefthand", "thirdperson_lefthand"):
                display.pop(k, None)
            # envanterde ikon kullanilir; yine de 3D model gui'de gosterilirse yandan gorunsun
            display.setdefault("gui", {"rotation": [0, -90, 0], "translation": [0, 0, 0],
                                       "scale": [0.38, 0.38, 0.38]})
    model, st = convert(geo, a.texture, display, a.keep_all, set(a.hide))
    with open(a.out, "w", encoding="utf-8") as f:
        json.dump(model, f, separators=(",", ":"))
    print(json.dumps(st, indent=1))
    if st["out_of_bounds"]:
        print("UYARI: -16..32 disinda element var; Horizon modeli reddeder", file=sys.stderr)
        sys.exit(2)


if __name__ == "__main__":
    main()
