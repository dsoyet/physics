"""Verify the additional q04 lesson, material and field exercises.
Use task quality-lessons -- FULL_SHA after recording the listed commands.
No headset, model service, model-generated claims or real teacher assessments.
"""

import hashlib
import json
import math
import shutil
import subprocess
import sys
from pathlib import Path

from quality_extensions import APP, BASE, MODEL, REV, Proof, require, sources

LESSONS = BASE / "lessons"


def example(name):
    p = Proof()
    log = p.text(LESSONS / "tests.log")
    require("FAILED" not in log and log.count("0 failed") == 5, "example suites")
    p.commands.append(
        "cargo test --locked -p model --example design --example feedback --example author --example coincidence --example handout"
    )

    def tested(*names):
        for case in names:
            require(log.count(case + " ... ok") == 1, case)

    p.commands.append("task " + name)
    return p, tested


def design():
    p, tested = example("design")
    tested("fixed_amplitude_inversion")
    a, b = p.read(BASE / "pendulum/run-5.json"), p.read(LESSONS / "trial.json")
    require(
        b["parent"]["run_id"] == a["run_id"] != b["run_id"]
        and b["initial"]
        == dict(a["initial"], gravity_m_s2=a["initial"]["gravity_m_s2"] / 4),
        "fixed geometry",
    )

    def period(run):
        events = run["samples"]
        require(
            events["origin"] == "simulated"
            and events["unit"] == "s"
            and events["channel"] == "gate",
            "instrument",
        )
        same = [v["time_s"] for v in events["rows"] if v["negative"]]
        return (same[10] - same[0]) / 10

    ratio = period(b) / period(a)
    recorded = p.text(LESSONS / "invert.log")
    proposal = json.loads(recorded[recorded.index("{") :])
    require(
        math.isclose(proposal["measured"]["ratio"], ratio, abs_tol=1e-12)
        and abs(ratio - 2) < 1e-7
        and proposal["candidate"] == b["initial"],
        "terminal ratio",
    )
    msg = "全部锁定，目标无解"
    refusal = p.text(LESSONS / "locked.log").split("Error: ", 1)[-1].splitlines()[0]
    require(msg == refusal, "infeasible target")
    p.emit(
        12,
        "offline analytic inverse and simulated gates",
        (round(ratio, 7), 2, "independently timed ten full cycles on each branch"),
        (refusal, msg, "all controls locked"),
        (
            json.dumps(b["parent"]["initial"], sort_keys=True),
            json.dumps(a["initial"], sort_keys=True),
            "parent remains unchanged",
        ),
        (
            b["initial"]["gravity_m_s2"],
            2.4525,
            "quarter gravity at fixed angle and length",
        ),
    )


def coincidence():
    p, tested = example("coincidence")
    tested(
        "independent_calibration_updates_or_refuses",
        "ranked_sampling_obeys_domain_budget_and_frozen_evidence",
    )
    p.text(LESSONS / "coincidence.log")
    updated = []
    for seed in [5101, 5102]:
        stem = LESSONS / "coincidence" / f"{seed}_-300_300_4096_61"
        original, scan, cal = [
            p.read(Path(str(stem) + s + ".json")) for s in ("", "-scan", "-sim")
        ]
        require(
            original["grid"]["seed"] == seed
            and {k: v for k, v in cal.items() if k != "updated"} == scan,
            "changed archive",
        )
        require(
            scan["decision"]["compatible_scan"] == [True, True]
            and "证据不足" in scan["decision"]["verdict"],
            "zero point ambiguity",
        )
        ranks = []
        for i in scan["order"]:
            a, b = i["prediction"]
            se = math.sqrt((a * (1 - a) + b * (1 - b)) / 4096)
            require(
                se > 0 and math.isclose(se, i["combined_se"], rel_tol=1e-12),
                "uncertainty",
            )
            ranks.append(abs(a - b) / se)
        require(len(ranks) == 61 and math.isclose(ranks[0], max(ranks)), "ranking")
        for r, v in zip(original["sweep"], scan["scan"]["observations"], strict=True):
            require(
                len(r["d"]) == v["n"] == 4096
                and r["d"].count("1") == v["k"]
                and r["recipe"]["params"][0] == v["fs"],
                "trial count",
            )
        after = cal["updated"]
        require(
            after["calibration"]["total"] == 1024
            and after["compatible_scan"] == after["calibration"]["compatible"],
            "independent calibration",
        )
        updated.append(tuple(after["compatible_scan"]))
    require(set(updated) == {(True, False), (False, True)}, "opposing decisions")
    p.emit(
        13,
        "offline HOM hypothesis comparison and simulated polarimeter",
        (len(updated), 2, "two supported explanations on distinct runs"),
        (sum(scan["decision"]["compatible_scan"]), 2, "zero alone is ambiguous"),
        (after["calibration"]["total"], 1024, "separate polarization measurements"),
        (len(ranks), 61, "uncertainty ranked probes"),
    )


def author():
    p, tested = example("author")
    tested("locked_material_and_unmeasured_drafts_are_not_adopted")
    draft = p.read(LESSONS / "lesson.json")
    base = p.read(BASE / "pendulum/run-5.json")

    def lesson(role):
        html = p.text(LESSONS / (role + ".html"))
        return json.JSONDecoder().raw_decode(html.split("const lesson=", 1)[1])[0]

    student, teacher = lesson("student"), lesson("teacher")
    require(
        draft["apparatus"] == "MEC-01"
        and draft["origin"] == base["run_id"]
        and draft["license"]
        and student["tracks"] == teacher["tracks"]
        and "teacher" not in student,
        "lesson provenance",
    )
    require(
        [s["topic"] for s in student["shots"]]
        == ["预测", "起点", "反向", "计时", "反例"],
        "sequence",
    )
    for shot in student["shots"]:
        track = student["tracks"][shot["track"]]
        require(
            track["frames"][shot["tick"]]
            and shot["anchor"]
            and shot["layer"]
            and shot["question"],
            "unbound shot",
        )
    ref = student["tracks"][0]
    require(
        ref["marks"]
        == [
            [e["tick"], e["sample_id"], e["time_s"], e["negative"]]
            for e in base["samples"]["rows"]
        ],
        "gate identity",
    )
    require(
        "采用需教师确认" in p.text(LESSONS / "unapproved.log")
        and not (LESSONS / "unapproved.html").exists(),
        "unapproved publication",
    )
    p.emit(
        14,
        "local editable draft and deterministic teaching player",
        (len(student["shots"]), 5, "source-linked cues and counterexample"),
        (
            p.text(LESSONS / "tests.log").count(
                "locked_material_and_unmeasured_drafts_are_not_adopted ... ok"
            ),
            1,
            "unknown equipment or unmeasured sources denied by author test",
        ),
        (student["version"], draft["version"], "student preview without adoption"),
        (
            len(ref["marks"]),
            len(base["samples"]["rows"]),
            "seeking leaves recorded gate marks unchanged",
        ),
    )


def feedback():
    p, tested = example("feedback")
    tested(
        "incomplete_denominator_only_requests_original_evidence",
        "teacher_review_never_rewrites_answer_marks_or_comments",
        "no_inference_for_transfer_or_duplicated_settings",
    )
    require(
        "未读取作业，未写入评语" in p.text(LESSONS / "feedback.log"),
        "disabled feedback",
    )
    # These are behavioral assertions against the real local grader, not an
    # indication that a teacher reviewed the work or a model was contacted.
    log = p.text(LESSONS / "tests.log")

    def case(name):
        return (log.count(name + " ... ok"), 1, name)

    p.emit(
        16,
        "anonymous local rule feedback",
        case("incomplete_denominator_only_requests_original_evidence"),
        case("no_inference_for_transfer_or_duplicated_settings"),
        (
            p.text(LESSONS / "feedback.log").count("未读取作业，未写入评语"),
            1,
            "off before read",
        ),
        case("teacher_review_never_rewrites_answer_marks_or_comments"),
    )


def instruments():
    p, _ = example("diagram")
    files = list((LESSONS / "fork-diagram").glob("diagram-*.json"))
    require(len(files) == 1, "diagram id")
    d = p.read(files[0])
    x = d["state"]
    runs = BASE / "observations/QO-01/runs"
    hashes = {
        hashlib.sha256(f.read_bytes()).hexdigest(): f
        for f in runs.iterdir()
        if f.is_file()
    }
    for h in d["digests"]:
        p.text(hashes[h])
    r = p.read(next(runs.glob(f"QO-01-{x['run']}-*.json")))
    c = r["samples"][x["seq"] - 1]
    require(
        d["window"]
        and x["element"] == "BS"
        and x["unlocked"]
        and x["end"] == r["tick"]
        and x["count"] == c["tick"] == x["tick"]
        and d["captures"] == len(r["samples"]),
        "diagram latch",
    )
    require(
        [c["readings"][int(tag.split(".")[-1])][1] for tag in x["capture"]]
        == x["latch"],
        "detector count",
    )
    p.emit(
        21,
        "host optical bench and schematic through actual window controls",
        (x["count"], c["tick"], "capture tick after switching"),
        (
            len(d["digests"]),
            len(set(d["digests"])),
            "out-of-range selection rejected and archive hash fixed",
        ),
        (math.dist(x["anchor"], [0.0, 0.0, 0.0]), 0, "re-anchored splitter"),
        (x["run"], r["run_id"], "same recipe and channel IDs"),
    )


def assets():
    p, _ = example("assets -- test")
    data = p.read(LESSONS / "assets/verification.json")
    require(
        "rejections and fallback controls passed" in p.text(LESSONS / "assets.log")
        and data["hostOnly"],
        "material suite",
    )
    cases = data["maps"]
    bad = cases["rejected"]
    for lod in ("near", "far"):
        ruler = cases[lod]
        require(
            ruler["unit"] == "m"
            and ruler["up"] == "+Y"
            and ruler["anchors"] == {"pivot": [0, 0, 0], "end": [1, 0, 0]}
            and ruler["colorSpace"] == "sRGB",
            "ruler transform",
        )
    required = {
        "code",
        "axis",
        "pivot",
        "remote",
        "escape",
        "colour",
        "length",
        "license",
    }
    require(
        required <= bad.keys() and "missing scale blocked" in data["fallback"],
        "rejected imports",
    )
    p.emit(
        25,
        "offline glTF and GLB material checks",
        (len(cases["near"]["textureMaps"]), 5, "five separate texture roles"),
        (
            len(required & bad.keys()),
            8,
            "invalid sources, pivot, transforms and references",
        ),
        (
            data["fallback"].count("missing scale blocked"),
            1,
            "blocked when scale unavailable",
        ),
        (ruler["anchors"]["end"][0], 1, "metre calibration"),
    )
    jobs = data["reconstructed"]
    require(
        set(jobs) == {"coil", "lattice", "pendulum", "ruler"}
        and set(data["retry"]) == set(data["badBatch"]) == {"coil"},
        "batch units",
    )
    for item in jobs.values():
        require(
            item["near"]["anchors"] == item["far"]["anchors"]
            and all(row["maxAbsError_m"] < 1e-8 for row in item.values()),
            "geometry drift",
        )
    p.emit(
        26,
        "offline deterministic instrument generation",
        (len(jobs), 4, "reconstructed source batch"),
        (data["badBatch"]["coil"]["issue"], "coil limits", "bad coil was isolated"),
        (
            data["retry"]["coil"]["near"]["anchors"]["positive"][0],
            0.012,
            "one-item retry",
        ),
        (
            sum(len(row) for row in jobs.values()),
            8,
            "two detail levels and consistent anchors",
        ),
    )


def field():
    p, _ = example("field -- --check-window")
    d = p.read(LESSONS / "field/report.json")
    field = Path("model/src/lab/flu/dfg.bin")
    require(
        d["window"]
        and d["sha256"]
        == d["source"]["data"]
        == hashlib.sha256(field.read_bytes()).hexdigest(),
        "field data provenance",
    )
    require(
        d["metadata"]["rights"]
        and d["metadata"]["shape"] == [80, 20]
        and not d["empty"],
        "field shape or gaps",
    )
    valleys = d["valleys"]
    require(
        all(
            math.isclose(b["s"] - a["s"], T)
            and a["unit"] == "1/s"
            and a["status"] == "有效"
            for a, b, T in zip(valleys[:-1], valleys[1:], d["periods_s"], strict=True)
        )
        and d["max_same_phase_delta_per_s"] <= 10,
        "paired lift and vorticity",
    )
    tests = d["negative_tests"]
    require(
        all(
            x in tests for x in ("工况", "域外", "时间晚", "插值", "时间早", "缺少来源")
        ),
        "incomplete field negatives",
    )
    p.emit(
        28,
        "project generated DFG wake and local slice viewer",
        (len(valleys), 15, "lift minima with simultaneous vorticity"),
        (tests.count("域外"), 1, "no extrapolation"),
        (
            int(d["missing_frame_test"]["dye_gap"]),
            1,
            "missing frame interrupts dye and phase",
        ),
        (len(d["periods_s"]), 14, "adjacent valley intervals"),
    )


def collect(tree: Path):
    """Run the native examples in a clean checkout, preserving earlier evidence."""

    def clean():
        require(
            subprocess.check_output(
                ["git", "rev-parse", "HEAD"], cwd=tree, text=True
            ).strip()
            == REV,
            "wrong checkout",
        )
        require(
            not subprocess.check_output(["git", "status", "--porcelain"], cwd=tree),
            "dirty checkout",
        )

    clean()
    outputs = ("field", "assets", "fork-diagram", "coincidence")
    require(
        not any((tree / "dist" / k).exists() for k in outputs),
        "use a clean build directory",
    )
    LESSONS.mkdir()

    def invoke(label, cmd, denied=False):
        with (LESSONS / (label + ".log")).open("xb") as log:
            r = subprocess.run(
                cmd,
                cwd=tree,
                stdout=log,
                stderr=subprocess.STDOUT,
                timeout=300,
                check=False,
            )
        require((r.returncode != 0) == denied, label + " unexpected exit")

    p = (BASE / "pendulum/run-5.json").resolve()
    lesson = (LESSONS / "lesson.json").resolve()
    invoke(
        "tests",
        [
            "cargo",
            "test",
            "--locked",
            "-p",
            "model",
            *[
                w
                for name in ("design", "feedback", "author", "coincidence", "handout")
                for w in ("--example", name)
            ],
        ],
    )
    invoke(
        "invert",
        [
            "task",
            "design",
            "--",
            p,
            "2x",
            "gravity",
            "0",
            "9.81",
            "--confirm",
            "71005",
            (LESSONS / "trial.json").resolve(),
        ],
    )
    invoke("locked", ["task", "design", "--", p, "2x", "locked", "0", "0"], True)
    invoke("draft", ["task", "author", "--", "draft", p, "单摆半周期与60°反例", lesson])
    for name, file in (
        ("preview", "teacher.html"),
        ("student", "student.html"),
        ("adopt", "unapproved.html"),
    ):
        invoke(
            "unapproved" if name == "adopt" else name,
            ["task", "author", "--", name, p, lesson, (LESSONS / file).resolve()],
            name == "adopt",
        )
    invoke("coincidence", ["task", "coincidence"])
    invoke("feedback", ["task", "feedback", "--", "off"])
    invoke("assets", ["task", "assets", "--", "test"])
    invoke("field", ["task", "field", "--", "--check-window"])
    invoke(
        "diagram",
        [
            "task",
            "diagram",
            "--",
            (BASE / "observations/QO-01/runs/QO-01.json").resolve(),
            "--check",
            "--check-window",
        ],
    )
    clean()
    for k in outputs:
        shutil.copytree(tree / "dist" / k, LESSONS / k)


def main():
    if len(sys.argv) == 4 and sys.argv[2] == "--record-from":
        collect(Path(sys.argv[3]).resolve())
    else:
        require(sys.argv[1:] == [REV], "expected REV [--record-from CLEAN_CHECKOUT]")
    require(
        sources("model", "protocol") == MODEL
        and sources("model", "protocol", "app", "view") == APP,
        "candidate dependencies",
    )
    subprocess.run(
        [
            "git",
            "diff",
            "--quiet",
            REV,
            "--",
            "model",
            "protocol",
            "tools/field.py",
            "tools/diagram.py",
            "tools/assets.py",
            "tools/asset_checks.py",
            "app/examples/diagram.rs",
        ],
        check=True,
    )
    for check in [design, coincidence, author, feedback, instruments, assets, field]:
        check()


if __name__ == "__main__":
    main()
