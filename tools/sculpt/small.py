"""Makes the files of a sculpted weapon small, as all of them are in the program.

The shape is packed like those of heroes (tools/heroes/small.py). Two of the pictures are grey, because colour smears what stands side by side in its
channels. `fine.webp` is how far a surface looks ahead, and below that how far up. `marks.webp` is how dull it is, how worn, inlaid and glowing, in full size
below each other, and below them in half the size how far it looks to the right, and how open to light it is. The engine works out the exact way to the right
from the other two. Files from before, with four channels in one picture, are still read.
`python3 small.py FOLDER...` packs what is there already."""
import io, os, sys
import numpy as np
from PIL import Image
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "heroes"))
import importlib.util
spec = importlib.util.spec_from_file_location("heroes_small", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "heroes", "small.py"))
H = importlib.util.module_from_spec(spec); spec.loader.exec_module(H)
import meshoptimizer as mo

# Pictures: ways, colours, marks. With less for the ways, the fine grain of plastic and leather is gone.
WAYS, TINT, MARKS = [int(v) for v in os.environ.get("QUALITY", "90,80,75").split(",")]

def shape(data):
    """A GLB in centimetres with places, directions and places on the picture: places to a hundredth of a millimetre."""
    doc, blob = H.read(data)
    if H.EXT in doc.get("extensionsUsed", []): return data
    box = H.Box(doc); old = lambda i: H.column(doc, blob, i)
    for p in [p for m in doc["meshes"] for p in m["primitives"]]:
        at = {k: old(p["attributes"][k]) for k in ("POSITION", "NORMAL", "TEXCOORD_0")}; tri = np.ascontiguousarray(old(p["indices"]).ravel().astype("u4")); n = len(at["POSITION"])
        best = np.zeros_like(tri); mo.optimize_vertex_cache(best, tri, len(tri), n); to = np.zeros(n, "u4"); n = mo.optimize_vertex_fetch_remap(to, best, len(tri), n); tri = to[best]
        kept = to != 0xffffffff; order = np.zeros(n, int); order[to[kept]] = np.nonzero(kept)[0]; few = n < 65536; names = {}
        for k, bits, kind in (("POSITION", 10, "VEC3"), ("NORMAL", 8, "VEC3"), ("TEXCOORD_0", 14, "VEC2")):
            a = at[k][order]; Q = np.round(a.astype(float) * 2 ** bits) / 2 ** bits
            names[k] = box.column(box.view(H.steps(a, bits), filter="EXPONENTIAL"), kind, 5126, n, **(dict(min=Q.min(0).tolist(), max=Q.max(0).tolist()) if k == "POSITION" else {}))
        p["attributes"] = names; p["indices"] = box.column(box.view(tri.astype("<u2" if few else "<u4"), "TRIANGLES"), "SCALAR", 5123 if few else 5125, len(tri))
    return box.save()

def webp(a, quality):
    b = io.BytesIO(); Image.fromarray(a).save(b, "webp", quality=quality, method=6); return b.getvalue()
def pictures(tint, fine, marks):
    """The three files, from pictures in bytes: RGB, and RGBA for the last two."""
    f, m = fine / 255., marks / 255.; grey = lambda a: webp(a, WAYS)
    return webp(tint[..., :3], TINT), grey(np.concatenate([fine[..., 0], fine[..., 1]])), H.picture([f[..., 3], m[..., 0], m[..., 1], m[..., 2]], [f[..., 2], m[..., 3]], MARKS)

if __name__ == "__main__":
    for folder in sys.argv[1:]:
        f = lambda n: os.path.join(folder, n); was = sum(os.path.getsize(f(n)) for n in os.listdir(folder)); d = open(f("shape.glb"), "rb").read(); open(f("shape.glb"), "wb").write(shape(d))
        if os.path.exists(f("fine.webp")):
            fine = Image.open(f("fine.webp"))
            if fine.size[0] == fine.size[1]:
                for n, b in zip(("tint.webp", "fine.webp", "marks.webp"), pictures(*[np.array(Image.open(f(n))) for n in ("tint.webp", "fine.webp", "marks.webp")])): open(f(n), "wb").write(b)
        print(os.path.basename(folder.rstrip("/")), was, {n: os.path.getsize(f(n)) for n in sorted(os.listdir(folder))}, flush=True)
