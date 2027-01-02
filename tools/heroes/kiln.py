"""Fires a hero: from clay to the files that the engine reads.

For each hero: NAME.glb (shape, bones of every corner), and for each of its materials a picture of areas (which colour of the palette),
one of paint (red tone, green warmth, blue roughness) and one of fine directions (red and green) with the shade in gaps (blue)."""
from clay import *
import json, struct, time, os
from PIL import Image
from scipy.ndimage import map_coordinates

class Part:
    """`f` in the box `lo` to `hi`, in steps of `h`, with so many `triangles`. `sharp`: pixels of the picture for each metre, beside other parts.
    `paint(p, n, more)` gives area, tone and warmth, `who(p)` the bones as {name: share}."""
    def __init__(s, f, lo, hi, h, triangles, material, sharp, paint, who, rough=.8): s.__dict__.update(locals()); s.name = f.__name__

AIR = .006
def room(parts, lo, hi):
    """Distances to the nearest of all parts, for shade in gaps."""
    n = np.ceil((np.array(hi) - lo) / AIR).astype(int) + 1; g = np.full(n, .25, np.float32)
    for p in parts:
        a = np.maximum(((np.array(p.lo) - .03 - lo) / AIR).astype(int), 0); b = np.minimum(((np.array(p.hi) + .03 - lo) / AIR).astype(int) + 1, n)
        q = sampler(p.f)[0](np.array(lo) + a * AIR, b - a, AIR); w = g[a[0]:b[0], a[1]:b[1], a[2]:b[2]]; np.minimum(w, q, out=w)
    return g
def ask(g, lo, p): return map_coordinates(g, ((p - lo) / AIR).T, order=1, mode="nearest")

@njit(parallel=True)
def dabs(p, size, tall):
    """The dab of paint around each place: its middle, and a chance of its own."""
    out = np.empty((len(p), 4))
    for i in prange(len(p)):
        # A little crooked, as by hand.
        x, y, z = p[i, 0], p[i, 1], p[i, 2]; k = .35 * size
        x += k * (cloud(x / size * 2, y / size * 2, z / size * 2) - .5); y += k * (cloud(y / size * 2 + 9, z / size * 2, x / size * 2) - .5)
        a, b, c, w = dab(x / size, y / size / tall, z / size)
        out[i, 0], out[i, 1], out[i, 2], out[i, 3] = a * size, b * size * tall, c * size, w
    return out
@njit(parallel=True)
def clouds(p, size, seed):
    out = np.empty(len(p))
    for i in prange(len(p)): out[i] = .6 * cloud(p[i, 0] / size + seed, p[i, 1] / size, p[i, 2] / size) + .4 * cloud(p[i, 0] / size * 2.3, p[i, 1] / size * 2.3 + seed, p[i, 2] / size * 2.3)
    return out
def ramp(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)

def pack(meshes, size, gap=6):
    """Places in one picture for all parts of a material."""
    import xatlas
    atlas = xatlas.Atlas()
    c = xatlas.ChartOptions(); c.max_iterations = 2; c.normal_deviation_weight = 1.3; c.max_cost = 6.0
    for v, t, n, sharp in meshes: atlas.add_mesh((v * sharp).astype(np.float32), t.astype(np.uint32), n.astype(np.float32))
    o = xatlas.PackOptions(); o.padding = gap; o.resolution = size; o.bilinear = True; o.create_image = False
    atlas.generate(c, o)
    w, h = atlas.width, atlas.height
    print("   places", atlas.chart_count, "pieces", w, h, "filled", round(float(atlas.utilization if np.isscalar(atlas.utilization) else 0), 2))
    return [(a[0], a[1].astype(np.int64), a[2] * np.array([w, h]) / max(w, h) if a[2].max() <= 1.001 else a[2] / max(w, h)) for a in (atlas[i] for i in range(len(meshes)))]

def tangents(v, t, n, uv):
    """The way the picture's right side points, and whether it is mirrored. Up is against v, as in the engine."""
    e1, e2 = v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]; u1, u2 = uv[t[:, 1]] - uv[t[:, 0]], uv[t[:, 2]] - uv[t[:, 0]]
    area = u1[:, 0] * u2[:, 1] - u2[:, 0] * u1[:, 1]; s = np.sign(area)[:, None]
    right = (e1 * u2[:, 1:] - e2 * u1[:, 1:]) * s; up = (e1 * u2[:, :1] - e2 * u1[:, :1]) * s
    R, U = np.zeros_like(v), np.zeros_like(v)
    for k in range(3): np.add.at(R, t[:, k], right); np.add.at(U, t[:, k], up)
    T = unit(R - n * (R * n).sum(1, keepdims=True) + 1e-9)
    return T, (np.cross(n, T) * U).sum(1) < 0

BUDGET = 145_000
def fire(name, parts, bones, springs, sizes, out, coarse=1.0, only=None, **more):
    """Each material in a process of its own. `only`: a list of materials to do again, the others stay as they are."""
    import subprocess, sys, pickle, tempfile
    os.makedirs(out, exist_ok=True); me = os.environ.get("KILN"); store = lambda m: f"{tempfile.gettempdir()}/kiln-{name}-{m}"
    if me: return one(name, parts, bones, {me: sizes[me]}, out, coarse, store)
    lo, hi = np.min([p.lo for p in parts], 0) - .05, np.max([p.hi for p in parts], 0) + .05
    if not only or not os.path.exists(store("room.npy")): np.save(store("room.npy"), room(parts, lo, hi))
    jobs = [(m, subprocess.Popen([sys.executable, *sys.argv], env={**os.environ, "KILN": m, "NUMBA_NUM_THREADS": "2"})) for m in (only or sizes)]
    for m, j in jobs:
        if j.wait(): raise SystemExit(f"{m} went wrong")
    bodies = [b for m in sizes for b in pickle.load(open(store(m), "rb"))]
    glb(f"{out}/shape.glb", bodies, [b[0] for b in bones])
    json.dump(dict(**more, bones=[dict(name=n, parent=p, at=[round(float(v), 4) for v in a]) for n, p, a in bones], springs=springs), open(f"{out}/hero.json", "w"), indent=1)

def one(name, parts, bones, sizes, out, coarse, store):
    import pickle
    lo, hi = np.min([p.lo for p in parts], 0) - .05, np.max([p.hi for p in parts], 0) + .05
    t0 = time.time(); air = np.load(store("room.npy"))
    names = [b[0] for b in bones]; bodies = []
    # A hero has a budget, and whoever asks for more gets a little less everywhere.
    fair = min(1, BUDGET / sum(p.triangles for p in parts))
    for material, size in sizes.items():
        mine = [p for p in parts if p.material == material]; made = []
        for p in mine:
            v, t, value = mould(p.f, p.lo, p.hi, p.h * coarse, int(p.triangles * fair)); n = unit(slope(value, v, .0025)); made.append((v, t, n, p.sharp, value))
            print("  ", p.name, len(t), round(time.time() - t0, 1))
        where = pack([m[:4] for m in made], size)
        area = np.zeros((size, size), np.uint8); coat = np.full((size, size, 3), .5, np.float32); fine = np.full((size, size, 3), .5, np.float32); have = np.zeros((size, size), bool)
        for p, (v, t, n, _, value), (keep, tri, uv) in zip(mine, made, where):
            V, N = v[keep], n[keep]; T, mirrored = tangents(V, tri, N, uv)
            which, bary = raster(uv, tri, size); ys, xs = np.nonzero(which >= 0); c = tri[which[ys, xs]]; b = bary[ys, xs][..., None].astype(float)
            at = lambda a: (a[c] * b).sum(1)
            P, NN, TT = at(V), unit(at(N)), at(T); TT = unit(TT - NN * (TT * NN).sum(1, keepdims=True))
            e = min(p.h * .4, .0012)
            Q = onto(value, P, e, 2, .004); G = unit(slope(value, Q, e))
            BB = np.cross(NN, TT); flip = np.where(mirrored[c[:, 0]], -1., 1.)
            # The engine bends the direction by these two, and so they are divided by the part that stays.
            k = np.maximum((G * NN).sum(1), .35); fine[ys, xs, 0] = .5 + .5 * np.clip((G * TT).sum(1) / k, -1, 1); fine[ys, xs, 1] = .5 + .5 * np.clip((G * BB).sum(1) / k * flip, -1, 1)
            # Shade in gaps, from wide to narrow.
            gap = np.zeros(len(Q))
            for d, w in ((.010, .22), (.025, .28), (.055, .28), (.11, .22)): gap += w * np.clip(1 - ask(air, lo, Q + G * d + [0, d * .15, 0]) / d, 0, 1)
            # How much it bends: above 0 on edges, below in creases.
            r = .0035; bend = sum(value(Q + np.array(d) * r) for d in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))) / 6 / r
            base = .0; r2 = .009; wide = sum(value(Q + np.array(d) * r2) for d in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))) / 6 / r2
            D = dabs(Q, .020, 2.0); D2 = dabs(Q, .009, 1.6)
            plane = unit(slope(value, D[:, :3] * .7 + Q * .3, .004)); sun = unit(np.array([.25, .80, .55])); light = (plane * sun).sum(1) * .28 + (G * sun).sum(1) * .72
            rough_edge = ramp(.10, .42, bend + .14 * (clouds(Q, .012, 3) - .5)); crease = ramp(-.02, -.30, bend) * .6 + ramp(-.02, -.28, wide) * .6
            tone = .41 + .22 * light + .055 * (D[:, 3] - .5) + .035 * (D2[:, 3] - .5) + .10 * (clouds(Q, .11, 1) - .5) + .20 * rough_edge - .22 * crease - .36 * gap
            # Calm and dark towards the feet, bright around the face, so that eyes go there first.
            tone += .07 * ramp(1.15, 1.6, Q[:, 1]) - .11 * ramp(.9, .1, Q[:, 1])
            warm = .5 + .10 * (clouds(Q, .07, 5) - .5) + .04 * (D[:, 3] - .5) + .06 * rough_edge - .05 * light
            a, tone, warm, rough = p.paint(Q, G, dict(tone=tone, warm=warm, gap=gap, bend=bend, edge=rough_edge, crease=crease, rough=np.full(len(Q), p.rough), chance=D[:, 3], light=light))
            area[ys, xs] = a; coat[ys, xs] = np.stack([tone, warm, rough], 1); fine[ys, xs, 2] = 1 - np.clip(.75 * gap + .25 * crease, 0, 1); have[ys, xs] = True
            who = p.who(V); W = np.zeros((len(V), len(names)))
            for b_, w in who.items(): W[:, names.index(b_)] += w
            o = np.argsort(-W, 1)[:, :4]; w = np.take_along_axis(W, o, 1); w[w < .01] = 0; w /= w.sum(1, keepdims=True)
            bodies.append(dict(name=f"{material}/{p.name}", pos=V, normal=N, tangent=np.concatenate([T, np.where(mirrored, -1., 1.)[:, None]], 1), uv=uv, faces=tri, joints=o, weights=w))
        area, coat, fine = (spread(a, have) for a in (area, coat, fine))
        Image.fromarray(area).save(f"{out}/{material}-area.png", optimize=True)
        for what, a in (("paint", coat), ("fine", fine)): Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)).save(f"{out}/{material}-{what}.jpg", quality=80, subsampling=0, optimize=True, progressive=True)
        print(material, round(time.time() - t0, 1))
        pickle.dump(bodies, open(store(material), "wb"))

def glb(file, bodies, bones):
    """Directions and places in the picture in whole numbers, as KHR_mesh_quantization has them, which takes less room."""
    short = lambda a, k, kind: np.round(np.clip(a, -1, 1) * k).astype(kind)
    blob = bytearray(); views, acc, prims, mats = [], [], [], []
    def put(a, kind, comp, **more):
        while len(blob) % 4: blob.append(0)
        views.append(dict(buffer=0, byteOffset=len(blob), byteLength=a.nbytes)); blob.extend(a.tobytes()); acc.append(dict(bufferView=len(views) - 1, componentType=comp, count=len(a) if a.ndim > 1 else a.size, type=kind, **more)); return len(acc) - 1
    for b in bodies:
        w = np.round(b["weights"] * 255).astype(int); w[:, 0] += 255 - w.sum(1); P = b["pos"].astype(np.float32); N = short(np.pad(b["normal"], ((0, 0), (0, 1))), 32767, np.int16)
        at = dict(POSITION=put(P, "VEC3", 5126, min=P.min(0).tolist(), max=P.max(0).tolist()), NORMAL=put(N, "VEC3", 5122, normalized=True), TANGENT=put(short(b["tangent"], 127, np.int8), "VEC4", 5120, normalized=True),
                  TEXCOORD_0=put(short(b["uv"], 65535, np.uint16), "VEC2", 5123, normalized=True), JOINTS_0=put(b["joints"].astype(np.uint8), "VEC4", 5121), WEIGHTS_0=put(w.astype(np.uint8), "VEC4", 5121, normalized=True))
        views[at["NORMAL"]]["byteStride"] = 8; few = len(P) < 65536
        prims.append(dict(attributes=at, indices=put(b["faces"].astype(np.uint16 if few else np.uint32).ravel(), "SCALAR", 5123 if few else 5125), material=len(mats))); mats.append(dict(name=b["name"]))
    while len(blob) % 4: blob.append(0)
    doc = dict(asset=dict(version="2.0", generator="Railshot heroes"), extensionsUsed=["KHR_mesh_quantization"], buffers=[dict(byteLength=len(blob))], bufferViews=views, accessors=acc, materials=mats, meshes=[dict(primitives=prims)],
               nodes=[dict(name=n) for n in bones] + [dict(mesh=0, skin=0)], skins=[dict(joints=list(range(len(bones))))], scenes=[dict(nodes=list(range(len(bones) + 1)))], scene=0)
    j = json.dumps(doc, separators=(",", ":")).encode(); j += b" " * (-len(j) % 4)
    open(file, "wb").write(struct.pack("<4sII", b"glTF", 2, 28 + len(j) + len(blob)) + struct.pack("<I4s", len(j), b"JSON") + j + struct.pack("<I4s", len(blob), b"BIN\0") + blob)
