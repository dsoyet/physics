"""SCI-07, differential checks only. Existing release sources are read-only.

task refinement -- --solve     build/cache exactly one refined DFG solution
task refinement                 audit cached DFG and refine EM/QM quadrature
Requires task field -- --check, task interference and the previous bench
batch. Supply --bench dist/bench/REV for a separate compatible baseline.

Acoustic refinement at constant lattice U and Mach. nu_lattice=nu*dt/dx²
doubles; BGK tau=0.5+3*nu_lattice. No change to geometry, boundary rules,
inlet ramp, viscosity, speed, DFG window, storage quantization or thresholds.
DFG period is a band, not a designated exact time. A two-level sensitivity
test cannot establish the asymptotic order of an unsteady solution.
"""

import argparse
import hashlib
import itertools
import json
import math
import os
import struct
import subprocess
import time
from pathlib import Path

OUT = Path("dist/fork-refinement")
FLU = Path("model/src/lab/flu")
SRC = FLU / "rebuild.rs"
FINE = OUT / "refined.bin"


def guard(ok, msg):
    if not ok:
        raise ValueError(msg)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def write(name, value):
    (OUT / name).write_text(
        json.dumps(value, indent=2, ensure_ascii=False, allow_nan=False) + "\n",
        encoding="utf8",
    )


def derive():
    s = SRC.read_text("utf8")
    # Keep the method and arithmetic order of rebuild.rs. Make the 9
    # disjoint output slices explicit for release-build auto-vectorization.
    # No fast-math. Iterate over exactly the original interior+ghost span.
    s = s[s.index("use std::") :]
    collision = s[
        s.index("        for i in S + 1..") : s.index("        std::mem::swap")
    ]
    planes = ", ".join("plane" + str(i) for i in range(9))
    ops = []
    for d in range(9):
        ops.append(f"""
                let w = X[{d}] as f32 * u + Y[{d}] as f32 * v;
                plane{d}[i] = p[{d}] + (r * WT[{d}] * (k + w * (3. + 4.5 * w)) - p[{d}]) / 0.56;
        """)
    new = f"""
        let [{planes}] = g.each_mut().map(|plane| &mut plane[S + 1..LEN - S - 1]);
        let incoming: [&[f32]; 9] = std::array::from_fn(|d| {{
            let a = (S + 1).wrapping_add_signed(-offset(d));
            &f[d][a..a + LEN - 2*S - 2]
        }});
        for i in 0..LEN - 2*S - 2 {{
            let p = std::array::from_fn(|d| incoming[d][i]);
            let (r,u,v)=macro_v(p);
            let k=1. - 1.5*(u*u+v*v);
            {"".join(ops)}
        }}
    """
    guard(
        "0.53;" in collision and "3. + 4.5 * w" in collision, "collision source changed"
    )
    s = s.replace(collision, new)
    for old, value, n in [
        ("W: usize = 440;", "W: usize = 880;", 1),
        ("H: usize = 82;", "H: usize = 164;", 1),
        ("as f32 - 40.5", "as f32 - 80.5", 2),
        ("<= 100. {", "<= 400. {", 2),
        ("r2 - 100.", "r2 - 400.", 1),
        ("1..=120000", "1..=240000", 1),
        ("f32 / 4000.", "f32 / 8000.", 1),
        ("step >= 100000 && step % 40", "step >= 200000 && step % 80", 1),
        ("U * U * 20.", "U * U * 40.", 1),
        (
            """let i = (3 + 4 * y) * S + 51 + x * 4;
                    let (_, u, v) = macro_v(std::array::from_fn(|d| f[d][i]));""",
            """// Same physical probe, now halfway between four cell centres.
                    let i = (5 + 8 * y) * S + 101 + x * 8;
                    let (mut u,mut v)=(0.,0.);
                    for j in [i,i+1,i+S,i+S+1] {
                        let (_,a,b)=macro_v(std::array::from_fn(|d|f[d][j]));
                        u+=a*0.25;
                        v+=b*0.25;
                    }""",
            1,
        ),
        ("    File::create(path).unwrap().write_all(&out).unwrap();", "", 1),
        (
            "    let valleys:",
            "    File::create(path).unwrap().write_all(&out).unwrap();\n    let valleys:",
            1,
        ),
    ]:
        guard(s.count(old) == n, "generator drift " + old)
        s = s.replace(old, value)
    return s


def solve():
    OUT.mkdir(parents=True, exist_ok=True)
    source = OUT / "refined.rs"
    binary = OUT / ("refined.exe" if os.name == "nt" else "refined")
    derived = derive()
    meta = OUT / "solve.json"
    if meta.exists():
        recorded = json.loads(meta.read_bytes())
        guard(
            recorded["solver"] == sha(derived.encode())
            and recorded["result"] == sha(FINE.read_bytes()),
            "stale result",
        )
        return
    guard(
        not FINE.exists() and not (OUT / "run.log").exists(),
        "previous attempt preserved",
    )
    source.write_bytes(derived.encode())
    subprocess.run(
        [
            "rustc",
            "--edition=2024",
            "-O",
            "-C",
            "target-cpu=native",
            str(source),
            "-o",
            str(binary),
        ],
        check=True,
        timeout=60,
    )
    now = time.monotonic()
    with (OUT / "run.log").open("xb") as log:
        p = subprocess.run(
            [str(binary), str(FINE)],
            stdout=log,
            stderr=subprocess.STDOUT,
            timeout=900,
            check=False,
        )
    write(
        "solve.json",
        {
            "generator": sha(SRC.read_bytes()),
            "solver": sha(derived.encode()),
            "seconds": round(time.monotonic() - now, 3),
            "returncode": p.returncode,
            "result": sha(FINE.read_bytes()) if FINE.exists() else None,
        },
    )
    p.check_returncode()


def read(path):
    return json.loads(Path(path).read_bytes())


def wake(folder):
    original = read("dist/field/report.json")
    base = (FLU / "dfg.bin").read_bytes()
    guard(sha(base) == original["sha256"], "stale DFG base")
    guard(sha(SRC.read_bytes()) == original["source"]["generator"], "stale DFG solver")
    solver = read(OUT / "solve.json")
    data = FINE.read_bytes()
    guard(
        sha(data) == solver["result"] and solver["solver"] == sha(derive().encode()),
        "stale refinement",
    )
    guard(
        len(data) == 8 + 501 * 3206 and data[:8] == b"DFG2D2v1",
        "invalid refined output",
    )

    def lift(blob, i):
        j, cl = struct.unpack_from("<Hf", blob, 8 + 3206 * i)
        guard(i == j and math.isfinite(cl), "missing lift")
        return cl

    def spin(blob, i):
        def flow(x, y):
            return struct.unpack_from("bb", blob, 14 + 3206 * i + 2 * (x + 80 * y))

        return (
            (flow(13, 9)[1] - flow(11, 9)[1] - flow(12, 10)[0] + flow(12, 8)[0])
            * 0.025
            / 0.04
        )

    # Measured minima only, preserving every valley, no smoothing, clipping
    # or phase fitting. Compare the same fixed probe as task field.
    series = [lift(data, i) for i in range(501)]
    valleys = [i for i in range(1, 500) if series[i - 1] > series[i] <= series[i + 1]]
    periods = [(b - a) * 0.01 for a, b in itertools.pairwise(valleys)]
    phase = max(
        [abs(spin(data, a) - spin(data, b)) for a, b in itertools.pairwise(valleys)],
        default=None,
    )
    drift = [abs(lift(base, i) - val) for i, val in enumerate(series)]
    sample = [abs(spin(base, i) - spin(data, i)) for i in range(501)]
    rows = [
        {"frame": i, "s": 25 + i * 0.01, "lift": series[i], "spin_per_s": spin(data, i)}
        for i in valleys
    ]
    bench = read(folder / "checks.json")["reports"]["FLU-08"]
    guard(bench["ok"], "missing original wake observations")
    runs = bench["runs"]["lift"]
    coarse_periods = original["periods_s"]
    mean = lambda vals: math.fsum(vals) / len(vals)
    return {
        "scope": "FLU-08@1 / DFG 2D-2, Re=100, m and s, D2Q9 BGK",
        "reference_runs": runs,
        "solver": solver,
        "source": "model/src/lab/flu/rebuild.rs",
        "base": original["sha256"],
        "single_thread": True,
        "fixed": {
            "window_s": [25, 30],
            "ramp_s": 1,
            "nu_m2_per_s": 0.001,
            "inlet_mean_m_per_s": 1,
            "sample_s": 0.01,
            "frames": 501,
            "fixed_probe_m": [0.4925, 0.1925],
            "sampled_grid_m": 0.02,
            "velocity_quantization_m_per_s": 0.025,
        },
        "coarse": {
            "cells": [440, 82],
            "dx_m": 0.005,
            "dt_s": 0.00025,
            "tau": 0.53,
            "periods_s": coarse_periods,
            "mean_period_s": mean(coarse_periods),
            "phase_per_s": original["max_same_phase_delta_per_s"],
        },
        "fine": {
            "cells": [880, 164],
            "dx_m": 0.0025,
            "dt_s": 0.000125,
            "tau": 0.56,
            "interpolation": "bilinear collocation of cell-centred velocities before identical quantization",
            "valleys": rows,
            "periods_s": periods,
            "mean_period_s": mean(periods) if periods else None,
            "phase_per_s": phase,
        },
        "sensitivity": {
            "delta_mean_period_s": mean(periods) - mean(coarse_periods)
            if periods
            else None,
            "max_lift_delta_same_time": max(drift),
            "max_spin_delta_same_time_per_s": max(sample),
            "scope": "Fixed-time phase drift and discretization are combined. No phase alignment to the original series.",
        },
        "limits": {
            "minimum_valleys": 14,
            "all_periods_s": [0.32, 0.34],
            "phase_per_s": 10,
        },
        "passed": solver["returncode"] == 0
        and len(valleys) >= 14
        and all(0.32 <= dt <= 0.34 for dt in periods)
        and phase is not None
        and phase <= 10,
    }


def face_flux(x, cube):
    # Same boundary cells as EM-02, n=24 on each side instead of 12. The
    # solid angle is normalized independently for each triangle before
    # summation. Values in nC are charge inferred via Gauss' law.
    n = 24

    def unit(u, q):
        dx, dy, dz = u
        dx -= q
        length = math.hypot(dx, dy, dz)
        return dx / length, dy / length, dz / length

    def dot(u, v):
        return math.fsum(a * b for a, b in zip(u, v))

    def solid(a, b, c):
        cross = [b[i - 2] * c[i - 1] - b[i - 1] * c[i - 2] for i in range(3)]
        return 2 * math.atan2(
            dot(a, cross), math.fsum([1, dot(a, b), dot(a, c), dot(b, c)])
        )

    total = []
    for axis in range(3):
        for sign in (-1, 1):
            verts = []
            for i in range(n + 1):
                for j in range(n + 1):
                    p = [sign, sign * (2 * i / n - 1), 2 * j / n - 1]
                    k = 0.4 if cube else 0.4 / math.hypot(*p)
                    verts.append([q * k for q in p[-axis:] + p[:-axis]])
            for q, weight in [(-0.15, 1), (x, -1)]:
                direction = [unit(p, q) for p in verts]
                for i in range(n):
                    for j in range(n):
                        p = i * (n + 1) + j
                        a, b, c, d = (direction[p + l] for l in (0, n + 1, n + 2, 1))
                        total.append(weight * (solid(a, b, c) + solid(a, c, d)))
    return math.fsum(total) / (4 * math.pi)


def gaussian(folder):
    archive = folder / "samples.json"
    checks = read(folder / "checks.json")
    guard(checks["samples_sha256"] == sha(archive.read_bytes()), "stale flux")
    items = []
    for batch in read(archive):
        for r in batch["recipes"]:
            if r["model"] != "EM-02@1":
                continue
            x, cube = r["params"]
            if x not in (0.38, 0.42):
                continue
            sample = r["samples"][0]
            flux = next(
                v for k, v, u in sample["readings"] if k == "总通量" and u == "V m"
            )
            coarse = flux * 8.8541878128e-3
            expected = float(x > 0.4)
            refined = face_flux(x, cube)
            items.append(
                {
                    "run": r["run_id"],
                    "tick": sample["tick"],
                    "negative_charge_x_m": x,
                    "cube": bool(cube),
                    "coarse_nC": coarse,
                    "fine_nC": refined,
                    "expected_nC": expected,
                    "errors_nC": [abs(coarse - expected), abs(refined - expected)],
                }
            )
    guard(len(items) == 4, "missing same-geometry contrasts")
    return {
        "source": archive.as_posix(),
        "cases": items,
        "cells_per_edge": [12, 24],
        "tolerance_nC": 0.001,
        "scope": "Exact signed solid angle on a closed triangulation preserves enclosed charge even at coarse resolution. Differences at roundoff do not estimate local field accuracy. Singular face excluded as required.",
        "passed": all(max(row["errors_nC"]) <= 0.001 for row in items),
    }


def packet(d, v, times):
    # Boundary-value solution, solved backwards from unit outgoing field.
    # For each k decompose psi,psi' at x=0 into two travelling components.
    # Coordinates in model natural units hbar=m=1. Same hard cutoffs and
    # endpoint assignment as the VR instrument; halve dx and dk together.
    import cmath

    dx = 0.1
    dk = 0.00625
    xs = [i * dx - 80 for i in range(1601)]
    wave = [[0j] * len(xs) for _ in times]
    tail = 0.0
    for j in range(161):
        k = 0.5 + j * dk
        h = 1j * k
        q = cmath.sqrt(k * k - 2 * v)

        def transfer(y, q=q):
            return cmath.cos(q * y), cmath.sin(q * y) / q if q != 0 else y

        a, b = transfer(d)
        psi0 = a - h * b
        slope = q * q * b + h * a
        gain = 2 / (psi0 + slope / h)
        reflect = gain * psi0 - 1
        env = math.exp(-(((k - 1) / 0.2) ** 2)) / (math.tau * 0.01) ** 0.25
        if k * k >= 2 * v:
            tail += env**2 * dk
        modes = [
            cmath.exp(1j * (20 * k - 0.5 * k * k * t)) * env * dk / math.sqrt(math.tau)
            for t in times
        ]
        for i, x in enumerate(xs):
            if x < 0:
                z = cmath.exp(h * x)
                field = z + reflect * z.conjugate()
            elif x > d:
                field = gain * cmath.exp(h * (x - d))
            else:
                a, b = transfer(d - x)
                field = gain * (a - h * b)
            for m, value in enumerate(modes):
                wave[m][i] += value * field
    regions = []
    for line in wave:
        cells = [[], [], []]
        for pos, z in zip(xs, line):
            cells[0 if pos < 0 else 2 if pos > d else 1].append(abs(z) ** 2 * dx)
        regions.append([math.fsum(cell) for cell in cells])
    return tail, regions


def barrier():
    src = Path("dist/interference/QM-04.json")
    ref = read("dist/interference/report.json")["experiments"]["QM-04"]
    guard(sha(src.read_bytes()) == ref["sha256"], "stale barrier archive")
    items = []
    for saved, prior in zip(read(src), ref["runs"], strict=True):
        r = saved["recipe"]
        guard(
            r["run_id"] == prior["run"] and r["model"] == "QM-04@1",
            "invalid experiment",
        )
        d, v = r["params"]
        rows = r["samples"]
        clock = r["clock"]
        tail, regions = packet(d, v, [s["tick"] * clock[0] / clock[1] for s in rows])
        cr = []
        for sample in rows:
            values = {k: w for k, w, u in sample["readings"] if u == "1"}
            cr.append([values[k] for k in ("左侧概率", "垒内概率", "右侧概率")])
        limit = prior["worst"]["分离后透射"]["expected"]
        analytic = prior["worst"]["高能尾"]["expected"]
        items.append(
            {
                "run": r["run_id"],
                "parameters": [d, v],
                "ticks": [s["tick"] for s in rows],
                "coarse": cr,
                "fine": regions,
                "asymptotic": limit,
                "max_normalization_error": [
                    max(abs(1 - sum(a)) for a in group) for group in [cr, regions]
                ],
                "final_transmission_error": [
                    abs(a[-1][-1] - limit) for a in (cr, regions)
                ],
                "tail_expected": analytic,
                "tail_fine": tail,
                "tail_errors": [
                    prior["worst"]["高能尾"]["abs_error"],
                    abs(tail - analytic),
                ],
            }
        )
    passed = all(
        max(item["max_normalization_error"] + item["final_transmission_error"]) <= 0.002
        and max(item["tail_errors"]) <= 1e-5
        and item["fine"][-1][2] > item["tail_fine"]
        and item["fine"][-1][1] < 0.002
        for item in items
    )
    return {
        "source": src.as_posix(),
        "cases": items,
        "dx": [0.2, 0.1],
        "dk": [0.0125, 0.00625],
        "probability_limit": 0.002,
        "tail_limit": 1e-5,
        "passed": passed,
        "scope": "L, barrier, R in incident packet units. Finite-time amplitudes at the original six ticks. Tail estimate depends on the threshold bin. For V=1.5, sqrt(2V)>1.5 remains beyond the spectral cutoff; this small residual does not improve with step size. No claim of asymptotic convergence.",
    }


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--bench", type=Path, default=Path("dist/bench/4350ee5f7134"))
    ap.add_argument(
        "--solve",
        action="store_true",
        help="opt in to one bounded, single-threaded high-resolution run",
    )
    args = ap.parse_args()
    if args.solve:
        solve()
    guard(FINE.is_file(), "no fine mesh yet; supply --solve")
    results = {
        "FLU-08": wake(args.bench),
        "EM-02": gaussian(args.bench),
        "QM-04": barrier(),
    }
    write("report.json", results)
    for k, v in results.items():
        print(k, v["passed"])
    guard(
        all(v["passed"] for v in results.values()),
        "measurement gate failed; see report.json",
    )


if __name__ == "__main__":
    main()
