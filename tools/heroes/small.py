"""Makes the files of a hero small, so that many of them fit into the program.

Shapes and movements stay GLB files, packed as the glTF extension EXT_meshopt_compression says: places to 0.06 millimetres, directions to a fifth
of a degree. Pictures become WebP files in grey, which keeps every channel sharp: what is fine in full size, and what is soft in half the size below it.
`python3 small.py FOLDER...` packs the GLB files of heroes that are there already."""
import io, json, struct, sys
import numpy as np, meshoptimizer as mo
from PIL import Image

EXT = "EXT_meshopt_compression"
COUNT = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}; KIND = {5120: "i1", 5121: "u1", 5122: "i2", 5123: "u2", 5125: "u4", 5126: "f4"}

def read(data):
    n = struct.unpack("<I", data[12:16])[0]; return json.loads(data[20:20 + n]), data[28 + n:]
def column(doc, blob, i):
    a = doc["accessors"][i]; v = doc["bufferViews"][a["bufferView"]]; c, t = COUNT[a["type"]], KIND[a["componentType"]]; step = v.get("byteStride", c * np.dtype(t).itemsize)
    b = np.frombuffer(blob, "u1", step * a["count"], v["byteOffset"] + a.get("byteOffset", 0)).reshape(-1, step); return np.ascontiguousarray(b[:, :c * np.dtype(t).itemsize]).view(t)

def plain(data):
    """What a packed file holds, with every view as it was before, for tools that look at it."""
    doc, blob = read(data)
    if EXT not in doc.get("extensionsUsed", []): return doc, blob
    out = bytearray()
    for v in doc["bufferViews"]:
        e = v.pop("extensions")[EXT]; d = blob[e["byteOffset"]:e["byteOffset"] + e["byteLength"]]; n, step = e["count"], e["byteStride"]
        a = mo.decode_index_buffer(n, step, d) if e["mode"] == "TRIANGLES" else np.ascontiguousarray(mo.decode_vertex_buffer(n, step, d)).reshape(-1).view("u1").reshape(n, step)
        if e.get("filter") == "EXPONENTIAL":
            a = a.view("<u4"); m = a.astype(np.int64) & 0xffffff; k = (a >> 24).astype(int); a = ((m - (m >> 23 << 24)) * 2. ** (k - (k >> 7 << 8))).astype("<f4")
        elif e.get("filter") == "OCTAHEDRAL":
            a = a.view("i1" if step == 4 else "<i2"); p = a[:, :3] / a[:, 2:3].astype(float); p[:, 2] = 1 - np.abs(p[:, :2]).sum(1); back = np.minimum(p[:, 2:], 0); p[:, :2] += np.where(p[:, :2] >= 0, back, -back)
            a = a.copy(); a[:, :3] = np.round(p / np.linalg.norm(p, axis=1, keepdims=True) * np.iinfo(a.dtype).max)
        elif e.get("filter") == "QUATERNION":
            a = a.view("<i2"); i = a[:, 3] & 3; p = a[:, :3] / (a[:, 3:] | 3) / np.sqrt(2); w = np.sqrt(np.maximum(1 - (p * p).sum(1), 0)); r = np.arange(len(a)); q = np.zeros((len(a), 4)); q[r, i] = w
            for n in range(3): q[r, (i + n + 1) % 4] = p[:, n]
            a = np.round(q * 32767).astype("<i2")
        v["byteOffset"] = len(out); out += np.ascontiguousarray(a).tobytes(); out += b"\0" * (-len(out) % 4)
    return doc, bytes(out)

def steps(a, bits):
    """Numbers as so many steps to 1, the way the filter EXPONENTIAL has them."""
    return (np.round(a.astype(float) * 2 ** bits).astype(np.int64) & 0xffffff | (-bits & 255) << 24).astype("<u4")
def ways(n, bits, kind, last=None):
    """Directions on the eight sides of a diamond, for the filter OCTAHEDRAL."""
    n = n.astype(float); n /= np.maximum(np.abs(n).sum(1, keepdims=True), 1e-9); x, y = n[:, 0], n[:, 1]; s = lambda v: np.where(v >= 0, 1, -1); back = n[:, 2] < 0
    k = 2 ** (bits - 1) - 1; out = np.zeros((len(n), 4), kind); out[:, 0] = np.round(np.where(back, (1 - abs(y)) * s(x), x) * k); out[:, 1] = np.round(np.where(back, (1 - abs(x)) * s(y), y) * k); out[:, 2] = k
    if last is not None: out[:, 3] = last
    return out
def turns(q, bits=14):
    """Turns without their largest part, for the filter QUATERNION."""
    i = np.abs(q).argmax(1); r = np.arange(len(q)); sign = np.where(q[r, i] >= 0, 1, -1); k = 2 ** (bits - 1) - 1; out = np.zeros((len(q), 4), "<i2")
    for n in range(3): out[:, n] = np.round(q[r, (i + n + 1) % 4] * sign * np.sqrt(2) * k)
    out[:, 3] = k & ~3 | i; return out

class Box:
    """Collects columns of numbers, packs them, and writes the file."""
    def __init__(s, doc): s.doc, s.views, s.acc, s.blob, s.room = doc, [], [], bytearray(), 0
    def view(s, a, mode="ATTRIBUTES", filter="NONE"):
        a = np.ascontiguousarray(a); step = a.itemsize if a.ndim == 1 else a.shape[1] * a.itemsize
        if mode == "TRIANGLES": data = mo.encode_index_buffer(a.astype("u4"), len(a), int(a.max()) + 1)
        else: data = mo.encode_vertex_buffer(a, len(a), step)
        while len(s.blob) % 4: s.blob.append(0)
        ext = dict(buffer=0, byteOffset=len(s.blob), byteLength=len(data), byteStride=step, count=len(a), mode=mode, **({"filter": filter} if filter != "NONE" else {}))
        s.blob += data; s.views.append(dict(buffer=1, byteOffset=s.room, byteLength=a.nbytes, **({"byteStride": step} if mode == "ATTRIBUTES" else {}), extensions={EXT: ext})); s.room += a.nbytes + -a.nbytes % 4
        return len(s.views) - 1
    def column(s, view, type, comp, count, start=0, **more):
        s.acc.append(dict(bufferView=view, **({"byteOffset": start} if start else {}), componentType=comp, count=count, type=type, **more)); return len(s.acc) - 1
    def save(s):
        s.blob += b"\0" * (-len(s.blob) % 4); use = lambda k, *e: sorted({*s.doc.get(k, []), *e})
        s.doc.update(bufferViews=s.views, accessors=s.acc, buffers=[dict(byteLength=len(s.blob)), dict(byteLength=s.room, extensions={EXT: dict(fallback=True)})], extensionsUsed=use("extensionsUsed", EXT), extensionsRequired=use("extensionsRequired", EXT))
        j = json.dumps(s.doc, separators=(",", ":")).encode(); j += b" " * (-len(j) % 4)
        return struct.pack("<4sII", b"glTF", 2, 28 + len(j) + len(s.blob)) + struct.pack("<I4s", len(j), b"JSON") + j + struct.pack("<I4s", len(s.blob), b"BIN\0") + s.blob

def small(data):
    """A GLB from `kiln.py` or `motion.py`, packed."""
    doc, blob = read(data)
    if EXT in doc.get("extensionsUsed", []): return data
    old = lambda i: column(doc, blob, i); box = Box(doc)
    for p in [p for m in doc.get("meshes", []) for p in m["primitives"]]:
        at = {k: old(i) for k, i in p["attributes"].items()}; tri = np.ascontiguousarray(old(p["indices"]).ravel().astype("u4")); n = len(at["POSITION"])
        # Corners in the order in which the triangles need them, which packs best and draws fastest.
        best = np.zeros_like(tri); mo.optimize_vertex_cache(best, tri, len(tri), n); to = np.zeros(n, "u4"); n = mo.optimize_vertex_fetch_remap(to, best, len(tri), n); tri = to[best]
        kept = to != 0xffffffff; order = np.zeros(n, int); order[to[kept]] = np.nonzero(kept)[0]; at = {k: a[order] for k, a in at.items()}
        P, side = at["POSITION"], at["TANGENT"]; Q = np.round(P.astype(float) * 2 ** 14) / 2 ** 14; few = n < 65536
        p["attributes"] = dict(
            POSITION=box.column(box.view(steps(P, 14), filter="EXPONENTIAL"), "VEC3", 5126, n, min=Q.min(0).tolist(), max=Q.max(0).tolist()),
            NORMAL=box.column(box.view(ways(at["NORMAL"], 10, "<i2"), filter="OCTAHEDRAL"), "VEC3", 5122, n, normalized=True),
            TANGENT=box.column(box.view(ways(side[:, :3], 8, "i1", np.sign(side[:, 3]) * 127), filter="OCTAHEDRAL"), "VEC4", 5120, n, normalized=True),
            TEXCOORD_0=box.column(box.view(steps(at["TEXCOORD_0"] / 65535, 14), filter="EXPONENTIAL"), "VEC2", 5126, n),
            JOINTS_0=box.column(box.view(at["JOINTS_0"]), "VEC4", 5121, n), WEIGHTS_0=box.column(box.view(at["WEIGHTS_0"]), "VEC4", 5121, n, normalized=True))
        p["indices"] = box.column(box.view(tri.astype("<u2" if few else "<u4"), "TRIANGLES"), "SCALAR", 5123 if few else 5125, len(tri))
    # All movements lie in three long columns: times, places and turns.
    anims = doc.get("animations", [])
    if anims:
        uses = {}
        for a in anims:
            for c in a["channels"]: s = a["samplers"][c["sampler"]]; uses[s["input"]] = "time"; uses[s["output"]] = c["target"]["path"]
        new = {}
        for what, type, comp, pack in (("time", "SCALAR", 5126, lambda a: steps(a, 16)), ("translation", "VEC3", 5126, lambda a: steps(a, 16)), ("rotation", "VEC4", 5122, turns)):
            mine = [(i, old(i)) for i in sorted(i for i, u in uses.items() if u == what)]; a = pack(np.concatenate([m for _, m in mine])); v = box.view(a, filter="QUATERNION" if what == "rotation" else "EXPONENTIAL"); start = 0; step = a.shape[1] * a.itemsize
            # A view for animations has no stride of its own: the numbers stand close together anyway.
            box.views[v].pop("byteStride", None)
            for i, m in mine:
                more = dict(min=[0.], max=[float(np.round(float(m.max()) * 65536) / 65536)]) if what == "time" else dict(normalized=True) if what == "rotation" else {}
                new[i] = box.column(v, type, comp, len(m), start, **more); start += len(m) * step
        for a in anims:
            for s in a["samplers"]: s["input"], s["output"] = new[s["input"]], new[s["output"]]
    return box.save()

def half(a): return a.reshape(a.shape[0] // 2, 2, a.shape[1] // 2, 2).mean((1, 3))
def picture(full, soft, quality):
    """One grey picture: those of `full` below each other, then those of `soft` in half the size, side by side. All from 0 to 1."""
    w = full[0].shape[1]; row = np.full((w // 2, w), .5); 
    for i, a in enumerate(soft): row[:, i * w // 2:(i + 1) * w // 2] = half(a)
    b = io.BytesIO(); Image.fromarray((np.clip(np.concatenate([*full, row]), 0, 1) * 255 + .5).astype(np.uint8)).save(b, "webp", quality=quality, method=6); return b.getvalue()
def paint(coat, quality=60): return picture([coat[..., 0]], [coat[..., 1], coat[..., 2]], quality)
def fine(a, quality=45): return picture([a[..., 0], a[..., 1]], [a[..., 2]], quality)
def area(a):
    b = io.BytesIO(); Image.fromarray(a).save(b, "webp", lossless=True, quality=100, method=6); return b.getvalue()

if __name__ == "__main__":
    for folder in sys.argv[1:]:
        for f in ("shape.glb", "moves.glb"):
            was = open(f"{folder}/{f}", "rb").read(); now = small(was); open(f"{folder}/{f}", "wb").write(now); print(folder, f, len(was), len(now))
