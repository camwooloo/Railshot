"""Quick pictures of a saved simulation, for whoever works on a piece."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from PIL import Image
def draw(pos, faces, turn=0, size=(500, 700), box=(-.35, .35, -.02, 1.10), color=None):
    """A small painter of triangles: no graphics card needed."""
    c, s = np.cos(turn), np.sin(turn)
    p = np.stack([pos[:, 0] * c - pos[:, 2] * s, pos[:, 1], pos[:, 0] * s + pos[:, 2] * c], 1)
    f = np.asarray(faces); f = np.concatenate([f[:, [0, 1, 2]], f[:, [0, 2, 3]]]) if f.shape[1] == 4 else f
    w, h = size; x0, x1, y0, y1 = box
    sx = (p[:, 0] - x0) / (x1 - x0) * w; sy = (y1 - p[:, 1]) / (y1 - y0) * h
    fn = np.cross(p[f[:, 1]] - p[f[:, 0]], p[f[:, 2]] - p[f[:, 0]])
    n = np.zeros_like(p)
    for i in range(3): np.add.at(n, f[:, i], fn)
    n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-12
    img = np.full((h, w, 3), 235, np.uint8); zb = np.full((h, w), -9e9)
    L = np.array([-.5, .6, .62]); L /= np.linalg.norm(L)
    for k in range(len(f)):
        a, b, d = f[k]; X = sx[[a, b, d]]; Y = sy[[a, b, d]]
        ix0, ix1, iy0, iy1 = int(max(X.min(), 0)), int(min(X.max() + 1, w - 1)), int(max(Y.min(), 0)), int(min(Y.max() + 1, h - 1))
        if ix1 < ix0 or iy1 < iy0: continue
        gx, gy = np.meshgrid(np.arange(ix0, ix1 + 1), np.arange(iy0, iy1 + 1))
        D = (Y[1] - Y[2]) * (X[0] - X[2]) + (X[2] - X[1]) * (Y[0] - Y[2])
        if abs(D) < 1e-9: continue
        l0 = ((Y[1] - Y[2]) * (gx - X[2]) + (X[2] - X[1]) * (gy - Y[2])) / D; l1 = ((Y[2] - Y[0]) * (gx - X[2]) + (X[0] - X[2]) * (gy - Y[2])) / D; l2 = 1 - l0 - l1
        z = l0 * p[a, 2] + l1 * p[b, 2] + l2 * p[d, 2]
        ok = (l0 >= -1e-6) & (l1 >= -1e-6) & (l2 >= -1e-6) & (z > zb[gy, gx])
        if not ok.any(): continue
        nn = l0[..., None] * n[a] + l1[..., None] * n[b] + l2[..., None] * n[d]
        sh = np.clip(nn @ L, -1, 1); 
        base = np.array([150, 160, 175]) if color is None else l0[..., None] * color[a] + l1[..., None] * color[b] + l2[..., None] * color[d]
        col = base * (.45 + .55 * np.clip(sh, 0, 1))[..., None]
        if fn[k, 2] < 0: col = col * 0 + [90, 40, 40]
        zb[gy[ok], gx[ok]] = z[ok]; img[gy[ok], gx[ok]] = np.clip(col[ok], 0, 255)
    return img
if __name__ == "__main__":
    d = np.load(sys.argv[1]); Image.fromarray(np.concatenate([draw(d["pos"], d["faces"], t, box=(-.35, .35, .7, 1.4) if d["pos"][:, 1].max() > 1.2 else (-.35, .35, -.02, 1.10)) for t in (0, .8, 1.57, 3.14)], 1)).save(sys.argv[2])
