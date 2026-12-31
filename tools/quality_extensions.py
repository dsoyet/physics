"""Recompute the offline extension receipts for the q04 candidate.

Run uv run --no-project python -B tools/quality_extensions.py REV.
By default read local evidence. --record runs the local suites including loopback.
Run identifiers in the older lesson/audio *inputs* identify recipes only.
Only the outputs from this round and current candidate assertions are scored.
"""

import hashlib
import io
import json
import math
import re
import subprocess
import sys
import zipfile
from pathlib import Path

from scope import labs

ROOT = Path("dist/quality/q04")
# Earlier logs predate embedded source receipts. Keep their pinned hashes.
LEGACY = "23ccf109748ca97b6c71e77e359ebafc333b8580"
REV = sys.argv[1] if len(sys.argv) > 1 else ""
if not re.fullmatch(r"[a-f0-9]{40}", REV):
    raise ValueError("use full candidate SHA")
BASE = ROOT / REV
EXT = ROOT / "extended" if REV == LEGACY else BASE / "extended"
if REV == LEGACY:
    MODEL = "d9d0838ee25b3f98ba177ce5dbe265f77e19e9655b7b4cc0455132df0917298e"
    APP = "07cb068040b52ec1fa6f6848ab31948ab35fb366d96aaa27f42d1c52bd2d52e8"
elif sys.argv[2:] != ["--record"]:
    MODEL, APP = json.loads((EXT / "sources.json").read_bytes())


def require(ok, message):
    if not ok:
        raise ValueError(message)


def sources(*crates):
    # Verify the recorded inputs even when HEAD later acquired driver-only
    # updates. The content is taken from the named commit, not the worktree.
    paths = ["Cargo.toml", "Cargo.lock"]
    for crate in crates:
        paths.extend([crate + "/Cargo.toml", crate + "/src"])
        if subprocess.check_output(
            ["git", "ls-tree", REV, crate + "/examples"], timeout=8
        ):
            paths.append(crate + "/examples")
    archive = subprocess.check_output(
        ["git", "archive", "--format=zip", REV, "--", *paths], timeout=30
    )
    digest = hashlib.sha256()
    with zipfile.ZipFile(io.BytesIO(archive)) as source:
        for name in sorted(source.namelist()):
            if name not in paths and not name.endswith(
                (".rs", ".bin", ".wgsl", ".java")
            ):
                continue
            raw = source.read(name)
            if not name.endswith(".bin"):
                raw = raw.replace(b"\r\n", b"\n")
            digest.update(name.encode() + b"\0" + hashlib.sha256(raw).digest())
    return digest.hexdigest()


class Proof:
    def __init__(self):
        self.files = {}
        self.commands = ["cargo test --locked --workspace"]
        from quality_scope import workspace_evidence

        for path in workspace_evidence(BASE):
            self.log = self.text(path)
        require(
            "FAILED" not in self.log and self.log.count("0 failed") >= 4, "workspace"
        )

    def text(self, path):
        raw = path.read_bytes()
        self.files[path.as_posix()] = hashlib.sha256(raw).hexdigest()
        return raw.decode("utf8")

    def read(self, path):
        return json.loads(self.text(path))

    def inputs(self, name):
        root = BASE if name == "mentor-lag" else EXT
        log = self.text(root / f"{name}.log")
        require(
            log.startswith("task: [" + name + "] cargo run --locked")
            and "Running " in log
            and "error:" not in log
            and "panicked" not in log,
            name,
        )
        self.commands.append(log.splitlines()[0].split("] ", 1)[1])
        return root / name

    def tests(self, *names):
        for name in names:
            require(
                self.log.count("::" + name + " ... ok") == 1,
                "missing assertion " + name,
            )
        return len(names)

    def emit(self, num, source, positive, refusal, fallback, basis=None, gap=None):
        key = f"EXT-{num:02}"
        required = self.read(ROOT / "scope.json")["tasks"][key]
        require(required[1:] == ["positive", "refusal", "fallback"], "frozen clauses")
        records = {}
        for name, row in zip(
            required, [basis, positive, refusal, fallback], strict=True
        ):
            if row:
                actual, expected, note = row
                require(actual == expected, key + " " + note)
                records[name] = {
                    "actual": actual,
                    "expected": expected,
                    "reference": note,
                    "tolerance": 0,
                    "unit": "1",
                    "source": source,
                }
        require(bool(gap) == (len(records) != 4), "incomplete without gap")
        data = {
            "id": key,
            "revision": REV,
            "command": self.commands,
            "input": source,
            "observations": records,
            "files": self.files,
            "gap": gap,
            "source_sha256": {"model_protocol": MODEL, "app_view_model_protocol": APP},
        }
        path = BASE / "checks" / (key + ".json")
        if path.exists():
            require(
                json.loads(path.read_bytes()) == data,
                key + " changed, retain prior evidence",
            )
        else:
            with path.open("x", encoding="utf8") as file:
                json.dump(data, file, ensure_ascii=False, indent=2, allow_nan=False)
                file.write("\n")
        print(key, source, gap or "all offline criteria verified")


def controller():
    p = Proof()
    extra = p.text(BASE / "extension-input.log")
    p.commands.append(
        "cargo test --locked -p app --lib -- dual_tests readout_tests --nocapture"
    )
    require("9 passed; 0 failed" in extra, "input suite")
    tests = [
        "two_sources_match_either_controller_in_sequence",
        "simultaneous_claims_create_exactly_one_branch",
        "paired_zoom_rolls_back_and_one_stick_reproduces_the_committed_scale",
        "tracking_loss_drops_its_preview_and_requires_neutral_before_regrab",
        "lone_controller_receives_visible_cancellation_and_recovers",
    ]
    require(
        all(extra.count(n + " ... ok") == 1 for n in tests), "dual control repetition"
    )
    p.emit(
        1,
        "host controller samples",
        (
            p.tests(tests[0]),
            1,
            "WAV-01 four paths assert identical two-source positions, three samples and final field",
        ),
        (
            p.tests(tests[1]),
            1,
            "same source claimed twice, single branch from original tick",
        ),
        (p.tests(*tests[3:]), 2, "tracking loss and neutral rearm, either controller"),
        (
            p.tests(tests[2]),
            1,
            "two-hand zoom rollback and one-stick equivalent, immutable run",
        ),
    )
    p.tests(
        "photon_count_and_threshold_during_playback",
        "photon_count_and_threshold_from_review_cursor",
        "threshold",
    )
    pairs = {}
    for review, click, tick, cells, totals in re.findall(
        r"QO-01 review=(\w+) threshold=(\w+) tick=(\d+) cells=(\[[^\]]+\]) totals=(\[[^\]]+\])",
        extra,
    ):
        row = (review, click)
        bins = json.loads(cells)
        a, b, c = bins
        require(
            row not in pairs and min(bins) > 0 and sum(bins) == int(tick),
            "threshold trials",
        )
        gains = 1 if click == "true" else 2
        require(json.loads(totals) == [gains * a + b, gains * c + b], "click counts")
        pairs[row] = bins
    require(
        len(pairs) == 4 and pairs["false", "true"] == pairs["false", "false"],
        "threshold prefix",
    )
    p.emit(
        30,
        "host QO-01 live and cursor controls",
        (sum(pairs["false", "true"]), 960, "joint events in first playing prefix"),
        (
            pairs["false", "true"][1],
            pairs["false", "false"][1],
            "detector change cannot alter coincidences",
        ),
        (
            sum(k[0] == "true" for k in pairs),
            2,
            "two directions from the selected review cursor",
        ),
        (
            len(pairs),
            4,
            "recount both ports, both readout modes and both cursor states",
        ),
    )


def sonify():
    p = Proof()
    d = p.inputs("sonify")
    p.tests("mute_pause_seek")
    report = p.read(d / "report.json")
    require(not report["pcm_on_disk"], "unexpected sound file")
    cases = [
        ("ports", "dist/paths/runs/QO-01.json"),
        ("receding", "dist/paths/runs/REL-03.json"),
        ("approaching", "dist/fork-skylab/REL-03/near/runs/REL-03.json"),
    ]
    quiet = captioned = 0
    for row, (name, src) in zip(report["records"], cases, strict=True):
        run = p.read(Path(src))
        if isinstance(run, list):
            schema, (code, tick, count, rev), _ = run
            require(schema == "comparison@1" and rev == 0, "audio input version")
            run = p.read(Path(src).with_name(f"REL-03-{code}-{tick}-{count}.json"))
        timeline = p.read(d / name / "timeline.json")
        captions = p.text(d / name / "captions.vtt")
        marks = p.text(d / name / "markers.svg")
        require(
            timeline["run_id"] == row["run"] == run["run_id"]
            and timeline["model"] == row["model"] == run["model"]
            and timeline["end"] == run["tick"] == row["last"]
            and not timeline["pcm"]
            and row["silent_pause_seek_mute"]
            and row["unchanged_archive"]
            and row["post_seek_matches_fresh"],
            "audio identity",
        )
        windows = timeline["windows"]
        require(
            len(windows) == 39 and windows[-1]["ticks"] == [21, run["tick"]],
            "merged prefix",
        )
        for j, w in enumerate(windows):
            require(
                w["window_ms"] == [j * 50, (j + 1) * 50]
                and not w["pcm"]
                and w["label"] in captions
                and w["label"] in marks,
                "silent marker",
            )
            captioned += 1
            quiet += w["mode"] in ("pause", "seek", "mute")
            if name == "ports":
                counts = w["ports"]
                expected = 0 if w["mode"] == "seek" else w["ticks"][1] - w["ticks"][0]
                require(
                    counts["C"] + counts["D"] - counts["coincidences"] == expected,
                    "port count",
                )
            else:
                beta = run["params"][0]
                freq = 440 * math.sqrt((1 - beta) / (1 + beta))
                require(
                    abs(w["mapped_Hz"] - freq) < 1e-8
                    and abs(row["crossings_Hz"] - freq) <= 1 / 1.6,
                    "tone mapping",
                )
        if name == "ports":
            separate = [sum(w["ports"][port] for w in windows[:32]) for port in "CD"]
            require(
                separate == row["isolated_CD"]
                and min(separate) > 0
                and row["listener_reversal"]
                and row["pan"][0] < 0 < row["pan"][1],
                "port reversal",
            )
    p.emit(
        6,
        "offline stereo and captions only",
        (row["crossings_Hz"], 880, "approaching Doppler ratio from 32 blocks"),
        (
            quiet,
            12,
            "pause, mute, forward and reverse seek without catch-up per timeline",
        ),
        (captioned, 117, "captions and visible markers with no audio output"),
        gap="Offline mapping checked. Headset playback and in-app port sound integration unverified.",
    )


def proposals():
    p = Proof()
    d = p.inputs("proposals")
    p.tests(
        "ait02_idempotent_effects",
        "ait03_whitelist",
        "ait04_stale_and_revoke",
        "mentor_preview_cancel_switch",
    )
    report = p.read(d / "report.json")
    gate = report["AIT-01"]["events"]
    require(
        [g["id"] for g in gate] == [f"s{i}" for i in range(1, 22, 2)]
        and all(g["negative"] for g in gate)
        and abs((gate[-1]["value"] - gate[0]["value"]) / 10 - 2.152875) < 0.010,
        "ten periods",
    )
    controls = report["AIT-03"]
    require(
        controls["parent_unchanged"]
        and controls["child"] == 2
        and len(controls["accepted_actions"]) == 5
        and "2.452500" in controls["accepted_actions"][-1]
        and "只读回看" in controls["accepted_actions"][3]
        and "高亮" in controls["accepted_actions"][2],
        "branch preview",
    )
    scan = p.read(d / "scan.json")
    grid = report["EXT-11"]
    require(
        scan["delays_fs"] == [-80, -40, 0, 40, 80]
        and scan["trials"] == 256
        and scan["counts"][3:] == [None, None]
        and scan["counts"][2][1] == 0
        and all(sum(v) == 256 for v in scan["counts"][:3])
        and grid["source_unchanged"]
        and grid["interrupted"]
        and "1280" in grid["preview"]
        and "可驳回" in grid["preview"],
        "sweep budget",
    )
    p.emit(
        11,
        "local typed proposals, simulated adapter",
        (
            controls["new_runs_after_duplicate"],
            1,
            "duplicate confirmation returns original branch",
        ),
        (
            len(controls["rejected"]) + grid["rejected"],
            12,
            "invalid actions and invalid sweeps rejected",
        ),
        (
            scan["counts"].count(None),
            2,
            "interrupted sweep retains missing results, including distinct measured zero",
        ),
        (
            len(controls["accepted_actions"]) + 1,
            6,
            "ask, explain, marker, replay preview, branch and sweep",
        ),
    )


def tutor():
    p = Proof()
    lag = p.read(p.inputs("mentor-lag") / "report.json")
    stale = lag["stale"]
    network = p.read(p.inputs("proposals") / "report.json")["AIT-04_06"]
    # TCP may accept a write before noticing a peer close. In either race the
    # application checks that every one of the next 24 frames is unchanged.
    # An independent protocol exercise must both revoke and discard a reply.
    require(
        type(stale["late_sent"]) is bool
        and stale["closed_or_discarded"] is True
        and "证据不足" in stale["next"]
        and "WAV-01" in stale["next"]
        and "MEC-01" not in stale["next"]
        and stale["frames_checked"] == 24
        and network["denied_before_connect"] == 2
        and network["hint_and_derivation_selection_equal"]
        and network["discarded_late"] == 1
        and network["canceled_connection"] == 1,
        "revoke or stale reply",
    )
    p.tests("ait04_stale_and_revoke", "ait06_07_filtered_and_mock", "migration")
    p.commands.append("task quality-observations -- " + REV)
    linked = locked = 0
    for key in labs:
        host = p.read(BASE / "observations" / key / "host.json")
        require(
            host["id"] == host["actual"] == key and host["revision"] == REV,
            "foreign tutor",
        )
        raw = host["capture"]
        hidden = "".join(raw["hidden"])
        require("未选样本" in hidden and "#s" not in hidden, "empty evidence")
        hint = "".join(raw["hint"])
        require(
            key in hint and "本地引用" in hint and "推导" in hint and "讲解" in hint,
            "hint",
        )
        if key == "MEC-01":
            sample = json.loads(raw["b"])["samples"]["rows"][0]
            require(
                "方向相反" in hint
                and "含半周期" in hint
                and f"tick {sample['tick']}" in hint,
                "gates",
            )
            locked += "答案已隐藏" in hidden
        else:
            seq = 2 if key == "QO-06" else 1
            snap = raw["restored"]["samples"][seq - 1]
            t = snap["tick"]
            cite = next(
                x for x in raw["hint"] if x.startswith(f"#s{seq}.") and "tick " in x
            )
            label, channel, reading, clock = re.split(r"\s{2,}", cite)
            value, unit = reading.split(" ", 1)
            tick = clock.removeprefix("tick ")
            name, expected, u = snap["readings"][int(label.split(".")[1])]
            require(
                (name, u, t) == (channel, unit, int(tick))
                and math.isclose(float(value), expected, rel_tol=5.1e-6)
                and f"A 缺少第 {t} 步" in "".join(raw["feedback"])
                and raw["question"] in hint,
                "sample link " + key,
            )
            locked += "答案已隐藏" in raw["locked"]
        linked += 1
    p.emit(
        10,
        "offline evidence and synthetic loopback, no model",
        (
            linked,
            96,
            "all quoted channels and sample clocks match the corresponding export",
        ),
        (
            network["denied_before_connect"],
            2,
            "locked and unauthorized attempts stopped before connection",
        ),
        (locked, 96, "hidden answer unavailable to local tutor"),
        (
            stale["frames_checked"],
            24,
            "stale write accepted, all 24 frames retained the new selection, protocol discarded reply"
            if stale["late_sent"]
            else "app canceled before stale send, separate protocol test discarded late reply",
        ),
    )


def workshop():
    p = Proof()
    d = p.inputs("workshop")
    p.tests("two_station_replay", "incompatible_lesson_is_only_bounded_text")
    original, lesson, student, audit = [
        p.read(d / (name + ".json"))
        for name in ("original", "lesson", "student", "audit")
    ]
    require(
        lesson["version"]
        == student["version"]
        == audit["version"]
        != original["version"],
        "lesson versions",
    )
    edits = sum(
        lesson["cards"][0][k] != original["cards"][0][k]
        for k in ["range", "hint", "min_samples", "prompt", "rubric"]
    )
    ids = set()
    hidden = transfers = layers = 0
    for i, (teacher, card, note) in enumerate(
        zip(lesson["cards"], student["cards"], audit["lessons"], strict=True)
    ):
        response = p.read(d / f"response-{i + 1}.json")
        result = p.read(d / f"review-{i + 1}.json")
        review = result["review"]
        student_frame = card["frame"]
        require(
            teacher["answer"] not in str(student)
            and "answer" not in card
            and not student_frame["samples"]
            and teacher["frame"]["run_id"] == student_frame["run_id"]
            and teacher["frame"]["tick"] == student_frame["tick"]
            and teacher["frame"]["model"] == student_frame["model"],
            "student leak",
        )
        if i < 2:
            require(student_frame["run_id"] == audit["source_runs"][i], "pinned frame")
        else:
            require(
                card["transfer"]
                and card["hint"] is None
                and student_frame["params"][6] == 500
                and student["cards"][1]["frame"]["params"][6] == 600,
                "changed wavelength",
            )
            transfers += 1
        hidden += 1
        require(
            response["task"] == card
            and response["first"] == review["first"] == 1
            and response["revisions"] == review["revised"] == [-1]
            and response["version"] == lesson["version"] == review["version"]
            and response["evidence"] == review["measurements"]
            and review["answer"] == teacher["answer"]
            and review["criterion"] == teacher["rubric"]
            and review["review"] == "待教师评阅"
            and response["explanation"] == review["explanation"]
            and note["unchanged_layers"],
            "submission",
        )
        shown = "".join(note["turns"])
        require(
            all(k in shown for k in ("直观", "定量", "进阶"))
            and teacher["answer"] not in shown,
            "layer change",
        )
        layers += 1
        require(
            len({x["setting"] for x in response["evidence"]}) >= card["minimum"],
            "insufficient evidence",
        )
        for x, r, ref in zip(
            response["evidence"],
            result["submission"]["evidence"],
            review["sample_ids"],
            strict=True,
        ):
            sample = r["samples"][0]
            require(
                ref == f"{x['run']}.{x['seq']}"
                and ref not in ids
                and r["run_id"] == x["run"]
                and r["parent"] == [student_frame["run_id"], student_frame["tick"]]
                and r["tick"] == sample["tick"] == x["tick"]
                and r["seed"] == student_frame["seed"]
                and r["params"][card["variable"]] == x["setting"]
                and card["range"][0] <= x["setting"] <= card["range"][1]
                and [x["channel"], x["value"], x["unit"]] in sample["readings"],
                "sample " + ref,
            )
            ids.add(ref)
    p.emit(
        17,
        "offline student rehearsal",
        (layers, 3, "layer changes preserve predictions and samples"),
        (transfers, 1, "parameter transfer without the worked hint"),
        None,
        gap="No hidden changed-gravity transfer under three levels. Teaching outcome untested.",
    )
    p.emit(
        18,
        "local manual lesson authoring",
        (
            edits,
            5,
            "scope, prompt, unlock count, hint and rubric changed without changing inputs",
        ),
        (hidden, 3, "answers removed from student preview"),
        (
            len(set(audit["source_runs"])),
            2,
            "two distinct local archives reopened without AI",
        ),
        (
            len(lesson["cards"]),
            3,
            "two stations and one transfer task in revised course",
        ),
    )
    p.emit(
        19,
        "offline load, student submission and review",
        (len(ids), 7, "independent sample IDs and matching measurement values"),
        (p.tests("two_station_replay"), 1, "reject changed sample and early answer"),
        (
            p.tests("incompatible_lesson_is_only_bounded_text"),
            1,
            "incompatible version read-only",
        ),
        (transfers, 1, "500 nm repeat with no step-by-step hint"),
    )


def hom():
    p = Proof()
    d = p.inputs("hom-lesson")
    p.tests("hom_grade", "hom_counts_are_not_ratios")
    reviews = p.read(d / "review.json")
    scores = locked = 0
    seeds = []
    for label, record in zip(("A", "B", "A2"), reviews, strict=True):
        steps = [p.read(d / label / "teacher" / f"{n:03}.json") for n in range(13)]
        for n, state in enumerate(steps):
            page = p.read(d / label / "student" / f"{n:03}.json")
            require(
                state["page"] == page
                and bool(page.get("locked")) == (n >= 6)
                and bool(page.get("model_after_lock")) == (n >= 6)
                and bool(page.get("revealed")) == (n >= 11),
                "premature reveal",
            )
        require(
            all(item["state"] == "待补证" for item in steps[0]["rubric"]["items"]),
            "missing evidence",
        )
        locked += 1
        seeds.append(steps[-1]["journal"]["rig"]["seed"])
        require(
            page["cell"] == 11
            and page["revealed"] == record["revealed"]
            and page["calibration"] == record["polarimeter"]
            and len(page["scan"]) == 61,
            "diagnostics",
        )
        require([r["setting_deg"] for r in page["control"]] == [0, 90], "polarization")
        for case, (ratio, fraction) in zip(
            page["control"], page["claimed"], strict=True
        ):
            require(
                case["nominal_fs"] == 0
                and sum(case["bins"]) == case["n"] == 4096
                and fraction == [case["bins"][1], case["n"]]
                and abs(fraction[0] / fraction[1] - ratio) < 1e-9,
                "bad denominator",
            )
        for n in [1, 2]:
            grade = record[f"v{n}"]
            require(
                grade["rubric"] == n
                and grade["teacher"] is None
                and [item["points"] for item in grade["items"]] == [1, 1, 1, None]
                and grade["items"][3]["state"] == "待教师复核",
                "manual score fabricated",
            )
        scores += sum(o["points"] for o in record["v2"]["items"][:3])
    require(
        seeds[0] != seeds[2]
        and reviews[0]["scan_selected"] != reviews[2]["scan_selected"],
        "missing reseed",
    )
    p.emit(
        20,
        "HOM deterministic grade only",
        (scores, 9, "three deterministic criteria across both faults and a replay"),
        (locked, 3, "locked before explanation and missing evidence remains pending"),
        (len(seeds), 3, "teacher item left for manual assessment"),
        gap="No actual teacher review of the fourth criterion.",
    )


def classroom():
    p = Proof()
    d = p.inputs("classroom")
    p.tests("handover_and_rejoin")
    a, b, log, run, offline, after, report = [
        p.read(d / (name + ".json"))
        for name in ("a", "b", "room", "class-run", "offline", "after", "report")
    ]
    require(
        a["log"] == b["log"] == log
        and a["seat"] == 0
        and b["seat"] == 1
        and a["notes"] != b["notes"]
        and all(z["notes"] and z["notes"][0][-1] not in str(log) for z in [a, b]),
        "private notes",
    )
    actual = []
    for i, step in enumerate(log["steps"], 1):
        event = step["accepted"]
        require(
            event["revision"] == event["command"]["seq"] == i
            and event["command"]["revision"] == i - 1,
            "stale command",
        )
        actual.append([i, event["seat"], event["tick"]])
        values = [x[1] for x in step["samples"]]
        require(
            sum(values[:3]) == event["tick"]
            and (not event["tick"] or values[3] == values[1] / event["tick"]),
            "incorrect counts",
        )
    require(
        actual == report["sequence_revision_seat_tick"]
        and report["parallel_edits"] == 2
        and report["accepted_at_transfer"] == 1
        and report["rejected_replay"]
        and report["tampered_and_stale_rejected"],
        "transfer conflict",
    )
    require(
        [s["readings"][:4] for s in run["samples"]]
        == [log["steps"][j]["samples"] for j in (3, 4)],
        "two displays",
    )
    for copy, book, tick in [(offline, a, 777), (after, b, 1400)]:
        require(
            copy["session"] == log["session"]
            and copy["steps"][0]["accepted"]["tick"] == tick
            and [copy["revision"], copy["initial"]["run_id"]] in book["forks"]
            and copy["initial"]["run_id"] != run["run_id"],
            "local fork",
        )
    for n in (23, 24):
        p.emit(
            n,
            "two TCP clients on one host",
            (len(actual), 6, "same accepted sequence on both clients"),
            (report["accepted_at_transfer"], 1, "only the active edit accepted"),
            (
                after["steps"][0]["accepted"]["tick"]
                if n == 23
                else offline["steps"][0]["accepted"]["tick"],
                1400 if n == 23 else 777,
                "separate retained single-user run",
            ),
            gap="Loopback protocol only. No real multi-device exercise.",
        )


def record():
    require(REV != LEGACY and not EXT.exists(), "preserve earlier evidence")

    def check_source():
        head = subprocess.check_output(
            ["git", "rev-parse", "HEAD"], text=True, timeout=10
        ).strip()
        require(head == REV, "use the named checkout for recording")
        subprocess.run(
            [
                "git",
                "diff",
                "--quiet",
                REV,
                "--",
                "app",
                "model",
                "protocol",
                "view",
                "Cargo.lock",
                "Cargo.toml",
            ],
            check=True,
            timeout=10,
        )

    check_source()
    EXT.mkdir()
    with (BASE / "extension-input.log").open("xb") as log:
        subprocess.run(
            [
                "cargo",
                "test",
                "--locked",
                "-p",
                "app",
                "--lib",
                "--",
                "dual_tests",
                "readout_tests",
                "--nocapture",
            ],
            stdout=log,
            stderr=subprocess.STDOUT,
            check=True,
            timeout=180,
        )
    for name, mode in [
        ("sonify", "check"),
        ("workshop", "demo"),
        ("classroom", "check"),
        ("hom-lesson", "demo"),
        ("proposals", "check"),
    ]:
        with (EXT / f"{name}.log").open("xb") as log:
            subprocess.run(
                ["task", name, "--", mode, (EXT / name).as_posix()],
                stdout=log,
                stderr=subprocess.STDOUT,
                check=True,
                timeout=180,
            )
    check_source()
    hashes = [sources("model", "protocol"), sources("model", "protocol", "app", "view")]
    (EXT / "sources.json").write_text(json.dumps(hashes), "utf8")
    return hashes


def main():
    global MODEL, APP
    if sys.argv[2:] == ["--record"]:
        MODEL, APP = record()
    else:
        require(sys.argv[1:] == [REV], "expected the recorded q04 candidate SHA")
    require(
        sources("model", "protocol") == MODEL
        and sources("model", "protocol", "app", "view") == APP,
        "candidate dependencies changed",
    )
    rows = json.loads((BASE / "tour/audit.json").read_bytes())
    require(
        [r["id"] for r in rows] == labs and all(r["revision"] == REV for r in rows),
        "candidate mismatch",
    )
    errors = []
    for group in (controller, sonify, tutor, proposals, workshop, hom, classroom):
        try:
            group()
        except (
            OSError,
            ValueError,
            TypeError,
            KeyError,
            IndexError,
            StopIteration,
        ) as exc:
            errors.append((group.__name__, str(exc)))
    require(not errors, str(errors))


if __name__ == "__main__":
    main()
