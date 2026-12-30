"""Summarize one recalculated quality report. Do not mix scores across versions."""

import argparse
import hashlib
import json
import re
import tomllib
from datetime import datetime
from pathlib import Path

P = Path("progress/quality/q04")
D = Path("dist/quality/q04")
TASKS = tomllib.loads(Path("specs/planning/tasks.toml").read_text("utf8"))["task"]
BASE = "a35ddd845ff4c8615900cd6c2f2755c7cb4f0836"


def digest(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def checkpoint(report, detail):
    data = json.loads(report.read_bytes())
    rev = data["revision"]
    root = D / rev
    if data["baseline"] != BASE or not re.fullmatch("[0-9a-f]{40}", rev):
        raise ValueError("unexpected baseline")
    groups = data["groups"]
    if len(data["labs"]) != 96 or len(TASKS) != 147:
        raise ValueError("denominator")
    now = datetime.now().astimezone().isoformat(timespec="seconds")
    events = P / "events.jsonl"
    seq = json.loads(events.read_text("utf8").strip().splitlines()[-1])["seq"] + 1
    event = {
        "seq": seq,
        "at": now,
        "agent": "root",
        "revision": rev,
        "event": detail,
        "report": digest(report),
    }
    status = {
        "run": "q04",
        "checkpoint": seq,
        "baseline": BASE,
        "revision": rev,
        "report": event["report"],
        "groups": groups,
        "remaining": data["remaining"],
        "reviews": {},
        "tasks": {},
    }
    for t in TASKS:
        key = t["id"]
        row = {
            "status": "verified" if key in groups["tasks"] else "partial",
            "depends": t["depends_on"],
            "acceptance": t["acceptance"],
        }
        if t["kind"] == "experiment":
            lab = t["experiments"][0]
            vals = data["labs"][lab]
            row.update(
                id=lab,
                columns=vals["columns"],
                full=vals["full"],
                device=vals["device"],
                remaining=vals["missing"],
            )
        else:
            row["remaining"] = (
                [] if key in groups["tasks"] else ["按任务原文补齐正向、边界与降级证据"]
            )
        status["tasks"][key] = row
    doc = [
        f"# 质量续轮 q04 · 检查点 {seq}",
        "",
        f"基线 `{BASE}`，本表核验代码 `{rev}`。CS64 首次观测 2026-12-31 05:51:38 +08:00，更新 {now}。单根四席，未获得服务档位、费用和令牌计量。",
        "",
        detail,
        "",
        "[状态与未通过编号](status.json) · [各次检查点](events.jsonl) · [首版对照](review/baseline.md) · [旧版故障](review/legacy.md) · [首次预审](review/pre-fc8d054.md)",
        "",
        "各列按同一提交的有效证据重算。实现仅指正式输入接通。未审、退回、缺证、未授权和待人审全部留在分母。",
        "",
        "| 项目 | 通过或覆盖 |",
        "|---|---:|",
    ]
    for key, title in zip(
        (
            "implementation",
            "minimum",
            "reviewed",
            "visual",
            "full",
            "device",
            "tasks",
            "extensions",
            "requirements",
            "milestones",
            "representations",
        ),
        (
            "主机路径",
            "六列交集",
            "有效独审",
            "独审通过",
            "完整实验",
            "隔离包功能",
            "全部任务",
            "扩展",
            "原编号",
            "里程碑",
            "空间表达",
        ),
        strict=True,
    ):
        doc.append(
            f"| {title} | {len(groups[key])}/{len(groups[key]) + len(data['remaining'][key])} |"
        )
    doc += [
        "",
        "| 领域 | 主机 | 六列 | 已审 | 审过 | 完整 | 真机 |",
        "|---|---:|---:|---:|---:|---:|---:|",
    ]
    for domain, values in data["domains"].items():
        doc.append(
            "| "
            + domain
            + " | "
            + " | ".join(
                str(values[k]) + "/8"
                for k in (
                    "implementation",
                    "minimum",
                    "reviewed",
                    "visual",
                    "full",
                    "device",
                )
            )
            + " |"
        )
    doc += [
        "",
        f"逐题原图均在本机 `dist/quality/q04/{rev}/实验编号/`。index.json 给出每张 PNG 的 SHA-256，manifest.json 记录视角、动作、样本和时刻。图像为主机模拟双眼。",
        "",
        "| ID | 原图数 | 索引摘要前 12 位 | 独审席位 | 结论与原文 | 低于首版的维度 |",
        "|---|---:|---|---|---|---|",
    ]
    for key, row in data["labs"].items():
        peer = row["review"]
        index = root / key / "index.json"
        pin = data["pins"].get(f"{key}/index.json", "")
        count = 0
        if pin:
            if digest(index) != pin:
                raise ValueError(key)
            count = len(json.loads(index.read_bytes())["frames"])
        label, who, gaps = "未审", "—", "待逐帧复查"
        if peer:
            p = P / "review" / peer["file"]
            if p.name != f"{rev[:7]}-{key}.md" or digest(p) != peer["sha256"]:
                raise ValueError(p)
            result = "通过" if row["visual"] else "退回"
            label = f"[{result}](review/{p.name})"
            who = peer["reviewer"]
            gaps = (
                "、".join(k for k, v in peer["dimensions"].items() if v == "低于")
                or "见原文"
            )
        status["reviews"][key] = {
            "index": pin,
            "images": count,
            "review": peer,
            "issues": data["issues"].get(key, []),
        }
        doc.append(f"| {key} | {count} | {pin[:12]} | {who} | {label} | {gaps} |")
    doc += [
        "",
        "## 保留的对照和未测项",
        "",
        "最初预审两题均退回。99e7e24 的[单摆](review/99e7e24-MEC-01.md)与[斜坡](review/99e7e24-MEC-03.md)复审均退回。各提交的独立原文保留在 review/，不可跨版累计。真实后端、多设备、控制器手感、舒适度、双眼融合和教师评价须独立留证。",
        "",
    ]
    (P / "status.json").write_text(
        json.dumps(status, ensure_ascii=False, indent=2) + "\n", "utf8"
    )
    (P / "summary.md").write_text("\n".join(doc), "utf8")
    with events.open("a", encoding="utf8") as f:
        print(json.dumps(event, ensure_ascii=False), file=f)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("report", type=Path)
    parser.add_argument("detail")
    args = parser.parse_args()
    checkpoint(args.report, args.detail)
