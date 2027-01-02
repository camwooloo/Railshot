"""Packs the library of motions: python library.py AJIAN [library.bin]

AJIAN is a copy of https://github.com/Ajian-Motion/ajian-motion (MIT license; needs numpy, scipy and Node.js). Only its motions and its
engine are used, never its character, which has a license of its own. What goes in stands in library.txt. Made motions are kept in
~/.cache/railshot-motions, so that only new ones take time.

The file: "RSMO", 1, the length of a JSON list (both u32), the list, and then each motion, squeezed by itself with zlib: 207 columns
(the hips in quarter millimetres, 51 turns as x y z w in 1/8192), each as the change of the change from picture to picture, at 30 a second."""
import sys, os, json, struct, subprocess, hashlib, zlib
from concurrent.futures import ThreadPoolExecutor
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__)); RATE = 30; KEEP = os.path.expanduser("~/.cache/railshot-motions")

def rows():
    for l in open(os.path.join(HERE, "library.txt"), encoding="utf8"):
        if l.strip() and l[0] != "#": yield [x.strip() for x in l.rstrip("\n").split("|")]

def made(home, source, settings):
    """The motion as JSON: one that lies there, or a new one."""
    if "/" in source and not settings: return json.load(open(f"{home}/Motions/JSON/{source}.json"))
    if source.startswith("example "): return json.load(open(f"{home}/examples/{source[8:]}.json"))
    os.makedirs(KEEP, exist_ok=True); key = hashlib.sha256(f"{source}|{settings}".encode()).hexdigest()[:16]; out = f"{KEEP}/{key}.json"
    if not os.path.exists(out):
        if source == "scene":
            s = f"{KEEP}/{key}.scene"; json.dump(dict(label="scene", **json.loads(settings)), open(s, "w")); how = ["--scene", s]
        else: how = ["--preset", source] + [x for s in settings.split() for x in ("--set", s)]
        r = subprocess.run([sys.executable, "motion.py", *how, "--out", out], cwd=home, capture_output=True, text=True)
        if r.returncode: raise SystemExit(f"{source} {settings}: {r.stderr.strip().splitlines()[-1]}")
    return json.load(open(out))

def pack(j):
    P = np.array(j["poses"], float); T = float(j["duration"]); n = max(round(T * RATE), 1); t = np.linspace(0, len(P) - 1, n + 1); i = np.minimum(t.astype(int), len(P) - 2); k = (t - i)[:, None]
    Q = P[:, 3:].reshape(len(P), 51, 4).copy()
    for f in range(1, len(Q)): Q[f][(Q[f] * Q[f - 1]).sum(1) < 0] *= -1
    R = Q[i] * (1 - k[..., None]) + Q[i + 1] * k[..., None]; R /= np.linalg.norm(R, axis=2, keepdims=True); H = P[i, :3] * (1 - k) + P[i + 1, :3] * k
    A = np.concatenate([np.rint(H * 4000), np.rint(R.reshape(n + 1, -1) * 8192)], 1).astype(np.int64)
    A[1:] = np.diff(A, axis=0); A[2:] = np.diff(A[1:], axis=0); v = A.T.ravel(); z = np.where(v < 0, -2 * v - 1, 2 * v).tolist(); b = bytearray()
    for x in z:
        while x > 127: b.append(x & 127 | 128); x >>= 7
        b.append(x)
    return n + 1, T, zlib.compress(bytes(b), 9)

if __name__ == "__main__":
    home = os.path.abspath(sys.argv[1]); out = sys.argv[2] if len(sys.argv) > 2 else os.path.join(HERE, "../../crates/engine/src/motion/library.bin"); L = list(rows())
    with ThreadPoolExecutor(4) as pool: all_ = list(pool.map(lambda r: pack(made(home, r[2], r[3])), L))
    head, body = [], b""
    for (name, group, source, _, note), (n, T, b) in zip(L, all_):
        e = dict(name=name, group=group, frames=n, seconds=round(T, 4), bytes=len(b))
        if note.startswith("loop"): e["steps"] = float(note.split()[1])
        head.append(e); body += b
    h = json.dumps(head, separators=(",", ":"), ensure_ascii=False).encode(); data = b"RSMO" + struct.pack("<II", 1, len(h)) + h + body
    open(out, "wb").write(data); print(len(L), "motions,", round(sum(e["seconds"] for e in head)), "seconds,", round(len(data) / 1e6, 2), "MB")
