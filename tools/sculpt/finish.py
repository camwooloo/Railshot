"""Paints a sculpted weapon, and bakes its depth, creases and wear into pictures for a light model.
python finish.py look SCULPT OUT.png [side|front|back|top|held] [samples]      a picture to judge it by
python finish.py bake SCULPT OUT_FOLDER [size]                                 the model and its pictures"""
import sys, os, math, importlib, numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy, bmesh
from PIL import Image
import small
from sculpt import SLOTS

# x from LOW to HIGH lies across the picture of engraved lines, in centimetres.
LOW, HIGH = (-38.0, -16.5), (60.0, 18.5)

def scene(samples=32):
    bpy.ops.wm.read_factory_settings(use_empty=True); s = bpy.context.scene
    s.render.engine = "CYCLES"; s.cycles.device = "CPU"; s.cycles.samples = samples; s.cycles.use_denoising = True; s.render.threads_mode = "AUTO"
    s.view_settings.view_transform = "AgX"; s.view_settings.look = "AgX - Medium High Contrast"; return s

def seen(v, f, rays=64):
    """Which triangles can be seen from anywhere, with the other half beside them."""
    import trimesh
    full = trimesh.Trimesh(np.concatenate([v, v * [1, 1, -1]]), np.concatenate([f, f[:, ::-1] + len(v)]), process=False); rng = np.random.default_rng(1)
    d = rng.normal(size=(rays, 3)); d /= np.linalg.norm(d, axis=1)[:, None]; t = v[f]; n = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]); n /= np.maximum(np.linalg.norm(n, axis=1), 1e-12)[:, None]; ok = np.zeros(len(f), bool)
    for w in ((1 / 3, 1 / 3, 1 / 3), (.8, .1, .1), (.1, .8, .1), (.1, .1, .8), (.48, .48, .04), (.04, .48, .48), (.48, .04, .48), (.6, .3, .1), (.1, .6, .3), (.3, .1, .6)):
        o = (t * np.array(w)[None, :, None]).sum(1) + n * .004
        for q in d:
            i = np.where(~ok & (n @ q > .02))[0]
            if len(i): ok[i] |= ~full.ray.intersects_any(o[i], np.repeat(q[None], len(i), 0))
    return ok

def unfold(o, size):
    """Lays the surface out on the picture, every part of it in the same size."""
    import xatlas
    m = o.data; n = len(m.vertices); v = np.zeros(n * 3, np.float32); m.vertices.foreach_get("co", v); f = np.zeros(len(m.loops), np.int32); m.loops.foreach_get("vertex_index", f); f = f.reshape(-1, 3)
    c = xatlas.ChartOptions(); c.max_cost = 8; c.normal_deviation_weight = .8; c.roundness_weight = 0; c.straightness_weight = .5; c.normal_seam_weight = .5; c.max_iterations = 4
    k = 34.0
    for _ in range(14):
        a = xatlas.Atlas(); a.add_mesh(v.reshape(-1, 3), f.astype(np.uint32)); p = xatlas.PackOptions(); p.padding = 3; p.bilinear = True; p.texels_per_unit = k * size / 2048; p.resolution = 0; a.generate(c, p)
        if max(a.width, a.height) <= size: break
        k *= max(.93, min(.985, size / max(a.width, a.height)))
    _, i, uv = a[0]; uv = uv[i.reshape(-1)] * [a.width / size, a.height / size]
    m.uv_layers.new(name="UVMap").data.foreach_set("uv", uv.astype(np.float32).ravel()); print(a.chart_count, "pieces,", round(k * size / 2048, 1), "dots a centimetre,", len(f) * 2, "triangles")

class One:
    """ember:rifle is the rifle in ember.py: a function for the shape, and art_rifle for its engraved lines. orrery_rifle alone is a file for one weapon."""
    def __init__(s, name):
        file, _, part = name.partition(":"); m = importlib.import_module(file); s.PAINTS = m.PAINTS; s.make = getattr(m, part or "make"); draw = getattr(m, f"art_{part}" if part else "art", None)
        s.art = draw or (lambda: np.zeros((64, 64, 3), np.float32))
def build(name, art, both=True):
    mod = One(name); S = mod.make(); v, f, slot, part = S.done()
    ok = np.zeros(len(f), bool)
    for p in np.unique(part): i = np.where(part == p)[0]; ok[i] = seen(v, f[i])
    f, slot, part = f[ok], slot[ok], part[ok]
    v = np.stack([v[:, 0], -v[:, 2], v[:, 1]], 1)
    m = bpy.data.meshes.new("gun"); m.from_pydata(v.tolist(), [], f.tolist()); o = bpy.data.objects.new("gun", m); bpy.context.collection.objects.link(o)
    for i, n in enumerate(SLOTS): m.materials.append(paint(n, mod.PAINTS[n] if hasattr(mod, "PAINTS") else None, art))
    m.polygons.foreach_set("material_index", slot.astype(np.int32)); names = ["body", "magazine", "action"]
    a = m.attributes.new("part", "INT", "FACE"); a.data.foreach_set("value", np.array([names.index(p) for p in part], dtype=np.int32))
    b = bmesh.new(); b.from_mesh(m); bmesh.ops.remove_doubles(b, verts=b.verts, dist=.004); bmesh.ops.dissolve_degenerate(b, edges=b.edges, dist=.002); bmesh.ops.triangulate(b, faces=[q for q in b.faces if len(q.verts) > 3]); b.to_mesh(m); b.free()
    bpy.context.view_layer.objects.active = o; o.select_set(True); bpy.ops.object.shade_smooth_by_angle(angle=math.radians(32))
    return S, o, mod

def picture(name, a, color=False):
    """An array of rows from above, as a picture in Blender."""
    h, w = a.shape[:2]; im = bpy.data.images.new(name, w, h, alpha=False, float_buffer=False); im.colorspace_settings.name = "sRGB" if color else "Non-Color"
    im.pixels.foreach_set(np.dstack([a[::-1], np.ones((h, w), np.float32)]).astype(np.float32).ravel()); im.pack(); return im

class Nodes:
    def __init__(s, mat): mat.use_nodes = True; s.t = mat.node_tree; s.t.nodes.clear()
    def new(s, kind, out=0, **k):
        n = s.t.nodes.new(kind); sets = k.pop("sets", {})
        for a, b in sets.items(): setattr(n, a, b)
        for a, b in k.items():
            i = n.inputs[int(a[1:])] if a[0] == "i" and a[1:].isdigit() else n.inputs[a.replace("_", " ")]
            if isinstance(b, bpy.types.NodeSocket): s.t.links.new(b, i)
            else: i.default_value = b
        return n.outputs[out]
    def math(s, op, a, b=0.0, c=0.0, clamp=False): return s.new("ShaderNodeMath", sets=dict(operation=op, use_clamp=clamp), i0=a, i1=b, i2=c)
    def mix(s, t, a, b): return s.new("ShaderNodeMix", 2, sets=dict(data_type="RGBA"), i0=t, i6=a, i7=b)
    def blend(s, t, a, b): return s.new("ShaderNodeMix", 0, sets=dict(data_type="FLOAT"), i0=t, i2=a, i3=b)
    def step(s, v, lo, hi, a=0.0, b=1.0): return s.new("ShaderNodeMapRange", sets=dict(interpolation_type="SMOOTHSTEP"), i0=v, i1=lo, i2=hi, i3=a, i4=b)
    def noise(s, at, scale, detail=4.0, rough=.55): return s.new("ShaderNodeTexNoise", 0, Vector=at, Scale=scale, Detail=detail, Roughness=rough)

def paint(name, look, art):
    """One of the materials. All its numbers are named, for the picture as well as for baking."""
    mat = bpy.data.materials.new(name); n = Nodes(mat); c = look or {}; crack_light = None
    kind = c.get("kind") or dict(main="ivory", second="enamel", metal="steel", dark="steel", accent="gold").get(name, name)
    times = lambda a, b: n.math("MULTIPLY", a, b)
    along = lambda a, b, d: n.new("ShaderNodeVectorMath", 0, sets=dict(operation="MULTIPLY"), i0=at, i1=(a, b, d))
    cells = lambda scale, what="DISTANCE_TO_EDGE", v=None, out=0: n.new("ShaderNodeTexVoronoi", out, sets=dict(feature=what), Vector=v or bent, Scale=scale)
    at = n.new("ShaderNodeNewGeometry", 0); real = n.new("ShaderNodeNewGeometry", 1)
    sep = n.t.nodes.new("ShaderNodeSeparateXYZ"); n.t.links.new(at, sep.inputs[0]); x, y = sep.outputs[0], sep.outputs[2]
    uv = n.new("ShaderNodeCombineXYZ", i0=n.step2(x, LOW[0], HIGH[0]) if hasattr(n, "step2") else n.new("ShaderNodeMapRange", sets=dict(clamp=False), i0=x, i1=LOW[0], i2=HIGH[0]), i1=n.new("ShaderNodeMapRange", sets=dict(clamp=False), i0=y, i1=LOW[1], i2=HIGH[1]))
    tex = n.t.nodes.new("ShaderNodeTexImage"); tex.image = art; tex.interpolation = "Cubic"; tex.extension = "CLIP"; n.t.links.new(uv, tex.inputs[0])
    lines = n.t.nodes.new("ShaderNodeSeparateColor"); n.t.links.new(tex.outputs[0], lines.inputs[0]); inlay, cut, shine = lines.outputs
    if (look or {}).get("kind") in ("wrap", "steel"): shine = n.math("MULTIPLY", shine, 0.0)   # light runs through stone and shells, not over the handle
    # Edges that stick out are worn, and dirt lies in the corners.
    ao = lambda d, inside=False: n.new("ShaderNodeAmbientOcclusion", 1, sets=dict(samples=12, inside=inside), Distance=d)
    rough1 = n.noise(at, 1.1, 6); fine = n.noise(at, 7.0, 5, .65); tiny = n.noise(at, 30.0, 3)
    edge = n.step(ao(.16, True), .80, .45); dirt = n.step(ao(.55), .92, .35); deep = ao(3.2)
    stretched = n.new("ShaderNodeVectorMath", 0, sets=dict(operation="MULTIPLY"), i0=at, i1=(.5, 16, 16)); brush = n.noise(stretched, 2.0, 5, .7)
    scratch = n.step(n.noise(n.new("ShaderNodeVectorMath", 0, sets=dict(operation="MULTIPLY"), i0=at, i1=(.35, 9, 3.5)), 1.6, 2), .69, .73)
    patchy = n.step(rough1, .42, .66); one = 1.0
    grime = n.math("MULTIPLY", dirt, n.step(fine, .2, .6, .55, 1.0))
    wear = n.math("MULTIPLY", edge, n.step(n.math("ADD", fine, n.math("MULTIPLY", rough1, .6)), .72, .92)); height = n.math("MULTIPLY", tiny, .0); tone = (1, 1, 1, 1); rough = .5
    bent = n.new("ShaderNodeVectorMath", 0, i0=at, i1=n.new("ShaderNodeVectorMath", 0, sets=dict(operation="SCALE"), i0=n.new("ShaderNodeTexNoise", 1, Vector=at, Scale=.8), Scale=.9))
    if kind == "stone":     # volcanic glass: broken in shells, black and wet, with bright edges
        shell = n.math("SINE", times(cells(.55, "F1"), 26.0)); flow = n.noise(along(.5, 1.6, 1.6), 1.0, 5); tone = n.mix(n.step(flow, .35, .7), (.75, .72, .75, 1), (1.7, 1.45, 1.3, 1)); tone = n.mix(times(edge, .8), tone, (5.5, 4.4, 3.8, 1)); tone = n.mix(times(grime, .6), tone, (.5, .4, .35, 1))
        rough = n.blend(patchy, .10, .30); chips = lambda scale, deep: times(n.new("ShaderNodeVectorMath", 1, sets=dict(operation="DOT_PRODUCT"), i0=n.new("ShaderNodeVectorMath", 0, sets=dict(operation="SUBTRACT"), i0=at, i1=cells(scale, "F1", at, 2)), i1=n.new("ShaderNodeVectorMath", 0, sets=dict(operation="SUBTRACT"), i0=cells(scale, "F1", at, 1), i1=(.5, .5, .5))), deep)
        height = n.math("ADD", times(shell, .004), n.math("ADD", chips(.42, .75), chips(1.3, .22))); wear = times(wear, .0)
    elif kind == "char":    # burnt crust, split by cracks that glow
        gap = cells(1.15); fine_gap = cells(3.1); crack_light = n.math("MAXIMUM", n.step(gap, .075, .01), times(n.step(fine_gap, .05, .0), n.step(rough1, .5, .6))); hot = n.step(gap, .28, .03)
        tone = n.mix(n.step(fine, .3, .7), (.5, .45, .45, 1), (1.5, 1.2, 1.1, 1)); tone = n.mix(hot, tone, (4.5, 1.5, .7, 1)); rough = n.blend(fine, .95, .6); height = n.math("ADD", times(n.step(gap, .0, .22), .07), times(fine, .05)); wear = times(wear, .0)
    elif kind == "paper":   # folded sheets: fibres, soft creases, and edges that were touched often
        fibre = n.noise(along(1.2, 9, 5), 1.6, 5, .7); tone = n.mix(n.step(fibre, .3, .75), (.955, .945, .93, 1), (1.02, 1.02, 1.02, 1)); tone = n.mix(times(grime, .7), tone, (.66, .60, .56, 1)); tone = n.mix(times(edge, .5), tone, (1.06, 1.06, 1.06, 1))
        fold = cells(.42, v=along(.5, 1, 1)); tone = n.mix(times(n.step(fold, .014, .0), .35), tone, (.74, .70, .68, 1)); rough = n.blend(patchy, .72, .9); height = n.math("ADD", times(fibre, .012), times(n.step(fold, .0, .03), .012)); wear = times(wear, .0)
    elif kind == "ice":     # clear and deep, with white breaks inside and frost where it is thin
        crack = n.step(cells(.7), .02, .0); web = times(n.step(cells(2.2), .03, .0), n.step(rough1, .48, .58)); frost = n.math("MAXIMUM", edge, times(n.step(fine, .52, .7), n.step(rough1, .45, .62))); deepest = n.step(n.noise(at, .5, 4), .3, .7)
        tone = n.mix(deepest, (.45, .6, .85, 1), (1.25, 1.2, 1.1, 1)); tone = n.mix(times(n.math("MAXIMUM", crack, web), .7), tone, (1.95, 1.8, 1.6, 1)); tone = n.mix(times(frost, .75), tone, (1.9, 1.75, 1.55, 1)); tone = n.mix(times(grime, .6), tone, (.35, .5, .8, 1))
        rough = n.blend(frost, .05, .55); height = n.math("SUBTRACT", times(n.noise(at, 1.3, 2), .04), times(crack, .012)); wear = times(wear, .0)
    elif kind == "jade":    # polished stone with clouds and veins
        cloud = n.noise(bent, .7, 7, .6); vein = times(n.step(cells(.45), .03, .0), .6); tone = n.mix(n.step(cloud, .3, .7), (.55, .62, .6, 1), (1.7, 1.55, 1.35, 1)); tone = n.mix(vein, tone, (1.95, 1.8, 1.5, 1)); tone = n.mix(times(edge, .45), tone, (1.95, 1.75, 1.5, 1)); tone = n.mix(times(grime, .75), tone, (.22, .24, .22, 1))
        rough = n.blend(patchy, .12, .26); height = times(n.noise(at, 1.6, 2), .02); wear = times(wear, .0)
    elif kind == "ceramic": # smooth shells with a fine orange skin, chipped on their edges
        chip = n.step(n.math("ADD", edge, times(fine, 1.1)), 1.32, 1.42); tone = n.mix(patchy, (1.02, 1.02, 1.02, 1), (.93, .94, .96, 1)); streak = n.step(n.noise(along(2.6, .25, 2), 1.2, 4), .52, .75); tone = n.mix(times(streak, .18), tone, (.6, .58, .55, 1)); tone = n.mix(times(grime, .8), tone, (.34, .34, .36, 1))
        rough = n.blend(patchy, .22, .36); height = times(n.noise(at, 5.0, 1), .004); wear = times(chip, .9)
    elif kind == "satin":   # coated metal: even and silky, rubbed bare on its edges, with a few fine scratches
        spot = n.noise(at, 5.0, 2, .5); streak = n.step(n.noise(along(.5, 2.2, 2.2), 1.3, 5), .45, .75); tone = n.mix(patchy, (1.04, 1.04, 1.05, 1), (.90, .91, .93, 1)); tone = n.mix(times(streak, .25), tone, (.72, .72, .74, 1)); tone = n.mix(times(edge, .55), tone, (1.55, 1.55, 1.55, 1)); tone = n.mix(times(grime, .75), tone, (.34, .33, .33, 1))
        rough = n.math("ADD", n.blend(patchy, .34, .46), times(n.math("SUBTRACT", spot, .5), .10)); height = times(scratch, -.006); wear = n.math("MAXIMUM", n.step(n.math("ADD", edge, times(fine, 1.0)), 1.28, 1.42), times(n.math("MULTIPLY", scratch, n.step(rough1, .52, .6)), .5))
    elif kind == "poly":    # moulded polymer: a fine rough skin, paler where hands and walls touched it
        skin = n.noise(at, 7.5, 2, .6); rub = n.step(n.noise(along(.8, 2, 2), 1.5, 5), .52, .72); tone = n.mix(patchy, (1.04, 1.03, 1.02, 1), (.88, .88, .89, 1)); tone = n.mix(times(rub, .22), tone, (1.35, 1.35, 1.36, 1)); tone = n.mix(times(edge, .6), tone, (1.5, 1.48, 1.46, 1)); tone = n.mix(times(grime, .8), tone, (.32, .30, .29, 1))
        rough = n.blend(rub, n.blend(skin, .66, .78), .5); height = times(skin, .010); wear = times(wear, .0)
    elif kind == "grip":    # rows of small points, as in the inlay of a handle
        turn = lambda a, b: n.math("ABSOLUTE", n.math("SINE", n.math("ADD", times(x, a), times(y, b)))); point = n.math("MULTIPLY", turn(9.0, 5.2), turn(9.0, -5.2)); up = n.step(point, .08, .6); tone = n.mix(up, (.55, .55, .56, 1), (1.2, 1.2, 1.2, 1)); tone = n.mix(times(n.step(point, .7, .95), .5), tone, (1.9, 1.9, 1.9, 1)); tone = n.mix(times(grime, .5), tone, (.4, .4, .4, 1))
        rough = n.blend(up, .85, .6); height = times(up, .05); wear = times(wear, .0)
    elif kind == "wrap":    # leather of any colour
        skin = n.step(cells(8.5, v=at), .0, .22); tone = n.mix(patchy, (1.1, 1.08, 1.05, 1), (.72, .70, .70, 1)); tone = n.mix(times(edge, .6), tone, (1.85, 1.75, 1.65, 1)); tone = n.mix(grime, tone, (.2, .2, .2, 1)); rough = n.blend(skin, .78, .46); height = n.math("ADD", times(skin, .016), times(fine, .02)); wear = times(wear, .0)
    elif kind == "ivory":   # ivory: silky, warmer and darker in its depth, with a fine grain and hairlines
        grain = n.noise(n.new("ShaderNodeVectorMath", 0, sets=dict(operation="MULTIPLY"), i0=at, i1=(.22, 2.6, 2.6)), 2.2, 6, .62)
        tone = n.mix(n.step(grain, .35, .7), (1.03, 1.02, 1.0, 1), (.95, .90, .82, 1)); tone = n.mix(n.math("MULTIPLY", grime, .85), tone, (.42, .30, .19, 1)); rough = n.blend(patchy, .22, .36)
        crack = n.step(n.new("ShaderNodeTexVoronoi", 0, sets=dict(feature="DISTANCE_TO_EDGE"), Vector=n.new("ShaderNodeVectorMath", 0, i0=n.new("ShaderNodeVectorMath", 0, sets=dict(operation="MULTIPLY"), i0=at, i1=(.25, .7, .7)), i1=n.new("ShaderNodeVectorMath", 0, sets=dict(operation="SCALE"), i0=n.new("ShaderNodeTexNoise", 1, Vector=at, Scale=.9), Scale=1.1)), Scale=.75), .012, .0)
        crack = n.math("MULTIPLY", crack, n.step(rough1, .5, .6)); tone = n.mix(n.math("MULTIPLY", crack, .75), tone, (.34, .24, .16, 1)); height = n.math("SUBTRACT", n.math("MULTIPLY", grain, .004), n.math("MULTIPLY", crack, .012)); wear = n.math("MULTIPLY", wear, .0)
    elif kind == "enamel":  # enamel: deep, with clouds in it and a wet shine
        cloud = n.noise(at, .55, 7, .62); tone = n.mix(n.step(cloud, .35, .68), (.42, .46, .62, 1), (1.7, 1.75, 1.5, 1)); tone = n.mix(n.math("MULTIPLY", grime, .6), tone, (.2, .2, .22, 1)); rough = n.blend(n.math("MULTIPLY", patchy, .6), .10, .26)
        height = n.math("MULTIPLY", n.noise(at, 2.2, 1), .012); wear = n.math("MULTIPLY", wear, .35)
    elif kind == "steel":
        tone = n.mix(n.step(brush, .3, .7), (.72, .74, .78, 1), (1.22, 1.2, 1.16, 1)); tone = n.mix(patchy, tone, (.84, .80, .78, 1) if name == "metal" else (.8, .84, .95, 1)); tone = n.mix(n.math("MULTIPLY", grime, .8), tone, (.22, .18, .15, 1))
        rough = n.math("ADD", n.blend(patchy, .30, .46), n.math("MULTIPLY", n.math("SUBTRACT", brush, .5), .28)); height = n.math("SUBTRACT", n.math("MULTIPLY", brush, .007), n.math("MULTIPLY", scratch, .008)); wear = n.math("MAXIMUM", wear, n.math("MULTIPLY", scratch, .4))
    elif kind == "gold":    # old gold: hammered a little, bright on its edges and brown in its corners
        ham = n.new("ShaderNodeTexVoronoi", 0, sets=dict(feature="SMOOTH_F1"), Vector=at, Scale=2.4); tone = n.mix(patchy, (1.06, 1.02, .95, 1), (.80, .70, .58, 1)); tone = n.mix(edge, tone, (1.3, 1.26, 1.15, 1)); tone = n.mix(grime, tone, (.24, .15, .08, 1))
        rough = n.math("ADD", n.blend(patchy, .20, .36), n.math("MULTIPLY", grime, .3)); height = n.math("ADD", n.math("MULTIPLY", ham, .010), n.math("MULTIPLY", brush, .003)); wear = n.math("MULTIPLY", wear, .0)
    elif kind == "leather":
        pores = n.new("ShaderNodeTexVoronoi", 0, sets=dict(feature="DISTANCE_TO_EDGE"), Vector=at, Scale=8.5); bump = n.step(pores, .0, .22); tone = n.mix(patchy, (1.15, .78, .55, 1), (.70, .45, .32, 1)); tone = n.mix(n.math("MULTIPLY", edge, .7), tone, (1.9, 1.35, .95, 1)); tone = n.mix(grime, tone, (.12, .08, .06, 1))
        rough = n.blend(bump, .78, .46); height = n.math("ADD", n.math("MULTIPLY", bump, .016), n.math("MULTIPLY", fine, .02)); wear = n.math("MULTIPLY", wear, .0)
    elif name == "glow": rough = .15; wear = n.math("MULTIPLY", wear, .0)
    # Engraved lines are sunk, inlaid ones stand out a little.
    height = n.math("ADD", height, n.math("SUBTRACT", n.math("MULTIPLY", inlay, .022), n.math("MULTIPLY", cut, .05)))
    tone = n.mix(n.math("MULTIPLY", cut, .85), tone, (.16, .13, .12, 1)); rough = n.blend(cut, rough, .7)
    soft = n.new("ShaderNodeBevel", sets=dict(samples=10), Radius=.035); bump = n.new("ShaderNodeBump", Strength=1.0, Distance=1.0, Height=height, Normal=soft)
    lit = dict(tone=tone, rough=rough, wear=wear, inlay=inlay if name not in ("accent", "glow", "leather") else n.math("MULTIPLY", inlay, 0.0), glow=n.math("MAXIMUM", shine, 1.0 if name == "glow" else (crack_light if crack_light is not None else 0.0)), ao=deep, bump=bump, edge=edge)
    mat["ready"] = 1; paint.parts[name] = (n, lit)
    out = n.t.nodes.new("ShaderNodeOutputMaterial"); paint.out[name] = out
    # For a picture: as the game puts it together.
    color = c.get("color", (.5, .5, .5)); metal = c.get("metal", 0.0); gold = c.get("gold", (.78, .50, .20)); bare = (.55, .56, .58)
    base = n.new("ShaderNodeMix", 2, sets=dict(data_type="RGBA", blend_type="MULTIPLY"), i0=1.0, i6=(*color, 1), i7=tone); base = n.mix(wear, base, (*bare, 1)); base = n.mix(lit["inlay"], base, (*gold, 1))
    m = n.math("MAXIMUM", n.math("MAXIMUM", metal, wear), lit["inlay"]); r = n.blend(wear, rough, .3); r = n.blend(lit["inlay"], r, .25)
    p = n.t.nodes.new("ShaderNodeBsdfPrincipled")
    for k, val in (("Base Color", base), ("Metallic", m), ("Roughness", r), ("Normal", bump), ("Emission Strength", n.math("MULTIPLY", lit["glow"], c.get("shine", 6.0)))): n.t.links.new(val, p.inputs[k])
    p.inputs["Emission Color"].default_value = (*c.get("light", (1, .55, .16)), 1); p.inputs["Coat Weight"].default_value = c.get("coat", 0.0); p.inputs["Coat Roughness"].default_value = .05
    n.t.links.new(p.outputs[0], out.inputs[0]); return mat
paint.parts, paint.out = {}, {}

def light():
    w = bpy.data.worlds.new("w"); bpy.context.scene.world = w; n = Nodes(w); g = n.new("ShaderNodeTexCoord", 0)
    sep = n.t.nodes.new("ShaderNodeSeparateXYZ"); n.t.links.new(g, sep.inputs[0]); ramp = n.t.nodes.new("ShaderNodeValToRGB"); n.t.links.new(n.math("MULTIPLY_ADD", sep.outputs[2], .5, .5), ramp.inputs[0])
    e = ramp.color_ramp.elements; e[0].color = (.10, .09, .085, 1); e[1].color = (.55, .68, .95, 1); e[1].position = 1
    for p, c in ((.47, (.20, .18, .16, 1)), (.53, (.62, .66, .74, 1))): k = e.new(p); k.color = c
    o = n.t.nodes.new("ShaderNodeOutputWorld"); n.t.links.new(n.new("ShaderNodeBackground", Color=ramp.outputs[0], Strength=.55), o.inputs[0])
    def area(at, to, size, power, color):
        from mathutils import Vector
        l = bpy.data.lights.new("l", "AREA"); l.size = size; l.energy = power; l.color = color; o = bpy.data.objects.new("l", l); bpy.context.collection.objects.link(o); o.location = at; o.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    area((-30, -70, 90), (5, 0, 2), 22, 190000, (1, .93, .82)); area((70, -50, 20), (10, 0, 4), 30, 45000, (.7, .82, 1)); area((-60, 40, 40), (0, 0, 5), 40, 60000, (.8, .88, 1))

VIEWS = dict(side=((10, -150, 7), (10, 0, 1.2), 36), front=((62, -62, 24), (17, 0, 4), 32), back=((-46, -46, 26), (-9, 0, 4), 32), near=((-14, -30, 15), (0, 0, 7.4), 34), moon=((-30, -38, 14), (-20, 0, 4), 34), tips=((44, -40, 16), (27, 0, 6.5), 34), held=((-34, 15, 24), (14, 0, 4.5), 40))
def look(name, out, view="side", samples="48", width="1600"):
    s = scene(int(samples)); mod = One(name); S, o, mod = build(name, picture("art", mod.art()))
    m = o.modifiers.new("m", "MIRROR"); m.use_axis = (False, True, False); m.use_clip = False; m.merge_threshold = .002
    light(); from mathutils import Vector
    # near@pistol is the same place for something smaller.
    view, _, kind = view.partition("@"); at, to, angle = VIEWS[view]
    if kind: q, k = dict(pistol=((3.6, 0, 2.2), .36), knife=((9, 0, 1.2), .5))[kind]; mid = (10, 0, 1.2); move = lambda p: [q[i] + (p[i] - mid[i]) * k for i in range(3)]; at, to = move(at), move(VIEWS["side"][1] if view == "near" else to)
    c = bpy.data.cameras.new("c"); c.angle = math.radians(angle); k = bpy.data.objects.new("c", c); bpy.context.collection.objects.link(k); k.location = at; k.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    s.camera = k; s.render.resolution_x = int(width); s.render.resolution_y = int(int(width) * .56); s.render.filepath = os.path.abspath(out); bpy.ops.render.render(write_still=True)

def bake(name, folder, size="2048", samples="24"):
    """The light model (right half) as a GLB, and its pictures: tint (colour over that of the paint, by 2), fine (direction ahead, up and right, and
    how dull), marks (worn, inlaid, glowing, and how open to light)."""
    size, samples = int(size), int(samples); s = scene(samples); s.cycles.use_denoising = False; mod = One(name); S, o, mod = build(name, picture("art", mod.art()))
    # A sheet as a mirror in the middle keeps light from coming in where the other half will be.
    w = bpy.data.worlds.new("w"); s.world = w
    unfold(o, size)
    def run(what, pick):
        im = bpy.data.images.new(what, size, size, alpha=False, float_buffer=True); im.colorspace_settings.name = "Non-Color"
        for slot, (n, lit) in paint.parts.items():
            t = n.t.nodes.new("ShaderNodeTexImage"); t.image = im; n.t.nodes.active = t
            for l in list(paint.out[slot].inputs[0].links): n.t.links.remove(l)
            e = pick(n, lit); n.t.links.new(n.new("ShaderNodeEmission", Color=e, Strength=1.0), paint.out[slot].inputs[0])
        s.render.bake.margin = 8; s.render.bake.margin_type = "EXTEND"; s.render.bake.use_clear = True; bpy.ops.object.bake(type="EMIT")
        px = np.zeros(size * size * 4, np.float32); im.pixels.foreach_get(px); return px.reshape(size, size, 4)[::-1, :, :3]
    three = lambda n, a, b, c: n.new("ShaderNodeCombineXYZ", i0=a, i1=b, i2=c)
    def direction(n, lit):
        q = n.t.nodes.new("ShaderNodeSeparateXYZ"); n.t.links.new(lit["bump"], q.inputs[0]); half = lambda v, k: n.math("MULTIPLY_ADD", v, .5 * k, .5); return three(n, half(q.outputs[0], 1), half(q.outputs[2], 1), half(q.outputs[1], -1))
    normal = run("normal", direction); tint = run("tint", lambda n, l: l["tone"]); marks = run("marks", lambda n, l: three(n, l["wear"], l["inlay"], l["glow"])); rest = run("rest", lambda n, l: three(n, l["rough"], l["ao"], 0.0))
    v = normal * 2 - 1; l = np.linalg.norm(v, axis=2, keepdims=True); normal = np.where(l > .2, v / np.maximum(l, .2), [0, 0, 1]) * .5 + .5
    srgb = lambda v: np.where(v <= .0031308, v * 12.92, 1.055 * np.maximum(v, 1e-6) ** (1 / 2.4) - .055); byte = lambda v: (np.clip(v, 0, 1) * 255 + .5).astype(np.uint8)
    os.makedirs(folder, exist_ok=True); f = lambda n: os.path.join(folder, n)
    three = small.pictures(byte(srgb(np.clip(tint / 2, 0, 1))), byte(np.dstack([normal, rest[:, :, 0]])), byte(np.dstack([srgb(np.clip(marks, 0, 1)), rest[:, :, 1]])))
    for n, b in zip(("tint.webp", "fine.webp", "marks.webp"), three): open(f(n), "wb").write(b)
    export(o, folder)

def export(o, folder):
    f = lambda n: os.path.join(folder, n)
    m = o.data
    for i, n in enumerate(SLOTS): m.materials[i] = bpy.data.materials.new("slot-" + n)
    for i, part in enumerate(("body", "magazine", "action")):
        k = o.copy(); k.data = m.copy(); k.name = part; bpy.context.collection.objects.link(k); g = bmesh.new(); g.from_mesh(k.data); layer = g.faces.layers.int["part"]
        bmesh.ops.delete(g, geom=[q for q in g.faces if q[layer] != i], context="FACES"); g.to_mesh(k.data); g.free()
    bpy.data.objects.remove(o); bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(filepath=f("shape.glb"), export_format="GLB", use_selection=True, export_yup=True, export_normals=True, export_texcoords=True, export_materials="EXPORT", export_animations=False, export_attributes=False)
    d = open(f("shape.glb"), "rb").read(); open(f("shape.glb"), "wb").write(small.shape(d))
    print({n: os.path.getsize(f(n)) for n in os.listdir(folder)})

def shape(name, folder):
    """Only the light model, for skins that are drawn in ink: those take no pictures."""
    scene(1); S, o, mod = build(name, None); o.data.uv_layers.new(name="UVMap"); os.makedirs(folder, exist_ok=True); print(len(o.data.loops) // 3 * 2, "triangles"); export(o, folder)
if __name__ == "__main__":
    {"look": look, "bake": bake, "shape": shape}[sys.argv[1]](*sys.argv[2:])
