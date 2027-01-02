"""Night Orrery's knife: a young moon with the night sky in it, and a sun where it meets the handle."""
from kit import *

def make():
    s = Sculpt(); knife(s, ring="accent")
    # The blade in layers: a hollow ground edge of bright steel, a golden line, and the sky sunk into it.
    edge = [(4.6, 1.9), (7.5, 3.3, "s"), (12, 3.9, "s"), (17, 4.6, "s"), (25.6, 9.0), (22.6, 2.4, "s"), (17.5, -1.4, "s"), (12, -2.7, "s"), (8.6, -2.3, "s"), (7.0, -4.4), (5.4, -2.6, "s")]
    s.plate(edge, slope(0, .03, 1.25, .42, "metal", 6, .9, .03, more=[(.0, .05, "accent"), (.05, .1, "accent"), (.14, .1, "accent"), (.18, .02, "second"), (.6, .05, "second"), (1.2, .08, "second")]), region="sky")
    # A spine of ivory and gold, which breaks into points like the edge of a feather.
    s.plate([(3.6, 2.6), (6.4, 4.9), (8.2, 3.9, "s"), (10.8, 5.5), (12.6, 4.5, "s"), (15.4, 6.3), (17.4, 5.3, "s"), (26.4, 9.5), (18, 3.9, "s"), (12, 3.0, "s"), (7.4, 2.4, "s"), (5.0, .9)], blade(0, .36, .42, .55, steps=4), region="spine")
    # The guard: a crescent that holds a turning sun.
    M = moon(5.0, .1, 3.5, 1.9, .2, 2.9); s.plate(M, rnd(0, 1.15, .3, "main", 5, more=[(.1, .03, "main"), (.14, -.02, "accent"), (.24, -.02, "accent"), (.28, -.12, "second")]), region="guard")
    s.lathe([(1.55, .3, "accent"), (1.55, .92, "accent"), (1.45, 1.04, "accent"), (1.25, .98, "metal"), (1.18, .6, "dark"), (1.0, .42, "second"), (0, .42)], (6.3, .3, 0), n=40)
    s.ring((6.3, .3, .8), .88, .06, "accent", turned(26, 20), 30, 6, 1.7); s.ring((6.3, .3, .8), .6, .05, "metal", turned(-30, 10), 26, 6, 1.6); s.ball((6.3, .3, .8), .34, "glow", 18); s.ball(turned(26, 20) @ np.array([.55, .69, 0]) + np.array([6.3, .3, .8]), .15, "main", 10)
    for i in range(8): a = i * math.tau / 8 + .2; s.plate(star(6.3 + 1.9 * math.cos(a), .3 + 1.9 * math.sin(a), .4, .12, 2, a), slope(.3, .7, .1, .2, "accent", 1), tight=.001)
    # A star in the ring.
    s.plate(star(-7.4, -.1, 1.75, .38, 4, math.pi / 4), slope(0, .05, .36, .42, "accent", 2), tight=.001); s.ball((-7.4, -.1, .36), .24, "glow", 12)
    for a in (110, 180, 250): t = math.radians(a); c = np.array([math.cos(t), math.sin(t)]); n = np.array([-c[1], c[0]]); o = np.array([-7.4, -.1]) + c * 2.1; s.plate([tuple(o + n * .6), tuple(o + c * 1.9 - n * .3), tuple(o - n * .6)], slope(0, .04, .3, .4, "accent", 3, .4))
    return s

PAINTS = paints("#d8c9aa", "#111c44", "#8d93a3", "#353a48", "#d9a24a", "#ffb454")
def art():
    p = Pen(make(), 4); p.on("sky", 1.62).sky(6.3, .3, [3.4, 4.1, 5.0, 6.6, 7.3, 9.2, 10.1, 12.4]).put(0); p.on("sky", 1.75).chart(11, 1.0, .9).put(0)
    p.on("sky", .0)
    for i in range(5): p.smooth([(7 + i * 3.2, -3.4 + i * .5), (8 + i * 3.4, -2 + i * .5), (9.6 + i * 3.4, -1.2 + i * .75)], .03)
    p.put(1); return p.done()
