"""The beekeeper: python beekeeper.py [folder]. Our own design."""
import sys, os
from wear import *
import wear as W
import beekeeper_head as H, beekeeper_body as B
OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../crates/engine/src/kit/hero/beekeeper")
ROUGH = float(os.environ.get("ROUGH", 1))

def arm(s, far, z=B.SZ): return (s * (B.SX + B.AX * far), B.SY + B.AY * far, z)
def far(u): return B.WRIST + (u - .565) * .90
bones = [("Hips", None, (0, 1.015, -.008)), ("Spine", "Hips", (0, 1.120, -.002)), ("Chest", "Spine", (0, 1.255, 0)), ("Neck", "Chest", (0, 1.500, -.018)), ("Head", "Neck", (0, 1.590, -.002))]
for s, hand in ((1, "Left"), (-1, "Right")):
    bones += [(hand + "Shoulder", "Chest", (s * .045, 1.450, -.014)), (hand + "UpperArm", hand + "Shoulder", arm(s, 0)), (hand + "LowerArm", hand + "UpperArm", arm(s, B.UPPER)), (hand + "Hand", hand + "LowerArm", arm(s, B.WRIST)),
              (hand + "Fingers", hand + "Hand", arm(s, far(.692))), (hand + "Grip", hand + "Fingers", arm(s, far(.738))),
              (hand + "UpperLeg", "Hips", (s * .090, .975, -.006)), (hand + "LowerLeg", hand + "UpperLeg", (s * .103, .545, .004)), (hand + "Foot", hand + "LowerLeg", (s * .106, .085, -.014)), (hand + "Toes", hand + "Foot", (s * .110, .025, .095))]
springs = []; TAILS = []; VEIL = []
def chain(name, parent, points, **k):
    last = parent
    for i, p in enumerate(points[:-1]): bones.append((f"{name}{i + 1}", last, p)); last = f"{name}{i + 1}"
    springs.append(dict(bones=[f"{name}{i + 1}" for i in range(len(points) - 1)], tip=[round(b - a, 4) for a, b in zip(points[-2], points[-1])], **k))
for name, a in (("SkirtFrontL", .80), ("SkirtSideL", 1.65), ("SkirtBackL", 2.65), ("SkirtFrontR", -.80), ("SkirtSideR", -1.65), ("SkirtBackR", -2.65)):
    chain(name, "Hips", [(round(w * math.sin(a), 4), y, round(d * math.cos(a) - .012, 4)) for y, w, d in ((1.01, .178, .135), (.73, .255, .210), (.44, .315, .270))], stiff=34., drag=7.5, gravity=.6, wind=.25, radius=.035); TAILS.append((name, a))
for name, a in (("VeilL", 1.75), ("VeilBack", math.pi), ("VeilR", -1.75)):
    chain(name, "Head", [(round(.275 * math.sin(a), 4), y, round(.275 * math.cos(a) + .02, 4)) for y in (1.745, 1.560)], stiff=38., drag=8., gravity=.5, wind=.3, radius=.0); VEIL.append((name, a))

# Bones

def torso(y):
    c, h = ramp(1.17, 1.31, y), ramp(1.14, 1.03, y); return {"Chest": c, "Spine": (1 - c) * (1 - h), "Hips": (1 - c) * h}
def share(ang, all, left, wide): w = {n: np.exp(-((ang - t + np.pi) % (2 * np.pi) - np.pi) ** 2 / wide) * np.where((t > 0) == left, 1, .02) for n, t in all}; total = sum(w.values()); return {n: k / total for n, k in w.items()}
def jacket_who(p):
    u, v = W.limb(B, p); y = p[:, 1]; L = side(p); a = ramp(-.045, .080, u) * ramp(.120, .180, np.abs(p[:, 0]) + .06 * ramp(1.40, 1.50, y)) * ramp(-.135, -.085, v); low = ramp(B.UPPER - .045, B.UPPER + .045, u)
    n = ramp(1.49, 1.58, y); o = {k: v * (1 - a) * (1 - n) for k, v in torso(y).items()}
    return add(o, {"Neck": n * (1 - a)}, both("Shoulder", L, a * .22 * (1 - low)), both("UpperArm", L, a * .78 * (1 - low)), both("LowerArm", L, a * low))
def skirt_who(p):
    y = p[:, 1]; h = ramp(1.04, .90, y); lower = ramp(.84, .60, y); o = {"Hips": 1 - h}
    for n, k in share(np.arctan2(p[:, 0], p[:, 2] + .012), TAILS, side(p), .25).items(): o[n + "1"] = k * h * (1 - lower); o[n + "2"] = k * h * lower
    return o
def head_who(p): k = ramp(1.54, 1.63, p[:, 1]); c = ramp(1.52, 1.46, p[:, 1]); return {"Head": k, "Neck": (1 - k) * (1 - c), "Chest": (1 - k) * c}
def band_who(p):
    x, z = p[:, 0], p[:, 2] - H.HZ; r = np.hypot(x, z); f = ramp(.245, .285, r) * ramp(1.755, 1.60, p[:, 1]); o = {"Head": 1 - f}
    for n, k in share(np.arctan2(x, z), VEIL, side(p), .8).items(): o[n + "1"] = k * f
    return o
def harness_who(p): return torso(p[:, 1])
def hand_who(p, hard=False):
    u = W.limb(B, p)[0]; L = side(p); u = .565 + (u - B.WRIST) / .90; w = (p[:, 2] - B.SZ) / .84; k = lambda a, b: (u > (a + b) / 2) * 1. if hard else ramp(a, b, u)
    h, f, g = k(.535, .590), k(.675, .705), k(.722, .750); thumb = (w > .058 + .22 * np.maximum(u - .66, 0)) & (u > .59) & (u < .735); f = np.where(thumb, 0, f)
    return add(both("LowerArm", L, 1 - h), both("Hand", L, h * (1 - f)), both("Fingers", L, h * f * (1 - g)), both("Grip", L, h * f * g))
def legs_who(p):
    y = p[:, 1]; L = ramp(-.03, .03, p[:, 0]); h = ramp(.88, 1.0, y); k = ramp(.60, .49, y)
    return {"Hips": h, "LeftUpperLeg": L * (1 - h) * (1 - k), "RightUpperLeg": (1 - L) * (1 - h) * (1 - k), "LeftLowerLeg": L * k * (1 - h), "RightLowerLeg": (1 - L) * k * (1 - h)}
def boots_who(p):
    L = side(p); f = ramp(.165, .085, p[:, 1]); t = ramp(.065, .115, p[:, 2]) * f; return add(both("LowerLeg", L, 1 - f), both("Foot", L, f - t), both("Toes", L, t))
def brass_who(p):
    x, y = np.abs(p[:, 0]), p[:, 1]; cuff = (x > .33) & (y > 1.05); up = (y > 1.12) & ~cuff
    return add(both("LowerArm", side(p), cuff * 1.), {k: v * up for k, v in torso(y).items()}, {"Hips": ~(cuff | up) * 1.})

# Paint: area, tone, warmth, roughness

def jacket_paint(p, n, m):
    x, y = p[:, 0], p[:, 1]; a = np.full(len(p), MAIN); t, w = m["tone"].copy(), m["warm"].copy(); body = np.abs(W.limb(B, p)[1]) > .10
    body &= (np.abs(x) < .2); lap = x + .070 - .05 * np.maximum(y - 1.2, 0)
    # Dark in the seams between the cells, and a shine of age on top of them.
    t -= .26 * m["crease"] * body; t += .05 * m["edge"]; w += .16 * ramp(.35, .7, clouds(p, .05, 4)) * ramp(1.3, 1.0, y)
    a[(np.abs(lap - .004) < .0042) & (p[:, 2] > .03) & (y < 1.48) & body] = SECOND
    r = unit(np.stack([x, 0 * x, p[:, 2] + .016], 1)); inner = ((r * n).sum(1) < -.3) & (y > 1.50); a[inner] = LINING
    u, _ = W.limb(B, p); a[(np.abs(u - .208) < .0095) & (np.abs(x) > .2)] = SECOND
    a[(value(B.trunk, p) < .004) & (y < 1.04)] = LINING
    return a, t, w, m["rough"]
def skirt_paint(p, n, m):
    a = np.full(len(p), SECOND); t, w = m["tone"] + .03, m["warm"].copy(); ang = np.arctan2(p[:, 0], p[:, 2] + .012); y = p[:, 1]; o = n[:, 0] * np.sin(ang) + n[:, 2] * np.cos(ang); inside = o < -.12; a[inside] = LINING; t[inside] -= .05
    b = np.abs(ang); hem = .415 + .22 * ramp(1.5, .5, b) ** 1.5 + .016 * np.sin(ang * 9 + 1) + .008 * np.sin(ang * 23); h = y - hem
    # Two bands of honey, and a comb printed between them.
    for lo, hi in ((.030, .037), (.108, .113)): a[~inside & (h > lo) & (h < hi)] = SCARF
    cell = combs(ang * 11, y * 34); ring = ~inside & (h > .044) & (h < .100) & (cell < .10 + .08 * (m["chance"] - .5)) & (clouds(p, .02, 12) > .34); a[ring] = SCARF
    mud = ramp(.10, .0, h + .08 * (clouds(p, .05, 8) - .5)); w += .28 * mud; t += .08 * mud + .03 * np.sin(y * 900) * (1 - mud) * .6; return a, t, w, m["rough"]
@njit(parallel=True)
def combs(a, b):
    o = np.empty(len(a))
    for i in prange(len(a)): o[i] = B.comb(a[i], b[i])
    return o
def breeches_paint(p, n, m):
    a = np.arctan2(np.abs(p[:, 0]) - .095, p[:, 2]); seam = line(a - 1.57, .05); return np.full(len(p), TROUSERS), m["tone"] - .18 * seam, m["warm"], m["rough"]
def straw(p, n, m, rope):
    t = m["tone"] + .09 * np.sin(rope) * .5 + .07 * (clouds(p * [1, 3, 1], .008, 17) - .5); old = ramp(.55, .78, clouds(p, .05, 23)); return t - .10 * m["crease"] - .05 * old, m["warm"] + .10 * old + .10 * (m["chance"] - .5)
def hat_paint(p, n, m):
    x, z = p[:, 0], p[:, 2] - H.HZ; r, a = np.hypot(x, z), np.arctan2(x, z); t, w = straw(p, n, m, a * 150 + r * 400); t += .10 * m["edge"]; under = n[:, 1] < -.3; return np.full(len(p), SCARF), t - .06 * under, w, m["rough"]
def band_paint(p, n, m):
    # Fine net.
    y = p[:, 1]; a = np.arctan2(p[:, 0], p[:, 2] - H.HZ); net = np.maximum(np.sin(a * 260 + y * 500), np.sin(a * 260 - y * 500)); r = np.hypot(p[:, 0], p[:, 2] - H.HZ); veil = (r > .112) * 1.
    t = m["tone"] + .06 * veil + .11 * ramp(.80, .97, net) * veil; ar = np.full(len(p), SECOND); ar[(veil > 0) & (y < 1.565 + .018 * np.sin(a * 7)) & (y > 1.0)] = SECOND; return ar, t, m["warm"], m["rough"]
def hair_paint(p, n, m):
    x = p[:, 0]; y = p[:, 1] - H.HY; brow = (p[:, 2] > H.HZ + .05) & (y < .07); dark = ramp(.35, .62, clouds(p * [1, 1, .35], .020, 33)) * ramp(.07, -.05, y); t = .5 + 1.35 * (m["tone"] - .5) - .30 * dark - .10 * brow; return np.full(len(p), HAIR), t, m["warm"] - .03, m["rough"]
def skin_paint(p, n, m):
    x, y, z = np.abs(p[:, 0] - H.HX), p[:, 1] - H.HY, p[:, 2] - H.HZ; g = lambda a, b, c, r: np.exp(-((x - a) ** 2 + (y - b) ** 2 + (z - c) ** 2) / r ** 2)
    red = .50 * g(0, -.030, .105, .020) + .55 * g(.050, -.020, .062, .026) + .6 * g(.085, -.01, -.01, .028); t = m["tone"] + .03; w = m["warm"] + .26 * red
    t += .07 * g(.046, -.004, .066, .018) + .06 * g(0, .004, .094, .010) - .15 * g(.0325, .012, .084, .0150) - .05 * g(.034, -.022, .080, .012); w += .10 * g(.0325, .012, .084, .016)
    t -= .05 * ramp(-.080, -.105, y) * (y > -.16); spots = ramp(.72, .80, clouds(p, .008, 21)) * (g(.03, -.018, .085, .030) > .3); t -= .07 * spots
    a = np.full(len(p), SKIN); my = y + .0665; half = np.clip(.0275 - x, 0, 1); lips = (z > .066) & (x < .0268) & (my < .0045 + .0042 * np.exp(-((x - .008) / .008) ** 2) - .10 * np.maximum(x - .014, 0)) & (my > -.0150 * np.sqrt(np.clip(1 - (x / .0265) ** 2, 0, 1)) - .0005); a[lips] = LIPS; t[lips] += .04
    return a, t, w, m["rough"] - .18 * red - .2 * lips
def eyes_paint(p, n, m):
    x, y = np.abs(p[:, 0]) - .0325, p[:, 1] - H.HY - .002; d = np.hypot(x + .0010, y - .0006); a = np.full(len(p), HAIR); a[d < .0080] = EYE; a[(d < .0034) | ((d > .0070) & (d < .0083))] = PUPIL
    t = np.full(len(p), .52); t += .30 * (d < .0072) * ramp(.002, -.005, y); t -= .30 * ramp(.0035, .0085, y); glint = np.hypot(p[:, 0] - np.where(p[:, 0] > 0, .0325, -.0325) - .0026, y - .0036) < .0017; a[glint] = HAIR; t[glint] = .95
    return a, t, np.full(len(p), .45), np.full(len(p), .25)
def glove_paint(p, n, m):
    a, t, w, r = leather_paint(LINING)(p, n, m); u, v = W.limb(B, p); z = p[:, 2] - B.SZ; rr = np.hypot(v, z); inner = ((n[:, 2] * z + (-n[:, 0] * np.sign(p[:, 0]) * B.AY + n[:, 1] * B.AX) * v) / np.maximum(rr, 1e-6) < -.3) & (u < .46); a[inner] = LEATHER
    worn = ramp(.60, .74, u); w += .10 * worn; return a, t - .08 * worn, w, r
def boots_paint(p, n, m):
    a, t, w, r = leather_paint(BOOTS)(p, n, m); y = p[:, 1]; s = np.abs(p[:, 0]) - B.FX; lace = (p[:, 2] > 0) & (np.abs(s) < .023) & (y > .14) & (y < .52) & (m["bend"] > .18); a[lace] = SCARF; t[lace] -= .05
    a[np.abs(y - .526 - .018 * np.cos(np.arctan2(s, p[:, 2] + .01))) < .011] = LEATHER; mud = ramp(.14, .0, y + .07 * (clouds(p, .03, 9) - .5)); return a, t + .10 * mud, w + .24 * mud, r + .15 * mud
def hive_paint(p, n, m):
    px, py, pz = p[:, 0] - B.BX, p[:, 1] - B.BY, p[:, 2] - B.BZ; a = np.arctan2(px, -pz); t, w = straw(p, n, m, a * 120 + py * 300); k = np.abs(np.sin(a * 11 + (py + .15 + .0032 * a) * 26)) < .13; t -= .09 * k; w += .08 * k
    d = np.hypot(px, py + .085); near_ = (pz < 0) * ramp(.07, .03, d); w += .12 * near_; t -= .06 * near_ * (d > .034); return np.full(len(p), SCARF), t, w, m["rough"]
def brass_paint(p, n, m):
    old = ramp(.52, .72, clouds(p, .030, 51)) * (1 - m["edge"]) + .7 * m["gap"]; return np.full(len(p), BRASS), m["tone"] + .06 * m["edge"] - .10 * old, m["warm"] - .30 * old, .34 + .30 * m["gap"] + .12 * (m["chance"] - .5) + .18 * old
def honey_paint(p, n, m):
    h = np.clip((p[:, 1] - .955) / .09, 0, 1); bubble = clouds(p, .008, 61) > .72; a = np.where((h > .62 + .1 * clouds(p, .02, 62)) | bubble, CORE, FLAME); return a, .46 + .30 * h + .15 * bubble, np.full(len(p), .5), np.full(len(p), .3)
def door_paint(p, n, m):
    d = np.hypot(p[:, 0] - B.BX, p[:, 1] - B.BY + .085); return np.where(d < .014, CORE, FLAME), .70 - .9 * np.clip(d / .03, 0, 1) * .4, np.full(len(p), .5), np.full(len(p), .9)

c = np.array([H.HX, H.HY, H.HZ])
def head(f, lo, hi, *a, **k): return Part(f, c + lo, c + hi, *a, **k)
parts = [
    head(H.skull, (-.13, -.262, -.17), (.13, .17, .15), .0015, 7000, "skin", 1.0, skin_paint, head_who, rough=.58), head(H.eyes, (-.07, -.04, .03), (.07, .04, .1), .0015, 700, "skin", 1.5, eyes_paint, only("Head"), rough=.2),
    head(H.hair, (-.14, -.12, -.24), (.14, .19, .14), .0013, 13000, "skin", 1.0, hair_paint, only("Head"), rough=.6),
    Part(B.jacket, (-.56, .90, -.24), (.56, 1.62, .24), .0024, 21000, "cloth", 1.1, jacket_paint, jacket_who, rough=.84), Part(B.skirt, (-.44, .36, -.40), (.44, 1.12, .40), .0030, 11000, "cloth", .85, skirt_paint, skirt_who, rough=.88),
    Part(B.breeches, (-.24, .40, -.16), (.24, 1.12, .16), .0028, 3500, "cloth", .7, breeches_paint, legs_who, rough=.86), head(H.band, (-.36, -.30, -.36), (.36, .2, .36), .0020, 10000, "cloth", .8, band_paint, band_who, rough=.9),
    head(H.hat, (-.31, -.06, -.32), (.31, .24, .32), .0020, 9000, "cloth", .9, hat_paint, only("Head"), rough=.8), Part(B.hive, (-.17, 1.05, -.42), (.17, 1.44, -.10), .0021, 9000, "cloth", 1.1, hive_paint, only("Chest"), rough=.85),
    Part(B.harness, (-.27, .94, -.25), (.27, 1.56, .24), .0018, 6500, "leather", 1.0, leather_paint(LEATHER), harness_who, rough=.55), Part(B.board, (-.17, 1.04, -.43), (.17, 1.34, -.10), .0018, 2500, "leather", .9, leather_paint(LEATHER), only("Chest"), rough=.55),
    Part(B.glove, (-.66, .74, -.14), (.66, 1.25, .14), .0017, 14000, "leather", 1.2, glove_paint, hand_who, rough=.55), Part(B.boots, (-.2, -.01, -.13), (.2, .58, .25), .0017, 15000, "leather", 1.0, boots_paint, boots_who, rough=.5),
    Part(B.bellows, (-.40, .85, -.20), (-.08, 1.15, .14), .0018, 1200, "leather", .9, leather_paint(LEATHER), only("Hips"), rough=.6),
    Part(B.brass, (-.50, .80, -.20), (.50, 1.50, .24), .0016, 14000, "metal", 1.2, brass_paint, brass_who, rough=.35), head(H.rings, (-.11, -.08, -.04), (.11, -.02, .03), .0010, 900, "metal", 1.0, brass_paint, only("Head"), rough=.3),
    Part(B.iron, (-.40, .85, -.20), (-.08, 1.15, .14), .0018, 4000, "metal", 1.0, iron_paint, only("Hips"), rough=.5),
    Part(B.honey, (-.22, .92, -.02), (.27, 1.07, .18), .0016, 2000, "glow", 1.0, honey_paint, only("Hips"), rough=.3), Part(B.door, (-.04, 1.09, -.39), (.04, 1.19, -.34), .0015, 300, "glow", 1.0, door_paint, only("Chest"), rough=.9),
]
if __name__ == "__main__":
    fire("beekeeper", parts, bones, springs, dict(skin=2048, cloth=2048, leather=2048, metal=1024, glow=256), OUT, ROUGH, os.environ.get("ONLY", "").split() or None,
         palette=dict(main="#a79a7c", second="#2f2530", lining="#70481f", scarf="#98783f", trousers="#4d3f38", leather="#4a3022", boots="#2d2220", skin="#6d412c", hair="#8d8a88", iron="#2b2f36", brass="#9a7428", eyes="#b07a2a",
                      pupils="#16181c", flame="#f09a1c", lips="#6a2f2b", core="#ffdf8a"),
         height=1.84, heft=.45, girth=.78, slots=dict(head=["skull", "eyes", "hair", "rings"], hat=["hat", "band"], back=["hive", "board", "door"]),
         crown=dict(at=[0, H.HY + .058, H.HZ - .004], size=[.0900, .1045]), rest=[0, 1.225, -.128], room=[[-.90, 0, -.60], [.90, 2.10, .60]])
