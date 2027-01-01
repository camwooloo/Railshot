"""Makes crates/engine/src/simready/list.txt.gz, the list of NVIDIA's reviewed SimReady assets on the page Assets.

    git clone https://github.com/NVIDIA-Omniverse/simready-central
    python3 tools/simready/list.py details simready-central details.json   # asks Hugging Face about every asset, only what is new
    python3 tools/simready/list.py build simready-central details.json

The list only has names, licences and addresses. The assets themselves stay where they are until somebody picks one.
"""
import collections, csv, gzip, json, os, re, sys, subprocess, tempfile, time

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
    """Licence, root file, small picture, size and files of each asset, from its own package.

    Read with git, which needs a few requests for a whole set of assets. One request for each file would be nearly 20,000."""
    known = json.load(open(out)) if os.path.exists(out) else {}
    sets = collections.defaultdict(list)
    for (s, p), c in assets(mirror).items():
        if known.get(f"{s}/{p}", {}).get("commit") != c:
            sets[s].append((p, c))
    parts = {"package": "com.nvidia.simready.packaging.json", "bom": ".metadata/com.nvidia.simready.packaging.bom.json", "roots": ".metadata/com.nvidia.simready.root_usds.json"}

    def one(dataset):
        with tempfile.TemporaryDirectory() as place:
            def git(*args, give=None, lazy="1"):
                env = os.environ | {"GIT_NO_LAZY_FETCH": lazy, "GIT_TERMINAL_PROMPT": "0", "GIT_LFS_SKIP_SMUDGE": "1"}
                return subprocess.run(["git", "-C", place, *args], input=give, env=env, check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE).stdout

            def fetch(ids, *more):
                ids = sorted(ids)
                for n in range(0, len(ids), 10):
                    for wait in (60, 300, 0):
                        try:
                            git("-c", "fetch.negotiationAlgorithm=noop", "fetch", "-q", "--no-tags", "--no-write-fetch-head", *more, "--stdin", "o", give="\n".join(ids[n:n + 10]).encode())
                            break
                        except subprocess.CalledProcessError as e:
                            print(dataset, "waits:", e.stderr.decode(errors="replace").strip().splitlines()[-1:], flush=True)
                            time.sleep(wait)
                    else:
                        raise TimeoutError(f"{dataset} doesn't answer")

            git("init", "-q", "--bare")
            for k, v in [("url", f"https://huggingface.co/datasets/{dataset}"), ("promisor", "true"), ("partialclonefilter", "blob:limit=300k")]:
                git("config", f"remote.o.{k}", v)
            # All of its history with the small files is one request, and the large ones are only addresses there. Asking for thousands of files, it often refuses.
            fetch(["main"], "--filter=blob:limit=300k")
            newest = git("rev-list", "--all", "--max-count=1").decode().strip() or sets[dataset][-1][1]
            for c in {c for _, c in sets[dataset]}:
                try:
                    git("cat-file", "-e", c + "^{tree}")
                except subprocess.CalledProcessError:
                    fetch([c], "--depth=1", "--filter=blob:limit=300k")
            trees = {}
            for c in {c for _, c in sets[dataset]}:
                rows = git("ls-tree", "-r", "-z", c).decode(errors="replace").split("\0")
                trees[c] = {r.split("\t", 1)[1]: r.split()[2] for r in rows if r}
            where = {(p, k): trees[c].get((p + "/" if p else "") + f) for p, c in sets[dataset] for k, f in parts.items()}
            wanted = {b for b in where.values() if b}
            here = {r.split()[0] for r in git("cat-file", "--batch-check", "--batch-all-objects").decode().splitlines()}
            if wanted - here:
                fetch(wanted - here, "--filter=blob:none")
            read = {b: json.loads(git("cat-file", "blob", b)) for b in wanted}
            found = {}
            for p, c in sets[dataset]:
                package, bom, roots = (read.get(where[p, k]) for k in parts)
                files = [(i["relative_path"], i["size"]) for i in (bom or {}).get("items", [])]
                # The list of a package doesn't name everything in it, so the pictures come from the folder itself.
                start = p + "/" if p else ""
                pictures = [f[len(start):] for f in trees[c] if f.startswith(start) and "/.thumbs/" in "/" + f]
                found[f"{dataset}/{p}"] = {"commit": c, "package": package, "roots": roots, "files": files, "pictures": pictures}
            if dataset.startswith("PalatialSim/"):
                # Its packages are only numbers, and a table beside them says what they are.
                table = csv.DictReader(git("cat-file", "blob", newest + ":data/asset-names.csv").decode().splitlines())
                called = {r["asset_id"]: " ".join(r["name"].split()) for r in table}
                for p, _ in sets[dataset]:
                    found[f"{dataset}/{p}"]["name"] = called.get(p)
            return found

    for dataset in sorted(sets, key=lambda s: len(sets[s])):
        try:
            found = one(dataset)
        except TimeoutError as e:
            print(e, "now. Run this again later for it", flush=True)
            continue
        known |= found
        json.dump(known, open(out + ".new", "w"))
        os.replace(out + ".new", out)
        print(len(found), "of", dataset, flush=True)


# What NVIDIA's own names start with. The search still finds it, but on a small card it would hide the name itself.
SORTS = re.compile(r"^(food_(produce|prepared|beverage|packaged|dessert|condiment)|food|kitchenware|dishware|cookware|utensils?|hand[tT]ool|testing[tT]ool|power[tT]ool|misc|ppe|grocery(_(condiment|bakery|produce|dairy|packaged))?|decor"
                   r"|consumables?|appliance|accessory|body[pP]art|stationery|stationary|fixture|drivetrain|suspension|equipment|primitives|service[eE]quipment|engine[aA]ssembly|airSystem|coolingSystem|fuelSystem|electricalSystem)_(?=[a-zA-Z]{3})")


def title(name):
    name = re.sub(r"\.usd[acz]?$", "", name.split("/")[-1])
    name = re.sub(r"^(sm|sk|prop)_", "", name, flags=re.I)
    name = SORTS.sub("", name)
    name = re.sub(r"[_-]([0-9a-f]{8}|(?=[A-Z0-9]*\d)[A-Z0-9]{9,12})$", "", name)
    last = re.search(r"_([a-z]\d{2,3})(_\d+)?$", name)
    name = name[: last.start()] if last else name
    name = re.sub(r"([a-z])([A-Z])", r"\1 \2", name.replace("_", " "))
    words = [w if re.fullmatch(r"[A-Z0-9]{2,}", w) else w.lower() for w in name.split()]
    words = " ".join(words)
    return words[:1].upper() + words[1:], last[1].upper() if last else ""


def picture(files):
    """The small picture of 256 pixels, if there is one."""
    all = [f for f in files if "/.thumbs/256x256/" in "/" + f and f.endswith(".png")]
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
            if re.fullmatch(r"[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}", path):
                name = "Object without a name"
            if said := d.get("name"):
                name, which = said[:1].upper() + re.sub(r"(?<=\W)[A-Z](?=[a-z])", lambda m: m[0].lower(), said[1:]), ""
            size = sum(s for _, s in d.get("files", []))
            rows.append([path, commit, "/".join(k.replace("_", " ") for k in kind), name, which, str(pack.get("license") or "?").lower(), picture(d.get("pictures", [])), str(size // 100_000)])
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
