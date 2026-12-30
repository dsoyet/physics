"""Run SCI-01..07 on current candidate observations and fresh headless contrasts.

Output in science/ is per experiment and separate from any historical batch.
Model counterexamples, captured-channel replay and rendered appearance are distinct.
No credit for geometry, device behaviour or independent review is emitted here.
"""

import argparse
import hashlib
import json
import math
import subprocess
from collections import defaultdict
from pathlib import Path

import bench
import cosmos
import interference
import optics
from quality_scope import require
from scope import labs

ROOT = Path("dist/quality/q04")
EXAMPLES = ("bench", "cosmos", "optics", "interference")
PENDULUM = "MEC-01"


def read(path):
    return json.loads(path.read_bytes())


def save(path, data):
    with path.open("x", encoding="utf8") as file:
        json.dump(data, file, ensure_ascii=False, allow_nan=False, indent=2)
        file.write("\n")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def compile_models(examples=EXAMPLES, release=False):
    command = ["cargo", "build", "--locked", "-p", "model", "--message-format=json"]
    if release:
        command.append("--release")
    for example in examples:
        command.extend(["--example", example])
    build = subprocess.run(command, capture_output=True, check=True)
    executables = {}
    for line in build.stdout.splitlines():
        row = json.loads(line)
        if row.get("executable"):
            executables[row["target"]["name"]] = Path(row["executable"])
    require(set(executables) == set(examples), "incomplete model build")
    return executables


def execute(exe, folder, requests=None):
    if requests is None:
        subprocess.run([exe], cwd=folder, check=True, stdout=subprocess.DEVNULL)
        return
    return subprocess.check_output(
        [exe], cwd=folder, input=json.dumps(requests, allow_nan=False).encode()
    )


def measure(folder):
    folder.mkdir()
    programs = compile_models()
    jobs = bench.plan([])
    # Short encoder increments around the gate. The original cases and tolerance
    # are kept intact. Include snapshots after the last lane has latched.
    for q in jobs["MEC-03"].values():
        q["ticks"] = sorted({*range(0, 421, 5), *q["ticks"]})
    cases = cosmos.plan()
    for name in EXAMPLES:
        print("Measuring", name, flush=True)
        if name == "bench":
            requests = [q for group in jobs.values() for q in group.values()]
            result = json.loads(execute(programs[name], folder, requests))
            bench.packet_ids(requests, result)
            save(folder / "bench-negative.json", bench.negative_cases(requests, result))
            rows = iter(result)
            for code, group in jobs.items():
                save(
                    folder / (code + ".json"),
                    {
                        key: {"request": q, "data": next(rows)}
                        for key, q in group.items()
                    },
                )
        elif name == "cosmos":
            requests = list(cases.values())
            rows = [
                json.loads(line)
                for line in execute(programs[name], folder, requests).splitlines()
            ]
            cosmos.validate(requests, rows)
            cosmos.negative_controls(cases, requests, rows)
            group = defaultdict(list)
            for (code, k), item in zip(cases, rows, strict=True):
                group[code].append({"request": cases[code, k], "data": item})
            for code, items in group.items():
                save(folder / (code + ".json"), items)
        else:
            execute(programs[name], folder)
    return programs["bench"]


def residual(label, value, expected, tol, unit="1"):
    error = abs(value - expected)
    require(
        all(math.isfinite(x) for x in (value, expected, tol, error))
        and tol >= 0
        and error <= tol,
        f"{label}: {value} vs {expected} ± {tol} {unit}",
    )
    return {
        "quantity": label,
        "actual": value,
        "expected": expected,
        "tolerance": tol,
        "unit": unit,
    }


def encoder(rows, params):
    tilt, swap = params
    order = [0.4, 0.5, 1.0][:: -1 if swap else 1]
    worst = 0.0
    for code, k in zip("甲乙丙", order, strict=True):
        terminal = math.sqrt(4 * 9.81 * math.sin(tilt) / (1 + k))
        gate = 4 / terminal
        for row in rows:
            fraction = min(row["t"] / gate, 1.0)
            distance = 2 * fraction**2
            moving = row["t"] < gate
            require((code + "到达" in row) == (not moving), "incorrect latch")
            if not moving:
                residual("arrival", row[code + "到达"], gate, 1e-10, "s")
                residual("inertia", row[code + "反推惯量比"], k, 1e-10)
            v = row[code + "速度"]
            omega = row[code + "角速度"]
            residual("meter", v, terminal * fraction, 1e-10, "m/s")
            residual("drive", 0.18 * omega, v if moving else 0.0, 1e-10, "m/s")
            residual(
                "contact",
                row[code + "接触"],
                (v if moving else 0.0) - 0.18 * omega,
                1e-10,
                "m/s",
            )
            residual("distance", row[code + "行程"], distance, 1e-10, "m")
            worst = max(worst, abs(0.18 * row[code + "转角"] - distance))
    return residual("R theta = s, including the latched pose", worst, 0, 1e-10, "m")


def test_bench(code, items):
    series = {k: bench.Series(v["request"], v["data"]) for k, v in items.items()}
    c = bench.Checks()
    bench.check(code, series, c)
    require(
        c.rows and all(v["ok"] for v in c.rows),
        str([v for v in c.rows if not v["ok"]][:3]),
    )
    detail = {
        "checks": c.rows,
        "details": c.details,
        "runs": {k: s.runs for k, s in series.items()},
    }
    if code == "MEC-03":
        detail["encoders"] = [
            encoder(s, items[k]["request"]["params"]) for k, s in series.items()
        ]
        for channel in ["甲转角", "乙角速度", "丙接触", "甲行程", "甲速度"]:
            copy_rows = [dict(row) for row in series["0"]]
            copy_rows[-1][channel] += 0.01
            try:
                encoder(copy_rows, items["0"]["request"]["params"])
            except ValueError:
                continue
            raise ValueError(f"accepted corrupted {channel}")
        detail["rejected"] = [
            "continued spin",
            "nonzero angular velocity",
            "false contact",
            "extra travel",
            "lost crossing speed",
        ]
        return detail, detail["encoders"][1]
    item = max(
        c.rows, key=lambda x: x["error"] / x["tolerance"] if x["tolerance"] else 0
    )
    return detail, residual(
        item["test"], item["value"], item["expected"], item["tolerance"], item["unit"]
    )


def test_cosmos(code, items):
    plan = {key: q for key, q in cosmos.plan().items() if key[0] == code}
    require(
        [i["request"] for i in items] == list(plan.values()), "changed experiment plan"
    )
    cosmos_cases = {key: entry["data"] for key, entry in zip(plan, items, strict=True)}
    trial = cosmos.Trial(code, cosmos_cases)
    cosmos.verify(trial)
    require(
        trial.checks and all(v["passed"] for v in trial.checks),
        str([v for v in trial.checks if not v["passed"]][:3]),
    )
    record = max(
        (x for x in trial.checks if "actual" in x),
        key=lambda x: (
            x["absolute_error"] / x["absolute_limit"] if x["absolute_limit"] else 0
        ),
    )
    return {"checks": trial.checks}, residual(
        record["quantity"],
        record["actual"],
        record["reference"],
        record["absolute_limit"],
        record["unit"],
    )


def test_light(code, data):
    fn = {
        "WAV-01": optics.water,
        "OPT-01": optics.optics,
        "QM-01": optics.quantum,
        "QO-01": optics.hom,
    }[code]
    result = fn(data)
    detail = {
        "measurements": result,
        "rejected_copy": optics.negative_check(code, fn, data),
    }
    if code == "WAV-01":
        crossing = {key: v for key, v, _ in result["zero_crossing"]["readings"]}
        item = residual(
            "zero crossing is not a node", crossing["瞬时合成"], 0, optics.EPS, "mm"
        )
    elif code == "OPT-01":
        x = next(
            v
            for v in result
            if v["width_um"] == 50 and v["point"] < 1e-8 and v["mean"] > 0
        )
        item = residual(
            "missing order, finite pixel",
            x["mean"],
            x["reference_mean"],
            x["integration_limit"],
        )
    elif code == "QM-01":
        item = residual("orthogonal path markers", result[-1]["visibility"], 0, 0.001)
    else:
        item = residual(
            "HOM half-depth width",
            result["theoretical_FWHM_fs"],
            result["reference_fs"],
            1,
            "fs",
        )
    return detail, item


def test_series(code, data):
    prefix, num = code.split("-")
    k = int(num) - 2
    check = interference.CHECKS[prefix][k]
    runs = []
    for item in data:
        run = interference.Run(item, code, runs)
        check(run)
        runs.append(run)
    require(len(runs) == interference.EXPECTED_COUNTS[prefix][k], "incomplete contrast")
    interference.contrast(code, runs)
    detail = {
        "runs": [v.report for v in runs],
        "rejected_copy": interference.reject_corrupt(code, check, runs[0]),
    }
    # These residuals have mixed dimensions. Report a fraction of each
    # independently frozen limit, not a threshold in unspecified physical units.
    fractions = [
        (v["abs_error"] / v["limit"], name, run.id)
        for run in runs
        for name, v in run.worst.items()
        if v["limit"] > 0
    ]
    ratio, name, run_id = max(fractions)
    return detail, residual(
        f"maximum normalized error, {name}, run {run_id}", ratio, 0, 1
    )


def pendulum(raw):
    checks = []
    for label in ["a", "b"]:
        record = json.loads(raw[label])
        rows = record["samples"]["rows"]
        p = record["initial"]
        require(
            record["experiment"] == PENDULUM
            and len(rows) >= 21
            and all(x["negative"] == (i % 2 == 0) for i, x in enumerate(rows)),
            "gate events",
        )
        # Complete elliptic integral through AGM. Independent of the integrator.
        a, b = 1.0, math.cos(p["angle_rad"] / 2)
        for _ in range(8):
            a, b = (a + b) / 2, math.sqrt(a * b)
        exact = math.tau * math.sqrt(p["length_m"] / p["gravity_m_s2"]) / a
        period = (rows[20]["time_s"] - rows[0]["time_s"]) / 10
        checks.append(residual("ten periods", period, exact, 0.005 * exact, "s"))
        checks.append(
            residual(
                "opposite gates",
                rows[1]["time_s"] - rows[0]["time_s"],
                exact / 2,
                0.005 * exact / 2,
                "s",
            )
        )
    return {"checks": checks}, checks[-1]


def host_and_render(root, revision, code, bench_exe):
    path = root / "observations" / code / "host.json"
    host = read(path)
    require(
        host["id"] == host["actual"] == code and host["revision"] == revision,
        "stale observation",
    )
    files = [path]
    raw = host["capture"]
    if code == PENDULUM:
        return raw, files, {}
    recipe = raw["second"]
    require(
        recipe["experiment"] == code
        and recipe == raw["restored"]
        and recipe["model"] == code + "@1",
        "wrong run",
    )
    samples = [(recipe["params"], s) for s in recipe["samples"]]
    require(
        len(samples) == 2 and raw["readout"] == samples[0][1]["readings"],
        "missing host sample",
    )
    invalid = []
    manifest = root / code / "manifest.json"
    if manifest.exists():
        desc = read(manifest)
        require(
            desc["revision"] == revision
            and desc["id"] == code
            and desc["source"] == "host",
            "invalid render data",
        )
        for frame in desc["frames"]:
            if frame["id"] is not None:
                require(
                    frame["id"] == code and frame["run"] > 0, "foreign manifest sample"
                )
                if code == "HEP-04" and frame["params"][0] < 3:
                    require(frame["readings"] == [], "forbidden subthreshold event")
                    req = {
                        "experiment": code,
                        "ticks": [frame["tick"]],
                        "params": frame["params"],
                    }
                    rejected = subprocess.run(
                        [bench_exe],
                        check=False,
                        cwd=root,
                        input=json.dumps([req]).encode(),
                        capture_output=True,
                        timeout=10,
                    )
                    require(
                        rejected.returncode != 0
                        and b"missing sample" in rejected.stderr,
                        "subthreshold sample was not rejected",
                    )
                    invalid.append(frame["file"])
                else:
                    samples.append((frame["params"], frame))
        files.append(manifest)
    needed = defaultdict(set)
    for p, s in samples:
        needed[tuple(p)].add(s["tick"])
    requests = [
        {
            "experiment": code,
            "params": list(p),
            "seed": recipe["seed"],
            "ticks": sorted(ticks),
        }
        for p, ticks in needed.items()
    ]
    # Match the release render and debug host separately; no tolerance
    # adjustment for optimizations affecting intermediate floating point values.
    if code == "MEC-05" and manifest.exists():
        render_exe = compile_models(("bench",), release=True)["bench"]
        responses = json.loads(execute(render_exe, root, requests))
        debug = json.loads(execute(bench_exe, root, requests))
        for p, row in samples[:2]:
            require(
                any(
                    s["tick"] == row["tick"] and s["readings"] == row["readings"]
                    for item in debug
                    for r in item["recipes"]
                    if r["params"] == p
                    for s in r["samples"]
                ),
                "debug host mismatch",
            )
        samples = samples[2:]
    else:
        responses = json.loads(execute(bench_exe, root, requests))
    states = {}
    for request, response in zip(requests, responses, strict=True):
        for run in response["recipes"]:
            require(
                code == run["experiment"]
                and request["params"] == run["params"]
                and run["seed"] == recipe["seed"],
                "wrong replay",
            )
            for row in run["samples"]:
                states[tuple(run["params"]), row["tick"]] = row["readings"]
    for p, s in samples:
        expected = states[tuple(p), s["tick"]]
        require(
            s["readings"] == expected,
            f"channel mismatch {s.get('file', 'host')} tick={s['tick']}",
        )
        if code == "MEC-03":
            values = {k: v for k, v, _ in expected}
            encoder([dict(values, t=s["tick"] / 300)], p)
    return (
        raw,
        files,
        {
            "replay": {
                "input": requests,
                "measured": responses,
                "compared": len(samples),
                "rejected": invalid,
            }
        },
    )


def run(root, revision, out, retry=False):
    out.mkdir(exist_ok=retry)
    folder = out / "raw"
    if retry:
        first = read(out / "results.json")
        require(first["revision"] == revision, "stale regression")
        exe = compile_models(("bench",))["bench"]
        ids = first["failed"]
    else:
        exe = measure(folder)
        ids = labs
    errors = {}
    for code in ids:
        try:
            raw, files, proof = host_and_render(root, revision, code, exe)
            if code == PENDULUM:
                suite = "pendulum"
                result, metric = pendulum(raw)
            else:
                path = folder / (code + ".json")
                if path.exists():
                    fn = (
                        test_bench
                        if code.startswith(("MEC", "EM", "THM", "FLU"))
                        else test_cosmos
                    )
                else:
                    suite = "optics" if code.endswith("-01") else "interference"
                    path = folder / "dist" / suite / (code + ".json")
                    fn = test_light if suite == "optics" else test_series
                suite = fn.__name__
                result, metric = fn(code, read(path))
                files.append(path)
            proof.update(result)
            summary = dict(
                metric,
                source="headless captured recipes",
                reference=f"tools/quality_science.py {suite}",
            )
            row = {
                "id": code,
                "revision": revision,
                "command": "uv run --no-project python -B tools/quality_science.py "
                + revision,
                "input": files[-1].as_posix(),
                "files": {path.as_posix(): digest(path) for path in files},
                "observations": {"counterexample": summary},
                "detail": proof,
            }
            save(out / (code + ".json"), row)
        except (
            KeyError,
            ValueError,
            TypeError,
            ArithmeticError,
            IndexError,
            StopIteration,
            OSError,
            subprocess.CalledProcessError,
        ) as err:
            errors[code] = repr(err)
            print(code, repr(err), flush=True)
    save(
        out / ("retry.json" if retry else "results.json"),
        {
            "revision": revision,
            "failed": errors,
            "verified": [code for code in labs if code not in errors],
        },
    )
    print(f"Numerical regressions: {len(labs) - len(errors)}/{len(labs)}")
    return int(bool(errors))


def phase(frame):
    # Independent quadrature, no RK4 or small-angle truncation. Substitute
    # sin(theta/2)=k cos(u) in the energy integral and invert time by bisection.
    length, angle, gravity = frame["params"]
    k = math.sin(angle / 2)
    rate = math.sqrt(gravity / length)
    t = frame["tick"] / 240

    def elapsed(u):
        h = u / 256
        total = math.fsum(
            (1 if j in (0, 256) else 4 if j % 2 else 2)
            / math.sqrt(1 - (k * math.cos(j * h)) ** 2)
            for j in range(257)
        )
        return h * total / (3 * rate)

    exact = elapsed(math.tau)
    left, right = 0.0, math.tau
    for _ in range(42):
        u = (left + right) / 2
        if elapsed(u) < t % exact:
            left = u
        else:
            right = u
    expected = {
        "摆角": (2 * math.asin(k * math.cos(u)), 1e-6, "rad"),
        "角速度": (-2 * k * rate * math.sin(u), 1e-5, "rad/s"),
        "周期": (exact, exact * 0.005, "s"),
    }
    require(
        {"摆角", "角速度"} <= {r[0] for r in frame["readings"]},
        "missing pendulum phase",
    )
    result = []
    for name, value, unit in frame["readings"]:
        x, tol, dim = expected[name]
        require(dim == unit, "pendulum units")
        result.append(residual(name, value, x, tol, dim))
    return result


def render(root, revision):
    out = root / "render-science"
    out.mkdir(exist_ok=True)
    exe = compile_models(("bench",))["bench"]
    failures = {}
    complete = []
    for code in labs:
        path = root / code / "manifest.json"
        if not path.exists():
            continue
        try:
            row_path = out / (code + ".json")
            if row_path.exists():
                old = read(row_path)
                require(
                    old["id"] == code
                    and old["revision"] == revision
                    and old["files"][path.as_posix()] == digest(path),
                    "manifest changed",
                )
            else:
                manifest = read(path)
                require(
                    manifest["id"] == code
                    and manifest["revision"] == revision
                    and manifest["source"] == "host",
                    "invalid manifest identity",
                )
                stages = {f["stage"] for f in manifest["frames"] if f["id"] == code}
                require(
                    {"before", "middle", "after", "readout", "replay"} <= stages,
                    "missing event sequence",
                )
                if code == PENDULUM:
                    events = {
                        f["file"]: phase(f)
                        for f in manifest["frames"]
                        if f["id"] == code
                    }
                    files = [path]
                    detail = {"replay": {"compared": len(events), "analytic": events}}
                else:
                    _, files, detail = host_and_render(root, revision, code, exe)
                save(
                    row_path,
                    {
                        "id": code,
                        "revision": revision,
                        "files": {p.as_posix(): digest(p) for p in files},
                        "detail": detail,
                    },
                )
            complete.append(code)
        except (
            KeyError,
            ValueError,
            TypeError,
            ArithmeticError,
            IndexError,
            OSError,
            subprocess.CalledProcessError,
        ) as err:
            failures[code] = repr(err)
            print(code, repr(err))
    print(
        "Validated frame readings:",
        len(complete),
        "not exported:",
        len(labs) - len(complete) - len(failures),
    )
    return int(bool(failures) or len(complete) != len(labs))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("revision")
    parser.add_argument("--retry", action="store_true")
    parser.add_argument(
        "--render-only", action="store_true", help="Only re-evaluate new manifests"
    )
    args = parser.parse_args()
    revision = args.revision
    require(
        len(revision) == 40 and all(c in "0123456789abcdef" for c in revision),
        "full SHA required",
    )
    subprocess.run(
        [
            "git",
            "diff",
            "--quiet",
            revision,
            "--",
            "model",
            "protocol",
            "app",
            "view",
            "Cargo.lock",
            "Cargo.toml",
            "patches",
            *[f"model/examples/{name}.rs" for name in EXAMPLES],
        ],
        check=True,
    )
    root = ROOT / revision
    require((root / "observations").is_dir(), "run quality-observations first")
    if args.render_only:
        return render(root, revision)
    return run(root, revision, root / "science", args.retry)


if __name__ == "__main__":
    raise SystemExit(main())
