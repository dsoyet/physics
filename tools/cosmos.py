"""Host scientific measurements for AST, REL, HEP and MAT.

Runs the official Recipe capture and reload API. Reference computations only
use archived observables, experiment inputs and published analytic relations.
No renderer, external dataset, physical device or teaching credit.
"""

import argparse
import cmath
import copy
import itertools
import json
import math
import subprocess
import sys
from hashlib import sha256
from math import cos, exp, hypot, pi, sin, sqrt, tau
from pathlib import Path

from scope import tasks

OUT = Path("dist/cosmos")
C = 299792458
G = 6.67430e-11
AU = 149597870700
PC = AU * 648000 / pi
SUN = 695700000


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def plan():
    cases = {}

    def add(code, key, p, ticks=(0,)):
        require((code, key) not in cases, "nonunique case")
        cases[code, key] = {"code": code, "params": p, "ticks": list(ticks)}

    # 160 spectrometer bins exceed 128 samples per run. Each orbit is a
    # separately saved run with the same epoch, seed and absolute tick axis.
    for name, inc, speed in (
        ("A", pi / 6, 30000),
        ("B", pi / 2, 15000),
        ("face", 0, 30000),
    ):
        for turn in range(2):
            add(
                "AST-01",
                name + str(turn),
                [inc, speed, 0, 0],
                [(j * 1200 + 159) // 160 for j in range(80 * turn, 80 * (turn + 1))],
            )
        add("AST-01", name, [inc, speed, 1, 0], [1200])
    add("AST-01", "switch", [pi / 6, 30000, 1, 1], [1200])
    for b in [0, 1, 1.2]:
        add("AST-02", b, [b, 0.1], [0, 600, 1200])
    for factor in [1, 3]:
        add("AST-03", factor, [10 * PC, factor], [0, 600, 1200])
    for e in [0, 0.5]:
        add("AST-04", e, [e], range(0, 1201, 50))
    for i, (temp, r) in enumerate([(4000, SUN), (4000, 2 * SUN), (8000, SUN / 4)]):
        add("AST-05", i, [temp, r])
    for mode in [0, 1]:
        for x in [0.25, 1]:
            add("AST-06", (mode, x), [mode, x])
    for obs in [-1, 0, 1]:
        for moving in [0, 1]:
            add("AST-07", (obs, moving), [obs, moving], [0, 600, 1200])
    for ratio in [1, 2]:
        add("AST-08", ratio, [ratio, 2.725], [0, 1200])

    for beta in [-0.6, 0, 0.6]:
        for cam in [-1, 1]:
            add(
                "REL-01",
                (beta, cam),
                [beta, cam, 1, 1],
                [0, 300, 600] if beta else [0, 240, 480],
            )
    add("REL-01", "hidden", [0.6, 1, 1, 0], [300])
    add("REL-01", "boundary", [1])
    for x in [0, 6]:
        add("REL-02", x, [0.8, x])
    for beta in [-0.6, 0.6]:
        add("REL-03", beta, [beta], [1200])
    add("REL-04", "return", [0.8], [0, 599, 600, 601, 1200])
    for size in [0.1, 0.0001]:
        for body in [0, 1]:
            add("REL-05", (size, body), [size, body])
    for emitting, receiving in [(2, 4), (4, 2), (1, 4)]:
        add("REL-06", emitting, [emitting, receiving], [600])
    for x in [-1, 0, 0.25]:
        add("REL-07", x, [x])
    for angle, pol in [(0, 0), (pi / 4, 0), (pi / 4, 1)]:
        for scale in [1e18, 4e20]:
            add("REL-08", (angle, pol, scale), [angle, pol, scale], [0, 300])

    for n in range(3, 13):
        add("HEP-01", n, [n, 2])
    for b in [0.1, 0.2]:
        for angle in [0, pi / 2]:
            add("HEP-02", (b, angle), [b, angle, 1e8])
    for lab in [0, 1]:
        add("HEP-03", lab, [2, lab], [j * (1 + lab) for j in [0, 100, 200, 400, 600]])
    for beta in [0, 0.6, -0.8]:
        add("HEP-04", beta, [5, beta, pi / 2])
    add("HEP-04", "below", [2.9])
    for event in range(1, 101):
        for beta in [0, 0.6]:
            add("HEP-05", (event, beta), [beta, 10, 0, event], [100])
    add("HEP-05", "cut", [0, 20, 100, 1], [100])
    for k in [0, 1, 3]:
        for cutoff in [1, 8]:
            add("HEP-06", (k, cutoff), [1, k, cutoff])
    for phase in [0, pi / 3]:
        add("HEP-07", phase, [phase, 1, 2], range(0, 1201, 10))
    for direction in [0, 1]:
        add("HEP-08", direction, [1, 1, direction], [0, 150, 450])

    for wavelength in [2e-10, 5e-10]:
        add("MAT-01", wavelength, [2e-10, wavelength, pi / 6])
    for f in [0, 0.5, 1]:
        add("MAT-02", f, [f, 1])
    for k in [0, pi / 2, pi]:
        add("MAT-03", k, [k, 10], [0, 200, 400])
    for mass, k, optic in [(3, 0, 1), (3, 0, 0), (1, pi, 1), (3, pi, 1)]:
        add("MAT-04", (mass, k, optic), [mass, k, optic], [0, 24, 120])
    for n in [16, 32]:
        add("MAT-05", n, [0.25, n, 0, 0.05, 1])
    for sign in [0, 1]:
        for b in [-0.5, 0.5]:
            for density in [1e22, 2e22]:
                add("MAT-06", (sign, b, density), [b, density, sign, 3e-5])
    for t in [0.5, 1, 1.8]:
        for state in [11, 12]:
            add("MAT-07", (t, state), [t, 1, state])
    for n in [12, 24]:
        for phi, m in [(pi / 2, 0), (-pi / 2, 0), (0, 0), (pi / 2, 0.8)]:
            add("MAT-08", (n, phi, m), [phi, m, n, pi, 7], [1200])
    return cases


class Trial:
    def __init__(self, code, cases):
        self.code = code
        self.runs = {key: run for (lab, key), run in cases.items() if lab == code}
        self.checks = []

    def data(self, key):
        return [
            {k: v for k, v, _ in s["readings"]}
            for s in self.runs[key]["run"]["samples"]
        ]

    def read(self, key):
        return self.data(key)[0]

    def check(self, name, v, x, unit="1", tol=None):
        # F00 analytic tolerance. Strain and near-zero signals specify a
        # smaller absolute budget. Domain limits are used where specified.
        if tol is None:
            tol = 1e-9 * max(1, abs(x))
        error = abs(v - x)
        require(math.isfinite(error), "invalid comparison")
        self.checks.append(
            {
                "quantity": name,
                "unit": unit,
                "actual": v,
                "reference": x,
                "absolute_error": error,
                "absolute_limit": tol,
                "passed": error <= tol,
            }
        )

    def expect(self, name, ok):
        self.checks.append({"condition": name, "passed": bool(ok)})


def binary(tr):
    velocities = {}
    masses = {}
    for name, inc in [("A", pi / 6), ("B", pi / 2), ("face", 0)]:
        series = tr.data(name + "0") + tr.data(name + "1")
        values = {}
        for j, s in enumerate(series):
            require(s["谱点"] == j and s["日期"] == j / 8, "spectrometer timing")
            require("总质量" not in s, "mass before reveal")
            if inc == 0 or j % 40 == 20:
                require(
                    all(x not in s for x in ["波长一", "波长二", "视速一", "视速二"]),
                    "resolved mixed point",
                )
                if not inc:
                    require(
                        "质量比" not in s and "投影质量" not in s, "face-on estimate"
                    )
            else:
                values[j] = [C * (s["波长" + k] - 500) / 500 for k in "一二"]
        show = tr.read(name)
        tr.check(name + " resolved", len(values), 156 if inc else 0)
        if not inc:
            tr.expect(
                "face-on must withhold estimate",
                all(k not in show for k in ["质量比", "投影质量", "总质量"]),
            )
            continue
        velocities[name] = values
        periods = []
        amps = []
        for i in [0, 1]:
            # Peaks are the two equal maxima in the spectra, independent of
            # the model's reported velocity, epoch and period outputs.
            samples = {j: v[i] for j, v in values.items()}
            amp = (max(samples.values()) - min(samples.values())) / 2
            dates = [
                series[j]["日期"]
                for j, v in samples.items()
                if v == max(samples.values())
            ]
            require(len(dates) == 2, "no adjacent equal maxima")
            period = (dates[1] - dates[0]) * 86400
            tr.check(f"{name}{i} period", period, 864000, "s", 864)
            tr.check(
                f"{name}{i} half amplitude", amp, 15000 * (i + 1), "m/s", 15 * (i + 1)
            )
            tr.check(f"{name}{i} instrument", show["半幅" + "一二"[i]], amp, "m/s")
            periods.append(period)
            amps.append(amp)
        tr.check(name + " ratio", amps[0] / amps[1], 0.5)
        tr.check(name + " observed period", show["周期"], periods[0], "s")
        projected = periods[0] * sum(amps) ** 3 / (tau * G)
        masses[name] = projected / sin(inc) ** 3
        tr.check(name + " projected mass", show["投影质量"], projected, "kg")
        tr.check(name + " total mass", show["总质量"], masses[name], "kg")
    worst = max(
        abs(velocities["A"][j][i] - velocities["B"][j][i])
        for j in velocities["A"]
        for i in [0, 1]
    )
    tr.check("matching spectra maximum difference", worst, 0, "m/s", 10)
    tr.check("inclination degeneracy", masses["A"] / masses["B"], 8)
    tr.expect("wrong crossing suppressed", "质量比" not in tr.read("switch"))


def clock(tr):
    for beta in [-0.6, 0, 0.6]:
        for camera in [-1, 1]:
            seq = tr.data((beta, camera))
            half = 2 / sqrt(1 - beta**2)
            label = f"β={beta} cam={camera}"
            for i, r in enumerate(seq):
                for key, value in [
                    ("站台反射", half),
                    ("站台往返", 2 * half),
                    ("车载钟", 2 * i),
                    ("车厢左闪", beta * half),
                    ("车厢右闪", -beta * half),
                    ("接收左", 2 + camera),
                    ("接收右", 2 - camera),
                ]:
                    tr.check(f"{label} event {i} {key}", r[key], value, "ns", 0.001)
                tr.check(f"{label} event {i} x", r["光横坐标"], i * beta * half, "光ns")
                tr.check(f"{label} event {i} y", r["光高度"], 2 * (i % 2), "光ns")
                if i:
                    dx = r["光横坐标"] - seq[i - 1]["光横坐标"]
                    dy = r["光高度"] - seq[i - 1]["光高度"]
                    tr.check(
                        f"{label} platform speed {i}", hypot(dx, dy) / half, 1, "c"
                    )
                    tr.check(
                        f"{label} proper speed {i}",
                        abs(dy) / (r["车载钟"] - seq[i - 1]["车载钟"]),
                        1,
                        "c",
                    )
    tr.check(
        "hidden receiver emission", tr.read("hidden")["车厢右闪"], -1.5, "ns", 0.001
    )
    tr.expect("reject light speed", tr.runs["boundary"]["status"] == "rejected")


def haldane(n, phi, m):
    # Independent lattice Berry loop. Use negative principal phase of
    # lower-band overlaps rather than oriented areas on the Bloch sphere.
    spinors = {}
    for i in range(n):
        for j in range(n):
            x, y = tau * i / n, tau * j / n
            off = 1 + cmath.exp(1j * x) + cmath.exp(1j * y)
            z = m - 0.2 * sin(phi) * (sin(x) - sin(y) + sin(y - x))
            d = hypot(abs(off), z)
            spinors[i, j] = (off.conjugate(), -d - z) if z >= 0 else (d - z, -off)
    total = 0
    for i, j in spinors:
        row = [
            spinors[x % n, y % n]
            for x, y in [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
        ]
        product = 1
        for a, b in zip(row, row[1:] + row[:1]):
            product *= sum(u.conjugate() * v for u, v in zip(a, b))
        require(abs(product) > 0, "undefined local phase")
        total -= cmath.phase(product)
    return total / tau


def mass(r):
    e, *p = [r[k + "一"] + r[k + "二"] for k in ["能量", "横向", "竖向", "纵向"]]
    return sqrt((e + hypot(*p)) * (e - hypot(*p)))


def integrate(records, stride):
    f = [s["左流"] - s["右流"] for s in records[::stride]]
    return 8 * (math.fsum(f) - (f[0] + f[-1]) / 2) / (len(f) - 1)


def verify(t):
    point = t.read
    data = t.data
    check = t.check
    expect = t.expect
    match t.code:
        case "AST-01":
            binary(t)
        case "AST-02":
            for d in [0, 1, 1.2]:
                before, r, after = data(d)
                q = 0.1
                # Two circular segments, with area of paired triangles removed.
                overlap = 0
                if not d:
                    overlap = pi * q * q
                elif d < 1 + q:
                    overlap = (
                        math.acos((1 + d * d - q * q) / (2 * d))
                        + q * q * math.acos((q * q + d * d - 1) / (2 * q * d))
                        - 0.5
                        * sqrt((1 + q + d) * (1 - q + d) * (d + q - 1) * (1 + q - d))
                    )
                check(f"depth at b={d}", r["降幅"], overlap / pi)
                check(f"baseline b={d}", before["通量"] + after["通量"], 2)
        case "AST-03":
            for scale in [1, 3]:
                a, b, c = data(scale)
                check(f"half-year, ×{scale}", a["角位置"] - b["角位置"], 0.2, "arcsec")
                check(f"parallax, ×{scale}", a["年视差"], 0.1, "arcsec")
                check(f"annual return, ×{scale}", c["角位置"], a["角位置"], "arcsec")
        case "AST-04":
            for e in [0, 0.5]:
                record = data(e)
                check(
                    f"periapsis to apoapsis speed ratio {e}",
                    record[0]["速率"] / record[12]["速率"],
                    (1 + e) / (1 - e),
                )
                for j, k in enumerate(record[1:]):
                    check(
                        f"sector {j + 1}, e={e}",
                        k["最新扫面"],
                        pi * AU**2 * sqrt(1 - e**2) / 24,
                        "m^2",
                    )
        case "AST-05":
            a, b, c = [point(i) for i in range(3)]
            check("double radius", b["光度"] / a["光度"], 4)
            check("same luminosity", c["光度"] / a["光度"], 1)
            for k in (a, b, c):
                check("Wien", k["温度"] * k["峰波长"], 2.897771955e-3, "m K")
        case "AST-06":
            for q in [0, 1]:
                inside = point((q, 0.25))
                rim = point((q, 1))
                check(f"edge speed {q}", rim["圆周速度"], 200000, "m/s")
                check(
                    f"interior speed ratio {q}",
                    inside["圆周速度"] / rim["圆周速度"],
                    2 if not q else 1,
                )
                for r in (inside, rim):
                    check(
                        "inferred enclosed mass",
                        r["圆周速度"] ** 2 * r["半径"] / G,
                        r["包围质量"],
                        "kg",
                    )
        case "AST-07":
            for q in [-1, 0, 1]:
                for on in [0, 1]:
                    a, b, c = data((q, on))
                    slope = (
                        math.log(c["右上固有"] / a["右上固有"]) * 1e6 * PC / 1000 / 5e16
                    )
                    check(f"origin {q}, motion {on}", slope, 70 * on, "km/s/Mpc")
                    check("reported slope", b["拟合斜率"], slope, "km/s/Mpc")
        case "AST-08":
            for q in [1, 2]:
                a, b = data(q)
                check("peak ratio", b["峰波长"] / a["峰波长"], q)
                check("temperature ratio", a["温度"] / b["温度"], q)
                check("redshift", b["红移"], q - 1)
                check("Wien", b["温度"] * b["峰波长"], 2.897771955e-3, "m K")
        case "REL-01":
            clock(t)
        case "REL-02":
            for cam in [0, 6]:
                r = point(cam)
                check(f"simultaneous at {cam}", r["同时长度"], 6, "m")
                for side, x in [("左", -3), ("右", 3)]:
                    ct = r[side + "发射"]
                    check(
                        f"past light cone {side} {cam}",
                        hypot(x + 0.8 * ct - cam, 5) + ct,
                        0,
                        "m",
                    )
        case "REL-03":
            for beta in [-0.6, 0.6]:
                r = point(beta)
                check(
                    f"Doppler {beta}", 1 / r["接收间隔"], sqrt((1 - beta) / (1 + beta))
                )
                check("signal speed", r["首达位置"] / r["首达时刻"], 1, "c")
        case "REL-04":
            for j, r in enumerate(data("return")):
                check(f"proper time {j}", r["旅行钟"], 0.6 * r["地球钟"], "yr")
            check("reunion", data("return")[-1]["旅行钟"], 6, "yr")
        case "REL-05":
            for q in [0.1, 0.0001]:
                for body in [0, 1]:
                    r = point((q, body))
                    check(
                        "differential radial",
                        r["径向梯度"],
                        2 * body / (1 - q * q) ** 2,
                        "1/s^2",
                    )
                    for axis in ("横向", "纵深"):
                        check(
                            axis, r[axis + "梯度"], -body / (1 + q * q) ** 1.5, "1/s^2"
                        )
            h = point((0.0001, 1))
            check("small cloud", h["径向梯度"] / h["横向梯度"], -2, "1", 1e-6)
        case "REL-06":
            check("outgoing", point(2)["频率比"], sqrt(2 / 3))
            check("round trip", point(2)["频率比"] * point(4)["频率比"], 1)
            expect("horizon rejected", t.runs[1]["status"] == "rejected")
        case "REL-07":
            for q in [-1, 0.25]:
                r = point(q)
                check("sum", r["正像"] + r["负像"], q, "θE")
                check("product", r["正像"] * r["负像"], -1, "θE²")
            check("ring", point(0)["环半径"], 1, "θE")
            expect("no discrete images on axis", "正像" not in point(0))
        case "REL-08":
            for k in t.runs:
                angle, pol, _ = k
                for i, r in enumerate(data(k)):
                    expected = (
                        (-1) ** i * 1e-21 * (sin(2 * angle) if pol else cos(2 * angle))
                    )
                    check(f"difference {k}", r["差分"], expected, "1", 1e-30)
                    check("opposite", r["臂一"] + r["臂二"], 0, "1", 1e-30)
        case "HEP-01":
            lengths = []
            for n in range(3, 13):
                r = point(n)
                lengths.append(r["真空波长"])
                check(
                    f"line {n}", lengths[-1], 1240 / (13.6 * (1 / 4 - 1 / n**2)), "nm"
                )
            expect("Balmer 3 → 2", 655 <= lengths[0] <= 658)
            expect(
                "crowding",
                all(
                    0 < b - c < a - b
                    for a, b, c in zip(lengths, lengths[1:], lengths[2:])
                ),
            )
        case "HEP-02":
            for angle in [0, pi / 2]:
                r = point((0.1, angle))
                check("splitting ratio", point((0.2, angle))["频移"] / r["频移"], 2)
                check("π component", r["中央分量"], sin(angle) ** 2)
                check("total intensity", r["中央分量"] + 2 * r["单侧分量"], 2)
        case "HEP-03":
            for j, (a, b) in enumerate(zip(data(0), data(1))):
                check(f"same survivors {j}", a["存活数"], b["存活数"])
            q = exp(-1)
            check(
                "survivors at one lifetime",
                data(0)[2]["存活数"] / 4096,
                q,
                "1",
                4 * sqrt(q * (1 - q) / 4096),
            )
            check(
                "first decay time ratio", data(1)[-1]["首个寿命"] / data(0)[-1]["首个寿命"], 2
            )
        case "HEP-04":
            for beta in [0, 0.6, -0.8]:
                r = point(beta)
                check("four-vector sum", mass(r), 5, "GeV")
                check(
                    "rest momentum", r["静系动量"], sqrt((5 / 2) ** 2 - 1.5**2), "GeV"
                )
                check(
                    "longitudinal boost",
                    (r["横向一"] + r["横向二"]) / (r["能量一"] + r["能量二"]),
                    beta,
                )
            expect(
                "below threshold",
                t.runs["below"]["status"] == "no reading"
                and bool(t.runs["below"]["notes"]),
            )
        case "HEP-05":
            for i in range(1, 101):
                a = point((i, 0))
                b = point((i, 0.6))
                check(f"event {i}", mass(a), 80 + 5 * ((i - 1) % 5), "GeV")
                check(f"boost {i}", mass(b), mass(a), "GeV")
                check(f"reported {i}", b["重建质量"], mass(b), "GeV")
                require(
                    a["事例"] == b["事例"] == i and a["窗内"] == b["窗内"] == 100,
                    "event identity/count",
                )
            check("transverse cut", point("cut")["入选"], 0)
        case "HEP-06":
            for k in [0, 1, 3]:
                r = point((k, 8))
                check(f"mode {k}", r["模频率"] ** 2 - k * k, 1)
                expect(f"truncation {k}", r["均方根误差"] < point((k, 1))["均方根误差"])
        case "HEP-07":
            for phase in [0, pi / 3]:
                seq = data(phase)
                # Romberg extrapolation on the same measured boundary history.
                table = [integrate(seq, s) for s in (8, 4, 2, 1)]
                for j in range(1, 4):
                    table = [
                        (4**j * b - a) / (4**j - 1)
                        for a, b in itertools.pairwise(table)
                    ]
                check(
                    "integrated boundary flux",
                    table[0],
                    seq[-1]["局域荷"] - seq[0]["局域荷"],
                    "1",
                    1e-7,
                )
                for k, ref in [
                    ("总荷", tau * (sqrt(2) + sqrt(5) / 4)),
                    ("总能量", 2 * tau * (2 + 5 / 4)),
                ]:
                    check("max drift " + k, max(abs(r[k] - ref) for r in seq), 0)
        case "HEP-08":
            for direction in [0, 1]:
                base, plus, minus = data(direction)
                q = plus["微扰"]
                curvature = (
                    plus["势能增量"] + minus["势能增量"] - 2 * base["势能增量"]
                ) / q**2 - 2 * q**2
                check(
                    "quartic-corrected symmetric difference", curvature, 8 * direction
                )
                check(
                    "curvature",
                    base["径向曲率" if direction else "切向曲率"],
                    curvature,
                )
        case "MAT-01":
            r = point(2e-10)
            check("grazing", r["掠射角"], 30, "deg")
            check("scattering", r["散射角"], 60, "deg")
            check("plane spacing", tau / r["倒矢"], 2e-10, "m", 2e-19)
            expect("missing first peak", "掠射角" not in point(5e-10))
        case "MAT-02":
            for f in [0, 0.5, 1]:
                for h, label in [(1, "100强度"), (2, "110强度")]:
                    check(
                        label, point(f)[label], abs(1 + f * cmath.exp(1j * h * pi)) ** 2
                    )
        case "MAT-03":
            for k in [0, pi / 2, pi]:
                a, _, b = data(k)
                check("frequency", a["角频率"], sqrt(2 - 2 * cos(k)), "rad/s")
                check(
                    "packet speed from displacement",
                    (b["包络中心"] - a["包络中心"]) / 6,
                    cos(k / 2),
                    "m/s",
                )
        case "MAT-04":
            for r in data((3, 0, 1)):
                check("optical center of mass", r["轻位移"] + 3 * r["重位移"], 0, "m")
            u = point((3, 0, 0))
            check("translation", u["轻位移"] - u["重位移"], 0, "m")
            for m in [1, 3]:
                r = point((m, pi, 1))
                check("zone edge ratio", r["光学支"] / r["声学支"], sqrt(m))
        case "MAT-05":
            for n in [16, 32]:
                r = point(n)
                energies = [-0.5 * cos(tau * j / n) for j in range(n)]
                check("bandwidth", r["带宽"], max(energies) - min(energies), "eV")
                check("states", r["态数"], n)
                check("window", r["窗内"], sum(abs(e) <= 0.05 for e in energies))
                check("DOS", r["归一积分"], 1)
        case "MAT-06":
            for sign in [0, 1]:
                for d in [1e22, 2e22]:
                    a, b = [point((sign, x, d))["电压"] for x in [-0.5, 0.5]]
                    check("offset", (a + b) / 2, 3e-5, "V", 3e-14)
                    check(
                        "signed Hall slope",
                        b - a,
                        (2 * sign - 1) / (d * 1.602176634e-19),
                        "V/T",
                        1e-13,
                    )
        case "MAT-07":
            for k in t.runs:
                hop, idx = k
                r = point(k)
                check(f"gap {k}", r["体隙"], 2 * abs(1 - hop), "eV")
                if hop == 1:
                    expect("undefined at closure", "绕数" not in r)
                else:
                    check(f"winding {k}", r["绕数"], int(hop > 1))
                if hop > 1:
                    expect(
                        f"localized at edge {idx}",
                        r["边界权重"] > 0.6 and abs(r["选态能量"]) < 0.005,
                    )
        case "MAT-08":
            for k in t.runs:
                n, phi, m = k
                r = point(k)
                d = 0.3 * sqrt(3) * sin(phi)
                check(
                    f"Dirac gap {k}", r["最小隙"], 2 * min(abs(m + d), abs(m - d)), "eV"
                )
                if phi == m == 0:
                    expect("undefined at closure", "陈数" not in r)
                    continue
                chern = haldane(n, phi, m)
                check(f"overlap Chern {k}", r["陈数"], chern)
                check(f"full sweep {k}", r["累计"], chern)
                if m == 0:
                    check(f"magnitude {k}", abs(chern), 1)
                    expect(
                        f"edge {k}", r["边界权重"] > 0.75 and abs(r["选态能量"]) < 0.05
                    )
            for n in [12, 24]:
                check(
                    "phase reversal",
                    point((n, pi / 2, 0))["陈数"] + point((n, -pi / 2, 0))["陈数"],
                    0,
                )
        case _:
            raise ValueError("unknown experiment")


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def fingerprint(cases):
    files = [
        Path(k)
        for k in [
            "Cargo.lock",
            "model/src/lab.rs",
            "model/src/lab/catalog.rs",
            "model/examples/cosmos.rs",
            "tools/cosmos.py",
        ]
    ]
    for domain in sorted({key.split("-")[0].lower() for key, _ in cases}):
        files.append(Path("model/src/lab") / (domain + ".rs"))
    return {p.as_posix(): digest(p) for p in files}


def source(out, cases, revision, reuse):
    path = out / "samples.jsonl"
    manifest = out / "inputs.json"
    requests = list(cases.values())
    batch = {"revision": revision, "runs": requests}
    if not reuse:
        require(
            not path.exists(),
            "reuse existing samples with --reuse or specify another output directory",
        )
        batch["source_sha256"] = fingerprint(cases)
        manifest.write_text(json.dumps(batch, indent=2), encoding="utf8")
        payload = json.dumps(requests).encode()
        result = subprocess.run(
            ["cargo", "run", "--locked", "-q", "-p", "model", "--example", "cosmos"],
            input=payload,
            stdout=subprocess.PIPE,
            check=True,
        )
        path.write_bytes(result.stdout)
        require(
            batch["source_sha256"] == fingerprint(cases),
            "sources changed while measuring",
        )
        batch["archive_sha256"] = digest(path)
        manifest.write_text(json.dumps(batch, indent=2), encoding="utf8")
    saved = json.loads(manifest.read_text(encoding="utf8"))
    if "archive_sha256" in saved:
        require(saved["archive_sha256"] == digest(path), "modified measurement archive")
    require(all(saved[k] == v for k, v in batch.items()), "stale input")
    records = [
        json.loads(line) for line in path.read_text(encoding="utf8").splitlines()
    ]
    if ("AST-01", "A0") in cases:
        negative_controls(cases, requests, records)
    validate(requests, records)
    return dict(zip(cases, records))


def validate(requests, records):
    require(len(records) == len(requests), "incomplete batch")
    for i, (req, item) in enumerate(zip(requests, records), 1):
        run = item["run"]
        require(
            run["run_id"] == i
            and run["experiment"] == req["code"]
            and run["model"] == req["code"] + "@1",
            "wrong model or id",
        )
        require(
            run["schema"] == 2 and run["seed"] == 4101 and run["rng"] == "splitmix64@1",
            "seed or version",
        )
        require(
            run["params"][: len(req["params"])] == req["params"] and all(run["units"]),
            "wrong preparation",
        )
        samples = run["samples"]
        if item["status"] != "measured":
            require(
                not samples and run["experiment"] in ("REL-01", "REL-06", "HEP-04"),
                "unexpected missing reading",
            )
            continue
        require([s["tick"] for s in samples] == req["ticks"], "sample order")
        for j, s in enumerate(samples, 1):
            require(
                s["seq"] == j
                and s["readings"]
                and len({k for k, _, _ in s["readings"]}) == len(s["readings"])
                and all(k and u and math.isfinite(v) for k, v, u in s["readings"]),
                "malformed sample",
            )


def negative_controls(cases, requests, records):
    for bad in [
        records[1:],
        records + [records[0]],
        [dict(records[0], run=dict(records[0]["run"], model="obsolete"))] + records[1:],
    ]:
        try:
            validate(requests, bad)
        except ValueError:
            continue
        raise RuntimeError("missing, duplicate or old model was accepted")
    tr = Trial("AST-01", copy.deepcopy(dict(zip(cases, records))))
    data = tr.runs["B0"]["run"]["samples"][1]["readings"]
    # Keep both maxima intact, differing by 0.001 nm at an interior point.
    next(r for r in data if r[0] == "波长一")[1] -= 0.001
    verify(tr)
    require(
        any(not check["passed"] for check in tr.checks), "incorrect spectrum accepted"
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--reuse",
        action="store_true",
        help="Check existing measured data without running the model",
    )
    parser.add_argument(
        "--revision", help="Revision of archived inputs, only with --reuse"
    )
    parser.add_argument("--only", nargs="+", help="Select a subset of the 32 groups")
    parser.add_argument(
        "--batch",
        type=str,
        help="Separate subdirectory in dist/cosmos for a new measurement",
    )
    args = parser.parse_args()
    cases = plan()
    require(not args.revision or args.reuse, "fresh measurements use current HEAD")
    revision = (
        args.revision
        or subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    )
    if args.only:
        require(
            set(args.only) <= {k[0] for k in cases}
            and len(args.only) == len(set(args.only)),
            "unknown or repeated id",
        )
        cases = {k: v for k, v in cases.items() if k[0] in args.only}
    if args.batch:
        require(
            args.batch.replace("-", "").replace("_", "").isalnum(), "invalid batch name"
        )
    out = OUT / (args.batch or "")
    out.mkdir(exist_ok=True, parents=True)
    trials = source(out, cases, revision, args.reuse)
    report = []
    for code in sorted({code for code, _ in trials}):
        tr = Trial(code, trials)
        error = ""
        try:
            verify(tr)
        except (KeyError, ArithmeticError, ValueError, IndexError) as err:
            error = str(err)
        ok = not error and bool(tr.checks) and all(k["passed"] for k in tr.checks)
        if not ok:
            print(code, error, [k for k in tr.checks if not k["passed"]][:4])
        task = next(
            k
            for k in tasks.values()
            if k["kind"] == "experiment" and code in k["experiments"]
        )
        report.append(
            {
                "code": code,
                "task": task["id"],
                "spec": task.get("detail", task["spec"]),
                "runs": [v["run"]["run_id"] for v in tr.runs.values()],
                "error": error,
                "checks": tr.checks,
                "passed": ok,
            }
        )
    passed = sum(k["passed"] for k in report)
    checks = sum(len(k["checks"]) for k in report)
    samples = sum(len(x["run"]["samples"]) for x in trials.values())
    print(
        f"{passed}/{len(report)} host reference groups, {len(trials)} inputs, {samples} samples, {checks} checks"
    )
    result = {
        "revision": revision,
        "scope": __doc__,
        "command": [
            "uv",
            "run",
            "--no-project",
            "python",
            "tools/cosmos.py",
            *sys.argv[1:],
        ],
        "archive_sha256": digest(out / "samples.jsonl"),
        "source_sha256": json.loads(
            (out / "inputs.json").read_text(encoding="utf8")
        ).get("source_sha256"),
        "auditor_sha256": digest(Path(__file__)),
        "controls": ["missing", "duplicate", "old_model", "bad_spectrum"]
        if ("AST-01", "A0") in cases
        else [],
        "archive": "samples.jsonl",
        "inputs": "inputs.json",
        "samples": samples,
        "passed": passed,
        "checks": checks,
        "results": report,
    }
    output = out / (
        ("recheck.json" if args.reuse else "report.json")
        if passed == len(report)
        else "failed.json"
    )
    output.write_text(
        json.dumps(result, ensure_ascii=False, allow_nan=False, indent=2),
        encoding="utf8",
    )
    return int(passed != len(report))


if __name__ == "__main__":
    raise SystemExit(main())
