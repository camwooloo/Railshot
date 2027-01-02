"""The ratcatcher: python ratcatcher.py [folder]. Our own design."""
import sys, os
from flesh import *
import ratcatcher_head as H, ratcatcher_body as B
OUT = sys.argv[1] if len(sys.argv) > 1 and "ratcatcher.py" in sys.argv[0] else os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../crates/engine/src/kit/hero/ratcatcher")
R = Rig(B, (0, .735, -.008), (0, .815, -.006), (0, .945, -.014), (0, 1.185, .030), (0, 1.262, .095), B.LEG, (.040, .004, .0))
TAILS = [("TailL", 2.55), ("TailR", -2.55), ("SideL", 1.75), ("SideR", -1.75)]
for n, a in TAILS: R.chain(n, "Hips", [(w * math.sin(a), y, d * math.cos(a) + c) for y, w, d, c in ((.70, .168, .146, -.010), (.44, .215, .190, -.026), (.17, .285, .255, -.032))], stiff=24., drag=6., gravity=.7, wind=.4, radius=.03)
R.chain("Muffler", "Chest", ((-.052, 1.155, .160), (-.066, 1.00, .158), (-.068, .845, .148)), stiff=20., drag=5., wind=.5, radius=.02)
R.chain("RatTail", "Chest", B.TP, stiff=9., drag=3., gravity=.9, wind=.2, radius=0.)

def coat_who(p):
    t = R.tails(p, TAILS, -.02, .72, .42, .35); h = 1 - t.pop("Hips"); top = R.top(p, pit=(-.115, -.07), chest=.15, outer=.07); u, v = limb(B, p); arm = ramp(.10, .20, u) * np.maximum(ramp(-.115, -.07, v), ramp(.30, .36, u) * ramp(-.20, -.16, v)); h = h * (1 - arm); return add({k: w * (1 - h) for k, w in top.items()}, {k: w * (1 - arm) for k, w in t.items()})
def collar_mix(p): return coat_who(p)
def waist_who(p): return R.torso(p[:, 1])
def muffler_who(p):
    y = p[:, 1]; end = (np.abs(p[:, 0] + .062) < .055) & (p[:, 2] > ramp(1.05, 1.25, y) * .09) ; n = ramp(1.16, 1.24, y); k = ramp(1.175, 1.10, y); low = ramp(1.06, .94, y); o = {"Chest": (1 - n) * (1 - k), "Neck": n * (1 - k), "Muffler1": k * (1 - low), "Muffler2": k * low}; return o
def stocking_who(p): return R.legs(p)
def board_who(p): y = p[:, 1]; back = (p[:, 2] < -.17); t = R.torso(y); return add({k: v * ~back for k, v in t.items()}, {"Chest": back * 1.})
def rats_who(p):
    y = p[:, 1]; d = np.min([np.linalg.norm(p - np.array(B.TP[i]) - np.clip(((p - B.TP[i]) @ (np.array(B.TP[i + 1]) - B.TP[i])) / np.sum((np.array(B.TP[i + 1]) - B.TP[i]) ** 2), 0, 1)[:, None] * (np.array(B.TP[i + 1]) - B.TP[i]), axis=1) for i in range(3)], 0); on = (d < .02) & (y < .80); a, b = ramp(.74, .66, y), ramp(.63, .55, y)
    return {"Chest": ~on * 1., "RatTail1": on * (1 - a), "RatTail2": on * a * (1 - b), "RatTail3": on * a * b}
def brass_who(p):
    y = p[:, 1]; shoe = y < .3; neck = (y > .90) & (p[:, 0] > .04) & (p[:, 2] > .14); t = R.torso(y); return add({k: v * ~(shoe | neck) for k, v in t.items()}, both("Foot", side(p), shoe * 1.), {"Chest": neck * 1.})

def coat_paint(p, n, m):
    y = p[:, 1]; x = p[:, 0]; a = np.full(len(p), MAIN); ang = np.arctan2(x, p[:, 2] + .01); u, v = limb(B, p); arm = (u > .10) & (v > -.10); o = n[:, 0] * np.sin(ang) + n[:, 2] * np.cos(ang); a[~arm & (o < -.15) & (y < 1.12)] = LINING; a[~arm & (o < -.25) & (y >= 1.12) & (y > 1.20)] = LINING
    t, w = m["tone"] - .05 * m["crease"], m["warm"].copy(); worn = ramp(.55, .75, clouds(p, .05, 7)); t += .07 * worn; w += .10 * worn; dust = ramp(.42, .15, y) * clouds(p, .04, 9); t += .12 * dust; w += .18 * dust
    patch = arm & (p[:, 0] > 0) & (np.abs(u - .285) < .034) & (np.abs(np.arctan2(p[:, 2] - B.SZ, v) - 2.6) < .60); a[patch] = SECOND; cuff = (u > .442) & arm; r = np.hypot(v, p[:, 2] - B.SZ); inner = ((n[:, 2] * (p[:, 2] - B.SZ) + (-n[:, 0] * np.sign(x) * B.AY + n[:, 1] * B.AX) * v) / np.maximum(r, 1e-6) < -.3) & cuff; a[inner] = LINING; edge = cuff & (np.abs(u - .452) < .004); a[edge] = SECOND
    return a, t, w, m["rough"]
def waist_paint(p, n, m):
    x = p[:, 0]; ang = np.arctan2(x, p[:, 2]); a = np.full(len(p), SECOND); stripe = np.sin(ang * 46) > .45; t, w = m["tone"] - .02, m["warm"].copy(); a[stripe] = LEATHER; sh = (value(B.trunk, p) < .002) & (p[:, 1] > 1.0); a[sh] = CORE; t = np.where(sh, t * .62 + .02, t); stain = ramp(.60, .70, clouds(p, .028, 13)); t -= .09 * stain; return a, t, w - .05 * stain, m["rough"]
def muffler_paint(p, n, m):
    y = p[:, 1]; a = np.full(len(p), SCARF); t = m["tone"] + .05 * np.sin(y * 800); w = m["warm"].copy(); end = y < 1.10
    for h in (.905, .935, .875): a[end & (np.abs(y - h) < .008)] = LINING
    hole = ramp(.72, .78, clouds(p, .018, 17)); return a, t - .16 * hole, w, m["rough"]
def breeches_paint(p, n, m): a = np.full(len(p), TROUSERS); a[p[:, 1] < .420] = LINING; g = np.sin(p[:, 1] * 170) * np.sin(np.arctan2(np.abs(p[:, 0]) - .09, p[:, 2]) * 16); return a, m["tone"] + .06 * np.sign(g) * np.abs(g) ** .3, m["warm"], m["rough"]
def stockings_paint(p, n, m): y = p[:, 1]; a = np.where(np.sin(y * 155 + 1) > 0, LINING, CORE); return a, np.where(a == CORE, m["tone"] * .60, m["tone"]) - .05 * ramp(.68, .74, clouds(p, .014, 3)), m["warm"] - .04, m["rough"]
def boots_paint(p, n, m):
    a, t, w, r = leather_paint(BOOTS)(p, n, m); mud = ramp(.11, .0, p[:, 1] + .06 * (clouds(p, .03, 9) - .5)); return a, t + .12 * mud, w + .10 * mud, r + .15 * mud
def hands_paint(p, n, m):
    q = np.array([B.palm_space(*v) for v in p]); U, V, W = q.T; thumb = W > .066; bare = np.where(thumb, U > .666, U > .704); a = np.where(bare, SKIN, LEATHER); nail = bare & (V > .004) & (m["bend"] > .15) & (U > .745); t = m["tone"] + .03 * bare; return a, t + .06 * nail, m["warm"] + .16 * bare * ramp(.70, .77, U), m["rough"] - .1 * bare
def board_paint(p, n, m):
    a, t, w, r = leather_paint(LEATHER)(p, n, m); wood = (p[:, 2] < -.18) & (p[:, 1] < .82); a[wood] = TROUSERS; return a, t + .10 * wood + .05 * np.sin(p[:, 0] * 260) * wood, w + .12 * wood, r + .2 * wood
def straw_paint(p, n, m): return np.full(len(p), BRASS), m["tone"] + .10 + .12 * (clouds(p, .006, 5) - .5) - .1 * m["crease"], m["warm"] + .05, np.full(len(p), .9)
def rats_paint(p, n, m):
    a = np.full(len(p), HAIR); fur = clouds(p * [1, .6, 1], .007, 4); t = m["tone"] - .18 + .18 * (fur - .5); w = m["warm"] + .05; thin = m["bend"] > .20; a[thin] = LIPS; t[thin] += .18; d = rats_who(p)["Chest"] < .5; a[d] = LIPS; t[d] = m["tone"][d] + .05 * np.sin(p[d, 1] * 900); return a, t, w, np.full(len(p), .85)
def tenant_paint(p, n, m): a = np.full(len(p), HAIR); t = m["tone"] - .12 + .18 * (clouds(p, .007, 4) - .5); thin = m["bend"] > .17; a[thin] = LIPS; t[thin] += .16; return a, t, m["warm"] + .05, np.full(len(p), .85)
def glow_paint(p, n, m): return np.full(len(p), FLAME), np.full(len(p), .7), np.full(len(p), .5), np.full(len(p), .9)
def brass_paint(p, n, m):
    old = ramp(.48, .70, clouds(p, .020, 51)) * (1 - m["edge"]) + .7 * m["gap"]; return np.full(len(p), BRASS), m["tone"] + .06 * m["edge"] - .12 * old, m["warm"] - .30 * old, .36 + .25 * old
def hat_paint(p, n, m):
    q = np.array([H.hat_space(*v) for v in p]); x, y, z = q.T; c = np.array([H.bend(min(max(h, 0), .4)) for h in y]); qx, qz = x - c[:, 0], z - c[:, 1]; ang = np.arctan2(qx, qz); a = np.full(len(p), MAIN); o = n[:, 0] * np.sin(ang) + n[:, 2] * np.cos(ang); r = np.hypot(qx, qz); a[(o < -.3) & (y > .02) & (y < .37)] = LINING
    patch = (np.abs(ang - .75) * .085 < .026) & (np.abs(y - .27) < .030) & (o > 0); a[patch] = SCARF; worn = ramp(.50, .72, clouds(p * [1, .4, 1], .03, 7)) + .6 * m["edge"]; return a, m["tone"] - .10 + .10 * worn, m["warm"] + .14 * worn, m["rough"]
def ribbon_paint(p, n, m):
    q = np.array([H.hat_space(*v) for v in p]); tick = (np.abs(q[:, 0] * math.cos(.55) + q[:, 2] * math.sin(.55) + .01) < .0185) & (np.abs(q[:, 2] * math.cos(.55) - q[:, 0] * math.sin(.55) - .104) < .0035) & (q[:, 1] > .034); a = np.where(tick, CORE, LINING); t = np.where(tick, m["tone"] * .72, m["tone"]); ink = tick & (np.sin(q[:, 1] * 700) > .3) & (clouds(p, .006, 3) > .45); a[ink] = PUPIL; return a, t, m["warm"], m["rough"]
def hair_paint(p, n, m): return np.full(len(p), HAIR), .5 + 1.35 * (m["tone"] - .5) + .06 * (m["chance"] - .5), m["warm"] + .05 * clouds(p, .03, 2), m["rough"]

c = np.array([H.HX, H.HY, H.HZ])
def head(f, lo, hi, *a, **k): return Part(f, c + lo, c + hi, *a, **k)
PALETTE = dict(main="#40344a", second="#8b6b26", lining="#6a2530", scarf="#55663a", trousers="#4b4335", leather="#503a27", boots="#2c2423", skin="#b98e70", hair="#85817a", iron="#45474a", brass="#86692f", eyes="#c0a42a", pupils="#15161a", flame="#e6ff5c", lips="#a2665c", core="#f3e6c8")
parts = [
    head(H.skull, (-.14, -.20, -.17), (.14, .16, .19), .0014, 8000, "skin", 1.1, skin_coat(H.M, H, 1.0, .10, .0), R.head, rough=.58), head(H.eyes, (-.09, -.04, .02), (.09, .06, .14), .0013, 1600, "skin", 1.5, eyes_coat(H.M, H, .0066, CORE), only("Head"), rough=.2),
    head(H.hair, (-.17, -.25, -.19), (.17, .17, .16), .0013, 15000, "skin", .9, hair_paint, only("Head"), rough=.7), Part(B.hands, (-.64, .44, -.12), (.64, .85, .12), .0015, 13000, "skin", 1.0, hands_paint, R.hands, rough=.6),
    Part(B.rats, (-.17, .46, -.47), (.17, 1.06, -.16), .0017, 11000, "skin", .9, rats_paint, rats_who, rough=.85), head(H.tenant, (-.16, .30, -.16), (.10, .55, .14), .0015, 4500, "skin", 1.0, tenant_paint, only("Head"), rough=.85),
    Part(B.coat, (-.56, .10, -.36), (.56, 1.38, .26), .0023, 22000, "cloth", 1.05, coat_paint, coat_who, rough=.86), Part(B.waistcoat, (-.20, .60, -.20), (.20, 1.27, .22), .0021, 5000, "cloth", 1.0, waist_paint, waist_who, rough=.84),
    Part(B.muffler, (-.16, .80, -.10), (.16, 1.28, .25), .0018, 7000, "cloth", 1.1, muffler_paint, muffler_who, rough=.92), Part(B.breeches, (-.20, .36, -.14), (.20, .84, .16), .0024, 4000, "cloth", .85, breeches_paint, R.legs, rough=.88), Part(B.stockings, (-.17, .04, -.10), (.17, .47, .11), .0020, 4000, "cloth", .9, stockings_paint, R.legs, rough=.9),
    head(H.hat, (-.22, .0, -.27), (.22, .60, .22), .0020, 13000, "cloth", 1.0, hat_paint, only("Head"), rough=.85), head(H.ribbon, (-.14, .05, -.14), (.14, .17, .16), .0016, 3000, "cloth", 1.0, ribbon_paint, only("Head"), rough=.8), Part(B.straw, (-.21, .72, -.46), (.21, .87, -.14), .0019, 4500, "cloth", .7, straw_paint, only("Chest"), rough=.9),
    Part(B.boots, (-.18, -.01, -.10), (.18, .15, .27), .0016, 9000, "leather", 1.2, boots_paint, R.boots, rough=.45), Part(B.board, (-.22, .70, -.46), (.22, 1.26, .24), .0019, 9000, "leather", 1.0, board_paint, board_who, rough=.55),
    Part(B.cage, (-.20, .74, -.46), (.20, 1.34, -.14), .0017, 15000, "metal", .9, iron_paint, only("Chest"), rough=.5), Part(B.iron, (-.25, .55, -.16), (.22, .80, .15), .0014, 8000, "metal", 1.1, iron_paint, only("Hips"), rough=.5), Part(B.brass, (-.14, .07, .02), (.14, 1.05, .21), .0014, 8000, "metal", 1.2, brass_paint, brass_who, rough=.35), head(H.specs, (-.10, -.08, -.04), (.10, .03, .14), .0010, 3500, "metal", 1.2, brass_paint, only("Head"), rough=.3),
    Part(B.gleam, (-.17, .75, -.45), (.17, 1.0, -.15), .0012, 600, "glow", 1.0, glow_paint, only("Chest"), rough=.9), head(H.spark, (-.14, .38, -.14), (.08, .50, .12), .0012, 300, "glow", 1.0, glow_paint, only("Head"), rough=.9),
]
if __name__ == "__main__":
    fire("ratcatcher", parts, R.bones, R.springs, dict(skin=2048, cloth=2048, leather=1024, metal=1024, glow=256), OUT, float(os.environ.get("ROUGH", 1)), os.environ.get("ONLY", "").split() or None, palette=PALETTE, height=1.50, heft=.25, girth=.62,
         slots=dict(head=["skull", "eyes", "hair", "specs"], hat=["hat", "ribbon", "tenant", "spark"], back=["cage", "rats", "straw", "gleam"]), crown=dict(at=[0, H.HY + .060, H.HZ - .004], size=[.0840, .0980]), rest=[0, .97, -.160], room=[[-.85, 0, -.75], [.85, 1.95, .75]])
