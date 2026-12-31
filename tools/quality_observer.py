"""EXT-33. Record in an isolated checkout with the stock observer, or recheck.

uv run --offline --no-project python -B tools/quality_observer.py REV --record
uv run --offline --no-project python -B tools/quality_observer.py REV
The second command is read-only. Receipts stay under observer until the
coordinator chooses to add one to the candidate checks.
"""

import argparse
import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from observer import recording, require

ROOT = Path("dist/quality/q04")
CODE = "WAV-01"
KEY = "EXT-33"
REFERENCE = "specs/planning/capabilities.md"


def load(p):
    return json.loads(p.read_bytes())


def save(p, data):
    with p.open("x", encoding="utf8") as f:
        json.dump(data, f, ensure_ascii=False, indent=2, allow_nan=False)
        f.write("\n")


def digest(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def git(*args, cwd="."):
    return (
        subprocess.check_output(
            ["git", "--no-optional-locks", *args], cwd=cwd, timeout=20
        )
        .decode("utf8")
        .strip()
    )


def provenance(rev, head):
    require(re.fullmatch("[a-f0-9]{40}", head), "invalid checkout")
    require(git("rev-parse", "--verify", rev) == rev, "not a full revision")
    if head != rev:
        require(
            git("merge-base", rev, head) == rev
            and git("diff", "--name-only", rev, head) == "app/src/script.rs",
            "observer sources differ",
        )
    require(
        '#[cfg(any(test, feature = "scripted"))]\nmod script;'
        in git("show", rev + ":app/src/lib.rs").replace("\r\n", "\n"),
        "active driver",
    )
    return {
        "revision": rev,
        "checkout": head,
        "sources": git(
            "ls-tree",
            rev,
            "--",
            "app",
            "view",
            "protocol",
            "model",
            "Cargo.toml",
            "Cargo.lock",
            "tools/observer.py",
            "patches",
        ),
    }


def archive(base):
    entry = load(base / "checks" / (CODE + ".json"))
    require(
        entry["revision"] == base.name and entry["id"] == CODE, "wrong host receipt"
    )
    folder = base / "observations" / CODE
    runs = folder / "runs"
    index = runs / (CODE + ".json")
    tag, b, a = load(index)
    require(tag == "comparison@1" and a[0] != b[0], "need distinct A/B")
    host = folder / "host.json"
    h = load(host)
    require(h["id"] == CODE and h["revision"] == base.name, "wrong capture")
    pins = {index.as_posix(): digest(index)}

    def pin(p):
        key = p.as_posix()
        require(
            not p.is_symlink() and digest(p) == entry["files"][key], "input hash " + key
        )
        pins[key] = digest(p)

    pin(host)
    pair = []
    for ref, role in [(b, "restored"), (a, "comparison")]:
        require(
            len(ref) == 4 and all(type(i) is int and i >= 0 for i in ref), "bad address"
        )
        run, tick, n, r = ref
        p = runs / (f"{CODE}-{run}-{tick}-{n}" + (f"-r{r}" if r else "") + ".json")
        pin(p)
        pin(p.with_suffix(".csv"))
        raw = load(p)
        addressed, stored, _ = recording(str(index), "B" if role == "restored" else "A")
        require(
            Path(addressed) == p
            and stored == raw
            and raw == h["capture"][role]
            and raw["source"] == "Headless"
            and raw["experiment"] == CODE
            and raw["run_id"] == run
            and raw["tick"] == tick
            and len(raw["samples"]) == n,
            "archive mismatch",
        )
        pair.append(raw)
    require(
        b[2] >= 2
        and pair[0]["parent"][0] == a[0]
        and len({s["tick"] for s in pair[0]["samples"]}) == b[2]
        and all(s["readings"] and s["tick"] > 0 for s in pair[0]["samples"]),
        "need distinct recorded measurement times",
    )
    return index, pair, pins


def record(base, out, tree):
    rev = base.name
    head = git("rev-parse", "HEAD", cwd=tree)
    source = provenance(rev, head)
    require(
        not git("status", "--porcelain", "--untracked-files=normal", cwd=tree),
        "uncommitted sources",
    )
    index, (run, _), pins = archive(base)
    for name in ("font.bin", "font.r8"):
        p = base / "resources" / name
        require(digest(p) == digest(tree / "dist" / name), "font mismatch")
        pins[p.as_posix()] = digest(p)
    out.mkdir(parents=True, exist_ok=False)
    save(out / "source.json", dict(source, inputs=pins))
    with tempfile.TemporaryDirectory(prefix="physics-readout-") as tmp:
        tmp = Path(tmp)
        env = dict(
            os.environ,
            CARGO_NET_OFFLINE="true",
            CARGO_TARGET_DIR=str(tmp / "target"),
            PYTHONDONTWRITEBYTECODE="1",
        )
        args = [sys.executable, "-B", str((tree / "tools/observer.py").resolve())]
        for label, mode, extra in [
            ("desktop", {}, ["--check-window"]),
            ("headless", {}, ["--headless", "--check-window"]),
            (
                "unavailable",
                {"VK_DRIVER_FILES": str(tmp / "missing-vulkan-driver.json")},
                [],
            ),
            ("parent", {}, ["--headless", "--side", "A"]),
        ]:
            print("Checking", label, flush=True)
            result = subprocess.run(
                [*args, str(index.resolve()), "--check", *extra],
                cwd=tree,
                env={**env, **mode},
                capture_output=True,
                check=False,
                timeout=360,
            )
            if result.returncode:
                raise RuntimeError(result.stderr.decode("utf8", "replace")[-1400:])
            save(out / (label + ".json"), json.loads(result.stdout))
        # Capture the actual image bytes returned by the native example at
        # both sampled ticks. Never request a system or device screenshot.
        exe = (
            tmp
            / "target"
            / "debug"
            / "examples"
            / ("observer.exe" if os.name == "nt" else "observer")
        )
        source_path = Path(recording(str(index), "B")[0])
        require(digest(source_path) == pins[source_path.as_posix()], "different export")
        command = [str(exe), str(source_path.resolve())]
        requests = [0, *[s["tick"] for s in run["samples"]]]
        output = subprocess.run(
            command,
            cwd=tmp,
            env=env,
            input="".join(f"{i}\n" for i in requests).encode(),
            stdout=subprocess.PIPE,
            timeout=90,
            check=True,
        )
        stream = io.BytesIO(output.stdout)
        frames = []
        for i in requests:
            frame = json.loads(stream.readline())
            png = stream.read(frame["bytes"])
            with (out / f"tick-{i}.png").open("xb") as f:
                f.write(png)
            frames.append(frame)
        require(not stream.read(), "extra frame")
        save(out / "frames.json", frames)
        # Rejections use copies, never the input archive itself.
        bad = tmp / CODE
        bad.mkdir()
        for original in (index, source_path, source_path.with_suffix(".csv")):
            shutil.copyfile(original, bad / original.name)
        csv = (bad / source_path.name).with_suffix(".csv")
        csv.write_bytes(csv.read_bytes().replace(b"simulation", b"unknown", 1))
        refusal = []
        for label, message in [
            ("origin", "CSV differs from recording"),
            ("key", "Invalid recording key"),
        ]:
            if label == "key":
                copy = bad / index.name
                payload = load(copy)
                payload[1][0] = "../bad"
                copy.write_text(json.dumps(payload), "utf8")
            p = subprocess.run(
                [*args, str(bad / index.name), "--headless", "--check"],
                cwd=tree,
                capture_output=True,
                env=env,
                check=False,
                timeout=45,
            )
            error = p.stderr.decode("utf8", "replace").strip().splitlines()[-1]
            require(
                p.returncode and error == "ValueError: " + message,
                "incorrect rejection",
            )
            refusal.append([label, p.returncode, error])
        p = subprocess.run(
            [*command, "--headless"],
            cwd=tmp,
            input=f"{run['tick'] + 1}\n".encode(),
            env=env,
            capture_output=True,
            check=False,
            timeout=15,
        )
        error = p.stderr.decode("utf8", "replace").strip()
        require(
            p.returncode and not p.stdout and error == "Error: seek beyond recording",
            "out-of-range seek",
        )
        refusal.append(["overrun", p.returncode, error])
        save(out / "rejections.json", refusal)
    require(
        not git("status", "--porcelain", cwd=tree)
        and head == git("rev-parse", "HEAD", cwd=tree),
        "candidate changed while recording",
    )


def receipt(base, out):
    rev = base.name
    _, (run, parent), pins = archive(base)
    source = load(out / "source.json")
    for name in ("font.bin", "font.r8"):
        p = base / "resources" / name
        pins[p.as_posix()] = digest(p)
    require(
        source == dict(provenance(rev, source["checkout"]), inputs=pins), "stale input"
    )

    def pin(name):
        p = out / name
        pins[p.as_posix()] = digest(p)
        return p

    def raw(name):
        return load(pin(name + ".json"))

    pin("source.json")
    scenarios = [
        ("desktop", "vulkan", True, run),
        ("headless", "headless", True, run),
        ("unavailable", "adapter-unavailable", False, run),
        ("parent", "headless", False, parent),
    ]

    def probe(frame, r, tick):
        duration, steps, unit = r["clock"]
        require(
            frame["id"] == CODE
            and frame["run_id"] == r["run_id"]
            and frame["end"] == r["tick"]
            and frame["tick"] == tick
            and frame["unit"] == unit
            and frame["time"] == duration * tick / steps,
            "foreign frame or clock",
        )
        for sample in r["samples"]:
            if tick == sample["tick"]:
                require(frame["readings"] == sample["readings"], "probe mismatch")
        return frame["readings"]

    reports = []
    for name, mode, window, r in scenarios:
        result = raw(name)
        reports.append(result)
        frame = result["frame"]
        tick = r["samples"][-1]["tick"] if r["samples"] else r["tick"] // 2
        readings = probe(frame, r, tick)
        require(
            frame["mode"] == mode
            and result["checked_window"] is window
            and result["rendered"] is (mode == "vulkan")
            and result["repeat_equal"] is True
            and result["verified_unmodified"] == 3
            and result["all_samples"] == len(r["samples"])
            and result["matched_recording"] is bool(r["samples"])
            and result["side"] == ("A" if r == parent else "B"),
            "incorrect observer run " + name,
        )
        if r == run:
            require(
                result["chart_ticks"] >= 25
                and readings == run["samples"][-1]["readings"],
                "empty timeline",
            )
        if mode != "vulkan":
            require(
                frame["bytes"] == 0 and result["png_sha256"] is None,
                "fallback unexpectedly rendered",
            )
    frames = raw("frames")
    hashes = []
    for frame, tick in zip(
        frames, [0, *[s["tick"] for s in run["samples"]]], strict=True
    ):
        probe(frame, run, tick)
        png = pin(f"tick-{tick}.png")
        with png.open("rb") as f:
            require(
                f.read(24)
                == b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x04\x00\x00\x00\x02\x80",
                "unexpected desktop image",
            )
        require(
            frame["mode"] == "vulkan"
            and frame["extra_rows"] is True
            and frame["bytes"] == png.stat().st_size > 0,
            "invalid framebuffer",
        )
        hashes.append(digest(png))
    require(
        len(set(hashes)) == len(frames)
        and hashes[-1] == reports[0]["png_sha256"]
        and reports[0]["frame"]["cpu_bytes"] > 0,
        "replay mismatch",
    )
    rejections = raw("rejections")
    for (name, code, error), (label, expected) in zip(
        rejections,
        [
            ("origin", "ValueError: CSV differs from recording"),
            ("key", "ValueError: Invalid recording key"),
            ("overrun", "Error: seek beyond recording"),
        ],
        strict=True,
    ):
        require(name == label and code != 0 and error == expected, "missing rejection")
    lines = git("show", rev + ":" + REFERENCE).splitlines()
    (row,) = [i for i, line in enumerate(lines, 1) if line.startswith("| EXT-33 |")]

    def check(value, expect, why):
        return {
            "source": "desktop Tk callbacks and native observer stream",
            "unit": "1",
            "actual": value,
            "expected": expect,
            "reference": why,
            "tolerance": 0,
        }

    samples = run["samples"]
    source_note = f"{CODE} run {run['run_id']} at ticks " + ", ".join(
        str(s["tick"]) for s in samples
    )
    return {
        "id": KEY,
        "revision": rev,
        "input": source_note,
        "command": f"uv run --offline --no-project python -B tools/quality_observer.py {rev} --run {out.name}",
        "observations": {
            f"{REFERENCE}#L{row}": check(
                sum(int(v["checked_window"]) for v in reports),
                2,
                "Withdrawn Tk controls: channel, play/pause, seek, graph, replay, loop and stored sample",
            ),
            "positive": check(
                sum(len(f["readings"]) for f in frames[1:]),
                sum(len(s["readings"]) for s in samples),
                "Vulkan readings match the sealed simulator JSON and CSV for each sample; same rendered replay",
            ),
            "refusal": check(
                len(rejections),
                3,
                "Invalid CSV origin, malformed comparison key and seek beyond prefix refused",
            ),
            "fallback": check(
                sum(
                    int(v["frame"]["readings"] == frames[-1]["readings"])
                    for v in reports[1:3]
                ),
                2,
                "Explicit headless and unavailable adapter retain the same probes",
            ),
        },
        "files": pins,
        "coverage": "Automated hidden desktop window, Vulkan offscreen images, explicit CPU path, process-local simulated missing adapter. No human display review.",
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("revision")
    parser.add_argument("--worktree", type=Path, default=ROOT / "candidate")
    parser.add_argument("--run", default="run1")
    parser.add_argument(
        "--record", action="store_true", help="create a new immutable recording"
    )
    parser.add_argument(
        "--seal",
        action="store_true",
        help="write a checked receipt alongside the recording",
    )
    args = parser.parse_args()
    require(
        re.fullmatch("[0-9a-f]{40}", args.revision)
        and re.fullmatch("run[1-9][0-9]*", args.run),
        "use a full revision and a run number",
    )
    base = ROOT / args.revision
    out = base / "observer" / args.run
    if args.record:
        record(base, out, args.worktree)
    result = receipt(base, out)
    target = out / (KEY + ".json")
    if target.exists():
        require(result == load(target), "changed sealed receipt")
    elif args.record or args.seal:
        save(target, result)
    else:
        raise ValueError("unsealed recording")
    print(KEY, result["input"], "validated", target)


if __name__ == "__main__":
    main()
