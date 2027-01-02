"""A small bag on a strap across the chest: hard shapes that go over everything else."""
from clothes import *
p = Piece("A small bag worn across the chest", replaces="nothing", color="#2f3a36", detail="#e8a33a", size=512)
# The strap goes around the chest from her right shoulder to her left hip, a little wider than an oversized jumper.
a = np.linspace(0, math.tau, 65)[:-1]; way = np.stack([np.sin(a), 0 * a, np.cos(a)], -1)
y = 1.165 - .135 * np.sin(a)
wide = curve([(.98, .176), (1.03, .168), (1.13, .174), (1.235, .184), (1.285, .176), (1.31, .146)], y); deep = curve([(.98, .158), (1.03, .148), (1.13, .152), (1.235, .152), (1.285, .134), (1.31, .114)], y)
mid = np.stack([np.sin(a) * wide, y, np.cos(a) * deep], -1); along = np.gradient(np.concatenate([mid[-1:], mid, mid[:1]]), axis=0)[1:-1]; along /= np.linalg.norm(along, axis=1, keepdims=True); side = np.cross(way, along); side *= np.sign(side[:, 1:2])
# Five rows: over its back edge, across its face, and round again.
strap = Net(np.stack([mid + side * h + way * t for h, t in ((.013, -.003), (.014, .003), (0, .005), (-.014, .003), (-.013, -.003))]))
p.sew(strap, (0, 0, 1, .16), on="body", folds=0, inside=0)
for v in (.3, .7): p.detail(strap, [(0, v), (1, v)], wide=.003, dashed=.012)
# The bag: a rounded box in front of her chest, turned with the strap.
c, s = math.cos(.42), math.sin(.42); rows, cols = 15, 40; f = np.linspace(0, math.pi, rows)[:, None]; u = np.arange(cols) / cols * math.tau
power = lambda x, k: np.sign(x) * np.abs(x) ** k
x = power(np.sin(u), .45) * power(np.sin(f), .35) * .078; h = power(np.cos(u), .45) * power(np.sin(f), .35) * .050; z = np.broadcast_to(power(np.cos(f), .55) * .026, x.shape)
# Rows go from its front to its back.
bag = Net(np.stack([.006 + x * c + h * s, 1.150 + h * c - x * s, .176 + z], -1)); p.sew(bag, (0, .20, 1, .70), on="chest", folds=0, inside=0)
p.line(bag, [(0, .42), (1, .42)], wide=.006); p.line(bag, [(0, .62), (1, .62)], wide=.004); p.detail(bag, [(0, .46), (1, .46)], wide=.006)
# A pocket in front with a zip: a flat net of its own.
fx, fy = np.meshgrid(np.linspace(-1, 1, 14), np.linspace(1, -1, 8)); q = .052 * fx; r = .026 * fy - .012; out = .205 + .009 * (1 - np.maximum(abs(fx), abs(fy)) ** 6)
flat = Net(np.stack([.006 + q * c + r * s, 1.150 + r * c - q * s, out], -1), closed=False); flat.pos[[0, -1], :, 2] = .196; flat.pos[:, [0, -1], 2] = .196
p.sew(flat, (0, .74, 1, 1), on="chest", folds=0, inside=0); p.line(flat, [(.08, .08), (.92, .08), (.92, .92), (.08, .92), (.08, .08)], wide=.006); p.detail(flat, [(.14, .30), (.86, .30)], wide=.010)
p.save()
