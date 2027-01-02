"""Movements for heroes, made in code: where the hips, chest, head, hands and feet are at a few moments, and how heavy it all is.

A movement is a set of tracks with keys. Feet are placed on the ground and stay there: the legs follow from the hips and the feet, and never
the other way round. Hands hang and swing from the shoulder, or are put somewhere. Angles are in degrees, places in metres, and the figure
looks towards +Z with its left side at +X. `write` puts all movements into one GLB, which Blender opens too.

  hip   place beside where they rest (x, y, z)          hr ch hd  how hips, chest and head are turned, as seen from outside:
  fl fr foot: x, z, height, pitch (toes up +), yaw                forward, to the left, over to the right
  al ar arm that hangs: forward, out, twist, elbow, palm down, wrist
  hl hr_ hand that is put somewhere (x, y, z), gl gr how much of that counts, el er where the elbow points
  cl cr how far the hand is closed, sl sr shoulder: up, forward"""
import json, math, struct
import numpy as np

FPS = 30
BASE = dict(hip=(0, -.03, 0), hr=(0, 0, 0), ch=(0, 0, 0), hd=(0, 0, 0), fl=(.16, .02, 0, 0, 12), fr=(-.16, -.02, 0, 0, -12), al=(4, 16, 0, 22, 0, 0), ar=(4, 16, 0, 22, 0, 0),
            hl=(0, 0, 0), hr_=(0, 0, 0), gl=(0,), gr=(0,), el=(.8, -.6, -.3), er=(-.8, -.6, -.3), cl=(.35,), cr=(.35,), sl=(0, 0), sr=(0, 0))

# Turns as numbers x, y, z, w

def q(axis, deg):
    a = np.asarray(axis, float); a = a / np.linalg.norm(a); h = math.radians(deg) / 2
    return np.append(a * math.sin(h), math.cos(h))
def mul(a, b):
    ax, ay, az, aw = a; bx, by, bz, bw = b
    return np.array([aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz])
def inv(a): return np.array([-a[0], -a[1], -a[2], a[3]])
def rot(a, v): u = a[:3]; t = 2 * np.cross(u, v); return v + a[3] * t + np.cross(u, t)
def slerp(a, b, t):
    d = float(a @ b)
    if d < 0: b, d = -b, -d
    if d > .9995: r = a + (b - a) * t; return r / np.linalg.norm(r)
    w = math.acos(d); return (math.sin((1 - t) * w) * a + math.sin(t * w) * b) / math.sin(w)
def turn(e): return mul(mul(q((0, 1, 0), e[1]), q((1, 0, 0), e[0])), q((0, 0, 1), e[2]))
def frame(x, y):
    """The turn whose first axis is x and whose second lies towards y."""
    x = x / np.linalg.norm(x); y = y - x * (x @ y); y = y / np.linalg.norm(y); m = np.stack([x, y, np.cross(x, y)], 1); t = np.trace(m)
    if t > 0: s = math.sqrt(t + 1) * 2; r = [(m[2, 1] - m[1, 2]) / s, (m[0, 2] - m[2, 0]) / s, (m[1, 0] - m[0, 1]) / s, s / 4]
    else:
        i = int(np.argmax(np.diag(m))); j, k = (i + 1) % 3, (i + 2) % 3; s = math.sqrt(max(1 + m[i, i] - m[j, j] - m[k, k], 1e-12)) * 2; r = [0, 0, 0, (m[k, j] - m[j, k]) / s]
        r[i], r[j], r[k] = s / 4, (m[j, i] + m[i, j]) / s, (m[k, i] + m[i, k]) / s
    return np.array(r)

# Tracks

def curve(keys, t, loop=None):
    """Through all keys, without going past any of them. Keys of the same value hold still."""
    keys = sorted({round(k[0], 4): k[1] for k in keys}.items()); T = np.array([k[0] for k in keys], float); V = np.array([k[1] for k in keys], float)
    if len(T) == 1: return np.repeat(V, len(t), 0)
    if loop: T = np.concatenate([T[-2:] - loop, T, T[:2] + loop]) if len(T) > 1 else T; V = np.concatenate([V[-2:], V, V[:2]])
    h = np.diff(T)[:, None]; d = np.diff(V, axis=0) / h; m = np.zeros_like(V)
    a, b = d[:-1], d[1:]; w1, w2 = 2 * h[1:] + h[:-1], h[1:] + 2 * h[:-1]; ok = a * b > 0
    m[1:-1][ok] = ((w1 + w2) / (w1 / np.where(ok, a, 1) + w2 / np.where(ok, b, 1)))[ok]
    t = np.clip(t, T[0], T[-1]); i = np.clip(np.searchsorted(T, t, "right") - 1, 0, len(T) - 2); H = h[i]; u = ((t - T[i])[:, None]) / H
    return (2 * u ** 3 - 3 * u ** 2 + 1) * V[i] + (u ** 3 - 2 * u ** 2 + u) * H * m[i] + (-2 * u ** 3 + 3 * u ** 2) * V[i + 1] + (u ** 3 - u ** 2) * H * m[i + 1]

def heavy(x, dt, loop, hz, damp):
    """What hangs on something comes a little later and swings a little past it."""
    w = 2 * math.pi * hz; n = 8; h = dt / n; y = x[0].astype(float).copy(); v = np.zeros_like(y); out = np.zeros_like(x, float); m = len(x)
    for r in range(4 if loop else 1):
        for i in range(m):
            a, b = x[i - 1] if (i or loop) else x[0], x[i]
            if i == 0 and loop: a = x[m - 2]; b = x[m - 1]
            for k in range(n if (i or loop) else 0):
                g = a + (b - a) * (k + 1) / n; v += (w * w * (g - y) - 2 * damp * w * v) * h; y = y + v * h
            out[i] = y
    return out

class Move:
    def __init__(s, name, seconds, loop=False, soft=None, base=None, start=None, end=None):
        s.name, s.seconds, s.loop = name, seconds, loop; s.n = round(seconds * FPS); s.t = np.arange(s.n + 1) / s.n * seconds; s.keys = {}; s.raw = {}; s.world = []; s.soft = soft or {}; s.base = {**BASE, **(base or {})}
    def at(s, t, **parts):
        for k, v in parts.items(): s.keys.setdefault(k, []).append((t, np.atleast_1d(v)))
        return s
    def hand(s, t, side, at, pole=None, **parts):
        """Put a hand at a place as seen from outside, wherever the chest is at that moment."""
        s.world.append((t, side, np.array(at, float), pole)); return s.at(t, **{"g" + side: 1}, **parts)
    def tracks(s, body=None):
        if s.world:
            c = {k: (curve(sorted(s.keys[k], key=lambda e: e[0]), np.array([w[0] for w in s.world]), s.seconds if s.loop else None) if k in s.keys else np.repeat(np.array(s.base[k], float)[None], len(s.world), 0)) for k in ("hip", "hr", "ch")}
            for i, (t, side, at, pole) in enumerate(s.world):
                W, P = body.trunk(c["hip"][i], c["hr"][i], c["ch"][i]); s.at(t, **{"hl" if side == "l" else "hr_": rot(inv(W), at - P) + body.at[body.i["Chest"]]})
                if pole is not None: s.at(t, **{"e" + side: rot(inv(W), np.array(pole, float))})
            s.world = []
        out = {}
        for k, b in s.base.items():
            if k in s.raw: x = np.asarray(s.raw[k], float)
            elif k in s.keys: x = curve(sorted(s.keys[k], key=lambda e: e[0]), s.t, s.seconds if s.loop else None)
            else: x = np.repeat(np.atleast_1d(np.array(b, float))[None], s.n + 1, 0)
            if k in s.soft: x = heavy(x, 1 / FPS * s.seconds / (s.n / FPS), s.loop, *s.soft[k])
            out[k] = x
        return out

# The body

HEEL, BALL = -.072, .114
class Body:
    def __init__(s, bones, heel=HEEL, ball=BALL, toes=72):
        s.heel, s.ball, s.toes = heel, ball, toes
        s.names = [b[0] for b in bones]; s.parent = [None if b[1] is None else s.names.index(b[1]) for b in bones]; s.at = np.array([b[2] for b in bones], float); s.i = {n: k for k, n in enumerate(s.names)}
        s.local = np.array([a - (s.at[p] if p is not None else 0) for a, p in zip(s.at, s.parent)])
    def trunk(s, hip, hr, ch):
        H, C = turn(hr), turn(ch); P = s.at[0] + hip; S = slerp(H, C, .5); a, b = s.i["Spine"], s.i["Chest"]; return C, P + rot(H, s.local[a]) + rot(S, s.local[b])
    def ankle(s, side, f):
        """Where the ankle is for a foot that rolls over its heel or its ball, and how the foot and the toes are turned."""
        x, z, h, pitch, yaw = f; A = s.at[s.i[side + "Foot"]]; Y = q((0, 1, 0), yaw); z0 = s.ball if pitch < 0 else s.heel
        P = q((1, 0, 0), -pitch); a = np.array([0, A[1], 0 - 0.]); pivot = np.array([0, 0, z0]); return np.array([x, h, z]) + rot(Y, pivot + rot(P, a - pivot)), mul(Y, P)
    def pose(s, c, k, note):
        """One moment: how every bone is turned in its parent, and where the hips are."""
        W = {}; P = {}; I = s.i; at = s.at; g = lambda n: c[n][k]
        P["Hips"] = at[0] + g("hip"); W["Hips"] = turn(g("hr")); W["Chest"] = turn(g("ch")); W["Head"] = turn(g("hd"))
        W["Spine"] = slerp(W["Hips"], W["Chest"], .5); W["Neck"] = slerp(W["Chest"], W["Head"], .5)
        def child(n):
            p = s.names[s.parent[I[n]]]; P[n] = P[p] + rot(W[p], s.local[I[n]])
        for n in ("Spine", "Chest", "Neck", "Head"): child(n)
        for sg, side, lo in ((1, "Left", "l"), (-1, "Right", "r")):
            # The leg
            up, low, foot, toes = (side + n for n in ("UpperLeg", "LowerLeg", "Foot", "Toes")); child(up); f = g("f" + lo)
            A, F = s.ankle(side, f); d = A - P[up]; L = np.linalg.norm(d); a, b = np.linalg.norm(s.local[I[low]]), np.linalg.norm(s.local[I[foot]]); most = (a + b) * .9985
            if L > most: note["far"].append((k, side, L - most)); A = P[up] + d * most / L; d = A - P[up]; L = most
            L = max(L, .25); yaw = math.radians(f[4]) * .8 + math.radians(g("hr")[1]) * .2; ahead = np.array([math.sin(yaw) + sg * .06, 0.05, math.cos(yaw)]); u = d / np.linalg.norm(d); ahead = ahead - u * (ahead @ u); ahead /= np.linalg.norm(ahead)
            x = (a * a - b * b + L * L) / (2 * L); y = math.sqrt(max(a * a - x * x, 0)); K = P[up] + u * x + ahead * y
            for n, v, r in ((up, K - P[up], s.local[I[low]]), (low, A - K, s.local[I[foot]])):
                v = v / np.linalg.norm(v); side_ax = np.cross(u, ahead); W[n] = mul(frame(v, side_ax), inv(frame(r, np.cross(np.array([0, -1., 0]), np.array([0, 0, 1.])))))
            P[low], P[foot] = K, A; W[foot] = F; child(toes)
            # Toes stay on the ground while the heel is up.
            flat = float(np.clip(-f[3], 0, s.toes)) * float(np.clip(1 - f[2] / .07, 0, 1)); W[toes] = mul(F, q((1, 0, 0), -flat - 8 * float(np.clip(f[3] / 25, 0, 1))))
            note["soles"][side].append((f.copy(), (A - s.ankle(side, f)[0])))
            # The arm
            sh, ua, la, hand, fin, grip = (side + n for n in ("Shoulder", "UpperArm", "LowerArm", "Hand", "Fingers", "Grip")); C = W["Chest"]
            lift, fwd = g("s" + lo); W[sh] = mul(C, mul(q((0, 0, 1), sg * lift), q((0, 1, 0), -sg * fwd))); child(sh); child(ua)
            swing, out, twist, elbow, palm, wrist = g("a" + lo); R = mul(mul(q((1, 0, 0), -swing), q((0, 0, 1), sg * out)), q((0, 1, 0), -sg * twist)); R = mul(C, R)
            d0 = rot(R, np.array([0, -1., 0])); z0 = rot(R, np.array([0, 0, 1.])); e = math.radians(elbow); d1 = d0 * math.cos(e) + z0 * math.sin(e); ax = np.cross(d0, z0)
            r0 = s.local[I[la]] / np.linalg.norm(s.local[I[la]]); rest = frame(r0, np.cross(r0, np.array([0, 0, 1.]))); fk = [mul(frame(d0, ax), inv(rest)), mul(frame(d1, ax), inv(rest))]
            w = float(np.clip(g("g" + lo)[0], 0, 1))
            if w > 0:
                T = P["Chest"] + rot(C, g("hl" if sg > 0 else "hr_") - at[I["Chest"]]); pole = rot(C, g("e" + lo)); d = T - P[ua]; a, b = np.linalg.norm(s.local[I[la]]), np.linalg.norm(s.local[I[hand]]); L = np.linalg.norm(d); u = d / L
                if L > (a + b) * .995: note["reach"].append((k, side, round(L - a - b, 3)))
                L = min(max(L, .12), (a + b) * .995); x = (a * a - b * b + L * L) / (2 * L); y = math.sqrt(max(a * a - x * x, 0)); pole = pole - u * (pole @ u); pole /= np.linalg.norm(pole)
                v0 = u * x + pole * y; v1 = u * L - v0; n = np.cross(v0, v1); n = n / max(np.linalg.norm(n), 1e-9); fk = [slerp(o, mul(frame(v, n), inv(rest)), w) for o, v in zip(fk, (v0, v1))]
            W[ua] = fk[0]; child(la); roll = lambda deg: q(r0, -sg * deg); W[la] = mul(fk[1], roll(palm * .45)); child(hand); W[hand] = mul(mul(fk[1], roll(palm)), q((0, 0, 1), -sg * wrist)); child(fin)
            cl = float(g("c" + lo)[0]); W[fin] = mul(W[hand], q((0, 0, 1), -sg * 80 * cl)); child(grip); W[grip] = mul(W[fin], q((0, 0, 1), -sg * 95 * cl))
        turns = np.zeros((len(s.names), 4)); turns[:, 3] = 1
        for n, w in W.items(): p = s.parent[I[n]]; turns[I[n]] = w if p is None else mul(inv(W[s.names[p]]), w)
        return turns, P["Hips"], P
    def bake(s, m):
        c = m.tracks(s); note = dict(far=[], reach=[], soles=dict(Left=[], Right=[])); T = []; H = []; S = []
        for k in range(m.n + 1): t, h, p = s.pose(c, k, note); T.append(t); H.append(h); S.append(p)
        T, H = np.array(T), np.array(H)
        for k in range(1, len(T)): T[k][(T[k] * T[k - 1]).sum(1) < 0] *= -1
        return T, H, S, c, note
    def globals(s, turns, hips):
        W, P = [], []
        for k, p in enumerate(s.parent):
            if p is None: W.append(turns[k]); P.append(hips)
            else: W.append(mul(W[p], turns[k])); P.append(P[p] + rot(W[p], s.local[k]))
        return np.array(W), np.array(P)

def check(body, m, speed=0.):
    """Says what is wrong with a movement: feet that slide or sink, legs that are too short, jerks, and ends that don't meet."""
    T, H, S, c, note = body.bake(m); dt = m.seconds / m.n; say = []
    for side in ("Left", "Right"):
        f = np.array([a for a, _ in note["soles"][side]]); off = np.array([b for _, b in note["soles"][side]]); on = f[:, 2] < .002; slide = [np.hypot(f[i + 1, 0] - f[i, 0], f[i + 1, 1] - f[i, 1] + speed * dt) for i in range(len(f) - 1) if on[i] and on[i + 1]]
        if slide and max(slide) > .006: say.append(f"{side} foot slides {max(slide) * 100:.1f} cm in a picture, {sum(slide) * 100:.0f} in all")
        o = np.linalg.norm(off, axis=1); 
        if o.max() > .004: say.append(f"{side} leg too short by {o.max() * 100:.1f} cm at {m.t[o.argmax()]:.2f}" + (" ON GROUND" if (o * on).max() > .004 else ""))
    if note["reach"]: say.append(f"arm out of reach {max(note['reach'], key=lambda r: r[2])}")
    ang = lambda a, b: np.degrees(2 * np.arccos(np.clip(np.abs((a * b).sum(-1)), 0, 1))); v = ang(T[1:], T[:-1]) / dt; jerk = np.abs(np.diff(v, axis=0)); i = np.unravel_index(jerk.argmax(), jerk.shape)
    say.append(f"largest jolt {jerk.max():.0f} deg/s at {m.t[i[0] + 1]:.2f} {body.names[i[1]]}")
    if m.loop: e = ang(T[0], T[-1]).max(); e2 = np.abs((T[1] - T[0]) - (T[-1] - T[-2])).max(); say.append(f"ends apart {e:.2f} deg, {np.linalg.norm(H[0] - H[-1]) * 100:.2f} cm, kink {e2:.3f}")
    return say

def write(file, body, moves):
    """All movements as animations of the bones, in one GLB."""
    blob = bytearray(); views, acc, anims = [], [], []
    def put(a, kind, **more):
        a = np.ascontiguousarray(a.astype(np.float32)); views.append(dict(buffer=0, byteOffset=len(blob), byteLength=a.nbytes)); blob.extend(a.tobytes()); acc.append(dict(bufferView=len(views) - 1, componentType=5126, count=len(a), type=kind, **more)); return len(acc) - 1
    for m in moves:
        T, H, *_ = body.bake(m); t = put(m.t, "SCALAR", min=[0.], max=[float(np.float32(m.seconds))]); ch, sa = [], []
        def add(node, path, a, kind): ch.append(dict(sampler=len(sa), target=dict(node=node, path=path))); sa.append(dict(input=t, output=put(a, kind), interpolation="LINEAR"))
        add(0, "translation", H, "VEC3")
        for k in range(len(body.names)):
            if np.abs(T[:, k, :3]).max() > 1e-5: add(k, "rotation", T[:, k] / np.linalg.norm(T[:, k], axis=1, keepdims=True), "VEC4")
        anims.append(dict(name=m.name, channels=ch, samplers=sa))
    kids = lambda k: [i for i, p in enumerate(body.parent) if p == k]
    nodes = [dict(name=n, translation=[round(float(v), 5) for v in body.local[k]], **(dict(children=kids(k)) if kids(k) else {})) for k, n in enumerate(body.names)]
    doc = dict(asset=dict(version="2.0", generator="Railshot heroes"), buffers=[dict(byteLength=len(blob))], bufferViews=views, accessors=acc, animations=anims, nodes=nodes, scenes=[dict(nodes=kids(None))], scene=0)
    j = json.dumps(doc, separators=(",", ":")).encode(); j += b" " * (-len(j) % 4)
    open(file, "wb").write(struct.pack("<4sII", b"glTF", 2, 28 + len(j) + len(blob)) + struct.pack("<I4s", len(j), b"JSON") + j + struct.pack("<I4s", len(blob), b"BIN\0") + blob)

# Going along

def bump(x, at, wide): d = (x - at + .5) % 1 - .5; return np.exp(-(d / wide) ** 2)
def foot_path(ph, v, T, d, front, width, yaw, strike, off, lift, when, tuck):
    """One foot of a step that repeats: on the ground for the part `d`, where it goes back exactly as fast as the body goes ahead."""
    ph = ph % 1; go = v * T; z0 = front; z1 = front - go * d
    if ph < d:
        u = ph / d; roll = strike * max(1 - u / .16, 0) ** 1.5 ; k = max((u - .52) / .48, 0); return [width, z0 - go * ph, 0, roll - off * k ** 1.9, yaw]
    u = (ph - d) / (1 - d); D = 1 - d; m0 = m1 = -go * D
    # Leaves and comes down at the speed of the ground.
    s = lambda u: (2 * u ** 3 - 3 * u ** 2 + 1) * z1 + (u ** 3 - 2 * u ** 2 + u) * m0 + (-2 * u ** 3 + 3 * u ** 2) * z0 + (u ** 3 - u ** 2) * m1 * .6
    e = math.log(.5) / math.log(when); h = lift * math.sin(math.pi * u ** e) ** 1.25
    a = -off * (1 - u) ** 1.2 * math.cos(min(u * 1.1, 1) * math.pi / 2) - tuck * math.sin(math.pi * min(u / .75, 1)) ** 2; b = strike * (max(u - .55, 0) / .45) ** 1.3
    return [width, s(u), h, a + b, yaw]

def finish(folder, body, all):
    """Plain into the file that was asked for, or packed beside the hero's shape, as `tools/heroes/small.py` does it."""
    import sys
    to = sys.argv[1] if len(sys.argv) > 1 else f"{folder}/moves.glb"; write(to, body, all)
    if len(sys.argv) < 2:
        import small
        data = small.small(open(to, "rb").read()); open(to, "wb").write(data)

def main(file, name, moves, speed):
    """What every list of movements does when it is started: says what is wrong with each, and writes them all beside the hero's shape."""
    import os, sys
    folder = os.path.join(os.path.dirname(os.path.abspath(file)), "../../crates/engine/src/kit/hero", name); body = Body([(b["name"], b["parent"], b["at"]) for b in json.load(open(f"{folder}/hero.json"))["bones"]]); all = [m() for m in moves]
    for m in all: print(f"{m.name:8}", "; ".join(check(body, m, speed.get(m.name, 0))))
    finish(folder, body, all)
