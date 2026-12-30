"""Cross-check the actual files published by the host input-path test."""
import csv
import json
import math
import os
from pathlib import Path

from audit import require
from scope import labs

root = Path("dist/paths")


def review(code):
    report = json.loads((root / f"{code}.json").read_bytes())
    a, b, resume = [report[k] for k in ("a", "b", "resume")]
    instrument = root / "runs"
    run = a["run_id"]
    tick = a["tick"]
    path = instrument / f"{code}-{run}-{tick}-1.json"
    for p in (path, instrument / f"{code}.json"):
        require(json.loads(p.read_bytes()) == a, f"{code} archive content")
    require(report["id"] == a["experiment"] == b["experiment"] == code and
            a["source"] == b["source"] == "Headless" and run != b["run_id"] and
            b["parent"] == [run, report["cursor"]] and 0 <= report["cursor"] < tick and
            b["tick"] == tick and a["seed"] == b["seed"] and a["model"] == b["model"] and
            a["params"][1:] == b["params"][1:] and a["params"][0] != b["params"][0], code)
    require(resume["run_id"] == run and len(resume["samples"]) == 2 and
            resume["samples"][:1] == a["samples"] and resume["tick"] > tick and
            resume["samples"][1]["tick"] == resume["tick"] and
            resume["samples"][1]["seq"] == 2, f"{code} resumed")
    samples = a["samples"][0]["readings"]
    with path.with_suffix(".csv").open(encoding="utf8", newline="") as file:
        rows = list(csv.DictReader(file))
    require(len(rows) == len(samples) > 0, f"{code} sample count")
    for j, (r, (key, value, unit)) in enumerate(zip(rows, samples, strict=True)):
        require(r["experiment"] == code and int(r["tick"]) == tick and
                int(r["run_id"]) == run and r["sample_id"] == f"{run}.1.{j}" and
                r["origin"] == "simulation" and r["channel"] == key and
                math.isfinite(value) and float(r["value"]) == value and r["unit"] == unit,
                f"{code} CSV row {j}")
    require(samples[0][0] in report["hint"] and "#1 " in report["hint"] and
            "证据不足" in report["missing"] and "#s1.0" in report["explanation"] and
            report["question"] in report["explanation"], f"{code} citations")
    return {"id": code, "run": run, "revision": a["model"], "tick": tick,
            "branch": b["run_id"], "cursor": report["cursor"], "resume": resume["tick"],
            "columns": len(rows), "actions": len(report["keys"])}


if __name__ == "__main__":
    ids = os.environ.get("PHYSICS_IDS")
    names = ids.split(",") if ids else labs[1:]
    require(len(set(names)) == len(names) and set(names) <= set(labs[1:]), "expected new station IDs")
    findings = [review(code) for code in names]
    dest = root / ("review-subset.json" if ids else "review.json")
    dest.write_text(json.dumps(findings, indent=2), encoding="utf8")
    print(len(names), "paths;", sum(d["columns"] for d in findings), "exported values;",
          sum(d["actions"] for d in findings), "synthetic trigger actions")
