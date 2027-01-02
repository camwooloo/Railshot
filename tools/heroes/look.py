"""Quick pictures of parts while working on them, without any other program."""
import numpy as np, math
from numba import njit
from PIL import Image

@njit(fastmath=True)
def _draw(P, N, C, T, w, h, depth, out):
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

def picture(meshes, file, turn=0.0, middle=(0, 1, 0), high=2.0, size=(700, 900), tilt=0.0):
    """`meshes`: (places, triangles, directions, colour or colours)."""
    k = 2; w, h = size[0] * k, size[1] * k
    depth = np.full((h, w), -1e9); out = np.zeros((h, w, 6)); c, s = math.cos(turn), math.sin(turn)
    R = np.array([[c, 0, -s], [0, 1, 0], [s, 0, c]]); a, b = math.cos(tilt), math.sin(tilt); R = np.array([[1, 0, 0], [0, a, -b], [0, b, a]]) @ R
    for v, t, n, col in meshes:
        q = (v - np.array(middle)) @ R.T; z = h / high
        P = np.stack([w / 2 + q[:, 0] * z, h / 2 - q[:, 1] * z, q[:, 2]], 1); C = np.broadcast_to(np.asarray(col, float), v.shape).copy()
        _draw(P, n @ R.T, C, np.ascontiguousarray(t), w, h, depth, out)
    n = out[..., :3]; n = n / np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-9); col = out[..., 3:]
    lam = lambda d: np.clip((n * (np.array(d) / np.linalg.norm(d))).sum(-1), 0, 1)[..., None]
    lit = lam((.55, .7, .6)) * np.array([1.0, .93, .82]) * .95 + (n[..., 1:2] * .5 + .5) * np.array([.20, .25, .33]) + lam((-.8, .3, -.5)) * np.array([.25, .35, .4]) + .05
    img = np.where(depth[..., None] > -1e8, np.clip(col * lit, 0, 1) ** (1 / 2.2), .55)
    Image.fromarray((img * 255).astype(np.uint8)).resize(size, Image.BOX).save(file)
