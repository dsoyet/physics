# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow==13.0.0"]
# ///
"""Build a list of Physics prop recipes or import a metrical glTF / GLB.

build [recipes.json] [--only id] writes validated near/far variants and source.
import file.gltf [--budget-kib n] chooses the best fitting material resolution.
probe id [--budget-kib n] [--require scale|field] verifies a saved variant.
All commands run locally. The static material subset is defined in assetio.py.
"""

import json
import math
import random
import re
import sys
import tempfile
import time
from argparse import ArgumentParser
from io import BytesIO
from pathlib import Path
from struct import error as StructError
from struct import pack

from PIL import Image

sys.dont_write_bytecode = True
from assetio import GENERATOR, check, decode, digest, encode, number, source, unique

OUTPUT = Path("dist/assets")
FAILURES = (
    ArithmeticError,
    KeyError,
    IndexError,
    ValueError,
    TypeError,
    AttributeError,
    OSError,
    StructError,
    Image.DecompressionBombError,
)
FINISHES = {
    "neutral": ([1, 1, 1, 1], 0, 0.6),
    "steel": ([0.78, 0.84, 0.88, 1], 0.96, 0.38),
    "copper": ([0.97, 0.39, 0.14, 1], 0.94, 0.31),
}
THEMES = {"lab": (103, 186), "slate": (127, 148), "cream": (236, 218)}

DEFAULTS = [
    {"id": "ruler", "kind": "ruler", "length": 1, "seed": 3},
    {"id": "pendulum", "kind": "pendulum", "radius": 0.04, "seed": 7},
    {
        "id": "coil",
        "kind": "coil",
        "radius": 0.04,
        "turns": 100,
        "finish": "copper",
        "pitch": 0.0004,
        "seed": 11,
    },
    {"id": "lattice", "kind": "lattice", "pitch": 0.02, "count": 4, "seed": 23},
]


def prop(spec, far=False):
    vertices = []
    anchors = {"pivot": [0, 0, 0]}
    kind = spec["kind"]
    rng = random.Random(spec["seed"])

    def grid(rows, cols, fn):
        for row in range(rows):
            for col in range(cols):
                for i, j in [(0, 0), (1, 0), (0, 1), (1, 0), (1, 1), (0, 1)]:
                    u, v = (row + i) / rows, (col + j) / cols
                    x, normal = fn(u, v)
                    vertices.append((x, normal, (u, v)))

    def sphere(center, r, n):
        def skin(u, v):
            a, b = math.tau * u, math.pi * (v - 0.5)
            normal = (
                math.cos(a) * math.cos(b),
                math.sin(b),
                -math.sin(a) * math.cos(b),
            )
            return tuple(x + r * y for x, y in zip(center, normal)), normal

        grid(n, n // 2, skin)

    if kind == "pendulum":
        r = spec["radius"]
        check(0 < r < 1, "radius")
        sphere([0] * 3, r, 16 if far else 32)
        anchors["cord"] = [0, r, 0]
    elif kind == "lattice":
        n, d = spec["count"], spec["pitch"]
        check(2 <= n <= 6 and 0 < d <= 0.5, "lattice limits")
        for i in range(n**3):
            sphere(
                [((i // (n**j)) % n - (n - 1) / 2) * d for j in range(3)],
                0.14 * d,
                4 if far else 8,
            )
        for i in range(3):
            anchors[f"basis{i}"] = [d if k == i else 0 for k in range(3)]
    elif kind == "coil":
        turns, r, pitch = spec["turns"], spec["radius"], spec["pitch"]
        check(1 <= turns <= 120 and 0 < pitch < r < 1, "coil limits")

        def wire(u, v):
            theta, phi = math.tau * turns * u, math.tau * v
            s, c = math.sin(theta), math.cos(theta)
            k = pitch / (math.tau * r)
            p, q = math.sin(phi) / math.hypot(1, k), math.cos(phi)
            pos = (pitch * turns * (u - 0.5), r * c, r * s)
            normal = (p, c * q + k * p * s, s * q - k * p * c)
            return tuple(x + 0.35 * pitch * y for x, y in zip(pos, normal)), normal

        grid((12 if far else 24) * turns, 6, wire)
        anchors["negative"] = [-pitch * turns / 2, r, 0]
        anchors["positive"] = [pitch * turns / 2, r, 0]
    elif kind == "ruler":
        length = spec["length"]
        check(0 < length <= 4, "length")
        grid(1, 1, lambda u, v: ((length * u, (v - 0.5) * 0.08, 0), (0, 0, 1)))
        anchors["end"] = [length, 0, 0]
    else:
        raise ValueError("unknown prop")
    tex = Image.new(
        "RGB", (1000, 64), (*THEMES[spec.get("theme", "lab")], rng.randrange(164, 244))
    )
    if kind == "ruler":
        for i in range(100):
            tex.paste((12, 31, 57), (i * 10, 0, i * 10 + 2, 48 if i % 10 == 0 else 24))
    data = BytesIO()
    tex.save(data, format="PNG")
    return vertices, anchors, data.getvalue()


def package(vertices, anchors, texture, provenance):
    views, accessors = [], []
    raw = bytearray()

    def add(blob):
        raw.extend(b"\0" * ((-len(raw)) % 4))
        views.append({"buffer": 0, "byteOffset": len(raw), "byteLength": len(blob)})
        raw.extend(blob)
        return len(views) - 1

    for j, width in enumerate([3, 3, 2]):
        values = [v[j] for v in vertices]
        view = add(b"".join(pack("<" + "f" * width, *row) for row in values))
        accessors.append(
            {
                "bufferView": view,
                "componentType": 5126,
                "count": len(vertices),
                "type": f"VEC{width}",
                "min": list(map(min, zip(*values))),
                "max": list(map(max, zip(*values))),
            }
        )
    image = add(texture)
    scene = {
        "asset": {"version": "2.0", "generator": GENERATOR},
        "extras": {
            "unit": "m",
            "up": "+Y",
            "anchors": anchors,
            "colorSpace": "sRGB",
            "provenance": provenance,
        },
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0}],
        "buffers": [{"byteLength": len(raw)}],
        "bufferViews": views,
        "accessors": accessors,
        "images": [{"bufferView": image, "mimeType": "image/png"}],
        "textures": [{"source": 0}],
        "materials": [
            {
                "pbrMetallicRoughness": {
                    "baseColorTexture": {"index": 0},
                    "metallicFactor": 0.0,
                    "roughnessFactor": 0.6,
                }
            }
        ],
        "meshes": [
            {
                "primitives": [
                    {
                        "attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2},
                        "material": 0,
                        "mode": 4,
                    }
                ]
            }
        ],
    }
    return scene, raw


def write(path, data):
    path.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as f:
        f.write(data)
    tmp = Path(f.name)
    try:
        tmp.replace(path)
    finally:
        tmp.unlink(missing_ok=True)


def publish(outputs):
    # Validate a whole prop before replacing anything. Restore old files on IO errors.
    backup = {p: p.read_bytes() if p.is_file() else None for p in outputs}
    done = []
    try:
        for p, data in outputs.items():
            if backup[p] != data:
                write(p, data)
                done.append(p)
    except OSError:
        for p in reversed(done):
            if backup[p] is None:
                p.unlink()
            else:
                write(p, backup[p])
        raise


def install(path, target, budget=None):
    check(path.resolve() != target.resolve(), "keep source and derived files separate")
    start = time.perf_counter()
    data, manifest = decode(path)
    if budget is not None and manifest["estimatedGpuBytes"] > budget:
        data, manifest = decode(path, True)
        check(
            manifest["estimatedGpuBytes"] <= budget,
            "reduced textures still exceed budget",
        )
    manifest.update(id=target.stem)
    publish({target: data, target.with_suffix(".json"): encode(manifest)})
    return {"loadMs": round((time.perf_counter() - start) * 1000, 3), **manifest}


def identifier(value):
    return (
        isinstance(value, str)
        and re.fullmatch(r"[A-Za-z0-9_-]{1,64}", value)
        and not re.fullmatch(
            r"(?:con|prn|aux|nul|com[0-9]|lpt[0-9]|batch-report|verification|import-report)",
            value,
            re.IGNORECASE,
        )
    )


def generate(job, root):
    name = job["id"]
    kind = job["kind"]
    fields = {
        "ruler": ["length"],
        "pendulum": ["radius"],
        "coil": ["radius", "turns", "pitch"],
        "lattice": ["count", "pitch"],
    }[kind]
    check(identifier(name) and name.casefold() != "candidate", "unsafe id")
    check(
        set(job) <= {"id", "seed", "kind", "finish", "theme", *fields}
        and type(job["seed"]) is int
        and 0 <= job["seed"] < 2**64
        and all(
            number(job[f], 0, 120)
            and (f not in {"turns", "count"} or type(job[f]) is int)
            for f in fields
        ),
        "recipe",
    )
    finish = job.get("finish", "neutral")
    theme = job.get("theme", "lab")
    base, metal, rough = FINISHES[finish]
    check(theme in THEMES, "theme")
    recipe = encode(job)
    meta = {
        "author": GENERATOR,
        "license": "project-original",
        "source": digest(recipe),
        "scope": "Physics",
        "purpose": kind,
        "attribution": "Physics",
    }
    parts = {root / "source" / (name + ".recipe.json"): recipe}
    reports = {}
    root.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=root) as stage:
        for level in ("near", "far"):
            far = level == "far"
            scene, raw = package(*prop(job, far), meta)
            scene["extras"]["scale"] = kind == "ruler"
            scene["materials"][0]["pbrMetallicRoughness"].update(
                baseColorFactor=base, metallicFactor=metal, roughnessFactor=rough
            )
            scene["buffers"][0]["uri"] = name + ".bin"
            path = Path(stage) / (name + ".gltf")
            path.write_bytes(encode(scene))
            path.with_suffix(".bin").write_bytes(raw)
            folder = root / "far" if far else root
            for file in (path, path.with_suffix(".bin")):
                parts[folder / "source" / file.name] = file.read_bytes()
            start = time.perf_counter()
            data, manifest = decode(path, far)
            load_ms = (time.perf_counter() - start) * 1000
            manifest.update(
                id=name,
                seed=job["seed"],
                recipe=meta["source"],
                theme=theme,
                finish=finish,
            )
            if far:
                near = reports["near"]
                check(
                    manifest["anchors"] == near["anchors"]
                    and all(
                        math.dist(a, b) < 1e-6
                        for a, b in zip(manifest["bounds_m"], near["bounds_m"])
                    ),
                    "LOD alignment",
                )
                manifest["nearSHA"] = near["sha256"]
            parts[folder / (name + ".glb")] = data
            parts[folder / (name + ".json")] = encode(manifest)
            reports[level] = {"loadMs": round(load_ms, 3), **manifest}
    publish(parts)
    return reports


def batch(jobs, root, only=None):
    check(type(jobs) is list and 0 < len(jobs) <= 256, "recipe array")
    ids = [j.get("id") if isinstance(j, dict) else None for j in jobs]
    keys = [x.casefold() if identifier(x) else None for x in ids]
    check(only is None or only in ids, "unknown id")
    report = {"tool": GENERATOR, "success": {}, "failed": {}}
    for index, (job, key) in enumerate(zip(jobs, keys)):
        if only is not None and only != ids[index]:
            continue
        name = ids[index] if key and keys.count(key) == 1 else "#" + str(index)
        try:
            check(key and keys.count(key) == 1, "missing, unsafe or duplicate id")
            report["success"][name] = generate(job, root)
        except FAILURES as e:
            report["failed"][name] = {"row": index, "issue": str(e)}
    write(root / "batch-report.json", encode(report))
    return report


def probe(root, name, budget=None, required=None):
    """Validate and select a saved level without consulting the original source."""
    check(identifier(name), "unsafe id")
    errors = []
    for folder in (root, root / "far"):
        path = folder / (name + ".glb")
        try:
            start = time.perf_counter()
            manifest = json.loads(
                source(path.with_suffix(".json")), object_pairs_hook=unique
            )
            check(
                manifest["id"] == name and manifest["sha256"] == digest(source(path)),
                "manifest mismatch",
            )
            _, actual = decode(path)
            for k in (
                "anchors",
                "bounds_m",
                "estimatedGpuBytes",
                "drawCalls",
                "provenance",
                "sha256",
            ):
                check(manifest[k] == actual[k], "asset metadata mismatch")
            check(
                manifest.get("transparent") == actual.get("transparent"),
                "transparent sort policy mismatch",
            )
            check(budget is None or actual["estimatedGpuBytes"] <= budget, "GPU budget")
            if required == "scale":
                check(
                    actual["scale"]
                    and "end" in actual["anchors"]
                    and actual["textureMaps"],
                    "missing scale",
                )
            if required == "field":
                check(actual["fieldTexture"], "missing numerical data")
            return {
                "state": "loaded",
                "id": name,
                "sha256": manifest["sha256"],
                "level": manifest["level"],
                "estimatedGpuBytes": actual["estimatedGpuBytes"],
                "drawCalls": actual["drawCalls"],
                "loadMs": round((time.perf_counter() - start) * 1000, 3),
                **(
                    {"transparent": actual["transparent"]}
                    if "transparent" in actual
                    else {}
                ),
                "warnings": errors,
            }
        except FAILURES as e:
            errors.append(str(e))
    return {
        "state": "blocked" if required else "neutral",
        "required": required,
        "id": name,
        "warnings": errors,
    }


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["build", "import", "test", "probe"])
    parser.add_argument("path", nargs="?")
    parser.add_argument("--only")
    parser.add_argument("--budget-kib", type=int)
    parser.add_argument("--require", choices=["scale", "field"])
    args = parser.parse_args()
    budget = args.budget_kib * 1024 if args.budget_kib is not None else None
    check(
        budget is None or (budget > 0 and args.action in ("probe", "import")),
        "invalid budget",
    )
    check(args.require is None or args.action == "probe", "probe only")
    check(args.only is None or args.action == "build", "build only")
    if args.action == "test":
        from asset_checks import verify

        verify(sys.modules[__name__])
    elif args.action == "probe":
        report = probe(OUTPUT, args.path, budget, args.require)
        print(json.dumps(report, indent=2))
        if report["state"] == "blocked":
            raise SystemExit(1)
    elif args.action == "import":
        check(args.path, "input required")
        report = install(Path(args.path), OUTPUT / "candidate.glb", budget)
        write(OUTPUT / "import-report.json", encode(report))
        print(json.dumps(report, indent=2))
    else:
        jobs = (
            json.loads(source(Path(args.path)), object_pairs_hook=unique)
            if args.path
            else DEFAULTS
        )
        report = batch(jobs, OUTPUT, args.only)
        print(
            "Built:",
            ", ".join(report["success"]),
            "Report:",
            OUTPUT / "batch-report.json",
        )
        if report["failed"]:
            raise SystemExit(json.dumps(report["failed"]))


if __name__ == "__main__":
    try:
        main()
    except FAILURES as exc:
        raise SystemExit(f"Asset rejected: {exc}") from exc
