"""Pictures of a hero in clay, without baking: python show.py bellfounder [part,part|all] [-o file] [-c x,y,z] [-s how high] [-h coarse]. In the colours of its palette."""
import sys, os, importlib, ast
from kiln import *
import look
def main():
    a = sys.argv[1:]; opt = lambda k, d: a.pop(a.index(k) + 1) if k in a else d; out, mid, high, coarse, turns = opt("-o", "show.png"), opt("-c", "0,1,0"), float(opt("-s", 2.3)), float(opt("-h", 1.5)), opt("-t", "0,-.75,1.57,2.7"); a = [x for x in a if not x.startswith("-")]
    name = a[0]; M = importlib.import_module(name); want = None if len(a) < 2 or a[1] == "all" else a[1].split(","); areas = "main second lining scarf trousers leather boots skin hair iron brass eyes pupils flame lips core".split()
    pal = np.array([[(int(M.PALETTE.get(k, "#808080")[i:i + 2], 16) / 255) ** 2.2 for i in (1, 3, 5)] for k in areas]); meshes = []
    for p in M.parts:
        if want and p.name not in want: continue
        v, t, value = mould(p.f, p.lo, p.hi, p.h * coarse, 10 ** 9); n = unit(slope(value, v, .0012)); r = .0035; bend = sum(value(v + np.array(d) * r) for d in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))) / 6 / r; z = np.zeros(len(v))
        m = dict(tone=z + .5, warm=z + .5, gap=z, bend=bend, edge=ramp(.1, .42, bend), crease=ramp(-.02, -.3, bend), rough=z + .5, chance=z + .5, light=z); ar, tone, *_ = p.paint(v, n, m); W = p.who(v); s = sum(W.values())
        print(f"{p.name:12} {len(t):8} bones {np.min(s):.2f} {np.max(s):.2f}"); meshes.append((v, t, n, pal[ar.astype(int)] * (.35 + 1.3 * np.clip(tone, 0, 1))[:, None]))
    size = (520, 760); T = [float(x) for x in turns.split(",")]; o = Image.new("RGB", (size[0] * len(T), size[1]))
    for i, w in enumerate(T): look.picture(meshes, out, w, tuple(float(v) for v in mid.split(",")), high, size); o.paste(Image.open(out), (size[0] * i, 0))
    o.save(out)
main()
