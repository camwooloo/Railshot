"""A pleated skirt with a longer panel on one side, two belts and tights: everything below the belts swings."""
from clothes import *
p = Piece("A pleated skirt with a long side panel and two belts over tights", replaces="bottom", color="#4a1f2c", detail="#e2b45c", trim="#1f1e26", size=2048)
def drape(y0, y1, size, open=None, pleats=26, deep=.011, rows=18, around=104, out=0.0):
    """A cone of pleats. y1(a) is the height of the hem at every angle."""
    t = np.linspace(0, 1, rows)[:, None]; u = np.linspace(0, 1, around, endpoint=open is not None)[None]; a = (u if open is None else open[0] + (open[1] - open[0]) * u) * math.tau
    saw = (u * pleats) % 1; k = np.where(saw < .75, saw / .75, (1 - saw) / .25); big = .106 + out + size * t ** .9 + deep * (k - .3) * smooth(.12, .4, t); dep = .086 + out + size * .92 * t ** .9 + deep * (k - .3) * smooth(.12, .4, t)
    return Net(np.stack([np.sin(a) * big, y0 + (y1(a) - y0) * t, -.003 + np.cos(a) * dep], -1), open is None)
skirt = drape(1.055, lambda a: .635 + .02 * np.cos(a), .115); p.sew(skirt, (0, 0, .985, .22), on="hips", folds=0, inside=1, lining="trim", swing=dict(top=.18, across=10, steps=2, stiff=16, thick=.035, legs=.75))
for i in range(26): p.line(skirt, [(i / 26 + .0285, .08), (i / 26 + .0285, 1)], wide=.0009); p.line(skirt, [(i / 26, .08), (i / 26, 1)], wide=.0005, strength=.6)
for v in (.90, .94): p.detail(skirt, [(0, v), (1, v)], wide=.0016)
# The long panel on her left, from the front to the back.
side = drape(1.058, lambda a: .36 - .10 * np.sin(a - .25), .155, open=(.07, .47), pleats=7, deep=.013, rows=22, around=36, out=.008); p.sew(side, (0, .24, .40, .50), on="hips", folds=0, inside=1, lining="detail", swing=dict(top=.14, across=4, steps=3, stiff=16, thick=.06, legs=.75))
p.line(side, [(.01, 0), (.01, 1)], wide=.0011); p.line(side, [(.99, 0), (.99, 1)], wide=.0011); p.line(side, [(0, .985), (1, .985)], wide=.0011)
p.detail(side, [(.035, .0), (.035, .955), (.965, .955), (.965, 0)], wide=.0020)
for i in range(1, 7): p.line(side, [(i / 7, .1), (i / 7, .93)], wide=.0008)
# Belts: one that sits, and one that hangs aslant.
waist = wrap([((0, 1.070, -.003), .112, .093), ((0, 1.066, -.003), .121, .101), ((0, 1.030, -.003), .126, .106), ((0, 1.026, -.003), .117, .097)], rows=6, around=44); p.sew(waist, (0, .52, .60, .56), on="hips", folds=0, inside=0, colour="trim"); p.line(waist, [(0, .30), (1, .30)], wide=.0007); p.line(waist, [(0, .70), (1, .70)], wide=.0007)
a = np.linspace(0, math.tau, 45); ring = np.stack([np.sin(a) * .160, .955 - .030 * np.sin(a + .5), -.003 + np.cos(a) * .142], -1); low = band(ring, np.stack([np.sin(a), .25 + 0 * a, np.cos(a)], -1), .026, .005); p.sew(low, (0, .58, .10, .96), on="hips", folds=0, inside=0, colour="trim"); p.detail(low, [(.80, 0), (.80, 1)], wide=.0007, dashed=.005); p.detail(low, [(.95, 0), (.95, 1)], wide=.0007, dashed=.005)
b = buckle(waist, .0, .5, .050, .046, .0038, .006); p.sew(b, (.12, .58, .17, .66), on=waist, folds=0, inside=0, colour="detail")
at = lambda q: np.array([math.sin(q) * .160, .955 - .030 * math.sin(q + .5), -.003 + math.cos(q) * .142])
frame = cord([at(.5) + np.array([x * .88, y, -x * .42 + .007]) for x, y in ((-.020, -.020), (-.020, .020), (.020, .020), (.020, -.020), (-.020, -.020))], .0032); p.sew(frame, (.18, .58, .23, .66), on="hips", folds=0, inside=0, colour="detail")
tail = band([at(.62) + np.array([0, 0, .006]), at(.62) + np.array([.014, -.09, .026]), at(.62) + np.array([.024, -.20, .046])], (.4, 0, 1), .024, .004, rows=12); p.sew(tail, (.12, .68, .17, .80), on="hips", folds=0, inside=0, colour="trim", swing=dict(top=.05, across=1, steps=2, stiff=14, thick=.03))
# Tights, closed at the hips below the skirt.
for s, r in ((1, (.26, .58, .50, .96)), (-1, (.52, .58, .76, .96))): p.sew(leg(s, loose=.008, start=.96, end=.085, rows=30, around=26), r, on="left leg" if s > 0 else "right leg", folds=0, inside=0, colour="trim")
p.sew(wrap([((0, 1.05, -.003), .108, .088), ((0, .97, -.004), .124, .099), ((0, .91, -.006), .134, .105), ((0, .86, -.004), .112, .094), ((0, .835, 0), .03, .05)], rows=10, around=28), (.78, .58, .98, .70), on="hips", folds=0, inside=0, colour="trim")
p.save()
