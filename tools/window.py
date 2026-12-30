# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Offline DEV-03 evidence, grouped by the measured APK.

uv run tools/window.py dist/perf-20261231-* --output dist/window.json
Only build.txt, scenario.txt, frames.csv, session.log and vrapi.log are inputs.
The previous installation's CSV and the runner's verdict are never inputs.
"""

import argparse
import csv
import glob
import hashlib
import io
import json
import math
import re
from collections import Counter
from datetime import datetime
from itertools import pairwise
from pathlib import Path

FIELDS = [
    "submit_ns",
    "predicted_ns",
    "period_ns",
    "tick",
    "events",
    "cpu_ms",
    "gpu_ms",
    "dropped",
    "stale",
]
DOMAINS = [
    "MEC",
    "WAV",
    "OPT",
    "EM",
    "THM",
    "FLU",
    "QM",
    "QO",
    "REL",
    "MAT",
    "HEP",
    "AST",
]
IDS = [f"{d}-{i:02d}" for d in DOMAINS for i in range(1, 9)]
FILES = ("build.txt", "scenario.txt", "frames.csv", "session.log", "vrapi.log")
COUNTERS = {
    "gpu_ms": "app/gpu_frametime",
    "cpu_ms": "app/cpu_frametime",
    "dropped": "compositor/dropped_frame_count",
    "stale": "compositor/stale_frame_count",
}
PASS, FAIL, UNKNOWN = "通过", "失败", "未测"


def stats(values):
    """Nearest ranks, retaining all outliers and samples of repeated values."""
    v = sorted(values)
    if not v:
        return None
    return {
        key: v[(len(v) * p + 99) // 100 - 1]
        for key, p in (("p50", 50), ("p95", 95), ("p99", 99), ("max", 100))
    }


def intervals(times):
    span = times[-1] - times[0]
    return {
        "first_ns": times[0],
        "last_ns": times[-1],
        "hz_by_span": (len(times) - 1) * 1e9 / span if span > 0 else None,
        "interval_ms": stats((b - a) / 1e6 for a, b in pairwise(times)),
    }


def read_counter(rows, key, enumerated, valid, hz):
    frame_time = key.endswith("_ms")
    samples = []
    bad = 0
    for i, row in enumerate(rows):
        if not row[key]:
            continue
        try:
            x = float(row[key]) if frame_time else int(row[key])
            if x < 0 or not math.isfinite(x):
                raise ValueError
        except (ValueError, OverflowError):
            bad += 1
        else:
            samples.append((i, x))
    v = [x for _, x in samples]
    complete = enumerated and len(samples) == len(rows)
    gaps = [i for i, row in enumerate(rows) if not row[key]]
    result = {
        "enumerated": enumerated,
        "reads": len(v),
        "missing": len(rows) - len(v) - bad,
        "invalid": bad,
        "full": complete,
        "first_missing_row": gaps[0] if gaps else None,
        "last_missing_row": gaps[-1] if gaps else None,
        "distinct": len(set(v)),
        "first_row": samples[0][0] if v else None,
        "last_row": samples[-1][0] if v else None,
    }
    if frame_time:
        # Stats refer to polls. On some runtimes the counter updates ~1 Hz.
        result.update(
            observed_ms=stats(v),
            changes=sum(a != b for a, b in pairwise(v)),
            usable=complete and valid,
        )
    else:
        resets = sum(b < a for a, b in pairwise(v))
        delta = v[-1] - v[0] if complete and not resets else None
        ratio = delta / (60 * hz) if delta is not None and valid and hz else None
        result.update(
            first=v[0] if v else None,
            last=v[-1] if v else None,
            resets=resets,
            delta=delta,
            ratio=ratio,
            usable=ratio is not None,
            result=UNKNOWN if ratio is None else PASS if ratio <= 0.01 else FAIL,
        )
    return result


def stamp(line):
    # Threadtime omits year. Use the same leap year for both logs.
    return datetime.strptime("2000-" + line[:18], "%Y-%m-%d %H:%M:%S.%f")


def elapsed(line, start):
    dt = stamp(line) - stamp(start)
    if dt.days < -360:
        return round(dt.total_seconds() * 1000) + 366 * 86400000
    return round(dt.total_seconds() * 1000)


def vrapi(log, pid, start):
    """Session samples end at unsynchronised wall seconds. Never score them."""
    samples, skipped = [], 0
    clocks = []
    for line in log.splitlines():
        if not line.strip():
            continue
        m = re.search(
            r"\s+(\d+)\s+\d+\s+I\s+VrApi\s*:\s+FPS=(\d+)/(\d+),.*?,Tear=(\d+),.*?,Stale=(\d+),",
            line,
        )
        if not m or m[1] != pid:
            skipped += 1
            continue
        try:
            ms = elapsed(line, start)
        except ValueError:
            skipped += 1
            continue
        if 0 <= ms < 60000:
            samples.append((ms, *map(int, m.groups()[1:])))
            clock = re.search(r",CPU\d*/GPU=\d+/\d+,(\d+)/(\d+)MHz,", line)
            if clock:
                clocks.append(tuple(map(int, clock.groups())))
    result = {
        "records": len(samples),
        "skipped": skipped,
        "aligned": False,
        "scored": False,
    }
    if samples:
        t, f, r, tear, stale = zip(*samples)
        result.update(
            first_offset_ms=t[0],
            tail_gap_ms=60000 - t[-1],
            max_step_ms=max((y - x for x, y in pairwise(t)), default=None),
            duplicate_timestamps=len(t) - len(set(t)),
            fps_counts=dict(Counter(f)),
            reported_hz=sorted(set(r)),
            tear_sum=sum(tear),
            stale_sum=sum(stale),
            frequency_samples=len(clocks),
            cpu_mhz_counts=dict(Counter(cpu for cpu, _ in clocks)),
            gpu_mhz_counts=dict(Counter(gpu for _, gpu in clocks)),
        )
    return result


def focus(lines, start, end, expected, size):
    """Trace actual mode changes, including fallback *after* initial success."""
    eyes = []
    for eye in range(2):
        events = []
        for j, line in enumerate(lines[: end + 1]):
            m = re.search(
                rf"Fixed center eye={eye} requested=(\d+) actual=(\d+) native=\[(\d+), (\d+), (\d+), (\d+)\]",
                line,
            )
            if m:
                req, actual, x, y, u, v = map(int, m.groups())
                native = (
                    0 <= x < u <= size[0]
                    and 0 <= y < v <= size[1]
                    and (u - x, v - y) != size
                )
                events.append((j, req, actual, native))
        pre = [e for e in events if e[0] < start]
        active = [e for e in events if e[0] >= start]
        # The renderer starts at 0 and only logs actual transitions.
        initial = pre[-1] if pre else (-1, 0, 0, False)
        valid = all(
            req == expected and actual == expected and native == bool(expected)
            for _, req, actual, native in [initial, *active]
        )
        eyes.append(
            {
                "eye": eye,
                "initial": initial[2],
                "final": events[-1][2] if events else 0,
                "transitions_before_start": len(pre),
                "changes_in_window": len(active),
                "matches": valid,
            }
        )
    return {
        "requested": expected,
        "eyes": eyes,
        "matched": all(e["matches"] for e in eyes),
    }


def parse(data, result):
    ident, q = data["scenario.txt"].split()
    if ident not in IDS or q not in "01234" or len(q) != 1:
        raise ValueError
    profile = int(q)
    result.update(id=ident, profile=profile)
    reader = csv.DictReader(io.StringIO(data["frames.csv"]))
    header = reader.fieldnames or []
    if not set(FIELDS[:5]) <= set(header) <= set(FIELDS) or len(header) != len(
        set(header)
    ):
        raise ValueError
    rows = list(reader)
    if len(rows) < 2 or any(None in row or None in row.values() for row in rows):
        raise ValueError
    # Optional columns absent entirely are missing measurements. They cannot
    # invalidate unrelated submission and clock measurements.
    for missing in COUNTERS.keys() - set(header):
        for row in rows:
            row[missing] = ""
    t, pred, period, tick, events = ([int(r[k]) for r in rows] for k in FIELDS[:5])
    result.update(
        n=len(rows),
        app=intervals(t),
        prediction=intervals(pred),
        tick=[tick[0], tick[-1]],
        events=[events[0], events[-1]],
    )
    result["prediction"]["period_ms"] = stats(v / 1e6 for v in period)
    errors = result["invalid"]

    def require(condition, why):
        if not condition:
            errors.append(why)

    def increasing(x):
        return all(a < b for a, b in pairwise(x))

    require(t[0] == 0 and 59e9 < t[-1] < 60e9 and increasing(t), "提交时间或半开窗异常")
    require(increasing(tick) and tick[0] > 0, "实验时钟未持续推进")
    require(increasing(pred) and min(period) > 0, "预测时间异常")
    if ident == "MEC-01":
        require(
            events[-1] > events[0] > 0 and all(a <= b for a, b in pairwise(events)),
            "单摆计时门无进展",
        )
    log = data["session.log"]
    lines = log.splitlines()

    def one(pattern):
        matches = [(j, m) for j, s in enumerate(lines) if (m := re.search(pattern, s))]
        if len(matches) != 1:
            errors.append("缺少或重复的日志项 " + pattern.split("(")[0][:26])
            raise ValueError
        return matches[0]

    launch, example = one(r"XR launch example=Some\((\d+)\)")
    pid = lines[launch].split()[2]
    _, surface = one(r"XR eye size=(\d+)x(\d+)")
    size = tuple(map(int, surface.groups()))
    _, first = one(r"XR first views=(\d+) backend=(\w+) hz=([\d.]+)")
    load, actual = one(
        r"DEV03 load station=(\d+) quality=(\d+) stereo=(true|false) focus=(\d+) field=(true|false) lines=(\d+) beads=(\d+)"
    )
    start, begin = one(
        r"DEV03 start hz=([\d.]+) tick=(\d+) events=(\d+) predicted_period_ns=(\d+)"
    )
    end, finish = one(
        r"DEV03 result hz=([\d.]+) n=(\d+) p50_ms=([\d.]+) p95_ms=([\d.]+) p99_ms=([\d.]+) max_ms=([\d.]+) tick=(\d+) events=(\d+)"
    )
    done, close = one(
        r"XR end nonempty=(\d+) empty=(\d+) failed=(\d+) released=(\d+) acquired=(\d+) outstanding=(\d+)"
    )
    exit_at, _ = one("XR exit")
    require(
        launch < load < start < end < done < exit_at, "启动、装载、窗口或退出顺序异常"
    )
    require(
        all(lines[i].split()[2] == pid for i in (load, start, end, done, exit_at)),
        "会话进程不一致",
    )
    require(
        not any(
            x in log
            for x in (
                "DEV03 invalid",
                "DEV03 export failed",
                "panicked",
                "XR failed",
                "DEV01_SCRIPT",
            )
        ),
        "中断、崩溃或脚本包",
    )
    require(
        first[1] == "2"
        and "Submitted CompositionLayerProjection=true" in log
        and min(size) > 0,
        "未验证双眼投影",
    )
    nonempty, empty, failed, released, acquired, outstanding = map(int, close.groups())
    require(
        nonempty >= len(rows)
        and acquired == released
        and acquired >= nonempty
        and not (failed or outstanding),
        "提交或交换链异常",
    )
    runtime = re.search(r"runtime_version: ([\d.]+)", log)
    result.update(
        backend=first[2],
        eye_size=size,
        runtime=runtime[1] if runtime else None,
        submissions={
            "nonempty": nonempty,
            "empty": empty,
            "failed": failed,
            "released": released,
            "acquired": acquired,
            "outstanding": outstanding,
        },
    )
    station, quality, stereo, level, field, nlines, beads = actual.groups()
    expected = profile if profile in (1, 2) else 0
    config = focus(lines, start, end, expected, size)
    require(
        sum("Fixed center eye=" in line for line in lines[: end + 1])
        == sum(
            e["transitions_before_start"] + e["changes_in_window"]
            for e in config["eyes"]
        ),
        "固定中心记录不完整",
    )
    result.update(
        load={
            "station": int(station),
            "profile": int(quality),
            "stereo": stereo == "true",
            "field": field == "true",
            "lines": int(nlines),
            "beads": int(beads),
        },
        fixed_center=config,
    )
    require(
        int(example[1]) == int(station) == IDS.index(ident) and int(quality) == profile,
        "场景或档位错载",
    )
    require(ident == "MEC-01" or int(nlines) + int(beads) > 0, "空负载")
    require((stereo == "true") == (profile == 3), "多视图与要求不一致")
    require(int(level) == expected and config["matched"], "双眼固定中心未全窗生效")
    require(
        (field == "true") == (ident == "WAV-01" and profile != 4)
        and (profile != 4 or ident == "WAV-01"),
        "波场配置不符",
    )
    require(
        tuple(map(int, begin.groups()[1:])) == (tick[0], events[0], period[0])
        and int(finish[2]) == len(rows)
        and int(finish[7]) > tick[-1]
        and int(finish[8]) >= events[-1],
        "日志与帧表边界不符",
    )
    require(
        all(
            abs(float(raw) - value) <= 0.00000501
            for raw, value in zip(
                finish.groups()[2:6], result["app"]["interval_ms"].values()
            )
        ),
        "日志分位值与原始帧表不符",
    )
    states = [
        (j, m[1])
        for j, s in enumerate(lines[: end + 1])
        if (m := re.search(r"Session ([A-Z_]+)$", s))
    ]
    changes = [
        (j, float(m[1]))
        for j, s in enumerate(lines[: end + 1])
        if (m := re.search(r"XR refresh changed to ([\d.]+) Hz", s))
    ]
    require(
        states and states[-1][0] < start and states[-1][1] == "FOCUSED",
        "失焦或未记录焦点",
    )
    hz = float(begin[1])
    require(
        hz == float(finish[1])
        and 0 < hz < 1000
        and (not changes or changes[-1][0] < start and changes[-1][1] == hz),
        "实测刷新率缺失或变化",
    )
    rates = re.search(r"XR supported rates=Ok\(\[([\d., ]+)\]\)", log)
    available = [float(x) for x in rates[1].split(",")] if rates else []
    requested = "XR request 72 Hz Ok(())" in log
    require(72 not in available or requested, "未确认 72 Hz 请求")
    if hz > 0:
        require(
            all(v > 0 and round(1e9 / v) == round(hz) for v in period),
            "预测周期与刷新率不符",
        )
    latest = max(load, states[-1][0] if states else 0, changes[-1][0] if changes else 0)
    warm = elapsed(lines[start], lines[latest])
    duration = elapsed(lines[end], lines[start])
    require(warm >= 10000 and duration >= 60000, "预热或采样时间不足")
    result.update(
        warmup_log_ms=warm,
        window_log_ms=duration,
        hz=hz,
        refresh={
            "first_hz": float(first[3]),
            "supported": available,
            "request_72_ok": requested,
            "changes": [x for _, x in changes],
            "end_hz": float(finish[1]),
        },
    )
    result["vrapi"] = vrapi(data.get("vrapi.log", ""), pid, lines[start])
    valid = not errors
    result["meta"] = {
        k: read_counter(
            rows, k, "DEV03 counter /perfmetrics_meta/" + v in log, valid, hz
        )
        for k, v in COUNTERS.items()
    }
    app = result["app"]
    app.update(submissions_per_s=len(rows) / 60, tail_ns=60000000000 - t[-1])
    if valid:
        app.update(
            budget_ms=1000 / hz,
            minimum_submissions=math.ceil(0.99 * 60 * hz),
            checks={
                "n": len(rows) >= 0.99 * 60 * hz,
                "p95": app["interval_ms"]["p95"] <= 1200 / hz,
                "p99": app["interval_ms"]["p99"] <= 1500 / hz,
            },
        )
        app["result"] = PASS if all(app["checks"].values()) else FAIL
        verdicts = [
            app["result"],
            result["meta"]["dropped"]["result"],
            result["meta"]["stale"]["result"],
        ]
        result["result"] = (
            FAIL if FAIL in verdicts else UNKNOWN if UNKNOWN in verdicts else PASS
        )
    else:
        app["result"] = UNKNOWN


def analyze(path):
    r = {"directory": path.name, "invalid": [], "result": UNKNOWN}
    try:
        raw = {
            name: (path / name).read_bytes()
            for name in FILES
            if (path / name).is_file()
        }
        r["sha256"] = {name: hashlib.sha256(b).hexdigest() for name, b in raw.items()}
        data = {name: b.decode("utf-8-sig") for name, b in raw.items()}
        commit, apk = data["build.txt"].lower().split()
        if not re.fullmatch("[a-f0-9]{40}", commit) or not re.fullmatch(
            "[a-f0-9]{64}", apk
        ):
            raise ValueError
        r.update(commit=commit, apk=apk)
        parse(data, r)
    except KeyError as e:
        r["invalid"].append("缺少 " + str(e))
    except (ValueError, IndexError, OverflowError, csv.Error, OSError):
        if not r["invalid"]:
            r["invalid"].append("目录、文件或字段格式错误")
    return r


def summary(windows):
    scored = [w for w in windows if not w["invalid"] and not w.get("duplicate_of")]
    return {
        "inputs": len(windows),
        "invalid": sum(bool(w["invalid"]) for w in windows),
        "duplicates": sum(bool(w.get("duplicate_of")) for w in windows),
        "unique_valid": len(scored),
        "app_pass": sum(w["app"]["result"] == PASS for w in scored),
        "cpu_full": sum(w["meta"]["cpu_ms"]["full"] for w in scored),
        "gpu_full": sum(w["meta"]["gpu_ms"]["full"] for w in scored),
        "dropped_pass": sum(w["meta"]["dropped"]["result"] == PASS for w in scored),
        "stale_pass": sum(w["meta"]["stale"]["result"] == PASS for w in scored),
        "verdicts": dict(Counter(w["result"] for w in scored)),
    }


def report(paths):
    groups = {}
    seen = {}
    for path in paths:
        row = analyze(path)
        group = groups.setdefault(row.get("apk", "unknown"), {"windows": []})
        for filename in ("frames.csv", "session.log"):
            if digest := row.get("sha256", {}).get(filename):
                origin = seen.setdefault((filename, digest), row)
                if origin is not row:
                    row["duplicate_of"] = origin["directory"]
        group["windows"].append(row)
    for group in groups.values():
        windows = group["windows"]
        group["summary"] = summary(windows)
        routes = Counter((w["id"], w["profile"]) for w in windows if "id" in w)
        group["repeated_scenarios"] = [
            f"{i}/{q}" for (i, q), n in routes.items() if n > 1
        ]
    return {
        "schema": 1,
        "groups": groups,
        "notes": [
            "按 APK SHA-256 分组，各次、各场景和档位独立统计。原帧表或日志重复不重复计数。同配置新测另列。",
            "应用使用 [0,60s) 单调提交表，不裁异常值，分位取上整秩。按实测 F 判 n≥0.99×60F、P95≤1200/F ms、P99≤1500/F ms。",
            "预测时间只核对时钟。GPU 和 CPU 按 META 原始轮询统计，重复值不等于独立计时。缺读、未枚举和倒退的计数不补零。",
            "漏帧 dropped、复用 stale 分别取完整单调 META 计数末减首除 60F，各≤1%。VrApi 只列同进程落入日志时间窗的旁证，报告时刻不代表整秒起止，不能替代 META。",
            "VrApi 的 CPU/GPU 时钟单位为 MHz，只统计报告次数。设备运行频率不能代替应用帧耗时。",
            "固定中心核对双眼实际档位变化日志，启动状态为 0。场景负载以装载日志、有效提交和活动时钟核验。未验证眼动、文字清晰度及长期稳定性。",
        ],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", nargs="+")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    paths = []
    for pattern in args.paths:
        found = sorted(glob.glob(pattern))
        if not found:
            parser.error("未匹配性能目录")
        paths.extend(Path(x) for x in found)
    if args.output.suffix.lower() != ".json" or args.output.resolve().parent in {
        p.resolve() for p in paths
    }:
        parser.error("请将 JSON 输出到原始证据目录之外")
    data = report(paths)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(
        json.dumps(data, indent=2, ensure_ascii=False, allow_nan=False) + "\n",
        encoding="utf8",
    )
    for sha, group in data["groups"].items():
        print(sha, group["summary"])
        for w in group["windows"]:
            if w["invalid"] or w.get("duplicate_of"):
                print(w["directory"], w["invalid"], w.get("duplicate_of", ""))
    if any(
        g["summary"]["invalid"] or g["summary"]["duplicates"]
        for g in data["groups"].values()
    ):
        raise SystemExit(2)


if __name__ == "__main__":
    main()
