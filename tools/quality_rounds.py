"""Audit q04 visual-review history without rerunning the product scorer.

uv run --no-project python tools/quality_rounds.py f36e9f7 23ccf10 877afb7 --output dist/quality/q04/rounds.md

Supply full-catalog reports in chronological order. Each argument is a SHA,
a unique SHA prefix (at least seven characters), or an explicit report path.
The first two-item preview and its follow-up are always listed separately.
"""

import argparse
import hashlib
import itertools
import json
import os
import re
import tomllib
from dataclasses import dataclass
from pathlib import Path

DIST = Path("dist/quality/q04")
LEDGER = Path("progress/quality/q04")
REVIEWS = LEDGER / "review"
FIRST = "f36e9f7b91df9bd23bf1ab50a840265e5c817b99"
PRE = (
    "fc8d054e946e0ea6692fe0e16417e5b2af079dfd",
    "99e7e240e159ffa94324e69ff43e094bea591db3",
)
DIMENSIONS = {
    "装置与空间",
    "直接操作",
    "物理过程",
    "测量与反例",
    "对照与复演",
    "清晰度与可达性",
}
REQUIRED = {
    stage + "-L.png"
    for stage in [
        "card",
        "default",
        "action",
        "near",
        "before",
        "middle",
        "after",
        "readout",
        "replay",
        "counter",
        "return",
    ]
} | {"default-R.png", "middle-R.png", "replay-R.png"}
PASS, RETURN, GAP = "通过", "退回", "缺证"
SHA = r"[0-9a-f]{40}"
FRAME = r"[a-z0-9_-]+-[LR]\.png"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def unique(items):
    result = {}
    for key, value in items:
        require(key not in result, "重复键 " + key)
        result[key] = value
    return result


def read(path):
    data = path.read_bytes()
    return json.loads(data, object_pairs_hook=unique), hashlib.sha256(data).hexdigest()


def source(name):
    if re.fullmatch("[a-f0-9]{7,40}", name):
        folders = [
            d for d in DIST.glob(name + "*") if re.fullmatch(SHA, d.name) and d.is_dir()
        ]
        require(len(folders) == 1, "提交不存在或前缀不唯一 " + name)
        folder = folders[0]
        return folder / (
            "first-full-review-final.json" if folder.name == FIRST else "verified.json"
        )
    path = Path(name).resolve().relative_to(DIST.resolve())
    require(
        len(path.parts) == 2
        and re.fullmatch(SHA, path.parent.name)
        and path.suffix == ".json",
        "报告路径应为 dist/quality/q04/<SHA>/<报告>.json",
    )
    return DIST / path


@dataclass(frozen=True)
class Review:
    state: str
    document: Path
    reviewer: str = ""
    frames: int = 0
    why: str = ""


def evidence(revision, key, task, path, peer, pinned, verify_images):
    folder = DIST / revision / key
    body = path.read_bytes()
    text = body.decode("utf8")
    agents = set(re.findall(r"/root(?:/\w+)?", text))
    require(
        len(agents) == 1
        and re.fullmatch(r"/root/review(?:[0-9]+)?", next(iter(agents))),
        "独立席位不明确",
    )
    person = next(iter(agents))
    require("view_image" in text and re.search(r"\d{4}-\d\d-\d\d", text), "缺阅图回执")
    require(revision in text, "原文提交不符")
    manifest, mhash = read(folder / "manifest.json")
    require(
        manifest["id"] == key
        and manifest["revision"] == revision
        and manifest["source"] == "host",
        "画面清单错题或过期",
    )
    frames = unique((r["file"], r) for r in manifest["frames"])
    require(REQUIRED <= frames.keys(), "缺少必看帧或右眼")
    preview = revision == PRE[0]
    if preview:
        # Unsealed pre-integration review. Only the two manifest hashes were
        # recorded. Never manufacture an index for this old render.
        section = re.search(
            r"^## " + key + r"\b.*?(?=^## |\Z)", text, re.MULTILINE | re.DOTALL
        )
        require(section, "预审缺少本题")
        text = section.group()
        require(mhash in text, "预审清单摘要不符")
    else:
        index, digest = read(folder / "index.json")
        require(
            index["revision"] == revision
            and index["task"] == task
            and index["id"] == key
            and index["source"] == "host",
            "索引身份不符",
        )
        require(digest in text and index["manifest"] == mhash, "索引或清单摘要不符")
        require(index["frames"].keys() == frames.keys(), "索引与清单帧不一致")
        if peer is not None:
            require(digest == pinned, "报告所引索引已改变")
        require(key in text.splitlines()[0], "评审标题错题")
    require(frames.keys() <= set(re.findall(FRAME, text)), "缺逐帧阅图记录")
    for name, row in frames.items():
        require(
            re.fullmatch(FRAME, name) and name == f"{row['stage']}-{row['eye']}.png",
            "帧名或眼别不符",
        )
        require(
            row["id"] == key
            or (row["id"] is None and row["stage"] in {"card", "return", "home"}),
            "帧实验编号不符",
        )
        frame = folder / name
        require(frame.is_file() and frame.stat().st_size > 0, "缺图 " + name)
        if not preview:
            claimed = index["frames"][name]
            require(re.fullmatch("[0-9a-f]{64}", claimed), "缺原图摘要 " + name)
            if verify_images:
                with frame.open("rb") as stream:
                    require(
                        hashlib.file_digest(stream, "sha256").hexdigest() == claimed,
                        "原图摘要不符 " + name,
                    )

    grades = unique(
        (dim, grade)
        for dim, grade, reason in re.findall(
            r"^\s*\|?\s*([^|\n]+?)\s*\|\s*(低于|相当|优于)\s*\|\s*([^|\n]+)",
            text,
            re.MULTILINE,
        )
        if reason.strip()
    )
    require(grades.keys() == DIMENSIONS, "六维判断不完整")
    require("未审" not in text, "原文标注未审")
    passed = "低于" not in grades.values() and "退回" not in text
    if peer is not None:
        require(
            peer["reviewer"] == person and peer["file"] == path.name,
            "报告所引席位或文件不符",
        )
        require(hashlib.sha256(body).hexdigest() == peer["sha256"], "评审原文摘要不符")
        require(
            peer["dimensions"] == grades and peer["passed"] is passed,
            "报告与原文结论不符",
        )
    return Review(PASS if passed else RETURN, path, person, len(frames))


def verify(revision, key, task, report, verify_images):
    path = REVIEWS / (
        "pre-fc8d054.md" if revision == PRE[0] else f"{revision[:7]}-{key}.md"
    )
    try:
        peer = pinned = None
        if report is not None:
            row = report["labs"][key]
            require(row["id"] == key and row["task"] == task, "报告错题")
            if not row["reviewed"]:
                return Review("未审", path, why="本版本无有效独审")
            peer = row["review"]
            require(
                row["reviewed"] is True and row["visual"] is peer["passed"],
                "报告独审状态矛盾",
            )
            pinned = report["pins"][key + "/index.json"]
        return evidence(revision, key, task, path, peer, pinned, verify_images)
    except OSError as err:
        why = "文件不可读 " + Path(err.filename or path).name
    except (ValueError, TypeError, KeyError, AttributeError, IndexError) as err:
        why = str(err)
    return Review(GAP, path, why=why)


def transitions(states):
    # Repeated passes are still new reviews. Recovery and regression both
    # require adjacent, individually evidenced decisions.
    valid = {PASS, RETURN}
    total = max(sum(v in valid for v in states) - 1, 0)
    pairs = list(itertools.pairwise(states))
    return (
        total,
        sum(a == RETURN and b in valid for a, b in pairs),
        pairs.count((RETURN, PASS)),
        pairs.count((PASS, RETURN)),
    )


def history(paths, output, verify_images):
    plan = tomllib.loads(Path("specs/planning/tasks.toml").read_text("utf8"))
    topics = unique(
        (t["experiments"][0], t["id"])
        for t in plan["task"]
        if t["kind"] == "experiment"
    )
    require(len(topics) == 96, "冻结实验清单不是 96 题")
    revisions = [p.parent.name for p in paths]
    require(
        revisions[0] == FIRST and len(revisions) == len(set(revisions)),
        "首份须为 f36e9f7，不能重复提交",
    )
    events = [
        json.loads(line, object_pairs_hook=unique)
        for line in (LEDGER / "events.jsonl").read_text("utf8").splitlines()
        if line.strip()
    ]
    anchors = [
        (row.get("revision"), row.get("report")) for row in events if row.get("report")
    ]
    reports = []
    sources = []
    last = -1
    for path, rev in zip(paths, revisions, strict=True):
        report, digest = read(path)
        require(
            report["revision"] == rev
            and report["baseline"] == "a35ddd845ff4c8615900cd6c2f2755c7cb4f0836",
            "报告身份不符 " + path.name,
        )
        require(report["labs"].keys() == topics.keys(), "报告缺题或含未知 ID")
        known = any(rev == r for r, _ in anchors)
        if known:
            require((rev, digest) in anchors, "检查点报告摘要不符 " + rev)
            pos = anchors.index((rev, digest))
            require(pos > last, "已登记的报告顺序错误")
            last = pos
        rows = report["labs"]
        for col, check in {
            "reviewed": lambda row: row["reviewed"],
            "visual": lambda row: row["visual"],
            "returned": lambda row: row["reviewed"] and not row["visual"],
            "unreviewed": lambda row: not row["reviewed"],
        }.items():
            require(
                report["groups"][col] == [k for k in topics if check(rows[k])],
                "报告分组与逐题结论不一致 " + col,
            )
        reports.append(
            {k: verify(rev, k, t, report, verify_images) for k, t in topics.items()}
        )
        sources.append(
            f"- `{path.as_posix()}` 的 SHA-256 为 `{digest}`，"
            + ("已与检查点核对。" if known else "台账尚未登记报告摘要。")
        )

    def link(record):
        if not record.document.is_file():
            return record.state
        file = Path(os.path.relpath(record.document, output.parent)).as_posix()
        return f"[{record.state}]({file})" + (
            f" {record.reviewer.removeprefix('/root/')}" if record.reviewer else ""
        )

    gaps = []
    pre = []
    for key in ["MEC-01", "MEC-03"]:
        cells = []
        for rev in PRE:
            review = verify(rev, key, topics[key], None, verify_images)
            cells.append(link(review))
            if review.why:
                gaps.append(f"- {rev[:7]} {key}　{review.why}")
        pre.append("| " + key + " | " + " | ".join(cells) + " |")
    table = []
    initial_returns = 0
    totals = [0] * 4
    for key in topics:
        records = [r[key] for r in reports]
        for rev, record in zip(revisions, records, strict=True):
            if record.why:
                gaps.append(f"- {rev[:7]} {key}　{record.why}")
        states = [r.state for r in records]
        initial_returns += states[0] == RETURN
        first_return = next(
            (
                rev[:7]
                for rev, state in zip(revisions, states, strict=True)
                if state == RETURN
            ),
            "—",
        )
        counts = transitions(states)
        totals = [x + y for x, y in zip(totals, counts, strict=True)]
        table.append(
            "| "
            + " | ".join([key, *map(link, records), first_return, *map(str, counts)])
            + " |"
        )
    lines = [
        "# 逐题独立视觉复审与返工记录",
        "",
        f"首次全量独审退回 **{initial_returns}/96**。此后有 **{totals[0]}** 题次重新送审并取得有效结论，其中 **{totals[1]}** 题次在上一批退回后复审。退回转通过 **{totals[2]}** 次，通过后再退回 **{totals[3]}** 次。",
        "",
        "## 首批两题预审",
        "",
        "预审与预审返工单列，均不并入下方全量批次。fc8d054 未封存图片索引，按两份清单摘要核对。99e7e24 按复审原文所引索引核对。",
        "",
        "| 实验 | fc8d054 预审 | 99e7e24 复审 |",
        "|---|---|---|",
        *pre,
        "",
        "## 各全量批次",
        "",
        "| 顺序 | 提交 | 有效独审 | 通过 | 退回 | 未审或缺证 | 已核对清单帧数 |",
        "|---|---|---:|---:|---:|---:|---:|",
    ]
    for j, (rev, report) in enumerate(zip(revisions, reports, strict=True), 1):
        states = [x.state for x in report.values()]
        a, b = states.count(PASS), states.count(RETURN)
        lines.append(
            f"| {j} | `{rev[:7]}` | {a + b}/96 | {a} | {b} | {96 - a - b} | {sum(r.frames for r in report.values())} |"
        )
    lines.extend(
        [
            "",
            "按提交顺序逐题统计。重新送审次数为首次有效全量审查之后的有效复审次数，含保持通过的回归检查。退回后复审、转通过和再退回只比较相邻两批，遇到未审或缺证即中断。该表不推断修改次数或完整产品验收结果。",
            "",
            "## 逐题记录",
            "",
            "链接指向各席位原始审图记录，评审名省略 `/root/`。首次退回取所列全量批次中最早可核实的退回提交。",
            "",
            "| 实验 | "
            + " | ".join(r[:7] for r in revisions)
            + " | 首次退回 | 重新送审 | 退回后复审 | 转通过 | 再退回 |",
            "|---|" + "---|" * len(revisions) + "---|---:|---:|---:|---:|",
            *table,
            "",
            "## 缺证与未审",
            "",
            *(gaps or ["所选批次均有可核对的独审结论。"]),
            "",
            "## 报告来源",
            "",
            "对照本轮 events.jsonl 中已登记的报告摘要，逐项核对评审原文、索引、清单、实验编号、席位、六维结论与帧名。"
            + (
                "已重算有索引的 PNG 摘要。"
                if verify_images
                else "逐张检查本机原图存在及索引摘要格式，未重新计算 PNG 摘要。"
            ),
            "",
            *sources,
            "",
        ]
    )
    return "\n".join(lines), len(gaps)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "reports", nargs="+", help="chronological report paths or candidate SHAs"
    )
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument(
        "--verify-images", action="store_true", help="also hash each sealed PNG"
    )
    opts = parser.parse_args()
    try:
        require(opts.output.suffix.lower() == ".md", "输出应为 Markdown 文件")
        require(not opts.output.exists(), "目标已存在，请指定新文件")
        paths = [source(p) for p in opts.reports]
        text, gaps = history(paths, opts.output, opts.verify_images)
        with opts.output.open("x", encoding="utf8", newline="\n") as file:
            file.write(text)
        print(text.splitlines()[2])
        print(opts.output, "缺证与未审", gaps)
        return int(gaps > 0)
    except (ValueError, KeyError, TypeError, OSError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    raise SystemExit(main())
