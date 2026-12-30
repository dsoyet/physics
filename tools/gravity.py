# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow==13.0.0"]
# ///
"""MEC-01 replay check. Read existing silent frames and anonymous worksheets.

Check the cyan bob within its projected 54 mm sphere. Within the inner 70%
of its radius, require at least half the pixels to have the expected green,
blue and red order, and less than a quarter at the other frame's position.
At the nominal 20 px radius this excludes the thin string, ring and ticks.
Check all ten intervals from the public worksheet without reading solutions.
"""

import json
import math
import re
from hashlib import sha256
from pathlib import Path

from PIL import Image
from visual import project

DIST = Path("dist")


def center(length, angle, ticks):
    # Velocity Verlet at 16x the original solver rate. Input follows silent.rs.
    dt = 1 / (240 * 16)
    theta, omega = math.radians(angle), 0
    for _ in range(ticks * 16):
        omega -= 0.5 * dt * 9.81 / length * math.sin(theta)
        theta += omega * dt
        omega -= 0.5 * dt * 9.81 / length * math.sin(theta)
    pos = (-0.555 + length * math.sin(theta), 0.55 - length * math.cos(theta), 0)
    return {"tick": ticks, "theta_rad": theta, "pos_m": pos, "pixel": project(pos)}


def coverage(image, pixel):
    vals = []
    cx, cy = pixel
    for i in range(-14, 15):
        for j in range(-14, 15):
            if i * i + j * j <= 14**2:
                r, g, b, _ = image.getpixel((cx + i, cy + j))
                vals.append(g > b > r and b - r >= 45)
    return sum(vals) / len(vals)


def check_frames():
    a, b = center(0.25, 5, 0), center(1, 60, 1710)
    results = {}
    for tag, point, other in [("ready", a, b), ("gate", b, a)]:
        path = DIST / "frames" / (tag + ".png")
        with Image.open(path) as image:
            assert image.size == (1664, 1024)
            positive = coverage(image, point["pixel"])
            negative = coverage(image, other["pixel"])
        assert positive >= 0.5 and negative < 0.25, (tag, point, positive, negative)
        results[tag] = dict(
            **point,
            cyan=positive,
            control=negative,
            png=sha256(path.read_bytes()).hexdigest(),
        )
    return results


def check_worksheet(student):
    transfer = (student / "transfer.md").read_text("utf8")
    assert not any(k in transfer for k in ("2.4525", "2.838358", "答案", "提示"))
    training = (student / "training.md").read_text("utf8")
    packet = json.loads((student / "gates.json").read_bytes())
    refs = json.loads((DIST / "science/summary.json").read_bytes())["runs"]
    sections = re.split(r"## R\d+　", training + transfer)[1:]
    assert len(sections) == len(packet["rounds"]) == len(refs) == 7
    for idx, (block, attempt) in enumerate(zip(sections, packet["rounds"])):
        length, angle = map(
            float, re.match(r"摆长 ([0-9.]+) m，释放角 (\d+)°", block).groups()
        )
        gravity = 2.4525 if idx == 6 else 9.81
        (ref,) = [
            r
            for r in refs
            if r["initial"]["length_m"] == length
            and math.isclose(math.degrees(r["initial"]["angle_rad"]), angle)
            and r["initial"]["gravity_m_s2"] == gravity
        ]
        assert not attempt["events"] and attempt["period_s"] is None
        events = re.findall(r"^\|(\d+)\|●\|([0-9.]+)\|", block, re.MULTILINE)[:11]
        assert len(events) == 11
        selected = [int(n) for n, _ in events]
        assert selected == list(range(1, 22, 2))
        mean = (float(events[-1][1]) - float(events[0][1])) / 10
        assert abs(mean / ref["agm_s"] - 1) <= 0.005
        # A deliberately wrong guess, revised after measuring.
        attempt.update(
            first=-1, revisions=[int(mean > 1.004)], events=selected, period_s=mean
        )
    ratio = packet["rounds"][6]["period_s"] / packet["rounds"][1]["period_s"]
    assert abs(ratio / 2 - 1) <= 0.005
    return packet, ratio


def main():
    frames = check_frames()
    answers, ratio = check_worksheet(DIST / "handout-gates/student")
    out = DIST / "gravity"
    out.mkdir(exist_ok=True)
    for name, obj in (
        ("answers", answers),
        ("check", {"frames": frames, "ratio": ratio}),
    ):
        (out / f"{name}.json").write_text(json.dumps(obj, indent=2) + "\n", "utf8")
    print(json.dumps({"frames": frames, "ratio": ratio}))


if __name__ == "__main__":
    main()
