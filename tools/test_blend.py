# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow==13.0.0"]
# ///
"""Incremental ASSET-03 checks. New files only in dist/fork-blend.
Orthographic CPU colour buffers, no device or screen capture.
"""

import io
import json
import math
from copy import deepcopy
from pathlib import Path
from struct import pack

from assetio import check, decode, digest, encode
from assets import OUTPUT, install, package
from PIL import Image
from theme_lab import PANE, PANE_CENTRE, Bench, Window, archive, load_pane

ROOT = Path("dist/fork-blend")


def panel(name, depths, opaque=False):
    image = Image.new("RGBA", (8, 8), (255, 0, 0, 128))
    packed = io.BytesIO()
    image.save(packed, format="PNG")
    corners = [(-0.4, -0.4), (0.4, -0.4), (0.4, 0.4), (-0.4, 0.4)]
    vertices = []
    for z0, z1 in depths:
        for x, y in corners:
            z = z0 if x < 0 else z1
            normal = (z0 - z1, 0, 0.8)
            vertices.append(
                (
                    (x, y, z),
                    tuple(c / math.hypot(*normal) for c in normal),
                    (x + 0.5, y + 0.5),
                )
            )
    scene, raw = package(
        vertices,
        {"pivot": [0, 0, 0]},
        packed.getvalue(),
        {
            "author": "Physics",
            "license": "CC0-1.0",
            "source": "tools/test_blend.py",
            "purpose": "transparency calibration",
            "scope": "redistributable",
            "attribution": "none",
        },
    )
    first = scene["materials"][0]
    first.update(alphaMode="BLEND", doubleSided=True)
    scene["materials"].append(
        {
            "alphaMode": "BLEND",
            "doubleSided": True,
            "pbrMetallicRoughness": {"baseColorFactor": [0, 0, 1, 0.5]},
        }
    )
    if opaque:
        scene["materials"].append(
            {
                "doubleSided": True,
                "pbrMetallicRoughness": {"baseColorFactor": [0, 1, 0, 1]},
            }
        )
    prim = scene["meshes"][0]["primitives"]
    base = prim.pop()
    for i in range(len(depths)):
        raw.extend(bytes(-len(raw) % 4))
        j = len(scene["bufferViews"])
        scene["bufferViews"].append(
            {"buffer": 0, "byteOffset": len(raw), "byteLength": 12}
        )
        raw.extend(pack("<6H", *(4 * i + x for x in (0, 1, 2, 0, 2, 3))))
        prim.append({**base, "indices": len(scene["accessors"]), "material": i})
        scene["accessors"].append(
            {"type": "SCALAR", "componentType": 5123, "bufferView": j, "count": 6}
        )
    scene["buffers"][0]["byteLength"] = len(raw)
    path = ROOT / f"{name}.gltf"
    scene["buffers"][0]["uri"] = f"{name}.bin"
    path.with_suffix(".bin").write_bytes(raw)
    path.write_bytes(encode(scene))
    return path, scene


def sample(path, back=False):
    info, tex = load_pane(path, back, 8 << 20)
    check(info["state"] == "loaded", "preview load")
    centre = PANE // 2
    colour = tex.getpixel((centre, centre))
    # A shared diagonal must be composited once, just like an interior point.
    check(tex.getpixel((centre - 4, centre)) == colour, "seam")
    return {"rgba": colour, "order": info["order"], "hidden": info["blendHidden"]}


def expected(front):
    # Straight-alpha compositing over a transparent background. Red alpha
    # 128/255, blue 1/2. Both input colours use exact primary endpoints.
    red = 128 / 255
    blue = 0.5
    total = red + blue - red * blue
    r = red if front else red * (1 - blue)
    b = blue * (1 - red) if front else blue

    def gamma(v):
        return round((1.055 * (v / total) ** (1 / 2.4) - 0.055) * 255)

    return gamma(r), 0, gamma(b), round(total * 255)


def main():
    ROOT.mkdir(parents=True, exist_ok=False)
    valid, doc = panel("source", [(0.03, 0.03), (0.01, 0.01)])
    target = ROOT / "candidate.glb"
    original = install(valid, target)
    check(
        original["transparent"]["slots"] == [0, 1] and original["drawCalls"] == 2,
        "slot order",
    )
    check(decode(target)[0] == target.read_bytes(), "GLB round trip")
    front = sample(target)
    back = sample(target, True)
    check(front["rgba"] == expected(True) and front["order"] == [[1, 0]], "front")
    check(back["rgba"] == expected(False) and back["order"] == [[0, 1]], "back")
    reduced = ROOT / "reduced.glb"
    far = install(valid, reduced, original["estimatedGpuBytes"] - 1)
    check(far["level"] == "far" and sample(reduced) == front, "LOD lost alpha")
    preserved = (
        digest(target.read_bytes()),
        digest(target.with_suffix(".json").read_bytes()),
    )
    invalid = ROOT / "invalid.gltf"
    refusals = {}
    for label in ("mixed-cutoff", "range", "scale", "bad-mode", "no-declaration"):
        obj = deepcopy(doc)
        slot = obj["materials"][0]
        if label == "mixed-cutoff":
            slot["alphaCutoff"] = 0.5
        elif label == "range":
            slot["pbrMetallicRoughness"]["baseColorFactor"] = [1, 1, 1, 1.01]
        elif label == "scale":
            obj["extras"]["scale"] = True
        elif label == "bad-mode":
            slot["alphaMode"] = "FADE"
        else:
            slot.pop("alphaMode")
        invalid.write_bytes(encode(obj))
        try:
            install(invalid, target)
        except ValueError as e:
            refusals[label] = str(e)
        else:
            raise ValueError("accepted " + label)
        check(
            preserved
            == (
                digest(target.read_bytes()),
                digest(target.with_suffix(".json").read_bytes()),
            ),
            "previous pair modified",
        )
    variants = {}
    for name, z in [
        ("overlap", (0.03, 0.03)),
        ("intersection", (0.04, 0.002)),
        ("coplanar", (0.01, 0.01)),
    ]:
        path, _ = panel(
            name,
            [z, (0.01, 0.01), (0.02, 0.02) if name == "overlap" else (0.0, 0.0)],
            True,
        )
        item = ROOT / (name + ".glb")
        install(path, item)
        case = sample(item)
        if name == "overlap":
            check(
                not case["hidden"] and case["rgba"] == (188, 187, 0, 255),
                "opaque depth",
            )
        else:
            check(
                case["hidden"] and case["rgba"] == (0, 255, 0, 255),
                "ambiguous ordering",
            )
        variants[name] = case
    # The optional pane replaces decorations, never a measurement layer.
    import tkinter as tk

    record = archive(Path("dist/science/run-3.json"))
    bench = Bench(OUTPUT, record, 8 << 20, ROOT / "intersection.glb")
    bench.pick = 1
    bench.setup()
    bench.position(386)
    before = bench.read()
    check(before["scale_enabled"] and before["probe_m"] == 0.75, "ruler")
    root = tk.Tk()
    root.withdraw()
    try:
        ui = Window(root, bench)
        icons = sorted(ui.c.bbox(i) for i in ui.c.find_all() if ui.c.type(i) == "image")
        box = next(b for b in icons if b[0] < PANE_CENTRE[0] < b[2])
        check(
            box[0] > 480 and box[1] > 167 and box[3] < 316, "pane overlaps instruments"
        )
        check(
            any(
                "已隐藏" in ui.c.itemcget(i, "text")
                for i in ui.c.find_all()
                if ui.c.type(i) == "text"
            ),
            "silent fallback",
        )
        ui.buttons["装饰"].invoke()
        check(
            before == bench.read() and "pane" not in bench.textures,
            "measurement changed",
        )
    finally:
        root.destroy()
    report = {
        "scope": "CPU texture compositing and hidden Tk item bounds. No XR or GPU check.",
        "front": front,
        "back": back,
        "reduced": far["textureMaps"][0],
        "cases": variants,
        "preserved": preserved,
        "rejected": refusals,
        "probe_m": before["probe_m"],
        "protected_region": box,
    }
    (ROOT / "report.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2) + "\n", "utf8"
    )
    print(front, back, variants, box)


if __name__ == "__main__":
    main()
