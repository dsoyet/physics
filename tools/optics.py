"""Recompute SCI-02 and SCI-04 from the model optics example, without importing it.

cargo run --locked --release -p model --example optics
uv run --no-project python tools/optics.py

Units are mm for wave elevations and screen positions, fs for delay and rad
for angles. Deterministic identities allow 1e-9 absolute error. The explicit
storyboard gates are 0.01 on water ratios, 1e-8 on missing orders, 0.001 on
visibility, 0.016 on CDF, 1 fs on theoretical width and 0.05 on coincidence
fractions. Never resample failing data. Pixel quadrature is checked separately.
"""

import cmath
import csv
import hashlib
import io
import itertools
import json
import math
import subprocess
from collections import Counter
from functools import partial
from math import atan, cos, pi, sin, sqrt, tau
from pathlib import Path

OUT = Path("dist/optics")
PREFIXES = [1, 64, 1024, 16384]
EPS = 1e-9


def require(test, info):
    if not test:
        raise ValueError(str(info))


def check(x, expected, label, limit=EPS):
    diff = abs(x - expected)
    require(math.isfinite(diff) and diff <= limit, (label, x, expected, diff, limit))
    return diff


def expected_origin(code,r,sample,k):
    if code=="WAV-05" and k.startswith(("左","右")):
        v,f=r["params"][:2]
        second=0 if k.endswith("首达") else 1/f
        distance=r["params"][4 if k.startswith("右") else 3] if len(r["params"])==5 else 28
        t=second+(distance-(v if k.startswith("右") else -v)*second)/340
        if sample["tick"]*r["clock"][0]/r["clock"][1]<t:
            return "prediction"
    return "simulation"


def receipt(item, code, ticks, selected_seq=1):
    r = item["recipe"]
    rid = r["run_id"]
    require(
        r["experiment"] == code
        and r["model"] == code + "@1"
        and r["source"] == "Headless"
        and r["rng"] == "splitmix64@1"
        and r["schema"] == 2
        and r["seed"] == (5101 if code.startswith("QO-") else 4101),
        rid,
    )
    require(
        item["restored"]
        and item["tamper_rejected"]
        and "证据不足" in item["empty_hint"]
        and f"#s{selected_seq}." in item["hint"],
        rid,
    )
    require([s["tick"] for s in r["samples"]] == ticks and r["tick"] == ticks[-1], rid)
    rows = iter(csv.DictReader(io.StringIO(item["csv"])))
    readings = []
    for i, sample in enumerate(r["samples"], 1):
        require(sample["seq"] == i, rid)
        values = {}
        for j, (k, v, u) in enumerate(sample["readings"]):
            line = next(rows)
            require(
                line["experiment"] == code
                and int(line["run_id"]) == rid
                and line["sample_id"] == f"{rid}.{i}.{j}"
                and int(line["tick"]) == sample["tick"]
                and line["channel"] == k
                and k not in values
                and float(line["value"]) == v
                and math.isfinite(v)
                and u
                and line["unit"] == u
                and line["origin"] == expected_origin(code,r,sample,k),
                (rid, i, j),
            )
            values[k] = v
        readings.append(values)
    require(next(rows, None) is None, rid)
    return rid, r["params"], readings


def water(data):
    report = []
    expected = [
        (0, 0, 0.30),
        (pi, 0, 0.30),
        (pi, 0, 0.16),
        (pi, 0, 0.46),
        (pi, 0.025, 0.30),
    ]
    for item, (phase, x, z) in zip(data["cases"], expected, strict=True):
        rid, p, (s,) = receipt(item, "WAV-01", [150])
        require(p == [phase, -0.12, 0.12, x, z, 0] and item["layers_identical"], rid)
        taps = item["t_s_left_mm_right_mm_sum_mm"]
        require(len(taps) == 256, rid)
        # Independent complex phasors. Rotate the pair by the same clock.
        modes = []
        for source, phi in [(-0.12, 0), (0.12, phase)]:
            r = math.hypot(x - source, z)
            modes.append(cmath.rect(sqrt(0.30 / r), tau * r / 0.12 + phi))
        residual = 0
        for k, (t, left, right, total) in enumerate(taps):
            check(t, 1 + (k - 255) / 460.8, (rid, k, "clock"))
            rotation = cmath.exp(-1j * tau * 3.6 * t)
            residual = max(
                residual,
                check(total, left + right, (rid, k, "sum")),
                check(left, (rotation * modes[0]).real, (rid, k, "L")),
                check(right, (rotation * modes[1]).real, (rid, k, "R")),
            )
        extrema = {}
        for col, key in enumerate(["左振幅", "右振幅", "两周期振幅"], 1):
            values = [tap[col] for tap in taps]
            lo, hi = min(values), max(values)
            extrema[key] = [lo, hi]
            check(s[key], (hi - lo) / 2, (rid, key))
        check(s["合成最小"], lo, rid)
        check(s["合成最大"], hi, rid)
        ratio = s["两周期振幅"] / s["左振幅"]
        if phase == 0:
            check(ratio, 2.0, rid, 0.01)
        elif x == 0:
            require(ratio < 0.01, rid)
        else:
            require(ratio > 0.01, "off-axis anti-phase must oscillate")
        report.append(
            {
                "run": rid,
                "probe_m": [x, z],
                "phase_rad": phase,
                "ratio": ratio,
                "extrema_mm": extrema,
                "max_tap_error_mm": residual,
            }
        )
    c = data["crossing"]
    y = {k: v for k, v, _ in c["readings"]}
    require(abs(y["瞬时合成"]) < EPS and y["两周期振幅"] > 1.0, "zero is not a node")
    return {"windows": report, "zero_crossing": c, "taps": 256 * len(report)}


def intensity(x, angle=0.0, a=40.0, d=150.0, blocked=False, phase=0.0):
    # Vector sum on orthogonal screen polarizations, with phase relative
    # to a stationary horizontal reference. x in mm, a and d in microns.
    path = sin(atan(x / 2000.0)) / 0.6
    u = pi * a * path
    field = (sin(u) / u if u else 1) / 2
    second = 0 if blocked else cmath.exp(1j * (tau * d * path + phase))
    return field**2 * (
        abs(1 + second * cos(angle)) ** 2 + abs(second * sin(angle)) ** 2
    )


def average(f, left, width, count):
    return math.fsum(f(left + width * (i + 0.5) / count) for i in range(count)) / count


def optics(data):
    tests = []
    exact = 2000 * 0.012 / sqrt(1 - 0.012**2)
    inputs = [
        (a, d, stop, sign * pos)
        for sign in (-1, 1)
        for a, d, stop, pos in [
            (40, 150, 0, exact),
            (50, 150, 0, exact),
            (50, 150, 1, exact),
            (40, 160, 0, exact),
            (50, 150, 0, 24),
        ]
    ]
    for item, (a, d, stop, pos) in zip(data, inputs, strict=True):
        rid, p, (s, later, last) = receipt(item, "OPT-01", [0, 150, 450])
        require(s == later == last and p == [a, d, 600, pos, 0, stop], rid)
        for k, v in [
            ("屏角", atan(pos / 2000)),
            ("像素左界", pos - 0.1),
            ("像素右界", pos + 0.1),
        ]:
            check(s[k], v, (rid, k))
        field = partial(intensity, a=a, d=d, blocked=stop)
        point = field(pos)
        check(s["点强"], point, rid)
        check(s["包络"], 4 * intensity(pos, a=a, blocked=True), rid)
        check(s["相位差"], tau * d * sin(s["屏角"]) / 0.6, rid)
        # Independent midpoint convergence, no Simpson taps reused. The
        # highest spatial harmonic here is ≤ 1.05 rad/mm. A conservative
        # fourth-derivative bound of 2/mm^4 gives 2*h^4/180 on the mean.
        rough, fine = [average(field, pos - 0.1, 0.2, n) for n in (256, 512)]
        reference = (4 * fine - rough) / 3
        err = check(s["像素均强"], reference, rid, 2 * 0.05**4 / 180)
        if a == 50 and abs(pos) == exact:
            require(s["点强"] < 1e-8 and s["像素均强"] > 0, rid)
        elif a == 40:
            require(s["点强"] > 0, rid)
        tests.append(
            {
                "run": rid,
                "width_um": a,
                "separation_um": d,
                "masked": bool(stop),
                "theta_rad": s["屏角"],
                "x_mm": pos,
                "point": s["点强"],
                "expected_point": point,
                "mean": s["像素均强"],
                "reference_mean": reference,
                "error": err,
                "integration_limit": 2 * 0.05**4 / 180,
                "midpoint_refinement": abs(rough - fine),
            }
        )
    for offset in [0, 5]:
        require(
            tests[offset]["point"] != tests[offset + 3]["point"],
            "unchanged phase factor",
        )
    return tests


def quantum(data):
    results = []
    for item, angle, target in zip(data, [0, pi / 3, pi / 2], [1, 0.5, 0], strict=True):
        rid, p, samples = receipt(item, "QM-01", PREFIXES)
        require(p == [angle, 0, 200, 0, 40, 150, 600], rid)
        pixels = item["pixels"]
        require(
            len(pixels) == 16384
            and all(type(k) is int and 0 <= k < 400 for k in pixels),
            rid,
        )
        curve = item["phase_curve"]
        require(len(curve) == 96, rid)
        y = []
        for i, (x, h, z) in enumerate([curve[0][0]] + [line[1] for line in curve]):
            check(x, 1.5 * i / 96 - 0.75, rid)
            value = (h - 0.4) / 0.18
            check(value, intensity(0, angle, phase=tau * i / 96), rid)
            y.append(value)
        visibility = (max(y) - min(y)) / (max(y) + min(y))
        require(abs(visibility - target) < 0.001, rid)
        prefixes = []
        for n, frame, s in zip(PREFIXES, item["prefixes"], samples, strict=True):
            counts = Counter(pixels[:n])
            require(
                frame["tick"] == n == s["有效制备"]
                and frame["overlay_identical"]
                and s["末次像素"] == pixels[n - 1]
                and len(frame["spots"]) == 1
                and s["像素次数"] == counts[200]
                and len(frame["bars"]) == len(counts),
                (rid, n),
            )
            check(s["理论可见度"], visibility, rid)
            check(s["路径区分度"] ** 2 + visibility**2, 1, rid)
            check(s["左界"], 0, rid)
            check(s["右界"], 0.2, rid)
            check(frame["spots"][0][0][0], (pixels[n - 1] - 199.5) * 0.0045, rid)
            peak = max(counts.values())
            for (start, end, _), j in zip(frame["bars"], sorted(counts), strict=True):
                check(start[0], (j - 199.5) * 0.0045, rid)
                check(end[1] - start[1], 0.75 * counts[j] / peak, rid)
            prefixes.append(
                {
                    "count": n,
                    "nonempty": len(counts),
                    "last": pixels[n - 1],
                    "central": counts[200],
                }
            )
        f = partial(intensity, angle=angle)
        weights = [average(f, i * 0.2 - 40, 0.2, 48) for i in range(400)]
        total = math.fsum(weights)
        empirical = theory = 0.0
        differences = []
        for i, w in enumerate(weights):
            empirical += counts[i] / 16384
            theory += w / total
            differences.append(abs(empirical - theory))
        worst = max(differences)
        at = differences.index(worst)
        require(worst <= 0.016, (rid, worst, at))
        results.append(
            {
                "run": rid,
                "angle_rad": angle,
                "visibility": visibility,
                "target": target,
                "visibility_error": abs(visibility - target),
                "prefixes": prefixes,
                "cdf_error": worst,
                "cdf_limit": 0.016,
                "bin": at,
                "boundaries_mm": [0.2 * at - 40, 0.2 * (at + 1) - 40],
            }
        )
    return results


def roots(profile, level):
    cuts = []
    for (ta, a), (tb, b) in itertools.pairwise(profile):
        if (a < level <= b) or (b < level <= a):
            cuts.append(ta + (tb - ta) * (level - a) / (b - a))
    require(len(cuts) == 2, ("half-depth crossings", cuts))
    return cuts[1] - cuts[0]


def estimate_center(measured, calibration):
    """Diagnostic only. Fit all 61 binomial counts, using the calibrated angle.

    Retain the raw minimum separately. No fitted value replaces a pointwise
    test. The 1D likelihood-ratio interval is approximate and only reported
    for nonzero minima where the regularity assumptions are reasonable.
    """
    contrast = cos(math.radians(calibration)) ** 2

    def nll(center):
        total = 0.0
        for k, delay in measured:
            p = (1 - contrast * math.exp(-(((delay - center) / 100) ** 2))) / 2
            if k:
                if not p:
                    return math.inf
                total -= k * math.log(p)
            total -= (4096 - k) * math.log1p(-p)
        return total

    grid = [(nll(i / 10), i / 10) for i in range(-3000, 3001)]
    best, center = min(grid)
    result = {
        "estimate_fs": center,
        "step_fs": 0.1,
        "method": "binomial likelihood, calibrated polarization",
    }
    if contrast < 1:
        support = [c for score, c in grid if 2 * (score - best) <= 3.841459]
        result["approximate_95_fs"] = [min(support), max(support)]
    return result


def hom(data):
    settings = []
    profile = []
    grid = [(t, a) for a in [0, pi / 4, pi / 2] for t in range(-300, 301, 10)]
    for item, (delay, alpha) in zip(data["settings"], grid, strict=True):
        rid, p, (first, s) = receipt(item, "QO-01", [1, 4096])
        threshold_id, other, (one, click) = receipt(
            item["threshold"], "QO-01", [1, 4096]
        )
        require(p == [delay, alpha, 0, 0] and other == [delay, alpha, 1, 0], rid)
        pairs = item["pairs"]
        require(
            len(pairs) == 4096 and all(k in ([2, 0], [1, 1], [0, 2]) for k in pairs),
            rid,
        )
        cells = Counter(map(tuple, pairs))
        counts = [cells[k] for k in [(2, 0), (1, 1), (0, 2)]]
        # Symmetric/antisymmetric mode projections for a balanced splitter.
        overlap = cos(alpha) * math.exp(-0.5 * (delay / 100) ** 2)
        anti = (1 - overlap**2) / 2
        q = [(1 - anti) / 2, anti, (1 - anti) / 2]
        check(sum(q), 1, rid)
        check(s["理论符合"], anti, rid)
        check(s["镜移"], 299792458 * delay * 1e-9 / 2, rid)
        for i, key in enumerate(["双光子左", "符合数", "双光子右"]):
            require(
                s[key] == click[key] == counts[i]
                and first[key] == one[key] == int(pairs[0][1] == i),
                rid,
            )
            if q[i] == 0:
                require(counts[i] == 0, rid)
        for i, side in enumerate("左右"):
            check(2 * q[2 * i] + anti, 1, rid)
            check(s[side + "均光子"], sum(k[i] for k in pairs) / 4096, rid)
            check(click[side + "点击率"], sum(bool(k[i]) for k in pairs) / 4096, rid)
            for idx, photons, clicks in [(0, first, one), (-1, s, click)]:
                require(
                    photons["末次" + side + "光子"] == pairs[idx][i]
                    and clicks["末次" + side + "点击"] == int(pairs[idx][i] > 0),
                    rid,
                )
        rate = counts[1] / 4096
        check(s["符合率"], rate, rid)
        check(click["符合率"], rate, rid)
        delta = check(rate, anti, rid, 0.05)
        # Wilson endpoints independently invert the two-sided score inequality.
        a, b, c = 4096 + 1.96**2, -2 * counts[1] - 1.96**2, counts[1] ** 2 / 4096
        lo, hi = [(-b + sign * sqrt(b * b - 4 * a * c)) / (2 * a) for sign in [-1, 1]]
        check(s["区间下限"], lo, rid)
        check(s["区间上限"], hi, rid)
        if alpha == 0:
            profile.append([delay, s["理论符合"], rate, lo, hi])
        settings.append(
            {
                "run": rid,
                "threshold_run": threshold_id,
                "delay_fs": delay,
                "angle_rad": alpha,
                "counts": counts,
                "probabilities": q,
                "rate": rate,
                "wilson95": [lo, hi],
                "error": delta,
            }
        )
    width, empirical, upper, lower = [
        roots([(p[0], p[i]) for p in profile], 0.25) for i in range(1, 5)
    ]
    reference = 200 * sqrt(math.log(2))
    check(width, reference, "FWHM", 1)
    faults = []
    for case, delta, alpha in zip(
        data["diagnostics"], [60, 0], [0, pi / 4], strict=True
    ):
        first, *scan = case["diagnostic"]
        require(
            first["tick"] == 64
            and len(scan) == 61
            and case["calibration"] == math.degrees(alpha),
            delta,
        )
        measured = []
        for delay, r in zip(range(-300, 301, 10), scan, strict=True):
            s = {k: v for k, v, _ in r["samples"][0]["readings"]}
            require(
                r["params"] == [delay, 0, 0, 1]
                and r["tick"] == 4096
                and "理论符合" not in s,
                delay,
            )
            q = (1 - math.exp(-(((delay + delta) / 100) ** 2)) * cos(alpha) ** 2) / 2
            check(s["符合数"] / 4096, q, (case["seed"], delay), 0.05)
            measured.append((s["符合数"], delay))
        faults.append(
            {
                "seed": case["seed"],
                "min_count_at_fs": min(measured)[1],
                "nominal_dip_fs": -delta,
                "calibration_deg": case["calibration"],
                "fit": estimate_center(measured, case["calibration"]),
            }
        )
    return {
        "points": len(settings),
        "pairs": len(settings) * 4096,
        "max_error": max(s["error"] for s in settings),
        "theoretical_FWHM_fs": width,
        "reference_fs": reference,
        "empirical_fs": empirical,
        "width_from_pointwise_Wilson_bounds_fs": [lower, upper],
        "faults": faults,
        "settings": settings,
    }


def negative_check(key, fn, data):
    # Change a single field of an in-memory copy after positive verification.
    if key == "WAV-01":
        data["cases"][0]["t_s_left_mm_right_mm_sum_mm"][3][-1] += 0.1
    elif key == "OPT-01":
        data[0]["csv"] = data[0]["csv"].replace('"mm"', '"m"', 1)
    elif key == "QM-01":
        data[0]["pixels"][0] = (data[0]["pixels"][0] + 1) % 400
    else:
        data["settings"][0]["pairs"][0] = [2, 2]
    try:
        fn(data)
    except ValueError:
        return True
    raise ValueError("accepted corrupted measurement")


def main():
    checks = {"WAV-01": water, "OPT-01": optics, "QM-01": quantum, "QO-01": hom}
    gaps = {
        "WAV-01": "Direct physical-time taps from solver, not an exported 460.8 Hz UI trace. No XR phase-ring manipulation or node annotation tested.",
        "OPT-01": "Exact missing-order coordinates supplied directly. UI probe step is 0.2 mm. Far-field warning, exposure and VR control not tested.",
        "QM-01": "Detector latch queried on host. Prefix geometry checked before rendering. No three-way histogram UI, independent marker-readout switch or model review verified.",
        "QO-01": "Raw pairs obtained via model instrumentation. Pointwise Wilson bounds do not give a simultaneous width interval. No VR rail, guided replay, external AI or teacher review verified.",
    }
    report = {
        "revision": subprocess.check_output(
            ["git", "rev-parse", "HEAD"], text=True, timeout=10
        ).strip(),
        "scope": "Host sample checks only. No six-column or hardware verdict.",
        "criteria": __doc__,
        "experiments": {},
    }
    failures = []
    for key, fn in checks.items():
        result = {"gaps": gaps[key], "checked": False}
        report["experiments"][key] = result
        try:
            raw = (OUT / (key + ".json")).read_bytes()
            result["sha256"] = hashlib.sha256(raw).hexdigest()
            data = json.loads(raw)
            result["measurements"] = fn(data)
            result["rejected_corrupt_copy"] = negative_check(key, fn, data)
            result["checked"] = True
            print(key, "host sample checks OK")
        except (
            ValueError,
            KeyError,
            IndexError,
            TypeError,
            ArithmeticError,
            StopIteration,
            OSError,
        ) as exc:
            result["failure"] = str(exc)
            failures.append(key)
            print(key, "failed", exc)
    (OUT / "report.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2, allow_nan=False), "utf8"
    )
    return int(bool(failures))


if __name__ == "__main__":
    raise SystemExit(main())
