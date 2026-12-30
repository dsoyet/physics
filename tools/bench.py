# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Run from repository root via uv run tools/bench.py [EM-01 ...].
Independent cross-checks of the normal Headless synthetic instrument and its
restored recipes. These do not test user input, rendering, hardware or AI.
The plan, test source hash and derivations are fixed before observations.
"""

import copy
import itertools
import json
import struct
import subprocess
import sys
from hashlib import sha256
from math import dist, exp, fsum, isfinite, log, pi, sqrt, tau
from pathlib import Path
from statistics import mean

OUT = Path("dist/bench")
G = 9.81
KB = 1.380649e-23
C = 299792458
WAKE = Path("model/src/lab/flu/dfg.bin")


def lift(field, j):
    return struct.unpack_from("<f", field, 10 + 3206 * j)[0]


def minima(rows):
    return [j for j in range(1, len(rows) - 1) if rows[j - 1] > rows[j] <= rows[j + 1]]


def plan(selected):
    out = {}

    def run(i, name, p, t=(1200,), **options):
        if not selected or i in selected:
            out.setdefault(i, {})[name] = dict(
                experiment=i, params=p, ticks=list(t), **options
            )

    all_ticks = range(1201)
    # SCI-03 same position grid for both speeds. Coil normal +x, right-hand
    # winding, terminal voltage is EMF times lead sign. No load connected.
    for name, v, s, l in (
        ("forward", 0.1, 1, 1),
        ("fast", 0.2, 1, 1),
        ("south", 0.1, -1, 1),
        ("leads", 0.1, 1, -1),
    ):
        lim = round(120 / v)
        run("EM-01", name, [v, s, l, -0.2, 0.02], range(lim + 1))
    for j, x in enumerate([-0.2, -0.025, 0, 0.025, 0.2]):
        for k in range(65):
            run("EM-01", f"fixed-{j}-{k}", [0, 1, 1, x, k * 0.04 / 64], [0, 1200])
    for v in (1, 2):
        for k in (0, 1):
            run("MEC-02", f"{v}-{k}", [v, 1, k, 0.5], all_ticks)
    for swap in range(2):
        run("MEC-03", str(swap), [pi / 6, swap], [0, 300, 1200])
    for e in range(2):
        for ref in range(2):
            run("MEC-04", f"{e}-{ref}", [e, 1, 0, ref], [599, 600, 601])
    run("MEC-04", "glancing", [0.6, 2, 0.5, 0], [599, 601])
    for q in (0.5, 1):
        run("MEC-05", str(q), [q, 1], range(0, 1201, 5))
    for n in (12, 24):
        run("MEC-06", str(n), [0.5, n, 0], range(0, 1201, 50))
    run("MEC-07", "identical", [0, 2, 1], range(0, 1201, 10))
    for n in (1, 2):
        run("MEC-07", str(n), [pi / 18000, 2, n], range(0, 1201, 5))
        run("MEC-08", str(n), [28, n, 0], [0, 12, 120, 600, 1200])
    run("MEC-07", "gentle", [pi / 18000, 0.1, 1])
    run("MEC-08", "stable", [0.5, 1, 0])
    for mode in range(2):
        for x in (0.2, 0.38, 0.4, 0.42, 0.6):
            run("EM-02", f"{mode}-{x}", [x, mode], [300])
    for path in range(3):
        run("EM-03", str(path), [path, 0.3], [0, 600, 1200])
    for v, s in [(1, 1), (1, -1), (2, 1)]:
        run("EM-04", f"{v}-{s}", [v, s, 1], range(0, 1201, 20))
    for r in (500, 1000):
        run("EM-05", str(r), [r, 0.001], range(0, 1201, 2))
    for f in range(10, 101, 2):
        run("EM-06", str(f), [f, 10, 0.0001, 1 / pi**2], [0])
    run("EM-06", "damped", [50, 20, 0.0001, 1 / pi**2])
    for load in (0, 1):
        run("EM-07", str(load), [1, 1, load], range(401))
    for a, s in [(1, 0), (2, 0), (1, 1)]:
        run("EM-08", f"{a}-{s}", [a, 0.25, 0, s], range(301))
    for seed in (4101, 4102):
        run("THM-01", str(seed), [4, 300], seed=seed)
        run("THM-05", str(seed), [0.01, 0], range(0, 1201, 10), seed=seed)
    for k in (0.5, 0.75):
        run("THM-02", str(k), [k, 300], range(0, 1201, 10))
    for cool in (300, 350):
        run("THM-03", str(cool), [600, cool, 2], all_ticks)
    for bins, n in [(4, 1000), (16, 1000), (16, 2000)]:
        run("THM-04", f"{bins}-{n}", [bins, n], range(0, 1201, 20))
    for m in (1, 2):
        run("THM-06", str(m), [m, 0.01, 0], range(0, 1201, 3))
        run("THM-07", str(m), [10 * m, 400], range(0, 1201, 5))
        run("THM-08", str(m), [0.1 * m, 100, 0.5], all_ticks)
        # DATA-04, one uninterrupted recipe per mass. Restore halfway through
        # the plateau, then continue past it, recording both adjacent ticks.
        sparse = sorted(
            {*range(0, 1201, 12), 250 * m, 500 * m - 1, 500 * m, 500 * m + 1}
        )
        run(
            "THM-08",
            "resume-" + str(m),
            [0.1 * m, 100, 0.5],
            sparse,
            resume_tick=250 * m,
        )
    for shape in range(3):
        for z in (0.2, 0.5):
            run("FLU-01", f"{shape}-{z}", [z, 1000, shape])
    run("FLU-01", "salt", [0.5, 1200, 1])
    for offset in (0, 0.5, 0.8):
        run("FLU-02", str(offset), [0.5, offset])
    run("FLU-02", "neutral", [1, 0])
    for tag, a, x, z in [
        ("inlet", 0.5, 0, -1),
        ("throat", 0.5, 0, 0),
        ("loss", 0.5, 0.1, 0),
    ]:
        run("FLU-03", tag, [a, 1, x, z])
    for k in (1, 2):
        run("FLU-04", str(k), [k * 0.001, 0.01])
        run("FLU-05", str(k), [0.01 / k, 0.1, 0.1, 0.5])
        run("FLU-06", str(k), [k * 0.0001, 0.1, 0.2, 0.7], range(0, 1201, 30))
    for w in (2, 4):
        for j in range(11):
            run("FLU-07", f"{w}-{j}", [w, j * 0.025, 0])
    if not selected or "FLU-08" in selected:
        field = WAKE.read_bytes()
        run("FLU-08", "lift", [0.5, 0.2, 0], [round(j * 12 / 5) for j in range(501)])
        # Use every valley with a full preceding 0.5 s of stored fields.
        valley = [
            round(k * 12 / 5)
            for k in minima([lift(field, j) for j in range(501)])
            if k >= 50
        ]
        for mode in (1, 2, 3):
            run("FLU-08", str(mode), [0.5, 0.2, mode], valley, snapshot=True)
    return out


class Series(list):
    def __init__(self, request, entry):
        super().__init__()
        self.points = dict(entry["points"])
        self.notes = dict(entry["notes"])
        self.units = {}
        self.runs = []
        if "resume_tick" in request:
            (saved,) = entry["checkpoints"]
            (completed,) = entry["recipes"]
            t = request["resume_tick"]
            if (
                saved["tick"] != t
                or saved["run_id"] != completed["run_id"]
                or saved["samples"]
                != [r for r in completed["samples"] if r["tick"] <= t]
            ):
                raise ValueError("checkpoint continuity")
        for recipe in entry["recipes"]:
            self.runs.append(recipe["run_id"])
            if (
                recipe["params"] != request["params"]
                or recipe["experiment"] != request["experiment"]
                or recipe["seed"] != request.get("seed", 4101)
                or recipe["source"] != "Headless"
                or recipe["model"] != request["experiment"] + "@1"
                or recipe["schema"] != 2
                or recipe["rng"] != "splitmix64@1"
            ):
                raise ValueError("recipe inputs differ")
            seconds, count, unit = recipe["clock"]
            if count != 1200 or unit != "s":
                raise ValueError("clock mismatch")
            for j, row in enumerate(recipe["samples"]):
                tick = row["tick"]
                if row["seq"] != j + 1 or tick != request["ticks"][len(self)]:
                    raise ValueError("sample order")
                obs = {"tick": tick, "t": seconds * tick / count}
                for name, v, u in row["readings"]:
                    if (
                        name in obs
                        or not isfinite(v)
                        or not u
                        or self.units.setdefault(name, u) != u
                    ):
                        raise ValueError("invalid measurement")
                    obs[name] = v
                self.append(obs)
        if len(self) != len(request["ticks"]):
            raise ValueError("missing samples")


def integrate(rows, x, y):
    return fsum(
        (a[y] + b[y]) * 0.5 * (b[x] - a[x]) for a, b in itertools.pairwise(rows)
    )


class Checks:
    def __init__(self):
        self.rows = []
        self.details = {}

    def near(self, label, v, ref, tol, unit="1"):
        err = abs(v - ref)
        self.rows.append(
            {
                "test": label,
                "value": v,
                "expected": ref,
                "error": err,
                "tolerance": tol,
                "unit": unit,
                "ok": err < tol if tol else err == 0,
            }
        )

    def truth(self, label, condition):
        self.near(label, int(condition), 1, 0)


def coil(s, c):
    y = s["forward"]
    if y.units != {
        "位置": "m",
        "毫伏表": "mV",
        "单匝磁通": "Wb",
        "面元积分": "Wb",
        "法向磁场": "T",
        "开路电压": "V",
    }:
        raise ValueError("coil units")
    c.details["convention"] = (
        "N=100, open circuit, +x normal, right-hand winding, leads sign in params[2]"
    )
    c.near("centre flux", y[600]["单匝磁通"], 1e-4, 1e-10, "Wb")
    c.near("centre voltage", y[600]["毫伏表"], 0, 0.05, "mV")
    for i, ref in [(525, -17.173), (675, 17.173)]:
        c.near(f"voltage t={y[i]['t']}", y[i]["毫伏表"], ref, 0.01 * abs(ref), "mV")
    integrals = {}
    for name, sign, pol, v in [
        ("forward", 1, 1, 0.1),
        ("south", -1, -1, 0.1),
        ("leads", -1, 1, 0.1),
        ("fast", 1, 1, 0.2),
    ]:
        a = s[name]

        def phi(row, pol=pol):
            return pol * 1e-4 / (1 + (row["位置"] / 0.05) ** 2) ** 1.5

        c.near(
            name + " position",
            max(abs(row["位置"] + 0.2 - row["t"] * v) for row in a),
            0,
            1e-12,
            "m",
        )
        c.near(
            name + " flux",
            max(abs(row["单匝磁通"] - phi(row)) for row in a),
            0,
            1e-12,
            "Wb",
        )
        c.near(
            name + " area reading",
            max(abs(row["面元积分"] - phi(row)) for row in a),
            0,
            1e-6,
            "Wb",
        )
        c.near(
            name + " polarity and speed",
            max(
                abs(
                    row["开路电压"] - sign * v / 0.1 * y[round(j * v / 0.1)]["开路电压"]
                )
                for j, row in enumerate(a)
            ),
            0,
            1e-10,
            "V",
        )
        m = len(a) // 2
        for segment, part in [("entry", a[: m + 1]), ("exit", a[m:])]:
            exact = -100 * sign * pol * (phi(part[-1]) - phi(part[0]))
            area = [integrate(part[::step], "t", "开路电压") for step in (2, 1)]
            integrals[name, segment] = area[-1]
            for step, value in zip((2, 1), area):
                c.near(f"{name} {segment} dt={step}/300", value, exact, 0.0001, "V s")
            c.truth(
                f"{name} {segment} refinement",
                abs(area[1] - exact) < abs(area[0] - exact),
            )
    for segment in ("entry", "exit"):
        c.near(
            "speed invariance " + segment,
            integrals["fast", segment] / integrals["forward", segment],
            1,
            0.01,
        )
    c.near(
        "peak gain",
        max(r["开路电压"] for r in s["fast"]) / max(r["开路电压"] for r in y),
        2,
        0.02,
    )
    # Reconstruct signed area from the *normal field probe* only. Composite
    # trapezoids on 32 and 64 radial intervals, independent of in-app midpoints.
    for j, x in enumerate([-0.2, -0.025, 0, 0.025, 0.2]):
        fixed = [s[f"fixed-{j}-{k}"] for k in range(65)]
        c.near(
            f"stationary x={x}",
            max(abs(row["毫伏表"]) for z in fixed for row in z),
            0,
            0.05,
            "mV",
        )
        ref = 1e-4 / (1 + (x / 0.05) ** 2) ** 1.5
        radii = [
            {"r": 0.04 * k / 64, "density": tau * 0.04 * k / 64 * z[0]["法向磁场"]}
            for k, z in enumerate(fixed)
        ]
        estimates = [integrate(radii[::stride], "r", "density") for stride in (2, 1)]
        for n, val in zip((32, 64), estimates):
            c.near(f"probe integral x={x} n={n}", val, ref, 1e-6, "Wb")
        c.truth(
            f"radial refinement x={x}",
            abs(estimates[1] - ref) < abs(estimates[0] - ref),
        )
    c.details["gap"] = "No manual trajectory, haptic settings or AI checked."


def flight(s, c):
    for k in (0, 1):
        for v in (1, 2):
            rows = s[f"{v}-{k}"]
            start = rows[0]
            c.near(f"{v}-{k} initial vx", start["水平速度"], v, 0, "m/s")
            c.near(f"{v}-{k} initial vy", start["竖直速度"], 0, 0, "m/s")
            idx = next(j for j, row in enumerate(rows) if "落地时刻" in row)
            u, w = rows[idx - 1 : idx + 1]
            c.truth("event bracket", u["t"] < w["落地时刻"] <= w["t"])
            # For drag, y=1-g(t+exp(-t)-1). Newton iterations on altitude.
            t = sqrt(2 / G)
            if k:
                for _ in range(8):
                    t += (1 - G * (t + exp(-t) - 1)) / (G * (1 - exp(-t)))
            c.near(f"{v}-{k} event", w["落地时刻"], t, 1 / 1200, "s")
            c.near(
                f"{v}-{k} range",
                w["水平位移"],
                v * (1 - exp(-t) if k else t),
                0.01 * v * t,
                "m",
            )
            if not k:
                half = rows[idx // 2]
                forecast = half["水平位移"] / half["t"] * sqrt(2 * start["高度"] / G)
                c.near(
                    "first-half forecast",
                    forecast,
                    w["水平位移"],
                    0.01 * w["水平位移"],
                    "m",
                )
        low, high = s[f"1-{k}"][-1], s[f"2-{k}"][-1]
        c.near(
            "landing difference", high["落地时刻"] - low["落地时刻"], 0, 1 / 1200, "s"
        )
        c.near("range ratio", high["水平位移"] / low["水平位移"], 2, 0.02)
    c.truth(
        "drag changes time and range",
        s["1-1"][-1]["落地时刻"] > s["1-0"][-1]["落地时刻"]
        and s["1-1"][-1]["水平位移"] < s["1-0"][-1]["水平位移"],
    )
    c.details["gap"] = (
        "Free-fall shadow checked in visual.py. Slow playback was not operated."
    )


def check(code, s, c):
    a = c.near
    ok = c.truth
    match code:
        case "MEC-02":
            flight(s, c)
        case "MEC-03":
            x, y = s["0"][-1], s["1"][-1]
            ok("arrival", x["甲到达"] < x["乙到达"] < x["丙到达"])
            a("solid sphere", x["甲速度"] ** 2 / (10 * G / 7), 1, 0.01)
            for tag, reverse, beta in zip("甲乙丙", "丙乙甲", (0.4, 0.5, 1)):
                a(tag + " inertia", 2 * G / x[tag + "速度"] ** 2 - 1, beta, 0.001)
                a(tag + " energy", x[tag + "平动"] + x[tag + "转动"], G, 0.001, "J")
                a(tag + " swap", x[tag + "速度"], y[reverse + "速度"], 1e-9, "m/s")
        case "MEC-04":
            for name, rows in s.items():
                before, after = rows[0], rows[-1]
                for k in ("横动量", "纵动量"):
                    a(name + k, before[k], after[k], 1e-10, "kg m/s")
                if name == "glancing":
                    a(
                        "reduced mass loss",
                        before["总动能"] - after["总动能"],
                        0.5 * 2 / 3 * (1 - 0.6**2) * 0.75,
                        1e-10,
                        "J",
                    )
                else:
                    e, cm = map(int, name.split("-"))
                    a(name + " A", after["甲横速"], 0.5 * (1 - e - cm), 0.005, "m/s")
                    a(name + " B", after["乙横速"], 0.5 * (1 + e - cm), 0.005, "m/s")
        case "MEC-05":
            for k, x in s.items():
                v = x[0]
                for name in ("角速度", "转动能"):
                    a(k + name, x[-1][name] / v[name], 1 / float(k), 0.001)
                a(
                    k + " angular momentum",
                    max(abs(r["惯量"] * r["角速度"] / v["角动量"] - 1) for r in x),
                    0,
                    0.005,
                )
                a(
                    k + " work ledger",
                    max(
                        abs(r["执行功"] - r["径向能"] - r["转动能"] + v["转动能"])
                        for r in x
                    ),
                    0,
                    1e-10,
                    "J",
                )
                ok(
                    k + " transient radial motion",
                    (max(r["径向能"] for r in x) > 0) == (k != "1"),
                )
        case "MEC-06":
            errors = []
            for k, x in s.items():
                h = pi * sqrt(0.75) / 24
                areas = [r["最近扫面"] for r in x[1:]]
                errors.append(max(abs(z / h - 1) for z in areas))
                a(k + " area", errors[-1], 0, 0.01)
                a(
                    k + " uniformity",
                    max(abs(z / mean(areas) - 1) for z in areas),
                    0,
                    0.01,
                )
                a(k + " speed ratio", x[0]["速率"] / x[12]["速率"], 3, 0.03)
            ok("refined", errors[1] < errors[0])
        case "MEC-07":
            a("identical", max(z["端点距离"] for z in s["identical"]), 0, 0, "m")
            ok("low energy no event", "首次分离" not in s["gentle"][-1])
            for k in ("1", "2"):
                rows = s[k]
                j = next((i for i, r in enumerate(rows) if r["端点距离"] > 0.1), None)
                ok(
                    k + " first event",
                    j is not None
                    and rows[j - 1]["t"] < rows[j]["首次分离"] <= rows[j]["t"],
                )
            a(
                "short-time convergence",
                s["1"][24]["端点距离"],
                s["2"][24]["端点距离"],
                0.00001,
                "m",
            )
            c.details["separation_seconds"] = [
                s[k][-1].get("首次分离") for k in ("1", "2")
            ]
            c.details["gap"] = (
                "Crossing bracket sampled every 1/12 s. No long-time trajectory equivalence assumed."
            )
        case "MEC-08":
            a("rho=0.5 stable", s["stable"][0]["状态范数"], 0, 0.001)
            c.details["residence"] = [s[k][-1]["正翼占比"] for k in ("1", "2")]
            for k in ("1", "2"):
                row = s[k][-1]
                ok(
                    k + " both wings and positive interval",
                    0 < row["正翼占比"] < 1 and row["正穿间隔"] > 0,
                )
            a("short time norm", s["1"][1]["状态范数"], s["2"][1]["状态范数"], 0.001)
            c.details["gap"] = (
                "Residence sensitivity only, no statistical equivalence inferred."
            )
        case "EM-01":
            coil(s, c)
        case "EM-02":
            for k, r in s.items():
                x = float(k.split("-")[1])
                if x == 0.4:
                    ok(k + " singular", "总通量" not in r[0] and "奇" in r.notes[300])
                else:
                    a(
                        k + " enclosed",
                        r[0]["总通量"] * 8.8541878128e-3,
                        int(x > 0.4),
                        0.001,
                        "nC",
                    )
            c.details["gap"] = (
                "Near-surface samples exercise refined mesh. No user-visible option to refine identical geometry."
            )
        case "EM-03":
            for k, r in s.items():
                a(
                    k + " endpoint",
                    r[-1]["场功"],
                    r[0]["电势"] - r[-1]["电势"],
                    0.001,
                    "nJ",
                )
            a("equipotential", s["2"][-1]["场功"], 0, 0.001, "nJ")
            a("different paths", s["0"][-1]["场功"], s["1"][-1]["场功"], 0.001, "nJ")
        case "EM-04":
            for k, r in s.items():
                x = r[0]
                a(k + " charge", int(k[0]) / x["回旋半径"], 6, 1e-10, "C/kg")
                a(
                    k + " kinetic drift",
                    max(abs(y["动能"] - x["动能"]) for y in r),
                    0,
                    1e-9,
                    "J",
                )
                a(k + " time", x["周期"], tau / 6, 1e-10, "s")
            a(
                "sign reversal",
                s["1-1"][0]["角速度"],
                -s["1--1"][0]["角速度"],
                1e-10,
                "rad/s",
            )
            c.details["gap"] = (
                "Analytical helix, no numerical step drift to extrapolate."
            )
        case "EM-05":
            for k, r in s.items():
                t = float(k) * 0.001
                a(k + " RC", r[round(t * 100)]["板压"] / 5, 1 - exp(-1), 0.001)
                a(
                    k + " displacement current",
                    max(abs(x["导线电流"] - x["位移电流"]) for x in r),
                    0,
                    1e-10,
                    "A",
                )
                a(
                    k + " charge ratio",
                    integrate(r, "t", "导线电流") / (0.001 * r[-1]["板压"]),
                    1,
                    0.001,
                )
        case "EM-06":
            peak = max(
                (int(k) for k in s if k != "damped"),
                key=lambda f: s[str(f)][0]["有效电流"],
            )
            a("frequency", peak, 50, 0, "Hz")
            z = s[str(peak)][0]
            a("LC cancellation", z["电感电压"] - z["电容电压"], 0, 1e-8, "V")
            a("twice R", s["damped"][0]["有效电流"] / z["有效电流"], 0.5, 0.001)
        case "EM-07":
            r = s["0"]
            work = -tau * integrate(r, "t", "反扭矩")
            heat = integrate(r, "t", "焦耳热功率")
            a("power balance", work, heat, 1e-9, "J")
            a("integral", heat, 0.5 * tau**2, 1e-9, "J")
            a("open torque", max(abs(y["反扭矩"]) for y in s["1"]), 0, 0, "N m")
            a("open emf", s["1"][100]["电动势"], tau, 1e-9, "V")
        case "EM-08":
            r = s["1-0"][0]
            a("time of flight", 0.25 / r["峰时差"], C, 0.01, "m/s")
            a("field ratio", r["电场幅值"] / r["磁场幅值"], C, 0.01, "m/s")
            a("double amplitude", s["2-0"][0]["平均能流"] / r["平均能流"], 4, 1e-10)
            ok(
                "standing wave",
                "峰时差" not in s["1-1"][0] and "磁场幅值" not in s["1-1"][0],
            )
            for k, x in s.items():
                a(
                    k + " cycle average",
                    integrate(x, "t", "瞬时能流") * C,
                    x[0]["平均能流"],
                    1e-10,
                    "W/m^2",
                )
        case "THM-01":
            for k, x in s.items():
                v = x[-1]
                a(k + " sample count", v["各箱样本"], 100000, 0)
                a(k + " speed", v["乙方均根速"] / v["甲方均根速"], 0.5, 0.01)
                a(k + " energy", v["乙平均动能"] / v["甲平均动能"], 1, 0.02)
                for j, m in [("甲", 1), ("乙", 4)]:
                    speeds = fsum(v[j + q + "均方"] for q in "横纵深")
                    a(
                        k + j + " temperature",
                        speeds * m * 6.64e-27 / (3 * KB),
                        300,
                        6,
                        "K",
                    )
            c.details["gap"] = (
                "Fixed seeds 4101,4102. Aggregate directional moments only, no per-particle archive."
            )
        case "THM-02":
            for k, x in s.items():
                v = x[-1]
                a(k + " isothermal", v["等温压比"] * float(k), 1, 0.01)
                a(k + " adiabatic", v["绝热压比"] * float(k) ** (5 / 3), 1, 0.01)
                a(
                    k + " first law",
                    v["绝热输入功"],
                    1.5 * 8.314462618 * (v["绝热温度"] - 300),
                    1e-8,
                    "J",
                )
        case "THM-03":
            for k, x in s.items():
                w = integrate(x, "体积", "压强")
                hot, cold = x[-1]["吸热"], x[-1]["放热"]
                a(k + " closure volume", x[-1]["体积"], x[0]["体积"], 1e-12, "m^3")
                a(k + " thermal balance", (w - hot + cold) / hot, 0, 0.005)
                a(k + " efficiency", w / hot, 1 - float(k) / 600, 0.005)
        case "THM-04":
            for k, x in s.items():
                n = int(k.split("-")[1])
                a(
                    k + " energy drift",
                    max(abs(z["内能"] / x[0]["内能"] - 1) for z in x),
                    0,
                    0.01,
                )
                a(
                    k + " equilibrium",
                    x[-1]["平衡熵差预测"] / (n * KB * log(2)),
                    1,
                    0.01,
                )
                ok(
                    k + " non-monotone",
                    any(r["分箱熵"] > z["分箱熵"] for r, z in itertools.pairwise(x)),
                )
                ok(k + " conservation", all(r["左侧数"] + r["右侧数"] == n for r in x))
        case "THM-05":
            for k, x in s.items():
                v = x[-1]
                a(k + " independent paths", v["独立轨迹"], 10000, 0)
                for h, n in [("总", 6), ("横", 2), ("纵", 2), ("深", 2)]:
                    a(
                        k + h + " MSD",
                        v[h + "均方位移"] / (n * 0.01 * v["时刻"]),
                        1,
                        0.05,
                    )
                a(
                    k + " prediction",
                    v["总均方位移"] / (2 * x[60]["总均方位移"]),
                    1,
                    0.05,
                )
            c.details["gap"] = (
                "Axis moments rather than all individual walk increments are available."
            )
        case "THM-06":
            times = []
            for k, x in s.items():
                ratio = log(x[0]["振幅"] / x[-1]["振幅"])
                times.append(x[-1]["t"] / ratio)
                a(k + " mean", max(abs(r["平均温度"] - 300) for r in x), 0, 0.03, "K")
            a("decay time ratio", times[1] / times[0], 0.25, 0.005)
        case "THM-07":
            times = []
            for k, x in s.items():
                a(k + " equilibrium", x[-1]["热端温度"], 350, 0.1, "K")
                a(
                    k + " insulation",
                    max(abs(r["热端温度"] + r["冷端温度"] - 700) for r in x),
                    0,
                    0.001,
                    "K",
                )
                times.append(
                    x[10]["t"] / log(100 / (x[10]["热端温度"] - x[10]["冷端温度"]))
                )
            a("double conductance", times[1] / times[0], 0.5, 0.005)
        case "THM-08":
            for k in ("1", "2"):
                x = s[k]
                restored = s["resume-" + k]
                ok(
                    k + " single archive continuation",
                    len(restored.runs) == 1
                    and restored[-1]["t"] == 720
                    and all(x[r["tick"]] == r for r in restored),
                )
                m = 0.1 * int(k)
                i = next(j for j, r in enumerate(x) if r["温度"] > 273.15)
                t = x[i - 1]["t"]
                a(k + " plateau", t, m * 300000 / 100, 1, "s")
                a(k + " inferred latent", 100 * t / m, 300000, 1000, "J/kg")
                a(
                    k + " first law",
                    max(abs(r["潜热"] + r["升温热量"] - 100 * r["t"]) for r in x),
                    0,
                    1e-8,
                    "J",
                )
                ok(k + " phase", x[i - 1]["液相分数"] == 1 and x[i - 2]["液相分数"] < 1)
            c.details["gap"] = (
                "1201 physical clock samples per mass, accelerated display and human perception not tested."
            )
        case _:
            fluid(code, s, c)


def fluid(code, s, c):
    a = c.near
    ok = c.truth
    match code:
        case "FLU-01":
            for j in range(3):
                low = s[f"{j}-0.5"][0]["表压"]
                high = s[f"{j}-0.2"][0]["表压"]
                a(str(j) + " gauge", low, 4905, 5, "Pa")
                a(str(j) + " density", (low - high) / (0.3 * G), 1000, 1, "kg/m^3")
            a("changed liquid", s["salt"][0]["表压"], 5886, 5, "Pa")
        case "FLU-02":
            a("volume fraction", s["0"][0]["排量"] / 0.1, 0.5, 0.01)
            a("submerged", s["0.5"][0]["浮力"] / s["0.8"][0]["浮力"], 1, 0.01)
            a(
                "neutral",
                s["neutral"][0]["浮力"] - s["neutral"][0]["重力"],
                0,
                1e-9,
                "N",
            )
        case "FLU-03":
            u, v, w = [s[k][0] for k in ("inlet", "throat", "loss")]
            a("continuity", v["流速"] / u["流速"], 2, 0.02)
            a("static pressure", v["静压降"] - u["静压降"], 1500, 15, "Pa")
            a("loss", w["静压降"] - v["静压降"], w["总压损失"], 1e-8, "Pa")
            ok("nonideal", w["总压损失"] > 0)
        case "FLU-04":
            x, y = s["1"][0], s["2"][0]
            ok("laminar", max(x["雷诺数"], y["雷诺数"]) < 2000)
            a("throughput", y["流量"] / x["流量"], 16, 0.16)
            a("profile", y["中心速度"] / y["平均速度"], 2, 0.02)
            a(
                "inferred viscosity",
                pi * 0.001**4 * 1000 / (8 * x["流量"]),
                0.01,
                0.0001,
                "Pa s",
            )
        case "FLU-05":
            x, y = s["1"][0], s["2"][0]
            a("mid-plane", x["切向速度"], 0.05, 0.0005, "m/s")
            a("stress", x["剪应力"], 1, 0.01, "Pa")
            a("half gap", y["剪应力"] / x["剪应力"], 2, 0.02)
        case "FLU-06":
            velocities = []
            for k, x in s.items():
                v = (x[-1]["下落距离"] - x[-5]["下落距离"]) / (x[-1]["t"] - x[-5]["t"])
                a(k + " terminal ratio", v / x[-1]["球速"], 1, 0.01)
                velocities.append(v)
                ok(k + " Reynolds", v * 2 * 0.0001 * int(k) * 1000 / 0.1 < 0.01)
            a("terminal speed ratio", velocities[1] / velocities[0], 4, 0.04)
        case "FLU-07":
            for w in (2, 4):
                hh = [s[f"{w}-{j}"][0]["相对高度"] for j in range(11)]
                rr = [(0.025 * j) ** 2 for j in range(11)]
                slope = fsum(x * y for x, y in zip(rr, hh)) / fsum(x * x for x in rr)
                a(str(w) + " fitted gravity", w * w / (2 * slope), G, 0.01, "m/s^2")
                a(
                    str(w) + " parabola",
                    max(abs(y - w * w * x / (2 * G)) for x, y in zip(rr, hh)),
                    0,
                    0.01 * max(hh),
                    "m",
                )
        case "FLU-08":
            wake(s, c)
        case _:
            raise ValueError("missing benchmark")


def wake(s, c):
    field = WAKE.read_bytes()
    if field[:8] != b"DFG2D2v1" or len(field) != 8 + 501 * 3206:
        raise ValueError("wake shape")

    def flow(i, x, y):
        return [
            v / 40
            for v in struct.unpack_from("bb", field, 14 + i * 3206 + 2 * (80 * y + x))
        ]

    def advance(i, pos):
        x, y = pos
        a, b = int(x), int(y)
        if not 0 <= x < 79 or not 0 <= y < 19:
            return pos
        u, v = x - a, y - b
        weights = [(1 - u) * (1 - v), u * (1 - v), (1 - u) * v, u * v]
        corners = [flow(i, a + dx, b + dy) for dy in (0, 1) for dx in (0, 1)]
        return tuple(
            q + 0.5 * fsum(h * z for h, z in zip(weights, component))
            for q, component in zip(pos, zip(*corners))
        )

    rows = s["lift"]
    cl = [v["升力系数"] for v in rows]
    valleys = minima(cl)
    c.details["valleys"] = [
        {"frame": i, "s": rows[i]["模拟时刻"], "lift": cl[i], "spin": rows[i]["涡量"]}
        for i in valleys
    ]
    c.truth("full interval", len(valleys) >= 14 and len(rows) == 501)
    c.truth(
        "valley spacing", all(32 <= j - i <= 34 for i, j in itertools.pairwise(valleys))
    )
    c.near(
        "lift acquisition", max(abs(z - lift(field, i)) for i, z in enumerate(cl)), 0, 0
    )
    error = []
    for i, row in enumerate(rows):
        x = round((row["网格横轴"] - 0.2525) / 0.02)
        y = round((row["网格纵轴"] - 0.0125) / 0.02)
        spin = (
            flow(i, x + 1, y)[1]
            - flow(i, x - 1, y)[1]
            - flow(i, x, y + 1)[0]
            + flow(i, x, y - 1)[0]
        ) / 0.04
        error.append(abs(spin - row["涡量"]))
    c.near("vorticity acquisition", max(error), 0, 1e-9, "1/s")
    c.near(
        "phase agreement",
        max(
            abs(rows[j]["涡量"] - rows[i]["涡量"])
            for i, j in itertools.pairwise(valleys)
        ),
        0,
        10,
        "1/s",
    )
    for tag in ("1", "2", "3"):
        errors = []
        for sample in s[tag]:
            tick = sample["tick"]
            frame = round(tick * 5 / 12)
            if frame not in valleys:
                raise ValueError("phase selection")
            samples = s[tag].points[tick][1:]
            predicted = []
            for y in (6, 13):
                start = frame - 50
                for born in range(start, frame + 1) if tag == "3" else (start,):
                    pos = 1, y
                    for i in [frame] * 90 if tag == "1" else range(born, frame):
                        pos = advance(i, pos)
                    predicted.append((-0.7 + 0.02 * pos[0], -0.24 + 0.038 * pos[1], 0))
            if len(predicted) != len(samples):
                raise ValueError("missing dye point")
            errors.extend(dist(pt, bead[0]) for pt, bead in zip(predicted, samples))
        c.near(tag + " dye endpoints", max(errors), 0, 1e-9, "display units")
    c.details["gap"] = (
        "Validates the stored 2D DFG Re=100 sampled field and transport. Does not rerun the lattice solver, establish mesh convergence, or verify hardware rendering."
    )


def packet_ids(requests, actual):
    if len(actual) != len(requests):
        raise ValueError("missing case")
    run_ids = [r["run_id"] for entry in actual for r in entry["recipes"]]
    if len(set(run_ids)) != len(run_ids):
        raise ValueError("duplicate run")


def negative_cases(requests, actual):
    """Only corrupt deep copies. The archive in dist remains untouched."""
    stale = copy.deepcopy(actual[0])
    stale["recipes"][0]["model"] = "obsolete"
    bad = copy.deepcopy(actual[0])
    bad["recipes"][0]["samples"][0]["readings"][0][1] = float("nan")
    checks = [
        lambda: packet_ids(requests, actual[1:]),
        lambda: packet_ids([requests[0]] * 2, [actual[0]] * 2),
        lambda: Series(requests[0], bad),
        lambda: Series(requests[0], stale),
    ]
    for probe in checks:
        try:
            probe()
        except ValueError:
            continue
        raise ValueError("corrupt packet accepted")
    return ["missing", "duplicate", "invalid reading", "stale model"]


def main(ids):
    jobs = plan(ids)
    if (not ids and len(jobs) != 31) or (
        ids and (set(jobs) != set(ids) or len(ids) != len(jobs))
    ):
        raise ValueError("invalid scope")
    command = [
        "cargo",
        "run",
        "--locked",
        "--quiet",
        "-p",
        "model",
        "--example",
        "bench",
    ]
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    folder = OUT / (revision[:12] + ("-" + "-".join(ids) if ids else ""))
    if folder.exists():
        number = 2
        while (folder.parent / f"{folder.name}-{number}").exists():
            number += 1
        folder = folder.parent / f"{folder.name}-{number}"
    folder.mkdir(parents=True)
    requests = [v for cases in jobs.values() for v in cases.values()]
    packet = json.dumps(requests, allow_nan=False).encode()
    (folder / "inputs.json").write_bytes(packet)
    sources = {
        str(path.as_posix()): sha256(path.read_bytes()).hexdigest()
        for path in (
            Path("tools/bench.py"),
            Path("model/examples/bench.rs"),
            Path("model/src/lab.rs"),
            *(Path("model/src/lab/" + d + ".rs") for d in ("mec", "em", "thm", "flu")),
            Path("model/src/lab/flu/wake.rs"),
            WAKE,
        )
    }
    metadata = {
        "revision": revision,
        "command": command,
        "sources": sources,
        "inputs_sha256": sha256(packet).hexdigest(),
        "scope": "Restored model instrument samples. Synthetic inputs. Selected science checks only, not six-column acceptance. Relative errors dimensionless.",
    }
    (folder / "scope.json").write_text(json.dumps(metadata, indent=2), "utf8")
    print(folder, flush=True)
    with (folder / "samples.json").open("wb") as out:
        subprocess.run(command, input=packet, stdout=out, check=True)
    raw = (folder / "samples.json").read_bytes()
    actual = json.loads(raw)
    packet_ids(requests, actual)
    metadata["rejected_in_memory"] = negative_cases(requests, actual)
    rows = iter(actual)
    reports = {}
    for code, cases in jobs.items():
        c = Checks()
        result = reports[code] = {"checks": c.rows, "details": c.details}
        try:
            entries = {name: next(rows) for name in cases}
            s = {name: Series(q, entries[name]) for name, q in cases.items()}
            result["samples"] = sum(map(len, s.values()))
            result["runs"] = {name: z.runs for name, z in s.items()}
            check(code, s, c)
        except (
            ValueError,
            KeyError,
            ArithmeticError,
            IndexError,
            StopIteration,
        ) as exc:
            result["error"] = str(exc)
        result["ok"] = (
            "error" not in result and bool(c.rows) and all(k["ok"] for k in c.rows)
        )
        print(
            code,
            result["ok"],
            result.get("samples"),
            len(c.rows),
            result.get("error", ""),
            [k for k in c.rows if not k["ok"]],
        )
    output = dict(**metadata, samples_sha256=sha256(raw).hexdigest(), reports=reports)
    (folder / "checks.json").write_text(
        json.dumps(output, ensure_ascii=False, indent=2, allow_nan=False), "utf8"
    )
    return int(not all(r["ok"] for r in reports.values()))


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
