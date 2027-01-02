"""Night Orrery, for long weapons: a clockwork of the sky between blades of ivory. All of it is our own design."""
import math, numpy as np
import shapely.geometry as G
from sculpt import *

def lean(x0, y0, ax=0, ay=0, bend=0):
    return lambda x, y: (x - x0) * ax + (y - y0) * ay - bend * (y - y0) ** 2

def rim(z0, z1, r=.16, wide=.2, deep=.14, edge="accent", floor="second", dome=0, steps=5):
    """A raised rim around a sunk floor, which may be arched."""
    p = rnd(z0, z1, r, edge, 3) + [(r + wide, z1, edge), (r + wide + .05, z1 - deep, floor)]
    d = r + wide + .05
    return p + [(d + .25 * i, z1 - deep + dome * (1 - (1 - min(1, i / steps)) ** 2), floor) for i in range(1, steps + 1)]

def make():
    s = Sculpt(); A = 7.9
    # The barrel, in steps, and a crown at its end.
    s.lathe([(1.15, 15), (1.15, 20), (1.0, 20.2), (1.0, 33), (.86, 33.3), (.86, 46.5)], (0, A, 0), "x", 28, True, slot="metal")
    for x in np.arange(21, 33, 1.5): s.lathe([(.98, x), (1.1, x + .1), (1.16, x + .25), (1.16, x + .65), (1.1, x + .8), (.98, x + .9)], (0, A, 0), "x", 28, True, slot="dark")
    s.lathe([(.86, 46), (1.25, 46.1, "accent"), (1.42, 46.35, "accent"), (1.42, 46.9, "accent"), (1.2, 47.2, "dark"), (1.12, 47.4, "dark"), (1.12, 48.2, "dark"), (1.3, 48.4, "metal"), (1.5, 49.2, "metal"), (1.5, 50.4, "metal"), (1.28, 50.8, "dark"), (1.18, 51, "dark"), (1.18, 51.5, "dark"), (1.34, 51.7, "metal"), (1.34, 52.9, "metal"), (1.15, 53.1, "dark"), (1.15, 53.6, "dark"), (1.3, 53.8, "accent"), (1.3, 54.4, "accent"), (1.05, 55.9, "accent"), (.72, 56, "dark"), (.6, 55.7, "dark"), (.6, 52, "dark"), (0, 52)], (0, A, 0), "x", 32, True)
    # Prongs of the crown, like rays.
    for y, z, t in ((A + 1.55, .0, 0), (A + .55, 1.45, 1), (A - 1.0, 1.15, 2)):
        d = np.array([0, y - A, z]); d /= np.linalg.norm(d)
        s.tube([np.array([x, A, 0]) + d * r for x, r in ((48.3, 1.2), (49.4, 1.66), (51.5, 1.8), (53.5, 1.72), (55.5, 1.4), (57.6, .98))], [.16, .3, .3, .24, .15, .0], "accent", 6)
    # The chassis: dark, with windows that show how deep it is.
    s.plate([(-9.2, 5.2, .5), (-9.8, 9.4, .8), (-8, 10.5, .5), (19, 10.5, .3), (20.5, 8.8, .3), (19.6, 5.2, .4), (17, 4.2, .4), (7.6, 4.0, .4), (-2, 4.3, .8)], rnd(0, 1.15, .28, "dark"), holes=[[(9.9, 6.4, .2), (16.6, 6.4, .2), (17.6, 9.5, .2), (11.1, 9.5, .2)]])
    s.plate([(9.6, 6.1), (17.2, 6.1), (17.8, 9.8), (10.6, 9.8)], [(0, .2, "dark"), (0, .35, "dark")])
    for i in range(5): s.lathe([(.5, 10.2 + i * 1.4), (.72, 10.35 + i * 1.4), (.72, 10.95 + i * 1.4), (.5, 11.1 + i * 1.4)], (0, 7.95, .42), "x", 16, slot="accent" if i % 2 else "metal")
    # The lower frame with the well of the magazine, in three steps.
    s.plate([(-7.6, 6.4, .3), (-6.4, 4.6, .8), (-2, 4.1, .6), (7.4, 3.9, .5), (8.7, .9, .3), (9.6, .5, .2), (16.0, .5, .3), (17.4, 3.1, .6), (21, 4.3, .3), (19.6, 6.0, .3), (9, 6.3, .5), (4, 5.4, 1)], rnd(.4, 1.5, .3, "metal", more=[(.5, 0, "metal"), (.54, -.07, "dark"), (.64, -.07, "dark"), (.68, 0, "metal")]), region="frame")
    s.plate([(9.0, 1.6, .2), (9.9, .0, .2), (15.9, .0, .2), (17.2, 2.9, .5), (15.3, 4.6, .3), (10, 4.6, .4)], rim(1.2, 1.95, .2, .22, .18, "metal", "dark", 0), region="well")
    for i in range(4): s.plate([(10.35 + i * 1.3, .9, .15), (10.95 + i * 1.3, .9, .15), (11.3 + i * 1.3, 3.9, .15), (10.7 + i * 1.3, 3.9, .15)], rnd(1.6, 1.98, .16, "metal", 3))
    # A large leaf of midnight enamel over the receiver, held in gold, with a round window at its back.
    dial, D = (-3.1, 7.9), 2.75
    leaf = [(-10.6, 7.7), (-8, 9.9, "s"), (-4, 10.9, "s"), (4, 10.6, "s"), (13, 10.0, "s"), (21.5, 9.1), (15, 8.9, "s"), (11.4, 8.3, "s"), (9.6, 6.6, "s"), (6.4, 5.9), (2.6, 5.5, "s"), (-2.6, 4.6, "s"), (-7, 5.3, "s")]
    port = [(3.0, 7.8, .35), (9.3, 7.8, .2), (10.4, 9.35, .25), (3.6, 9.5, .5)]
    bow = lambda x, y: -.035 * np.clip(y - 8.2, 0, 9) ** 2 * 1.6 - .03 * np.clip(7 - y, 0, 9) ** 2
    s.plate(leaf, rim(.9, 1.86, .18, .2, .16, "accent", "second", .1), holes=[circle(*dial, D + .05), port], field=bow, region="leaf", rings=.8)
    # The port: a frame, and the bolt that moves in it.
    s.plate([(2.6, 7.45, .5), (9.6, 7.45, .3), (11.1, 9.55, .3), (3.4, 9.85, .7)], rnd(1.2, 2.02, .14, "metal", 3), holes=[port])
    s.now = "action"
    s.plate([(3.2, 7.9, .2), (9.1, 7.9, .2), (10.1, 9.3, .2), (3.7, 9.4, .4)], rnd(.9, 1.5, .25, "metal", 3))
    for i in range(5): s.plate([(3.9 + i * .62, 8.0), (4.2 + i * .62, 8.0), (4.6 + i * .62, 9.3), (4.3 + i * .62, 9.3)], rnd(1.4, 1.62, .1, "metal", 2))
    s.lathe([(.55, 1.4), (.55, 1.9), (.42, 2.05), (.42, 2.3), (.66, 2.5), (.72, 2.8), (.6, 3.05), (.25, 3.12), (.2, 3.0, "glow"), (0, 3.05, "glow")], (8.5, 8.6, 0), n=20, slot="accent")
    s.now = "body"
    # The clockwork in the window: a deep well, rings that lean, a small sun and planets.
    x, y = dial
    s.lathe([(D + .5, 1.3, "accent"), (D + .5, 2.15, "accent"), (D + .42, 2.34, "accent"), (D + .2, 2.42, "accent"), (D + .05, 2.34, "metal"), (D + .0, 2.1, "metal"), (D - .12, 2.06, "metal"), (D - .16, 1.2, "dark"), (D - .3, .55, "dark"), (D - .5, .5, "second"), (0, .5)], (x, y, 0), n=60)
    for i in range(24):
        a = i * math.tau / 24; r = D + .27; s.ball((x + r * math.cos(a), y + r * math.sin(a), 2.4), .1 if i % 6 else .19, "main" if i % 6 == 0 else "accent", 8 if i % 6 == 0 else 6)
    for i in range(36):
        a = i * math.tau / 36; c, q = math.cos(a), math.sin(a); k = .34 if i % 3 == 0 else .2
        s.tube([(x + c * (D - .5), y + q * (D - .5), .58), (x + c * (D - .5 - k), y + q * (D - .5 - k), .58)], .04, "accent", 4)
    s.plate(star(x, y, 2.0, .42, 4, math.pi / 4, None), slope(.5, .6, .42, .28, "metal", 2), tight=.001)
    s.ring((x, y, 1.45), 2.12, .11, "accent", turned(20, 16), flat=1.9); s.ring((x, y, 1.45), 1.66, .09, "metal", turned(-30, 12), flat=1.6); s.ring((x, y, 1.45), 1.2, .08, "accent", turned(14, -36), flat=1.6)
    s.ball((x, y, 1.45), .66, "glow", 24); s.ring((x, y, 1.45), .7, .07, "accent", turned(64, 20), 32, 6, 1.8)
    for R, T, a, r, c in ((2.12, turned(20, 16), .9, .3, "main"), (2.12, turned(20, 16), 3.9, .2, "metal"), (1.66, turned(-30, 12), 5.3, .24, "second"), (1.2, turned(14, -36), 2.3, .17, "main")):
        p = T @ np.array([R * math.cos(a), R * math.sin(a), 0]); s.ball(p + np.array([x, y, 1.45]), r, c, 14)
    # The long blade of ivory over it all, which starts as a horn behind the window and ends far ahead.
    s.plate([(-14.6, 12.3), (-10, 11.0, "s"), (-5, 11.5, "s"), (2, 11.35, "s"), (12, 10.9, "s"), (23, 10.7, "s"), (34.5, 11.6), (24, 9.3, "s"), (14, 9.45, "s"), (4, 10.25, "s"), (-3.1, 10.9, "s"), (-8.4, 9.5, "s")],
            [(0, .6, "main"), (0, 1.35, "accent"), (0, 1.6, "accent"), (.05, 1.67, "accent"), (.13, 1.67, "accent"), (.17, 1.6, "main"), (.3, 1.7, "main"), (.42, 1.84, "main"), (.52, 2.0, "main"), (.58, 2.0, "accent"), (.64, 1.9, "main"), (.9, 2.1, "main"), (1.2, 2.5, "main")], field=lean(0, 10.6, 0, -.28), region="blade")
    # Feathers of ivory along the barrel. Each lies over the next, and ends in a point.
    fan = [([(15.6, 8.4), (22, 9.9, "s"), (32, 10.1, "s"), (44.5, 9.5), (34, 8.3, "s"), (25, 7.6, "s")], 1.2, 1.15), ([(15.0, 6.6), (20, 8.5, "s"), (29, 8.6, "s"), (40.5, 7.5), (31, 6.6, "s"), (22, 5.7, "s")], 1.6, 1.0), ([(14.9, 4.9), (18, 6.7, "s"), (26, 7.0, "s"), (35.5, 5.6), (27, 5.1, "s"), (20, 4.1, "s")], 1.95, .85)]
    for i, (o, z, h) in enumerate(fan):
        y0 = o[0][1] + 1
        s.plate(o, [(0, z - .55, "accent"), (0, z, "accent"), (.06, z + .07, "accent"), (.15, z + .07, "accent"), (.19, z + .02, "main")] + [(.19 + .42 * t, z + .02 + h * .34 * (t + .8 * (t * t - t)), "main") for t in np.linspace(0, 1, 4)[1:]] + [(.66, z + .02 + h * .34, "accent"), (.72, z + .02 + h * .27, "main")] + [(.72 + .75 * t, z + h * (.27 + .5 * (t + .6 * (t * t - t))), "main") for t in np.linspace(0, 1, 5)[1:]], field=lambda x, y, y0=y0: (x - 16) * -.018 + (y - y0) * .05, back=.0, region=f"feather{i}")
    # Roots of the feathers under a gold clasp with a stone.
    s.plate([(13.6, 9.6, .3), (16.2, 10.1), (17.6, 7.6, "s"), (17.2, 5.0, "s"), (15.6, 3.2), (13.4, 4.9, .4), (14.6, 7.3, "s")], rnd(1.0, 2.36, .2, "accent", 3, more=[(.28, 0, "accent"), (.33, -.16, "second"), (.6, -.1, "second")]), region="clasp")
    s.lathe([(.78, 2.1), (.78, 2.5), (.62, 2.62), (.56, 2.5, "glow"), (.4, 2.72, "glow"), (0, 2.82, "glow")], (15.9, 6.9, 0), n=24, slot="accent")
    # The keel: dark steel with a sharp golden edge, a sickle under the barrel.
    s.plate([(17.2, 5.6), (21, 5.9, "s"), (30, 6.3, "s"), (47.5, 7.0), (39, 4.2, "s"), (31, 3.1, "s"), (23.5, 2.9, "s"), (18.6, 1.5), (18.4, 3.4, "s")], [(0, 0, "accent"), (.5, .42, "accent"), (.56, .5, "metal"), (1.0, .95, "metal"), (1.06, 1.0, "dark"), (1.3, 1.22, "dark"), (1.5, 1.3, "dark")], holes=[], region="keel", field=lambda x, y: np.zeros_like(x))
    s.plate([(20.2, 3.9, "s"), (26, 3.7, "s"), (36.5, 5.2), (28, 4.9, "s")], rim(1.0, 1.42, .1, .1, .12, "accent", "glow", 0, 1))
    # The rail on top.
    s.plate([(-7.6, 10.3, .2), (20, 10.3, .2), (21.6, 10.6, .1), (20.4, 11.15, .2), (-7.4, 11.15, .3)], rnd(0, .95, .16, "dark", 3))
    for i in range(20):
        if not 1 < i < 9: s.plate([(-7 + i * 1.34, 11.0), (-6.25 + i * 1.34, 11.0), (-6.35 + i * 1.34, 11.48), (-6.9 + i * 1.34, 11.48)], rnd(0, .92, .14, "dark", 2))
    # The sight: a ring with horns, and a grain of light in its middle.
    X, Y = .6, 14.4
    s.plate([(-2.4, 11.1, .2), (3.9, 11.1, .2), (2.9, 12.2, .4), (-1.2, 12.3, .5)], rnd(0, 1.15, .22, "metal", 3, more=[(.3, 0, "metal"), (.34, -.06, "dark")]))
    s.screw(.9, 11.65, 1.1, .3)
    s.lathe([(1.5, -1.1), (1.72, -1.2, "accent"), (1.9, -1.0, "accent"), (1.9, -.7, "metal"), (1.78, -.55, "dark"), (1.78, .55, "dark"), (1.9, .7, "accent"), (1.9, 1.0, "accent"), (1.72, 1.2, "accent"), (1.5, 1.1, "dark"), (1.45, 0, "dark"), (1.5, -1.1, "dark")], (X, Y, 0), "x", 48, True)
    for k in (-1, 1):
        t = np.linspace(0, 1, 9); a = -.9 + t * 2.0
        s.tube([(X + k * .2, Y + 2.15 * math.sin(q) + .5 * v * v, 2.15 * math.cos(q)) for q, v in zip(a, t)], np.sin(np.minimum(t * 2.2 + .25, math.pi)) ** .8 * .2 * (1 - t ** 5), "main", 8, 1.6)
    s.lathe([(.5, -3.1), (.62, -3.0), (.42, -2.6), (.42, -1.9), (.6, -1.6), (.6, -1.4)], (X, Y, 0), "y", 20, slot="accent")
    s.ball((X, Y, 0), .07, "glow", 8)
    # The stock: a moon that opens to the front, smooth on its side, around a star.
    M = moon(-21.6, 3.9, 9.9, 4.6, .9, 7.5)
    dome = lambda x, y: -.018 * np.clip(np.hypot(x + 24.5, y - 3.2) - 2, 0, 20) ** 1.35 * .5
    s.plate(M, rnd(0, 1.75, .5, "main", 6, more=[(.2, .04, "main"), (.24, -.02, "accent"), (.42, -.02, "accent"), (.47, -.2, "second"), (.9, -.12, "second"), (1.5, -.08, "second")]), field=dome, region="moon")
    for a, r in ((168, 4.0), (190, 5.2), (212, 3.6)):
        t = math.radians(a); c, q = math.cos(t), math.sin(t); o = np.array([-21.6, 3.9]) + 9.5 * np.array([c, q]); n = np.array([-q, c])
        s.plate([tuple(o + n * 1.25), tuple(o + np.array([c, q]) * r - n * .7), tuple(o - n * 1.3)], slope(0, .05, .62, 1.0, "accent", 3, .4))
    # The bar for the cheek, wrapped in leather, between two golden sleeves.
    rows = []
    for x in np.linspace(-26.5, -9.5, 38):
        w = .05 * math.sin((x * 1.0 + 0) * math.tau / 1.55); rows.append([(x + .55 * math.sin(a), 8.55 + (1.5 + w) * math.cos(a), (1.28 + w) * math.sin(a)) for a in np.linspace(0, math.pi, 15)])
    s.grid(rows, "leather")
    for k in range(9):
        x = -25.8 + k * 1.55
        s.tube([(x + .55 * math.sin(a), 8.55 + 1.5 * math.cos(a), 1.28 * math.sin(a)) for a in np.linspace(0, math.pi, 13)], .07, "accent", 5)
    for x, w in ((-10.9, 1.9), (-27.0, 1.5)):
        s.grid([[(x + d, 8.55 + (1.62 + o) * math.cos(a), (1.4 + o) * math.sin(a)) for a in np.linspace(0, math.pi, 17)] for d, o in ((0, -.3), (0, .0), (.1, .12), (.35, .12), (.45, .02), (w - .45, .02), (w - .35, .12), (w - .1, .12), (w, 0), (w, -.3))], ["accent"] * 4 + ["metal"] + ["accent"] * 4)
    # The star in the moon, on thin rays.
    sx, sy = -18.2, 2.6
    for a, r in ((95, 4.6), (180, 6.0), (250, 5.0)):
        t = math.radians(a); s.tube([(sx, sy, .0), (sx + math.cos(t) * r, sy + math.sin(t) * r, 0)], [.2, .14], "metal", 6)
    s.plate(star(sx, sy, 3.5, .8, 4, 0, None), slope(0, .06, .78, 1.0, "accent", 2), tight=.001); s.plate(star(sx, sy, 2.0, .6, 4, math.pi / 4), slope(0, .05, .58, .7, "metal", 2), tight=.001)
    s.ring((sx, sy, 0), 2.35, .16, "accent"); s.ball((sx, sy, .9), .48, "glow", 16)
    # The handle: leather over a full shape, held by a golden cap with a spur.
    rows = []
    for t in np.linspace(0, 1, 44):
        cx, cy = -.3 - 3.1 * t - .5 * math.sin(t * 3.1), 4.6 - 10.4 * t; w = .05 * math.sin(t * 44); d = 2.25 + .35 * math.sin(t * 5.2 + .6) + .35 * t + w; z = 1.28 + .14 * math.sin(t * 4.4) + w
        rows.append([(cx + d * abs(math.cos(a)) ** .9 * np.sign(math.cos(a)), cy - .22 * d * math.cos(a) * 1.0, z * math.sin(a) ** .8 if 0 < a < math.pi - 1e-6 else 0) for a in np.linspace(0, math.pi, 19)])
    s.grid(np.array(rows), "leather")
    for k in range(7):
        i = 3 + k * 6; s.tube([np.array(q) * (1, 1, 1.0) for q in rows[i]], .07, "accent", 5)
    s.plate([(-7.4, -4.6), (-5.6, -4.9, "s"), (-2, -5.4, "s"), (-.4, -4.9), (-.9, -6.8, .4), (-5.6, -7.3, .8)], rnd(0, 1.5, .5, "accent", 4, more=[(.2, 0, "accent"), (.25, -.1, "second")]), region="cap")
    s.plate([(-5.0, 4.9), (-7.6, 4.4, "s"), (-10.6, 2.0), (-7.2, 2.9, "s"), (-4.6, 2.2)], slope(0, .08, .5, .8, "accent", 4, .5))
    # Screws, in groups.
    for p in ((-6.4, 5.5, 1.46, .34), (5.2, 4.75, 1.46, .34), (18.5, 5.1, 1.46, .34), (8.1, 5.2, 1.46, .26)): s.screw(*p)
    for x, y, z in ((12.2, 7.35, 1.5), (-9.4, 7.7, 1.5)): s.screw(x, y, z, .26, "accent", .2)
    # The magazine: a curved case with ribs, a window full of light, and a blade of ivory along its back.
    s.now = "magazine"
    case = [(9.9, 4.2), (15.4, 4.2), (15.7, -2, "s"), (18.2, -8, "s"), (22.6, -13.6), (15.0, -12.3, .4), (11.6, -6.4, "s"), (10.2, -1, "s")]
    vial = [(12.1, -.4, .4), (13.5, -.4, .4), (14.0, -4.0, "s"), (15.9, -9.1, .3), (14.9, -9.9, .3), (12.6, -4.6, "s")]
    s.plate(case, rnd(0, 1.18, .3, "dark", 4), holes=[vial], region="magazine")
    s.plate(vial, [(0, .55, "glow"), (.3, .75, "glow"), (.5, .8, "glow")]); s.plate(G.Polygon(line(vial)).buffer(.28), rnd(1.0, 1.36, .12, "accent", 3), holes=[vial])
    for i in range(4):
        t = .2 + i * .2; x, y = 12.75 + 2.7 * t ** 1.6, -.4 - 9.3 * t; s.tube([(x - .9, y + .22, 1.05), (x + .95, y - .22, 1.05)], .13, "accent", 6)
    s.plate([(15.2, .4), (16.5, -1.6, "s"), (19.0, -7.2, "s"), (24.6, -14.9), (18.8, -11.6, "s"), (16.0, -6.6, "s"), (14.9, -2.6, "s")], [(0, .3, "accent"), (0, .8, "accent"), (.05, .86, "accent"), (.14, .86, "accent"), (.18, .8, "main"), (.35, .88, "main"), (.55, 1.1, "main"), (.62, 1.1, "accent"), (.68, 1.0, "main"), (.9, 1.12, "main"), (1.2, 1.5, "main")], region="fin")
    s.plate([(14.2, -11.2), (20.2, -12.1, "s"), (23.4, -14.4), (14.6, -13.6, .5)], rnd(0, 1.36, .25, "metal", 3))
    for i in range(3): s.plate([(10.55 + i * .28, -1.6 - i * 1.5, .1), (11.75 + i * .33, -1.8 - i * 1.5, .1), (11.85 + i * .35, -2.3 - i * 1.5, .1), (10.65 + i * .3, -2.1 - i * 1.5, .1)], rnd(1.0, 1.34, .14, "metal", 2))
    s.now = "body"
    return s

lin = lambda h: tuple((int(h[i:i + 2], 16) / 255) ** 2.2 for i in (1, 3, 5))
GOLD = lin("#d9a24a")
PAINTS = dict(main=dict(color=lin("#e9dfca"), coat=.25, gold=GOLD), second=dict(color=lin("#1a2858"), coat=1.0, gold=GOLD), metal=dict(color=lin("#8d93a3"), metal=1.0, gold=GOLD), dark=dict(color=lin("#353a48"), metal=1.0, gold=GOLD), accent=dict(color=GOLD, metal=1.0), glow=dict(color=lin("#ffb454"), light=lin("#ffb050"), shine=7.0), leather=dict(color=lin("#46302d")))

def art():
    """Gold lines laid into the enamel and lines cut into the rest: red is raised, green sunk, blue shines."""
    from PIL import Image, ImageDraw
    from finish import LOW, HIGH
    from shapely import affinity
    K = 84; W, H = int((HIGH[0] - LOW[0]) * K), int((HIGH[1] - LOW[1]) * K); pic = [Image.new("L", (W, H)) for _ in range(3)]
    to = lambda p: [((x - LOW[0]) * K, (HIGH[1] - y) * K) for x, y in p]; rng = np.random.default_rng(7)
    regions = dict(make().regions)
    class Clip:
        """Draws only inside a region, this far from its edge."""
        def __init__(s, region, inside):
            s.q = region.buffer(-inside, join_style="mitre"); s.m = Image.new("L", (W, H)); d = ImageDraw.Draw(s.m)
            for g in (s.q.geoms if hasattr(s.q, "geoms") else [s.q]):
                d.polygon(to(g.exterior.coords), fill=255)
                for h in g.interiors: d.polygon(to(h.coords), fill=0)
            s.new()
        def new(s): s.im = Image.new("L", (W, H)); s.d = ImageDraw.Draw(s.im)
        def line(s, p, w=.07, v=255): s.d.line(to(p), fill=v, width=max(1, round(w * K)), joint="curve")
        def area(s, p, v=255): s.d.polygon(to(p), fill=v)
        def dot(s, x, y, r, v=255): a, b = to([(x - r, y + r), (x + r, y - r)]); s.d.ellipse([*a, *b], fill=v)
        def circle(s, x, y, r, w=.06): s.line(circle(x, y, r, 120) + [(x + r, y)], w)
        def to(s, i): pic[i].paste(Image.fromarray(np.maximum(np.asarray(pic[i]), np.minimum(np.asarray(s.im), np.asarray(s.m))))); s.new()
    def sky(c, x, y, rs, seed):
        """Orbits with planets, rays between them, and stars joined to pictures."""
        r = np.random.default_rng(seed)
        for i, R in enumerate(rs):
            c.circle(x, y, R, .085 if i % 3 == 0 else .045)
            if i % 3 == 0: c.circle(x, y, R + .16, .03)
            n = int(R * 9)
            if i % 2: [c.line([(x + math.cos(a) * R, y + math.sin(a) * R), (x + math.cos(a) * (R + (.28 if k % 5 == 0 else .15)), y + math.sin(a) * (R + (.28 if k % 5 == 0 else .15)))], .035) for k, a in enumerate(np.linspace(0, math.tau, n, endpoint=False))]
            for a in r.uniform(0, math.tau, 3): c.dot(x + math.cos(a) * R, y + math.sin(a) * R, r.uniform(.1, .2))
    def chart(c, box, n, seed):
        r = np.random.default_rng(seed); p = []
        for _ in range(4000):
            q = np.array([r.uniform(box[0], box[2]), r.uniform(box[1], box[3])])
            if c.q.buffer(-.15).contains(G.Point(q)) and all(np.linalg.norm(q - o) > .95 for o in p): p.append(q)
            if len(p) >= n: break
        for i, a in enumerate(p):
            near = sorted(range(len(p)), key=lambda j: np.linalg.norm(p[j] - a))[1:3]
            for j in near[:1 + i % 2]:
                b = p[j]; u = (b - a) / np.linalg.norm(b - a); c.line([a + u * .26, b - u * .26], .035)
            k = r.choice([.2, .28, .42]); c.area(star(*a, k, k * .2, 4, math.pi / 2)); 
        for _ in range(n * 5): q = (r.uniform(box[0], box[2]), r.uniform(box[1], box[3])); c.dot(*q, r.uniform(.02, .045))
    c = Clip(regions["leaf"], .42); sky(c, -3.1, 7.9, [3.7, 4.5, 5.2, 6.4, 7.1, 8.8, 9.6, 11.6], 3); c.to(0)
    c = Clip(regions["leaf"], .5); chart(c, (9, 5, 20, 10.3), 11, 5); c.to(0)
    c = Clip(regions["moon"], 1.1); sky(c, -18.2, 2.6, [8.4, 9.2, 10.4, 11.1, 12.6], 9); c.to(0); chart(c, (-32, -6, -14, 14), 16, 11); c.to(0)
    c = Clip(regions["clasp"], .34); sky(c, 15.9, 6.9, [1.2, 1.6, 2.1, 2.7], 2); c.to(0)
    # Lines cut along the blades, with small moons at their roots.
    for k in ("moon",):
        q = regions[k]; c = Clip(q, .05)
        for d, w in ((.28, .06),):
            e = q.buffer(-d, join_style="mitre", mitre_limit=12)
            for g in (e.geoms if hasattr(e, "geoms") else [e]):
                if not g.is_empty: c.line(list(g.exterior.coords), w)
        c.to(1)
    for k, n in (("feather0", 9), ("feather1", 8), ("feather2", 6)):
        c = Clip(regions[k], .9); x0, y0, x1, y1 = regions[k].bounds
        for i in range(n):
            x = x0 + 4.6 + i * 1.75; col = regions[k].intersection(G.LineString([(x, -20), (x, 20)]))
            if col.is_empty: continue
            y = col.centroid.y; r = .30 - i * .02; c.area(list(G.Point(x, y).buffer(r, 24).difference(G.Point(x + r * .5, y + r * .2).buffer(r * .82, 24)).exterior.coords))
            c.line([(x + .55, y), (x + 1.2, y)], .035); c.dot(x + .88, y, .06)
        c.to(1)
    c = Clip(regions["keel"], 1.6)
    for i in range(26): x = 20 + i * .95; c.line([(x, 2), (x + 1.4, 7)], .05)
    c.to(1)
    # Small signs, screws' marks and seams of the frame.
    c = Clip(regions["frame"], .25)
    for i in range(8):
        x = .6 + i * .42; h = .34
        for _ in range(3): a, b = rng.integers(0, 3, 2), rng.integers(0, 3, 2); c.line([(x + a[0] * .12, 4.5 + a[1] * h / 2), (x + b[0] * .12, 4.5 + b[1] * h / 2)], .04)
    c.line([(7.4, 3.9), (8.2, 5.9)], .06); c.to(1)
    c = Clip(regions["cap"], .5); c.area(star(-3.9, -6.05, .75, .16, 4, math.pi / 2)); c.to(0)
    c = Clip(regions["magazine"], .5)
    for i in range(3): c.line([(10.0, -1.5 - i * 3.1), (20, -3.8 - i * 3.1)], .06)
    c.to(1)
    from PIL import ImageFilter
    return np.dstack([np.asarray(p.filter(ImageFilter.GaussianBlur(1.0)), np.float32) / 255 for p in pic])

if __name__ == "__main__":
    v, f, c, p = make().done(); print(len(f) * 2, "triangles;", {k: int((p == k).sum()) * 2 for k in set(p)}, v.min(0), v.max(0))
