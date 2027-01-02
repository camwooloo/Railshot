"""Films of motions without the engine: python watch.py --shape shape.json -o out.mp4 FILE.json [FILE.json ...]
Several files stand beside each other. The shape comes from the test `shape_for_movements`, the files from `motions_to_look_at`.
  --view side|front|three   --sheet N: one picture with N moments instead of a film   --stay: the camera doesn't go along"""
import sys, json, math, subprocess
import numpy as np
from numba import njit
from PIL import Image, ImageDraw

@njit(fastmath=True)
def skin(V, N, J, W, R, T, oV, oN):
    for i in range(len(V)):
        for k in range(4):
            w = W[i, k]
            if w == 0: continue
            j = J[i, k]
            for a in range(3):
                oV[i, a] += w * (R[j, a, 0] * V[i, 0] + R[j, a, 1] * V[i, 1] + R[j, a, 2] * V[i, 2] + T[j, a]); oN[i, a] += w * (R[j, a, 0] * N[i, 0] + R[j, a, 1] * N[i, 1] + R[j, a, 2] * N[i, 2])

@njit(fastmath=True)
def fill(P, N, C, T, w, h, depth, out):
    for t in range(len(T)):
        a, b, c = T[t]
        ax, ay, bx, by, cx, cy = P[a, 0], P[a, 1], P[b, 0], P[b, 1], P[c, 0], P[c, 1]
        area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay)
        if area >= -1e-9: continue
        for y in range(max(int(min(ay, by, cy)), 0), min(int(max(ay, by, cy)) + 2, h)):
            for x in range(max(int(min(ax, bx, cx)), 0), min(int(max(ax, bx, cx)) + 2, w)):
                v = ((x - ax) * (cy - ay) - (cx - ax) * (y - ay)) / area; u = ((bx - ax) * (y - ay) - (x - ax) * (by - ay)) / area; s = 1 - u - v
                if s < 0 or u < 0 or v < 0: continue
                z = s * P[a, 2] + v * P[b, 2] + u * P[c, 2]
                if z > depth[y, x]:
                    depth[y, x] = z
                    for k in range(3): out[y, x, k] = s * N[a, k] + v * N[b, k] + u * N[c, k]; out[y, x, 3 + k] = s * C[a, k] + v * C[b, k] + u * C[c, k]

def mats(q):
    x, y, z, w = np.moveaxis(q, -1, 0)
    return np.stack([np.stack([1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], -1), np.stack([2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], -1), np.stack([2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)], -1)], -2)

COLS = dict(Face=(.9, .72, .6), Skin=(.9, .72, .6), Neck=(.9, .72, .6), Hair=(.75, .75, .8), Coat=(.2, .24, .36), Lining=(.45, .1, .14), Scarf=(.6, .12, .16), Trousers=(.28, .25, .3), Boots=(.42, .28, .2), Gold=(.8, .62, .25), Steel=(.6, .63, .68), Gem=(.3, .7, .9))
class Shape:
    def __init__(s, file):
        d = json.load(open(file)); V, N, J, W, F, C = [], [], [], [], [], []; o = 0
        for p in d["pieces"]:
            v = np.array(p["at"], float); f = np.array(p["triangles"], np.int64).reshape(-1, 3); n = np.zeros_like(v); c = np.cross(v[f[:, 1]] - v[f[:, 0]], v[f[:, 2]] - v[f[:, 0]])
            for k in range(3): np.add.at(n, f[:, k], c)
            V.append(v); N.append(n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)); J.append(np.array(p["bones"], np.int64)); W.append(np.array(p["parts"], float) / 255.); F.append(f + o); C.append(np.tile(COLS.get(p["name"], (.5, .5, .5)), (len(v), 1))); o += len(v)
        s.V, s.N, s.J, s.W, s.F, s.C = [np.concatenate(x) for x in (V, N, J, W, F, C)]; s.bones = [b["name"] for b in d["bones"]]; s.rest = np.array([b["at"] for b in d["bones"]])

class Film:
    def __init__(s, shape, file):
        d = json.load(open(file)); s.name = file.split("/")[-1][:-5]; s.seconds = d["seconds"]; P = np.array(d["poses"]); k = [d["bones"].index(b) for b in shape.bones]
        s.at, s.R = P[:, k, :3], mats(P[:, k, 3:]); s.shape = shape; s.n = len(P)
    def draw(s, t, view, size, high, go=True):
        w, h = size; x = np.clip(t / s.seconds, 0, 1) * (s.n - 1); i = int(round(x)); S = s.shape; R = s.R[i]; T = s.at[i] - np.einsum("bij,bj->bi", R, S.rest)
        V, N = np.zeros_like(S.V), np.zeros_like(S.N); skin(S.V, S.N, S.J, S.W, R, T, V, N)
        mid = np.array([s.at[max(i - 12, 0):i + 13, 0, 0].mean(), 0, s.at[max(i - 12, 0):i + 13, 0, 2].mean()]) if go else np.array([0, 0, s.at[:, 0, 2].mean()])
        up = max(s.at[max(i - 12, 0):i + 13, 0, 1].mean() - 1.0, 0) if go else 0; mid[1] = .88 + up
        c, n = math.cos(view), math.sin(view); tilt = .12; X = np.array([[1, 0, 0], [0, math.cos(tilt), -math.sin(tilt)], [0, math.sin(tilt), math.cos(tilt)]]) @ np.array([[c, 0, -n], [0, 1, 0], [n, 0, c]]); z = h / high
        def put(v): q = (v - mid) @ X.T; return np.stack([w / 2 + q[:, 0] * z, h / 2 - q[:, 1] * z, q[:, 2]], 1)
        im = Image.new("RGB", (w, h), (176, 182, 190)); D = ImageDraw.Draw(im)
        for a in np.arange(-5, 5.1, .5):
            for p, q in (((a, -5), (a, 5)), ((-5, a), (5, a))):
                o = np.array([math.floor(mid[0] * 2) / 2, 0, math.floor(mid[2] * 2) / 2]); e = put(np.array([[p[0], 0, p[1]], [q[0], 0, q[1]]]) + o); D.line([tuple(e[0, :2]), tuple(e[1, :2])], fill=(140, 147, 157), width=1)
        depth = np.full((h, w), -1e9); out = np.zeros((h, w, 6)); fill(put(V), N @ X.T, S.C, S.F, w, h, depth, out)
        m = out[..., :3]; m = m / np.maximum(np.linalg.norm(m, axis=-1, keepdims=True), 1e-9); lam = lambda d: np.clip((m * (np.array(d) / np.linalg.norm(d))).sum(-1), 0, 1)[..., None]
        col = np.clip(out[..., 3:] * (lam((.5, .7, .6)) * 1.2 + lam((-.8, .3, -.3)) * .4 + .3), 0, 1) ** (1 / 2.2)
        im = Image.fromarray(np.where(depth[..., None] > -1e8, col * 255, np.array(im)).astype(np.uint8)); ImageDraw.Draw(im).text((6, 5), f"{s.name}  {t:.2f}", fill=(30, 30, 36)); return im

if __name__ == "__main__":
    a = sys.argv[1:]
    def opt(n, d): 
        if n in a: i = a.index(n); v = a[i + 1]; del a[i:i + 2]; return v
        return d
    stay = "--stay" in a; a = [x for x in a if x != "--stay"]
    shape = Shape(opt("--shape", "/tmp/shape.json")); out = opt("-o", "out.mp4"); view = dict(side=-math.pi / 2, front=0., three=-.9, back=2.3)[opt("--view", "three")]; sheet = int(opt("--sheet", "0")); start = float(opt("--from", "0")); end = float(opt("--to", "1e9")); wide = int(opt("--wide", "420"))
    films = [Film(shape, f) for f in a]; size = (wide, 480); high = 2.3
    if sheet:
        o = Image.new("RGB", (220 * sheet, 260 * len(films)))
        for j, f in enumerate(films):
            for i, t in enumerate(np.linspace(start, min(f.seconds, end), sheet)): o.paste(f.draw(t, view, (220, 260), 2.2, not stay), (220 * i, 260 * j))
        o.save(out)
    else:
        long = max(min(f.seconds, end) for f in films) - start; W = size[0] * len(films)
        p = subprocess.Popen(["ffmpeg", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{size[1]}", "-r", "30", "-i", "-", "-pix_fmt", "yuv420p", "-crf", "18", out], stdin=subprocess.PIPE)
        for k in range(int(long * 30) + 1):
            o = Image.new("RGB", (W, size[1]))
            for j, f in enumerate(films):
                t = start + k / 30; t = t % f.seconds if f.name.startswith("own-") else min(t, f.seconds); o.paste(f.draw(t, view, size, high, not stay), (size[0] * j, 0))
            p.stdin.write(o.tobytes())
        p.stdin.close(); p.wait()
