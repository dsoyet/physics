"""Board commands only. Active view and saved record share the same paused tick.

The geometry tolerance 2e-5 is unchanged from tools/visual.py. Independent
quadrature here sums 64 midpoint subpixels per cell instead of Simpson weights.
Require the projection of each expected probability to agree to that tolerance.
Compare archived records, event prefixes, draw positions and retained labels.
No GPU or display calls, image capture or pixel readback.
"""

import json
import math
import subprocess
from pathlib import Path

ROOT = Path("dist/fork-layers")
EPS = 2e-5
GOLD, MINT, WHITE = 0xFFBD59, 0x47ECD0, 0xE4F2FF


def check(ok, label):
    if not ok:
        raise ValueError(label)


def near(a, b):
    check(math.dist(a, b) < EPS, f"command coordinates differ {a} {b}")


def local(p):
    return tuple((x - base) / 0.88 for x, base in zip(p, (-0.46, 0.08, -0.08)))


def source(lab, tag):
    return json.loads((ROOT / lab / f"{tag}.json").read_bytes())


def lines(board):
    return [(local(a), local(b), c) for a, b, c in board["lines"][9:]]


def values(board):
    row = board["run"]["samples"][-1]
    check(row["tick"] == board["run"]["tick"], "stale sample")
    return {k: v for k, v, _ in row["readings"]}


def particle():
    before, on, off, adapted, restored = [
        source("QM-01", stage)
        for stage in ["off", "on", "off-again", "adapted", "restored"]
    ]
    check(off == before == restored, "control round trip")
    check(
        before["run"]["tick"] == 6144 and on["run"]["params"][3] == 1,
        "theory selection",
    )
    old_run = before["run"]
    proposal = {**on["run"], "params": old_run["params"]}
    check(proposal == old_run and old_run == adapted["run"], "changed history")
    check(
        all(
            on["run"]["params"][j] == x
            for j, x in enumerate(old_run["params"])
            if j != 3
        ),
        "control drift",
    )
    check(
        before["labels"] == adapted["labels"] == on["labels"]
        and len(before["labels"]) == 3,
        "instrument labels",
    )
    for a, b in zip(before["lines"], adapted["lines"], strict=True):
        check(a[:2] == b[:2], "geometry moved")
        if a[2] == MINT:
            check(b[2] == 0xFFFF77, "palette")
    check(
        adapted["detail"] == 28
        and before["detail"] == 0
        and before["speed"] == "常速"
        and "慢放" in adapted["speed"],
        "theme or reduced motion",
    )
    check(source("QM-01", "haptic") == {"on": 1, "off": None}, "haptic request")
    bars = [(p, q) for p, q, c in lines(on) if c == GOLD and abs(p[2] + 0.04) < EPS]
    check(
        len(bars) == 400 and not any(c == GOLD for _, _, c in lines(before)),
        "overlay extent",
    )
    same = lambda b: [s for s in b["lines"] if s[2] == MINT]
    check(
        same(on) == same(before) and on["points"] == before["points"],
        "measured bars or click changed",
    )
    click = values(on)["末次像素"]
    near(local(on["points"][0][0]), ((click - 199.5) * 0.0045, 0.34, 0.22))
    check(old_run["params"] == [0, 0, 200, 0, 40, 150, 600], "optics conditions")

    def intensity(mm):
        u = math.pi * math.sin(math.atan(mm / 2000)) / 0.6
        return (math.sin(40 * u) / (40 * u) * math.cos(150 * u)) ** 2

    weights = [
        sum(intensity((i - 200 + (j + 0.5) / 64) * 0.2) for j in range(64))
        for i in range(400)
    ]
    norm = sum(weights)
    errors = []
    for i, (p, q) in enumerate(bars):
        x = (i - 199.5) * 0.0045
        near(p, (x, -0.46, -0.04))
        expected = (x, -0.46 + 0.7 * weights[i] / norm / 0.025, -0.04)
        near(q, expected)
        errors.append(math.dist(q, expected))
    return {
        "run": old_run["run_id"],
        "tick": old_run["tick"],
        "theory_bins": len(bars),
        "theory_max_error": max(errors),
        "click_index": click,
        "occupied_measured_bins": len(same(on)),
        "unchanged_measurement": True,
        "labels": before["labels"],
        "restored_board": True,
        "detail_mask": [before["detail"], adapted["detail"], restored["detail"]],
        "simulated_feedback": source("QM-01", "haptic"),
    }


def binary():
    hidden, a, b = [source("AST-01", k) for k in ["hidden", "orbit-a", "orbit-b"]]
    check(
        a["run"]["parent"] == [hidden["run"]["run_id"], hidden["run"]["tick"]], "parent"
    )
    check(a["run"]["tick"] == hidden["run"]["tick"], "date")
    v = values(a)
    check(all(v[k] == x for k, x in values(hidden).items()), "spectrum changed")
    check(
        "间距" not in values(hidden) and len(a["lines"]) == len(hidden["lines"]) + 130,
        "reveal extent",
    )
    obs = []
    for board in (a, b):
        row = values(board)
        i, speed, revealed, swap = board["run"]["params"]
        check(revealed == 1 and swap == 0, "orbit selection")
        near((row["谱点"],), (8 * row["日期"],))
        phase = math.tau * row["日期"] / 10
        stars = []
        for tag, ratio, col in [("一", 1, MINT), ("二", -2, GOLD)]:
            velocity = (row["波长" + tag] / 500 - 1) * 299792458
            near((velocity,), (speed * ratio * math.sin(i) * math.cos(phase),))
            near((velocity,), (row["视速" + tag],))
            radius = 0.19 * speed * ratio / 30000
            pos = (
                -0.51 + radius * math.cos(phase),
                radius * math.sin(phase) * math.cos(i),
                -radius * math.sin(phase) * math.sin(i),
            )
            (point,) = [
                local(p)
                for p, r, c in board["points"]
                if c == col and abs(r / 0.88 - 0.027) < EPS
            ]
            near(point, pos)
            near((math.dist(point, (-0.51, 0, 0)),), (abs(radius),))
            stars.append(
                {
                    "velocity_m_s": velocity,
                    "lambda_nm": row["波长" + tag],
                    "board_local": point,
                }
            )
        obs.append({"tick": board["run"]["tick"], "day": row["日期"], "stars": stars})
    check(
        obs[0]["day"] != obs[1]["day"]
        and a["run"]["samples"][0] == b["run"]["samples"][0],
        "missing time dependence",
    )
    return {
        "run": a["run"]["run_id"],
        "parent": a["run"]["parent"],
        "preserved_spectrum": True,
        "additional_segments": 130,
        "observations": obs,
    }


def main():
    original = json.loads(Path("dist/fork-representation/report.json").read_bytes())
    check(
        not original["categories"]["探测与统计"]["minimum"]
        and not original["categories"]["谱线与反演"]["minimum"],
        "original scope",
    )
    pending = [k for k in ["QM-01", "AST-01"] if not (ROOT / k).exists()]
    record = ROOT / "report.json"
    previous = json.loads(record.read_bytes()) if record.exists() else None
    if previous is None:
        check(len(pending) == 2, "partial evidence already exists, preserve the folder")
        revision = subprocess.check_output(
            ["git", "rev-parse", "HEAD"], text=True
        ).strip()
    else:
        check(not pending, "missing recorded evidence")
        revision = previous["source"]
    check(
        not subprocess.check_output(
            [
                "git",
                "diff",
                "--name-only",
                revision,
                "--",
                "app/src",
                "model/src",
                "view/src",
                "protocol/src",
                "Cargo.lock",
            ],
            text=True,
        ).strip(),
        "source differs from captured Board inputs",
    )
    if pending:
        subprocess.run(
            [
                "cargo",
                "run",
                "--locked",
                "-p",
                "app",
                "--example",
                "layers",
                "--",
                *pending,
            ],
            check=True,
            timeout=100,
        )
    result = {
        "scope": "正式合成射线输入和应用保存的模拟记录，仅检查 Board 提交几何。未启动 GPU、未核验像素、双眼或触感。",
        "original_linked": sum(v["minimum"] for v in original["categories"].values()),
        "source": revision,
        "QM-01": particle(),
        "AST-01": binary(),
    }
    if previous is None:
        record.write_text(
            json.dumps(result, ensure_ascii=False, allow_nan=False, indent=2) + "\n",
            "utf8",
        )
    else:
        check(json.loads(json.dumps(result)) == previous, "stale or modified records")
    print(result)


if __name__ == "__main__":
    main()
