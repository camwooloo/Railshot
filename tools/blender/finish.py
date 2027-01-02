"""Turns the fallen cloth into pieces the engine can wear: python finish.py folder-of-simulations folder-of-parts"""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import math, numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import map_coordinates
from piece import normals, glb, folds, save_mask, smooth
import trousers as T, tee as S, shoe as F
SIZE = 1536

class Sheet:
    """The picture of one piece. Places go from 0 to 1, from the upper left."""
    def __init__(s, size=SIZE): s.n = size; s.ink = np.zeros((size, size)); s.shade = np.ones((size, size)); s.detail = np.zeros((size, size))
    def box(s, r): return [round(v * s.n) for v in r]
    def fold(s, r, net, closed, normal, line=1.0, **more):
        x0, y0, x1, y1 = s.box(r); rows, cols = net.shape[:2]
        flip = False
        ink, shade, P, n = folds(net[:, :-1] if closed else net, (y1 - y0, x1 - x0), closed, line=line, **more)
        if (n[::40, ::40].reshape(-1, 3)[:, :] * sample(normal, n.shape[:2])[::40, ::40].reshape(-1, 3)).sum() < 0:
            ink, shade, P, n = folds(net[:, :-1] if closed else net, (y1 - y0, x1 - x0), closed, True, line, **more)
        s.ink[y0:y1, x0:x1] = ink; s.shade[y0:y1, x0:x1] = shade
    def draw(s, what, r, points, wide=.0016, strength=1.0, dashed=0, fill=False):
        """A line through points that are given inside the region r."""
        k = 2; im = Image.new("L", (s.n * k, s.n * k)); d = ImageDraw.Draw(im)
        q = [((r[0] + x * (r[2] - r[0])) * s.n * k, (r[1] + y * (r[3] - r[1])) * s.n * k) for x, y in points]
        if fill: d.polygon(q, fill=255)
        elif dashed:
            long = [0]; 
            for a, b in zip(q, q[1:]): long.append(long[-1] + math.dist(a, b))
            step = dashed * s.n * k; t = np.arange(0, long[-1], step)
            xs, ys = np.interp([t, t + step * .6], long, [p[0] for p in q]), np.interp([t, t + step * .6], long, [p[1] for p in q])
            for i in range(len(t)): d.line([(xs[0][i], ys[0][i]), (xs[1][i], ys[1][i])], fill=255, width=max(1, round(wide * s.n * k)))
        else: d.line(q, fill=255, width=max(1, round(wide * s.n * k)), joint="curve")
        a = np.asarray(im.resize((s.n, s.n), Image.BOX)) / 255 * strength; old = getattr(s, what); np.maximum(old, a, out=old)

def sample(net, size):
    y, x = np.meshgrid(np.linspace(0, net.shape[0] - 1, size[0]), np.linspace(0, net.shape[1] - 1, size[1]), indexing="ij")
    return np.stack([map_coordinates(net[..., i], [y, x], order=1) for i in range(net.shape[2])], -1)
def at(net, v, u):
    y = np.asarray(v) * (net.shape[0] - 1); x = np.asarray(u) * (net.shape[1] - 1)
    return np.stack([map_coordinates(net[..., i], [y, x], order=1, mode="nearest") for i in range(net.shape[2])], -1)

class Cloth:
    """Collects the corners of one material."""
    def __init__(s, name, bones): s.name, s.bones = name, bones; s.p, s.n, s.uv, s.f, s.w, s.k = [], [], [], [], [], 0
    def net(s, pos, nor, uv, w, flip=False, turn=True):
        r, c = pos.shape[:2]
        i = np.arange(r * c).reshape(r, c); f = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4)
        P = pos.reshape(-1, 3); N = nor.reshape(-1, 3)
        # Seen from the side its directions point to.
        fn = np.cross(P[f[:, 2]] - P[f[:, 0]], P[f[:, 3]] - P[f[:, 1]]); 
        if (fn * N[f[:, 0]]).sum() < 0: f = f[:, ::-1]
        s.p.append(P); s.n.append(N); s.uv.append(uv.reshape(-1, 2)); s.w.append(w.reshape(r * c, -1)); s.f.append(f + s.k); s.k += r * c
    def done(s): return dict(name=s.name, pos=np.concatenate(s.p), normal=np.concatenate(s.n), uv=np.concatenate(s.uv), faces=np.concatenate(s.f), bones=s.bones, weights=np.concatenate(s.w))

def uv_net(r, rows, cols):
    v, u = np.meshgrid(np.linspace(0, 1, rows), np.linspace(0, 1, cols), indexing="ij")
    return np.stack([r[0] + u * (r[2] - r[0]), r[1] + v * (r[3] - r[1])], -1)

def pocket(cloth, net, nor, wei, region, u0, u1, v0, v1, high, steps=(7, 9), slope=.35):
    """A flat thing that lies on the cloth, with an edge all round. `slope`: how much thicker it gets towards its lower end."""
    a, b = steps
    ring = lambda n, o0, o1: np.concatenate([[o0], [o0], np.linspace(o0, o1, n), [o1], [o1]])
    us, vs = ring(a, u0, u1), ring(b, v0, v1); k = lambda n: np.array([-.15, .8] + [1.] * n + [.8, -.15])
    V, U = np.meshgrid(vs, us, indexing="ij"); H = np.minimum(k(b)[:, None], k(a)[None, :]); H = H * high * (1 - slope + slope * (V - v0) / (v1 - v0) * 2).clip(.2, 1.3)
    # A little smaller above than below, so that the edge leans.
    lean = np.array([0, .0] + [0.] * a + [.0, 0])
    P, N = at(net, V, U), at(nor, V, U); N /= np.linalg.norm(N, axis=-1, keepdims=True); P = P + N * H[..., None]
    i = np.arange(P.shape[0] * P.shape[1]).reshape(P.shape[:2]); f = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4)
    n = normals(P.reshape(-1, 3), f).reshape(P.shape)
    if (n * N).sum() < 0: n = -n
    uv = np.stack([region[0] + U * (region[2] - region[0]), region[1] + V * (region[3] - region[1])], -1)
    cloth.net(P, n, uv, at(wei, V, U))

def spark(x, y, r, tall=1.0):
    """A star with four long points."""
    p = []
    for i in range(48):
        a = i / 48 * math.tau; c, d = abs(math.cos(a)), abs(math.sin(a)); q = r * max(1 / (c ** .55 + d ** .55) ** (1 / .55), .13)
        p.append((x + math.sin(a) * q, y - math.cos(a) * q * tall))
    return p + p[:1]

def make_trousers(src, out):
    d = np.load(src); pos = d["pos"]; n = normals(pos, d["faces"]); A, R = T.AROUND, T.RING
    hips = np.array([[j * A + i % A for i in range(A + 1)] for j in range(T.UP + 1)])
    base = (T.UP + 1) * A; legs = []
    for s in (0, 1):
        first = [T.UP * A + (i if s == 0 else -i) % A for i in range(T.HALF + 1)] + list(range(base, base + T.GUSSET - 1))
        start = base + T.GUSSET - 1 + s * T.DOWN * R
        legs.append(np.array([first + first[:1]] + [[start + j * R + i % R for i in range(R + 1)] for j in range(T.DOWN)]))
    bones = ["Spine", "Hips", "LeftUpperLeg", "LeftLowerLeg", "LeftFoot", "RightUpperLeg", "RightLowerLeg", "RightFoot"]
    w = np.zeros((len(pos), 8)); y = pos[:, 1]; part = d["place"][:, 0]; t = d["place"][:, 2]
    # By the place on the pattern, so that folds of one spot move together.
    y0 = np.where(part == 0, y, d["start"][:, 1]); up = smooth(.80, .965, y0); knee = smooth(.58, .40, y0)
    left = np.where(part == 0, smooth(-.055, .055, d["start"][:, 0]), np.where(part == 1, 1.0, 0.0))
    mix = smooth(.16, 0, t) * (part > 0) * smooth(.06, 0, np.abs(d["start"][:, 0])); left = left * (1 - mix) + .5 * mix
    w[:, 1] = up
    for k, share in ((2, left), (5, 1 - left)):
        w[:, k] = (1 - up) * share * (1 - knee); w[:, k + 1] = (1 - up) * share * knee * (1 - .25 * smooth(.16, .05, y0)); w[:, k + 2] = (1 - up) * share * knee * .25 * smooth(.16, .05, y0)
    sheet = Sheet(); c = Cloth("trousers", bones); inside = Cloth("lining", bones)
    HIPS = (0, .0, 1, .235); LEG = [(0, .25, .5, 1), (.5, .25, 1, 1)]
    c.net(pos[hips], n[hips], uv_net(HIPS, *hips.shape), w[hips]); sheet.fold(HIPS, pos[hips], True, n[hips], .6)
    for s in (0, 1):
        g = legs[s]; r = LEG[s]
        c.net(pos[g], n[g], uv_net(r, *g.shape), w[g]); sheet.fold(r, pos[g], True, n[g], least=.022, thin=1.15)
        # Inside of the hem.
        k = g[-16:]; edge = np.linspace(0, 1, 16)[:, None, None]; uv = uv_net((.1, .1, .9, .9), *k.shape)
        inside.net(pos[k] - n[k] * .0035 * (1 - edge ** 8), -n[k], uv, w[k])
        # Front a=0 lies at u=.1375, outside at .3875, back at .6375.
        line = lambda what, pts, **k: sheet.draw(what, r, pts, **k)
        for u in (.3875, .8875): line("ink", [(u, 0), (u, 1)], wide=.0013, strength=.9); line("detail", [(u + .012, 0), (u + .012, 1)], wide=.0008, strength=.6, dashed=.005)
        for v in (.965,): line("ink", [(0, v), (1, v)], wide=.0011, strength=.7)
        line("detail", [(0, .972), (1, .972)], wide=.0008, strength=.6, dashed=.005)
        # Knee panel.
        for pts in ([(.3875, .40), (.27, .425), (.02, .425), (-.0, .42)], [(.3875, .645), (.27, .625), (.02, .625), (0, .63)]):
            line("ink", pts, wide=.0014, strength=.9); line("detail", [(x, q + .008) for x, q in pts], wide=.0008, strength=.55, dashed=.005)
        for x in (.09, .185): line("ink", [(x, .425), (x + .004, .47)], wide=.001, strength=.7)
        for v in (.395, .655): line("ink", [(.3875, v), (.6, v + .01), (.8875, v)], wide=.0012, strength=.8)
        # The big pocket on the outside, its flap over it.
        pocket(c, pos[g], n[g], w[g], r, .285, .49, .215, .395, .013)
        pocket(c, pos[g], n[g], w[g], r, .278, .497, .190, .245, .019, (7, 4), slope=.1)
        P = [(.285, .215), (.285, .395), (.49, .395), (.49, .215)]
        line("ink", P, wide=.0016); line("detail", [(.297, .25), (.297, .385), (.478, .385), (.478, .25)], wide=.0008, strength=.6, dashed=.005)
        line("ink", [(.345, .25), (.345, .395)], wide=.0012, strength=.9); line("ink", [(.43, .25), (.43, .395)], wide=.0012, strength=.9)
        line("ink", [(.278, .190), (.278, .245), (.497, .245), (.497, .190), (.278, .190)], wide=.0018); line("detail", [(.288, .197), (.288, .238), (.487, .238), (.487, .197)], wide=.0008, strength=.6, dashed=.005)
        for x in (.31, .465): line("ink", [(x + .007 * math.sin(a), .226 + .0045 * math.cos(a)) for a in np.linspace(0, math.tau, 14)], fill=True, wide=.001)
        # A few small sparks as if sewn on.
        for x, v, q in ([(.20, .52, .030), (.06, .73, .022), (.44, .80, .026)] if s == 0 else [(.10, .50, .024), (.30, .76, .030), (.70, .60, .024)]):
            line("detail", spark(x, v, q * 1.7, .5 / .75), fill=True, strength=.9)
    # Waistband, fly, front and back pockets.
    line = lambda what, pts, **k: sheet.draw(what, HIPS, pts, **k)
    pocket(c, pos[hips], n[hips], w[hips], HIPS, -.0, 1.0, .0, .15, .0035, (A // 2 + 1, 2), slope=0)
    line("ink", [(0, .155), (1, .155)], wide=.0018); line("detail", [(0, .135), (1, .135)], wide=.0008, strength=.6, dashed=.004); line("detail", [(0, .02), (1, .02)], wide=.0008, strength=.6, dashed=.004)
    for s in (1, -1):
        q = lambda p: [((s * x) % 1.0, y) for x, y in p]
        line("ink", q([(.075, .16), (.09, .32), (.13, .50), (.205, .60)]), wide=.0016); line("detail", q([(.067, .16), (.082, .33), (.124, .52), (.20, .62)]), wide=.0008, strength=.6, dashed=.004)
        line("ink", q([(.25, .16), (.25, 1)]), wide=.0012, strength=.9)
        x0, x1 = (.315, .445) if s > 0 else (-.445 % 1, -.315 % 1)
        pocket(c, pos[hips], n[hips], w[hips], HIPS, x0, x1, .40, .97, .004, (6, 6), 0); pocket(c, pos[hips], n[hips], w[hips], HIPS, x0 - .004, x1 + .004, .36, .54, .008, (6, 3), 0)
        line("ink", [(x0, .54), (x0, .97), (x1, .97), (x1, .54)], wide=.0016); line("ink", [(x0 - .004, .36), (x0 - .004, .54), (x1 + .004, .54), (x1 + .004, .36), (x0 - .004, .36)], wide=.0016)
        for x in (.06, .17, .30, .42):
            x = (s * x) % 1; pocket(c, pos[hips], n[hips], w[hips], HIPS, x - .008, x + .008, .0, .20, .009, (2, 3), 0)
            line("ink", [(x - .008, 0), (x - .008, .2), (x + .008, .2), (x + .008, 0)], wide=.0011)
    line("ink", [(.0, .0), (.0, 1)], wide=.0014); line("ink", [(1, .0), (1, 1)], wide=.0014); line("ink", [(.5, .15), (.5, 1)], wide=.0012)
    line("ink", [(.033, .155), (.033, .68), (.022, .82), (0, .90)], wide=.0013); line("detail", [(.029, .155), (.029, .67), (.02, .79), (0, .87)], wide=.0008, strength=.6, dashed=.004)
    glb(f"{out}/street-trousers.glb", [c.done(), inside.done()], .0012); save_mask(f"{out}/street-trousers.png", sheet.ink, sheet.shade, sheet.detail)

def over_waist(pos):
    """The shirt fell on a bare body. It needs room for the waistband and the belt below it."""
    p = pos.copy(); need = smooth(1.115, 1.055, p[:, 1]); x, z = .1215 + .018 * need, .0975 + .022 * need
    k = np.sqrt((p[:, 0] / x) ** 2 + ((p[:, 2] + .003) / z) ** 2); g = np.where(np.abs(p[:, 0]) < .2, np.maximum(1, 1 + (1 / np.maximum(k, .3) - 1) * need), 1)
    p[:, 0] *= g; p[:, 2] = (p[:, 2] + .003) * g - .003; return p

def make_tee(src, out):
    d = np.load(src); pos = over_waist(d["pos"]); n = normals(pos, d["faces"]); q = d["quads"]; f = d["faces"]; C, rows = S.ACROSS, S.LOW + S.HIGH
    nets = []
    for part in (0, 1):
        g = np.zeros((rows + 1, C + 1), int)
        for (p, i, r), c in zip(q, f):
            if p == part:
                c = c if part == 0 else c[::-1]
                g[r, i], g[r, i + 1], g[r + 1, i + 1], g[r + 1, i] = c
        nets.append(g[::-1] if part == 0 else g[::-1, ::-1])
    for part, s in ((2, 1), (3, -1)):
        N = 2 * S.HIGH; g = np.zeros((S.SLEEVE + 1, N + 1), int)
        for (p, k, j), c in zip(q, f):
            if p == part:
                c = c if s > 0 else c[::-1]
                g[j, k], g[j + 1, k], g[j + 1, k + 1], g[j, k + 1] = c
        nets.append(g)
    bones = ["Chest", "Spine", "Hips", "LeftShoulder", "LeftUpperArm", "LeftLowerArm", "RightShoulder", "RightUpperArm", "RightLowerArm"]
    w = np.zeros((len(pos), 9)); pl, st = d["place"], d["start"]; y = st[:, 1]
    k = np.abs(2 * pl[:, 1] - 1); high = np.clip((pl[:, 2] * rows - S.LOW) / S.HIGH, 0, 1); body = pl[:, 0] < 2
    arm = np.where(body, .75 * smooth(.45, 1, k) * smooth(0, .5, high), .75 + .25 * smooth(0, .25, pl[:, 2]))
    # The row that both share at the armpit.
    arm = np.where(~body, arm * np.where(pl[:, 2] < .3, 1 - smooth(.3, 0, pl[:, 2]) * smooth(.12, 0, np.minimum(pl[:, 1], 1 - pl[:, 1])) * .9, 1), arm)
    low = np.where(body, 0, .35 * smooth(.6, 1.0, pl[:, 2]))
    spine = smooth(1.20, 1.07, y); hip = .92 * smooth(1.08, 1.0, y); left = st[:, 0] > 0
    for o, side in ((3, left), (6, ~left)):
        w[:, o] = arm * side * .30 * body; w[:, o + 1] = arm * side * np.where(body, .70, 1 - low); w[:, o + 2] = arm * side * low
    w[:, 0] = (1 - arm) * (1 - spine); w[:, 1] = (1 - arm) * spine * (1 - hip); w[:, 2] = (1 - arm) * spine * hip
    sheet = Sheet(); c = Cloth("tee", bones); inside = Cloth("lining", bones)
    R = [(0, 0, .5, .70), (.5, 0, 1, .70), (0, .72, .5, 1), (.5, .72, 1, 1)]
    for i, g in enumerate(nets):
        c.net(pos[g], n[g], uv_net(R[i], *g.shape), w[g]); sheet.fold(R[i], pos[g], i > 1, n[g], .9, least=.024, thin=1.3)
        e = g[-9:]; uv = uv_net((.1, .1, .9, .9), *e.shape); edge = np.linspace(0, 1, 9)[:, None, None]
        inside.net(pos[e] - n[e] * .003 * (1 - edge ** 6), -n[e], uv, w[e])
        line = lambda what, pts, **k: sheet.draw(what, R[i], pts, **k)
        v = .955 if i < 2 else .90
        line("ink", [(0, v), (1, v)], wide=.0011, strength=.75); line("ink", [(0, v + .008), (1, v + .008)], wide=.0009, strength=.35)
        if i > 1: line("ink", [(0, .005), (1, .005)], wide=.0022)
        else: line("ink", [(0, S.HIGH / rows), (0, 1)], wide=.003); line("ink", [(1, S.HIGH / rows), (1, 1)], wide=.003)
    # The neck: its edge in front from her right to her left, and back again behind.
    f0, b0 = nets[0][0], nets[1][0]; on = lambda g: [i for i in range(C + 1) if abs(2 * i / C - 1) <= S.NECK + 1e-6]
    loop = [f0[i] for i in on(f0)] + [b0[i] for i in on(b0)][1:]; under = [nets[0][2][i] for i in on(f0)] + [nets[1][2][i] for i in on(b0)][1:]
    P = pos[loop]; up = P - pos[under]; up /= np.linalg.norm(up, axis=1, keepdims=True) + 1e-9
    # Smooth along the edge.
    nn = n[loop].copy()
    for a in (up, nn):
        for _ in range(4): a[:-1] = (a[:-1] * 2 + np.roll(a[:-1], 1, 0) + np.roll(a[:-1], -1, 0)) / 4
        a[-1] = a[0]; a /= np.linalg.norm(a, axis=1, keepdims=True)
    rib = np.stack([P - up * .011 + nn * .0005, P - up * .0105 + nn * .0035, P - up * .003 + nn * .0045, P + up * .004 + nn * .0035, P + up * .0055 + nn * .000, P + up * .003 - nn * .004, P - up * .008 - nn * .005])
    i = np.arange(rib.shape[0] * rib.shape[1]).reshape(rib.shape[:2]); ff = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4); rn = normals(rib.reshape(-1, 3), ff).reshape(rib.shape)
    if (rn[2] * nn).sum() < 0: rn = -rn
    c.net(rib, rn, uv_net((.02, .703, .98, .717), *rib.shape[:2]), np.repeat(w[loop][None], 7, 0))
    sheet.draw("ink", (.02, .703, .98, .717), [(0, .12), (1, .12)], wide=.0022); 
    # Print on the front: a long spark in a broken ring, our own mark.
    cx, cy, k = .5, .43, .5 / .70
    sheet.draw("detail", R[0], [(cx + (x - cx) * .62, y) for x, y in spark(cx, cy, .30, k)], fill=True)
    for a0, a1 in ((.25, 1.25), (1.9, 2.85), (3.4, 4.4), (5.05, 6.0)):
        sheet.draw("detail", R[0], [(cx + .125 * math.sin(a), cy - .20 * k * math.cos(a)) for a in np.linspace(a0, a1, 24)], wide=.006)
    for x, v, q2 in ((.70, .30, .045), (.31, .55, .035)): sheet.draw("detail", R[0], [(x + (a - x) * .7, b) for a, b in spark(x, v, q2, k)], fill=True)
    glb(f"{out}/street-tee.glb", [c.done(), inside.done()], .0012); save_mask(f"{out}/street-tee.png", sheet.ink, sheet.shade, sheet.detail)

def make_shoe(out):
    sole, top = F.shoe(); bones = ["LeftFoot", "LeftToes", "LeftLowerLeg"]; sheet = Sheet(768); c = Cloth("shoe", bones)
    def w(p):
        toes = smooth(.055, .105, p[..., 2]); shin = .35 * smooth(.09, .125, p[..., 1]) * (1 - toes); return np.stack([1 - toes - shin, toes, shin], -1)
    TOP, SOLE, LACE, DARK = (0, 0, 1, .60), (0, .62, 1, .90), (0, .92, .5, .96), (.55, .93, .95, .99)
    for net, r in ((sole, SOLE), (top, TOP)):
        i = np.arange(net.shape[0] * net.shape[1]).reshape(net.shape[:2]); f = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4)
        # Joined where the ring closes.
        g = f.copy(); cols = net.shape[1]; g = np.where(g % cols == cols - 1, g - cols + 1, g); nor = normals(net.reshape(-1, 3), g); nor = nor.reshape(net.shape); nor[:, -1] = nor[:, 0]
        mid = net.mean((0, 1)); 
        if (nor[2] * (net[2] - net[2].mean(0))).sum() < 0: nor = -nor
        c.net(net, nor, uv_net(r, *net.shape[:2]), w(net))
    # Below the sole.
    flat = sole[0]; m = flat.mean(0); disc = np.stack([flat, np.broadcast_to(m, flat.shape)]); c.net(disc, np.broadcast_to([0., -1, 0], disc.shape), uv_net((.1, .88, .9, .89), 2, flat.shape[0]), w(disc))
    # Tongue, and laces that cross it.
    way = lambda t: (F.instep(min(t + .02, 1.15)) - F.instep(t - .02)) / np.linalg.norm(F.instep(min(t + .02, 1.15)) - F.instep(t - .02))
    tongue = np.array([[F.instep(t) + [x * (.016 + .004 * t), 0, 0] + np.cross(way(t), [1, 0, 0]) * (-1 if np.cross(way(t), [1, 0, 0])[1] < 0 else 1) * (.0045 - .004 * x * x) for x in np.linspace(-1, 1, 7)] for t in np.linspace(.12, 1.16, 9)])
    i = np.arange(63).reshape(9, 7); f = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4); tn = normals(tongue.reshape(-1, 3), f).reshape(tongue.shape); tn = tn if tn[..., 1].sum() > 0 else -tn
    T2 = (.55, .905, .7, .925); c.net(tongue, tn, uv_net(T2, 9, 7), w(tongue))
    def cord(pts, r, region):
        pts = np.array(pts); d = np.gradient(pts, axis=0); d /= np.linalg.norm(d, axis=1, keepdims=True); net = []; nn = []
        for p, q in zip(pts, d):
            a = np.cross(q, [0, 1, .3]); a /= np.linalg.norm(a); b = np.cross(a, q); ring = [(a * math.cos(t) * r * 1.7 + b * math.sin(t) * r) for t in np.linspace(0, math.tau, 7)]; net.append([p + o for o in ring]); nn.append([o / np.linalg.norm(o) for o in ring])
        net = np.array(net); c.net(net, np.array(nn), uv_net(region, *net.shape[:2]), w(net))
    for i, t in enumerate(np.linspace(.20, .92, 6)):
        o = np.array([0, .0075, .004]); a, b = F.instep(t), F.instep(min(t + .07, 1)); k = .0235 + .003 * t
        for s in (1, -1): cord([a + [-s * k, -.006, -.003], a * .7 + b * .3 + o * .8 + [-s * k * .5, 0, 0], (a + b) / 2 + o, a * .3 + b * .7 + o * .8 + [s * k * .5, 0, 0], b + [s * k, -.005, -.003]], .0022, LACE)
    top_ = F.instep(.98) + [0, .009, .006]
    for s in (1, -1):
        cord([top_, top_ + [s * .014, .007, .012], top_ + [s * .030, .002, .016], top_ + [s * .026, -.010, .012], top_ + [s * .008, -.002, .004], top_], .0017, LACE)
        cord([top_, top_ + [s * .010, -.006, .014], top_ + [s * .020, -.022, .020], top_ + [s * .030, -.040, .022]], .0017, LACE)
    # Panels: the front of the toe is at u=0, the outside at .25, the heel at .5.
    ln = lambda what, r, pts, **k: sheet.draw(what, r, pts, **k); L = 12.0
    for s in (1, -1):
        q = lambda p: [((s * x) % 1.0001, y / L) for x, y in p]
        def part(what, p, **k):
            # Lines that pass the front are drawn twice.
            for o in (0, 1, -1): sheet.draw(what, TOP, [(s * x + o, y / L) for x, y in p], **k)
        part("ink", [(0, 3.3), (.06, 3.1), (.11, 2.2), (.135, 1.0), (.14, 0)], wide=.003); part("ink", [(.135, 1.1), (.22, 2.0), (.33, 2.2), (.40, 1.6), (.5, 1.5)], wide=.003)
        part("detail", [(.16, 1.2), (.215, 1.9), (.27, 5.3), (.30, 6.4), (.34, 6.4), (.31, 5.0), (.285, 2.2), (.22, 2.0)], fill=True)
        part("ink", [(.16, 1.2), (.215, 1.9), (.27, 5.3), (.30, 6.4), (.34, 6.4), (.31, 5.0), (.285, 2.2)], wide=.003)
        part("ink", [(.40, 1.6), (.405, 5.0), (.43, 8.6)], wide=.003); part("detail", [(.44, 3.0), (.44, 6.6), (.5, 6.6), (.5, 3.0)], fill=True); part("ink", [(.44, 3.0), (.44, 6.6), (.5, 6.6)], wide=.0026); part("ink", [(.44, 3.0), (.5, 3.0)], wide=.0026)
        part("ink", [(.0, 8.1), (.5, 8.1)], wide=.0026, strength=.9)
        part("ink", [(.07, 3.2), (.12, 5.4), (.19, 7.8)], wide=.0022, strength=.8)
        for x in np.linspace(.02, .09, 4): part("ink", [(x, 1.7), (x + .004, 1.95)], wide=.003, strength=.8)
        for o in (0, 1):
            sheet.draw("ink", SOLE, [(s * x + o, y) for x, y in [(0, .5), (.1, .56), (.2, .50), (.35, .60), (.5, .52)]], wide=.0034)
            sheet.draw("detail", SOLE, [(s * x + o, y) for x, y in [(.36, .66), (.40, .84), (.5, .84), (.5, .66)]], fill=True)
            sheet.draw("ink", SOLE, [(s * x + o, .995) for x in (0, .5)], wide=.005)
            for x in np.linspace(.03, .47, 12): sheet.draw("ink", SOLE, [(s * x + o, .16), (s * x + o, .36)], wide=.0026, strength=.9)
    sheet.shade[int(768 * .605 * 11 / 12):int(768 * .61)] = .0; y0 = int(768 * .6 * 9.6 / 12); sheet.shade[y0:int(768 * .61)] = .15
    glb(f"{out}/street-shoe.glb", [c.done()]); save_mask(f"{out}/street-shoe.png", sheet.ink, sheet.shade, sheet.detail)

if __name__ == "__main__":
    src, out = sys.argv[1:3]; what = sys.argv[3:] or ["trousers", "tee", "shoe"]
    if "trousers" in what: make_trousers(f"{src}/trousers.npz", out)
    if "tee" in what: make_tee(f"{src}/tee.npz", out)
    if "shoe" in what: make_shoe(out)
