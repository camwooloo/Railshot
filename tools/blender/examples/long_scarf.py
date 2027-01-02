"""A thick scarf in two turns around the neck, with two long ends that fly behind."""
from clothes import *
p = Piece("A thick scarf with two long ends that fly behind", replaces="nothing", color="#b8392f", detail="#f0e2c8", trim="#5a1a1c", size=1024)
def turn(y, w, d, thick, lean, phase):
    a = np.linspace(0, math.tau, 56, endpoint=False); mid = np.stack([np.sin(a) * w, y + lean * np.cos(a) + .006 * np.sin(a * 2 + phase), -.012 + np.cos(a) * d], -1); way = np.stack([np.sin(a), 0 * a, np.cos(a)], -1)
    return Net(np.stack([mid + way * (np.cos(q) * thick * (1 + .16 * np.sin(a * 5 + phase + q)))[:, None] + np.array([0, 1, 0]) * (np.sin(q) * thick * 1.35 * (1 + .12 * np.sin(a * 7 + phase * 2)))[:, None] for q in np.linspace(0, math.tau, 13)]))
for i, n in enumerate((turn(1.325, .100, .096, .027, -.012, .4), turn(1.362, .086, .084, .024, -.006, 2.1))):
    p.sew(n, (0, .01 + i * .17, 1, .16 + i * .17), on="chest" if i == 0 else "Neck", folds=0, inside=0)
    for v in (.1, .22, .34, .8, .92): p.line(n, [(u, v + .03 * math.sin(u * 12.6 + v * 9 + i)) for u in np.linspace(0, 1, 40)], wide=.0016, strength=.75)
for k, (x, far) in enumerate(((.055, .50), (-.015, .62))):
    q = [(x, 1.335, -.085), (x * 1.1, 1.285, -.150), (x * 1.3, 1.335 - far * .5, -.185), (x * 1.5, 1.335 - far, -.205)]; e = band(q, (0, .15, -1), (.050, .085, .095, .100), .007, rows=34)
    r = (.02 + k * .5, .36, .46 + k * .5, .97); p.sew(e, r, on="chest", folds=0, inside=0, swing=dict(top=.10, across=1, steps=5, on="Chest", stiff=8, thick=.03))
    for v0, v1 in ((.70, .735), (.76, .775), (.80, .835)): p.detail(e, [(0, v0), (1, v0), (1, v1), (0, v1)], fill=True)
    for u in np.arange(.02, 1, .035): p.line(e, [(u, .93), (u, 1)], wide=.0022)
    p.line(e, [(0, .925), (1, .925)], wide=.0020)
    for u in (.80, .86, .92): p.line(e, [(u, .05), (u + .01, .45)], wide=.0016, strength=.7)
p.save()
