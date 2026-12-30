# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow==13.0.0"]
# ///
"""Recompute the 0.4 score from one candidate, without updating earlier rounds.

task quality -- REV --scope prints the fixed clause keys.
task quality -- REV --seal MEC-01 MEC-03 binds actual host PNGs for peer review.
task quality -- REV --output dist/quality/q04/report.json checks all 96 rows.

The candidate root is dist/quality/q04/REV. Keep build artifacts in packages/,
the fresh task tour output in tour/audit.json and the raw renders under each ID.
Independent test runners can emit checks/ID.json with id, revision, command,
input and observations keyed by clause. Each observation has source, reference,
expected and actual (numbers additionally need unit and absolute tolerance).
An exact string is suitable for non-numeric actions or event sequences. Boolean
verdicts are not observations. See quality_check.py for the minimum schema.
"""

import argparse
import re
import subprocess
import zipfile
from pathlib import Path

from audit import validate
from quality_alignment import reconcile
from quality_frames import (
    finite,
    inspect,
    read,
    review,
    seal,
    sha,
    sources,
    unique,
    write,
)
from quality_scope import BASE, COLS, EXT, FRAMES, OWNER, freeze, require
from scope import labs, milestones, requirements, tasks

DIST = Path("dist/quality/q04")
REVIEWS = Path("progress/quality/q04/review")
DEVELOPERS = {"/root", "/root/mechanics", "/root/score", "/root/transport"}
INVALID = (
    OSError,
    KeyError,
    TypeError,
    IndexError,
    ValueError,
    OverflowError,
    AttributeError,
    zipfile.BadZipFile,
)
# Full.md minimum lines, separate from the six dimensions in visual-review.md.
MINIMUM = {
    "入口": ["route", "initial", "return", "switch"],
    "交互": ["interaction", "control", "invariant", "boundary"],
    "科学": ["science", "counterexample"],
    "可视化": ["geometry.before", "geometry.after", "sample"],
    "回放": ["pause", "seek", "save", "reload", "export", "branch", "scale"],
    "教学": ["question", "citation", "misconception", "hidden", "offline"],
}
DEVICE = [
    "device.load",
    "device.stereo",
    "device.action",
    "device.event",
    "device.measure",
    "device.return",
    "device.isolation",
]


def package(path, revision, suffix):
    p = path / ("physics" + suffix + ".apk")
    meta = p.with_suffix(".build").read_text("utf8")
    name = "com.dsoyet.physics" + suffix.replace("-", ".")
    require(
        meta.splitlines()[0] == revision and f"package: name='{name}'" in meta,
        "APK mismatch",
    )
    require(
        "application-debuggable" not in meta
        and (
            suffix == "-plus" or ("INTERNET" not in meta and "RECORD_AUDIO" not in meta)
        ),
        "unexpected permissions",
    )
    digest = sha(p)
    require(
        p.with_suffix(".sha256").read_text("utf8").split()[0] == digest, "APK digest"
    )
    with zipfile.ZipFile(p) as z:
        require(
            z.read("assets/catalog.txt").decode().splitlines() == labs, "APK catalog"
        )
    return digest


def verified_driver(root, revision):
    """Match the isolated input-only rebuild to identical production files and host states."""
    receipt = root / "driver.json"
    if not receipt.exists():
        return root, revision, package(root / "packages", revision, "-test")
    link = read(receipt)
    driver = link["driver"]
    require(
        link["revision"] == revision and re.fullmatch("[0-9a-f]{40}", driver),
        "driver receipt",
    )
    subprocess.run(["git", "merge-base", "--is-ancestor", revision, driver], check=True)
    changed = subprocess.check_output(
        [
            "git",
            "diff",
            "--name-only",
            revision,
            driver,
            "--",
            "app",
            "model",
            "view",
            "protocol",
            "patches",
            "Cargo.lock",
            "Cargo.toml",
            "tools/build.py",
            "tools/font.py",
            "AndroidManifest.xml",
        ],
        text=True,
        timeout=10,
    ).splitlines()
    require(changed == ["app/src/script.rs"], "production source changed")
    source = subprocess.check_output(
        ["git", "show", driver + ":app/src/lib.rs"], timeout=10
    )
    require(
        b'#[cfg(any(test, feature = "scripted"))]\nmod script;'
        in source.replace(b"\r", b""),
        "driver in release",
    )
    folder = root / ("driver-" + driver)
    x, y = [read(p / "tour/audit.json") for p in (root, folder)]
    validate(x, labs, revision)
    validate(y, labs, driver)
    for left, right in zip(x, y, strict=True):
        require(
            all(
                left[k] == right[k]
                for k in ("id", "states", "events", "input", "returned")
            ),
            "input regression",
        )
    apk = package(folder / "packages", driver, "-test")
    require(
        link["apk"] == apk and link["tour"] == sha(folder / "tour/audit.json"),
        "driver hash",
    )
    return folder, driver, apk


def observed(o):
    if not (o["source"] and o["reference"]):
        return False
    a, b = o["actual"], o["expected"]
    if isinstance(a, str):
        return bool(a.strip()) and a == b
    return bool(
        finite(a)
        and finite(b)
        and o["unit"]
        and finite(o["tolerance"])
        and abs(a - b) <= o["tolerance"]
    )


def proof(root, key, revision, pins, issues):
    path = root / "checks" / (key + ".json")
    if not path.is_file():
        return {}
    try:
        data = read(path)
        require(
            data["revision"] == revision and data["id"] == key, "stale or foreign proof"
        )
        require(data["command"] and data["input"], "missing reproduction")
        for filename, digest in data.get("files", {}).items():
            path_on_disk = Path(filename)
            require(
                path_on_disk.resolve().is_relative_to(Path("dist").resolve())
                and sha(path_on_disk) == digest,
                "raw evidence changed: " + filename,
            )
        pins[path.relative_to(root).as_posix()] = sha(path)
        out = {}
        for clause, o in data["observations"].items():
            if observed(o):
                out[clause] = o
            else:
                issues.append(f"{key} failed {clause}")
        return out
    except INVALID as exc:
        issues.append(f"{key}: {exc}")
        return {}


def visibility(route, key):
    if not route or route["actual"] != key:
        return False
    for location in ("card", "return"):
        for eye in "LR":
            # Depth is normalized in the same projection, increasing away from the eye.
            sample = route[location][eye]
            if isinstance(sample, dict):
                x, y, z = sample["ndc"]
                if not (
                    sample["visible"] is True
                    and finite(sample["w"])
                    and sample["w"] > 0
                ):
                    return False
                # Direct view::visible ray query against the real occluders.
                if not (
                    all(map(finite, (x, y, z)))
                    and abs(x) < 1
                    and abs(y) < 1
                    and 0 < z < 1
                ):
                    return False
                continue
            x, y, z, nearest = sample
            if not (
                all(map(finite, (x, y, z, nearest)))
                and abs(x) < 1
                and abs(y) < 1
                and 0 < z <= nearest <= 1
            ):
                return False
    return True


def device(records, key, apk):
    if not apk or not all(i in records for i in DEVICE):
        return False
    for clause in DEVICE:
        o = records[clause]
        if o["source"] != "quest-test" or o["apk_sha256"] != apk or not o["run"]:
            return False
    measurement = records["device.measure"]
    return (
        records["device.load"]["actual"] == key
        and records["device.stereo"]["actual"] == 2
        and finite(measurement["actual"])
        and measurement["event"]
        and measurement["run"] == records["device.event"]["run"]
        and measurement["tick"] == records["device.event"]["tick"]
        and measurement["tick"] > 1
    )


def score_lab(key, spec, records, frames, peer, packages, tour, link=None):
    columns = {
        name: all(i in records for i in fields) for name, fields in MINIMUM.items()
    }
    columns["入口"] &= bool(
        key in tour and "ordinary" in packages and visibility(records.get("route"), key)
    )
    columns["科学"] &= bool(
        "science" in records and finite(records["science"]["actual"])
    )
    columns["可视化"] &= bool(frames)
    if columns["可视化"]:
        r = records["sample"]
        f = frames["readout-L.png"]
        columns["可视化"] &= bool(
            r["run"] == f["run"]
            and r["tick"] == f["tick"]
            and [r["channel"], r["actual"], r["unit"]] in f["readings"]
        )
    elif link:
        columns["可视化"] = bool(link)
    functional = bool(device(records, key, packages.get("test")))
    minimum = all(columns.values())
    missing = [
        clause for group in spec.values() for clause in group if clause not in records
    ]
    passed = bool(peer and peer["passed"])
    return {
        "task": OWNER[key],
        "implementation": key in tour,
        "columns": columns,
        "minimum": minimum,
        "device": functional,
        "review": peer,
        "alignment": link,
        "reviewed": bool(peer),
        "visual": passed,
        "missing": missing,
        "full": minimum and passed and functional and not missing,
    }


def batch(entries):
    rows = unique((r["id"], r) for r in entries)
    require(list(rows) == labs, "wrong experiment order or missing row")
    groups = {
        k: [i for i in labs if rows[i][k]]
        for k in ("implementation", "minimum", "reviewed", "visual", "device", "full")
    }
    groups["returned"] = [i for i in groups["reviewed"] if not rows[i]["visual"]]
    groups["unreviewed"] = [i for i in labs if not rows[i]["reviewed"]]
    for name in COLS:
        groups[name] = [i for i in labs if rows[i]["columns"][name]]
    domains = {
        d: {k: sum(i.startswith(d + "-") for i in v) for k, v in groups.items()}
        for d in dict.fromkeys(i.split("-")[0] for i in labs)
    }
    return rows, groups, domains


def report(root, revision, fingerprint, reviews=REVIEWS):
    scope = freeze()
    pins, issues, packages = {}, {}, {}
    for k, suffix in (("ordinary", ""), ("test", "-test"), ("plus", "-plus")):
        try:
            if k == "test" and (root / "driver.json").exists():
                _, _, packages[k] = verified_driver(root, revision)
                pins["driver.json"] = sha(root / "driver.json")
            else:
                packages[k] = package(root / "packages", revision, suffix)
        except INVALID as exc:
            issues[k] = [str(exc)]
    tour = {}
    path = root / "tour/audit.json"
    if path.exists():
        try:
            entries = read(path)
            validate(entries, labs, revision)
            require(
                all(r["input"] == "host ray" and r["events"] for r in entries),
                "tour input",
            )
            tour = unique((r["id"], r) for r in entries)
            pins["tour/audit.json"] = sha(path)
        except INVALID as exc:
            issues["tour"] = [str(exc)]
    entries = []
    all_checks = {}
    for key in labs:
        folder = root / key
        problems = []
        frames, peer = {}, {}
        records = proof(root, key, revision, pins, problems)
        all_checks[key] = records
        if (folder / "manifest.json").exists():
            try:
                index, checked = inspect(folder, revision, key, fingerprint)
                path = folder / "index.json"
                require(read(path) == index, "sealed evidence changed")
                frames = checked
                digest = sha(path)
                pins[f"{key}/index.json"] = digest
                peer = review(
                    reviews / f"{revision[:7]}-{key}.md",
                    key,
                    revision,
                    digest,
                    frames,
                    DEVELOPERS,
                )
            except INVALID as exc:
                problems.append(str(exc))
        link = None
        if peer and "sample" not in records:
            try:
                link = reconcile(root, revision, key, frames, peer, reviews, pins)
            except INVALID as exc:
                problems.append(str(exc))
        try:
            result = score_lab(
                key, scope["labs"][key], records, frames, peer, packages, tour, link
            )
        except INVALID as exc:
            problems.append(str(exc))
            result = score_lab(
                key, scope["labs"][key], {}, frames, peer, packages, tour
            )
        entries.append(dict(id=key, **result))
        if problems:
            issues[key] = problems
    rows, groups, domains = batch(entries)
    for group in ("requirements", "tasks", "representations"):
        groups[group] = []
        for key, needed in scope[group].items():
            problems = []
            records = proof(root, key, revision, pins, problems)
            ok = all(clause in records for clause in needed)
            if group == "requirements":
                ok &= all(key in all_checks[i] for i in labs if OWNER[i] in needed)
            if group == "representations":
                ok &= all(rows[i]["visual"] for i in needed)
            if key == "EXT-09":
                ok &= records.get("positive", {}).get("source") == "authorized-model"
            if key in {"EXT-31", "EXT-32"}:
                ok &= records.get("positive", {}).get("source") == "authorized-data"
            if key in {
                "EXT-02",
                "EXT-03",
                "EXT-04",
                "EXT-05",
                "EXT-29",
                "EXT-34",
                "EXT-35",
                "EXT-36",
            }:
                ok &= records.get("positive", {}).get("source") == "quest"
            if key == "DEV-02":
                ok &= all(o["source"] == "human" for o in records.values())
            if ok:
                groups[group].append(key)
            if problems:
                issues[key] = problems
    groups["tasks"].extend(OWNER[k] for k in groups["full"])
    groups["extensions"] = [k for k in EXT if k in groups["tasks"]]
    groups["milestones"] = [k for k in milestones if k in groups["tasks"]]
    pools = {
        "tasks": tasks,
        "requirements": requirements,
        "extensions": EXT,
        "milestones": milestones,
        "representations": scope["representations"],
    }
    remaining = {
        k: [i for i in pools.get(k, labs) if i not in ids]
        for k, ids in groups.items()
        if k not in ("returned", "unreviewed")
    }
    return {
        "baseline": BASE,
        "revision": revision,
        "packages": packages,
        "pins": pins,
        "issues": issues,
        "labs": rows,
        "domains": domains,
        "groups": groups,
        "remaining": remaining,
    }


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("revision")
    p.add_argument("--scope", action="store_true")
    p.add_argument("--seal", nargs="+", choices=labs)
    p.add_argument("--output", type=Path)
    args = p.parse_args()
    rev = args.revision
    require(re.fullmatch("[a-f0-9]{40}", rev), "use full commit SHA")
    subprocess.run(["git", "merge-base", "--is-ancestor", BASE, rev], check=True)
    scope = freeze()
    if args.scope:
        print_scope = dict(**scope, columns=MINIMUM, device=DEVICE, frames=FRAMES)
        if args.output:
            write(args.output, print_scope)
        else:
            import json

            print(json.dumps(print_scope, ensure_ascii=False, indent=2))
        return
    root = DIST / rev
    fingerprint = sources(rev)
    if args.seal:
        errors = []
        for key in dict.fromkeys(args.seal):
            try:
                print(key, seal(root / key, rev, key, fingerprint))
            except INVALID as exc:
                errors.append(f"{key}: {exc}")
        require(not errors, "; ".join(errors))
        return
    status = report(root, rev, fingerprint)
    if args.output:
        write(args.output, status)
    for k, missing in status["remaining"].items():
        n = len(status["groups"][k])
        print(f"{k} {n}/{n + len(missing)}")
    for k, errors in status["issues"].items():
        print(k, *errors)


if __name__ == "__main__":
    main()
