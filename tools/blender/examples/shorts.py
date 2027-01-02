"""Wide shorts with pockets and a striped side: legs that fall from a waistband."""
from clothes import *
p = Piece("Wide shorts with a drawstring and big side pockets", replaces="bottom", color="#3c4a63", detail="#e9dcc0")
legs = [leg(s, loose=.030, start=.93, end=.50, hem=.088, rows=36, around=56) for s in (1, -1)]
fall(legs, stiff=16, calm=3)
# The band sits on the hips, over the upper ends of both legs, and closes the middle.
band = wrap([((0, 1.045, 0), .124, .104), ((0, 1.02, 0), .130, .110), ((0, .97, -.002), .146, .122), ((0, .91, -.004), .156, .130), ((0, .86, -.004), .150, .124), ((0, .825, -.002), .100, .100), ((0, .80, 0), .030, .060)], rows=22, around=72)
p.sew(band, (0, 0, 1, .30), on="body", folds=0, inside=0)
p.sew(legs[0], (0, .32, .49, .98), on="left leg"); p.sew(legs[1], (.51, .32, 1, .98), on="right leg")
p.line(band, [(0, .17), (1, .17)], wide=.0022)
for u in np.arange(.01, 1, .02): p.line(band, [(u, .02), (u, .16)], wide=.0008, strength=.5)
p.line(band, [(0, .17), (0, 1)], wide=.0018); p.line(band, [(1, .17), (1, 1)], wide=.0018)
for u in (.02, .98): p.detail(band, [(u, .10), (u + (.02 if u < .5 else -.02), .42)], wide=.0045)
# Her left leg has its outer side at u = 0.25, the right one at 0.75.
for n, u in ((legs[0], .25), (legs[1], .75)):
    p.pocket(n, u - .12, u + .12, .42, .74, high=.011); p.pocket(n, u - .13, u + .13, .39, .50, high=.014)
    p.detail(n, [(u - .11, .485), (u + .11, .485)], wide=.0010, dashed=.005); p.line(n, [(0, .955), (1, .955)], wide=.0015)
    p.detail(n, [(0, .965), (1, .965)], wide=.0009, dashed=.005)
p.save()
