"""A knitted hat with a wide turned-up edge: a shape without any falling cloth."""
from clothes import *
p = Piece("A knitted hat with a turned-up edge", replaces="head", color="#c8553d", detail="#f4e9d4", size=512)
# Her head has its middle at (0, 1.533, -0.012), and is 0.09 wide, 0.12 high and 0.11 deep to each side. Hair needs about 0.02 more.
at = lambda y, w, d, z=-.016: ((0, y, z), w, d)
hat = wrap([at(1.560, .116, .134), at(1.60, .118, .136), at(1.645, .108, .124, -.020), at(1.685, .080, .092, -.028), at(1.710, .042, .048, -.036), at(1.716, .0004, .0004, -.038)], rows=22, around=64,
           wave=lambda u, v: .0012 * np.cos(u * math.tau * 32) * smooth(1, .7, v))
edge = wrap([at(1.606, .117, .135), at(1.610, .123, .141), at(1.602, .127, .145), at(1.575, .128, .146), at(1.553, .127, .145), at(1.547, .122, .140), at(1.552, .114, .132)], rows=18, around=64,
            wave=lambda u, v: .0014 * np.cos(u * math.tau * 32))
p.sew(hat, (0, 0, 1, .5), on="head", folds=0, inside=0); p.sew(edge, (0, .52, 1, 1), on="head", folds=0, inside=0)
for k in range(32):
    u = (k + .5) / 32; p.line(hat, [(u, 0), (u, .85)], wide=.003, strength=.55); (u < .03 or u > .10) and p.line(edge, [(u, .15), (u, .8)], wide=.004, strength=.7)
p.line(edge, [(0, .05), (1, .05)], wide=.005)
# A small label in the second colour, a little to her left.
p.pocket(edge, .03, .10, .34, .60, high=.003, line=False); p.detail(edge, [(.03, .34), (.10, .34), (.10, .60), (.03, .60)], fill=True, wide=.001)
p.save()
