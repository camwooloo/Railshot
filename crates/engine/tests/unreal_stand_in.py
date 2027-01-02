"""Stands in for the Unreal Editor in a test: a tiny project with the few objects that `export.py` asks about.
It is named like the project and started by Python itself, so the test needs no Unreal and nothing of Epic's."""
import os
import shutil
import struct
import sys
import types
import wave
import zlib

HERE = os.environ["RAILSHOT_TESTS"]
u = types.ModuleType("unreal")


class Thing:
    def __init__(self, path="", **settings):
        self.path, self.settings = path, settings

    def get_editor_property(self, n):
        if n not in self.settings:
            raise Exception("Failed to find property '%s'" % n)
        return self.settings[n]

    def set_editor_property(self, n, v):
        self.settings[n] = v

    def get_path_name(self):
        return self.path

    def get_name(self):
        return self.path.split(".")[-1]

    def get_class(self):
        return Thing("/Script/Engine." + type(self).__name__)

    def __getattr__(self, n):
        if n.startswith("_") or n in ("path", "settings"):
            raise AttributeError(n)
        if n in self.settings:
            return self.settings[n]
        raise AttributeError(n)


def kind(name, *parents):
    made = type(name, parents or (Thing,), {})
    setattr(u, name, made)
    return made


class Vector:
    def __init__(self, x, y, z, w=0.0):
        self.x, self.y, self.z, self.w = x, y, z, w


class Transform:
    def __init__(self, at=(0, 0, 0), turn=(0, 0, 0, 1), scale=(1, 1, 1)):
        self.translation, self.rotation, self.scale3d = Vector(*at), Vector(*turn), Vector(*scale)


class Color:
    def __init__(self, r, g, b, a=1.0):
        self.r, self.g, self.b, self.a = r, g, b, a


class Word:
    def __init__(self, name):
        self.name = name


u.Transform = Transform
StaticMesh, SkeletalMesh, Texture2D = kind("StaticMesh"), kind("SkeletalMesh"), kind("Texture2D")
Interface = kind("MaterialInterface")
Material, Instance = kind("Material", Interface), kind("MaterialInstanceConstant", Interface)
Scene = kind("SceneComponent")
StaticPart = kind("StaticMeshComponent", Scene)
Instanced = kind("InstancedStaticMeshComponent", StaticPart)
SkeletalPart, LightPart = kind("SkeletalMeshComponent", Scene), kind("LightComponent", Scene)
Sun, Cone = kind("DirectionalLightComponent", LightPart), kind("SpotLightComponent", LightPart)
Actor = kind("Actor")
Start, Fog = kind("PlayerStart", Actor), kind("ExponentialHeightFog", Actor)
Sample = kind("MaterialExpressionTextureSampleParameter2D")
Number = kind("MaterialExpressionConstant")
Bones, Movement, Sound, Blueprint = kind("Skeleton"), kind("AnimSequence"), kind("SoundWave"), kind("Blueprint")
for n in ("StaticMeshExporterFBX", "SkeletalMeshExporterFBX", "AnimSequenceExporterFBX", "TextureExporterPNG", "SoundExporterWAV", "ObjectExporterT3D", "FbxExportOption", "AssetExportTask"):
    kind(n)


def get_components_by_class(self, kind):
    return [p for p in self.parts if isinstance(p, kind)]


Actor.get_components_by_class = get_components_by_class
Actor.get_actor_label = lambda self: self.label
Actor.get_actor_transform = lambda self: self.t
Scene.get_world_transform = lambda self: self.t
Scene.is_visible = lambda self: True
Scene.get_collision_enabled = lambda self: 1
Scene.get_material = lambda self, i: self.others[i] if self.others else self.mesh.settings["slots"][i]
Instanced.get_instance_count = lambda self: len(self.all)
Instanced.get_instance_transform = lambda self, i, world: self.all[i]
SkeletalPart.get_skeletal_mesh_asset = lambda self: self.mesh
Movement.get_skeleton = lambda self: self.skeleton
u.CollisionEnabled = types.SimpleNamespace(NO_COLLISION=0)


def slots(*all):
    return {"slots": all, "static_materials": [Thing(material_interface=m, material_slot_name="Slot") for m in all], "materials": [Thing(material_interface=m, material_slot_name="Slot") for m in all]}


wall = Texture2D("/Game/Art/T_Wall_D.T_Wall_D", compression_settings=Word("TC_DEFAULT"), srgb=True, flip_green_channel=False)
red = Texture2D("/Game/Art/T_Red_D.T_Red_D", compression_settings=Word("TC_DEFAULT"), srgb=True, flip_green_channel=False)
base = Material("/Game/Art/M_Base.M_Base", blend_mode=Word("BLEND_OPAQUE"), two_sided=False, opacity_mask_clip_value=0.33, shading_model=Word("MSM_DEFAULT_LIT"))
mine = Instance("/Game/Art/MI_Red.MI_Red", parent=base, base_property_overrides=Thing(override_blend_mode=False))
slab = StaticMesh("/Game/Art/SM_Slab.SM_Slab", **slots(base))
bones = Bones("/Game/Art/SK_Bend_Skeleton.SK_Bend_Skeleton")
bend = SkeletalMesh("/Game/Art/SK_Bend.SK_Bend", skeleton=bones, **slots(base))


def part(kind, mesh, **more):
    more.setdefault("others", None)
    more.setdefault("t", Transform())
    return kind("/Game/Maps/Yard.Yard:Part", mesh=mesh, static_mesh=mesh, **more)


ACTORS = [
    Actor("a", label="Slab", parts=[part(StaticPart, slab, t=Transform((100, 200, 300), (0, 0, 0.7071068, 0.7071068), (1, 2, -1)), others=[mine])]),
    Actor("b", label="Stones", parts=[part(Instanced, slab, all=[Transform((0, 0, 0)), Transform((500, 0, 0))])]),
    Actor("c", label="Sun", parts=[Sun(t=Transform(turn=(0, 0.7071068, 0, 0.7071068)), light_color=Color(255, 255, 255), intensity=10.0, use_temperature=False)]),
    Actor("d", label="Spot", parts=[Cone(t=Transform((0, 0, 400), (0, 0.7071068, 0, 0.7071068)), light_color=Color(255, 128, 0), intensity=50.0, intensity_units=Word("CANDELAS"), attenuation_radius=800.0, outer_cone_angle=30.0)]),
    Start("e", label="Start", t=Transform((0, -300, 90), (0, 0, 0.7071068, 0.7071068)), parts=[]),
    Fog("f", label="Fog", parts=[]),
]


def asset(kind, path, thing=None):
    package, name = path.split(".")
    return types.SimpleNamespace(package_name=package, asset_name=name, asset_class_path=types.SimpleNamespace(asset_name=kind), thing=thing)


ASSETS = [
    asset("World", "/Game/Maps/Yard.Yard"), asset("World", "/Game/Maps/Part.Part"), asset("StaticMesh", slab.path, slab), asset("SkeletalMesh", bend.path, bend),
    asset("AnimSequence", "/Game/Art/A_Bow.A_Bow", Movement("/Game/Art/A_Bow.A_Bow", skeleton=bones)),
    asset("SoundWave", "/Game/Art/S_Beep.S_Beep", Sound("/Game/Art/S_Beep.S_Beep")), asset("Blueprint", "/Game/BP_Door.BP_Door", Blueprint("/Game/BP_Door.BP_Door")),
]
u.AssetRegistryHelpers = types.SimpleNamespace(get_asset_registry=lambda: types.SimpleNamespace(search_all_assets=lambda now: None, get_assets_by_path=lambda path, recursive: ASSETS))
u.EditorAssetLibrary = types.SimpleNamespace(load_asset=lambda p: next(a.thing for a in ASSETS if a.package_name == p))
u.EditorLoadingAndSavingUtils = types.SimpleNamespace(load_map=lambda p: p)
u.EditorLevelUtils = types.SimpleNamespace(get_levels=lambda w: [types.SimpleNamespace(get_outermost=lambda p=p: types.SimpleNamespace(get_name=lambda: p)) for p in ((w, "/Game/Maps/Part") if w.endswith("Yard") else (w,))])
u.EditorActorSubsystem = object
u.get_editor_subsystem = lambda kind: types.SimpleNamespace(get_all_level_actors=lambda: ACTORS)
u.SystemLibrary = types.SimpleNamespace(get_engine_version=lambda: "5.4.4", get_project_name=lambda: "My Yard", collect_garbage=lambda: None)
u.MaterialProperty = types.SimpleNamespace(MP_BASE_COLOR=0, MP_ROUGHNESS=1)
WIRES = {0: Sample("sample", texture=wall, parameter_name="Main"), 1: Number("number", r=0.25)}
u.MaterialEditingLibrary = types.SimpleNamespace(
    get_material_property_input_node=lambda m, p: WIRES.get(p), get_inputs_for_material_expression=lambda m, n: [], get_scalar_parameter_names=lambda m: [], get_vector_parameter_names=lambda m: [],
    get_texture_parameter_names=lambda m: ["Main"], get_material_instance_texture_parameter_value=lambda m, n: red, get_material_default_texture_parameter_value=lambda m, n: wall)
Instance.get_base_material = lambda self: base
u.log_warning = lambda t: print("LogPython: Error: " + t)


def run_asset_export_task(task):
    s = task.settings
    kind, to, thing = type(s["exporter"]).__name__, s["filename"], s["object"]
    if "FBX" in kind:
        shutil.copy(os.path.join(HERE, "slab.fbx" if kind.startswith("Static") else "bend.fbx"), to)
    elif "PNG" in kind:
        row = b"\0" + bytes([200, 20, 20, 255] if thing is red else [90, 90, 90, 255]) * 4
        chunk = lambda n, d: struct.pack(">I", len(d)) + n + d + struct.pack(">I", zlib.crc32(n + d))
        with open(to, "wb") as f:
            f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 4, 4, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(row * 4)) + chunk(b"IEND", b""))
    elif "WAV" in kind:
        with wave.open(to, "wb") as f:
            f.setnchannels(1)
            f.setsampwidth(2)
            f.setframerate(8000)
            f.writeframes(b"\0\0" * 800)
    else:
        with open(to, "w") as f:
            f.write("Begin Object Class=/Script/Engine.Blueprint\nEnd Object\n")


u.Exporter = types.SimpleNamespace(run_asset_export_task=run_asset_export_task)
sys.modules["unreal"] = u
script = next(a for a in sys.argv if a.startswith("-script="))[8:].strip('"')
with open(script, encoding="utf-8") as f:
    exec(compile(f.read(), script, "exec"), {"__name__": "__main__"})
