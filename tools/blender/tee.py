"""A wide T-shirt with dropped shoulders: a front and a back that are sewn together, and two sleeves."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import math, time, numpy as np
import body as B
from body import smooth, curve

ACROSS, LOW, HIGH, SLEEVE = 52, 24, 22, 26   # columns of a side, rows below and above the armpit, rows of a sleeve
HEM, PIT = float(os.environ.get("TEE", 1.00)), 1.159
NECK = .30                                   # which part of the top edge is the neck
FAR, WIDE = .11, .076                        # where the sleeve begins on the arm, and how wide

def ring(s, q, front):
    """Where the sleeve is sewn on, from the armpit (0) to the shoulder (1)."""
    c = np.array(B.arm(s, FAR)); up = np.array([s * .8192, .5736, 0])
    a = math.pi * q
    return c - up * WIDE * math.cos(a) + np.array([0, 0, (1 if front else -1) * (WIDE + .006) * math.sin(a)])

def panel(s, r, front):
    """s from -1 (her right) to 1, r in rows from the hem."""
    z = 1 if front else -1
    w, d = .150 if r >= LOW else curve([(0, .172), (LOW, .150)], r), .128
    a = s * math.pi / 2
    def low(y):
        # The sides must meet: both reach the same line there.
        return np.array([w * math.sin(a), y, z * d * math.cos(a) ** .8 - .003])
    if r <= LOW:
        return low(HEM + (PIT - HEM) * r / LOW)
    q = (r - LOW) / HIGH
    k = abs(s)
    if k < NECK:
        n = k / NECK
        drop = (.050 if front else .012) * (1 - n ** 2.2)
        top = np.array([np.sign(s) * .070 * math.sin(n * math.pi / 2), 1.348 - drop, -.014 + z * (.102 if front else .060) * math.cos(n * math.pi / 2)])
    else:
        n = (k - NECK) / (1 - NECK)
        x = .070 + (.2664 - .070) * n
        top = np.array([np.sign(s) * x, curve([(.070, 1.348), (.15, 1.343), (.205, 1.315), (.245, 1.275), (.2664, 1.2455)], x), -.014])
    p = low(PIT) * (1 - q) + top * q
    p[2] += z * .022 * math.sin(math.pi * q) * (1 - k * k)
    side = np.sign(s) if s else 1
    edge = low(PIT); edge[0] = side * w; edge[2] = -.003
    e_top = np.array([side * .2664, 1.2455, -.014])
    return p + (ring(side, q, front) - (edge * (1 - q) + e_top * q)) * k ** 3

def cut():
    pos, faces, place, key = [], [], [], {}
    rows = LOW + HIGH
    def corner(front, i, r):
        # Shared where the sides and the shoulders are sewn.
        k = (front, i, r)
        if (i in (0, ACROSS) and r <= LOW) or (r == rows and abs(2 * i / ACROSS - 1) >= NECK): k = (True, i, r)
        if k not in key:
            key[k] = len(pos); pos.append(panel(2 * i / ACROSS - 1, r, k[0])); place.append((0 if k[0] else 1, i / ACROSS, r / rows))
        return key[k]
    quads = []
    for front in (True, False):
        for r in range(rows):
            for i in range(ACROSS):
                f = (corner(front, i, r), corner(front, i + 1, r), corner(front, i + 1, r + 1), corner(front, i, r + 1))
                faces.append(f if front else f[::-1]); quads.append((0 if front else 1, i, r))
    for s, part in ((1, 2), (-1, 3)):
        i = ACROSS if s > 0 else 0
        loop = [corner(True, i, r) for r in range(LOW, rows + 1)] + [corner(False, i, r) for r in range(rows - 1, LOW, -1)]
        n = len(loop); last = loop
        for j in range(1, SLEEVE + 1):
            t = j / SLEEVE; row = []
            far = FAR + (.262 - FAR) * t; wide = WIDE + .012 * t
            c = np.array(B.arm(s, far)); up = np.array([s * .8192, .5736, 0])
            for k in range(n):
                a = k / n * math.tau
                row.append(len(pos)); pos.append(c - up * wide * math.cos(a) + np.array([0, 0, (wide + .006) * math.sin(a)])); place.append((part, k / n, t))
            for k in range(n):
                f = (last[k], row[k], row[(k + 1) % n], last[(k + 1) % n])
                faces.append(f[::-1] if s < 0 else f); quads.append((part, k, j - 1))
            last = row
    return np.array(pos), faces, np.array(place), np.array(quads)

if __name__ == "__main__":
    out = sys.argv[1]; frames = int(sys.argv[2]) if len(sys.argv) > 2 else 40
    e = lambda k, d: float(os.environ.get(k, d))
    B.reset(); B.body(shoes=False, slim=.004)
    pos, faces, place, quads = cut()
    # A rest pattern that is a little longer than where it starts.
    o = B.add("Tee", pos, faces)
    o.shape_key_add(name="Basis"); k = o.shape_key_add(name="Pattern")
    pat = pos.copy(); low = place[:, 0] < 2
    pat[low, 1] = 1.33 + (pos[low, 1] - 1.33) * e("LONG", 1.08)
    for s, part in ((1, 2), (-1, 3)):
        m = place[:, 0] == part; pat[m] += np.outer(place[m, 2] * e("SLEEVE", .035), [s * B.ARM[0], B.ARM[1], 0])
    k.data.foreach_set("co", pat.astype(np.float32).ravel())
    top = (place[:, 0] < 2) & (place[:, 2] > .999)
    pin = np.where(top & (np.abs(2 * place[:, 1] - 1) <= NECK + .02), 1.0, e("HOLD", .01))
    t = time.time()
    def first(f):
        if f == 1: o.modifiers["Cloth"].settings.rest_shape_key = k
    end = B.cloth(o, pin, frames, tension=60, shear=20, bend=e("BEND", 5), mass=.2, quality=5, weight=e("WEIGHT", .7), gap=e("GAP", .0015), own=e("OWN", 1) > 0, air_inside=e("AIR", 0), on_frame=first)
    print("seconds", time.time() - t, "moved", np.abs(end - pos).max())
    np.savez_compressed(out, pos=end, faces=np.array(faces), place=place, quads=quads, start=pos)
