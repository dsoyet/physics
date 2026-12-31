"""Reconcile explicit peer observations with the same rendered sample and replay."""

import math
import re
from pathlib import Path

from quality_frames import read, sha
from quality_scope import require


def physical_note(doc, peer):
    """Names in the viewer ledger are not per-frame observations."""
    for key in ("装置与空间", "物理过程", "测量与反例"):
        if peer["dimensions"][key] not in {"相当", "优于"}:
            return None
    fields = {}
    for line in doc.splitlines():
        parts = [s.strip() for s in line.strip("|").split("|")]
        if len(parts) == 3 and parts[0] in peer["dimensions"]:
            fields[parts[0]] = parts[2]
    sequence = fields.get("物理过程", "")
    measure = fields.get("测量与反例", "")
    if "before" not in sequence or "after" not in sequence or "readout" not in measure:
        return None
    return measure.split("readout", 1)[1]


def mentioned(note, readings):
    # A peer must explicitly name or give the unit of a matching value.
    # Decimal rounding here only links text. Source samples are checked exactly.
    for channel, value, unit in readings:
        if channel not in note and (unit == "1" or unit not in note):
            continue
        pattern = r"(?<![.\d])[-−+]?\d+(?:\.\d+)?(?:[eE][-+]?\d+)?"
        for token in re.findall(pattern, note[:170]):
            n = token.replace("−", "-").lower()
            main, _, exp = n.partition("e")
            digits = len(main.partition(".")[2])
            if not digits and unit != "1":
                continue
            shown = float(n)
            if (value == 0) == (shown == 0) and math.isclose(
                shown, round(value, digits - int(exp or 0)), rel_tol=1e-12
            ):
                return [channel, value, unit]
    return None


def contrast_mention(note, original, changed):
    """Match both labeled physical readings, including integer and zero values.

    A time, a sample number or an unlabeled count is not a contrast. Compare
    the formatted numbers for linkage, then replay verifies the unrounded data.
    """
    number = r"([+−-]?[0-9]+(?:[.][0-9]+)?(?:[eE][+−-]?[0-9]+)?)"

    def matches(s, x):
        raw = s.replace("−", "-").lower()
        whole, _, exponent = raw.partition("e")
        n = len(whole.partition(".")[2]) - int(exponent or 0)
        return (float(raw) == 0) == (x == 0) and math.isclose(
            float(raw), round(x, n) if n > 0 else x, rel_tol=1e-12, abs_tol=0.0
        )

    previous = {(k, u): v for k, v, u in original}
    for key, v, unit in changed:
        a = previous.get((key, unit))
        if a is None or a == v:
            continue
        suffix = "" if unit == "1" else r"\s*" + re.escape(unit) + r"(?![A-Za-z0-9/])"
        pattern = (
            re.escape(key)
            + r"\s*A\s*"
            + number
            + r"\s*[/、,，]\s*B\s*"
            + number
            + r"(?![.0-9eE])"
            + suffix
        )
        for match in re.finditer(pattern, note[:230]):
            if matches(match[1], a) and matches(match[2], v):
                return [key, v, unit]
    return None


def pendulum(frames):
    # Independent work-energy check at each sampled instant, then the
    # finite-amplitude reference from the nonlinear period benchmark.
    a, b, c = frames
    require(a["params"] == [1, math.radians(60), 9.81], "pendulum preparation")
    for r in frames:
        d = {k: v for k, v, u in r["readings"]}
        energy = d["角速度"] ** 2 / 2 + 9.81 * (1 - math.cos(d["摆角"]))
        require(abs(energy - 4.905) < 1e-5, "pendulum energy")
    require(
        a["tick"] == 0
        and a["readings"][0][1] > 0
        and b["readings"][0][1] < 0
        and abs(b["tick"] / 240 - 2.152875 / 2) < 1 / 240,
        "turning interval",
    )
    require(
        any(
            k == "周期" and u == "s" and abs(v / 2.152875 - 1) < 0.005
            for k, v, u in c["readings"]
        ),
        "pendulum period",
    )


def replay(root, revision, key, frames, pins):
    if key == "MEC-01":
        pendulum(frames)
        return "60° period and energy"
    manifest = root / key / "manifest.json"
    for folder in ("render-science", "science"):
        path = root / folder / (key + ".json")
        if not path.exists():
            continue
        receipt = read(path)
        if receipt["files"].get(manifest.as_posix()) != sha(manifest):
            continue
        require(
            receipt["revision"] == revision and receipt["id"] == key, "foreign replay"
        )
        host = root / "observations" / key / "host.json"
        require(receipt["files"].get(host.as_posix()) == sha(host), "foreign capture")
        seed = read(host)["capture"]["base"]["seed"]
        replayed = {}
        for case in receipt["detail"]["replay"]["measured"]:
            for run in case["recipes"]:
                require(
                    run["experiment"] == key and run["seed"] == seed, "foreign recipe"
                )
                for s in run["samples"]:
                    replayed[tuple(run["params"]), s["tick"]] = s["readings"]
        for r in frames:
            require(
                replayed[tuple(r["params"]), r["tick"]] == r["readings"],
                "frame readout drift",
            )
        pins[path.relative_to(root).as_posix()] = sha(path)
        return path.relative_to(root).as_posix()
    return None


def verified_capture(frame):
    c = frame.get("measurement")
    return (
        c
        and c["seq"] > 0
        and c["tick"] == frame["tick"]
        and c["readings"] == frame["readings"]
        and not frame.get("preview")
    )


def reconcile(root, revision, key, frames, peer, reviews, pins):
    review_path = Path(reviews) / peer["file"]
    require(sha(review_path) == peer["sha256"], "review changed")
    doc = review_path.read_text("utf8")
    note = physical_note(doc, peer)
    if not note:
        return None
    samples = [frames[s + "-L.png"] for s in ("before", "after", "readout")]
    a, b, c = samples
    require(
        a["tick"] < b["tick"] <= c["tick"]
        and a["run"] == b["run"] == c["run"]
        and a["params"] == b["params"] == c["params"]
        and not any(r.get("preview") for r in samples),
        "no aligned physical sequence",
    )
    if key != "MEC-01" and "measurement" in c:
        require(verified_capture(c), "readout does not match captured sample")
    paired = None
    if a["readings"] == b["readings"]:
        # For a fixed apparatus or an oscillation returning to the same phase,
        # require a distinct measured state mentioned by the independent peer.
        # The alternate reference must be sampled at the *same* instant with
        # only one physical control changed. Never infer motion from clock ticks.
        observed = " ".join(
            line
            for line in doc.splitlines()
            if line.startswith(("| 物理过程", "| 测量与反例", "| 对照与复演"))
        )
        candidate = None
        for stage in ("middle", "reference"):
            frame = frames.get(stage + "-L.png")
            if not (
                frame
                and stage in observed
                and verified_capture(frame)
                and frame["readings"] != c["readings"]
                and verified_capture(c)
            ):
                continue
            if stage == "middle":
                if not (
                    frame["run"] == c["run"]
                    and a["tick"] < frame["tick"] < c["tick"]
                    and frame["params"] == c["params"]
                ):
                    continue
            elif not (
                frame["run"] != c["run"]
                and frame["tick"] == c["tick"]
                and sum(
                    x != y for x, y in zip(frame["params"], c["params"], strict=True)
                )
                == 1
            ):
                continue
            source = {(k, u): v for k, v, u in c["readings"]}
            different = [
                (k, v, u)
                for k, v, u in frame["readings"]
                if (k, u) in source and source[k, u] != v
            ]
            excerpt = observed.split(stage, 1)[1]
            if stage == "reference":
                paired = contrast_mention(note, different, c["readings"])
            if paired or mentioned(excerpt, different):
                candidate = frame
                break
        require(candidate is not None, "no aligned physical change")
        samples.append(candidate)
    value = paired or mentioned(note, c["readings"])
    if not value:
        return None
    basis = replay(root, revision, key, samples, pins)
    if not basis:
        return None
    return {
        "review": peer["file"],
        "source": basis,
        "sample": value,
        "run": c["run"],
        "frames": [r["file"] for r in samples],
        "ticks": [r["tick"] for r in samples],
    }
