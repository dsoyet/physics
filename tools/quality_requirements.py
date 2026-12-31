"""Cross-check traceable SCI and deterministic AIT clauses for a packaged q04 run."""

import csv
import sys
from pathlib import Path

from quality import DIST, observed, read, require, sha, write
from quality_scope import freeze


def number(value, expected, why, unit="1", tolerance=0):
    return {
        "actual": value,
        "expected": expected,
        "reference": why,
        "unit": unit,
        "tolerance": tolerance,
        "source": "offline instruments and host validation",
    }


def run(revision):
    folder = DIST / revision
    scope = freeze()["requirements"]
    pins = {}

    def evidence(path):
        pins[path.as_posix()] = sha(path)
        return read(path)

    def publish(key, primary, **links):
        first, *codes = scope[key]
        require(set(links) == set(codes), "not all mappings covered " + key)
        results = {first: primary, **links}
        require(all(observed(o) for o in results.values()), key)
        data = {
            "id": key,
            "revision": revision,
            "observations": results,
            "files": pins,
            "input": "Synthetic instrument samples and controller/loopback tests",
            "command": f"task quality-requirements -- {revision}",
        }
        dest = folder / "checks" / (key + ".json")
        if dest.exists():
            require(read(dest) == data, "preserve earlier proof " + key)
        else:
            write(dest, data)
        print(key, primary["reference"])
        pins.clear()

    def detail(key):
        receipt = evidence(folder / "science" / (key + ".json"))
        require(receipt["revision"] == revision and receipt["id"] == key, key)
        require(observed(receipt["observations"]["counterexample"]), key)
        for name, digest in receipt["files"].items():
            require(sha(Path(name)) == digest, key)
            pins[name] = digest
        return receipt["detail"]

    from quality_scope import workspace_evidence

    logs = workspace_evidence(folder)
    logpath = logs[-1]
    log = logpath.read_text("utf8")
    require("FAILED" not in log and "0 failed" in log, "workspace")

    def test(name):
        for path in logs:
            pins[path.as_posix()] = sha(path)
        return number(log.count("::" + name + " ... ok"), 1, name)

    rows = evidence(folder / "pendulum/summary.json")["runs"]
    require(len(rows) == 7, "pendulum matrix")
    measured = []
    for row in rows:
        path = folder / "pendulum" / f"run-{row['run_id']}.csv"
        pins[path.as_posix()] = sha(path)
        with path.open(encoding="utf8") as source:
            events = list(csv.reader(source))[1:]
        require(
            len(events) == 21
            and all(
                e[5] == ("positive" if j % 2 else "negative")
                for j, e in enumerate(events)
            ),
            "direction",
        )
        period = (float(events[20][4]) - float(events[0][4])) / 10
        require(
            period == row["T_s"]
            and row["pause_restore_replay"] == "exact"
            and row["half_step"]["max_drift_j"] < row["max_drift_j"],
            "period / drift",
        )
        measured.append(period)
    refs = [1.003511, 1.076437, 1.419179, 1.522312, 2.007022, 2.152875]
    require(measured[5] > rows[5]["prediction_s"], "large-angle limit")
    m = evidence(folder / "observations/MEC-01/host.json")
    require(
        m["revision"] == revision and "半周期" in m["capture"]["opposite"],
        "wrong selection",
    )
    publish(
        "SCI-01",
        number(
            max(abs(x / y - 1) for x, y in zip(measured[:6], refs, strict=True)),
            0,
            "six nonlinear reference periods",
            tolerance=0.005,
        ),
        R01=number(
            measured[6] / measured[2], 2, "quarter gravity ratio", tolerance=0.01
        ),
        **{
            "EXT-29": test(
                "three_lengths_fit_the_gate_times_without_large_angle_or_mixed_gravity"
            )
        },
    )

    water, optics, quantum = [detail(k) for k in ("WAV-01", "OPT-01", "QM-01")]
    require(
        all(v["rejected_copy"] for v in (water, optics, quantum)), "negative controls"
    )
    w = water["measurements"]
    require(w["taps"] == 1280 and w["windows"][0]["ratio"] == 2, "water")
    dark = [
        r
        for r in optics["measurements"]
        if r["width_um"] == 50 and r["point"] < 1e-8 and r["mean"] > 0
    ]
    q = quantum["measurements"]
    require(
        dark
        and len(q) == 3
        and all(
            [t["count"] for t in r["prefixes"]] == [1, 64, 1024, 16384]
            and r["cdf_error"] <= r["cdf_limit"]
            for r in q
        ),
        "three stations",
    )
    publish(
        "SCI-02",
        number(max(r["cdf_error"] for r in q), 0, "fixed prefix CDF", tolerance=0.016),
        W01=number(w["windows"][1]["ratio"], 0, "opposed sources", tolerance=1e-9),
        W02=number(
            dark[0]["mean"],
            dark[0]["reference_mean"],
            "finite pixel",
            tolerance=dark[0]["integration_limit"],
        ),
        W03=number(q[-1]["visibility"], 0, "orthogonal tags", tolerance=0.001),
        W04=test("three_stations_preserve_clocks_prefixes_and_segmented_exports"),
    )

    for key, req, task, n in [
        ("EM-01", "SCI-03", "M04a", 67),
        ("REL-01", "SCI-05", "M04c", 188),
        ("AST-01", "SCI-06", "M04d", 27),
    ]:
        checks = detail(key)["checks"]
        require(all(c.get("passed", c.get("ok")) for c in checks), key)
        primary = number(len(checks), n, key + " benchmark assertions")
        if key == "EM-01":
            index = {c["test"]: c for c in checks}
            require(
                all(
                    f"{profile} {half} refinement" in index
                    for profile in ("forward", "south", "leads", "fast")
                    for half in ("entry", "exit")
                ),
                key,
            )
            linked = number(
                index["centre voltage"]["value"], 0, "moving through centre", "V", 1e-10
            )
        else:
            index = {c["quantity"]: c for c in checks if "quantity" in c}
            name = "A ratio" if key == "AST-01" else "β=-0.6 cam=-1 event 0 站台反射"
            item = index[name]
            linked = number(
                item["actual"],
                item["reference"],
                name,
                item["unit"],
                item["absolute_limit"],
            )
        publish(req, primary, **{task: linked})

    hom = detail("QO-01")
    h = hom["measurements"]
    require(
        hom["rejected_copy"] and h["points"] == 183 and h["pairs"] == 749568, "HOM grid"
    )
    publish(
        "SCI-04",
        number(
            h["theoretical_FWHM_fs"], h["reference_fs"], "half-depth width", "fs", 1
        ),
        M04b=number(h["pairs"], 183 * 4096, "joint trials"),
        **{"EXT-30": test("photon_count_and_threshold_during_playback")},
    )

    def fixture():
        report = folder / "extended/proposals/report.json"
        if (
            not report.exists()
            and revision == "23ccf109748ca97b6c71e77e359ebafc333b8580"
        ):
            report = DIST / "extended/proposals/report.json"
        data = evidence(report)
        checked = evidence(folder / "checks/EXT-11.json")
        require(
            checked["revision"] == revision
            and all(sha(Path(k)) == v for k, v in checked["files"].items()),
            "fixture provenance",
        )
        return data

    actions = fixture()["AIT-03"]
    require(
        actions["parent_unchanged"] and "2.452500" in actions["accepted_actions"][-1],
        "preview",
    )
    publish(
        "AIT-02",
        number(actions["new_runs_after_duplicate"], 1, "duplicate confirmation"),
        A02=test("ait02_idempotent_effects"),
    )
    data = fixture()
    require(
        data["EXT-11"]["rejected"] == 5 and all(data["AIT-03"]["rejected"]),
        "rejected actions",
    )
    publish(
        "AIT-03",
        number(len(data["AIT-03"]["rejected"]), 7, "malformed actions"),
        A02=test("ait03_whitelist"),
    )
    network = fixture()["AIT-04_06"]
    lag = evidence(folder / "mentor-lag/report.json")["stale"]
    require(
        lag["closed_or_discarded"]
        and lag["frames_checked"] > 0
        and "WAV-01" in lag["next"]
        and network["dropped_connection"]
        and network["canceled_connection"]
        and network["invalid_replies"] == 4,
        "stale client",
    )
    publish(
        "AIT-04",
        number(network["discarded_late"], 1, "late reply discarded"),
        A02=test("ait04_stale_and_revoke"),
        A03=number(lag["frames_checked"], 24, "selection changed during wait"),
    )
    net = fixture()["AIT-04_06"]
    selection = net["actual_received_selection"]
    require(
        set(selection)
        == {
            "controls",
            "experiment",
            "limit",
            "model",
            "question",
            "revision",
            "samples",
        }
        and net["hint_and_derivation_selection_equal"]
        and not selection["controls"]
        and selection["experiment"] == "OPT-01",
        "minimal wire payload",
    )
    publish(
        "AIT-06",
        number(net["denied_before_connect"], 2, "unauthorized connections withheld"),
        A01=test("ait06_07_filtered_and_mock"),
        A03=number(net["allowed_requests"], 9, "local HTTP fixture"),
        **{"EXT-16": number(len(selection["controls"]), 0, "no hidden controls")},
    )
    data = fixture()["AIT-07"]
    require(data["offline_replay_match"], "offline replay")
    publish(
        "AIT-07",
        number(
            data["tick_after"] - data["tick_before"], 240, "offline advance", "tick"
        ),
        A03=test("ait06_07_filtered_and_mock"),
        **{"EXT-09": test("ait04_stale_and_revoke")},
    )

    # The protocol exercises run without a service. Check the actual cited
    # crossing times and the unanswerable cases, not the presence of a reply.
    gates = fixture()["AIT-01"]
    marks = gates["events"]
    require(
        len(marks) == 11
        and all(
            row["id"] == f"s{2 * i + 1}"
            and row["unit"] == "s"
            and row["negative"] is True
            and (i == 0 or row["tick"] > marks[i - 1]["tick"])
            for i, row in enumerate(marks)
        ),
        "same-direction event sequence",
    )
    mean = (marks[-1]["value"] - marks[0]["value"]) / 10
    require(
        all(
            word in gates["opposite"]
            for word in ("#s1 负向", "#s2 正向", "半周期", "同向")
        )
        and "补选同向" in gates["single"]
        and "证据不足" in gates["prediction_only"]
        and all(word in gates["ten"] for word in ("#s1 ", "#s21 ", f"{mean:.6f} s")),
        "unverified timing conclusion",
    )
    late = evidence(folder / "mentor-lag/report.json")
    require(
        "半周期" in late["stale"]["opposite"] and "同向" in late["stale"]["opposite"],
        "host event feedback",
    )
    publish(
        "AIT-01",
        number(mean, measured[5], "negative crossings 1 and 21", "s", 1e-10),
        A01=test("ait01_direction_and_ten_period_window"),
        A03=number(
            gates["opposite"].count("半周期"),
            1,
            "rejected an opposite-direction period",
        ),
    )

    # Both ambiguity checks depend on the independent polarimeter exercise.
    # Older checkpoints without those measurements retain their original gaps.
    def calibration():
        d = evidence(folder / "checks/EXT-13.json")
        require(
            d["id"] == "EXT-13"
            and d["revision"] == revision
            and all(sha(Path(k)) == v for k, v in d["files"].items())
            and all(observed(v) for v in d["observations"].values()),
            "scan evidence",
        )
        return d["observations"]["refusal"]

    if (folder / "checks/EXT-13.json").exists():
        one, pair = fixture()["AIT-05"]
        require(
            one.startswith("#s1.")
            and "无法判过缝" in one
            and "统计" in one
            and pair.startswith("#s1.")
            and "一次未符合不能" in pair
            and "延迟" in pair
            and "校准偏振" in pair,
            "single-event inference",
        )
        report = evidence(folder / "mentor-lag/report.json")["quantum"]
        require(
            report["id"] == "QM-01" and "路径" in report["hint"], "host path feedback"
        )
        publish(
            "AIT-05",
            number(one.count("无法判过缝"), 1, "no invented path after one detection"),
            M04b=number(
                pair.count("一次未符合不能"), 1, "no unique diagnosis from one pair"
            ),
            A04=test("ait05_08_hom"),
            **{"EXT-13": calibration()},
        )

        failures = fixture()["AIT-08"]
        msg = failures["confounded"]
        require(
            "混杂" in msg
            and "只改时延" in msg
            and "重新采样" in msg
            and failures["stale_selection_rejected"] is True
            and "补选同向" in failures["insufficient"]
            and "均值" not in failures["insufficient"],
            "stale or insufficient evidence",
        )
        publish(
            "AIT-08",
            number(msg.count("混杂"), 1, "specific single-control follow-up"),
            A01=number(
                int(failures["stale_selection_rejected"]), 1, "reject stale selection"
            ),
            A03=test("ait04_stale_and_revoke"),
            A04=test("ait05_08_hom"),
            **{"EXT-13": calibration()},
        )


if __name__ == "__main__":
    run(sys.argv[1])
