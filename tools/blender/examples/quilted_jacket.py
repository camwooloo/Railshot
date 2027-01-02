"""A short, thick jacket in quilted rolls that goes over into another colour: a high collar, a zip, and two ribbons that fly behind it."""
from clothes import *
p = Piece("A short quilted jacket with a high collar and two long ribbons behind", replaces="top", color="#2b2f52", detail="#35c9c0", trim="#1c1c24", size=2048)
roll = lambda n, high: lambda u, v: high * np.sqrt(np.abs(np.sin(v * n * math.pi))) + .003 * np.sin(u * 37.7 + np.floor(v * n) * 2) * np.abs(np.sin(v * n * math.pi))
body = torso(loose=.034, top=1.325, hem=1.005, rows=50, around=60, wave=roll(5, .018))
left, right = [sleeve(s, loose=.036, end=.41, rows=54, around=34, wave=lambda u, v: roll(8, .016)(u, v) * smooth(.12, .27, v)) for s in (1, -1)]
p.sew(body, (0, 0, .70, .42), on="body", folds=.5, inside=.08, lining="trim"); p.sew(left, (.72, 0, .985, .42), on="left arm", folds=.5); p.sew(right, (0, .44, .27, .86), on="right arm", folds=.5)
p.fade(body, .45, 1.0); p.fade(left, .40, .95); p.fade(right, .40, .95)
# Stitches between the rolls.
for n, k in ((body, 5), (left, 8), (right, 8)):
    for i in range(1, k): p.line(n, [(0, i / k), (1, i / k)], wide=.0011)
# Tight bands at the hem and the wrists.
hem = wrap([((0, 1.012, 0), .140, .122), ((0, .990, 0), .137, .117), ((0, .962, 0), .139, .117)], rows=5, around=48); p.sew(hem, (.30, .45, .70, .50), on="body", folds=0, inside=0, colour="trim")
for s, side in ((1, "left arm"), (-1, "right arm")):
    c = wrap([(arm(s, .400), .037, .039), (arm(s, .425), .031, .033), (arm(s, .455), .032, .034)], rows=5, around=24); p.sew(c, (.30 if s > 0 else .51, .52, .49 if s > 0 else .70, .57), on=side, folds=0, inside=0, colour="trim")
# The collar stands up to the chin, open in front, in two rolls.
t = np.linspace(0, 1, 14)[:, None]; a = (.035 + .93 * np.linspace(0, 1, 40)[None]) * math.tau; up = np.where(t < .8, t / .8, 1 - (t - .8) / .2 * .5); thick = .012 * np.sqrt(np.abs(np.sin(t / .8 * 2 * math.pi))) * (t < .8) - .016 * (t >= .8)
w, d = .088 - .004 * up, .078 + .004 * up; collar = Net(np.stack([np.sin(a) * (w + thick), 1.300 + .102 * up - .020 * up * (1 + np.cos(a)) / 2 + 0 * a, -.012 + np.cos(a) * (d + thick)], -1), False)
p.sew(collar, (.30, .60, .70, .72), on="chest", folds=0, inside=0); p.line(collar, [(0, .4), (1, .4)], wide=.0011); p.line(collar, [(0, .8), (1, .8)], wide=.0011)
# The zip, with a ring on it.
z = np.linspace(.03, .97, 10); s = strap(body, [(.0, .02), (.0, .98)], wide=.016, thick=.004, off=.006, rows=40); p.sew(s, (.30, .74, .34, .96), on=body, folds=0, inside=0, colour="trim")
for v in np.arange(.02, .98, .03): p.detail(s, [(.82, v), (.93, v)], wide=.0009)
b = buckle(body, 0, .12, .020, .034, .0026, .014); p.sew(b, (.35, .74, .40, .80), on=body, folds=0, inside=0, colour="detail")
# Two ribbons behind, and the patch that they hang on.
p.pocket(body, .40, .60, .62, .80, high=.010, line=True)
for s in (1, -1):
    q = np.array([(s * .035, 1.07, -.135), (s * .050, .93, -.175), (s * .065, .74, -.20), (s * .080, .52, -.215)]); e = band(q, (0, .1, -1), (.040, .044, .050, .058), .003, rows=26)
    x = .42 if s > 0 else .50; p.sew(e, (x, .74, x + .07, .96), on="chest", folds=0, inside=0, colour="detail", swing=dict(top=.03, across=1, steps=4, on="Spine", stiff=9, thick=.02)); p.line(e, [(.79, 0), (.79, 1)], wide=.0010); p.line(e, [(.96, 0), (.96, 1)], wide=.0010)
    for v in (.90, .94): p.trim(e, [(.75, v), (1, v)], wide=.0030)
p.save()
