"""Gear that is worn over the clothes: a vest with pouches, knee pads and a helmet, all in one picture.
python gear.py folder-of-simulations folder-of-parts. It lies on the fallen cloth, so run it again after that changes."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import math, numpy as np
from scipy.ndimage import gaussian_filter1d, maximum_filter1d, gaussian_filter
from piece import normals, glb, save_mask, smooth
from finish import Sheet, Cloth, pocket, uv_net, spark, over_waist

BAG, BACK, MAG, ADMIN, PANEL = (0, 0, .25, .25), (.25, 0, .5, .25), (.5, 0, .64, .2), (.65, 0, .8, .1), (.81, 0, 1, .2)
SIDE, STRAP, RADIO, WEB = (0, .27, .5, .37), (.51, .27, .68, .40), (.70, .27, .82, .40), (.84, .27, .99, .31)
# From here down everything is hard, and takes the colour of the armour.
KNEE, CAP, SHELL, RAIL, MOUNT, BUCKLE = (0, .51, .24, .75), (0, .77, .24, .98), (.26, .51, 1, .86), (.26, .88, .6, .98), (.62, .88, .74, .98), (.76, .88, .84, .94)

def grid(f, us, vs): return np.array([[f(u, v) for u in us] for v in vs])
def facing(net, out):
    """Directions of a net, on the side on which `out` lies."""
    i = np.arange(net.shape[0] * net.shape[1]).reshape(net.shape[:2]); f = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4)
    n = normals(net.reshape(-1, 3), f).reshape(net.shape); return n * np.sign((n * (net - out)).sum(-1, keepdims=True) + 1e-12)
def cord(c, pts, r, region, w, sides=6):
    pts = np.array(pts, float); d = np.gradient(pts, axis=0); d /= np.linalg.norm(d, axis=1, keepdims=True); net, nn = [], []
    for p, q in zip(pts, d):
        a = np.cross(q, [.3, .2, 1]); a /= np.linalg.norm(a); b = np.cross(a, q); ring = [a * math.cos(t) + b * math.sin(t) for t in np.linspace(0, math.tau, sides + 1)]; net.append([p + o * r for o in ring]); nn.append(ring)
    net = np.array(net); c.net(net, np.array(nn), uv_net(region, *net.shape[:2]), w(net))
def bend(points, t):
    """A smooth line through points."""
    p = np.array(points, float); x = np.clip(t, 0, 1) * (len(p) - 1); i = min(int(x), len(p) - 2); f = x - i; a, b = p[i], p[i + 1]; z = p[i - 1] if i else 2 * a - b; e = p[i + 2] if i + 2 < len(p) else 2 * b - a
    return .5 * (2 * a + (b - z) * f + (2 * z - 5 * a + 4 * b - e) * f * f + (3 * a - z - 3 * b + e) * f ** 3)

def vest(src, sheet):
    d = np.load(f"{src}/tee.npz"); tee = over_waist(d["pos"])[d["place"][:, 0] < 2]; bones = ["Chest", "Spine", "Hips"]; c = Cloth("gear", bones)
    def w(p):
        # As the shirt below it, without the arms.
        y = p[..., 1]; s = smooth(1.20, 1.07, y); h = .92 * smooth(1.08, 1.0, y); return np.stack([1 - s, s * (1 - h), s * h], -1)
    ys = np.linspace(1.03, 1.31, 57)
    def plate(side):
        # Stiff, so it only follows the body from far: a bow across, and a slow line from top to bottom.
        z = np.array([max((side * q[2] + 2.3 * q[0] ** 2 for q in tee[(np.abs(tee[:, 1] - y) < .012) & (np.abs(tee[:, 0]) < .125)]), default=0) for y in ys])
        z = gaussian_filter1d(maximum_filter1d(z, 11), 7) + .003; return lambda x, y: side * (np.interp(y, ys, z) - 2.3 * x * x)
    front, back = plate(1), plate(-1)
    line = lambda what, r, pts, **k: sheet.draw(what, r, pts, **k)
    half = lambda v: .080 + .042 * smooth(.02, .30, v); tall = lambda v: 1.283 - .218 * v
    US, VS = np.linspace(-1, 1, 41), np.linspace(0, 1, 41); mid = np.array([0, 1.17, 0])
    nets = {}
    for name, z, r, high in (("front", front, BAG, .016), ("back", back, BACK, .018)):
        net = grid(lambda u, v: [u * half(v), tall(v), z(u * half(v), tall(v))], US, VS); n = facing(net, mid); nets[name] = (net, n, high)
        pocket(c, net, n, w(net), r, .0, 1, .0, 1, high, (9, 11), slope=0)
        line("ink", r, [(.01, .01), (.99, .01), (.99, .99), (.01, .99), (.01, .01)], wide=.0026); line("detail", r, [(.05, .05), (.95, .05), (.95, .95), (.05, .95), (.05, .05)], wide=.0008, strength=.35, dashed=.004)
        for v in np.arange(.16, .97, .10):
            line("ink", r, [(.04, v), (.96, v)], wide=.0011, strength=.8); line("ink", r, [(.04, v + .05), (.96, v + .05)], wide=.0011, strength=.8)
            for u in np.arange(.10, .95, .133): line("ink", r, [(u, v), (u, v + .05)], wide=.0013, strength=.7)
    def on(name, r, u0, u1, v0, v1, lift, high, steps=(5, 6), slope=.2):
        net, n, base = nets[name]; lifted = net + n * (base - .001 + lift); pocket(c, lifted, n, w(net), r, u0, u1, v0, v1, high, steps, slope)
    # A pocket maps its own place on the net into its region, so each of these gets a region that puts it where its drawing is.
    def place(r, u0, u1, v0, v1): a, b = (r[2] - r[0]) / (u1 - u0), (r[3] - r[1]) / (v1 - v0); return (r[0] - u0 * a, r[1] - v0 * b, r[0] - u0 * a + a, r[1] - v0 * b + b)
    for k in (-1, 0, 1):
        u = .5 + k * .318
        on("front", place(MAG, u - .145, u + .145, .50, .97), u - .145, u + .145, .50, .97, 0, .026, slope=.1)
        on("front", place((MAG[0], MAG[1], MAG[2], MAG[1] + .06), u - .155, u + .155, .46, .62), u - .155, u + .155, .46, .62, .006, .0245, (5, 3), .1)
        on("front", place(WEB, u - .035, u + .035, .44, .74), u - .035, u + .035, .44, .74, .012, .0215, (2, 4), 0)
    line("ink", MAG, [(.02, .01), (.98, .01), (.98, .99), (.02, .99), (.02, .01)], wide=.0026); line("ink", MAG, [(.0, .30), (1, .30)], wide=.0024); line("detail", MAG, [(.06, .26), (.94, .26)], wide=.0008, strength=.4, dashed=.004)
    line("ink", MAG, [(.20, .32), (.17, .98)], wide=.0013); line("ink", MAG, [(.80, .32), (.83, .98)], wide=.0013); line("ink", MAG, [(.02, .86), (.98, .86)], wide=.0011, strength=.7)
    line("ink", WEB, [(.02, .03), (.98, .03), (.98, .97), (.02, .97), (.02, .03)], wide=.0018)
    on("front", place(ADMIN, .22, .78, .10, .40), .22, .78, .10, .40, 0, .011, (6, 4), 0)
    line("ink", ADMIN, [(.01, .02), (.99, .02), (.99, .98), (.01, .98), (.01, .02)], wide=.0024); line("ink", ADMIN, [(.03, .2), (.97, .2)], wide=.0013); line("ink", ADMIN, [(.90, .2), (.90, .34)], wide=.002)
    line("detail", ADMIN, spark(.5, .6, .26, 1.5), fill=True)
    on("back", place(PANEL, .16, .84, .26, .90), .16, .84, .26, .90, 0, .024, (7, 7), .15)
    line("ink", PANEL, [(.01, .01), (.99, .01), (.99, .99), (.01, .99), (.01, .01)], wide=.0026); line("ink", PANEL, [(.08, .99), (.08, .14), (.16, .08), (.84, .08), (.92, .14), (.92, .99)], wide=.0015); line("ink", PANEL, [(.92, .30), (.94, .40)], wide=.003)
    line("ink", PANEL, [(.2, .55), (.8, .55), (.8, .9), (.2, .9), (.2, .55)], wide=.0013); line("detail", PANEL, [(.24, .59), (.76, .59), (.76, .86), (.24, .86), (.24, .59)], wide=.0008, strength=.4, dashed=.004)
    # Around the sides.
    for s in (1, -1):
        def side(u, v):
            y = 1.172 - .088 * v; x = .108; return np.array([s, 1, 1]) * bend([(x, y, front(x, y) + .006), (.143, y, .040), (.1605, y, .0), (.143, y, -.045), (x, y, back(x, y) - .006)], u)
        net = grid(side, np.linspace(0, 1, 25), np.linspace(0, 1, 9)); n = facing(net, mid); pocket(c, net, n, w(net), SIDE, 0, 1, 0, 1, .007, (13, 2), 0)
        # A radio with its aerial behind the left arm and a pouch behind the right one, so that the arms can hang down.
        r, u0, u1, high = (RADIO, .69, .92, .022) if s > 0 else (place((ADMIN[0], ADMIN[1], ADMIN[2], ADMIN[3]), .66, .93, -.05, .95), .66, .93, .020)
        up = net + n * .006; pocket(c, up, n, w(net), place(RADIO, u0, u1, -.35, .95) if s > 0 else r, u0, u1, max(-.0, -.05), .95, high, (4, 5), .1)
        if s > 0:
            foot = side(.80, 0) + [.010, 0, -.014]; cord(c, [foot + [0, h, -.03 * (h / .2) ** 2] for h in np.linspace(-.01, .17, 8)], .0026, BUCKLE, w); cord(c, [foot + [0, h, 0] for h in (-.01, 0, .01, .022)], .0075, BUCKLE, w, 8)
    for v in (.12, .44, .56, .88): line("ink", SIDE, [(0, v), (1, v)], wide=.0013, strength=.85)
    line("ink", SIDE, [(0, .01), (1, .01)], wide=.0026); line("ink", SIDE, [(0, .99), (1, .99)], wide=.0026)
    for u in np.arange(.06, 1, .08): line("ink", SIDE, [(u, .12), (u, .44)], wide=.0012, strength=.7); line("ink", SIDE, [(u, .56), (u, .88)], wide=.0012, strength=.7)
    line("ink", RADIO, [(.02, .02), (.98, .02), (.98, .98), (.02, .98), (.02, .02)], wide=.0026); line("ink", RADIO, [(.02, .55), (.98, .55)], wide=.0018); line("ink", RADIO, [(.45, .3), (.45, .8), (.6, .8), (.6, .3)], wide=.0014)
    # Over the shoulders: outside of all the cloth that lies there.
    near = tee[np.abs(np.abs(tee[:, 0]) - .080) < .026]; cy, cz = 1.24, -.008; a = np.arctan2(near[:, 2] - cz, near[:, 1] - cy); far = np.hypot(near[:, 2] - cz, near[:, 1] - cy)
    at = np.linspace(-1.9, 1.9, 61); reach = gaussian_filter1d(maximum_filter1d(np.array([max(far[np.abs(a - t) < .09], default=.08) for t in at]), 5), 3) + .007
    first, last = math.atan2(front(.08, 1.262) + .014 - cz, 1.262 - cy), math.atan2(back(.08, 1.262) - .016 - cz, 1.262 - cy)
    for s in (1, -1):
        def over(u, v):
            t = first + (last - first) * v; r = np.interp(t, at, reach); r = max(r, math.hypot((front if t > 0 else back)(.08, 1.262) + (.015 if t > 0 else -.017) - cz, .022) * (smooth(.28, .0, v) + smooth(.72, 1, v)) if min(v, 1 - v) < .28 else 0)
            return [s * (.080 + .0235 * u), cy + math.cos(t) * r - .004 * u, cz + math.sin(t) * r]
        net = grid(over, np.linspace(-1, 1, 7), np.linspace(0, 1, 33)); n = facing(net, np.array([s * .08, 1.20, 0])); pocket(c, net, n, w(net), STRAP, 0, 1, 0, 1, .009, (3, 13), 0)
        # A clip in front.
        pocket(c, net + n * .008, n, w(net), place(BUCKLE, .1, .9, .10, .19), .1, .9, .10, .19, .006, (2, 2), 0)
    line("ink", STRAP, [(.02, 0), (.02, 1)], wide=.003); line("ink", STRAP, [(.98, 0), (.98, 1)], wide=.003)
    for v in (.24, .36, .5, .64, .76): line("ink", STRAP, [(.05, v), (.95, v)], wide=.0014, strength=.8)
    line("ink", BUCKLE, [(.04, .05), (.96, .05), (.96, .95), (.04, .95), (.04, .05)], wide=.0022); line("ink", BUCKLE, [(.2, .5), (.8, .5)], wide=.002)
    # A loop to pull somebody by.
    z = back(0, 1.27) - .018; cord(c, [[-.032, 1.262, z], [-.030, 1.290, z - .004], [-.018, 1.303, z - .007], [0, 1.306, z - .008], [.018, 1.303, z - .007], [.030, 1.290, z - .004], [.032, 1.262, z]], .0045, WEB, w)
    return c.done()

def knees(src, sheet):
    """The left one. The bend of the knee turns it by half, as a stiff cap does."""
    d = np.load(f"{src}/trousers.npz"); leg = d["pos"][d["place"][:, 0] == 1]; mx, mz = .068, .006; c = Cloth("gear", ["LeftUpperLeg", "LeftLowerLeg"])
    def w(p): return np.broadcast_to([.5, .5], p.shape[:2] + (2,)).copy()
    near = leg[np.abs(leg[:, 1] - .485) < .125]; a = np.arctan2(near[:, 0] - mx, near[:, 2] - mz); far = np.hypot(near[:, 0] - mx, near[:, 2] - mz)
    A, Y = np.linspace(-math.pi, math.pi, 49), np.linspace(.38, .59, 22); R = np.zeros((22, 49))
    for j, y in enumerate(Y):
        for i, t in enumerate(A):
            q = (np.abs(near[:, 1] - y) < .014) & (np.abs((a - t + math.pi) % math.tau - math.pi) < .13); R[j, i] = far[q].max() if q.any() else 0
    R[:, -1] = R[:, 0] = np.maximum(R[:, 0], R[:, -1]); R = gaussian_filter(R, (2.0, 1.5), mode=("nearest", "wrap"))
    from scipy.interpolate import RegularGridInterpolator
    f = RegularGridInterpolator((Y, A), R, bounds_error=False, fill_value=None); r = lambda y, t: float(f((y, (t + math.pi) % math.tau - math.pi)))
    hull = lambda t, y, o: [mx + math.sin(t) * (r(y, t) + o), y, mz + math.cos(t) * (r(y, t) + o)]; mid = np.array([mx, .485, mz])
    # Two bands that hold it.
    for y in (.535, .432):
        net = grid(lambda u, v: hull(u * math.tau, y + .011 - .022 * v, .003), np.linspace(0, 1, 33), np.linspace(0, 1, 3)); n = facing(net, mid * [1, 0, 1] + [0, y, 0]); pocket(c, net, n, w(net), WEB, 0, 1, 0, 1, .004, (25, 2), 0)
    # Round at its corners, and domed over the knee.
    def shell(u, v, k=1.0, o=.005):
        x, q = u * math.sqrt(1 - .30 * v * v), v * math.sqrt(1 - .22 * u * u); return hull(x * .80 * k, .486 - q * .080 * k, o + .014 * (1 - u * u) * (1 - v * v))
    span = np.linspace(-1, 1, 21)
    for k, o, region, high, steps in ((1.0, .003, KNEE, .009, (11, 11)), (.66, .012, CAP, .010, (9, 9))):
        net = grid(lambda u, v: shell(u, v, k, o), span, span); n = facing(net, mid); pocket(c, net, n, w(net), region, 0, 1, 0, 1, high, steps, 0)
        sheet.draw("ink", region, [(.015, .015), (.985, .015), (.985, .985), (.015, .985), (.015, .015)], wide=.003)
    for s in (0, 1):
        q = lambda p: [(1 - x if s else x, y) for x, y in p]
        sheet.draw("ink", KNEE, q([(.0, .33), (.10, .36), (.20, .36)]), wide=.0022); sheet.draw("ink", KNEE, q([(.0, .67), (.10, .64), (.20, .64)]), wide=.0022)
        sheet.draw("ink", CAP, q([(.5, .30), (.25, .24), (.05, .10)]), wide=.0022); sheet.draw("ink", CAP, q([(.5, .72), (.25, .78), (.05, .92)]), wide=.0022); sheet.draw("ink", CAP, q([(.5, .44), (.32, .42)]), wide=.0018); sheet.draw("ink", CAP, q([(.5, .56), (.32, .58)]), wide=.0018)
        for y in (.12, .88): sheet.draw("ink", KNEE, [(x + .018 * math.sin(a), y + .018 * math.cos(a)) for x in [.9 if s else .1] for a in np.linspace(0, math.tau, 12)], fill=True)
    return c.done()

def helmet(sheet):
    c = Cloth("gear", ["Head"]); w = lambda p: np.ones(p.shape[:2] + (1,)); ball, size = np.array([0, 1.533, -.012]), np.array([.0905, .121, .109]) + .0275
    # High over the ears, low behind.
    rim = lambda t: np.interp(abs((t + math.pi) % math.tau - math.pi), [0, .5, .95, 1.35, 1.8, 2.25, 2.7, math.pi], np.radians([15, 14, 11, 9, 7, -14, -24, -26]))
    def at(t, v, o=0.0):
        e = math.pi / 2 - (math.pi / 2 - rim(t)) * v; q = np.array([math.sin(t) * math.cos(e), math.sin(e), math.cos(t) * math.cos(e)]); return ball + q * (size + o + .004 * smooth(.9, 1, v))
    T, V = np.linspace(-math.pi, math.pi, 49), np.linspace(0, 1, 15) ** .9
    net = np.array([[at(t, v) for t in T] for v in V]); n = facing(net, ball); n[0] = [0, 1, 0]; n[:, -1] = n[:, 0]; c.net(net, n, uv_net(SHELL, *net.shape[:2]), w(net))
    lip = np.array([[at(t, 1) + o for t in T for o in [q * (ball - at(t, 1)) / np.linalg.norm(ball - at(t, 1)) + [0, -y, 0]]] for q, y in ((0, 0), (.001, .003), (.006, .003), (.009, -.004), (.012, -.02))])
    ln = facing(lip, ball); ln[:] = np.where((np.arange(5) > 1)[:, None, None], [0., -1, 0], ln); uv = uv_net((SHELL[0], SHELL[3] - .012, SHELL[2], SHELL[3] - .002), 5, 49); c.net(lip, ln, uv, w(lip))
    fine = np.array([[at(t, v) for t in np.linspace(-math.pi, math.pi, 97)] for v in np.linspace(0, 1, 41)]); fn = facing(fine, ball); fw = w(fine)
    def place(r, u0, u1, v0, v1): a, b = (r[2] - r[0]) / (u1 - u0), (r[3] - r[1]) / (v1 - v0); return (r[0] - u0 * a, r[1] - v0 * b, r[0] - u0 * a + a, r[1] - v0 * b + b)
    # Rails on the sides, a mount in front, and a battery behind.
    for s in (1, -1):
        m = .5 + s * .235; pocket(c, fine, fn, fw, place(RAIL, m - .105, m + .105, .80, .94), m - .105, m + .105, .80, .94, .007, (9, 2), 0)
    pocket(c, fine, fn, fw, place(MOUNT, .462, .538, .62, .93), .462, .538, .62, .93, .009, (4, 5), .25); pocket(c, fine + fn * .008, fn, fw, place(BUCKLE, .475, .525, .74, .88), .475, .525, .74, .88, .008, (3, 3), 0)
    line = lambda what, r, pts, **k: sheet.draw(what, r, pts, **k)
    line("ink", SHELL, [(0, .955), (1, .955)], wide=.003); line("ink", SHELL, [(0, .885), (1, .885)], wide=.0014, strength=.8)
    # Panels of cloth on top.
    for s in (1, -1):
        q = lambda p: [(.5 + s * x, y) for x, y in p]
        line("ink", SHELL, q([(.06, .30), (.06, .60), (.10, .70), (.17, .70), (.20, .60), (.20, .36), (.14, .28), (.06, .30)]), wide=.0017); line("ink", SHELL, q([(.27, .30), (.27, .74), (.40, .80), (.43, .62), (.43, .34), (.34, .27), (.27, .30)]), wide=.0017)
        for x, y in ((.235, .5), (.05, .78), (.46, .8)): line("ink", SHELL, [(.5 + s * x + .005 * math.sin(a), y + .012 * math.cos(a)) for a in np.linspace(0, math.tau, 12)], fill=True)
    line("detail", SHELL, [(.5 + .235 + (x - .5) * .5, y) for x, y in spark(.5, .62, .0, 1)], fill=True, strength=0)
    line("ink", RAIL, [(.01, .05), (.99, .05), (.99, .95), (.01, .95), (.01, .05)], wide=.0026); line("ink", RAIL, [(.04, .5), (.96, .5)], wide=.002)
    for x in np.linspace(.12, .88, 7): line("ink", RAIL, [(x, .5), (x, .95)], wide=.0018)
    line("ink", MOUNT, [(.03, .02), (.97, .02), (.97, .98), (.03, .98), (.03, .02)], wide=.0026); line("ink", MOUNT, [(.2, .1), (.8, .1), (.8, .32), (.2, .32), (.2, .1)], wide=.0018)
    return c.done()

if __name__ == "__main__":
    src, out = sys.argv[1:3]; sheet = Sheet(1024)
    for name, body in (("vest", vest(src, sheet)), ("knee", knees(src, sheet)), ("helmet", helmet(sheet))): glb(f"{out}/gear-{name}.glb", [body])
    save_mask(f"{out}/gear.png", sheet.ink, sheet.shade, sheet.detail)
