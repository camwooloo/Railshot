"""Makes crates/engine/src/simready/list.txt.gz, the list of NVIDIA's reviewed SimReady assets on the page Assets.

    git clone https://github.com/NVIDIA-Omniverse/simready-central
    python3 tools/simready/list.py details simready-central details.json   # asks Hugging Face about every asset, only what is new
    python3 tools/simready/list.py build simready-central details.json

The list only has names, licences and addresses. The assets themselves stay where they are until somebody picks one.
"""
import collections, concurrent.futures, gzip, json, os, re, sys, time, urllib.error, urllib.request

ADDRESS = re.compile(r"https://huggingface\.co/datasets/([\w.-]+/[\w.-]+)/resolve/([0-9a-f]{40})/([^?#]*)com\.nvidia\.simready\.packaging\.json")
OUT = os.path.join(os.path.dirname(__file__), "../../crates/engine/src/simready/list.txt.gz")


# How the makers write their names, and what those without categories of their own make.
NAMES = {
    "nvidia": "NVIDIA", "physicl": "Physicl", "PalatialSim": "Palatial", "projectsim": "projectsim by Kaedim", "UCLA-VAIL": "UCLA VAIL", "Style3D-AI": "Style3D",
    "rigyd": "Rigyd", "LGElectronics": "LG Electronics", "quiktech": "QuikTech", "deeproboticslab": "DEEP Robotics", "FANUC-CORPORATION": "FANUC", "onrobot": "OnRobot",
    "Robotiq-Official": "Robotiq", "TraneTechnologies": "Trane Technologies", "enactic": "Enactic", "frankarobotics": "Franka Robotics", "agibot-assets": "AGIBOT",
    "AGIBOT-X": "AGIBOT", "AGIBOT-Yuanzheng": "AGIBOT", "econsystems": "e-con Systems", "zeroerr": "ZeroErr", "TeradyneRobotics": "Teradyne Robotics", "standardbots": "Standard Bots",
}
ROBOTS = "nvidia/isaacsim-assets deeproboticslab/ FANUC-CORPORATION/ onrobot/ Robotiq-Official/ enactic/ frankarobotics/ AGIBOT-X/ agibot-assets/ AGIBOT-Yuanzheng/ zeroerr/ Comau/ Menlo/ TeradyneRobotics/ standardbots/".split()


def assets(mirror):
    """The newest version of each asset. Later lines are newer."""
    found = {}
    for folder, _, files in sorted(os.walk(os.path.join(mirror, "submissions"))):
        for name in sorted(files):
            for line in open(os.path.join(folder, name), encoding="utf-8"):
                if m := ADDRESS.fullmatch(line.strip()):
                    found[m[1], m[3].strip("/")] = m[2]
    return found


def spaces(mirror):
    """Who the makers are, and the category of each asset."""
    who, kinds = {}, {}
    folder = os.path.join(mirror, "namespaces")
    for f in sorted(os.listdir(folder)):
        if f.endswith(".categories.json"):
            def walk(node, path):
                if isinstance(node, str):
                    kinds.setdefault(node, path)
                elif isinstance(node, list):
                    for n in node:
                        walk(n, path)
                elif isinstance(node, dict):
                    for k, v in node.items():
                        walk(v, path + [k])
            walk(json.load(open(os.path.join(folder, f), encoding="utf-8")), [])
        elif f.endswith(".json"):
            who[f[:-5]] = json.load(open(os.path.join(folder, f), encoding="utf-8"))
    return who, kinds


def details(mirror, out):
    """Licence, root file, small picture, size and files of each asset, from its own package."""
    known = json.load(open(out)) if os.path.exists(out) else {}
    wanted = [(s, p, c) for (s, p), c in assets(mirror).items() if known.get(f"{s}/{p}", {}).get("commit") != c]
    token = os.environ.get("HF_TOKEN")

    def get(url):
        head = {"User-Agent": "Railshot list"} | ({"Authorization": f"Bearer {token}"} if token else {})
        for wait in (1, 4, 15, 40, 90, 0):
            try:
                with urllib.request.urlopen(urllib.request.Request(url, headers=head), timeout=60) as r:
                    return json.load(r)
            except urllib.error.HTTPError as e:
                if e.code in (401, 403, 404, 410):
                    return None
            except (OSError, ValueError):
                pass
            time.sleep(wait)
        raise SystemExit(f"{url} doesn't answer")

    def one(a):
        dataset, path, commit = a
        base = f"https://huggingface.co/datasets/{dataset}/resolve/{commit}/" + (path + "/" if path else "")
        pack = get(base + "com.nvidia.simready.packaging.json")
        bom = get(base + ".metadata/com.nvidia.simready.packaging.bom.json")
        roots = get(base + ".metadata/com.nvidia.simready.root_usds.json")
        files = [(i["relative_path"], i["size"]) for i in (bom or {}).get("items", [])]
        return f"{dataset}/{path}", {"commit": commit, "package": pack, "roots": roots, "files": files}

    with concurrent.futures.ThreadPoolExecutor(12) as pool:
        for n, (name, d) in enumerate(pool.map(one, wanted), 1):
            known[name] = d
            if n % 200 == 0 or n == len(wanted):
                json.dump(known, open(out + ".new", "w"))
                os.replace(out + ".new", out)
                print(n, "of", len(wanted), flush=True)


def title(name):
    name = re.sub(r"\.usd[acz]?$", "", name.split("/")[-1])
    name = re.sub(r"^(sm|sk|prop)_", "", name, flags=re.I)
    name = re.sub(r"[_-]([0-9a-f]{8}|(?=[A-Z0-9]*\d)[A-Z0-9]{9,12})$", "", name)
    last = re.search(r"_([a-z]\d{2,3})(_\d+)?$", name)
    name = name[: last.start()] if last else name
    name = re.sub(r"([a-z])([A-Z])", r"\1 \2", name.replace("_", " "))
    words = [w if re.fullmatch(r"[A-Z0-9]{2,}", w) else w.lower() for w in name.split()]
    words = " ".join(words)
    return words[:1].upper() + words[1:], last[1].upper() if last else ""


def picture(files):
    """The small picture of 256 pixels, if there is one."""
    all = [f for f, _ in files if "/.thumbs/256x256/" in "/" + f and f.endswith(".png")]
    plain = [f for f in all if not re.search(r"_(light|dark|transparent)\.png$", f)]
    return min(plain or all, key=lambda f: (f.count("/"), len(f)), default="")


def build(mirror, known):
    known = json.load(open(known)) if os.path.exists(known) else {}
    who, kinds = spaces(mirror)
    sets = collections.defaultdict(list)
    for (dataset, path), commit in assets(mirror).items():
        sets[dataset].append((path, commit))
    lines = []
    for dataset in sorted(sets, key=lambda d: -len(sets[d])):
        space = who.get(dataset.split("/")[0], {})
        if space.get("alias_of"):
            space = who.get(space["alias_of"], space)
        lines.append("\t".join(["@", dataset, space.get("display_name") or NAMES.get(dataset.split("/")[0], dataset.split("/")[0])]))
        rows = []
        for path, commit in sorted(sets[dataset]):
            full = f"{dataset}/{path}"
            d = known.get(full, {})
            pack = d.get("package") or {}
            kind = kinds.get(full) or kinds.get(f"{dataset}/*") or (["Robots"] if any(dataset.startswith(r) for r in ROBOTS) else [])
            name, which = title(path or dataset.split("/")[1])
            size = sum(s for _, s in d.get("files", []))
            rows.append([path, commit, "/".join(k.replace("_", " ") for k in kind), name, which, str(pack.get("license") or "?").lower(), picture(d.get("files", [])), str(size // 100_000)])
        same = collections.Counter(r[3] for r in rows)
        number = collections.Counter()
        before = None
        for r in rows:
            n = r[3]
            if same[n] > 1:
                number[n] += 1
                r[3] += " " + (r[4] or str(number[n]))
            commit, r[1] = r[1], "" if r[1] == before else r[1]
            before = commit
            del r[4]
            assert not any("\t" in x or "\n" in x for x in r)
            lines.append("\t".join(r))
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "wb") as f, gzip.GzipFile("", "wb", 9, f, 0) as z:
        z.write(("\n".join(lines) + "\n").encode())
    print(len(lines) - len(sets), "assets,", os.path.getsize(OUT) // 1000, "kB")


if __name__ == "__main__":
    {"details": details, "build": build}[sys.argv[1]](*sys.argv[2:])
