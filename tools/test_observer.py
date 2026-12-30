"""EXT-33 offline observer check. Run after task paths.

uv run --no-project python -B tools/test_observer.py

Reads only generated host evidence. The fallback test blocks discovery in
one child process by pointing VK_DRIVER_FILES to a nonexistent manifest.
"""

import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from observer import chart, recording, require

RUNS = Path("dist/paths/runs")
OUT = Path("dist/observer")


def run(path, *options, no_device=False):
    env = os.environ.copy()
    if no_device:
        manifest = (OUT / "unavailable.json").resolve()
        require(not manifest.exists(), "Unexpected loader manifest")
        env["VK_DRIVER_FILES"] = str(manifest)
    p = subprocess.run(
        [
            sys.executable,
            "-B",
            str(Path(__file__).with_name("observer.py")),
            str(path),
            "--check",
            *options,
        ],
        stdout=subprocess.PIPE,
        check=True,
        timeout=120,
        env=env,
    )
    data = json.loads(p.stdout)
    require(
        data["matched_recording"]
        and data["all_samples"]
        and data["repeat_equal"]
        and data["verified_unmodified"] >= 2,
        "Insufficient archive check",
    )
    return data


def rejects(path):
    try:
        recording(str(path), "B")
    except ValueError:
        return
    raise ValueError("Corrupt test copy accepted")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    wave = run(RUNS / "WAV-01.json", "--check-window")
    particle = run(RUNS / "QM-01.json", "--headless", "--check-window")
    absent = run(RUNS / "OPT-01.json", no_device=True)
    require(
        wave["checked_window"]
        and wave["rendered"]
        and wave["frame"]["mode"] == "vulkan",
        "Vulkan positive path unverified",
    )
    require(
        particle["checked_window"]
        and not particle["rendered"]
        and particle["frame"]["mode"] == "headless",
        "Missing explicit CPU path",
    )
    require(
        not absent["rendered"] and absent["frame"]["mode"] == "adapter-unavailable",
        "Adapter absence was not simulated",
    )
    # Build the comparison index around unchanged host exports. A clean build
    # has just one export. Use its byte-identical revision to test addressing.
    with tempfile.TemporaryDirectory(dir=OUT) as tmp:
        index = Path(tmp) / "WAV-01.json"
        refs = []
        for src in sorted(RUNS.glob("WAV-01-*-*.json")):
            data = json.loads(src.read_bytes())
            if data["source"] != "Headless":
                continue
            key = [data["run_id"], data["tick"], len(data["samples"]), 0]
            if any(k[0] == key[0] for k in refs):
                continue
            refs.append(key)
            dest = index.with_name(f"WAV-01-{key[0]}-{key[1]}-{key[2]}.json")
            shutil.copyfile(src, dest)
            shutil.copyfile(src.with_suffix(".csv"), dest.with_suffix(".csv"))
            if len(refs) == 2:
                break
        require(refs, "Host export required")
        if len(refs) == 1:
            refs.append([*refs[0][:3], 1])
            for suffix in (".json", ".csv"):
                shutil.copyfile(
                    dest.with_suffix(suffix),
                    dest.with_stem(dest.stem + "-r1").with_suffix(suffix),
                )
        index.write_text(json.dumps(["comparison@1", *refs]), "utf8")
        pair = run(index, "--side", "A", "--headless")
        require(pair["frame"]["run_id"] == refs[1][0], "A/B order")
        src, _, _ = recording(str(index), "B")
        csv = Path(src).with_suffix(".csv")
        csv.write_bytes(csv.read_bytes().replace(b"simulation", b"unknown", 1))
        rejects(index)
        recording(str(index), "A")
        index.write_text(
            json.dumps(["comparison@1", ["../bad", 1, 2, 3], refs[1]]), "utf8"
        )
        rejects(index)
    row = wave["frame"]
    key, value, unit = row["readings"][0]
    trace, marks = chart({0: {"readings": []}, row["tick"]: row}, [row], (key, unit))
    require(
        trace == [(row["tick"], value)] and marks == {row["tick"]},
        "Spurious chart sample",
    )
    report = {
        "requirement": "EXT-33",
        "source": "dist/paths/runs synthetic host exports",
        "revision": subprocess.check_output(
            ["git", "rev-parse", "HEAD"], text=True
        ).strip(),
        "implementation_sha256": {
            str(p): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in [Path("app/examples/observer.rs"), Path("tools/observer.py")]
        },
        "window": "withdrawn Tk controls and callbacks, graphics and headless",
        "negative_tests": ["CSV origin", "comparison key", "absent chart point"],
        "vulkan": wave,
        "headless": particle,
        "simulated_adapter_absent": absent,
        "comparison_index": pair,
        "comparison_refs": refs,
    }
    (OUT / "report.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2, allow_nan=False), "utf8"
    )
    print("EXT-33 checks passed. See dist/observer/report.json")


if __name__ == "__main__":
    main()
