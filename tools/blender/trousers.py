"""Wide cargo trousers that fall in real folds. Blender's cloth does the folds, this file the cut."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import math, time, numpy as np
import body as B
from body import smooth, curve

AROUND, GUSSET, UP, DOWN = 104, 12, 22, 88   # round the hips, through the crotch, rows of hips and of a leg
HALF = AROUND // 2
RING = HALF + GUSSET                            # round a leg
TOP, FORK = 1.040, .815

def cut(wide=1.0, long=float(os.environ.get('LONG', 1.20))):
    """Gives positions, faces, and for each corner its place: (part 0 hips 1 left 2 right, u, v)."""
    pos, faces, place = [], [], []
    hx = lambda y: curve([(.815, .158), (.90, .152), (.97, .137), (1.04, .1145)], y)
    hz = lambda y: curve([(.815, .128), (.90, .124), (.97, .110), (1.04, .0915)], y)
    for j in range(UP + 1):
        y = TOP + (FORK - TOP) * j / UP
        for i in range(AROUND):
            a = i / AROUND * math.tau
            pos.append((math.sin(a) * hx(y), y, math.cos(a) * hz(y) - .004)); place.append((0, i / AROUND, j / UP))
    at = lambda j, i: j * AROUND + i % AROUND
    for j in range(UP):
        for i in range(AROUND): faces.append((at(j, i), at(j + 1, i), at(j + 1, i + 1), at(j, i + 1)))
    # The seam between the legs, from the back to the front. Both legs share it.
    seam = []
    for k in range(1, GUSSET):
        t = k / GUSSET
        seam.append(len(pos)); z = -hz(FORK) + 2 * hz(FORK) * t
        pos.append((0, FORK - .020 * math.sin(t * math.pi), z - .004)); place.append((0, .5, 1))
    for s, part in ((1, 1), (-1, 2)):
        first = [at(UP, s * i) for i in range(HALF + 1)] + seam
        start = np.array([pos[i] for i in first])
        rows = [first]
        for j in range(1, DOWN + 1):
            t = j / DOWN
            x0 = curve([(0, .085), (.3, .108), (.6, .124), (1, .146)], t)
            w = curve([(0, .080), (.25, .097), (.5, .108), (.8, .124), (1, .140)], t) * (1 + (wide - 1) * t ** .5)
            d = curve([(0, .125), (.25, .116), (.5, .116), (.8, .132), (1, .150)], t) * (1 + (wide - 1) * t ** .5)
            k = float(smooth(0, .22, t)); row = []
            for i in range(RING):
                # Front middle, out round the side, to the back middle, and through between the legs.
                a = -math.pi / 2 * .55 + i / RING * math.tau
                # In front they end on the shoe, behind on the ground.
                y = FORK - .012 - (FORK - .012 - .040 - .095 * smooth(.0, .8, math.cos(a))) * t
                p = np.array([s * (x0 + math.sin(a) * w), y, math.cos(a) * d - .006])
                q = start[i] * np.array([1, 0, 1]) + np.array([0, y, 0])
                row.append(len(pos)); pos.append(tuple(q * (1 - k) + p * k)); place.append((part, i / RING, t))
            rows.append(row)
        for a, b in zip(rows, rows[1:]):
            for i in range(RING):
                f = (a[i], b[i], b[(i + 1) % RING], a[(i + 1) % RING])
                faces.append(f if s > 0 else f[::-1])
    return np.array(pos), faces, np.array(place), long

if __name__ == "__main__":
    out = sys.argv[1]; frames = int(sys.argv[2]) if len(sys.argv) > 2 else 60
    B.reset(); B.body(arms=False, slim=.005)
    pos, faces, place, long = cut()
    o = B.add("Trousers", pos, faces)
    # Cloth is longer than the leg: it is measured on a longer pattern than the one it starts from.
    o.shape_key_add(name="Basis"); k = o.shape_key_add(name="Pattern")
    leg = place[:, 0] > 0
    pat = pos.copy(); pat[leg, 1] = FORK + (pos[leg, 1] - FORK) * long
    k.data.foreach_set("co", pat.astype(np.float32).ravel())
    pin = np.where(leg, .25 * smooth(.16, 0, place[:, 2]) + float(os.environ.get('HOLD', .05)) + float(os.environ.get('HEM', .05)) * smooth(.9, 1, place[:, 2]), .25 + .75 * smooth(.5, .1, place[:, 2]))
    t = time.time()
    m = None
    import bpy
    orig = B.cloth
    def go():
        g = o
        def first(f):
            if f == 1: o.modifiers["Cloth"].settings.rest_shape_key = k
        return orig(g, pin, frames, grow=0.0, tension=80, shear=30, bend=float(os.environ.get('BEND', 40)), mass=.3, quality=5, weight=float(os.environ.get('WEIGHT', .5)), air_inside=float(os.environ.get('AIR', 8)), gap=.004, on_frame=first)
    end = go()
    print("seconds", time.time() - t, "low", end[:, 1].min(), "moved", np.abs(end - pos).max())
    np.savez_compressed(out, pos=end, faces=np.array(faces), place=place, start=pos)
