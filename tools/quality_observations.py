# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow==13.0.0"]
# ///
"""Collect and reduce host checks, optionally verify existing locked device receipts.

No device command or synthesis of review scores. A passing point identity alone
never satisfies a lab's science counterexample, domain, or visual review.
"""

import argparse
import csv
import json
import math
import os
import re
import subprocess
from pathlib import Path

import audit
import reference
from quality import DIST, INVALID, package, visibility
from quality_frames import read, sha, unique, write
from quality_scope import require
from scope import labs


def observation(value, expected, ref, unit="1", tolerance=0, **extra):
    return {
        "actual": value,
        "expected": expected,
        "reference": ref,
        "source": "host ray",
        "unit": unit,
        "tolerance": tolerance,
        **extra,
    }


def add_file(data, path):
    key = path.resolve().relative_to(Path.cwd().resolve()).as_posix()
    require(key.startswith("dist/"), "nonlocal evidence")
    data["files"][key] = sha(path)
    return key


def archive(data, folder, r):
    key = r["experiment"]
    run = r["run_id"]
    tick = r["tick"]
    stem = f"{key}-{run}-{tick}-{len(r['samples'])}"
    saved = folder / (stem + ".json")
    table = folder / (stem + ".csv")
    require(read(saved) == r, "archive mismatch")
    add_file(data, saved)
    add_file(data, table)
    with table.open(encoding="utf8", newline="") as stream:
        rows = list(csv.DictReader(stream))
    expected = [
        (
            key,
            run,
            f"{run}.{sample['seq']}.{j}",
            sample["tick"],
            channel,
            value,
            unit,
            "prediction"
            if (
                key == "REL-03"
                and channel in {"首达位置", "首达时刻", "接收间隔", "频率比"}
                and next(v for k, v, _ in sample["readings"] if k == "已接收")
                < (1 if channel.startswith("首达") else 2)
            )
            or key == "WAV-05"
            and channel.startswith(("左", "右"))
            and sample["tick"] * r["clock"][0] / r["clock"][1]
            < next(
                v
                for k, v, _ in sample["readings"]
                if k == channel[0] + ("首达" if channel.endswith("首达") else "次达")
            )
            else "simulation",
        )
        for sample in r["samples"]
        for j, (channel, value, unit) in enumerate(sample["readings"])
    ]
    exported = [
        (
            v["experiment"],
            int(v["run_id"]),
            v["sample_id"],
            int(v["tick"]),
            v["channel"],
            float(v["value"]),
            v["unit"],
            v["origin"],
        )
        for v in rows
    ]
    require(exported == expected, "lost sample identity, channel or unit")
    return len(rows)


def gallery(data, row, tour, folder):
    key = row["id"]
    raw = row["capture"]
    obs = data["observations"]
    a, b, r = raw["base"], raw["first"], raw["second"]
    require(a["experiment"] == b["experiment"] == r["experiment"] == key, "mixed lab")
    initial, changed = tour["states"]
    obs["initial"] = observation(
        json.dumps([a["params"], a["tick"]]),
        json.dumps([initial["params"], 0]),
        "tour default recipe",
    )
    require(
        a["seed"] == r["seed"] == b["seed"]
        and b["params"] == r["params"] == changed["params"]
        and a["params"][1:] == r["params"][1:]
        and a["params"][0] != r["params"][0],
        "mixed controls",
    )
    run = b["run_id"]
    require(
        run != a["run_id"] and r["run_id"] == run and b["parent"] == [a["run_id"], 0],
        "untraceable branch",
    )
    require(len(r["samples"]) == 2 and b["samples"] == r["samples"][:1], "lost prefix")
    first, second = r["samples"]
    require(
        first["seq"] == 1
        and second["seq"] == 2
        and first["tick"] == b["tick"] == 1
        and second["tick"] == r["tick"] > 1,
        "sample order",
    )
    require(raw["comparison"] == a and raw["restored"] == r, "reloaded A/B differs")
    count = archive(data, folder, r)
    archive(data, folder, a)
    require(
        raw["readout"] == first["readings"] and "只读" in raw["read_only"],
        "replay changed sample",
    )
    obs.update(
        seek=observation(
            raw["cursor"], first["tick"], "selected first chart marker", "tick"
        ),
        save=observation(
            count, sum(len(s["readings"]) for s in r["samples"]), "CSV row count"
        ),
        reload=observation(raw["restored"]["run_id"], run, "reopened B"),
        export=observation(
            r["samples"][-1]["seq"], 2, "two exported measurements", run=run
        ),
        branch=observation(
            raw["comparison"]["run_id"], r["parent"][0], "unmodified parent"
        ),
    )
    event_names = row["events"]
    require(
        "PanelAction(Sample)" in event_names
        and "PanelAction(Handle(0))" in event_names,
        "missing input",
    )
    if raw["boundary"] == "已达限位，未更改":
        obs["boundary"] = observation(
            raw["limit"],
            raw["minimum"],
            "below minimum via panel command",
            r["units"][0],
        )
    q = raw["question"]
    hidden = "".join(raw["hidden"])
    derivation = "".join(raw["hint"])
    feedback = "".join(raw["feedback"])
    if q in raw["intro"] and key in derivation and q in derivation:
        obs["question"] = observation(
            q, raw["intro"][raw["intro"].index(q)], "question in lab and tutor"
        )
    if (
        "证据不足" in hidden
        and "未选样本" in hidden
        and "#s1." not in hidden
        and "答案已隐藏" in raw.get("locked", "")
    ):
        obs["hidden"] = observation(
            raw["locked"].count("#s"), 0, "locked evidence plus empty selection"
        )
    selected = second if key == "QO-06" else first
    seq, tick = selected["seq"], selected["tick"]
    if (
        "本地引用" in derivation
        and f"#s{seq}." in derivation
        and f"tick {tick}" in derivation
        and any(k in derivation for k, _, _ in selected["readings"])
    ):
        obs["citation"] = observation(
            seq,
            selected["seq"],
            "selected trace shown by local tutor",
            run=run,
            tick=tick,
        )
    if f"A 缺少第 {tick} 步" in feedback:
        obs["misconception"] = observation(
            len(a["samples"]), 0, "absent A sample reported"
        )
    if event_names.index("PanelAction(Mentor(17))") < event_names.index(
        "PanelAction(Skip)"
    ):
        obs["offline"] = observation(
            second["seq"], first["seq"] + 1, "measurement after leaving local tutor"
        )

    point = {
        "id": key,
        "events": [f"Some({name})" for name in event_names],
        "recipe": b,
        "states": [
            initial,
            {"tick": b["tick"], "readings": first["readings"], "params": b["params"]},
        ],
    }
    checks = reference.verify(point)
    data["point_checks"] = checks
    require(checks["passed"], "independent measurement mismatch")
    x = checks["checks"][0]
    obs.update(
        interaction=observation(
            r["params"][0],
            changed["params"][0],
            "held part, tour and replay",
            r["units"][0],
        ),
        control=observation(
            x["actual"],
            x["expected"],
            "tools/reference.py",
            x["unit"],
            x["absolute_limit"],
            channel=x["channel"],
        ),
        invariant=observation(
            r["seed"], a["seed"], "same seed, all other settings unchanged"
        ),
        science=observation(
            x["actual"],
            x["expected"],
            "tools/reference.py",
            x["unit"],
            x["absolute_limit"],
            channel=x["channel"],
            run=run,
            tick=b["tick"],
        ),
    )


def pendulum(data, row, folder):
    raw = row["capture"]
    obs = data["observations"]
    require(raw["before"] == raw["b"], "changed on replay")
    a, b = [json.loads(raw[k]) for k in ("a", "b")]
    means = []
    for r in (a, b):
        require(
            r["experiment"] == "MEC-01" and r["dt_seconds"] == [1, 240] and r["paused"],
            "pendulum identity",
        )
        events = r["samples"]["rows"]
        tick = r["checkpoint"]["tick"]
        name = f"{r['run_id']}-{tick}-{r['checkpoint']['revision']}"
        saved = folder / (name + ".json")
        table = folder / (name + ".csv")
        require(read(saved) == r and len(events) >= 21, "missing gate records")
        add_file(data, saved)
        add_file(data, table)
        with table.open(encoding="utf8", newline="") as stream:
            for i, (v, sample) in enumerate(
                zip(csv.DictReader(stream), events, strict=True)
            ):
                require(
                    sample["negative"] == (i % 2 == 0)
                    and int(v["run_id"]) == r["run_id"] == sample["run_id"]
                    and int(v["tick"]) == sample["tick"]
                    and int(v["sample_id"]) == sample["sample_id"] == i + 1
                    and sample["time_s"] == float(v["time_s"])
                    and v["unit"] == "s",
                    "pendulum CSV",
                )
        means.append((events[20]["time_s"] - events[0]["time_s"]) / 10)
    require(
        a["initial"]["length_m"] == 0.25
        and b["initial"]["length_m"] == 1.0
        and a["initial"]["angle_rad"] == b["initial"]["angle_rad"] == math.radians(5)
        and a["initial"]["gravity_m_s2"] == b["initial"]["gravity_m_s2"] == 9.81,
        "wrong baseline",
    )
    require(
        "半周期" in raw["opposite"] and "方向相反" in "".join(raw["hint"]),
        "half period not rejected",
    )
    obs.update(
        initial=observation(a["initial"]["length_m"], 0.25, "initial length", "m"),
        interaction=observation(
            b["initial"]["length_m"], 1.0, "buckle destination", "m"
        ),
        control=observation(means[1] / means[0], 2.0, "period ratio", "1", 0.01),
        invariant=observation(
            b["initial"]["gravity_m_s2"],
            a["initial"]["gravity_m_s2"],
            "gravity",
            "m/s²",
        ),
        boundary=observation(
            "half" if events[1]["negative"] != events[0]["negative"] else "same",
            "half",
            "explicit direction rejection",
        ),
        science=observation(
            means[1], 2.007022, "nonlinear reference", "s", 0.005 * 2.007022
        ),
        counterexample=observation(
            events[1]["time_s"] - events[0]["time_s"],
            means[1] / 2,
            "opposite gate interval",
            "s",
            0.005,
        ),
        seek=observation(raw["cursor"], events[12]["tick"], "marked crossing", "tick"),
        save=observation(len(events), b["checkpoint"]["count"], "saved events"),
        reload=observation(
            b["run_id"], json.loads(raw["before"])["run_id"], "reloaded ID"
        ),
        export=observation(means[0], 1.003511, "0.25 m reference from CSV", "s", 0.005),
        branch=observation(
            int(a["run_id"] != b["run_id"]), 1, "distinct A and B records"
        ),
    )
    hidden = "".join(raw.get("hidden", []))
    hint = "".join(raw["hint"])
    if "答案已隐藏" in hidden and "#s" not in hidden:
        obs["hidden"] = observation(
            hidden.count("#s"), 0, "hidden gravity withholds readings"
        )
    if (
        "这两次过门之间是一个完整周期吗" in hint
        and "#s1 负向" in hint
        and "#s2 正向" in hint
    ):
        obs.update(
            question=observation(
                hint.count("完整周期吗"), 1, "gate direction question"
            ),
            citation=observation(events[1]["sample_id"], 2, "second crossing"),
            misconception=observation(
                hint.count("含半周期"), 1, "half-period diagnosis"
            ),
            offline=observation(
                raw["cursor"], events[12]["tick"], "reselect after leaving tutor"
            ),
        )


def host(data, path, tour):
    row = read(path)
    key = data["id"]
    require(row["id"] == key and row["revision"] == data["revision"], "stale host")
    add_file(data, path)
    raw = row["capture"]
    obs = data["observations"]
    route = observation(
        row["actual"],
        key,
        "controller hit and stereo occlusion query",
        **{"card": row["card"], "return": row["return"]},
    )
    require(visibility(route, key), "blocked ray")
    obs["route"] = route
    obs["return"] = observation(int(row["back"]), 1, "directory restored")
    obs["switch"] = observation(
        row["next"], labs[(labs.index(key) + 1) % 96], "catalog order"
    )
    obs["pause"] = observation(
        raw["pause"][1], raw["pause"][0], "50 ms of paused host time", "tick"
    )
    require(raw["scale"][0] < raw["scale"][1], "scale did not change")
    obs["scale"] = observation(
        int(raw["scale"][1] > raw["scale"][0]),
        1,
        "magnification leaves exported samples unchanged",
    )
    if key == "MEC-01":
        pendulum(data, row, path.parent / "runs")
    else:
        gallery(data, row, tour, path.parent / "runs")


def supplement(data, path):
    extra = read(path)
    require(
        data["revision"] == extra["revision"]
        and data["id"] == extra["id"]
        and extra["input"]
        and extra["command"]
        and extra["files"],
        "stale science",
    )
    for k, digest in extra["files"].items():
        file = Path(k)
        require(
            file.resolve().is_relative_to(Path("dist").resolve())
            and sha(file) == digest,
            "changed science input",
        )
    require(
        set(extra["observations"])
        <= {"counterexample", "geometry.before", "geometry.after", "sample"},
        "unrecognized science clause",
    )
    add_file(data, path)
    data["files"].update(extra["files"])
    for name, value in extra["observations"].items():
        if data["id"] == "MEC-01" and name == "counterexample":
            data["observations"]["elliptic_integral"] = value
            continue
        require(name not in data["observations"], "duplicate science claim")
        data["observations"][name] = value


def device(root, devices, cases, tour, revision):
    ordinary = package(root / "packages", revision, "")
    from quality import verified_driver

    host_root, driver, apk = verified_driver(root, revision)
    require(ordinary != apk, "same APK")
    seen = set()
    for folder in devices:
        trace = folder / "session.log"
        log = trace.read_text("utf8")
        path = folder / "tour.json"
        receipt = read(path)
        require(
            receipt["apk_revision"] == receipt["host_revision"] == driver
            and receipt["apk_sha256"] == apk
            and receipt["host_sha256"] == sha(host_root / "tour/audit.json")
            and not receipt["mismatches"],
            "version mismatch",
        )
        require(
            (folder / "build.txt").read_text("utf8").split() == [driver, apk],
            "wrong build receipt",
        )
        require(
            "XR first views=2" in log
            and "XR exit" in log
            and all(
                token not in log
                for token in (
                    "TOUR failure",
                    "DEV01_SCRIPT failure",
                    "XR failed",
                    "panicked",
                )
            ),
            "incomplete test session",
        )
        end = re.findall(
            r"XR end nonempty=(\d+) empty=\d+ failed=(\d+) released=(\d+) acquired=(\d+) outstanding=(\d+)",
            log,
        )
        require(
            end
            and all(f == o == "0" and a == b for _, f, a, b, o in end)
            and any(int(n) > 0 for n, *_ in end),
            "incomplete eye submission",
        )
        ids = re.findall(r"TOUR returned (\S+)", log)
        require(
            ids
            and ids == receipt["returns"] == [k for k in labs if k in ids]
            and not seen.intersection(ids),
            "missing or duplicate tour",
        )
        seen.update(ids)
        rows = re.findall(
            r"TOUR projection id=(\S+) run=(\d+) step=(\d+) tick=(\d+) value=(\S+) samples=(\d+) reading=Some\((.+?)\) geometry=(\d+)",
            log,
        )
        chart = re.findall(r"TOUR chart id=(\S+) run=(\d+) tick=(\d+) marks=(\d+)", log)
        tutor = re.findall(r"TOUR tutor id=(\S+) run=(\d+) tick=(\d+) gap=(\w+)", log)
        require(
            [r[0] for r in rows] == [k for k in ids if k != "MEC-01" for _ in range(2)]
            and rows == list(map(tuple, receipt["rows"]))
            and len(rows) == len(receipt["first_readings"])
            and len(tutor) == len(chart) == len(rows) // 2
            and sum(int(n) for n, *_ in end) >= len(rows) + len(ids),
            "incomplete transitions",
        )
        readings = []
        for n, r in enumerate(rows):
            compare = audit.compare_first(r, tour[r[0]]["states"][n % 2])
            require(
                compare["matched"] and compare == receipt["first_readings"][n],
                "headset drift",
            )
            readings.append(compare)
        records = {}
        for j, (a, b) in enumerate(zip(readings[::2], readings[1::2], strict=True)):
            k = b["id"]
            require(
                (a["step"], a["tick"], a["samples"]) == (2, 0, 0)
                and b["step"] == 6
                and b["tick"] > 1
                and b["samples"] == 1
                and a["run"] != b["run"]
                and a["parameter"] != b["parameter"]
                and min(int(rows[2 * j][-1]), int(rows[2 * j + 1][-1])) > 0,
                "invalid device state",
            )
            link = (k, b["run"], str(b["tick"]))
            require(
                tutor[j] == (*link, "true")
                and chart[j][:3] == link
                and int(chart[j][3]) > 0,
                "unlinked display",
            )
            records[k] = (
                b["run"],
                b["tick"],
                b["parameter"],
                b["expected_parameter"],
                b["value"],
                b["expected"],
                b["unit"],
                b["absolute_limit"],
                b["channel"],
            )
        if "MEC-01" in ids:
            focus = read(folder / "focus.json")
            selected = re.search(r"DEV01_SCRIPT stage=2 target=Gate id=(\d+)", log)
            require(
                selected
                and "DEV01_SCRIPT paused" in log
                and "period id=" in log
                and "DEV01_SCRIPT stage=10" in log
                and int(selected[1]) == focus["run"]
                and focus["pause_tick"] == focus["resume_tick"],
                "pendulum events",
            )
            _, idx = read(folder / "runs/recent.json")
            source = folder / "runs" / ("-".join(map(str, idx)) + ".json")
            saved = read(source)
            require(
                saved["run_id"] == focus["run"]
                and saved["experiment"] == "MEC-01"
                and saved["initial"]["angle_rad"] == math.radians(5)
                and saved["initial"]["gravity_m_s2"] == 9.81
                and saved["initial"]["length_m"] == 1,
                "wrong pendulum",
            )
            gates = saved["samples"]["rows"]
            require(
                len(gates) >= 21
                and all(g["negative"] == (n % 2 == 0) for n, g in enumerate(gates)),
                "missing events",
            )
            measured = (gates[20]["time_s"] - gates[0]["time_s"]) / 10
            require(
                measured == focus["period_s"] and abs(measured - 2.007022) < 0.010,
                "period",
            )
            records["MEC-01"] = (
                focus["run"],
                gates[20]["tick"],
                saved["initial"]["length_m"],
                1,
                measured,
                2.007022,
                "s",
                0.010,
                "gate",
            )
            for f in [source, folder / "focus.json", folder / "runs/recent.json"]:
                add_file(cases["MEC-01"], f)
        for k in ids:
            data = cases[k]
            for f in [trace, path, folder / "build.txt"]:
                add_file(data, f)
            run, tick, value, expected, measured, ref, unit, limit, ch = records[k]

            def obs(v, w, why, u="1", tolerance=0, run=run, tick=tick, ch=ch):
                return observation(
                    v,
                    w,
                    why,
                    u,
                    tolerance,
                    source="quest-test",
                    apk_sha256=apk,
                    run=run,
                    tick=tick,
                    event=ch,
                )

            data["observations"].update(
                {
                    "device.load": obs(k, k, "submitted experiment and recording"),
                    "device.stereo": obs(
                        int(re.search(r"XR first views=(\d+)", log)[1]),
                        2,
                        "XR submitted callback",
                        "eyes",
                    ),
                    "device.action": obs(
                        value, expected, "single control vs same-revision host"
                    ),
                    "device.event": obs(
                        tick,
                        tour[k]["states"][1]["tick"]
                        if k != "MEC-01"
                        else gates[20]["tick"],
                        "linked sample",
                        "tick",
                    ),
                    "device.measure": obs(
                        measured,
                        ref,
                        "actual first device reading vs host or nonlinear period",
                        unit,
                        limit,
                    ),
                    "device.return": obs(ids.count(k), 1, "return submissions"),
                    "device.isolation": obs(
                        len(set(ids)),
                        len(ids),
                        "ordered unique returns and fresh step 2 state",
                    ),
                }
            )


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("revision")
    p.add_argument("--device", type=Path, nargs="+")
    p.add_argument(
        "--reuse",
        action="store_true",
        help="Recompute from existing host captures only",
    )
    args = p.parse_args()
    rev = args.revision
    require(re.fullmatch(r"[a-f0-9]{40}", rev), "full SHA required")
    root = DIST / rev
    audit_path = root / "tour/audit.json"
    entries = read(audit_path)
    audit.validate(entries, labs, rev)
    tour = unique((r["id"], r) for r in entries)
    if not args.reuse:
        subprocess.run(
            [
                "git",
                "diff",
                "--quiet",
                rev,
                "--",
                "app",
                "model",
                "protocol",
                "view",
                "Cargo.lock",
                "Cargo.toml",
                "patches",
            ],
            check=True,
        )
        subprocess.run(
            [
                "cargo",
                "test",
                "--locked",
                "-p",
                "app",
                "--lib",
                "observations::capture",
                "--",
                "--ignored",
                "--nocapture",
            ],
            env={**os.environ, "PHYSICS_REVISION": rev},
            check=True,
        )
    cases = {}
    failed = []
    for key in labs:
        path = root / "observations" / key / "host.json"
        data = cases[key] = {
            "id": key,
            "revision": rev,
            "files": {},
            "observations": {},
            "command": "task quality-observations -- " + rev,
            "input": "host controller + separate panel limit check",
        }
        try:
            add_file(data, audit_path)
            host(data, path, tour[key])
            extra = root / "science" / (key + ".json")
            if extra.exists():
                supplement(data, extra)
                # Cross-reference the same physical measurement in the experiment
                # and the owning SCI clause. No task or verdict is a measurement.
                from quality import observed
                from quality_scope import OWNER

                for n in range(1, 7):
                    req = f"SCI-{n:02}"
                    src = root / "checks" / (req + ".json")
                    if not src.is_file():
                        continue
                    receipt = read(src)
                    obs = receipt["observations"].get(OWNER[key])
                    if obs is None:
                        continue
                    actual = (
                        root / "observations" / key / "host.json"
                        if key == "MEC-01"
                        else extra
                    )
                    require(
                        receipt["id"] == req
                        and receipt["revision"] == rev
                        and receipt["files"].get(actual.as_posix()) == sha(actual)
                        and observed(obs),
                        "mismatched science owner",
                    )
                    add_file(data, src)
                    data["observations"][req] = obs
        except (*INVALID, ArithmeticError) as exc:
            print(key, exc)
            data["failure"] = str(exc)
            failed.append(key)
    if args.device:
        device(root, args.device, cases, tour, rev)
    checks = root / "checks"
    checks.mkdir(exist_ok=True)
    for key, data in cases.items():
        path = checks / (key + ".json")
        if path.exists():
            old = read(path)
            require(old["revision"] == rev and old["id"] == key, "old checks")
            for category in ("observations", "files"):
                require(
                    all(data[category].get(k) == v for k, v in old[category].items()),
                    "would replace an existing observation, retain the original and supply all evidence",
                )
        write(path, data)
    print(
        "Host",
        len(labs) - len(failed),
        "Device",
        sum("device.load" in d["observations"] for d in cases.values()),
    )
    return int(bool(failed))


if __name__ == "__main__":
    raise SystemExit(main())
