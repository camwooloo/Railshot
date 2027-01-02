"""The engine's own resting body as something for cloth to fall on, and helpers shared by every piece of clothing.

Everything is in the engine's space: metres, Y up, looking towards +Z, left is +X, before `stretch` in kit/anime.rs."""
import bpy, math, numpy as np

def smooth(a, b, x):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)

def curve(points, x):
    xs, ys = zip(*points)
    return np.interp(x, xs, ys)

def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.gravity = (0, -9.81, 0)
    s.frame_start = 1
    return s

def add(name, pos, faces):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(p) for p in np.asarray(pos, float).tolist()], [], [tuple(map(int, f)) for f in faces])
    me.validate(); me.update()
    o = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(o)
    return o

def tube(rings, sides=40, steps=6):
    """Closed tube through (middle, half width, half depth) with smooth steps between them."""
    from mathutils import Vector
    at = np.array([r[0] for r in rings], float); w = np.array([r[1] for r in rings]); d = np.array([r[2] for r in rings])
    n = (len(rings) - 1) * steps
    t = np.linspace(0, len(rings) - 1, n + 1); k = np.arange(len(rings))
    at = np.stack([np.interp(t, k, at[:, i]) for i in range(3)], 1); w = np.interp(t, k, w); d = np.interp(t, k, d)
    pos = []
    for j in range(n + 1):
        way = Vector(at[min(j + 1, n)] - at[max(j - 1, 0)]).normalized()
        x = Vector((1, 0, 0)); x = (x - way * x.dot(way)).normalized(); z = way.cross(x)
        for i in range(sides):
            a = i / sides * math.tau
            pos.append(np.array(at[j]) + np.array(x) * math.sin(a) * w[j] + np.array(z) * math.cos(a) * d[j])
    f = [(j * sides + i, j * sides + (i + 1) % sides, (j + 1) * sides + (i + 1) % sides, (j + 1) * sides + i) for j in range(n) for i in range(sides)]
    f += [tuple(range(sides))[::-1], tuple(n * sides + i for i in range(sides))]
    return pos, f

ARM = np.array([0.5736, -0.8192, 0.0])
def arm(s, far):
    return (s * (0.142 + ARM[0] * far), 1.292 + ARM[1] * far, -0.012)

def body(shoes=True, arms=True, slim=0.0):
    """Hips, legs, chest, arms, feet and floor. The sizes are those in `clothes` in kit/anime.rs."""
    v = lambda y, z, x, d: ((0, y, z), x - slim, d - slim)
    parts = [tube([v(1.352, -.014, .048, .046), v(1.313, -.013, .115, .062), v(1.278, -.008, .146, .078), v(1.235, 0, .143, .094), v(1.185, .004, .133, .102), v(1.13, .001, .117, .090), v(1.08, 0, .105, .081),
                   v(1.03, 0, .104, .082), v(.97, -.004, .122, .097), v(.91, -.006, .130, .102), v(.86, -.004, .105, .088), v(.825, 0, .05, .05)])]
    for s in (1, -1):
        q = lambda y, z, dx, x, d: ((s * (.077 + dx), y, z), x - slim, d - slim)
        parts.append(tube([q(.95, -.004, -.016, .050, .080), q(.90, -.005, -.010, .066, .086), q(.83, -.002, -.004, .066, .083), q(.72, .002, 0, .062, .072), q(.60, .004, .003, .053, .060), q(.485, .008, .005, .047, .053),
                           q(.38, -.006, .006, .046, .054), q(.28, -.009, .007, .044, .052), q(.13, -.012, .008, .031, .035), q(.06, -.01, .01, .030, .035)]))
        if shoes:
            # The room that a shoe takes: see shoe.py.
            f = lambda z, y, x, h: ((s * (.087 + .02 * max(z, 0)), y, z), x, h)
            parts.append(tube([f(-.090, .055, .012, .03), f(-.080, .060, .036, .058), f(-.03, .066, .046, .064), f(.02, .066, .046, .064), f(.07, .050, .050, .049), f(.12, .038, .052, .037), f(.165, .032, .040, .028), f(.185, .03, .012, .012)]))
        if arms:
            a = [(0, .050, .052), (.055, .047, .049), (.13, .038, .041), (.25, .033, .035), (.30, .033, .035), (.42, .024, .027), (.5, .018, .026), (.58, .012, .024)]
            parts.append(tube([((s * .085, 1.285, -.010), .030, .036)] + [(arm(s, far), x, z) for far, x, z in a]))
    # One closed skin: where parts overlap, cloth would be pushed out of one and into the next.
    pos, faces = [], []
    for p, f in parts:
        faces += [tuple(i + len(pos) for i in g) for g in f]; pos += list(p)
    o = add("Body", pos, faces)
    bpy.context.view_layer.objects.active = o; o.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.select_all(action="SELECT"); bpy.ops.mesh.normals_make_consistent(inside=False); bpy.ops.object.mode_set(mode="OBJECT")
    m = o.modifiers.new("Skin", "REMESH"); m.mode = "VOXEL"; m.voxel_size = .009
    bpy.ops.object.modifier_apply(modifier="Skin")
    o.modifiers.new("Collision", "COLLISION")
    o.collision.thickness_outer = .002; o.collision.thickness_inner = .03; o.collision.cloth_friction = 1; o.collision.damping = .3
    out = [o]
    q = [(x, y, z) for y in (0, -.3) for x, z in ((-1, -1), (-1, 1), (1, 1), (1, -1))]
    floor = add("Floor", q, [(0, 1, 2, 3), (7, 6, 5, 4), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)])
    floor.modifiers.new("Collision", "COLLISION"); floor.collision.thickness_outer = .002; floor.collision.thickness_inner = .1; floor.collision.cloth_friction = 20
    return out + [floor]

def cloth(o, pin, frames, *, mass=.25, tension=12, shear=6, bend=.6, grow=0.0, quality=8, own=True, gap=.0022, air=1.2, air_inside=0.0, weight=1.0, on_frame=None):
    """Let an object fall as cloth. `pin` holds corners, from 0 to 1. Gives back where the corners end up."""
    g = o.vertex_groups.new(name="Pin")
    for i in np.nonzero(pin > 0)[0]:
        g.add([int(i)], float(pin[i]), "REPLACE")
    m = o.modifiers.new("Cloth", "CLOTH"); s, c = m.settings, m.collision_settings
    s.quality, s.mass, s.air_damping = quality, mass, air
    s.tension_stiffness = s.compression_stiffness = tension
    s.shear_stiffness, s.bending_stiffness = shear, bend
    s.tension_damping = s.compression_damping = s.shear_damping = 5
    s.bending_damping = .5
    s.effector_weights.gravity = weight
    s.use_pressure = air_inside > 0; s.uniform_pressure_force = air_inside
    s.vertex_group_mass = "Pin"; s.pin_stiffness = 20
    s.shrink_min = s.shrink_max = -grow
    c.use_collision = True; c.distance_min = .003; c.collision_quality = 4
    c.use_self_collision = own; c.self_distance_min = gap; c.self_friction = 5
    m.point_cache.frame_end = frames
    scene = bpy.context.scene; scene.frame_end = frames
    import time, os
    began, most = time.time(), float(os.environ.get("SECONDS", 1e9))
    for f in range(1, frames + 1):
        if on_frame: on_frame(f)
        scene.frame_set(f)
        if time.time() - began > most: print("stopped at step", f, "of", frames); break
    e = o.evaluated_get(bpy.context.evaluated_depsgraph_get())
    a = np.empty(len(e.data.vertices) * 3, np.float32); e.data.vertices.foreach_get("co", a)
    return a.reshape(-1, 3).astype(float)
