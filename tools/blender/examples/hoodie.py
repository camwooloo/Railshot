"""A hooded jumper with a pouch in front: cloth that falls, pockets, seams and a print."""
from clothes import *
p = Piece("An oversized hooded jumper with a pouch in front", replaces="top", color="#8d3b46", detail="#f2e6d0")
chest = torso(loose=.034, hem=.93, band=True, rows=44, around=72)
left, right = sleeve(1, loose=.030, cuff=.030), sleeve(-1, loose=.030, cuff=.030)
fall([chest, left, right], long=1.14, stiff=4, calm=1)
p.sew(chest, (0, 0, 1, .50), on="body"); p.sew(left, (0, .52, .49, .78), on="left arm"); p.sew(right, (.51, .52, 1, .78), on="right arm")
# The hood lies on the back: a thick roll around the neck that is deepest behind.
a = np.linspace(0, math.tau, 48, endpoint=False); back = (1 - np.cos(a)) / 2
ring = np.stack([np.sin(a) * (.082 + .030 * back), 1.338 - .022 * (1 - back) - .010 * back, -.014 + np.cos(a) * (.070 + .050 * back)], -1); t = np.linspace(0, math.tau, 15)
way = np.stack([np.sin(a), 0 * a, np.cos(a)], -1); thick = .016 + .024 * back
hood = Net(np.stack([ring + way * (np.sin(q) * thick)[:, None] + np.array([0, 1, 0]) * (np.cos(q) * thick * (.9 + .5 * back))[:, None] for q in t]))
p.sew(hood, (0, .80, .80, .98), on="chest", folds=0, inside=0)
p.line(hood, [(0, .25), (1, .25)]); p.line(hood, [(.5, 0), (.5, 1)])
# A pouch with slanted openings, in two halves, because the front is where u begins and ends.
for u0, u1 in ((0, .115), (.885, 1)): p.pocket(chest, u0, u1, .60, .84, high=.010, line=False)
for s in (1, -1):
    q = lambda l: [((s * u) % 1.0001 if u else (0 if s > 0 else 1), v) for u, v in l]
    p.line(chest, q([(0, .60), (.07, .60), (.115, .72), (.115, .84), (0, .84)]), wide=.0024); p.detail(chest, q([(0, .615), (.066, .615), (.108, .725)]), wide=.0009, dashed=.005)
for n in (chest, left, right):
    v = .925 if n is chest else .90; p.line(n, [(0, v), (1, v)], wide=.0018)
    for u in np.arange(.01, 1, .025 if n is chest else .05): p.line(n, [(u, v), (u, 1)], wide=.0009, strength=.5)
for u in (.25, .75): p.line(chest, [(u, .30), (u, .92)], wide=.0013, strength=.8)
p.save()
