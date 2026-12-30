"""Physics host GLB loader. Repack only declared, validated static data.

One right-handed metre mesh, one or more triangle/material slots, packed
accessors, TEXCOORD_0. OPAQUE and MASK need no view-dependent sorting.
BLEND has straight alpha and linear coverage. The theme workbench sorts
transparent fragments per view, after opaque surfaces and cutouts.
Numerical maps in extras.fieldTexture and metrical ticks stay full size.
"""

import json
import math
import re
from hashlib import sha256
from io import BytesIO
from pathlib import PurePosixPath
from struct import iter_unpack, pack, unpack_from

from PIL import Image, __version__

GENERATOR = "physics-props@2"
MAX_BYTES = 16 << 20


def check(ok, why):
    if not ok:
        raise ValueError(why)


def encode(obj):
    return json.dumps(
        obj, allow_nan=False, sort_keys=True, separators=(",", ":")
    ).encode()


def unique(items):
    d = dict(items)
    check(len(d) == len(items), "duplicate JSON key")
    return d


def source(path):
    check(path.is_file() and path.stat().st_size <= MAX_BYTES, "resource budget")
    return path.read_bytes()


def digest(data):
    return sha256(data).hexdigest()


def number(v, low=0, high=1):
    return type(v) in (float, int) and low <= v <= high


def at(seq, index):
    check(type(index) is int and 0 <= index < len(seq), "invalid index")
    return seq[index]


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


def thumbnail(image, role):
    w, h = image.size
    size = (max(1, w // 2), max(1, h // 2))
    if role in ("normal", "mask", "blend"):
        # Keep encoded normals and alpha samples. Avoid filtering RGB across
        # transparent texels or interpreting the alpha channel as sRGB.
        return image.resize(size, Image.Resampling.NEAREST), "nearest"
    if role not in ("base", "emission"):
        return image.resize(size, Image.Resampling.BOX), "linear-box"

    # Average radiance, not nonlinear 8-bit intensity.
    def linear(v):
        u = v / 255
        return u / 12.92 if u <= 0.04045 else ((u + 0.055) / 1.055) ** 2.4

    def srgb(v):
        return round(
            255 * (v * 12.92 if v <= 0.0031308 else 1.055 * v ** (1 / 2.4) - 0.055)
        )

    lut = [linear(i) for i in range(256)]
    rgb = []
    for chan in image.convert("RGB").split():
        data = chan.point(lut, mode="F").resize(size, Image.Resampling.BOX)
        rgb.append(
            Image.frombytes(
                "L", size, bytes(srgb(x) for x in data.get_flattened_data())
            )
        )
    return Image.merge("RGB", rgb), "sRGB-linear-box"


def texture(blob, role, far):
    check(blob.endswith(b"\x00\x00\x00\x00IEND\xaeB\x60\x82"), "PNG trailer")
    space = "sRGB" if role in ("base", "mask", "emission", "blend") else "linear"
    with Image.open(BytesIO(blob), formats=["PNG"]) as img:
        w, h = img.size
        check(
            max(w, h) <= 2048
            and not img.is_animated
            and img.mode in ("L", "RGB", "RGBA")
            and "transparency" not in img.info
            and not img.info.get("icc_profile"),
            "PNG format",
        )
        gamma = img.info.get("gamma", 0.45455 if space == "sRGB" else 1)
        check(
            abs(gamma - (0.45455 if space == "sRGB" else 1)) < 0.0001
            and (space == "sRGB" or "srgb" not in img.info),
            "texture colour space",
        )
        if role == "normal":
            check(img.mode == "RGB", "normal texture needs XYZ")
        if role == "mask":
            check(img.mode == "RGBA", "cutout alpha required")
        elif img.mode == "RGBA" and role != "blend":
            check(
                img.getchannel("A").getextrema() == (255, 255),
                "undeclared transparency",
            )
        clean = img.convert("RGBA" if role in ("mask", "blend") else "RGB")
        method = "native"
        if far:
            clean, method = thumbnail(clean, role)
        clean.info.clear()
        out = BytesIO()
        clean.save(out, "PNG", compress_level=6)
        return out.getvalue(), {
            "role": role,
            "colorSpace": space,
            "sourceSize": [w, h],
            "size": list(clean.size),
            "filter": method,
            "sourceSHA": digest(blob),
            "codec": "PNG lossless 6",
            "gpuBytes": 4 * clean.width * clean.height,
        }


def decode(path, far=False):
    data = source(path)
    resources = [digest(data)]

    def local(uri, ext):
        check(
            isinstance(uri, str)
            and uri.endswith(ext)
            and len(uri) <= 192
            and all(re.fullmatch(r"[\w-]+(?:\.[\w-]+)*", p) for p in uri.split("/")),
            "unsupported external reference",
        )
        root = path.parent.resolve()
        item = (root / PurePosixPath(uri)).resolve(strict=True)
        check(item.is_relative_to(root) and item.suffix == ext, "external link")
        payload = source(item)
        resources.append(digest(payload))
        return payload

    if path.suffix == ".glb":
        check(len(data) >= 28, "short GLB")
        magic, version, size, n, kind = unpack_from("<4sIII4s", data)
        check(
            (magic, version, size, kind) == (b"glTF", 2, len(data), b"JSON")
            and n % 4 == 0
            and n + 28 <= size,
            "header",
        )
        doc = json.loads(data[20 : 20 + n], object_pairs_hook=unique)
        m, kind = unpack_from("<I4s", data, 20 + n)
        check(kind == b"BIN\0" and m % 4 == 0 and m + n + 28 == size, "binary")
        raw = data[28 + n :]
        check("uri" not in doc["buffers"][0], "ambiguous buffer")
    else:
        check(path.suffix == ".gltf", "format")
        doc = json.loads(data, object_pairs_hook=unique)
        raw = local(doc["buffers"][0]["uri"], ".bin")
    check(
        set(doc)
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
        }
        and set(doc["asset"]) <= {"version", "generator", "copyright"}
        and doc["asset"]["version"] == "2.0"
        and doc["nodes"] == [{"mesh": 0}]
        and doc["scene"] == 0
        and doc["scenes"] == [{"nodes": [0]}]
        and len(doc["buffers"]) == len(doc["meshes"]) == 1
        and set(doc["meshes"][0]) == {"primitives"},
        "unsupported scene",
    )
    buf = doc["buffers"][0]
    length = buf["byteLength"]
    check(
        set(buf) <= {"uri", "byteLength"}
        and type(length) is int
        and 0 < length <= len(raw) <= length + 3
        and not any(raw[length:]),
        "length",
    )
    extras = doc["extras"]
    check(
        set(extras)
        <= {
            "unit",
            "up",
            "anchors",
            "colorSpace",
            "provenance",
            "scale",
            "fieldTexture",
            "imageSpaces",
        }
        and extras["unit"] == "m"
        and extras["up"] == "+Y"
        and extras["colorSpace"] == "sRGB"
        and type(extras.get("scale", False)) is bool,
        "metres, +Y up, sRGB colour required",
    )
    anchors = extras["anchors"]
    check(
        anchors.get("pivot") == [0, 0, 0]
        and len(anchors) <= 32
        and all(
            re.fullmatch("[a-zA-Z0-9_-]{1,32}", k)
            and len(v) == 3
            and all(number(x, -10, 10) for x in v)
            for k, v in anchors.items()
        ),
        "anchors",
    )
    meta = extras["provenance"]
    check(
        {"author", "license", "source", "scope"}
        <= set(meta)
        <= {"author", "license", "source", "scope", "attribution", "purpose"}
        and all(
            isinstance(v, str) and v.strip() and v.isprintable() and len(v) <= 160
            for v in meta.values()
        )
        and meta["license"].strip().casefold()
        not in ("unknown", "none", "unlicensed", "未授权", "未知"),
        "provenance",
    )

    out = bytearray()
    views = []
    used = set()

    def put(blob):
        out.extend(b"\0" * ((-len(out)) % 4))
        views.append({"buffer": 0, "byteOffset": len(out), "byteLength": len(blob)})
        out.extend(blob)
        check(len(out) <= MAX_BYTES, "packed resources exceed budget")
        return len(views) - 1

    def view(index):
        item = at(doc["bufferViews"], index)
        offset = item.get("byteOffset", 0)
        n = item["byteLength"]
        check(
            set(item) <= {"buffer", "byteOffset", "byteLength", "target"}
            and item["buffer"] == 0
            and type(offset) is int
            and type(n) is int
            and offset % 4 == 0
            and 0 <= offset < offset + n <= length,
            "packed buffer range",
        )
        used.add(index)
        return raw[offset : offset + n]

    primitives = doc["meshes"][0]["primitives"]
    materials = doc["materials"]
    images = doc.get("images", [])
    textures = doc.get("textures", [])
    check(
        1 <= len(materials) <= len(primitives) <= 32
        and len(images) <= 16
        and len(textures) <= 32,
        "slot budget",
    )
    attributes = {}
    total = 0
    bounds = [[math.inf] * 3, [-math.inf] * 3]
    material_ids = set()
    for prim in primitives:
        check(
            set(prim) <= {"mode", "attributes", "material", "indices"}
            and prim.get("mode", 4) == 4,
            "triangles",
        )
        at(materials, prim["material"])
        material_ids.add(prim["material"])
        fields = prim["attributes"]
        check(
            {"POSITION", "NORMAL", "TEXCOORD_0"}
            <= set(fields)
            <= {"POSITION", "NORMAL", "TEXCOORD_0", "TANGENT"},
            "attributes",
        )
        n = at(doc["accessors"], fields["POSITION"])["count"]
        check(type(n) is int and 0 < n <= 150000, "vertex count")
        slots = dict(sorted(fields.items()))
        if "indices" in prim:
            slots["indices"] = prim["indices"]
        else:
            check(n % 3 == 0, "incomplete triangles")
        for field, index in slots.items():
            a = at(doc["accessors"], index)
            check(
                set(a)
                <= {
                    "type",
                    "componentType",
                    "count",
                    "bufferView",
                    "min",
                    "max",
                    "byteOffset",
                    "normalized",
                }
                and not a.get("byteOffset", 0)
                and not a.get("normalized", False)
                and type(a["count"]) is int,
                "packed accessor",
            )
            if index in attributes:
                check(attributes[index] == (field, n), "ambiguous accessor")
                continue
            attributes[index] = (field, n)
            blob = view(a["bufferView"])
            if field == "indices":
                fmt = {5121: "B", 5123: "H", 5125: "I"}.get(a["componentType"])
                check(
                    a["type"] == "SCALAR"
                    and fmt
                    and 0 < a["count"] <= 450000
                    and a["count"] % 3 == 0,
                    "indices",
                )
                indices = [r[0] for r in iter_unpack("<" + fmt, blob)]
                check(len(indices) == a["count"] and max(indices) < n, "index range")
            else:
                dim = {"POSITION": 3, "NORMAL": 3, "TEXCOORD_0": 2, "TANGENT": 4}[field]
                check(
                    a["type"] == f"VEC{dim}"
                    and a["componentType"] == 5126
                    and a["count"] == n
                    and len(blob) == 4 * n * dim,
                    "attribute size",
                )
                values = list(iter_unpack("<" + "f" * dim, blob))
                check(
                    all(-10 <= x <= 10 for v in values for x in v),
                    "nonfinite or out of range",
                )
                if field in ("NORMAL", "TANGENT"):
                    check(
                        all(
                            abs(math.hypot(*v[:3]) - 1) < 1e-5
                            and (dim == 3 or abs(v[3]) == 1)
                            for v in values
                        ),
                        "invalid normal/tangent",
                    )
                if field == "POSITION":
                    total += n
                    check(total <= 150000, "vertex budget")
                    for j, op in enumerate((min, max)):
                        bound = list(map(op, zip(*values)))
                        check(
                            math.dist(bound, a[op.__name__]) <= 1e-5, "declared bounds"
                        )
                        bounds[j] = list(map(op, bounds[j], bound))
            a["bufferView"] = put(blob)
    check(
        len(attributes) == len(doc["accessors"])
        and len(material_ids) == len(materials),
        "unused slots",
    )
    geometry_bytes = len(out)
    roles = {}
    referenced = set()

    def bind(slot, role):
        item = at(textures, slot["index"])
        check(
            set(item) == {"source"} and slot.get("texCoord", 0) == 0, "texture source"
        )
        if role != "field":
            check(
                set(slot)
                <= {
                    "index",
                    "texCoord",
                    *(
                        {"scale"}
                        if role == "normal"
                        else {"strength"}
                        if role == "occlusion"
                        else set()
                    ),
                }
                and number(slot.get("scale", 1), 0, 4)
                and number(slot.get("strength", 1)),
                "texture slot",
            )
        referenced.add(slot["index"])
        idx = item["source"]
        at(images, idx)
        assigned = roles.setdefault(idx, role)
        check(
            assigned == role or {assigned, role} == {"occlusion", "metallicRoughness"},
            "incompatible texture roles",
        )
        if role == "metallicRoughness":
            roles[idx] = role

    for mat in materials:
        pbr = mat["pbrMetallicRoughness"]
        mode = mat.get("alphaMode", "OPAQUE")
        check(
            set(mat)
            <= {
                "pbrMetallicRoughness",
                "normalTexture",
                "occlusionTexture",
                "emissiveTexture",
                "emissiveFactor",
                "alphaMode",
                "alphaCutoff",
                "doubleSided",
            }
            and mode in ("OPAQUE", "MASK", "BLEND")
            and ("alphaCutoff" not in mat or mode == "MASK")
            and number(mat.get("alphaCutoff", 0.5))
            and type(mat.get("doubleSided", False)) is bool,
            "unsupported transparency or material",
        )
        check(
            set(pbr)
            <= {
                "baseColorTexture",
                "metallicRoughnessTexture",
                "metallicFactor",
                "roughnessFactor",
                "baseColorFactor",
            }
            and all(
                number(pbr.get(k, 1)) for k in ("metallicFactor", "roughnessFactor")
            ),
            "PBR material",
        )
        for v, count in (
            (pbr.get("baseColorFactor", [1] * 4), 4),
            (mat.get("emissiveFactor", [0] * 3), 3),
        ):
            check(len(v) == count and all(number(x) for x in v), "material factors")
        if mode == "BLEND":
            check(not extras.get("scale"), "transparent scale is not measurable")
        for group, key, role in (
            (
                pbr,
                "baseColorTexture",
                {"MASK": "mask", "BLEND": "blend"}.get(mode, "base"),
            ),
            (pbr, "metallicRoughnessTexture", "metallicRoughness"),
            (mat, "normalTexture", "normal"),
            (mat, "occlusionTexture", "occlusion"),
            (mat, "emissiveTexture", "emission"),
        ):
            if key in group:
                bind(group[key], role)
    if "fieldTexture" in extras:
        field = extras["fieldTexture"]
        check(
            set(field) == {"index", "channel", "unit", "min", "max"}
            and field["channel"] in ("R", "G", "B")
            and isinstance(field["unit"], str)
            and 0 < len(field["unit"]) <= 24
            and math.isfinite(field["min"])
            and math.isfinite(field["max"])
            and field["min"] < field["max"],
            "field mapping",
        )
        bind(field, "field")
    check(
        len(referenced) == len(textures) and len(roles) == len(images),
        "unused texture references",
    )
    infos = []
    for idx, item in enumerate(images):
        check(
            item.get("mimeType", "image/png") == "image/png"
            and (
                set(item) in ({"uri"}, {"uri", "mimeType"}, {"bufferView", "mimeType"})
            ),
            "PNG reference",
        )
        blob = local(item["uri"], ".png") if "uri" in item else view(item["bufferView"])
        role = roles[idx]
        packed, info = texture(
            blob, role, far and role != "field" and not extras.get("scale", False)
        )
        info["sha256"] = digest(packed)
        infos.append(info)
        images[idx] = {"bufferView": put(packed), "mimeType": "image/png"}
    check(len(used) == len(doc["bufferViews"]), "unused binary view")
    spaces = [it["colorSpace"] for it in infos]
    check(
        extras.get("imageSpaces", spaces) == spaces, "inconsistent image colour spaces"
    )
    extras["imageSpaces"] = spaces
    doc.update(
        asset={"version": "2.0", "generator": GENERATOR},
        buffers=[{"byteLength": len(out)}],
        bufferViews=views,
    )
    result = glb(doc, out)
    check(len(result) <= MAX_BYTES, "GLB budget")
    gpu = sum(i["gpuBytes"] for i in infos)
    blended = [
        i
        for i, p in enumerate(primitives)
        if materials[p["material"]].get("alphaMode") == "BLEND"
    ]
    return result, {
        "tool": GENERATOR,
        "pillow": __version__,
        "files": resources,
        "sha256": digest(result),
        "anchors": anchors,
        "bounds_m": bounds,
        "vertices": total,
        "provenance": meta,
        "unit": "m",
        "up": "+Y",
        "colorSpace": "sRGB",
        "textureMaps": infos,
        "scale": extras.get("scale", False),
        "fieldTexture": extras.get("fieldTexture"),
        "materials": len(materials),
        **(
            {
                "transparent": {
                    "slots": blended,
                    "alpha": "straight-linear",
                    "order": "per-view far to near",
                    "ambiguous": "hide blend",
                }
            }
            if blended
            else {}
        ),
        "drawCalls": len(primitives),
        "estimatedGpuBytes": geometry_bytes + gpu,
        "decodedBytes": gpu,
        "level": "far" if far else "near",
    }
