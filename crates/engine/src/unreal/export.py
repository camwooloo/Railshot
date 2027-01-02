"""Railshot runs this inside the person's own Unreal Editor, without a window. It writes down what a project has: levels,
lights, models, pictures, materials, sounds, movements and Blueprints. It changes nothing in the project.

Where to write and which levels are wanted stand in RAILSHOT_ORDER. What Unreal calls something differs between its versions,
so everything that may be missing goes through `quiet`, and one thing that fails never stops the rest.
"""
import json
import os
import re
import traceback

import unreal

ORDER = json.loads(os.environ["RAILSHOT_ORDER"])
OUT = ORDER["out"]
MOST_MOVEMENTS = 80
MOST_SOUNDS = 400
MOST_BLUEPRINTS = 600

out = {"unreal": "", "game": "", "levels": [], "meshes": {}, "materials": {}, "pictures": {}, "sounds": {}, "movements": [], "blueprints": {}, "troubles": []}
meshes, materials, pictures = {}, {}, {}


def say(words, part):
    with open(os.path.join(OUT, "progress.txt"), "w", encoding="utf-8") as f:
        f.write("%.4f\n%s\n" % (part, words))


def quiet(work, other=None):
    try:
        got = work()
        return other if got is None else got
    except Exception:
        return other


def trouble(what, error):
    if len(out["troubles"]) < 200:
        out["troubles"].append("%s: %s" % (what, str(error).strip().split("\n")[-1][:300]))


def get(thing, *names):
    """The first of these settings that this version of Unreal knows."""
    for n in names:
        try:
            return thing.get_editor_property(n)
        except Exception:
            pass
    return None


def word(value):
    """BLEND_MASKED, from an entry of a list of choices."""
    return getattr(value, "name", str(value)).upper() if value is not None else ""


def path_of(thing):
    return thing.get_path_name() if thing else None


def file_for(folder, path, ending):
    where = os.path.join(OUT, folder)
    if not os.path.isdir(where):
        os.makedirs(where)
    plain = re.sub(r"[^A-Za-z0-9_-]", "_", path.split("/")[-1].split(".")[0])[:48]
    return os.path.join(where, "%d-%s.%s" % (len(os.listdir(where)), plain, ending))


def export(thing, exporter, file, options=None):
    task = unreal.AssetExportTask()
    task.set_editor_property("object", thing)
    task.set_editor_property("filename", file.replace("\\", "/"))
    task.set_editor_property("automated", True)
    task.set_editor_property("prompt", False)
    task.set_editor_property("replace_identical", True)
    task.set_editor_property("exporter", exporter)
    if options:
        task.set_editor_property("options", options)
    unreal.Exporter.run_asset_export_task(task)
    if not os.path.isfile(file):
        raise RuntimeError("Unreal could not write it")
    return os.path.relpath(file, OUT).replace("\\", "/")


def fbx():
    o = unreal.FbxExportOption()
    for name, value in (("collision", False), ("level_of_detail", False), ("vertex_color", False), ("ascii", False), ("force_front_x_axis", False), ("export_morph_targets", False), ("export_preview_mesh", False)):
        quiet(lambda: o.set_editor_property(name, value))
    return o


# What there is.

def kind_of(asset):
    return str(quiet(lambda: asset.asset_class_path.asset_name) or quiet(lambda: asset.asset_class) or "")


def full(asset):
    return "%s.%s" % (asset.package_name, asset.asset_name)


def load(asset):
    return unreal.EditorAssetLibrary.load_asset(str(asset.package_name)) if hasattr(unreal, "EditorAssetLibrary") else unreal.load_asset(full(asset))


# Levels.

def spot(t):
    p, q, s = t.translation, t.rotation, t.scale3d
    return {"at": [p.x, p.y, p.z], "turn": [q.x, q.y, q.z, q.w], "scale": [s.x, s.y, s.z]}


def actors_of(world):
    got = quiet(lambda: unreal.get_editor_subsystem(unreal.EditorActorSubsystem).get_all_level_actors())
    got = got or quiet(lambda: unreal.EditorLevelLibrary.get_all_level_actors())
    return list(got or quiet(lambda: unreal.GameplayStatics.get_all_actors_of_class(world, unreal.Actor), []))


def load_all_squares():
    """Large worlds only load what is near. Here everything is wanted."""
    library = getattr(unreal, "WorldPartitionBlueprintLibrary", None)
    if not library:
        return
    found = quiet(library.get_actor_descs, [])
    if isinstance(found, tuple):
        found = next((f for f in found if not isinstance(f, bool)), [])
    ids = [i for i in (quiet(lambda: get(d, "guid") or d.guid) for d in found) if i]
    for i in range(0, len(ids), 500):
        quiet(lambda: library.load_actors(ids[i:i + 500]))


def mesh_of(part, bones):
    if not bones:
        return get(part, "static_mesh")
    return quiet(part.get_skeletal_mesh_asset) or get(part, "skeletal_mesh", "skeletal_mesh_asset", "skinned_asset")


def slots_of(mesh, bones):
    """The names and the materials of a model, in their order."""
    found = []
    for s in get(mesh, "materials" if bones else "static_materials") or []:
        m = get(s, "material_interface") or quiet(lambda: s.material_interface)
        found.append({"name": str(get(s, "material_slot_name") or ""), "material": path_of(m)})
        if m:
            materials[path_of(m)] = m
    return found


def want_mesh(mesh, bones):
    path = path_of(mesh)
    if path not in meshes:
        meshes[path] = (mesh, bones, slots_of(mesh, bones))
    return path, meshes[path][2]


def add_part(level, actor, part, bones):
    mesh = mesh_of(part, bones)
    if not mesh:
        return
    path, slots = want_mesh(mesh, bones)
    others = []
    for i, s in enumerate(slots):
        m = quiet(lambda: part.get_material(i))
        p = path_of(m)
        if m and p != s["material"]:
            materials.setdefault(p, m)
            others.append(p)
        else:
            others.append(None)
    solid = quiet(lambda: part.get_collision_enabled() != unreal.CollisionEnabled.NO_COLLISION, True)
    falls = quiet(lambda: bool(get(get(part, "body_instance"), "simulate_physics")), False)
    hidden = bool(get(actor, "hidden")) or bool(get(part, "hidden_in_game")) or not quiet(part.is_visible, True)
    thing = {"name": str(actor.get_actor_label()), "class": str(actor.get_class().get_name()), "mesh": path, "bones": bones, "materials": others if any(others) else [], "solid": bool(solid), "visible": not hidden, "falls": falls}
    spots = []
    if isinstance(part, unreal.InstancedStaticMeshComponent):
        for i in range(part.get_instance_count()):
            t = quiet(lambda: part.get_instance_transform(i, True))
            if isinstance(t, tuple):
                t = next((x for x in t if isinstance(x, unreal.Transform)), None)
            if t:
                spots.append(spot(t))
    else:
        spots.append(spot(part.get_world_transform()))
    for s in spots:
        level["things"].append(dict(thing, spot=s))
    if "Spline" in part.get_class().get_name():
        level["left"]["SplineMeshComponent (comes without its bend)"] = level["left"].get("SplineMeshComponent (comes without its bend)", 0) + 1


def add_lamp(level, actor, part):
    if not quiet(part.is_visible, True) or get(actor, "hidden"):
        return
    name = part.get_class().get_name()
    kind = "sun" if "Directional" in name else "spot" if "Spot" in name else "panel" if "Rect" in name else "point"
    c = get(part, "light_color")
    level["lamps"].append({
        "name": str(actor.get_actor_label()), "kind": kind, "spot": spot(part.get_world_transform()),
        "color": [c.r / 255.0, c.g / 255.0, c.b / 255.0] if c else [1.0, 1.0, 1.0],
        "warmth": float(get(part, "temperature") or 6500.0) if get(part, "use_temperature") else None,
        "intensity": float(get(part, "intensity") or 0.0), "unit": word(get(part, "intensity_units")),
        "reach": float(get(part, "attenuation_radius") or 1000.0), "angle": float(get(part, "outer_cone_angle") or 44.0),
        "shadows": bool(get(part, "cast_shadows") is not False),
    })


SILENT = ("WorldSettings", "Brush", "DefaultPhysicsVolume", "AbstractNavData", "RecastNavMesh", "NavMeshBoundsVolume", "LightmassImportanceVolume", "GameplayDebuggerPlayerManager", "WorldDataLayers", "WorldPartitionMiniMap", "LevelInstance", "PlayerStart", "Note", "TextRenderActor", "CameraActor")


def read_level(path):
    name = path.split("/")[-1]
    level = {"name": name, "path": path, "things": [], "lamps": [], "start": None, "left": {}, "troubles": [], "parts": []}
    world = unreal.EditorLoadingAndSavingUtils.load_map(path)
    if not world:
        raise RuntimeError("it can't be opened")
    load_all_squares()
    for l in quiet(lambda: unreal.EditorLevelUtils.get_levels(world), []):
        p = quiet(lambda: l.get_outermost().get_name())
        if p and str(p) != path:
            level["parts"].append(str(p))
    for actor in actors_of(world):
        if not actor:
            continue
        kind = str(actor.get_class().get_name())
        try:
            if isinstance(actor, unreal.PlayerStart) and not level["start"]:
                level["start"] = spot(actor.get_actor_transform())
            before = len(level["things"]) + len(level["lamps"])
            for part in actor.get_components_by_class(unreal.StaticMeshComponent):
                if not get(part, "is_editor_only"):
                    add_part(level, actor, part, False)
            for part in actor.get_components_by_class(unreal.SkeletalMeshComponent):
                if not get(part, "is_editor_only"):
                    add_part(level, actor, part, True)
            for part in actor.get_components_by_class(unreal.LightComponent):
                add_lamp(level, actor, part)
            if before == len(level["things"]) + len(level["lamps"]) and kind not in SILENT:
                level["left"][kind] = level["left"].get(kind, 0) + 1
        except Exception as e:
            if len(level["troubles"]) < 20:
                level["troubles"].append("%s: %s" % (kind, e))
    return level


# Materials and pictures.

EDIT = unreal.MaterialEditingLibrary
PARTS = {"color": "MP_BASE_COLOR", "metal": "MP_METALLIC", "rough": "MP_ROUGHNESS", "bumps": "MP_NORMAL", "glow": "MP_EMISSIVE_COLOR", "shade": "MP_AMBIENT_OCCLUSION", "opacity": "MP_OPACITY", "mask": "MP_OPACITY_MASK"}


def want_picture(t):
    if not t or not isinstance(t, unreal.Texture2D):
        return None
    pictures.setdefault(path_of(t), t)
    return path_of(t)


def color_of(c):
    return [c.r, c.g, c.b, c.a]


def wired(base, part):
    """Follows the wires of a material from one of its inputs back to the first picture or value."""
    prop = getattr(unreal.MaterialProperty, part, None)
    first = quiet(lambda: EDIT.get_material_property_input_node(base, prop)) if prop is not None else None
    if not first:
        return None
    exit_name = str(quiet(lambda: EDIT.get_material_property_input_node_output_name(base, prop), "")).upper()
    seen, line, value, channel = set(), [first], None, {"R": 0, "G": 1, "B": 2, "A": 3}.get(exit_name)
    while line and len(seen) < 60:
        node = line.pop(0)
        if not node or path_of(node) in seen:
            continue
        seen.add(path_of(node))
        kind = node.get_class().get_name()
        if "TextureSample" in kind or "TextureObject" in kind:
            t = want_picture(get(node, "texture"))
            if t:
                return {"picture": t, "setting": str(get(node, "parameter_name") or ""), "channel": channel}
        elif "ComponentMask" in kind and channel is None:
            on = [i for i, n in enumerate("rgba") if get(node, n)]
            channel = on[0] if len(on) == 1 else None
        elif "Constant3Vector" in kind or "Constant4Vector" in kind:
            value = value or {"color": color_of(get(node, "constant"))}
        elif kind == "MaterialExpressionConstant":
            value = value or {"number": float(get(node, "r") or 0.0)}
        elif "VectorParameter" in kind:
            value = value or {"color": color_of(get(node, "default_value")), "setting": str(get(node, "parameter_name") or "")}
        elif "ScalarParameter" in kind:
            value = value or {"number": float(get(node, "default_value") or 0.0), "setting": str(get(node, "parameter_name") or "")}
        line.extend(quiet(lambda: EDIT.get_inputs_for_material_expression(base, node), []) or [])
    return value


def read_material(m):
    base = m if isinstance(m, unreal.Material) else quiet(m.get_base_material)
    made = isinstance(m, unreal.MaterialInstanceConstant)
    r = {"name": str(m.get_name()), "numbers": {}, "colors": {}, "pictures": {}, "others": [], "wired": {}}
    r["blend"], r["both"], r["cut"] = word(get(base, "blend_mode")), bool(get(base, "two_sided")), float(get(base, "opacity_mask_clip_value") or 0.3333)
    r["unlit"] = "UNLIT" in word(get(base, "shading_model"))
    up = m
    for _ in range(20):
        if not isinstance(up, unreal.MaterialInstanceConstant):
            break
        o = get(up, "base_property_overrides")
        if o and "own_blend" not in r and get(o, "override_blend_mode", "b_override_blend_mode", "override__blend_mode"):
            r["own_blend"] = word(get(o, "blend_mode"))
        if o and "own_both" not in r and get(o, "override_two_sided", "b_override_two_sided", "override__two_sided"):
            r["own_both"] = bool(get(o, "two_sided"))
        up = get(up, "parent")
    r["blend"], r["both"] = r.pop("own_blend", r["blend"]), r.pop("own_both", r["both"])

    def values(kind):
        # Older versions don't have all of these.
        names = quiet(lambda: getattr(EDIT, "get_%s_parameter_names" % kind))
        value = quiet(lambda: getattr(EDIT, ("get_material_instance_%s_parameter_value" if made else "get_material_default_%s_parameter_value") % kind))
        if names and value:
            for n in quiet(lambda: names(m), []) or quiet(lambda: names(base), []):
                v = quiet(lambda: value(m if made else base, n))
                if v is not None:
                    yield str(n), v
    for n, v in values("scalar"):
        r["numbers"][n] = float(v)
    for n, v in values("vector"):
        r["colors"][n] = color_of(v)
    for n, v in values("texture"):
        p = want_picture(v)
        if p:
            r["pictures"][n] = p
    for t in quiet(lambda: EDIT.get_used_textures(base), []):
        p = want_picture(t)
        if p:
            r["others"].append(p)
    if isinstance(base, unreal.Material):
        for name, part in PARTS.items():
            w = quiet(lambda: wired(base, part))
            if w:
                r["wired"][name] = w
    return r


def write_picture(t):
    last = None
    for exporter, ending in (("TextureExporterPNG", "png"), ("TextureExporterTGA", "tga")):
        if hasattr(unreal, exporter):
            try:
                return export(t, getattr(unreal, exporter)(), file_for("pictures", path_of(t), ending))
            except Exception as e:
                last = e
    raise last or RuntimeError("this version of Unreal can't write pictures")


def each(things, words, start, end, work):
    """Does something with every one of them, and says how far it is."""
    things = list(things)
    for i, thing in enumerate(things):
        name = thing if isinstance(thing, str) else str(quiet(lambda: thing.asset_name) or "")
        name = name.split("/")[-1].split(".")[0]
        say("%s %d of %d: %s" % (words, i + 1, len(things), name), start + (end - start) * i / max(len(things), 1))
        try:
            work(thing)
        except Exception as e:
            trouble("%s %s" % (words, name), e)
        if i % 200 == 199:
            quiet(unreal.SystemLibrary.collect_garbage)


def main():
    say("Unreal is looking through your project", 0.01)
    out["unreal"] = str(unreal.SystemLibrary.get_engine_version())
    out["game"] = str(quiet(unreal.SystemLibrary.get_project_name) or quiet(unreal.SystemLibrary.get_game_name) or "")
    registry = unreal.AssetRegistryHelpers.get_asset_registry()
    quiet(lambda: registry.search_all_assets(True))
    by_kind = {}
    for a in registry.get_assets_by_path("/Game", recursive=True):
        if "/__External" not in str(a.package_name):
            by_kind.setdefault(kind_of(a), []).append(a)

    wanted = [n.lower() for n in ORDER["levels"]]
    levels = sorted(str(a.package_name) for a in by_kind.get("World", []))
    chosen = [l for l in levels if not wanted or l.lower() in wanted or l.split("/")[-1].lower() in wanted]
    if levels and not chosen:
        raise RuntimeError("there is no such level in this project. It has %s" % ", ".join(l.split("/")[-1] for l in levels[:40]))
    each(chosen, "Level", 0.02, 0.2, lambda l: out["levels"].append(read_level(l)))
    # A level that is only a part of another has come with that one.
    parts = {p for l in out["levels"] for p in l["parts"]}
    if not wanted:
        out["levels"] = [l for l in out["levels"] if l["path"] not in parts]
        each(by_kind.get("SkeletalMesh", []), "Character", 0.2, 0.22, lambda a: want_mesh(load(a), True))

    def write_mesh(path):
        mesh, bones, slots = meshes[path]
        exporter = unreal.SkeletalMeshExporterFBX() if bones else unreal.StaticMeshExporterFBX()
        out["meshes"][path] = {"file": export(mesh, exporter, file_for("meshes", path, "fbx"), fbx()), "bones": bones, "slots": slots}
    each(list(meshes), "Model", 0.22, 0.5, write_mesh)

    def write_material(path):
        out["materials"][path] = read_material(materials[path])
    each(list(materials), "Material", 0.5, 0.58, write_material)

    def write_texture(path):
        t = pictures[path]
        kind = "TC_Normalmap" if "NORMAL" in word(get(t, "compression_settings")) else "TC_Default"
        out["pictures"][path] = {"file": write_picture(t), "kind": kind, "srgb": bool(get(t, "srgb")), "green_up": bool(get(t, "flip_green_channel"))}
    each(list(pictures), "Picture", 0.58, 0.8, write_texture)

    if not wanted:
        skeletons = {}
        for path, (mesh, bones, _) in meshes.items():
            if bones and path in out["meshes"]:
                skeletons.setdefault(path_of(get(mesh, "skeleton")), path)
        count = {}

        def write_movement(asset):
            a = load(asset)
            of = path_of(quiet(a.get_skeleton) or get(a, "skeleton"))
            if of in skeletons and count.get(of, 0) < MOST_MOVEMENTS:
                count[of] = count.get(of, 0) + 1
                file = export(a, unreal.AnimSequenceExporterFBX(), file_for("movements", path_of(a), "fbx"), fbx())
                out["movements"].append({"name": str(a.get_name()), "mesh": skeletons[of], "file": file})
        if skeletons:
            each(by_kind.get("AnimSequence", []), "Movement", 0.8, 0.9, write_movement)

        def write_sound(asset):
            out["sounds"][full(asset)] = export(load(asset), unreal.SoundExporterWAV(), file_for("sounds", str(asset.asset_name), "wav"))
        each(by_kind.get("SoundWave", [])[:MOST_SOUNDS], "Sound", 0.9, 0.95, write_sound)

        def write_blueprint(asset):
            out["blueprints"][full(asset)] = export(load(asset), unreal.ObjectExporterT3D(), file_for("blueprints", str(asset.asset_name), "t3d"))
        each(by_kind.get("Blueprint", [])[:MOST_BLUEPRINTS], "Blueprint", 0.95, 0.99, write_blueprint)


try:
    main()
except Exception as e:
    out["failed"] = str(e).strip().split("\n")[-1]
    unreal.log_warning(traceback.format_exc())
with open(os.path.join(OUT, "project.part"), "w", encoding="utf-8") as f:
    json.dump(out, f)
os.replace(os.path.join(OUT, "project.part"), os.path.join(OUT, "project.json"))
