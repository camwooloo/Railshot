"""The plain weapons: machined houses, moulded handles and real openings, each with an outline of its own. Every one is drawn in the
measures of its weapon in guns.rs, so nothing is stretched, and the finishes give the colours."""
from kit import *
import kit
PAINTS = paints("#4c5562", "#b59c78", "#828a95", "#23272e", "#35c8b4", "#5ff0dc", "#1b1e23", dict(main="satin", second="poly", metal="steel", dark="poly", accent="satin", leather="grip"), coat=())

# ---- what they share ----
def cham(z0, z1, w=.28, slot="main", h=None):
    """A wall to an edge that a machine broke: a slant, and no fold where it ends."""
    h = h or w * .8; return [(0, z0, slot), (0, z1 - h, slot), (w * .06, z1 - h * .9, slot), (w * .92, z1 - h * .06, slot), (w, z1, slot)]
def slab(s, o, z0, z1, w=.28, slot="main", cuts=(), deep=.4, floor="dark", holes=(), name=None, back=None):
    """A plate with pockets milled into it, and holes that go through."""
    s.plate(o, cham(z0, z1, w, slot), holes=[*cuts, *holes], region=name, back=back)
    for c in cuts:
        g = c if isinstance(c, G.base.BaseGeometry) else G.Polygon(line(c)).buffer(0); s.plate(g.buffer(.02), [(0, max(0, z1 - deep - .25), slot), (0, z1 - deep, floor)])
def sect(low, high, half, top, foot):
    """Half of a slice, from the top over the side to the foot: flat sides with slanted or round shoulders. Below 0 they are round."""
    p = [(high, 0.0)]
    room = (high - low - max(0, top) - max(0, foot)) * .4
    def corner(y, z, r, up):
        if r < 0:
            r = -r
            for a in np.linspace(0, math.pi / 2, 6): p.append((y - r + r * math.cos(a), z - r + r * math.sin(a)) if up else (y + r - r * math.sin(a), z - r + r * math.cos(a)))
        else:
            e = max(.004, min(.07, r * .3 + .01, room))
            p.extend([(y, z - r - e), (y - e * .4, z - r + e * .5), (y - r + e * .5, z - e * .4), (y - r - e, z)] if up else [(y + r + e, z), (y + r - e * .5, z - e * .4), (y + e * .4, z - r + e * .5), (y, z - r - e)])
    corner(high, half, top, True); corner(low, half, foot, False); return np.array(p + [(low, 0.0)])
def hull(s, rows, slot="main", ends=.14):
    """A body along x. Each row is (x, low, high, half, top, foot) and may name its colour from there on. Its ends are broken by a small slant."""
    a, z = rows[0], rows[-1]; tight = lambda r, x: (x, r[1] + ends, r[2] - ends, max(.05, r[3] - ends), *r[4:])
    rows = [tight(a, a[0]), (a[0] + ends, *a[1:]), *rows[1:-1], (z[0] - ends, *z[1:]), tight(z, z[0])]
    P = [np.column_stack([np.full(len(q), r[0]), q]) for r in rows for q in [sect(*r[1:6])]]
    cap = lambda q: np.tile([[q[0][0], q[:, 1].mean(), 0.0]], (len(q), 1)); c = [r[6] if len(r) > 6 else slot for r in rows]
    s.grid([cap(P[0]), *P, cap(P[-1])], [c[0], *c])
def rod(s, prof, y, slot="metal", n=32, z=0.0, half=True): s.lathe(prof, (0, y, z), "x", n, half and z == 0, slot=slot)
def moved(s, make, dx=0.0, dy=0.0, dz=0.0, k=1.0):
    """What `make` adds, in another place and size."""
    i, j = len(s.v), len(s.regions); make(); s.v[i:] = [q * k + np.array([dx, dy, dz]) * (1 if dz == 0 else 1) for q in s.v[i:]]
    from shapely.affinity import affine_transform
    s.regions[j:] = [(n, affine_transform(g, [k, 0, 0, k, dx, dy])) for n, g in s.regions[j:]]
def leaning(x0, step, n, wide, y0, y1, lean=.5, r=.25): return [[(x0 + i * step, y0, r), (x0 + i * step + wide, y0, r), (x0 + i * step + wide + lean, y1, r), (x0 + i * step + lean, y1, r)] for i in range(n)]
def pill(x0, x1, y, r): return [(x0, y - r, r), (x1, y - r, r), (x1, y + r, r), (x0, y + r, r)]

def grip(s, top, long, lean, wide, panel=True):
    """The handle: hollows for the fingers, a tail over the thumb, a swelling for the palm, and a rough inlay that lies in the sides."""
    w = wide * .5; rows = []; n = 56
    front = lambda t: 2.15 - .5 * min(1, t * 2.2) + .24 * math.cos((t - .06) * math.tau * 3.3) * min(1, t * 6) * math.sqrt(1 - t) + 6.3 * max(0, t - .86) ** 2
    back = lambda t: -2.7 - .9 * max(0, 1 - t * 6) + .55 * math.exp(-((t - .16) / .12) ** 2) - .25 * math.exp(-((t - .55) / .25) ** 2)
    side = lambda t: w * (.92 + .14 * math.exp(-((t - .5) / .28) ** 2) - .10 * math.exp(-((t - .15) / .1) ** 2))
    p = lambda v, k: math.copysign(abs(v) ** k, v)
    for t in np.linspace(0, 1, n):
        y = top - t * (top + long); f, b = front(t), back(t); m, h = (f + b) / 2, (f - b) / 2; r = []
        for a in np.linspace(0, math.pi, 33):
            c, q = math.cos(a), math.sin(a); u = max(abs(c) / .80, abs(t - .55) / .385) if panel else 2; sink = .07 * (1 if .90 < u < 1.0 else 0) - .05 * (1 if u < .9 else 0)
            r.append((m + p(c, .72) * h - lean * t, y, 0 if q < 1e-6 else p(q, .62) * side(t) - sink * q))
        rows.append(r)
    # The rough part lies in a smooth frame, which shows at the front, behind and above.
    g = np.array(rows); r, c = g.shape[:2]; i = np.arange(r * c).reshape(r, c); a, b, d, e = i[:-1, :-1], i[:-1, 1:], i[1:, 1:], i[1:, :-1]; f = np.stack([np.stack([a, b, d], -1), np.stack([a, d, e], -1)], 2).reshape(-1, 3)
    A = (np.arange(c - 1) + .5) * math.pi / (c - 1); T = (np.arange(r - 1) + .5) / (r - 1); inside = np.maximum(np.abs(np.cos(A))[None] / .80, np.abs(T - .55)[:, None] / .385) < .95
    s.add(g.reshape(-1, 3), f, np.repeat(np.where(inside & panel, SLOTS.index("leather"), SLOTS.index("dark")).ravel(), 2))
    x = lambda t, k: (front(t) if k > 0 else back(t)) - lean * t
    # A frame of smooth polymer around the rough part, as it comes out of a mould.
    s.now = "body"; y = -long; hull(s, [(x(1, -1) - .2, y - .7, y + .12, w * .75, .2, .25), (x(1, -1) + .5, y - .85, y + .18, w + .1, .15, .3), (x(1, 1) - .5, y - .75, y + .18, w + .1, .15, .3), (x(1, 1) + .25, y - .6, y + .12, w * .7, .2, .25)], "dark")
    s.screw(-lean * .12 - 1.1, top - 1.3, side(.14) * .93, .36)
def trigger(s, top, blade="metal", bow="metal"):
    """The guard in one bent piece, and the trigger with its grooves."""
    hole = [(1.9, top - .45, .3), (2.2, .1, .6), (2.9, -.85, .7), (6.0, -.72, 1.0), (7.7, 1.0, .8), (7.9, top - .45, .4)]
    s.plate([(1.2, top + .3), (1.5, -.3, .5), (2.6, -1.35, .9), (6.2, -1.2, 1.3), (8.3, .9, 1.0), (8.6, top + .3)], rnd(0, .64, .2, bow, 4), holes=[hole])
    s.plate([(4.7, top, .1), (3.5, top, .1), (3.55, 1.9, 1.2), (4.2, .35, .5), (4.75, -.35, .2), (5.05, -.2, .15), (4.45, 1.3, 1.6), (4.5, 2.4, .6)], rnd(0, .42, .16, blade, 4))
    for i in range(5): y = .5 + i * .3; s.tube([(4.56 - (y - .3) * .12, y, -.05), (4.56 - (y - .3) * .12, y, .3)], .06, blade, 5)
def rail(s, x0, x1, y, slot="dark", step=1.0):
    """A rail with teeth, each with its slanted shoulders."""
    hull(s, [(x0, y - .1, y + .42, .78, .04, .04), (x1, y - .1, y + .42, .78, .04, .04)], slot, .05); n = int((x1 - x0) / step)
    for i in range(n): x = x0 + (i + .5) * (x1 - x0) / n; hull(s, [(x - .29, y + .36, y + .9, 1.06, .24, .22), (x + .29, y + .36, y + .9, 1.06, .24, .22)], slot, .05)
def brake(s, x0, x1, y, r, trim="accent", slot="metal", ports=3):
    """The end of a barrel, with slots that are open to the bore."""
    l = x1 - x0; a = x0 + l * .34; b = x1 - l * .1; bore = r * .42
    rod(s, [(r * .7, x0), (r * .94, x0 + .06), (r, x0 + .2), (r, a - l * .16), (r * .96, a - l * .15, trim), (r * .96, a - l * .09, trim), (r, a - l * .08), (r, a - .1), (r * .92, a), (bore, a + .05)], y, slot, 36)
    w = (b - a) / ports
    for i in range(ports): c = a + w * (i + .62); rod(s, [(bore, c - w * .26), (r * .9, c - w * .26), (r, c - w * .18), (r, c + w * .18), (r * .9, c + w * .26), (bore, c + w * .26)], y, slot, 36)
    rod(s, [(bore * .9, a), (bore * .9, x1 - .4)], y, "dark", 20); rod(s, [(r, b + .1), (r, x1 - .25), (r * .86, x1), (bore * 1.5, x1), (bore, x1 - .25, "dark"), (bore * .9, x1 - 1.5, "dark"), (0, x1 - 1.5, "dark")], y, slot, 36)
    for o in (1, -1): hull(s, [(a - .2, y + o * r * .8 - r * .2, y + o * r * .8 + r * .2, r * .34, .05, .05), (b + .3, y + o * r * .8 - r * .2, y + o * r * .8 + r * .2, r * .34, .05, .05)], slot, .03)
    for i in range(7): t = math.pi * (i + .5) / 7; u = np.array([0, math.cos(t), math.sin(t)]); s.tube([np.array([x0 + .35, y, 0]) + u * r, np.array([x0 + l * .15, y, 0]) + u * r], .07, slot, 5)
def barrel(s, x0, x1, y, r, slot="metal", flutes=9):
    """Hollows run along it between two smooth rings."""
    if not flutes: return rod(s, [(0, x0), (r, x0), (r, x1), (0, x1)], y, slot, 36)
    rod(s, [(0, x0), (r, x0), (r, x0 + 1.2)], y, slot, 36); rod(s, [(r, x1 - 1.4), (r, x1), (0, x1)], y, slot, 36)
    q = []; m = flutes * 8
    for x, k in ((x0 + 1.2, 0), (x0 + 2.2, 1), (x1 - 2.4, 1), (x1 - 1.4, 0)): q.append([(x, y + math.cos(a) * (r - k * r * .2 * max(0, math.cos(a * flutes)) ** .6), math.sin(a) * (r - k * r * .2 * max(0, math.cos(a * flutes)) ** .6)) for a in np.linspace(0, math.pi, m // 2 + 1)])
    s.grid(np.array(q), slot)
def port(s, x0, x1, y0, y1, out, slot="metal"):
    """Where the cases come out: a frame, the bolt with its grooves, and the door that hangs open below. Gives the hole for the plates."""
    o = [(x0, y0, .25), (x1, y0, .25), (x1 + .3, (y0 + y1) / 2, .3), (x1 - .1, y1, .3), (x0, y1, .25)]; g = G.Polygon(line(o)); l, h = x1 - x0, y1 - y0
    s.plate(g.buffer(.26), rnd(out - .7, out + .1, .09, slot, 3), holes=[g]); s.plate(g.buffer(.1), [(0, 0, "dark"), (0, out - 1.05, "dark")]); old, s.now = s.now, "action"
    s.plate([(x0 + .1, y0 + .12, .15), (x1 - .15, y0 + .12, .15), (x1 - .15, y1 - .12, .25), (x0 + .1, y1 - .12, .15)], rnd(out - 1.2, out - .28, .16, slot, 4), holes=[pill(x1 - l * .28, x1 - l * .16, (y0 + y1) / 2, h * .13)])
    for i in range(5): x = x0 + l * (.12 + i * .075); s.plate([(x, y0 + .3), (x + l * .035, y0 + .3), (x + l * .035, y1 - .3), (x, y1 - .3)], rnd(out - .32, out - .17, .05, "dark", 2))
    s.now = old
    s.plate([(x0 + .2, y0 - h * .62, .25), (x1 - .2, y0 - h * .62, .25), (x1, y0 - .28, .1), (x0, y0 - .28, .1)], rnd(out - .1, out + .14, .07, slot, 3, more=[(.18, 0, slot), (.22, -.05, slot)])); s.tube([(x0, y0 - .24, out + .08), (x1, y0 - .24, out + .08)], .11, slot, 8); return o
def knob(s, x, y, out, slot="accent"):
    old, s.now = s.now, "action"; s.lathe([(.5, out - .4), (.5, out + .1), (.32, out + .2), (.32, out + .6), (.5, out + .75), (.56, out + 1.0), (.5, out + 1.5), (.36, out + 1.62), (.24, out + 1.55), (0, out + 1.55)], (x, y, 0), n=20, slot=slot)
    for i in range(10): a = math.tau * i / 10; s.tube([(x + .53 * math.cos(a), y + .53 * math.sin(a), out + .85), (x + .5 * math.cos(a), y + .5 * math.sin(a), out + 1.42)], .05, slot, 4)
    s.now = old
def levers(s, out, x=7.0):
    """What the thumb and the first finger reach: a lever on its pin, and the button for the magazine."""
    s.lathe([(.52, out - .1), (.52, out + .12), (.44, out + .2), (.2, out + .2), (.16, out + .12, "dark"), (0, out + .12, "dark")], (1.0, 5.4, 0), n=22, slot="metal"); s.plate([(-1.3, 5.0, .22), (.7, 5.05, .1), (.7, 5.75, .1), (-1.1, 5.55, .25)], rnd(out - .1, out + .3, .1, "metal", 3)); s.ball((1.9, 5.9, out), .1, "accent", 10)
    s.plate([(x - .2, 4.5, .3), (x + 1.3, 4.5, .3), (x + 1.3, 6.0, .3), (x - .2, 6.0, .3)], rim(out - .2, out + .14, .07, .05, .1, "metal", "dark", 0, 1)); s.plate([(x + .1, 4.8, .2), (x + 1.0, 4.8, .2), (x + 1.0, 5.7, .2), (x + .1, 5.7, .2)], rnd(out - .1, out + .2, .1, "metal", 3))
    for i in range(4): s.tube([(x + .25, 4.98 + i * .18, out + .2), (x + .85, 4.98 + i * .18, out + .2)], .045, "metal", 5)
def magazine(s, path, deep, wide, slot="main", foot="dark", window=True, top=3.6):
    """A bent box of pressed metal: ribs along it, windows with what is left inside, and a foot that can be gripped."""
    old, s.now = s.now, "magazine"; q = line([path[0], *[(*p, "s") for p in path[1:-1]], path[-1]], closed=False, fine=.05); d = np.gradient(q, axis=0); d /= np.linalg.norm(d, axis=1)[:, None]; n = np.column_stack([-d[:, 1], d[:, 0]])
    side = lambda a, b, i=0, j=None: [tuple(p) for p in np.concatenate([(q + n * deep * a)[i:j], (q + n * deep * b)[i:j][::-1]])]
    g = G.Polygon(side(-.5, .5)).buffer(0); m = len(q); at = lambda t: int(t * (m - 1)); wins = []
    if window: wins = [G.Polygon(side(-.13, .13, at(t), at(t + .13) + 1)).buffer(.0).buffer(-.08).buffer(.08) for t in (.36, .54, .72)]
    s.plate(g.buffer(-.15, join_style="mitre").buffer(.15), rnd(0, wide / 2, .34, slot, 4), holes=wins, region="magazine")
    for a, b in ((-.40, -.24), (.24, .40)): s.plate(G.Polygon(side(a, b, at(.3), at(.97))).buffer(-.1).buffer(.1), rnd(wide / 2 - .15, wide / 2 + .13, .11, slot, 3))
    for a in (.2, -.2): s.plate(G.Polygon(side(a - .012, a + .012, at(.3), at(.95))), [(0, wide / 2 - .1, "dark"), (0, wide / 2 + .012, "dark")])
    for w in wins:
        s.plate(w.buffer(.04), [(0, 0, "dark"), (0, wide / 2 - .42, "dark")]); s.plate(w.buffer(.13), rnd(wide / 2 - .2, wide / 2 + .07, .05, slot, 2), holes=[w])
    if window:
        for i in range(int(np.linalg.norm(np.diff(q, axis=0), axis=1).sum() * .36 / .62)):
            k = at(.35 + i * .62 / max(1e-6, np.linalg.norm(np.diff(q, axis=0), axis=1).sum())); a = q[k] + n[k] * deep * .3; b = q[k] - n[k] * deep * .3; s.tube([(*a, wide / 2 - .45), (*(a * .3 + b * .7), wide / 2 - .45), (*b, wide / 2 - .45)], [.26, .26, .12], "accent" if i == 0 else "metal", 9)
    e, v, u = q[-1], d[-1], n[-1]; f = [tuple(e + u * deep * a + v * b) for a, b in ((-.56, -.45), (.56, -.45), (.60, .55), (.48, 1.0), (-.5, 1.0), (-.64, .5))]
    s.plate([(*p, .18) for p in f], rnd(0, wide / 2 + .26, .2, foot, 4)); c = e + v * .25; s.plate([tuple(c + u * deep * a + v * b) for a, b in ((-.3, -.13), (.3, -.13), (.3, .13), (-.3, .13))], rnd(0, wide / 2 + .32, .05, "accent", 2))
    s.now = old
def well(s, x0, x1, low, high, half, slot="second"):
    """The mouth that the magazine goes into, flared, with ribs for the hand."""
    hull(s, [(x0 - .5, low + .35, high - .2, half - .22, .2, .2), (x0 + .1, low, high, half, .2, .25), (x1, low - .3, high, half, .2, .25), (x1 + .6, low, high - .2, half - .22, .2, .2)], slot)
    s.regions.append(("well", G.box(x0 - .5, low - .3, x1 + .6, high))); n = int((x1 - x0) / .95)
    for i in range(n): x = x0 + .55 + i * .95; s.plate([(x, low + .7, .1), (x + .42, low + .7, .1), (x + .72, high - .6, .1), (x + .3, high - .6, .1)], rnd(half - .1, half + .12, .09, slot, 3))
def irons(s, back, front, foot, y):
    """Sights that fold up: a ring behind and a blade between two ears in front."""
    for x, l in ((back, 1.3), (front, 1.1)): hull(s, [(x - l, foot - .25, foot + .42, .95, .12, .1), (x + l, foot - .25, foot + .42, .95, .12, .1)], "metal", .06); s.screw(x + l * .55, foot + .08, .9, .18)
    w = .95; s.plate([(back - .32, foot), (back + .32, foot), (back + .32, y + .75, .1), (back + .1, y + .95, .1), (back - .1, y + .95, .1), (back - .32, y + .75, .1)], rnd(.56, w, .1, "metal", 3), back=0)
    for a, b in ((foot + .2, y - .5), (y + .5, y + .95)): hull(s, [(back - .3, a, b, .7, .05, .05), (back + .3, a, b, .7, .05, .05)], "metal", .04)
    s.plate([(front - .5, foot), (front + .5, foot), (front + .35, y + .7, .15), (front - .25, y + .8, .15)], rnd(.55, .9, .09, "metal", 3), back=0); s.plate([(front - .8, foot), (front + .5, foot), (front + .22, y + .04, .05), (front - .16, y + .04, .05)], rnd(0, .15, .05, "dark", 2)); s.ball((front - .2, y - .07, 0), .09, "glow", 10)
def dot(s, x, foot, y, slot="main"):
    """A sight with a window: a strong hood over a lens frame, knobs, and a clamp on the rail."""
    hull(s, [(x - 3.3, foot - .5, foot + .4, 1.2, .15, .25), (x + 3.1, foot - .5, foot + .4, 1.2, .15, .25)], "metal")
    for d in (-2.1, 1.9): s.lathe([(.5, 1.0), (.5, 1.55), (.42, 1.65), (.22, 1.65), (.22, 1.5, "dark"), (0, 1.5, "dark")], (x + d, foot - .08, 0), n=6, slot="metal")
    hull(s, [(x - 3.5, foot + .3, foot + 1.0, 1.15, .25, .1), (x - 2.9, foot + .3, foot + 1.28, 1.45, .32, .1), (x + 2.6, foot + .3, foot + 1.05, 1.5, .25, .1), (x + 3.2, foot + .3, foot + .9, 1.3, .25, .1)], "dark")
    low, high = foot + .9, y * 2 - foot - .95
    s.plate([(x - .1, low, .1), (x + 2.9, low, .1), (x + 2.5, high - .3, .7), (x + .5, high - .3, .7)], rnd(1.38, 1.82, .14, slot, 4), holes=[[(x + .75, y - .7, .25), (x + 2.0, y - .7, .25), (x + 1.85, y + .6, .25), (x + .95, y + .6, .25)]])
    hull(s, [(x + .5, high - .42, high, 1.66, .4, .05), (x + 2.5, high - .42, high, 1.66, .4, .05)], slot, .08)
    for i in range(4): hull(s, [(x + .72 + i * .44, high - .05, high + .1, 1.0, .04, .04), (x + .94 + i * .44, high - .05, high + .1, 1.0, .04, .04)], slot, .03)
    for d, r, z in ((-1.7, .55, 1.3),): s.lathe([(r * 1.15, z), (r * 1.15, z + .12), (r, z + .18), (r, z + .55), (r * .86, z + .66), (r * .34, z + .66), (r * .3, z + .55, "dark"), (0, z + .55, "dark")], (x + d, foot + .78, 0), n=26, slot="metal"); [s.tube([(x + d + r * math.cos(a), foot + .78 + r * math.sin(a), z + .2), (x + d + r * math.cos(a), foot + .78 + r * math.sin(a), z + .5)], .05, "metal", 4) for a in np.linspace(0, math.tau, 14, endpoint=False)]
    s.plate(pill(x + .4, x + 1.9, foot + .68, .12), rnd(1.2, 1.56, .05, "accent", 2)); s.ball((x + 2.4, y, 0), .07, "glow", 10)
def scope(s, x0, x1, foot, y, r, slot="dark", clamp="metal"):
    """A scope in two clamps: a bell with a deep lens, turrets with clicks, and the ring for its zoom."""
    l = x1 - x0; t = r * .62; X = lambda k: x0 + l * k
    rod(s, [(0, x0 + .8), (r * .68, x0 + .9), (r * .7, x0 + .1), (r * .8, x0), (r * .9, x0 + .15), (r * .94, x0 + .4), (r * .94, X(.055)), (r * .9, X(.06)), (r * .9, X(.15)), (r * .84, X(.165)), (r * .84, X(.222)), (t * 1.06, X(.25)), (t, X(.26)), (t, X(.63)), (t * 1.08, X(.655)), (r * .95, X(.775)), (r, X(.8)), (r, X(.9), "accent"), (r * 1.03, X(.905), "accent"), (r * 1.03, X(.925), "accent"), (r, X(.93)), (r, x1 - .35), (r * .95, x1), (r * .84, x1), (r * .8, x1 - 1.9), (r * .55, x1 - 1.5, "glow"), (.0, x1 - 1.35, "glow")], y, slot, 48)
    for i in range(3): rod(s, [(r * .93, x0 + .5 + i * .36), (r * .99, x0 + .56 + i * .36), (r * .99, x0 + .7 + i * .36), (r * .93, x0 + .76 + i * .36)], y, slot, 48)
    rod(s, [(r * .84, X(.17)), (r * .95, X(.172)), (r * .95, X(.215)), (r * .84, X(.217))], y, "metal", 48)
    for i in range(16): a = math.pi * (i + .5) / 16; u = np.array([0, math.cos(a), math.sin(a)]) * r * .95; s.tube([np.array([X(.176), y, 0]) + u, np.array([X(.211), y, 0]) + u], .065, "metal", 4)
    m = X(.44); rod(s, [(t, m - t * 1.5), (t * 1.22, m - t * 1.2), (t * 1.22, m + t * 1.2), (t, m + t * 1.5)], y, slot, 40)
    for axis, h, hf in (("y", 1.0, True), ("z", .75, False)):
        p = [(t * .95, t * .8), (t * .95, t * 1.34, "metal"), (t * .86, t * 1.4, "metal"), (t * .72, t * 1.4, slot), (t * .72, t * 1.5), (t * .85, t * 1.5), (t * .87, t * 1.56), (t * .87, t * (1.42 + h)), (t * .76, t * (1.5 + h)), (t * .3, t * (1.5 + h)), (t * .26, t * (1.45 + h), "dark"), (0, t * (1.45 + h), "dark")]
        s.lathe(p, (m, y, 0), axis, 32, hf, slot=slot)
        for i in range(18):
            a = math.pi * (i + .5) / 18 * (1 if hf else 2); c, q = t * .87 * math.cos(a), t * .87 * math.sin(a); f = (lambda h: (m + q, y + h, c)) if False else ((lambda h: (m + c, y + h, q)) if hf else (lambda h: (m + c, y + q, h))); s.tube([f(t * 1.62), f(t * (1.38 + h))], .055, slot, 4)
    for x in (X(.315), X(.575)):
        o = t + .36; rod(s, [(t * .98, x - .95), (o - .1, x - .95), (o, x - .85), (o, x + .85), (o - .1, x + .95), (t * .98, x + .95)], y, clamp, 44)
        hull(s, [(x - .84, foot, y - t * .75, .85, .05, .05), (x + .84, foot, y - t * .75, .85, .05, .05)], clamp, .08); hull(s, [(x - .95, foot - .45, foot + .45, 1.2, .2, .2), (x + .95, foot - .45, foot + .45, 1.2, .2, .2)], clamp, .08)
        s.plate([(x - .85, y - .32, .08), (x + .85, y - .32, .08), (x + .85, y + .32, .08), (x - .85, y + .32, .08)], rnd(o - .3, o + .42, .1, clamp, 3)); s.lathe([(.46, 1.1), (.46, 1.65), (.38, 1.75), (.2, 1.75), (.2, 1.6, "dark"), (0, 1.6, "dark")], (x, foot - .03, 0), n=6, slot=clamp)
        for d in (-.45, .45): s.lathe([(.2, y - .0), (.2, y + .46), (.14, y + .52), (0, y + .52)], (x + d, 0, o + .12), "y", 10, slot="metal")
def pad(s, x, low, high, half):
    """Rubber at the end of a stock, with its grooves."""
    hull(s, [(x - 2.1, low + .5, high - .5, half - .45, -.6, -.6), (x - 1.6, low + .1, high - .1, half - .02, -.8, -.8), (x - .5, low - .05, high + .05, half, -.8, -.8), (x, low + .1, high - .1, half - .2, -.6, -.6)], "dark", .2)
    for i in range(int((high - low - 1.6) / .8)): y = low + 1.1 + i * .8; hull(s, [(x - 2.22, y, y + .4, half * .62, .1, .1), (x - 1.5, y, y + .4, half * .9, .1, .1)], "dark", .07)
def cheek(s, x0, x1, y, h, half, slot="second"):
    hull(s, [(x0, y - .1, y + h * .55, half * .6, -.3, .1), (x0 + .8, y - .1, y + h * .9, half * .95, -.7, .1), (x0 + (x1 - x0) * .65, y - .1, y + h, half, -.8, .1), (x1 - .9, y - .1, y + h * .95, half, -.75, .1), (x1, y - .1, y + h * .5, half * .65, -.3, .1)], slot)
def loop(s, x, y): s.ring((x, y - .5, 0), .62, .15, "metal", None, 26, 7)
def neck(s, x0, x1, y, r):
    rod(s, [(0, x0), (r, x0), (r, x1 - 2.8), (r + .32, x1 - 2.7), (r + .32, x1 - 1.3), (r + .08, x1 - 1.2), (r + .08, x1), (0, x1)], y, "metal", 36)
    for i in range(5): a = x1 - 2.5 + i * .24; rod(s, [(r + .32, a - .02), (r + .24, a + .04, "dark"), (r + .24, a + .1, "dark"), (r + .32, a + .16)], y, "metal", 36)
def rings(s, x0, x1, y, r, step=1.3): [rod(s, [(r - .15, x), (r, x + .06), (r, x + .5), (r - .15, x + .56)], y, "dark", 32) for x in np.arange(x0, x1, step)]
def fore(s, x0, x1, y, low, high, half, holes=(), slot="main", belly="second", ribs=True, nose=3.4, cuts=()):
    """A cage around the barrel with real openings: a top with slanted shoulders, two sides, and a belly for the left hand."""
    rod(s, [(0, x0), (1.3, x0), (1.3, x1 - .5), (1.05, x1), (0, x1)], y, "metal", 32); rings(s, x0 + .8, x1 - 1, y, 1.46)
    o = [(x0, low + 1.3, .2), (x1 - nose, low + 1.3, .7), (x1 - .5, low + 2.5, .6), (x1, high - .75, .4), (x1 - .8, high - .35, .2), (x0, high - .35, .2)]
    slab(s, o, half - .55, half, .3, slot, cuts=cuts, holes=holes, name="fore", back=.0)
    hull(s, [(x0, high - 1.0, high + .05, half - .02, .62, .05), (x1 - 1.4, high - 1.0, high + .05, half - .02, .62, .05), (x1 - .1, high - .9, high - .15, half - .35, .5, .05)], slot)
    hull(s, [(x0 + .1, low + .45, low + 1.6, half - .4, .05, .5), (x0 + .9, low, low + 1.6, half + .05, .05, .7), (x1 - nose - 2.4, low, low + 1.6, half + .05, .05, .7), (x1 - nose + .2, low + .6, low + 1.6, half, .05, .55), (x1 - nose * .35, low + 1.4, low + 2.1, half - .35, .05, .3)], belly)
    if ribs:
        for x in np.arange(x0 + 2.2, x1 - nose - 2.6, .95): hull(s, [(x, low - .1, low + 1.05, half + .14, .05, .72), (x + .5, low - .1, low + 1.05, half + .14, .05, .72)], belly, .08)
    for x, yy in ((x0 + .7, high - .85), (x1 - 1.9, high - .95), (x1 - nose - .1, low + 2.0)): s.screw(x, yy, half, .28)
def gas(s, x, y, r, top, slot="metal"):
    """The block on the barrel, and its tube back into the cage."""
    hull(s, [(x, y - r - .35, top - .25, r + .05, .3, .5), (x + .35, y - r - .5, top, r + .25, .35, .6), (x + 2.9, y - r - .5, top, r + .25, .35, .6), (x + 3.4, y - r - .3, top - .7, r + .05, .3, .5)], slot)
    for d in (1.0, 2.3): s.screw(x + d, y - r * .2, r + .25, .2)
    slab(s, pill(x + .9, x + 2.4, y + r * .9, .18), r + .1, r + .32, .06, "accent")
def signs(p, x, y, n, h=.34, to=(0,)): p.signs(x, y, n, h); p.put(*to)
def trace(sculpt, words=(), edges=("upper", "lower", "fore", "stock", "frame", "slide"), d=.42, fine=.05):
    """Fine lines along the edges, and what the maker stamped on it."""
    p = Pen(sculpt, 4); over = ops.unary_union([g for n, g in sculpt.regions if n in ("badge", "well")]).buffer(.1)
    for n in p.regions: p.regions[n] = p.regions[n] if n in ("badge", "well") else p.regions[n].difference(over)
    for n in dict.fromkeys(edges):
        if n in p.regions: p.on(n, .0); p.edge(d, fine); p.put(1)
    for n, x, y, k, h in words:
        if n in p.regions: p.on(n, .1); p.signs(x, y, k, h); p.put(0)
    return p.done()

def houses(s, x0, x1, wx, slot="main", port_at=(3.0, 8.9, 7.65, 9.35), top=10.4, cuts=(), skinny=1.5, tail=1.2):
    """What the long ones share: a lower half that grows into the well, and an upper half with slanted shoulders."""
    w0, w1 = wx
    slab(s, [(x0 + .8, 7.1), (x0 + .5, 5.5, .6), (x0 + 3.2, 4.3, 1.0), (1.6, 3.9, .5), (w0 - .7, 3.9, .3), (w0, 2.2, .4), (w1 + .3, 1.8, .4), (w1 + 1.0, 4.5, .7), (x1, 5.4, .4), (x1, 7.1)], 0, skinny, .26, "metal", cuts=[[(-5.0, 5.4, .3), (-2.6, 4.9, .3), (-2.4, 6.1, .2), (-5.0, 6.1, .2)]], deep=.22, floor="metal", name="lower")
    hull(s, [(x0 - .2, 7.2, top - .6, 1.0, .5, .1), (x0 + .3, 6.9, top, 1.45, .6, .1), (x1 - .5, 6.9, top, 1.45, .6, .1), (x1 + .1, 7.1, top - .2, 1.3, .5, .1)], "dark")
    p = port(s, *port_at, 1.78)
    slab(s, [(x0 + .2, 6.85, .3), (x1, 6.85, .2), (x1, top - .9, .3), (x1 - 1.0, top - .15, .3), (x0 + 2.2, top - .15, .7), (x0, top - 1.5, .7)], 1.0, 1.82, .34, slot, cuts=cuts, deep=.3, holes=[G.Polygon(line(p)).buffer(.26)], name="upper")
    s.plate([(port_at[1] + .55, port_at[2] + .2, .2), (port_at[1] + 1.9, port_at[2] + .6, .5), (port_at[1] + 1.5, port_at[3] + .05, .3), (port_at[1] + .45, port_at[3] + .05, .2)], slope(1.6, 1.8, .5, .42, slot, 4, -.4))
    levers(s, skinny); [s.screw(x, y, z, .3) for x, y, z in ((x0 + 2.0, 5.7, skinny), (x1 - .9, 6.1, skinny), (.2, top - .85, 1.82), (x1 - 1.5, top - .85, 1.82), (11.9, top - .85, 1.82))]

# ---- the weapons ----
def rifle():
    s = Sculpt(); grip(s, 4.4, 7.4, 3.2, 3.2); trigger(s, 4.1)
    houses(s, -8.6, 17.4, (9.3, 15.7), cuts=[*leaning(10.9, 1.5, 4, .75, 7.45, 8.15, .35, .12), pill(-5.9, -3.6, 9.25, .24)])
    slab(s, [(-7.6, 7.35, .3), (-1.6, 7.35, .2), (-2.4, 8.55, .2), (-7.9, 8.55, .5)], 1.6, 2.0, .14, "second", name="badge"); well(s, 9.4, 15.6, 1.4, 5.6, 1.72); knob(s, 8.6, 9.95, 1.0); rail(s, -7.0, 17.0, 10.35); dot(s, .6, 11.3, 14.4)
    opens = leaning(19.2, 4.6, 4, 3.2, 7.0, 8.7, .9, .4); fore(s, 17.3, 40.4, 7.9, 4.6, 10.45, 1.95, opens, cuts=[pill(19.4 + i * 4.6, 21.6 + i * 4.6, 9.45, .17) for i in range(4)]); rail(s, 18.2, 39.4, 10.45)
    hull(s, [(35.6, 11.1, 11.7, 1.0, .15, .1), (38.0, 11.1, 11.7, 1.0, .15, .1)], "metal"); s.plate([(36.5, 11.5), (37.3, 11.5), (37.25, 13.3, .2), (36.7, 13.3, .2)], rnd(.55, .92, .09, "metal", 3)); s.tube([(36.9, 11.6, 0), (36.9, 12.65, 0)], [.14, .08], "dark", 8)
    barrel(s, 40.0, 50.0, 7.9, .95); gas(s, 42.4, 7.9, .95, 10.3); rod(s, [(.42, 40), (.42, 42.6)], 9.5, "metal", 16); brake(s, 49.4, 56, 7.9, 1.42)
    neck(s, -24, -8.5, 8.5, 1.28)
    slab(s, [(-12.0, 10.1, .6), (-26.6, 10.1, .4), (-27, .2, .7), (-24.9, 0, .6), (-21, 3.6, "s"), (-15.6, 6.0, "s"), (-12, 6.6, .6)], 0, 1.5, .4, "main", holes=[[(-16, 6.8, .5), (-20.2, 4.9, 1.2), (-24.6, 2.2, .7), (-25, 6.8, .7)]], cuts=[pill(-24.4, -14.0, 7.85, .2)], deep=.25, name="stock"); cheek(s, -25.2, -13.4, 9.9, 1.8, 1.42)
    s.lathe([(.66, 1.3), (.66, 1.62), (.56, 1.72), (.3, 1.72), (.26, 1.6, "dark"), (0, 1.6, "dark")], (-15.6, 9.0, 0), n=24, slot="metal"); [s.screw(x, y, 1.5, .32) for x, y in ((-22.6, 9.0), (-25.9, 1.3), (-13.1, 9.2))]; pad(s, -26.9, 0, 10.4, 1.72); loop(s, -24.4, .3); loop(s, 37.6, 5.9)
    magazine(s, [(12.5, 3.0), (12.9, -3.2), (14.6, -9.0), (17.2, -13.4)], 5.0, 2.3); return s
def art_rifle(): return trace(rifle(), [("badge", -7.2, 7.8, 8, .4), ("lower", 2.6, 4.5, 7, .4), ("stock", -21.4, 8.7, 9, .36), ("fore", 20.0, 6.25, 10, .3)])

def carbine():
    s = Sculpt(); grip(s, 4.4, 7.2, 3.0, 3.1); trigger(s, 4.1)
    houses(s, -7.6, 16.0, (9.0, 14.0), cuts=[pill(-5.4, -.9, 9.3, .2), pill(10.6, 14.6, 7.55, .22)]); slab(s, [(-6.6, 7.35, .3), (1.6, 7.35, .2), (.8, 8.5, .2), (-6.9, 8.5, .4)], 1.6, 1.98, .14, "second", name="badge"); well(s, 9.0, 14.1, 1.5, 5.6, 1.66); knob(s, 8.2, 9.95, 1.0); rail(s, -6.0, 15.6, 10.35)
    six = [[(x, 7.15, .3), (x + 1.8, 6.9, .3), (x + 3.1, 7.9, .35), (x + 2.4, 9.05, .3), (x + .5, 9.15, .3), (x - .6, 8.0, .35)] for x in (17.8, 21.9, 26.0, 30.1)]; fore(s, 16.2, 36.4, 8.1, 5.1, 10.4, 1.78, six, ribs=False)
    for i in range(4): slab(s, pill(18.0 + i * 3.1, 20.0 + i * 3.1, 5.75, .26), 1.6, 1.95, .1, "dark")
    rail(s, 16.6, 35.4, 10.4); barrel(s, 35.6, 43.2, 8.1, .9, flutes=0); gas(s, 37.0, 8.1, .85, 10.2); brake(s, 42.4, 47.8, 8.1, 1.25, ports=2); irons(s, -3.0, 33.4, 11.3, 13.2); neck(s, -24.6, -7.4, 8.5, 1.16)
    slab(s, [(-11.8, 9.95, .6), (-25.2, 9.95, .3), (-25.3, 1.4, .6), (-23.4, 1.3, .6), (-21.2, 4.6, "s"), (-15.0, 6.6, "s"), (-11.8, 7.0, .4)], 0, 1.28, .34, "main", holes=[[(-15.4, 7.3, .3), (-20.6, 5.9, 1), (-23.5, 3.6, .6), (-23.8, 7.3, .4)]], cuts=[pill(-22.4, -14.2, 8.75, .34)], deep=.3, name="stock")
    s.lathe([(.55, 1.1), (.55, 1.4), (.46, 1.5), (.2, 1.5), (.2, 1.38, "dark"), (0, 1.38, "dark")], (-12.8, 8.3, 0), n=22, slot="accent"); s.screw(-24.3, 9.0, 1.28, .28); s.screw(-24.2, 2.4, 1.28, .28); pad(s, -25.1, 1.2, 10.2, 1.5); loop(s, -22.9, 2.4)
    magazine(s, [(11.6, 3.0), (12.0, -3.0), (13.8, -10.4)], 4.5, 2.1); return s
def art_carbine(): return trace(carbine(), [("badge", -6.2, 7.8, 9, .36), ("lower", 2.4, 4.5, 7, .38), ("fore", 17.4, 9.5, 12, .26)])

def marksman():
    s = Sculpt(); grip(s, 4.4, 7.4, 3.0, 3.2); trigger(s, 4.1)
    houses(s, -8.0, 18.0, (9.8, 15.0), cuts=[pill(-5.8, -.6, 8.3, .3), *leaning(11.0, 1.3, 5, .6, 7.4, 8.3, .4, .1)]); well(s, 9.8, 15.1, 1.5, 5.6, 1.7); knob(s, 8.6, 9.95, 1.0); rail(s, -6.8, 17.8, 10.35); scope(s, -7.0, 17.0, 11.5, 15.6, 2.35)
    opens = [*leaning(20.4, 4.1, 5, 2.9, 6.9, 7.9, .5, .35), *leaning(20.6, 2.05, 11, 1.1, 8.65, 9.3, .25, .22)]; fore(s, 18.4, 46.0, 8.2, 4.8, 10.4, 1.95, opens, nose=4.6); rail(s, 34.0, 45.0, 10.4)
    barrel(s, 45.6, 63.0, 8.2, 1.05); gas(s, 47.4, 8.2, .95, 10.3); brake(s, 62.2, 69.4, 8.2, 1.45, ports=4)
    slab(s, [(-8.1, 9.9, .4), (-27.8, 9.5, .4), (-28, 0, .7), (-25.4, -.1, .7), (-21, 1.6, "s"), (-16.4, 2.7, "s"), (-13.8, 5.0, "s"), (-9.4, 5.9, "s"), (-8.1, 6.3, .3)], 0, 1.52, .42, "main", holes=[[(-16.6, 4.6, .9), (-22.4, 3.4, .9), (-22.0, 6.2, .9), (-15.8, 6.7, .9)]], cuts=[pill(-22.2, -10.0, 8.0, .24)], deep=.25, name="stock")
    slab(s, [(-23.7, 1.7, .5), (-26.9, 1.0, .4), (-26.9, 7.4, .5), (-23.4, 7.4, .5)], 1.3, 1.76, .14, "second", cuts=[[(-26.0, 2.4, .3), (-24.6, 2.6, .3), (-24.5, 6.5, .3), (-26.0, 6.5, .3)]], deep=.2); cheek(s, -24.4, -11.4, 9.6, 2.0, 1.5)
    for x in (-13.6, -21.4): s.lathe([(.5, 1.3), (.5, 1.7), (.42, 1.8), (.2, 1.8), (.2, 1.66, "dark"), (0, 1.66, "dark")], (x, 8.95, 0), n=22, slot="accent")
    pad(s, -27.8, -.4, 9.9, 1.75); loop(s, -23.8, .9); loop(s, 40.6, 6.0); magazine(s, [(12.4, 3.0), (12.6, -2.0), (13.3, -6.8)], 4.8, 2.2); return s
def art_marksman(): return trace(marksman(), [("upper", -5.2, 9.2, 9, .36), ("lower", 2.4, 4.5, 7, .38), ("fore", 22.0, 6.25, 12, .3), ("stock", -13.0, 7.0, 6, .32)])

def smg():
    s = Sculpt(); grip(s, 4.2, 7.0, 2.2, 3.2); trigger(s, 4.1)
    slab(s, [(-8.2, 4.9, .7), (-6.4, 4.1, .7), (16.2, 4.1, .3), (16.6, 6.6), (-8.4, 6.6)], 0, 1.5, .28, "metal", cuts=[pill(9.0, 14.8, 5.4, .24)], deep=.2, name="lower")
    hull(s, [(-9.0, 6.9, 9.5, 1.1, .6, .1), (-8.4, 6.4, 10.2, 1.45, .7, .1), (16.4, 6.4, 10.2, 1.45, .7, .1), (17.0, 6.6, 9.9, 1.3, .6, .1)], "dark"); p = port(s, 3.9, 9.2, 7.4, 8.85, 1.84)
    slab(s, [(-9.0, 6.4, .4), (17.0, 6.4, .3), (17.0, 9.0, .5), (16.0, 9.85, .5), (-7.2, 9.85, 1.0), (-9.3, 8.4, .8)], 1.1, 1.88, .36, "main", cuts=leaning(11.0, 1.35, 4, .7, 7.1, 8.4, .4, .2), holes=[G.Polygon(line(p)).buffer(.26)], name="upper")
    slab(s, [(-8.0, 6.8, .4), (2.8, 6.8, .2), (1.6, 8.5, .3), (-8.0, 8.5, .6)], 1.7, 2.06, .14, "second", cuts=[pill(-6.9, -4.1, 7.65, .3)], deep=.18, name="badge"); levers(s, 1.5); [s.screw(*q, .3) for q in ((15.9, 9.1, 1.88), (-6.7, 5.0, 1.5), (15.3, 4.9, 1.5), (2.9, 9.3, 1.88))]; knob(s, 11.6, 9.3, 1.5)
    rail(s, -6.6, 16.4, 10.15); dot(s, 1.2, 11.05, 14.1)
    # A round cover with rows of long openings, and the barrel in it.
    rod(s, [(0, 16.8), (1.2, 16.8), (1.2, 31), (0, 31)], 8, "metal", 32); rings(s, 17.6, 30.4, 8, 1.36, 1.1)
    for x, w in ((16.9, 1.3), (20.6, .8), (24.3, .8), (28.0, .8), (30.2, 1.0)): rod(s, [(1.7, x), (2.12, x), (2.22, x + .1), (2.22, x + w - .1), (2.12, x + w), (1.7, x + w)], 8, "main", 48)
    for k in range(5): a = math.pi * (k + .5) / 5; u = np.array([0, math.cos(a), math.sin(a)]); s.grid([[np.array([x, 8, 0]) + u * r + np.array([0, -math.sin(a), math.cos(a)]) * w for w, r in ((-.34, 1.75), (-.34, 2.02), (-.26, 2.1), (.26, 2.1), (.34, 2.02), (.34, 1.75))] for x in (17.2, 31.0)], "main")
    rod(s, [(2.13, 30.45), (2.24, 30.5), (2.24, 30.7), (2.13, 30.75)], 8, "accent", 48); brake(s, 30.6, 35.4, 8, 1.35, ports=2)
    hull(s, [(16.4, 4.8, 6.2, 1.3, .1, .5), (17.2, 4.2, 6.4, 1.72, .1, .75), (25.4, 4.6, 6.4, 1.72, .1, .8), (27.0, 5.2, 6.3, 1.45, .1, .6), (27.8, 5.7, 6.2, 1.1, .1, .3)], "second")
    for i in range(8): x = 18.2 + i * .95; hull(s, [(x, 4.12 + i * .045, 5.5, 1.84, .05, .78), (x + .5, 4.14 + i * .045, 5.5, 1.84, .05, .78)], "second", .08)
    neck(s, -14.5, -8.6, 8.2, 1.14); slab(s, [(-12, 9.7, .6), (-22.3, 9.8, .4), (-22.5, 2.2, .6), (-20.6, 2.1, .6), (-17.4, 4.8, "s"), (-12, 6.6, .6)], 0, 1.36, .36, "main", holes=[[(-14.6, 6.9, .5), (-17.9, 6.0, 1), (-20.6, 4.0, .6), (-20.9, 7.4, .6), (-15, 7.6, .4)]], cuts=[pill(-20.4, -14.4, 8.65, .24)], deep=.24, name="stock")
    cheek(s, -21.4, -12.6, 9.6, 1.4, 1.3); s.screw(-13, 8.2, 1.36, .3); s.screw(-21.5, 8.8, 1.36, .3); pad(s, -22.3, 1.9, 10, 1.55); loop(s, -20.2, 2.8); well(s, 7.4, 11.9, 2.2, 5.3, 1.66); magazine(s, [(9.9, 3.6), (10.4, -3.0), (12.0, -11.8)], 3.6, 2.0); return s
def art_smg(): return trace(smg(), [("badge", -3.4, 7.45, 9, .38), ("upper", 10.6, 9.1, 9, .28), ("lower", -5.6, 5.0, 7, .36)])

def pistol():
    s = Sculpt(); grip(s, 4.4, 7.2, 2.6, 2.9); trigger(s, 4.3)
    teeth = [[(x, 3.9), (x + .6, 3.9), (x + .6, 4.35, .1), (x, 4.35, .1)] for x in (8.3, 9.5, 10.7)]
    slab(s, [(-3.8, 4.1, .6), (7.6, 4.1, .2), (12.2, 4.1, .4), (12.9, 5.95, .1), (-5.6, 5.95, .2), (-6.6, 5.1, .5), (-5.0, 4.6, .6)], 0, 1.24, .22, "metal", holes=teeth, cuts=[pill(7.8, 11.4, 5.25, .24), pill(3.2, 5.4, 5.3, .2)], deep=.2, name="frame")
    hull(s, [(2.0, 6.3, 8.66, .98, .34, .1), (5.9, 6.3, 8.66, .98, .34, .1)], "metal", .05); s.plate(pill(4.0, 5.3, 7.55, .1), [(0, .9, "dark"), (0, .99, "dark")]); s.plate([(-2.3, 5.0, .2), (1.7, 5.05, .2), (2.0, 5.6, .2), (-2.4, 5.55, .2)], rnd(1.1, 1.5, .12, "dark", 3)); s.lathe([(.28, 1.1), (.28, 1.42), (.2, 1.48), (0, 1.48)], (-3.3, 5.05, 0), n=16, slot="accent"); s.screw(6.3, 4.6, 1.24, .2)
    s.now = "action"
    # The slide: a dark core, and its sides with cuts for the hand that go right through.
    hull(s, [(-5.3, 5.98, 8.3, .95, .3, .1), (1.9, 5.98, 8.3, .95, .3, .1)], "dark"); hull(s, [(5.95, 5.98, 8.3, .95, .3, .1), (12.9, 5.98, 8.3, .95, .3, .1)], "dark")
    o = [(-5.8, 5.98, .2), (13.2, 5.98, .3), (13.7, 6.9, .5), (12.9, 8.3, .3), (5.85, 8.3, .15), (5.35, 7.5, .25), (2.45, 7.5, .25), (1.95, 8.3, .15), (-4.9, 8.3, .4), (-5.9, 7.6, .5)]
    slab(s, o, .6, 1.36, .26, "main", cuts=[*leaning(-5.1, .62, 7, .3, 6.4, 7.9, .4, .1), *leaning(9.7, .62, 5, .3, 6.5, 7.6, .35, .1), pill(3.0, 8.6, 6.55, .16)], deep=.36, name="slide")
    for a, b, h in ((-5.5, 2.0, 8.95), (5.85, 12.9, 8.92)): hull(s, [(a, 8.0, h - .2, 1.15, .45, .05), (a + .5, 8.0, h, 1.3, .48, .05), (b - .4, 8.0, h, 1.3, .48, .05), (b, 8.0, h - .15, 1.2, .45, .05)], "main", .08)
    for i in range(11): hull(s, [(-2.8 + i * .4, 8.9, 9.0, .5, .03, .03), (-2.62 + i * .4, 8.9, 9.0, .5, .03, .03)], "main", .03)
    hull(s, [(12.7, 6.0, 8.3, 1.26, -.8, .3), (13.45, 6.1, 8.2, 1.15, -.8, .3)], "main", .1); kit.sights(s, "dark", base=8.8); s.now = "body"
    rod(s, [(.84, 2), (.84, 13.9), (.84, 14.0, "accent"), (.84, 14.15, "accent"), (.74, 14.3), (.5, 14.3), (.44, 14.1, "dark"), (.44, 11, "dark"), (0, 11, "dark")], 7.3, "metal", 36); rod(s, [(.34, 13), (.34, 13.55), (.24, 13.66), (0, 13.66)], 6.25, "metal", 18)
    magazine(s, [(-.5, 3.0), (-1.3, -1.5), (-2.9, -7.2)], 3.0, 1.9, window=False); return s
def art_pistol(): return trace(pistol(), [("slide", 5.9, 7.2, 8, .28), ("frame", 3.4, 4.45, 6, .22)], d=.3, fine=.035)

def heavy():
    s = Sculpt(); grip(s, 4.6, 7.8, 3.4, 3.1); trigger(s, 4.3); win = [(3.0, 5.15, .3), (9.9, 5.15, .3), (9.9, 9.9, .3), (3.0, 9.9, .3)]
    slab(s, [(-3.2, 4.2, .5), (10.4, 4.0, .6), (11.2, 5.2, .3), (11.2, 10.4, .3), (10.2, 10.9, .4), (-1.4, 10.9, "s"), (-3.6, 8.6, "s"), (-5.4, 5.7, .7)], 0, 1.2, .3, "metal", holes=[win], name="frame"); hull(s, [(-1.2, 10.5, 11.0, .9, .3, .05), (10.8, 10.5, 11.0, .9, .3, .05)], "metal")
    slab(s, [(-2.7, 5.0, .6), (2.45, 4.8, .3), (2.45, 9.8, .4), (-.9, 10.1, .9), (-2.8, 8.2, .9)], 1.0, 1.52, .24, "main", cuts=[pill(-1.0, 1.3, 6.1, .34)], deep=.3, name="upper"); [s.screw(*q, .28) for q in ((-1.5, 8.0, 1.52), (1.6, 9.1, 1.52), (10.55, 5.6, 1.2), (10.55, 9.9, 1.2))]
    s.lathe([(.62, 1.4), (.62, 1.7), (.52, 1.82), (.24, 1.82), (.2, 1.7, "dark"), (0, 1.7, "dark")], (-.2, 7.6, 0), n=24, slot="metal")
    # The barrel in its house, with a rib that one can see through.
    hull(s, [(10.9, 4.8, 9.6, 1.2, .5, .5), (11.6, 4.5, 9.9, 1.4, .55, .65), (20.6, 5.2, 9.9, 1.4, .55, .65), (23.4, 6.4, 9.8, 1.3, .55, .8), (24.1, 6.8, 9.6, 1.08, .5, .7)], "main")
    slab(s, [(11.9, 5.5, .3), (20.2, 6.0, .4), (22.2, 7.3, .5), (11.9, 7.3, .3)], 1.2, 1.64, .2, "second", cuts=leaning(13.0, 1.5, 5, .75, 6.05, 6.8, .35, .15), deep=.35, name="lower"); slab(s, pill(12.6, 22.0, 8.5, .2), 1.3, 1.46, .05, "dark")
    slab(s, [(10.6, 9.6), (23.4, 9.6), (23.9, 10.2, .3), (23.2, 11.0, .3), (10.6, 11.0, .1)], 0, .68, .14, "main", holes=leaning(12.2, 2.15, 5, 1.4, 10.05, 10.55, .3, .15)); rod(s, [(0, 23), (1.08, 23), (1.08, 24.4, "accent"), (1.1, 24.42, "accent"), (1.1, 24.6, "accent"), (1.08, 24.62), (1.08, 24.9), (.95, 25.1), (.62, 25.1), (.56, 24.9, "dark"), (.56, 21, "dark"), (0, 21, "dark")], 8.3, "metal", 40)
    for i in range(14): hull(s, [(11.2 + i * .75, 10.95, 11.07, .42, .03, .03), (11.5 + i * .75, 10.95, 11.07, .42, .03, .03)], "main", .03)
    s.now = "magazine"; q = []
    for x, k, g in ((3.35, .9, 0), (3.5, 1.0, 0), (5.2, 1, 0), (5.6, 1, .3), (6.2, 1, 1), (9.5, 1, 1), (9.65, .94, 1)): q.append([(x, 7.5 + k * (2.3 - .42 * g * max(0, math.cos(a * 6)) ** 1.5) * math.cos(a), k * (2.3 - .42 * g * max(0, math.cos(a * 6)) ** 1.5) * math.sin(a)) for a in np.linspace(0, math.pi, 73)])
    c = lambda x: [(x, 7.5, 0.0)] * 73; s.grid(np.array([c(3.35), *q, c(9.65)]), "metal")
    for i in range(7):
        a = math.pi * i / 6 if False else math.tau * (i + .5) / 6
        if i < 3: y, z = 7.5 + 1.38 * math.cos(a), 1.38 * math.sin(a); s.lathe([(.66, 3.3), (.66, 3.2), (.6, 3.14), (.24, 3.14), (.2, 3.2), (0, 3.2)], (0, y, z), "x", 20, slot="accent"); s.lathe([(0, 9.62), (.5, 9.62), (.5, 9.68), (0, 9.68)], (0, y, z), "x", 20, slot="dark")
    for i in range(6): a = math.pi * (i + .5) / 6; u = np.array([0, math.cos(a), math.sin(a)]) * 2.28; s.tube([np.array([3.7, 7.5, 0]) + u, np.array([4.9, 7.5, 0]) + u], .1, "dark", 6)
    s.now = "action"; s.plate([(-3.4, 6.6, .3), (-2.0, 6.8, .2), (-2.5, 9.0, "s"), (-3.6, 10.7, .4), (-5.6, 11.5, .3), (-5.4, 10.6, .3), (-4.4, 9.6, "s")], rnd(0, .42, .14, "metal", 4)); [s.tube([(-5.15 + i * .3, 11.34 - i * .14, 0), (-5.15 + i * .3, 11.34 - i * .14, .36)], .06, "metal", 5) for i in range(5)]; s.now = "body"
    s.plate([(-1.4, 10.8), (.6, 10.8), (.2, 11.95, .1), (-.9, 12.05, .1)], [(0, .28, "dark"), (0, .8, "dark"), (.08, .88, "dark")], back=.0); hull(s, [(-1.3, 10.8, 11.45, .85, .08, .03), (.5, 10.8, 11.45, .85, .08, .03)], "dark", .05); s.ball((-.95, 11.7, .56), .09, "glow", 8); s.plate([(21.2, 10.9), (23.2, 10.9), (22.6, 11.95, .08), (22.2, 11.95, .08)], rnd(0, .2, .06, "dark", 2)); s.ball((22.05, 11.72, 0), .1, "glow", 8); return s
def art_heavy(): return trace(heavy(), [("upper", -1.6, 9.2, 6, .3), ("lower", 13.2, 5.65, 8, .24), ("frame", 3.4, 4.45, 9, .28)], d=.32, fine=.045)

def mpistol():
    s = Sculpt(); grip(s, 4.4, 6.6, 1.8, 3.1); trigger(s, 4.3)
    hull(s, [(-6.8, 4.9, 8.8, 1.1, .5, .3), (-6.4, 4.5, 9.3, 1.4, .6, .3), (12.6, 4.6, 9.3, 1.4, .6, .4), (14.1, 5.7, 8.9, 1.2, .6, .6)], "dark"); p = port(s, -1.5, 2.6, 7.2, 8.45, 1.74)
    slab(s, [(-7.0, 4.3, .6), (11.8, 4.3, .6), (14.2, 6.2, .7), (14.0, 9.0, .6), (-6.2, 9.0, .8), (-7.6, 7.6, .7)], .9, 1.78, .34, "main", holes=[G.Polygon(line(p)).buffer(.26)], cuts=[*leaning(4.9, 1.5, 5, .85, 5.4, 7.7, .9, .25), pill(-5.6, -3.2, 8.0, .24)], deep=.45, name="upper")
    slab(s, [(-6.2, 4.8, .4), (3.3, 4.8, .2), (2.6, 6.2, .2), (-6.4, 6.2, .5)], 1.6, 1.98, .14, "second", cuts=[pill(-5.2, -3.2, 5.5, .28)], deep=.18, name="badge"); [s.screw(x, y, 1.78, .27) for x, y in ((-6.4, 7.0), (3.6, 8.4), (12.9, 7.9), (11.2, 4.95))]; slab(s, pill(6.2, 12.2, 8.5, .13), 1.7, 1.86, .04, "accent")
    rail(s, -5.2, 12.8, 9.1); irons(s, -3.4, 11.2, 10.0, 11.3); rod(s, [(1.35, 13.4), (1.35, 15.1), (1.1, 15.5), (.9, 15.5), (.9, 16.3)], 7.2, "metal", 32); brake(s, 15.8, 19.8, 7.2, 1.25, ports=2)
    hull(s, [(8.9, 3.3, 4.7, .9, .1, .2), (9.4, 1.9, 4.7, 1.15, .1, .5), (10.6, .6, 4.7, 1.28, .1, .7), (11.9, .7, 4.7, 1.22, .1, .7), (12.7, 2.6, 4.7, .9, .1, .4)], "second"); [hull(s, [(9.7 + .14 * abs(2 - i), 1.2 + i * .55, 1.5 + i * .55, 1.38, .08, .08), (12.1, 1.2 + i * .55, 1.5 + i * .55, 1.38, .08, .08)], "second", .07) for i in range(5)]
    rod(s, [(0, -18.6), (.38, -18.6), (.38, -6.8), (0, -6.8)], 7.9, "metal", 16, z=1.05)
    for i in range(6): x = -10 - i * 1.25; s.ring((x, 7.9, 1.05), .36, .05, "dark", turned(0, 90), 16, 5)
    hull(s, [(-8.7, 7.1, 8.7, 1.4, .3, .3), (-8.2, 6.8, 9.0, 1.58, .4, .4), (-7.2, 6.8, 9.0, 1.58, .4, .4), (-6.8, 7.0, 8.8, 1.4, .3, .3)], "metal"); s.screw(-7.8, 7.9, 1.58, .36)
    slab(s, [(-19.0, 2.8, .7), (-17.6, 3.2, .5), (-17.2, 6.4, "s"), (-16.5, 8.9, .5), (-19.0, 9.2, .5)], 0, 1.42, .28, "main", cuts=[[(-18.5, 4.1, .2), (-18.0, 4.1, .2), (-17.8, 6.5, .2), (-18.5, 6.5, .2)]], name="stock"); pad(s, -18.8, 2.4, 9.5, 1.6); knob(s, 5.4, 9.0, .9); magazine(s, [(-.4, 3.0), (-.9, -3.0), (-2.0, -12.6)], 2.8, 2.0, window=False); return s
def art_mpistol(): return trace(mpistol(), [("badge", -2.6, 5.3, 8, .36), ("upper", 4.6, 7.95, 5, .26)], d=.34)

def shotgun():
    s = Sculpt(); grip(s, 4.4, 7.2, 3.2, 3.2); trigger(s, 4.2)
    hull(s, [(-7.0, 5.3, 7.9, 1.0, -.7, .4), (-5.6, 4.5, 9.1, 1.4, -1.0, .4), (-3.4, 4.3, 9.8, 1.5, -1.1, .4), (15.6, 4.3, 9.85, 1.5, -1.0, .4), (16.3, 4.6, 9.6, 1.35, -.9, .4)], "metal"); p = port(s, 3.1, 9.3, 7.15, 8.75, 1.76)
    slab(s, [(-7.4, 4.5, .8), (15.4, 4.2, .4), (16.3, 5.4, .4), (16.3, 8.6, .6), (15.4, 9.2, .5), (-3.4, 9.2, "s"), (-7.9, 6.9, 1.0)], 1.0, 1.8, .36, "main", holes=[G.Polygon(line(p)).buffer(.26)], name="upper"); slab(s, [(-5.4, 4.95, .5), (13.4, 4.9, .3), (14.4, 6.2, .4), (-5.9, 6.3, .5)], 1.6, 1.98, .16, "metal", cuts=[pill(8.8, 12.6, 5.55, .24)], deep=.18, name="badge"); levers(s, 1.9); [s.screw(*q, .3) for q in ((-4.6, 5.6, 1.98), (4.4, 5.5, 1.98), (14.6, 7.4, 1.8), (-5.0, 7.5, 1.8))]; slab(s, pill(11.2, 14.0, 8.3, .2), 1.7, 1.9, .06, "accent")
    for i in range(14): hull(s, [(1.5 + i * .95, 9.75, 9.93, .6, .05, .03), (1.95 + i * .95, 9.75, 9.93, .6, .05, .03)], "dark", .04)
    rod(s, [(0, 15.6), (1.5, 15.6), (1.5, 17.3), (1.25, 18.2), (1.2, 50.2), (1.3, 50.3), (1.3, 50.6), (1.42, 50.8), (1.42, 51.1, "accent"), (1.46, 51.15, "accent"), (1.46, 51.5, "accent"), (1.42, 51.55), (1.42, 53.4), (1.28, 53.8), (1.05, 53.8), (.95, 53.5, "dark"), (.95, 47, "dark"), (0, 47, "dark")], 8.3, "metal", 44); rod(s, [(0, 15.8), (1.14, 15.8), (1.14, 46.2), (1.32, 46.35), (1.38, 46.6), (1.38, 48.1), (1.2, 48.6), (.6, 48.7), (.6, 49.1), (0, 49.1)], 5.5, "metal", 36)
    for i in range(9): a = math.pi * (i + .5) / 9; u = np.array([0, math.cos(a), math.sin(a)]) * 1.38; s.tube([np.array([46.7, 5.5, 0]) + u, np.array([48.0, 5.5, 0]) + u], .08, "metal", 5)
    s.plate([(42.3, 4.1, .4), (44.1, 4.1, .4), (44.1, 9.7, .5), (42.3, 9.7, .5)], rnd(0, 1.62, .3, "main", 4)); s.screw(43.2, 6.9, 1.62, .28); slab(s, [(16.4, 9.3), (51.6, 9.3), (51.6, 10.25, .1), (16.4, 10.25, .1)], 0, .36, .06, "metal", holes=leaning(17.6, 2.55, 13, 1.9, 9.55, 9.9, 0, .1))
    s.now = "action"; hull(s, [(21.6, 4.5, 6.6, 1.5, .3, .6), (22.4, 3.9, 7.0, 2.0, .45, .8), (24.0, 3.6, 7.1, 2.12, .5, .95), (30.0, 3.8, 7.1, 2.04, .5, .95), (36.2, 3.6, 7.1, 2.16, .5, .95), (37.6, 4.1, 6.9, 1.9, .45, .8), (38.3, 4.8, 6.6, 1.5, .3, .5)], "second")
    for i in range(12): x = 24.3 + i * .98; hull(s, [(x, 3.55, 6.3, 2.26, .2, 1.0), (x + .52, 3.55, 6.3, 2.26, .2, 1.0)], "second", .1)
    s.plate([(15.3, 6.3, .1), (22.3, 6.3, .1), (22.3, 6.85, .1), (15.3, 6.85, .1)], rnd(.9, 1.2, .08, "metal", 2)); s.now = "body"
    hull(s, [(-28.3, -1.4, 7.5, 1.55, -1.0, -1.0), (-27.0, -1.5, 7.7, 1.72, -1.3, -1.2), (-21.0, .3, 8.1, 1.74, -1.4, -1.2), (-15.0, 2.5, 8.5, 1.62, -1.3, -1.1), (-10.6, 4.1, 8.5, 1.44, -1.1, -1.0), (-7.4, 4.8, 8.3, 1.35, -1.0, -.9), (-6.2, 5.0, 8.1, 1.2, -.9, -.8)], "second"); slab(s, [(-25.6, 1.4, .5), (-20.2, 2.9, .5), (-20.4, 5.6, .6), (-25.8, 5.2, .6)], 1.3, 1.86, .18, "dark", cuts=leaning(-24.9, 1.2, 4, .55, 3.0, 4.6, .3, .2), deep=.2, name="stock"); loop(s, -24.6, -.5); pad(s, -28.1, -1.9, 7.9, 1.8)
    irons(s, -2.0, 50.8, 9.95, 11.2); s.now = "magazine"; rod(s, [(0, 3.8), (.3, 3.8), (.34, 3.74), (.98, 3.74), (.98, 3.95), (.89, 4.05), (.89, 5.2, "accent"), (.86, 5.2, "accent"), (.86, 10.1, "accent"), (.6, 10.3, "accent"), (.5, 10.2, "accent"), (0, 10.2)], 4.5, "metal", 24); s.now = "body"; return s
def art_shotgun(): return trace(shotgun(), [("upper", -3.4, 7.7, 11, .42), ("badge", -3.6, 5.4, 9, .34), ("upper", 10.2, 6.7, 9, .3)])

def sniper():
    s = Sculpt(); grip(s, 4.4, 7.6, 2.8, 3.3); trigger(s, 4.0)
    opens = [[(x, 6.0, .35), (x + 3.2, 6.1, .35), (x + 3.9, 7.5, .35), (x + .5, 7.5, .35)] for x in (20.2, 24.9, 29.6, 34.3)]; hull(s, [(19.2, 5.6, 7.9, 1.3, .1, .3), (39.4, 6.2, 7.9, 1.3, .1, .3)], "dark")
    slab(s, [(-9.0, 4.2, 1.2), (8.8, 3.9, .5), (9.6, 2.3, .5), (17.0, 2.1, .5), (18.6, 4.2, .8), (38.0, 5.0, "s"), (42.9, 7.4, .7), (42.9, 8.9, .3), (-9.0, 8.9, .4)], 0, 2.05, .45, "main", cuts=[*opens, pill(-7.0, 7.4, 8.05, .2)], deep=.7, name="upper")
    slab(s, [(-8.0, 5.0, .7), (7.3, 4.8, .4), (8.3, 6.9, .5), (-8.2, 7.0, .7)], 1.9, 2.3, .2, "second", cuts=[pill(2.8, 6.4, 5.75, .36)], deep=.2, name="badge"); [s.screw(x, y, 2.05, .34) for x, y in ((10.6, 7.1), (16.5, 7.1), (18.9, 4.9), (40.6, 7.9), (-7.9, 8.1))]; slab(s, [(10.4, 3.0, .3), (16.2, 2.9, .3), (16.8, 5.9, .3), (10.2, 5.9, .3)], 1.9, 2.22, .14, "dark", cuts=leaning(11.2, 1.1, 5, .5, 3.6, 5.2, .25, .15), deep=.16)
    A = 9.6; rod(s, [(0, -9.4), (1.32, -9.4), (1.56, -9.1), (1.56, 21), (1.42, 21.4), (1.42, 24), (1.25, 24.8), (1.25, 27), (0, 27)], A, "metal", 44)
    for a, b in ((-9.2, 4.0), (12.6, 21.2)): hull(s, [(a, 8.9, 11.0, 1.5, .8, .1), (a + .4, 8.8, 11.35, 1.76, .85, .1), (b - .3, 8.8, 11.35, 1.76, .85, .1), (b, 8.9, 11.2, 1.6, .8, .1)], "metal")
    hull(s, [(4.0, 8.8, 9.1, 1.76, .1, .05), (12.7, 8.8, 9.1, 1.76, .1, .05)], "metal")
    s.now = "action"; rod(s, [(0, 3.9), (1.18, 3.9), *[q for i in range(6) for q in ((1.18, 5.0 + i * .5), (1.08, 5.05 + i * .5, "dark"), (1.08, 5.2 + i * .5, "dark"), (1.18, 5.26 + i * .5))], (1.18, 12.7), (0, 12.7)], 9.85, "metal", 36)
    rod(s, [(0, -13), (.5, -13), (.5, -12.9, "accent"), (.7, -12.8), (1.0, -12.6), (1.22, -12.2), (1.22, -10.4), (1.05, -10.2), (1.05, -9.2), (0, -9.2)], 9.6, "metal", 36)
    way = np.array(line([(.9, 9.6, "s"), (.8, 9.3, "s"), (.3, 8.2, "s"), (-.3, 6.9, "s")], closed=False, fine=.06)); z = np.interp(np.linspace(0, 1, len(way)), [0, .33, .67, 1], [1.2, 2.6, 4.0, 5.0]); s.tube(np.column_stack([way, z]), np.linspace(.62, .48, len(way)), "metal", 14)
    d = np.array([-.6, -1.3, 1.0]); d /= np.linalg.norm(d); u = np.cross(d, [1, 0, 0]); u /= np.linalg.norm(u); v = np.cross(u, d); s.lathe([(0, -.3), (.7, -.3), (1.02, .1), (1.1, .4), (1.02, .5), (1.02, .6), (1.14, .75), (1.14, .9), (1.02, 1.02), (1.02, 1.12), (1.12, 1.25), (1.1, 1.6), (.9, 2.1), (.4, 2.3), (0, 2.3)], (-.3, 6.9, 5.0), n=28, tilt=np.column_stack([v, u, d]) * [1, -1, 1], slot="accent"); s.now = "body"
    barrel(s, 26.0, 75.0, A, 1.35, flutes=11); brake(s, 74.2, 84.4, A, 2.0, ports=4); rail(s, -5.6, 20.6, 11.2); scope(s, -11.5, 24.5, 12.3, 17.4, 3.0)
    hull(s, [(37.6, 4.0, 5.9, 1.3, .1, .4), (38.2, 3.7, 6.2, 1.8, .1, .6), (41.4, 4.2, 6.8, 1.8, .1, .6), (42.0, 4.6, 6.5, 1.3, .1, .4)], "metal"); y = 5.0
    rod(s, [(0, 40.4), (.72, 40.4), (.82, 40.6), (.82, 42.2), (.55, 42.4), (.55, 54.2), (.66, 54.3), (.66, 54.7, "accent"), (.7, 54.75, "accent"), (.7, 55.1, "accent"), (.66, 55.15), (.66, 55.7), (.36, 55.9), (.36, 61.4), (.62, 61.5, "dark"), (.88, 62.0, "dark"), (.88, 63.0, "dark"), (.6, 63.5, "dark"), (0, 63.6, "dark")], y, "metal", 20, z=1.95)
    a = np.linspace(0, 9 * math.tau, 130); s.tube(np.column_stack([42.8 + 5 * a / a[-1], y + .64 * np.cos(a), 1.95 + .64 * np.sin(a)]), .075, "metal", 5)
    slab(s, [(-8.6, 8.7, .4), (-30.8, 8.6, .4), (-31, -1.6, .9), (-27.4, -1.7, .9), (-22, 1.8, "s"), (-14, 3.2, "s"), (-8.6, 4.4, .6)], 0, 1.8, .5, "main", holes=[[(-15.4, 4.9, .8), (-21.6, 3.9, "s"), (-26.6, 1.0, .8), (-27.8, 1.4, .6), (-28, 5.4, .9), (-15.8, 6.0, .8)]], name="stock")
    slab(s, [(-10.0, 5.3, .4), (-13.8, 5.2, .4), (-14.2, 6.6, .4), (-28.4, 6.4, .4), (-28.4, 7.8, .4), (-10, 7.8, .4)], 1.6, 2.04, .14, "second", cuts=leaning(-26.6, 1.7, 6, .8, 6.8, 7.35, .25, .15), deep=.2)
    for x in (-14.4, -22.8): s.lathe([(.55, 8.0), *[q for i in range(4) for q in ((.55, 8.3 + i * .36), (.48, 8.34 + i * .36), (.48, 8.46 + i * .36), (.55, 8.5 + i * .36))], (.55, 10.3)], (x, 0, 0), "y", 20, True, slot="metal")
    s.lathe([(.9, 1.6), (.9, 2.1), (.8, 2.2), (.3, 2.2), (.26, 2.05, "dark"), (0, 2.05, "dark")], (-18.6, 7.1, 0), n=28, slot="accent"); [s.tube([(-18.6 + .9 * math.cos(a), 7.1 + .9 * math.sin(a), 1.95), (-18.6 + .9 * math.cos(a), 7.1 + .9 * math.sin(a), 2.14)], .07, "accent", 5) for a in np.linspace(0, math.tau, 16, endpoint=False)]
    cheek(s, -27.0, -11.2, 10.0, 1.7, 1.6); pad(s, -30.8, -1.8, 8.8, 1.95); s.lathe([(.5, -5.2), (.5, -1.6)], (-27.6, 0, 0), "y", 16, True, slot="metal"); hull(s, [(-28.9, -5.9, -5.1, .9, .2, .3), (-26.3, -5.9, -5.1, .9, .2, .3)], "dark"); loop(s, -23.0, 1.2); loop(s, 36.0, 4.9)
    magazine(s, [(13.2, 3.4), (13.3, -1.0), (13.7, -5.4)], 5.4, 2.5); return s
def art_sniper(): return trace(sniper(), [("badge", -6.6, 5.7, 12, .44), ("upper", 20.0, 8.2, 16, .32), ("stock", -13.2, 3.9, 6, .34)], d=.55)

def machine():
    s = Sculpt(); grip(s, 4.4, 7.4, 2.6, 3.4); trigger(s, 4.2)
    slab(s, [(-10.4, 5.2, .7), (-8, 4.2, .8), (21, 4.2, .5), (21.8, 7.7), (-10.6, 7.7)], 0, 1.95, .32, "metal", cuts=[pill(-7.6, -3.4, 5.9, .3), pill(17.0, 19.0, 5.8, .3)], deep=.22, name="lower")
    hull(s, [(-10.8, 7.7, 11.2, 1.5, .8, .1), (-10.0, 7.4, 12.3, 2.0, .9, .1), (21.4, 7.4, 12.3, 2.0, .9, .1), (22.2, 7.6, 11.9, 1.75, .7, .1)], "dark"); p = port(s, 3.7, 11.0, 8.5, 10.55, 2.48)
    slab(s, [(-10.8, 7.4, .5), (22.2, 7.4, .3), (22.2, 11.1, .5), (20.8, 11.9, .6), (-8.4, 11.9, 1.2), (-11, 10.0, 1.0)], 1.4, 2.52, .42, "main", holes=[G.Polygon(line(p)).buffer(.26)], cuts=[*leaning(13.0, 1.7, 5, 1.0, 8.1, 10.2, .6, .25), pill(-7.0, 1.0, 10.9, .26)], deep=.42, name="upper")
    slab(s, [(-9.6, 7.9, .4), (2.2, 7.9, .2), (1.2, 9.9, .3), (-9.8, 9.9, .7)], 2.3, 2.76, .18, "second", cuts=[pill(-8.2, -4.8, 8.9, .4)], deep=.2, name="badge"); knob(s, 11.0, 11.0, 2.0); levers(s, 1.95); [s.screw(*q, .36) for q in ((-8.6, 5.2, 1.95), (20.2, 5.0, 1.95), (21.0, 10.4, 2.52), (12.2, 8.0, 2.52), (-9.6, 10.6, 2.52), (21.0, 8.2, 2.52))]
    hull(s, [(-6.4, 12.0, 12.9, 1.5, .4, .1), (-5.4, 12.0, 13.5, 2.0, .6, .1), (14.4, 12.0, 13.6, 2.0, .6, .1), (16, 12.0, 13.2, 1.8, .5, .1)], "second"); [hull(s, [(x, 13.2, 13.95, 1.45, .3, .05), (x + 1.2, 13.2, 13.95, 1.45, .3, .05)], "second", .16) for x in (4.0, 6.1, 8.2, 10.3, 12.4)]
    s.lathe([(0, -2.1), (.62, -2.1), (.62, 2.1), (.5, 2.2), (0, 2.2)], (16.6, 12.6, 0), "z", 24, slot="metal"); hull(s, [(-6.9, 12.1, 12.9, .9, .15, .1), (-6.1, 12.1, 12.9, .9, .15, .1)], "accent")
    opens = [[(x, 7.9, .45), (x + 3.3, 7.9, .45), (x + 4.2, 10.2, .45), (x + .9, 10.2, .45)] for x in (23.8, 28.7, 33.6, 38.4)]; fore(s, 22.3, 45.0, 9.2, 5.2, 11.9, 2.15, opens, nose=3.8); rail(s, 36.4, 44.0, 11.9); barrel(s, 44.4, 64.2, 9.2, 1.45, flutes=11); brake(s, 63.4, 71.6, 9.2, 1.8, ports=4)
    gas(s, 53.2, 9.2, 1.35, 11.6); s.plate([(53.4, 11.2), (56.9, 11.2), (56.1, 14.0, .3), (54.6, 14.0, .3)], rnd(0, .55, .14, "metal", 3), holes=[[(54.5, 11.9, .2), (55.9, 11.9, .2), (55.6, 13.1, .3), (54.8, 13.1, .3)]]); irons(s, -2.0, 55.4, 13.8, 15.5)
    way = np.array(line([(24.2, 11.9, "s"), (24.4, 12.9, "s"), (26.2, 13.5, "s"), (30.6, 13.75, "s"), (35.4, 14.05, "s")], closed=False)); s.tube(np.column_stack([way, 0 * way[:, 0]]), .42, "metal", 14); q = [(0, 0), (.9, 0)] + [(1.14 + .12 * math.cos(t * math.tau * 5), .15 + t * 9) for t in np.linspace(0, 1, 50)] + [(.9, 9.35), (0, 9.35)]
    a = .07; s.lathe(q, (27.0, 13.5, 0), "x", 30, tilt=np.array([[math.cos(a), -math.sin(a), 0], [math.sin(a), math.cos(a), 0], [0, 0, 1]]), slot="second"); hull(s, [(23.0, 11.5, 12.5, .95, .25, .05), (25.4, 11.5, 12.5, .95, .25, .05)], "metal")
    hull(s, [(45.0, 6.9, 8.4, 1.4, .1, .4), (45.5, 6.6, 8.6, 1.95, .1, .6), (47, 6.6, 8.6, 1.95, .1, .6), (47.5, 6.9, 8.4, 1.4, .1, .4)], "metal"); i = len(s.v); s.lathe([(0, -.9), (.7, -.9), (.85, -.6), (.85, .8), (.58, 1.1), (.58, 11), (.7, 11.1), (.7, 11.4, "accent"), (.76, 11.5, "accent"), (.76, 11.9, "accent"), (.7, 12), (.7, 12.4), (.42, 12.6), (.42, 17.2), (.72, 17.3, "dark"), (.95, 17.6, "dark"), (.95, 18.6, "dark"), (.6, 19.1, "dark"), (0, 19.2, "dark")], (0, 0, 0), "x", 18, slot="metal"); q = s.v[i]; b = .15; s.v[i] = np.column_stack([46.2 - q[:, 0] * math.cos(b) - q[:, 1] * math.sin(b) * 0, 7.2 - q[:, 0] * math.sin(b) + q[:, 1], 1.5 - q[:, 2]])
    neck(s, -15, -10.4, 9.4, 1.54); slab(s, [(-13, 11.5, .7), (-28.4, 11.1, .4), (-28.6, .8, .9), (-25.6, .7, .8), (-20.6, 4.4, "s"), (-13, 6.9, .8)], 0, 1.7, .48, "main", holes=[[(-15.8, 7.9, .6), (-20.8, 6.2, 1.2), (-25.4, 3.2, .8), (-26, 7.9, .8)]], name="stock")
    slab(s, [(-14.4, 8.7, .4), (-26.8, 8.5, .4), (-26.8, 10, .4), (-14.4, 10.3, .4)], 1.5, 1.94, .14, "second", cuts=leaning(-25.2, 1.6, 6, .8, 9.0, 9.65, .25, .15), deep=.2); cheek(s, -26.6, -14, 11.0, 1.4, 1.6); s.screw(-27.2, 2.0, 1.7, .34); loop(s, -24.6, 2.0); loop(s, 41.4, 6.6); pad(s, -28.3, .4, 11.5, 1.95)
    s.now = "magazine"; cx, cy = 12.7, -3.2; hull(s, [(7.9, 1.2, 4.4, 1.35, .1, .2), (8.4, 1.0, 4.8, 1.8, .1, .2), (17, 1.0, 4.8, 1.8, .1, .2), (17.5, 1.2, 4.4, 1.35, .1, .2)], "metal"); s.lathe([(6.6, 0), (6.6, 2.5), (6.45, 2.95), (6.1, 3.2), (5.6, 3.2), (5.5, 3.05, "dark"), (5.3, 3.05, "dark")], (cx, cy, 0), n=72, slot="main")
    rays = []
    for k in range(8): a0, a1 = (k + .16) / 8 * math.tau, (k + .84) / 8 * math.tau; P = lambda a, r, c: (cx + r * math.cos(a), cy + r * math.sin(a), c); rays.append([P(a0, 2.7, .25), P((a0 + a1) / 2, 2.55, .1), P(a1, 2.7, .25), P(a1 - .05, 4.5, .35), P((a0 + a1) / 2, 4.85, .2), P(a0 + .05, 4.5, .35)])
    slab(s, circle(cx, cy, 5.45, 72), 2.6, 3.72, .22, "second", cuts=rays, deep=.5, name="drum"); s.lathe([(1.95, 3.5), (1.95, 3.95), (1.75, 4.12), (1.2, 4.12), (1.1, 3.95)], (cx, cy, 0), n=40, slot="metal"); s.lathe([(1.1, 3.95), (.9, 3.95), (.9, 4.2), (.75, 4.3), (0, 4.3)], (cx, cy, 0), n=6, slot="accent")
    for k in range(26):
        a = math.tau * k / 26; c, d = math.cos(a), math.sin(a)
        if not (c * 6.6 + cx > 7.5 and d * 6.6 + cy > 1.2): e = np.array([-d, c]) * .32; o = np.array([cx, cy]); s.plate([tuple(o + np.array([c, d]) * r + e * k2) for r, k2 in ((6.4, -1), (6.82, -1), (6.82, 1), (6.4, 1))], rnd(0, 2.3, .1, "main", 2))
    s.now = "body"; return s
def art_machine(): return trace(machine(), [("badge", -3.6, 8.7, 9, .46), ("upper", 13.2, 10.9, 14, .34), ("lower", -2.4, 5.0, 4, .4), ("drum", 9.9, -8.0, 7, .34)], edges=("upper", "lower", "fore", "stock", "drum"), d=.5)

def knife():
    s = Sculpt()
    # The blade: a full flat, a hollow grind to the edge, a false edge on its back, and a groove.
    o = [(4.4, 1.75), (9.6, 1.75), (10.4, 1.38, .3), (15.5, 2.0, "s"), (21.8, 3.55), (19.4, 1.5, "s"), (15.6, -.7, "s"), (11.2, -1.6, "s"), (7.0, -1.36, "s"), (4.4, -1.2)]
    s.plate(o, [(0, 0, "metal"), (0, .015, "metal"), (.10, .07, "metal"), (.14, .075, "metal"), *[(.14 + 1.0 * t, .075 + .17 * (t ** .8), "metal") for t in np.linspace(.15, 1, 7)], (1.16, .262, "main"), (1.2, .262, "main")], holes=[pill(8.4, 9.3, .62, .24), pill(10.2, 11.0, .58, .21), pill(11.9, 12.6, .62, .18)], region="blade", tight=.004)
    for i in range(8): x = 5.9 + i * .46; s.plate([(x, 1.5), (x + .24, 1.5), (x + .42, 1.98), (x + .18, 1.98)], rnd(0, .2, .05, "metal", 2))
    s.plate([(4.5, -2.7, .5), (5.6, -2.2, .4), (5.5, 1.9, .4), (6.1, 2.7, .3), (5.3, 3.1, .3), (4.6, 2.1, .4)], rnd(0, 1.02, .3, "metal", 5)); s.lathe([(.36, .9), (.36, 1.1), (.28, 1.16), (0, 1.16)], (5.05, 0, 0), n=24, slot="accent")
    hull(s, [(-5.6, -1.0, 1.1, .7, -.5, -.5), (-5.0, -1.2, 1.3, .86, -.6, -.6), (-2.8, -1.25, 1.45, .9, -.7, -.7), (0, -1.55, 1.7, .95, -.8, -.8), (2.6, -1.3, 1.55, .9, -.7, -.7), (4.0, -1.35, 1.55, .9, -.7, -.7), (4.7, -1.2, 1.4, .8, -.6, -.6)], "dark")
    slab(s, [(-4.9, -.8, .4), (-2.9, -1.3, "s"), (-1.4, -.98, "s"), (.1, -1.5, "s"), (1.6, -1.02, "s"), (3.0, -1.4, "s"), (4.35, -1.0, .3), (4.35, 1.15, .3), (0, 1.5, "s"), (-4.9, 1.05, .4)], .7, 1.24, .32, "second", cuts=leaning(-3.5, .92, 7, .44, -.6, .8, .4, .16), deep=.3, name="scale")
    for x in (3.75, -4.25): s.screw(x, .12, 1.22, .26)
    s.ring((-7.4, -.1, 0), 1.9, .44, "metal", None, 52, 12); s.ring((-7.4, -.1, .36), 1.9, .12, "dark", None, 52, 6); return s
def art_knife(): return trace(knife(), [("blade", 13.6, .6, 6, .2)], edges=("scale",), d=.3, fine=.03)
