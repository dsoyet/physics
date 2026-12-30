"""Verify the integrity of the render set. Only an independent agent judges quality."""

import hashlib
import json
import math
import re
import subprocess
from pathlib import Path

from PIL import Image
from quality_scope import DIMENSIONS, FRAMES, OWNER, STEREO, require


def unique(pairs):
    out = {}
    for k, v in pairs:
        require(k not in out, f"duplicate {k}")
        out[k] = v
    return out


def read(path):
    return json.loads(path.read_bytes(), object_pairs_hook=unique)


def write(path, data):
    path.write_text(
        json.dumps(data, ensure_ascii=False, indent=2, allow_nan=False) + "\n", "utf8"
    )


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def finite(x):
    return type(x) in (float, int) and math.isfinite(x)


def sources(revision):
    files = subprocess.check_output(
        [
            "git",
            "ls-tree",
            revision,
            "--",
            "app",
            "view",
            "protocol",
            "model",
            "patches",
            "Cargo.lock",
            "Cargo.toml",
            "tools/build.py",
            "tools/font.py",
        ],
        timeout=20,
    )
    require(files, "unknown revision")
    resources = Path("dist/quality/q04") / revision / "resources"
    if not resources.is_dir():
        resources = Path("dist")
    return {
        "sources": hashlib.sha256(files).hexdigest(),
        "resources": {name: sha(resources / name) for name in ("font.bin", "font.r8")},
    }


def inspect(folder, revision, key, fingerprint):
    manifest = folder / "manifest.json"
    data = read(manifest)
    require(
        data["revision"] == revision and data["id"] == key and data["source"] == "host",
        "stale or foreign render",
    )
    camera = data["camera"]
    require(camera and (data.get("recipe") or data.get("input")), "camera/recipe")
    frames = unique((r["file"], r) for r in data["frames"])
    hashes = {}
    pixels = {}
    require(set(FRAMES) <= frames.keys(), "missing " + str(set(FRAMES) - frames.keys()))
    for name, r in frames.items():
        require(
            re.fullmatch(r"[a-z0-9_-]+-[LR]\.png", name)
            and name == f"{r['stage']}-{r['eye']}.png",
            "stage/eye mismatch",
        )
        require(
            r["id"] == key
            or (r["stage"] in ("card", "return", "home") and r["id"] is None),
            "wrong experiment frame",
        )
        require(
            r["action"] and type(r["tick"]) is int and r["tick"] >= 0, "action/time"
        )
        if r["stage"] not in ("card", "return", "home"):
            require(r["run"] is not None, "missing run")
        require(
            all(c and finite(v) and u for c, v, u in r["readings"]), "invalid reading"
        )
        p = folder / name
        hashes[name] = sha(p)
        with Image.open(p) as image:
            require(
                image.format == "PNG" and list(image.size) == camera["size"],
                "image size",
            )
            rgb = image.convert("RGB")
            require(any(a != b for a, b in rgb.getextrema()), "flat image")
            pixels[name] = hashlib.sha256(rgb.tobytes()).digest()
    for stage in STEREO:
        a, b = (f"{stage}-{eye}.png" for eye in "LR")
        require(pixels[a] != pixels[b], "repeated stereo eye")
        require(
            all(frames[a][i] == frames[b][i] for i in ("tick", "run", "readings")),
            "asynchronous stereo",
        )
    ordered = [frames[f"{s}-L.png"] for s in ("before", "middle", "after")]
    require(
        len({(r["run"], r["tick"], str(r["readings"])) for r in ordered}) == 3,
        "no change in process",
    )
    if len({r["run"] for r in ordered}) == 1:
        require(
            ordered[0]["tick"] <= ordered[1]["tick"] <= ordered[2]["tick"],
            "unordered samples",
        )
    duplicates = {}
    for name, h in pixels.items():
        duplicates.setdefault(h, []).append(name)
    for names in duplicates.values():
        if len(names) > 1:
            require(
                any(frames[n].get("same_reason") for n in names),
                "unexplained repeated frame " + str(names),
            )
    require(frames["readout-L.png"]["readings"], "missing readout")
    return {
        "id": key,
        "task": OWNER[key],
        "revision": revision,
        **fingerprint,
        "source": "host",
        "manifest": sha(manifest),
        "frames": hashes,
    }, frames


def seal(folder, revision, key, fingerprint):
    index, _ = inspect(folder, revision, key, fingerprint)
    path = folder / "index.json"
    if path.exists():
        require(read(path) == index, "sealed evidence changed")
    else:
        write(path, index)
    return sha(path)


def review(path, key, revision, index, names, developers):
    doc = path.read_text("utf8")
    require(key in doc and revision in doc and index in doc, "unbound review")
    require(
        "view_image" in doc and re.search(r"\d{4}-\d\d-\d\d", doc),
        "missing viewing record",
    )
    require(
        set(names) <= set(re.findall(r"[a-z0-9_-]+-[LR]\.png", doc)), "unseen image"
    )
    agents = set(re.findall(r"/root(?:/\w+)?", doc))
    require(
        len(agents) == 1
        and agents.isdisjoint(developers)
        and next(iter(agents))
        in {"/root/review", "/root/review02", "/root/review03", "/root/review04"},
        "unknown or nonindependent reviewer",
    )
    grades = unique(
        (k, v)
        for k, v, what in re.findall(
            r"^\s*\|?\s*([^|\n]+?)\s*\|\s*(低于|相当|优于)\s*\|\s*([^|\n]+)",
            doc,
            re.MULTILINE,
        )
        if what.strip()
    )
    require(grades.keys() == set(DIMENSIONS), "incomplete review")
    return {
        "reviewer": next(iter(agents)),
        "file": path.name,
        "sha256": sha(path),
        "dimensions": grades,
        "passed": "低于" not in grades.values()
        and "退回" not in doc
        and "未审" not in doc,
    }
