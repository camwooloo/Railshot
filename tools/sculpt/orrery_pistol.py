"""Night Orrery's pistol: a slide like the wing of a bird under a small clockwork."""
from kit import *

def make():
    s = Sculpt(); pistol(s, frame="metal", slide="dark"); sights(s, base=8.9); clip(s); wrap(s, 4.3, 9.6, wires=6)
    s.now = "action"; bow = lambda x, y: -.05 * np.clip(y - 7.6, 0, 9) ** 2
    dial, D = (-2.2, 7.35), 1.28
    s.plate([(-7.0, 6.2), (-5.4, 8.9, "s"), (-1.5, 8.95, "s"), (2.1, 8.5), (1.7, 7.5, "s"), (2.6, 6.9), (6.2, 6.9, "s"), (9.2, 6.3), (4, 6.05, "s")], rim(.8, 1.44, .12, .13, .12, "accent", "second", .06, 4, .2), holes=[circle(*dial, D + .03)], field=bow, region="leaf")
    x, y = dial
    s.lathe([(D + .28, 1.0, "accent"), (D + .28, 1.58, "accent"), (D + .2, 1.7, "accent"), (D + .02, 1.64, "metal"), (D - .06, 1.5, "metal"), (D - .1, .8, "dark"), (D - .25, .45, "second"), (0, .42)], (x, y, 0), n=44)
    for i in range(12): a = i * math.tau / 12; s.ball((x + (D + .14) * math.cos(a), y + (D + .14) * math.sin(a), 1.68), .075 if i % 3 else .12, "accent" if i % 3 else "main", 6)
    s.ring((x, y, .98), .98, .065, "accent", turned(24, 18), 32, 6, 1.8); s.ring((x, y, .98), .68, .055, "metal", turned(-32, 12), 28, 6, 1.6); s.ball((x, y, .98), .36, "glow", 18)
    for R, T, a, r, c in ((.98, turned(24, 18), .9, .17, "main"), (.68, turned(-32, 12), 4.1, .12, "second")): s.ball(T @ np.array([R * math.cos(a), R * math.sin(a), 0]) + np.array([x, y, .98]), r, c, 10)
    # The spine with its horn at the back, and feathers that reach past the muzzle.
    s.plate([(-9.6, 9.9), (-6.6, 8.5, "s"), (-3, 9.0, "s"), (2, 8.85, "s"), (8, 8.95, "s"), (15.6, 9.5), (9, 8.1, "s"), (4, 8.15, "s"), (-2, 8.55, "s"), (-5.6, 7.5, "s")], blade(.3, 1.2, .5, .6, steps=4), field=lean(0, 8.4, 0, -.32), region="spine")
    for i, (o, z) in enumerate([([(5.6, 7.9), (9, 8.5, "s"), (13, 8.2, "s"), (17.6, 7.2), (12.6, 7.1, "s"), (8.4, 6.9, "s")], 1.15), ([(5.2, 6.5), (8.4, 7.5, "s"), (11.6, 7.2, "s"), (15.4, 6.0), (11, 6.1, "s"), (7.6, 5.7, "s")], 1.35)]):
        s.plate(o, blade(z - .6, z, .62, .8, steps=4), field=lambda x, y: (x - 6) * -.022, region=f"feather{i}")
    s.plate([(4.6, 8.3, .2), (6.2, 8.5), (7.2, 7.1, "s"), (6.6, 5.9), (5.2, 6.2, .3), (5.7, 7.2, "s")], rnd(.9, 1.78, .15, "accent", 3, more=[(.2, 0, "accent"), (.24, -.1, "second")]), region="clasp"); s.lathe([(.36, 1.6), (.36, 1.86), (.28, 1.92), (.24, 1.86, "glow"), (0, 2.02, "glow")], (6.2, 7.25, 0), n=18, slot="accent")
    slotted(s, (-5.9, 6.35), 1.0, 3, .5, (.3, 1.1), .24, "accent", .55)
    s.now = "body"
    # A sickle below the barrel, as the keel of the rifle.
    s.plate([(6.2, 4.6), (9, 5.1, "s"), (15.9, 5.8), (12.4, 3.7, "s"), (8.6, 2.9, "s"), (7.0, 1.7), (7.0, 3.2, "s")], [(0, 0, "accent"), (.4, .5, "accent"), (.45, .56, "metal"), (.9, 1.3, "metal"), (.95, 1.42, "dark"), (1.3, 1.5, "dark")], region="keel")
    s.plate([(8.2, 4.4, "s"), (10.4, 4.2, "s"), (13.0, 5.0), (10.6, 4.95, "s")], rim(1.25, 1.62, .07, .07, .1, "accent", "glow", 0, 1))
    s.plate([(-3.9, 4.9), (-6.4, 5.6, "s"), (-9.4, 5.2), (-6.8, 4.1, "s"), (-4.4, 2.7)], slope(0, .1, .5, .8, "accent", 4, .5))
    for p in ((-3.0, 5.0, 1.24, .28), (3.4, 4.9, 1.24, .28), (.2, 4.7, 1.24, .2)): s.screw(*p)
    # The cap of the handle moves with the magazine.
    s.now = "magazine"
    s.plate([(-6.9, -5.0), (-5.0, -5.3, "s"), (-2, -5.7, "s"), (.3, -5.3), (-.2, -7.0, .4), (-4.6, -7.7, .6)], rnd(0, 1.52, .4, "accent", 4, more=[(.16, 0, "accent"), (.2, -.1, "second")]), region="cap")
    s.now = "body"; return s

PAINTS = paints("#d8c9aa", "#111c44", "#8d93a3", "#353a48", "#d9a24a", "#ffb454")
def art():
    p = Pen(make()); p.on("leaf", .32).sky(-2.2, 7.35, [1.95, 2.4, 2.8, 3.5, 3.9, 4.8, 5.3, 6.4]).put(0); p.on("leaf", .36).chart(7, .8, .7).put(0)
    p.on("cap", .35).area(star(-3.4, -6.35, .6, .13, 4, math.pi / 2)).put(0)
    for k, n in (("feather0", 5), ("feather1", 4)):
        p.on(k, .5)
        for i in range(n):
            x = p.q.bounds[0] + 1.6 + i * 1.25; c = p.q.intersection(G.LineString([(x, -20), (x, 20)]))
            if not c.is_empty: y = c.centroid.y; p.area(list(G.Point(x, y).buffer(.2).difference(G.Point(x + .1, y + .04).buffer(.165)).exterior.coords)); p.line([(x + .36, y), (x + .8, y)], .035)
        p.put(1)
    p.on("frame", .2).signs(4.3, 4.3, 7).line([(-2, 3.9), (-1.2, 6)], .06).line([(6.4, 3.9), (7, 6)], .06).put(1); p.on("keel", 1.0)
    for i in range(20): p.line([(6 + i * .6, 1), (7.2 + i * .6, 7)], .045)
    p.put(1); return p.done()
