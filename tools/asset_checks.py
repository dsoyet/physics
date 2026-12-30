"""Offline ASSET-02/03/05 controls, run through 'task assets -- test'."""

import json
import math
import tempfile
from copy import deepcopy
from io import BytesIO
from pathlib import Path
from struct import iter_unpack, pack, unpack_from

from assetio import check, decode, digest, encode, source
from PIL import Image


def read_glb(path):
    blob = source(path)
    n = unpack_from("<I", blob, 12)[0]
    doc = json.loads(blob[20 : 20 + n])

    def get(index):
        view = doc["bufferViews"][index]
        start = n + 28 + view.get("byteOffset", 0)
        return blob[start : start + view["byteLength"]]

    return doc, get


def dimensional(root, name, level, info):
    # Independently read output positions, without trusting accessor bounds.
    x = 0.02 + 0.00014 * math.sin(math.pi / 3) / math.hypot(
        1, 0.0004 / (0.08 * math.pi)
    )
    spans = {
        "coil": [x, 0.04014, 0.04014],
        "lattice": [0.0328] * 3,
        "pendulum": [0.04] * 3,
    }
    pivots = {
        "ruler": {"end": [1, 0, 0]},
        "coil": {"negative": [-0.02, 0.04, 0], "positive": [0.02, 0.04, 0]},
        "lattice": {
            "basis0": [0.02, 0, 0],
            "basis1": [0, 0.02, 0],
            "basis2": [0, 0, 0.02],
        },
        "pendulum": {"cord": [0, 0.04, 0]},
    }
    hi = spans.get(name, [1, 0.04, 0])
    lo = [-v for v in hi] if name != "ruler" else [0, -0.04, 0]
    path = (root if level == "near" else root / "far") / (name + ".glb")
    doc, get = read_glb(path)
    extras = doc["extras"]
    check(
        extras["anchors"] == {"pivot": [0, 0, 0], **pivots[name]}
        and extras["unit"] == "m"
        and extras["up"] == "+Y",
        "anchors/axes",
    )
    check(
        info["sha256"] == digest(source(path))
        and info["recipe"] == digest(source(root / "source" / (name + ".recipe.json"))),
        "file digests",
    )
    primitives = doc["meshes"][0]["primitives"]
    check(len(primitives) == 1, "single slot batch prop")
    pos = doc["accessors"][primitives[0]["attributes"]["POSITION"]]
    points = list(iter_unpack("<fff", get(pos["bufferView"])))
    err = max(
        abs(op(line) - limit[k])
        for k, line in enumerate(zip(*points))
        for op, limit in [(min, lo), (max, hi)]
    )
    check(err < 1e-7, "bounds")
    if name == "ruler":
        check(
            points[1][0] - points[0][0] == 1 and points[2][1] > points[0][1],
            "ruler axis",
        )
        with Image.open(BytesIO(get(doc["images"][0]["bufferView"]))) as image:
            check(image.size == (1000, 64), "scale textures must not shrink")
            for i in range(100):
                bars = sum(
                    image.getpixel((10 * i, y)) == (12, 31, 57) for y in range(64)
                )
                check(bars == (48 if i % 10 == 0 else 24), "ruler marks")
    if name == "pendulum":
        check(all(abs(math.hypot(*p) - 0.04) < 1e-7 for p in points), "radius")
    if name == "lattice":
        sites = {tuple(round((coord + 0.03) / 0.02) for coord in p) for p in points}
        check(len(sites) == 64, "unit cells")
    if name == "coil":
        # Follow the outer vertex of each loop, independently of angular LOD.
        phases = [math.atan2(p[2], p[1]) for p in points[::36]]
        winding = (
            sum(
                math.remainder(y - x, math.tau)
                for x, y in zip(phases, phases[1:] + [0])
            )
            / math.tau
        )
        check(abs(winding - 100) < 1e-7, "turn count")
    return {
        "maxAbsError_m": err,
        "anchors": extras["anchors"],
        "sha256": info["sha256"],
        "vertices": len(points),
        "drawCalls": info["drawCalls"],
        "estimatedGpuBytes": info["estimatedGpuBytes"],
        "loadMs": info["loadMs"],
    }


def fixture(folder):
    """Two disjoint indexed triangles using externally stored colour and data maps."""
    doc = json.loads(source(folder / "ruler.gltf"))
    raw = bytearray(source(folder / "ruler.bin"))
    del raw[doc["bufferViews"].pop()["byteOffset"] :]
    prim = doc["meshes"][0]["primitives"]
    prim.append(deepcopy(prim[0]))
    for i, p in enumerate(prim):
        raw.extend(b"\0" * ((-len(raw)) % 4))
        p.update(material=i, indices=len(doc["accessors"]))
        doc["accessors"].append(
            {
                "componentType": 5123,
                "count": 3,
                "type": "SCALAR",
                "bufferView": len(doc["bufferViews"]),
            }
        )
        doc["bufferViews"].append(
            {"buffer": 0, "byteOffset": len(raw), "byteLength": 6}
        )
        raw.extend(pack("<3H", 3 * i, 3 * i + 1, 3 * i + 2))
    doc["buffers"] = [{"byteLength": len(raw), "uri": "panel.bin"}]
    (folder / "panel.bin").write_bytes(raw)
    maps = folder / "maps"
    maps.mkdir()
    doc.update(images=[], textures=[])
    for i, (name, color) in enumerate(
        [
            ("base", (255, 255, 255)),
            ("normal", (128, 128, 255)),
            ("orm", (255, 167, 51)),
            ("field", (5, 0, 0)),
            ("mask", (0, 50, 180, 255)),
        ]
    ):
        image = Image.new("RGB" if i != 4 else "RGBA", (8, 8), color)
        if i == 0:
            image.paste((0, 0, 0), (0, 0, 1, 8))
        if i == 3:
            image.putpixel((2, 5), (250, 0, 0))
        if i == 4:
            image.paste((0, 0, 0, 0), (0, 0, 4, 8))
        image.save(maps / (name + ".png"))
        doc["images"].append({"uri": "maps/" + name + ".png"})
        doc["textures"].append({"source": i})
    doc["extras"].update(
        scale=False,
        imageSpaces=["sRGB", "linear", "linear", "linear", "sRGB"],
        fieldTexture={"index": 3, "channel": "R", "unit": "1", "min": 0, "max": 1},
    )
    doc["extras"]["provenance"].update(
        purpose="test panel", source="asset_checks.fixture"
    )
    mat = doc["materials"][0]
    mat["pbrMetallicRoughness"].update(metallicRoughnessTexture={"index": 2})
    mat.update(
        normalTexture={"index": 1}, occlusionTexture={"index": 2, "strength": 0.8}
    )
    doc["materials"].append(
        {
            "pbrMetallicRoughness": {"baseColorTexture": {"index": 4}},
            "alphaMode": "MASK",
            "alphaCutoff": 0.4,
        }
    )
    return doc


def materials(api, root):
    out = root / "candidate.glb"
    path = root / "source" / "panel.gltf"
    doc = fixture(path.parent)
    # Provider attribute order is not part of glTF semantics.
    for primitive in doc["meshes"][0]["primitives"]:
        primitive["attributes"] = dict(
            sorted(primitive["attributes"].items(), reverse=True)
        )
    path.write_text(json.dumps(doc), encoding="utf8")
    original = api.install(path, out)
    check(original["materials"] == original["drawCalls"] == 2, "material slots")
    check(decode(out)[0] == source(out), "round trip GLB")
    far = api.install(path, out, original["estimatedGpuBytes"] - 1)
    check(
        far["level"] == "far"
        and far["estimatedGpuBytes"] < original["estimatedGpuBytes"],
        "fallback",
    )
    check(
        api.probe(root, "candidate", required="field")["state"] == "loaded",
        "field load",
    )
    actual, get = read_glb(out)
    check(
        actual["materials"] == doc["materials"]
        and actual["extras"]["fieldTexture"] == doc["extras"]["fieldTexture"],
        "PBR and field",
    )
    check(
        actual["extras"]["imageSpaces"]
        == ["sRGB", "linear", "linear", "linear", "sRGB"],
        "colour space",
    )
    for index, item in enumerate(actual["images"]):
        with Image.open(BytesIO(get(item["bufferView"]))) as image:
            check(
                image.size == ((8, 8) if index == 3 else (4, 4)), "texture dimensions"
            )
            if index == 0:
                check(
                    image.getpixel((0, 0)) == (188, 188, 188),
                    "sRGB linear light average",
                )
            elif index == 1:
                check(image.getpixel((1, 1)) == (128, 128, 255), "normal map")
            elif index == 2:
                check(image.getpixel((1, 1)) == (255, 167, 51), "roughness metal")
            elif index == 3:
                check(
                    image.getpixel((2, 5)) == (250, 0, 0)
                    and image.getpixel((2, 4)) == (5, 0, 0),
                    "field sample",
                )
            else:
                check(image.getchannel("A").getextrema() == (0, 255), "cutout")
    before = [source(out), source(out.with_suffix(".json"))]
    rejected = {}
    for case, keys, value in [
        ("escape", ["buffers", 0, "uri"], "../panel.bin"),
        ("remote", ["images", 0, "uri"], "https://invalid/image.png"),
        ("code", ["images", 0, "uri"], "payload.exe"),
        ("sidecar", ["extensions"], {"load": "bad.exe"}),
        ("colour", ["extras", "imageSpaces", 1], "sRGB"),
        ("length", ["extras", "unit"], "cm"),
        ("axis", ["extras", "up"], "+Z"),
        ("pivot", ["extras", "anchors", "pivot"], [1, 0, 0]),
        ("license", ["extras", "provenance", "license"], "unknown"),
        # Switching a cutout to BLEND without removing alphaCutoff remains invalid.
        ("blend", ["materials", 1, "alphaMode"], "BLEND"),
        ("range", ["bufferViews", 0, "byteOffset"], 100000),
        ("normal", ["accessors", 1, "bufferView"], 0),
        ("slot", ["meshes", 0, "primitives", 0, "material"], -1),
        ("field", ["extras", "fieldTexture", "max"], 0),
        ("bounds", ["accessors", 0, "max"], [1.2, 0.04, 0]),
        ("budget", ["scene"], 0),
    ]:
        bad = deepcopy(doc)
        cursor = bad
        for k in keys[:-1]:
            cursor = cursor[k]
        cursor[keys[-1]] = value
        path.write_bytes(encode(bad))
        try:
            api.install(path, out, 1 if case == "budget" else None)
        except ValueError as exc:
            rejected[case] = str(exc)
        else:
            raise AssertionError(case)
        check(
            before == [source(out), source(out.with_suffix(".json"))],
            "restore last valid pair",
        )
    return {"near": original, "far": far, "rejected": rejected}


def verify(api):
    api.OUTPUT.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=api.OUTPUT) as stage:
        root = Path(stage)
        ref = api.batch(api.DEFAULTS, root)
        check(not ref["failed"], "batch")
        jobs = [
            json.loads(source(root / "source" / (name + ".recipe.json")))
            for name in ref["success"]
        ]
        result = api.batch(jobs, root / "rebuild")
        check(not result["failed"], "rebuild")
        props = {}
        for name, levels in result["success"].items():
            props[name] = {}
            for level, info in levels.items():
                prior = ref["success"][name][level]
                check(
                    {**info, "loadMs": 0} == {**prior, "loadMs": 0},
                    "offline deterministic build",
                )
                props[name][level] = dimensional(root / "rebuild", name, level, info)
            if name != "ruler":
                check(levels["far"]["vertices"] < levels["near"]["vertices"], "LOD")
        # Isolate a failed row while publishing an independent changed variant.
        jobs[1].update(radius=0.06, finish="steel", theme="cream")
        jobs[2]["turns"] = 0
        failed = api.batch(jobs, root)
        check(
            list(failed["failed"]) == ["coil"] and len(failed["success"]) == 3,
            "failed row",
        )
        check(
            api.probe(root, "coil")["sha256"] == props["coil"]["near"]["sha256"],
            "last good coil",
        )
        pendulum = failed["success"]["pendulum"]["near"]
        check(
            pendulum["anchors"]["cord"] == [0, 0.06, 0]
            and pendulum["finish"] == "steel"
            and pendulum["theme"] == "cream",
            "variant",
        )
        before = {
            p: p.stat().st_mtime_ns
            for p in root.rglob("*")
            if p.is_file() and not p.name.startswith(("coil.", "batch-report."))
        }
        jobs[2]["turns"] = 60
        retry = api.batch(jobs, root, "coil")
        check(
            not retry["failed"]
            and list(retry["success"]) == ["coil"]
            and retry["success"]["coil"]["near"]["anchors"]["positive"]
            == [0.012, 0.04, 0],
            "retry one",
        )
        check(
            all(p.stat().st_mtime_ns == stamp for p, stamp in before.items()),
            "other outputs untouched",
        )
        check(api.probe(root, "coil", 1000000)["level"] == "far", "detail fallback")
        check(
            api.probe(root, "ruler", required="scale")["state"] == "loaded",
            "ruler available",
        )
        check(
            api.probe(root, "ruler", required="field")["state"] == "blocked",
            "missing scientific data",
        )
        for folder in (root, root / "far"):
            (folder / "ruler.glb").unlink()
        check(
            api.probe(root, "ruler", required="scale")["state"] == "blocked",
            "missing scale",
        )
        check(api.probe(root, "ruler")["state"] == "neutral", "optional absent")
        checks = materials(api, root)
        report = {
            "tool": api.GENERATOR,
            "hostOnly": True,
            "reconstructed": props,
            "badBatch": failed["failed"],
            "retry": retry["success"],
            "independentVariant": pendulum,
            "maps": checks,
            "fallback": [
                "LOD",
                "neutral",
                "missing scale blocked",
                "missing field blocked",
            ],
        }
        api.write(api.OUTPUT / "verification.json", encode(report))
        print(
            f"{len(props)} props x 2 LODs, batch retry, glTF/GLB, 5 texture roles, {len(checks['rejected'])} rejections and fallback controls passed."
        )
