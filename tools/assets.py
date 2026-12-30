# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow==13.0.0"]
# ///
"""Import or rebuild metrical Physics props. Only the validated static subset
(one untransformed mesh, triangles, packed float attributes, opaque sRGB PNG)
crosses into a derived GLB. Never execute or copy unvalidated source metadata.
All geometry is right-handed and Y up. The pivot is the local origin.
"""

import json
import math
import random
import re
import tempfile
import time
from argparse import ArgumentParser
from hashlib import sha256
from io import BytesIO
from pathlib import Path
from struct import iter_unpack, pack, unpack_from

from PIL import Image, __version__

OUTPUT = Path("dist/assets")
MAX_BYTES = 16 << 20
GENERATOR = "physics-props@1"
DEFAULTS = [
    {"id": "ruler", "kind": "ruler", "length": 1, "seed": 3},
    {"id": "pendulum", "kind": "pendulum", "radius": 0.04, "seed": 7},
    {
        "id": "coil",
        "kind": "coil",
        "radius": 0.04,
        "turns": 100,
        "pitch": 0.0004,
        "seed": 11,
    },
    {"id": "lattice", "kind": "lattice", "pitch": 0.02, "count": 4, "seed": 23},
]


def check(flag, label):
    if not flag:
        raise ValueError(label)


def encode(obj):
    return json.dumps(
        obj, allow_nan=False, sort_keys=True, separators=(",", ":")
    ).encode()


def source(path):
    check(path.stat().st_size <= MAX_BYTES, "resource budget")
    return path.read_bytes()


def digest(data):
    return sha256(data).hexdigest()


def png(data):
    with Image.open(BytesIO(data), formats=["PNG"]) as image:
        w, h = image.size
        check(
            1 <= w <= 2048
            and 1 <= h <= 2048
            and image.mode == "RGB"
            and not image.is_animated
            and "transparency" not in image.info,
            "opaque RGB only",
        )
        image.load()
        out = BytesIO()
        Image.frombytes("RGB", image.size, image.tobytes()).save(out, format="PNG")
        return out.getvalue(), [w, h]


def prop(spec):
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
        sphere([0] * 3, r, 32)
        anchors["cord"] = [0, r, 0]
    elif kind == "lattice":
        n, d = spec["count"], spec["pitch"]
        check(2 <= n <= 6 and 0 < d <= 0.5, "lattice limits")
        for i in range(n**3):
            sphere(
                [((i // (n**j)) % n - (n - 1) / 2) * d for j in range(3)], 0.14 * d, 8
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

        grid(24 * turns, 6, wire)
        anchors["negative"] = [-pitch * turns / 2, r, 0]
        anchors["positive"] = [pitch * turns / 2, r, 0]
    elif kind == "ruler":
        length = spec["length"]
        check(0 < length <= 4, "length")
        grid(1, 1, lambda u, v: ((length * u, (v - 0.5) * 0.08, 0), (0, 0, 1)))
        anchors["end"] = [length, 0, 0]
    else:
        raise ValueError("unknown prop")
    tex = Image.new("RGB", (1000, 64), (103, 186, rng.randrange(164, 244)))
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


def glb(scene, raw):
    js = encode(scene)
    js += b" " * ((-len(js)) % 4)
    binary = bytes(raw) + b"\0" * ((-len(raw)) % 4)
    return (
        pack("<4sIII4s", b"glTF", 2, 28 + len(js) + len(binary), len(js), b"JSON")
        + js
        + pack("<I4s", len(binary), b"BIN\0")
        + binary
    )


def decode(path):
    data = source(path)
    resources = [digest(data)]

    def local(uri, ext):
        check(
            isinstance(uri, str)
            and re.fullmatch(r"[\w.-]{1,128}", uri)
            and uri.endswith(ext),
            "unsupported external reference",
        )
        folder = path.parent.resolve()
        file = (folder / uri).resolve(strict=True)
        check(file.parent == folder and file.is_file(), "external link")
        payload = source(file)
        resources.append(digest(payload))
        return payload

    if path.suffix == ".glb":
        magic, version, size, n, kind = unpack_from("<4sIII4s", data)
        check(
            (magic, version, size, kind) == (b"glTF", 2, len(data), b"JSON")
            and n % 4 == 0,
            "header",
        )
        doc = json.loads(data[20 : 20 + n])
        m, kind = unpack_from("<I4s", data, 20 + n)
        check(kind == b"BIN\0" and m % 4 == 0 and m + n + 28 == size, "binary")
        raw = data[28 + n :]
        check("uri" not in doc["buffers"][0], "ambiguous buffer")
    else:
        check(path.suffix == ".gltf", "unknown format")
        doc = json.loads(data)
        raw = local(doc["buffers"][0]["uri"], ".bin")
    check(
        doc["asset"]["version"] == "2.0"
        and doc["nodes"] == [{"mesh": 0}]
        and doc["scene"] == 0
        and doc["scenes"] == [{"nodes": [0]}]
        and set(doc)
        <= {
            "scene",
            "scenes",
            "nodes",
            "buffers",
            "bufferViews",
            "accessors",
            "images",
            "textures",
            "materials",
            "meshes",
            "asset",
            "extras",
        },
        "unsupported glTF structure",
    )
    check(
        len(doc["buffers"])
        == len(doc["images"])
        == len(doc["meshes"])
        == len(doc["materials"])
        == 1,
        "one mesh/material",
    )
    length = doc["buffers"][0]["byteLength"]
    check(0 <= len(raw) - length <= 3, "buffer length")

    def view(index):
        check(type(index) == int and index >= 0, "index")
        d = doc["bufferViews"][index]
        start = d.get("byteOffset", 0)
        end = start + d["byteLength"]
        check(
            d["buffer"] == 0
            and 0 <= start < end <= length
            and start % 4 == 0
            and "byteStride" not in d,
            "buffer range",
        )
        return raw[start:end]

    material = doc["materials"][0]
    pbr = material["pbrMetallicRoughness"]
    check(
        set(material) <= {"pbrMetallicRoughness", "alphaMode"}
        and material.get("alphaMode", "OPAQUE") == "OPAQUE"
        and pbr["baseColorTexture"] == {"index": 0}
        and doc["textures"] == [{"source": 0}]
        and set(pbr) <= {"baseColorTexture", "metallicFactor", "roughnessFactor"}
        and all(0 <= pbr.get(k, 1) <= 1 for k in ["metallicFactor", "roughnessFactor"]),
        "material",
    )
    image = doc["images"][0]
    if "uri" in image:
        check("bufferView" not in image, "ambiguous texture")
        blob = local(image["uri"], ".png")
    else:
        check(image["mimeType"] == "image/png", "texture format")
        blob = view(image["bufferView"])
    texture, dims = png(blob)
    (primitive,) = doc["meshes"][0]["primitives"]
    check(
        primitive.get("mode", 4) == 4
        and primitive["material"] == 0
        and set(primitive) <= {"attributes", "mode", "material"},
        "triangles",
    )
    arrays = []
    for name, width in [("POSITION", 3), ("NORMAL", 3), ("TEXCOORD_0", 2)]:
        idx = primitive["attributes"][name]
        check(type(idx) == int and idx >= 0, "attribute index")
        a = doc["accessors"][idx]
        check(
            a["componentType"] == 5126
            and a["type"] == f"VEC{width}"
            and not a.get("byteOffset")
            and "sparse" not in a
            and not a.get("normalized"),
            "float arrays",
        )
        b = view(a["bufferView"])
        check(
            0 < len(b) == a["count"] * 4 * width <= 150000 * 4 * width
            and a["count"] % 3 == 0,
            "triangles",
        )
        values = list(iter_unpack("<" + "f" * width, b))
        check(
            all(all(math.isfinite(x) and abs(x) <= 10 for x in v) for v in values),
            "range",
        )
        if name == "NORMAL":
            check(all(abs(math.hypot(*v) - 1) < 1e-5 for v in values), "normals")
        elif name == "POSITION":
            for op in [min, max]:
                check(
                    math.dist(list(map(op, zip(*values))), a[op.__name__]) < 1e-5,
                    "declared bounds",
                )
        arrays.append(values)
    extras = doc["extras"]
    meta = extras["provenance"]
    check(
        extras["unit"] == "m"
        and extras["up"] == "+Y"
        and extras["colorSpace"] == "sRGB",
        "units/axes",
    )
    check(
        set(meta) == {"author", "license", "source", "scope"}
        and all(isinstance(v, str) and 0 < len(v) <= 128 for v in meta.values()),
        "provenance required",
    )
    anchors = extras["anchors"]
    check(
        anchors.get("pivot") == [0, 0, 0]
        and len(anchors) <= 32
        and all(
            re.fullmatch(r"[a-zA-Z0-9_-]{1,32}", k)
            and len(v) == 3
            and all(abs(x) <= 10 for x in v)
            for k, v in anchors.items()
        ),
        "anchors",
    )
    vertices = list(zip(*arrays, strict=True))
    normalized, raw = package(vertices, anchors, texture, meta)
    normalized["materials"] = [material]
    return glb(normalized, raw), {
        "files": resources,
        "dims": dims,
        "vertices": len(vertices),
        "anchors": anchors,
        "provenance": meta,
        "unit": "m",
        "up": "+Y",
        "colorSpace": "sRGB",
        "decodedBytes": dims[0] * dims[1] * 3,
    }


def write(path, data):
    path.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as f:
        f.write(data)
    tmp = Path(f.name)
    try:
        tmp.replace(path)
    finally:
        tmp.unlink(missing_ok=True)


def install(path, target):
    start = time.perf_counter()
    data, manifest = decode(path)
    manifest.update(sha256=digest(data), tool=GENERATOR, pillow=__version__)
    write(target, data)
    write(target.with_suffix(".json"), encode(manifest))
    print(
        target.name,
        manifest["sha256"],
        round((time.perf_counter() - start) * 1000, 2),
        "ms",
    )
    return manifest


def generate(job, root):
    name = job["id"]
    check(re.fullmatch(r"[\w-]{1,64}", name), "id")
    scene, raw = package(
        *prop(job),
        {
            "author": GENERATOR,
            "license": "project-original",
            "source": digest(encode(job)),
            "scope": "Physics",
        },
    )
    folder = root / "source"
    scene["buffers"][0]["uri"] = name + ".bin"
    write(folder / (name + ".bin"), raw)
    path = folder / (name + ".gltf")
    write(path, encode(scene))
    write(folder / (name + ".recipe.json"), encode(job))
    return install(path, root / (name + ".glb"))


def test():
    with tempfile.TemporaryDirectory() as folder:
        p = Path(folder)
        ref = generate(DEFAULTS[0], p)
        out = p / "ruler.glb"
        original = source(out)
        check(decode(out)[1]["anchors"]["end"] == [1, 0, 0], "metre")
        check(generate(DEFAULTS[0], p) == ref, "offline reconstruction")
        path = p / "source/ruler.gltf"
        doc = json.loads(source(path))
        for uri in ["../ruler.bin", "https://invalid/x.bin", "bad.exe"]:
            doc["buffers"][0]["uri"] = uri
            write(path, encode(doc))
            try:
                install(path, out)
            except ValueError:
                check(source(out) == original, "rollback")
            else:
                raise AssertionError(uri)
        print("Ruler, regeneration, containment, URI rejection and rollback passed.")


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["build", "import", "test"])
    parser.add_argument("path", nargs="?", type=Path)
    parser.add_argument("--only")
    args = parser.parse_args()
    if args.action == "test":
        test()
    elif args.action == "import":
        check(args.path is not None, "input required")
        install(args.path, OUTPUT / "candidate.glb")
    else:
        jobs = json.loads(source(args.path)) if args.path else DEFAULTS
        selected = [job for job in jobs if args.only is None or job["id"] == args.only]
        check(
            selected and len(selected) == len({j["id"] for j in selected}),
            "unknown or duplicate id",
        )
        failed = []
        for job in selected:
            try:
                generate(job, OUTPUT)
            except (ArithmeticError, KeyError, ValueError, TypeError, OSError) as e:
                failed.append((job["id"], str(e)))
        if failed:
            raise ValueError(failed)


if __name__ == "__main__":
    main()
