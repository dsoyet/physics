# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Read-only checkpoint audit. Run uv run tools/ledger.py [--local].

The default needs the repository only. --local also checks the retained
evidence under dist/. Nothing is generated, installed, or sent to a headset.
This verifies consistency, not teaching quality or scientific completeness.
"""

import argparse
import hashlib
import json
import math
import re
import sys
import tomllib
import zipfile
from collections import Counter
from datetime import datetime
from pathlib import Path

BASE = "0150157b6c4f6eed2b81f32746f9da7aab3be545"
PLAN = "specs/planning/tasks.toml"
COLUMNS = ["入口", "交互", "科学", "可视化", "回放", "教学"]
RESULTS = {"通过", "失败", "未测", "待人工"}
MILESTONES = {f"{k}0{i}" for k in "WAT" for i in range(1, 4 if k == "T" else 5)} | {
    "M04a",
    "M04b",
    "M04c",
    "M04d",
}
MEC = "MEC-01"
DIST = Path("dist")


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def unique(pairs):
    d = {}
    for k, v in pairs:
        require(k not in d, "重复 ID 或字段 " + k)
        d[k] = v
    return d


def number(text):
    value = float(text)
    require(math.isfinite(value), "非有限值")
    return value


def decode(text):
    return json.loads(
        text, object_pairs_hook=unique, parse_float=number, parse_constant=number
    )


def read(path):
    return decode(Path(path).read_text("utf-8-sig"))


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def local_path(name):
    p = Path(name)
    require(p.resolve().is_relative_to(DIST.resolve()), "证据路径越界")
    return p


def index(rows, expected, name):
    result = unique((r["id"], r) for r in rows)
    require(result.keys() == set(expected), name + " 编号缺失或多余")
    return result


def same_ids(values, expected, label):
    require(
        isinstance(values, list)
        and len(set(values)) == len(values)
        and set(values) == set(expected),
        label + " 集合不符或重复",
    )


def plan(s):
    require(s["baseline"] == BASE, "基线不符")
    hashes = s["criteria"]["hashes"]
    for f in (
        PLAN,
        "specs/planning/FULL-ACP.md",
        "specs/acceptance/full.md",
        "specs/planning/capabilities.md",
        "specs/planning/coverage.md",
    ):
        # Baseline uses Git blob IDs. Normalise checkouts with CRLF.
        b = Path(f).read_bytes().replace(b"\r\n", b"\n")
        git_blob = hashlib.sha1(
            b"blob " + str(len(b)).encode() + b"\0" + b, usedforsecurity=False
        ).hexdigest()
        require(git_blob == hashes[f], "冻结规范变更 " + f)
    manifest = tomllib.loads(Path(PLAN).read_text("utf8"))
    tasks = unique((t["id"], t) for t in manifest["task"])
    labs = unique(
        (t["experiments"][0], t) for t in tasks.values() if t["kind"] == "experiment"
    )
    extensions = {k for k, t in tasks.items() if t["kind"] == "capability"}
    requirements = {k for t in tasks.values() for k in t["acceptance"]}
    counts = (
        len(tasks),
        len(labs),
        len(labs.keys() - {MEC}),
        len(extensions),
        len(requirements),
    )
    require(
        counts
        == (147, 96, 95, 36, 79)
        == tuple(
            manifest[k]
            for k in (
                "active_task_count",
                "experiment_count",
                "new_experiment_count",
                "capability_count",
                "requirement_count",
            )
        ),
        "分母错误",
    )
    domains = {k.split("-")[0] for k in labs}
    require(
        len(domains) == 12
        and labs.keys() == {f"{d}-{k:02}" for d in domains for k in range(1, 9)},
        "领域分母",
    )
    require(
        extensions == {f"EXT-{i:02}" for i in range(1, 37)}
        and len(MILESTONES) == 15
        and MILESTONES <= tasks.keys(),
        "扩展或里程碑",
    )
    require(s["history"].keys() == {f"P0{i}" for i in range(1, 6)}, "M01 历史")
    for name, expected in (
        ("tasks", tasks),
        ("labs", labs),
        ("extensions", extensions),
        ("requirements", requirements),
    ):
        require(s[name].keys() == set(expected), name + " 清单")
    for k, t in tasks.items():
        r = s["tasks"][k]
        require(
            all(t[f] == r[f] for f in ("title", "spec"))
            and r["status"] in manifest["allowed_status"],
            k + " 任务",
        )
        require(
            Path(t["spec"]).is_file() and r["evidence"] and r["next"],
            k + " 缺少证据指向",
        )
        for a, b in (
            ("after", "verify_after"),
            ("depends", "depends_on"),
            ("acceptance", "acceptance"),
        ):
            same_ids(r[a], t.get(b, []), k + " " + b)
    for group in ("extensions", "requirements"):
        for k, row in s[group].items():
            require(
                row["result"] in RESULTS
                and row["implementation"]
                and row["evidence"]
                and (row["gap"] or row["result"] == "通过"),
                k + " 缺少实施或判定",
            )
            if group == "requirements":
                same_ids(
                    row["tasks"],
                    [i for i, t in tasks.items() if k in t["acceptance"]],
                    k,
                )
            else:
                require(row["variant"], k + " 缺少适用构建")
    reps = s["representations"]
    require(len(reps) == len({v["name"] for v in reps}) == 15, "空间表达分母")
    for v in reps:
        require(
            v["ids"]
            and set(v["ids"]) <= labs.keys()
            and v["result"] in RESULTS
            and v["evidence"],
            "空间表达证据",
        )
    return labs


def check_lab(i, r, t):
    require(
        (r["task"], r["name"], r["entry"], r["family"])
        == (t["id"], t["title"], t["spec"], t["family"]),
        i + " 对应关系",
    )
    require(r["focus"] and Path(r["model"]).is_file(), i + " 无模型或判据")
    require(all(r.get(k) in RESULTS for k in [*COLUMNS, "设备"]), i + " 非法列结果")
    require(r["joint"] is all(r[k] == "通过" for k in COLUMNS), i + " 六列交集")
    sci = r["science"]
    if i == MEC:
        require(
            sci["runs"]
            and all(e["T_s"] > 0 and e["events"] >= 21 for e in sci["runs"]),
            "单摆同向事件",
        )
        return
    branch = r["branch"]
    require(
        sci["model"] == branch["revision"] == i + "@1"
        and branch["id"] == i
        and sci["run_id"] > 0
        and sci["seq"] > 0,
        i + " 过期模型或样本",
    )
    require(
        branch["run"] != branch["branch"]
        and 0 <= branch["cursor"] < branch["tick"] < branch["resume"],
        i + " 运行分支",
    )
    p = r["input"]
    require(
        len(p["old"]) == len(p["new"]) == len(p["units"])
        and sum(a != b for a, b in zip(p["old"], p["new"])) == 1,
        i + " 对照混杂",
    )
    require(
        sci["checks"] and r["teaching"]["insufficient"] and r["teaching"]["question"],
        i + " 缺少独立观测",
    )
    for c in sci["checks"]:
        error = abs(c["actual"] - c["expected"])
        require(
            c["unit"]
            and c["channel"]
            and c["absolute_limit"] >= 0
            and error == c["error"]
            and c["passed"] is (error <= c["absolute_limit"])
            and (r["科学"] != "通过" or c["passed"]),
            i + " 科学读数不符",
        )
    captures = r["offscreen"]
    require(
        len(captures) >= 2
        and len({c["tag"] for c in captures}) == len(captures)
        and all(re.fullmatch("[a-f0-9]{64}", c["png"]) for c in captures),
        i + " 帧引用",
    )
    readings = r["questSample"]
    require(
        len(readings) == 2 and readings[0]["run"] != readings[1]["run"], i + " 设备两态"
    )
    for j, row in enumerate(readings):
        require(
            row["samples"] == j
            and row["tick"] == j
            and row["parameter"] == p[("old", "new")[j]][0]
            and row["absolute_limit"] == abs(row["expected"]) * 1e-9
            and (
                not row["matched"]
                or abs(row["value"] - row["expected"]) <= row["absolute_limit"]
            ),
            i + " 设备读数",
        )


def verify(s, events, md, labs):
    require(
        s["sequence"] == len(events) > 0 and s["roots"] == s["agents"]["root"] == 1,
        "根会话或序号错误",
    )
    require(
        s["peak"]
        == s["agents"]["peakIncludingRoot"]
        <= len(set(s["agentIds"]))
        == s["agents"]["children"] + 1,
        "并行度",
    )
    start = prev = datetime.fromisoformat(s["startObserved"])
    for n, e in enumerate(events, 1):
        current = datetime.fromisoformat(e["time"])
        require(
            prev <= current
            and e["sequence"] == n
            and e["session"] == s["session"]
            and e["actor"]
            and e["event"]
            and re.fullmatch("[a-f0-9]{40}", e["code"]),
            f"事件 {n} 不连续",
        )
        prev = current
    last = events[-1]
    require(
        last["time"] == s["time"]
        and last["code"] == s["code"]
        and (prev - start).total_seconds() == s["usage"]["elapsedObservedSeconds"],
        "检查点时间或提交不符",
    )
    require(COLUMNS == s["columns"], "六列顺序")
    for i, t in labs.items():
        check_lab(i, s["labs"][i], t)
    passed = {k for k, t in s["tasks"].items() if t["status"] == "verified"}
    joint = {k for k, t in s["labs"].items() if t["joint"]}
    extensions = {k for k, v in s["extensions"].items() if v["result"] == "通过"}
    reqs = {k for k, v in s["requirements"].items() if v["result"] == "通过"}
    observed = {
        "verifiedTasks": passed,
        "verifiedMilestones": passed & MILESTONES,
        "verifiedExtensions": extensions,
        "verifiedRequirements": reqs,
        "completeLabs": joint,
    }
    columns = {k: sum(v[k] == "通过" for v in s["labs"].values()) for k in COLUMNS}
    for k, v in observed.items():
        same_ids(s["observations"][k], v, k)
        if "verified" in last:
            same_ids(last["verified"][k], v, "事件 " + k)
    require(passed.intersection(s["extensions"]) <= extensions, "已核验扩展含未通过项")
    require(
        all(row["task"] not in passed or row["joint"] for row in s["labs"].values()),
        "已核验实验缺六列交集",
    )
    require(
        s["columnsChecked"] == columns and last.get("columns", columns) == columns,
        "六列统计",
    )
    require(
        s["code"] in md
        and s["time"] in md
        and s["branch"] in md
        and s["startObserved"] in md,
        "摘要版本",
    )
    match = re.search(r"检查点\s*(\d+)", md)
    require(not match or int(match[1]) == len(events), "摘要检查点")
    for label, n, d in [
        ("任务", len(passed), 147),
        ("里程碑", len(passed & MILESTONES), 15),
        ("扩展", len(extensions), 36),
        ("原始编号", len(reqs), 79),
        ("六列交集", len(joint), 96),
        ("新增", len(joint - {MEC}), 95),
        *((k, v, 96) for k, v in columns.items()),
    ]:
        require(re.search(rf"{label}\s*{n}\s*/\s*{d}(?!\d)", md), "摘要计数 " + label)
    domains = Counter(i.split("-")[0] for i in joint)
    table = unique(
        (i, (task, marks.split()))
        for i, task, marks in re.findall(
            r"^\|\s*\[([A-Z]+-\d+)\]\([^)]+\)\s*·\s*(\S+)\s*\|[^|]+\|\s*([✓· ]+)\|",
            md,
            re.MULTILINE,
        )
    )
    require(table.keys() == labs.keys(), "摘要逐项表")
    for i, r in s["labs"].items():
        require(
            table[i] == (r["task"], ["✓" if r[k] == "通过" else "·" for k in COLUMNS]),
            i + " 摘要六列",
        )
    for domain in {i.split("-")[0] for i in labs}:
        require(
            re.search(
                rf"^###\s+{domain}\s+{domains[domain]}/8(?!\d)", md, re.MULTILINE
            ),
            domain + " 摘要",
        )
    results = unique(
        re.findall(
            r"^\|\s*([A-Z]+-\d{2})\s+[^|]*\|\s*(通过|未测|失败|待人工)\s*\|",
            md,
            re.MULTILINE,
        )
    )
    for group in ("requirements", "extensions"):
        for i, r in s[group].items():
            require(results.get(i) == r["result"], i + " 摘要判定")
    for v in s["representations"]:
        require(v["name"] in md, "摘要缺空间表达 " + v["name"])
    require(
        {"physics", "physics-test", "physics-plus"} <= s["builds"].keys(),
        "缺少主要构建",
    )
    for k, b in s["builds"].items():
        require(
            re.fullmatch("[a-f0-9]{40}", b["revision"])
            and re.fullmatch("[a-f0-9]{64}", b["sha256"])
            and b["catalog"] == 96
            and b["bytes"] > 0,
            k + " APK 元数据",
        )
        if k in ("physics", "physics-test", "physics-plus"):
            require(b["sha256"] in md, k + " 摘要 SHA-256")
    windows = s["performance"]
    require(
        len({p["folder"] for p in windows})
        == len({p["framesSHA"] for p in windows})
        == len(windows),
        "重复性能窗",
    )
    for w in windows:
        require(
            w["id"] in labs
            and w["profile"] in range(5)
            and w["hz"] > 0
            and len(w["ms"]) == 4,
            "性能配置",
        )
        f = w["hz"]
        require(
            w["app"]
            is (
                w["n"] >= 0.99 * 60 * f
                and w["ms"][1] <= 1200 / f
                and w["ms"][2] <= 1500 / f
            ),
            "应用窗口判断 " + w["id"],
        )
        if "sha256" in w:
            require(
                any(
                    Path(b["path"]).name == "physics.apk"
                    and b["sha256"] == w["sha256"]
                    and b["revision"].startswith(w.get("release", b["revision"]))
                    for b in s["builds"].values()
                ),
                "未关联普通包",
            )
    batch = s["quest"].get("final")
    if batch:
        require(
            batch["entered"] == len(labs)
            and batch["checked"] == 2 * (len(labs) - 1)
            and batch["matched"]
            == sum(
                row["matched"]
                for i, r in s["labs"].items()
                if i != MEC
                for row in r["questSample"]
            ),
            "最终设备样本计数",
        )
    return columns


def counterexamples(s, events, md, labs):
    """Corrupt only small in-memory copies of the checkpoint."""
    k = "MEC-02"
    r = s["labs"][k]
    c = r["science"]["checks"]
    bad_science = {
        **r["science"],
        "checks": [dict(c[0], actual=c[0]["actual"] + 1), *c[1:]],
    }
    for name, bad in (
        ("缺少入口", {key: value for key, value in r.items() if key != "入口"}),
        ("改坏读数", {**r, "science": bad_science}),
        ("过期证据", {**r, "branch": dict(r["branch"], revision="obsolete")}),
    ):
        try:
            verify(dict(s, labs={**s["labs"], k: bad}), events, md, labs)
        except ValueError:
            continue
        raise ValueError("未检出反例 " + name)
    try:
        decode('{"MEC-02":1,"MEC-02":2}')
    except ValueError:
        return
    raise ValueError("未检出重复 ID")


def packages(s, labs):
    for key, b in s["builds"].items():
        path = local_path(b["path"])
        require(
            path.stat().st_size == b["bytes"] and digest(path) == b["sha256"],
            key + " APK 摘要",
        )
        require(
            path.with_suffix(".build").read_text("utf8").splitlines()[0]
            == b["revision"],
            key + " 构建修订",
        )
        with zipfile.ZipFile(path) as z:
            require(
                z.namelist().count("assets/catalog.txt") == 1
                and z.read("assets/catalog.txt").decode().splitlines() == list(labs),
                key + " APK 目录",
            )


def build_id(s, folder, name):
    revision, sha = (folder / "build.txt").read_text("utf8").split()
    require(
        any(
            Path(b["path"]).name == name
            and (b["revision"], b["sha256"]) == (revision, sha)
            for b in s["builds"].values()
        ),
        folder.name + " 构建来源",
    )
    return revision, sha


def perf(s):
    import window

    def duration(w, name):
        metric = w["meta"][name + "_ms"]
        return list(metric["observed_ms"].values()) if metric["usable"] else None

    groups = Counter()
    for p in s["performance"]:
        folder = local_path(p["folder"])
        revision, sha = build_id(s, folder, "physics.apk")
        require(
            p.get("sha256", sha) == sha
            and revision.startswith(p.get("release", revision)),
            folder.name + " 性能错用版本",
        )
        w = window.analyze(folder)
        require(not w["invalid"], folder.name + " 性能窗无效 " + str(w["invalid"]))

        expected = {k: w[k] for k in ("id", "profile", "tick", "hz", "n")}
        expected.update(
            framesSHA=w["sha256"]["frames.csv"],
            ms=list(w["app"]["interval_ms"].values()),
            app=w["app"]["result"] == "通过",
            submittedHz=w["app"]["submissions_per_s"],
            predictedHz=w["prediction"]["hz_by_span"],
            cpuMs=duration(w, "cpu"),
            gpuMs=duration(w, "gpu"),
            stale=w["meta"]["stale"]["ratio"],
            dropped=w["meta"]["dropped"]["ratio"],
        )
        for k, x in expected.items():
            require(p[k] == x, folder.name + " " + k + " 与原始性能窗不符")
        groups[sha] += 1
    return dict(groups)


def pendulum(s):
    science = read(DIST / "science/summary.json")
    require(s["labs"][MEC]["science"] == science, "单摆摘要过期")
    for run in science["runs"]:
        r = read(DIST / "science" / f"run-{run['run_id']}.json")
        rows = r["samples"]["rows"]
        require(
            r["experiment"] == MEC
            and r["run_id"] == run["run_id"]
            and r["initial"] == run["initial"]
            and len(rows) == run["events"]
            and len(run["samples"]) == 11,
            "单摆档案",
        )
        times = [rows[i - 1] for i in run["samples"]]
        require(
            len({v["negative"] for v in times}) == 1
            and [v["sample_id"] for v in times] == list(range(1, 22, 2))
            and math.isclose(
                (times[-1]["time_s"] - times[0]["time_s"]) / 10,
                run["T_s"],
                rel_tol=1e-14,
            ),
            "单摆十周期",
        )


def host_runs(labs):
    hosts = {}
    for p in [
        DIST / "tour/audit.json",
        *DIST.glob("????????/audit.json"),
        *DIST.glob("???????/audit.json"),
        *(DIST / "tour").glob("audit-*.json"),
    ]:
        entries = read(p)
        if not isinstance(entries, list) or not entries:
            continue
        rows = index(entries, labs, p.name)
        require(
            all(
                r["revision"] == entries[0]["revision"] and r["returned"]
                for r in entries
            ),
            p.name + " 修订或返回",
        )
        hosts[digest(p)] = rows
    return hosts


def host(s, labs, hosts):
    import paths
    from reference import verify as recompute

    pendulum(s)
    expected = labs.keys() - {MEC}
    # A reference scan and a later UI-only rehearsal may have different
    # run IDs. Match exact stored run IDs rather than silently changing them.
    references = {}
    for path in [DIST / "tour/reference.json", *DIST.glob("???????/reference.json")]:
        report = read(path)
        entries = index(report["results"], expected, "主机科学")
        for i, r in entries.items():
            references[i, r["run_id"]] = report["revision"], r
    by_run = {
        (i, r["recipe"]["run_id"]): r
        for rows in hosts.values()
        for i, r in rows.items()
        if i != MEC
    }
    branches = {}
    for path in [DIST / "paths/review.json", *DIST.glob("*/paths/review.json")]:
        for i, r in index(read(path), expected, "主机回放").items():
            branches[i, r["run"]] = path.parent, r
    vis = read(DIST / "frames/visual.json")
    require(
        vis["audit_sha256"] in hosts and vis["reports"].keys() == labs.keys(),
        "离屏来源",
    )
    probes = 0
    for i in expected:
        r = s["labs"][i]
        sci = r["science"]
        key = (i, sci["run_id"])
        revision, ref = references[key]
        row = by_run[key]
        require(
            row["revision"] == revision and row["recipe"]["model"] == sci["model"],
            i + " 采样来源",
        )
        require(
            [v["params"] for v in row["states"]]
            == [r["input"]["old"], r["input"]["new"]]
            and row["recipe"]["units"] == r["input"]["units"],
            i + " 参数",
        )
        # Independent Python mechanics re-evaluate derived channels too.
        result = recompute(row)
        for name in (
            "tick",
            "model",
            "run_id",
            "mode",
            "time",
            "seed",
            "seq",
            "checks",
        ):
            require(sci[name] == ref[name] == result[name], i + " 主机复算 " + name)
        require(ref["passed"] == result["passed"], i + " 复算结论")
        probes += len(result["checks"])
        b = r["branch"]
        folder, review = branches[i, b["run"]]
        if folder == paths.root:
            require(paths.review(i) == review, i + " CSV 与复验摘要不符")
        trace = read(folder / f"{i}.json")
        a, child, resume = (trace[k] for k in ("a", "b", "resume"))
        require(
            trace["id"] == i
            and all(b[k] == v for k, v in review.items())
            and len(trace["keys"]) == b["actions"]
            and all(
                x["experiment"] == i and x["model"] == sci["model"]
                for x in (a, child, resume)
            )
            and a["run_id"] == b["run"] == resume["run_id"]
            and child["run_id"] == b["branch"]
            and child["parent"] == [b["run"], b["cursor"]]
            and resume["samples"][: len(a["samples"])] == a["samples"]
            and a["tick"] == b["tick"] == child["tick"]
            and resume["tick"] == b["resume"],
            i + " 回放来源",
        )
        tea = r["teaching"]
        require(
            tea["question"] == trace["question"]
            and tea["insufficient"] == trace["missing"]
            and tea["hint"] == trace["hint"],
            i + " 教学证据",
        )
        for pic in r["offscreen"]:
            tag = pic["tag"]
            require(tag in ("initial", "later", "changed"), i + " 离屏标签")
            mark = vis["reports"][i][tag]
            prefix = DIST / "frames" / f"{i}-{tag}"
            require(
                mark["png_sha256"] == pic["png"] == digest(prefix.with_suffix(".png"))
                and mark["data_sha256"] == digest(prefix.with_suffix(".json"))
                and mark["tick"] == pic["tick"]
                and mark["pixel"] == pic["ink"],
                i + " 离屏证据",
            )
    return probes


def headset(s, labs, hosts):
    readings = {}
    q = s["quest"]
    for label in ("first", "retry", "final"):
        if label not in q:
            continue
        stat = q[label]
        folder = local_path(stat["folder"])
        build, sha = build_id(s, folder, "physics-test.apk")
        t = read(folder / "tour.json")
        require(
            (build, sha) == (t["apk_revision"], t["apk_sha256"]), label + " 脚本档案"
        )
        source = hosts[t["host_sha256"]]
        require(t["host_revision"] == source[MEC]["revision"], label + " 主机来源")
        ids = t["returns"]
        require(
            len(ids) == stat["entered"]
            and len(set(ids)) == len(ids)
            and set(ids) <= labs.keys(),
            label + " 返回",
        )
        if label in ("first", "final"):
            require(ids == list(labs), label + " 路由不全")
        if label == "final":
            require(
                s["builds"]["physics-test"]["sha256"] == sha, "最终设备证据归属旧版"
            )
        raw = (folder / "session.log").read_text("utf8")
        require(re.findall(r"TOUR returned (\S+)", raw) == ids, label + " 目录日志")
        rows = [
            list(r)
            for r in re.findall(
                r"TOUR projection id=(\S+) run=(\d+) step=(\d+) tick=(\d+) value=(\S+) samples=(\d+) reading=Some\((.+?)\) geometry=(\d+)",
                raw,
            )
        ]
        require(
            rows == t["rows"]
            and [r[0] for r in rows] == [i for i in ids if i != MEC for _ in range(2)]
            and len(rows) == stat["checked"] == len(t["first_readings"]),
            label + " 双眼两态",
        )
        bad = []
        for n, (row, r) in enumerate(zip(rows, t["first_readings"])):
            i, run, step, tick, p, count, raw_value, geometry = row
            j = n % 2
            original = source[i]["states"][j]
            reading = decode("[" + raw_value[1:-1] + "]")
            ch, expected, unit = original["readings"][0]
            matched = (
                int(tick) == original["tick"]
                and float(p) == original["params"][0]
                and ch == reading[0]
                and unit == reading[2]
                and abs(expected - reading[1]) <= abs(expected) * 1e-9
            )
            require(
                (r["id"], r["run"], r["parameter"], r["tick"], r["samples"], r["step"])
                == (i, run, float(p), int(tick), int(count), int(step))
                and int(geometry) > 0
                and [r["channel"], r["value"], r["unit"]] == reading
                and matched == r["matched"]
                and r["expected"] == expected
                and r["absolute_limit"] == abs(expected) * 1e-9,
                i + " 投影读数",
            )
            if not matched:
                bad.append(r)
            if j == 0:
                readings[i] = []
            readings[i].append(r)
        require(
            stat["matched"] == len(rows) - len(bad) and stat.get("failed", bad) == bad,
            label + " 首次失败",
        )
        if "charts" in stat:
            marks = re.findall(
                r"TOUR chart id=(\S+) run=(\d+) tick=(\d+) marks=(\d+)", raw
            )
            require(
                len(marks) == stat["charts"]
                and [(i, r, t) for i, r, t, m in marks if int(m) > 0]
                == [(r[0], r[1], r[3]) for r in rows[1::2]],
                label + " 图表归属",
            )
        if "submitted" in stat:
            require(
                [int(x) for x in re.findall(r"XR end nonempty=(\d+)", raw)]
                == stat["submitted"],
                label + " 交换链",
            )
        if (folder / "focus.json").exists():
            focus = read(folder / "focus.json")
            require(
                stat.get("focus", focus) == focus
                and focus["pause_tick"] == focus["resume_tick"],
                label + " 复归时钟",
            )
            if label == "final" or "final" not in q:
                require(s["labs"][MEC]["questSample"] == focus, "单摆复归证据过期")
    for i in labs.keys() - {MEC}:
        current = s["labs"][i]["questSample"]
        require(
            all(
                all(source[k] == v for k, v in c.items() if k in source)
                for c, source in zip(current, readings[i])
            ),
            i + " 最终设备归属",
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--local", action="store_true", help="also read dist/ evidence")
    args = parser.parse_args()
    s = read("progress/status.json")
    events = [
        decode(line)
        for line in Path("progress/events.jsonl").read_text("utf-8-sig").splitlines()
    ]
    md = Path("progress/summary.md").read_text("utf8")
    labs = plan(s)
    cols = verify(s, events, md, labs)
    counterexamples(s, events, md, labs)
    print("检查点", s["sequence"], s["code"], "仓库一致。4 个内存反例均被拒绝。")
    print(
        "147 任务、96 题、95 新题、36 扩展、79 需求、15 里程碑、15 类表达。六列", cols
    )
    o = s["observations"]
    print(
        "分别已核对",
        {
            k: len(o[k])
            for k in (
                "verifiedTasks",
                "verifiedMilestones",
                "verifiedExtensions",
                "verifiedRequirements",
                "completeLabs",
            )
        },
        "其中新增交集",
        len(set(o["completeLabs"]) - {MEC}),
    )
    if args.local:
        sys.dont_write_bytecode = True
        packages(s, labs)
        hosts = host_runs(labs)
        n = host(s, labs, hosts)
        headset(s, labs, hosts)
        print(
            "本地 APK",
            len(s["builds"]),
            "新增题测量复算",
            n,
            "性能窗按实测 SHA 分组",
            perf(s),
        )
    print("只核对记录与来源，不合成总分。")


if __name__ == "__main__":
    try:
        main()
    except (
        ValueError,
        KeyError,
        IndexError,
        TypeError,
        OSError,
        zipfile.BadZipFile,
        ArithmeticError,
    ) as exc:
        raise SystemExit("台账不一致或证据不足 " + str(exc)) from None
