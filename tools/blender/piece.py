"""Writes clothes for the engine: a light GLB with places in the picture and bones, and a picture of masks:
red where a pen would draw a line, green how much light reaches into the folds, blue details in a second colour."""
import json, math, struct, numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, map_coordinates, label, find_objects, maximum_filter

def normals(pos, faces):
    f = np.asarray(faces); n = np.zeros_like(pos)
    fn = np.cross(pos[f[:, 2]] - pos[f[:, 0]], pos[f[:, 3]] - pos[f[:, 1]])
    for i in range(4): np.add.at(n, f[:, i], fn)
    return n / (np.linalg.norm(n, axis=1, keepdims=True) + 1e-12)

def weights(list_of):
    """From {bone: share per corner} to the four strongest."""
    names = list(list_of); w = np.stack([np.broadcast_to(list_of[n], np.broadcast_shapes(*[np.shape(x) for x in list_of.values()])) for n in names], 1).astype(float)
    return names, w

def thinner(pos, normal, w, f, most):
    """Leaves out corners that nobody misses: the shape may move by this many metres, and folds keep their light and their bones."""
    import ctypes as c, meshoptimizer as mo; from meshoptimizer.simplifier import lib
    # The package doesn't say what this one takes.
    floats, ints = c.POINTER(c.c_float), c.POINTER(c.c_uint)
    lib.meshopt_simplifyWithAttributes.argtypes = [ints, ints, c.c_size_t, floats, c.c_size_t, c.c_size_t, floats, c.c_size_t, floats, c.c_size_t, c.POINTER(c.c_ubyte), c.c_size_t, c.c_float, c.c_uint, floats]
    lib.meshopt_simplifyWithAttributes.restype = c.c_size_t
    f = f.astype("u4").ravel(); pos = pos.astype("f4"); extra = np.ascontiguousarray(np.concatenate([normal, w], 1), "f4"); out = np.zeros_like(f); share = np.array([.01] * 3 + [.1] * w.shape[1], "f4")
    n = mo.simplify_with_attributes(out, f, pos, extra, share, target_index_count=0, target_error=float(most / mo.simplify_scale(pos)))
    return out[:n].reshape(-1, 3).astype(int)

def glb(path, bodies, most=0.0):
    """Each body: name, pos, normal, uv, faces (quads or triangles), bones (names), weights (corner by bone). See `thinner` for `most`."""
    blob, views, acc, meshes = b"", [], [], []
    joints = sorted({n for b in bodies for n in b["bones"]})
    def put(a, kind, comp, target=34962, norm=False, box=False):
        nonlocal blob
        raw = a.tobytes(); blob += b"\0" * (-len(blob) % 4)
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(raw), "target": target}); blob += raw
        d = {"bufferView": len(views) - 1, "componentType": comp, "count": len(a), "type": kind}
        if norm: d["normalized"] = True
        if box: d["min"], d["max"] = a.min(0).tolist(), a.max(0).tolist()
        acc.append(d); return len(acc) - 1
    nodes, mats, total = [], [], 0
    for b in bodies:
        f = np.asarray(b["faces"]); f = np.concatenate([f[:, [0, 1, 2]], f[:, [0, 2, 3]]]) if f.shape[1] == 4 else f
        p = b["pos"]; area = np.linalg.norm(np.cross(p[f[:, 1]] - p[f[:, 0]], p[f[:, 2]] - p[f[:, 0]]), axis=1); f = f[area > 1e-10]
        if most:
            f = thinner(p, b["normal"], b["weights"], f, most); used, f = np.unique(f, return_inverse=True); f = f.reshape(-1, 3); b = b | {k: b[k][used] for k in ("pos", "normal", "uv", "weights")}; p = b["pos"]
        total += len(f)
        w = b["weights"]; order = np.argsort(-w, 1)[:, :4]; share = np.take_along_axis(w, order, 1)
        if share.shape[1] < 4: pad = 4 - share.shape[1]; share = np.pad(share, ((0, 0), (0, pad))); order = np.pad(order, ((0, 0), (0, pad)))
        share /= share.sum(1, keepdims=True); share = np.round(share * 255).astype(int); share[:, 0] += 255 - share.sum(1)
        idx = np.array([joints.index(n) for n in b["bones"]])[order]
        at = {"POSITION": put(p.astype("<f4"), "VEC3", 5126, box=True), "NORMAL": put(b["normal"].astype("<f4"), "VEC3", 5126), "TEXCOORD_0": put(b["uv"].astype("<f4"), "VEC2", 5126),
              "JOINTS_0": put(idx.astype("u1"), "VEC4", 5121), "WEIGHTS_0": put(share.astype("u1"), "VEC4", 5121, norm=True)}
        mats.append({"name": b["name"]}); meshes.append({"primitives": [{"attributes": at, "indices": put(f.astype("<u4").ravel(), "SCALAR", 5125, 34963), "material": len(mats) - 1}]})
        nodes.append({"mesh": len(meshes) - 1, "skin": 0, "name": b["name"]})
    first = len(nodes); nodes += [{"name": n} for n in joints]
    doc = {"asset": {"version": "2.0", "generator": "Railshot tools/blender"}, "scene": 0, "scenes": [{"nodes": list(range(len(nodes)))}], "nodes": nodes, "meshes": meshes, "materials": mats,
           "skins": [{"joints": list(range(first, len(nodes)))}], "accessors": acc, "bufferViews": views, "buffers": [{"byteLength": len(blob) + (-len(blob) % 4)}]}
    j = json.dumps(doc, separators=(",", ":")).encode(); j += b" " * (-len(j) % 4); blob += b"\0" * (-len(blob) % 4)
    open(path, "wb").write(struct.pack("<III", 0x46546C67, 2, 28 + len(j) + len(blob)) + struct.pack("<II", len(j), 0x4E4F534A) + j + struct.pack("<II", len(blob), 0x004E4942) + blob)
    print(path, total, "triangles", 28 + len(j) + len(blob), "bytes")

def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)

def folds(net, size, closed, flip=False, line=1.0, least=.016, thin=1.0):
    """What a pen and a brush would make of a net of points (rows, columns, 3): lines in the folds, and shade. Size is (high, wide)."""
    h, w = size; rows, cols = net.shape[:2]
    y = np.linspace(0, rows - 1, h); x = np.linspace(0, cols if closed else cols - 1, w, endpoint=not closed)
    gy, gx = np.meshgrid(y, x, indexing="ij")
    src = np.concatenate([net[:, -4:], net, net[:, :5]], 1) if closed else net
    P = np.stack([map_coordinates(src[..., i], [gy, gx + (4 if closed else 0)], order=3, mode="nearest") for i in range(3)], -1)
    mode = ("nearest", "wrap" if closed else "nearest")
    du, dv = np.gradient(P, axis=1), np.gradient(P, axis=0)
    n = np.cross(du, dv); n /= np.linalg.norm(n, axis=-1, keepdims=True) + 1e-12
    if flip: n = -n
    su, sv = np.median(np.linalg.norm(du, axis=-1)), np.median(np.linalg.norm(dv, axis=-1))
    def sunk(metres):
        s = (metres / sv, metres / su)
        g = np.stack([gaussian_filter(P[..., i], s, mode=mode) for i in range(3)], -1)
        return ((g - P) * n).sum(-1)
    fine, broad = gaussian_filter(sunk(.0065), (1.5, 1.5), mode=mode), sunk(.022)
    # Only the bottom of a fold gets a line: where it is deeper than on both sides of it.
    hy = np.gradient(np.gradient(fine, axis=0), axis=0) / sv ** 2; hx = np.gradient(np.gradient(fine, axis=1), axis=1) / su ** 2; hxy = np.gradient(np.gradient(fine, axis=0), axis=1) / (su * sv)
    bend = -((hx + hy) / 2 - np.sqrt(((hx - hy) / 2) ** 2 + hxy ** 2))
    ink = smooth(.00055 * thin, .0013 * thin, fine) * smooth(45 * thin, 110 * thin, bend)
    # Short scraps are dirt, not lines.
    spots, count = label(ink > .25, np.ones((3, 3)))
    if count:
        ends = find_objects(spots); long = np.array([0] + [math.hypot((b[0].stop - b[0].start) * sv, (b[1].stop - b[1].start) * su) for b in ends])
        keep = smooth(least, least * 2, long); keep[0] = 1; ink *= gaussian_filter(keep[maximum_filter(spots, 5)], .7)
    # Lines swell and fade as a pen's do.
    return np.clip(ink * line, 0, 1), 1 - .55 * smooth(.0008, .0075, broad) , P, n

def save_mask(path, ink, shade, detail):
    im = np.stack([ink, shade, detail], -1).clip(0, 1)
    im = np.round(im * 15) / 15
    Image.fromarray((im * 255).astype(np.uint8)).save(path, optimize=True)
    import os; print(path, im.shape, os.path.getsize(path), "bytes")
