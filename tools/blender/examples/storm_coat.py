"""A long coat that is open in front, over a dark roll-neck: a lining in another colour, a hood, belts with buckles, and tails that swing."""
from clothes import *
p = Piece("A long open coat with a hood and straps over a dark roll-neck", replaces="top", color="#8f98a8", detail="#c8472f", trim="#2a2a33", size=2048)
body = coat(loose=.046, hem=.36, flare=.19, open=.10, waist=1.06, folds=.010, rows=48, around=76)
left, right = sleeve(1, loose=.040, cuff=.034, rows=26, around=32), sleeve(-1, loose=.040, cuff=.034, rows=26, around=32)
fall([body], long=1.03, stiff=8, frames=34, calm=2); fall([left, right], long=1.13, stiff=5, frames=34, calm=1)
p.sew(body, (0, 0, .70, .60), on="body", inside=1, lining="detail", swing=dict(top=.52, across=9, steps=3, stiff=26, thick=.06, legs=.9))
p.sew(left, (.72, 0, .985, .29), on="left arm"); p.sew(right, (.72, .30, .985, .59), on="right arm")
# What is worn below it.
knit = torso(loose=.006, hem=.93, rows=22, around=40); p.sew(knit, (0, .62, .30, .80), on="body", folds=0, inside=0, colour="trim")
neck = wrap([((0, 1.395, -.010), .050, .050), ((0, 1.385, -.010), .055, .055), ((0, 1.345, -.014), .058, .058), ((0, 1.315, -.014), .085, .070)], rows=10, around=32); p.sew(neck, (.32, .62, .60, .70), on="chest", folds=0, inside=0, colour="trim")
h = hood(1.15, rows=11, around=36); p.sew(h, (.32, .72, .60, .82), on="chest", folds=0, inside=0); p.line(h, [(0, .25), (1, .25)], wide=.0012); p.line(h, [(.5, 0), (.5, 1)], wide=.0012)
# A belt that is left open, two straps on each arm, and a strap over the chest.
spot = iter([(.62 + .037 * (i % 10), .61 + .055 * (i // 10)) for i in range(40)])
def put(net, on, colour="trim"):
    x, y = next(spot); p.sew(net, (x, y, x + .034, y + .05), on=on, folds=0, inside=0, colour=colour)
    p.line(net, [(.78, 0), (.78, 1)], wide=.0006); p.line(net, [(.97, 0), (.97, 1)], wide=.0006)
v = .492
for a, b in ((.985, .52), (.015, .48)):
    s = strap(body, [(a, v), (b, v)], wide=.030, off=.004, rows=30); put(s, body)
for arm_, side in ((left, 1), (right, -1)):
    for at in (.33, .80):
        s = strap(arm_, [(0, at), (1, at)], wide=.022, off=.003, rows=20); put(s, arm_); b = buckle(arm_, .25 if side > 0 else .75, at, .026, .030, .0026, .008); put(b, arm_, "detail")
for u in (.10, .90): b = buckle(body, u, v, .040, .042, .0034, .009); put(b, body, "detail")
# Ends of the belt that hang down at the sides.
for s, u in ((1, .10), (-1, .90)):
    a = body.at(body.pos, v, u) + np.array([s * .004, 0, .010]); e = band([a, a + [s * .010, -.10, .035], a + [s * .022, -.21, .060], a + [s * .030, -.33, .085]], (s * .3, 0, 1), .026, .004, rows=18)
    x, y = next(spot); p.sew(e, (x, y, x + .034, y + .05), on="hips", folds=0, inside=0, colour="trim", swing=dict(top=.05, across=1, steps=3, stiff=12, thick=.02))
# Flaps of the pockets, a yoke over the shoulders, seams and stitches.
for u0, u1 in ((.16, .27), (.73, .84)): p.pocket(body, u0, u1, .60, .71, high=.010)
for u0, u1 in ((.08, .17), (.83, .92)): p.pocket(body, u0, u1, .17, .225, high=.007)
p.pocket(body, .30, .70, .06, .235, high=.009)
for u in (.012, .988): p.line(body, [(u, .04), (u, 1)], wide=.0011)
for u in (.030, .970): p.detail(body, [(u, .05), (u, .985)], wide=.0008, dashed=.006)
p.line(body, [(0, .982), (1, .982)], wide=.0011); p.detail(body, [(.02, .970), (.98, .970)], wide=.0008, dashed=.006)
p.line(body, [(.5, .10), (.5, .49)], wide=.0011); p.line(body, [(.16, .21), (.5, .25), (.84, .21)], wide=.0011)
for n in (left, right): p.line(n, [(0, .90), (1, .90)], wide=.0011); p.line(n, [(.5, .1), (.5, .9)], wide=.0009)
p.save()
