"""F01/SIM/ARC developer catalog. Run via task registry.
The Rust exporter only reads linked model definitions. Join immutable host
receipts here without re-running experiments. No result is a new test pass.
"""

import argparse
import hashlib
import json
import math
import re
import sys
import tomllib
from collections import Counter
from functools import cache
from pathlib import Path

DIST = Path("dist")
OUT = DIST / "fork-registry"
COVERAGE = Path("specs/planning/coverage.md")
TASKS = Path("specs/planning/tasks.toml")
# Family is a review category, not necessarily the numerical method.
# Use the implementation's physical model rather than the rendering primitive.
METHODS = {
    "MEC": (
        "RK4 积分与穿越插值",
        "线性阻力抛体解析",
        "滚动约束解析",
        "冲量与碰撞事件",
        "解析惯量与功",
        "开普勒求根与面积求和",
        "RK4 双摆",
        "RK4 洛伦兹系统",
    ),
    "WAV": (
        "稳态圆波与时间窗采样",
        "镜像脉冲叠加",
        "驻波模态",
        "平面驻波",
        "脉冲到达时差",
        "等幅相量叠加",
        "窄带色散展开",
        "有限阵列相量与角扫描",
    ),
    "OPT": (
        "夫琅禾费解析与像素积分",
        "近轴薄透镜",
        "菲涅耳界面",
        "偏振轴投影",
        "双程相位干涉",
        "多束反射",
        "有限缝阵列",
        "离散空间模式叠加",
    ),
    "EM": (
        "解析磁通与面元积分",
        "闭面立体角求和",
        "路径积分与电势",
        "洛伦兹力轨道",
        "安培与位移电流",
        "阻抗相量",
        "旋转电磁感应",
        "平面波能流",
    ),
    "THM": (
        "高斯速度抽样",
        "准静态状态方程",
        "分段卡诺循环",
        "自由运动与分箱统计",
        "高斯扩散抽样",
        "温度傅里叶模态",
        "双体热交换解析",
        "分段焓平衡",
    ),
    "FLU": (
        "静水压力",
        "浮力平衡",
        "定常连续性与能量",
        "圆管层流解析",
        "平板剪切解析",
        "斯托克斯阻力",
        "旋转液面解析",
        "DFG 预计算时空切片",
    ),
    "QM": (
        "像素概率积分与抽样",
        "高斯波包解析",
        "双能级振幅叠加",
        "散射本征态谱求积",
        "谐振子解析",
        "氢轨道解析与径向抽样",
        "条件联合抽样",
        "绝热几何相位",
    ),
    "QO": (
        "三格联合抽样",
        "逐脉冲计数抽样",
        "端口抽样",
        "偏振联合抽样",
        "贝尔分支抽样",
        "分角度高斯抽样",
        "二能级振荡与抽样",
        "分基抽样与约束投影",
    ),
    "REL": (
        "洛伦兹变换与事件传播",
        "投影与光行时",
        "相对论多普勒",
        "分段固有时",
        "弱场潮汐模型",
        "引力红移解析",
        "薄透镜方程",
        "弱波线性响应",
    ),
    "MAT": (
        "倒格矢与衍射",
        "结构因子求和",
        "晶格色散近似",
        "双原子色散",
        "有限环离散能谱",
        "单载流子霍尔响应",
        "有限链矩阵对角化",
        "定向通量求和与条带能谱",
    ),
    "HEP": (
        "氢能级差",
        "正常塞曼分裂",
        "指数寿命抽样",
        "二体运动学",
        "合成四动量事件与筛选",
        "离散模态求和",
        "经典复场守恒量",
        "经典势能面",
    ),
    "AST": (
        "轨道谱线与极值反演",
        "圆盘遮掩",
        "几何视差",
        "开普勒求根",
        "合成黑体谱与峰值求根",
        "圆轨道引力反演",
        "膨胀率拟合",
        "合成黑体谱红移",
    ),
}
EXTRA = {
    "MEC-06": ["model/src/lab/ast.rs"],
    "QM-01": ["model/src/lab/opt.rs"],
    "FLU-08": ["model/src/lab/flu/wake.rs", "model/src/lab/flu/dfg.bin"],
}


def require(ok, why):
    if not ok:
        raise ValueError(why)


def read(path):
    return json.loads(path.read_bytes())


def canonical(value):
    return json.dumps(
        value,
        allow_nan=False,
        ensure_ascii=False,
        sort_keys=True,
        separators=(",", ":"),
    ).encode()


@cache
def digest(name):
    data = Path(name).read_bytes()
    if not str(name).endswith(".bin"):
        data = data.replace(b"\r\n", b"\n")
    return hashlib.sha256(data).hexdigest()


def indexed(rows):
    by_id = {r["id"]: r for r in rows}
    require(len(rows) == len(by_id), "重复编号")
    return by_id


def sources(code):
    domain = code.split("-")[0].lower()
    common = ["Cargo.lock", "protocol/src/lib.rs"]
    if code == "MEC-01":
        files = ["model/src/lib.rs", "model/src/record.rs"]
    else:
        files = ["model/src/lab.rs", f"model/src/lab/{domain}.rs", *EXTRA.get(code, ())]
    return {k: digest(k) for k in [*common, *files]}


def contract(model):
    body = model["definition"]
    fields = body["params"]
    require(fields and len({x["name"] for x in fields}) == len(fields), "参数定义冲突")
    require(
        all(
            v["name"]
            and v["unit"]
            and v["min"] <= v["default"] <= v["max"]
            and (v["step"] is None or v["step"] > 0)
            for v in fields
        ),
        "参数域无效",
    )
    total, ticks, unit = body["clock"]
    require(total > 0 and ticks > 0 and unit in ("s", "trial"), "时钟无效")
    require(body["limit"] and body["question"], "缺少边界或问题")


def mapping(ids):
    example = {}
    views = {k: [] for k in ids}
    for line in COVERAGE.read_text("utf8").splitlines():
        fields = [v.strip() for v in line.split("|")]
        if len(fields) == 6:
            match = re.match(r"\[([A-Z]+-[0-9]{2}) ", fields[1])
            if match:
                code = match[1]
                require(code not in example, code)
                example[code] = fields[4]
        if len(fields) == 5 and fields[2].split("、")[0] in ids:
            for code in fields[2].split("、"):
                views[code].append({"name": fields[1], "target": fields[3]})
    require(set(example) == set(ids), "逐题表缺项")
    require(
        len({item["name"] for a in views.values() for item in a}) == 15, "空间表达缺项"
    )
    return example, views


def calibration(code, entry, case):
    if not case:
        return None
    require(
        case["model"] == entry["model"] and case["id"] == code, "参考记录版本不匹配"
    )
    return {
        "report": "dist/tour/reference.json",
        "algorithm": "tools/reference.py",
        "run": case["run_id"],
        "sample": case["seq"],
        "tick": case["tick"],
        "parameters": case["params"],
        "seed": case["seed"],
        "checks": case["checks"],
    }


def measure(code, definition, tour, case):
    if code == "MEC-01":
        run = read(DIST / "science/run-1.json")
        report = read(DIST / "science/summary.json")
        require(
            run["model"] == definition["model"]
            and run["solver"] == definition["solver"]
            and run["dt_seconds"] == definition["dt_seconds"],
            "单摆版本不一致",
        )
        first = run["samples"]
        info = [
            {
                "channel": first["channel"],
                "unit": first["unit"],
                "example": first["rows"][0]["time_s"],
            }
        ]
        refs = {
            "report": "dist/science/summary.json",
            "algorithm": "非线性周期 AGM",
            "relative_limit": report["threshold"],
            "run": run["run_id"],
            "parameters": run["initial"],
            "checks": [
                {
                    "channel": "十周期均值",
                    "unit": "s",
                    "actual": report["runs"][0]["T_s"],
                    "expected": report["runs"][0]["agm_s"],
                }
            ],
        }
        return info, refs, "dist/science/run-1.json"
    if not case or not tour:
        return [], None, None
    r = tour["recipe"]
    require(
        r["run_id"] == case["run_id"]
        and r["tick"] == case["tick"]
        and r["params"] == case["params"]
        and r["units"] == case["units"]
        and r["seed"] == case["seed"] == definition["seed"]
        and r["model"] == definition["model"]
        and r["clock"] == definition["clock"]
        and r["units"] == [p["unit"] for p in definition["params"]],
        "旧档与注册信息不一致",
    )
    # Conditional channels are absent when no event is available. Do not
    # substitute zeros or claim that this union covers every instrument mode.
    values = {}

    def take(row):
        for name, value, unit in row["readings"]:
            require(name and unit and math.isfinite(value), "缺少通道单位或数值非法")
            values.setdefault((name, unit), value)

    for x in tour["states"]:
        take(x)
    for x in r["samples"]:
        take(x)
    path = DIST / "paths" / f"{code}.json"
    if path.is_file():
        archive = read(path)
        for key in ("a", "b", "resume"):
            prior = archive[key]
            require(
                prior["model"] == r["model"] and prior["experiment"] == code,
                "分支来源错误",
            )
            for x in prior["samples"]:
                take(x)
    channels = [{"channel": n, "unit": u, "example": v} for (n, u), v in values.items()]
    # The independent checker also forms derived quantities, e.g. the
    # frequency difference from two raw peaks. Keep them off the meter list.
    for c in case["checks"]:
        require(c["unit"] and c["channel"], "独立基准缺少名称或单位")
        c["in_observed_channels"] = (c["channel"], c["unit"]) in values
    return channels, calibration(code, definition, case), "dist/tour/audit.json"


def frame(code, visual):
    if code == "MEC-01":
        ref = DIST / "gravity/check.json"
        return (
            {
                "file": ref.as_posix(),
                "markers": ["摆球"],
                "ticks": [a["tick"] for a in read(ref)["frames"].values()],
            }
            if ref.exists()
            else None
        )
    if not visual:
        return None
    tags = [visual["reference"], "later"]
    return {
        "file": "dist/frames/visual.json",
        "markers": sorted(
            {p["label"] for tag in tags for p in visual[tag].get("probes", [])}
        ),
        "ticks": [visual[tag]["tick"] for tag in tags],
        "pixel": visual["pixel"],
        "geometry": visual["geometry"],
        "contrast": visual["contrast"],
    }


def optional(name):
    path = DIST / (name + ".json")
    return read(path) if path.is_file() else {}


def build(native):
    runtime = indexed(native)
    plan = tomllib.loads(TASKS.read_text("utf8"))
    tasks = {t["experiments"][0]: t for t in plan["task"] if t["kind"] == "experiment"}
    require(set(tasks) == set(runtime) and len(runtime) == 96, "目录、任务和模型不符")
    require(
        Counter(k.split("-")[0] for k in runtime) == {k: 8 for k in METHODS},
        "领域数不符",
    )
    check, views = mapping(runtime)
    ref = optional("tour/reference")
    points = indexed(ref.get("results", []))
    tour = indexed(optional("tour/audit") or [])
    visual = optional("frames/visual")
    old = optional("science/summary")
    require(
        not points or (len(points) == 95 and set(tour) == set(tasks)), "缺少参考或测量"
    )
    if points:
        require(
            all(row["revision"] == ref["revision"] for row in tour.values()),
            "不同来源的复算",
        )
    if visual and ref:
        require(visual["audit_revision"] == ref["revision"], "离屏版本不符")
    entries = []
    for code, entry in runtime.items():
        contract(entry)
        task = tasks[code]
        domain, n = code.split("-")
        spec = entry["definition"]
        require(entry["title"] == task["title"], code + " 任务标题不符")
        info, cal, source = (
            ([], None, None)
            if code == "MEC-01" and not old
            else measure(code, spec, tour.get(code), points.get(code))
        )
        calculation = sources(code)
        method = METHODS[domain][int(n) - 1]
        fingerprint = hashlib.sha256(
            canonical([entry, calculation, method])
        ).hexdigest()
        item = {
            **entry,
            "fingerprint": fingerprint,
            "sources": calculation,
            "method": method,
            "task": task["id"],
            "requirements": task["acceptance"],
            "family": task["family"],
            "spec": task["spec"],
            "detail": task.get("detail"),
            "counterexample": check[code],
            "representation_targets": views[code],
            "witness": frame(code, visual.get("reports", {}).get(code)),
            "record": source,
            "observed_channels": info,
            "spot_check": cal,
            "minimum_quality": None,
            "instrument_resolution": None,
        }
        if code == "FLU-08":
            field = optional("field/report")
            if field:
                file = "model/src/lab/flu/dfg.bin"
                require(field["sha256"] == calculation[file], "场数据摘要过期")
                item["precomputed"] = {
                    "file": file,
                    **{
                        key: v
                        for key, v in field["metadata"].items()
                        if key != "present"
                    },
                }
        entries.append(item)
    package = {
        "schema": 1,
        "origin": "开发机从正式注册表读取。预设参数步距仅表示交互增量。试次以计数为横轴。自然单位沿用模型定义。",
        "scope": "通道为已有模拟记录中的并集。精度只针对注明的独立参考输入。未记录或未定义的量保留为空，禁止外推。",
        "artifact_revision": ref.get("revision"),
        "source_hashes": {str(f): digest(f) for f in (TASKS, COVERAGE)},
        "records": entries,
    }
    package["fingerprint"] = hashlib.sha256(
        canonical([v["fingerprint"] for v in entries])
    ).hexdigest()
    return package


def matches(entry, args):
    if args.domain and not entry["id"].startswith(args.domain.upper() + "-"):
        return False
    if args.unit and args.unit not in {
        p["unit"] for p in entry["definition"]["params"] + entry["observed_channels"]
    }:
        return False
    if not args.word:
        return True
    search = " ".join(
        [
            entry["id"],
            entry["title"],
            entry["task"],
            entry["method"],
            entry["family"],
            entry["definition"]["limit"],
            entry["definition"]["question"],
            entry["counterexample"],
            *[p["name"] for p in entry["definition"]["params"]],
            *[r["channel"] for r in entry["observed_channels"]],
            *[r["name"] for r in entry["representation_targets"]],
        ]
    ).casefold()
    return all(v.casefold() in search for v in args.word)


def show(r):
    print(r["id"], r["title"], "·", r["method"], "·", r["fingerprint"][:12])
    spec = r["definition"]
    print(" ", spec["question"], " / ", spec["limit"])
    print(" ", spec["phase"], spec["trigger"])
    print(" ", spec["model"], spec["clock"], spec["solver"])
    for p in spec["params"]:
        print(
            f"  {p['name']} [{p['min']:.6g}, {p['max']:.6g}] {p['unit']}　初值 {p['default']:.6g}"
        )
    print(
        "  模拟通道",
        "　".join(f"{c['channel']} ({c['unit']})" for c in r["observed_channels"])
        or "缺少本地模拟记录",
    )
    print("  对照", r["counterexample"])
    if r["witness"]:
        print("  离屏地标", "、".join(r["witness"]["markers"]) or "无指定地标")
    cal = r["spot_check"]
    if cal:
        print("  已有模拟记录", cal["report"], "运行", cal["run"])
        for c in cal["checks"]:
            tol = (
                "绝对限 " + str(c["absolute_limit"])
                if "absolute_limit" in c
                else "相对限 " + str(cal["relative_limit"])
            )
            print(
                f"  {c['channel']} {c['actual']:.7g} {c['unit']}　参考 {c['expected']:.7g}　{tol}"
            )
    print(" ", r["task"], r["detail"] or r["spec"])


def main():
    p = argparse.ArgumentParser(
        description="开发机实验索引。不会启动设备或重跑物理计算。"
    )
    p.add_argument("word", nargs="*", help="编号、题名、变量或通道关键词")
    p.add_argument("--domain", help="领域，如 QM")
    p.add_argument("--unit", help="按仪器或参数原始单位筛选")
    p.add_argument("--detail", action="store_true", help="展开模型边界与参考读数")
    p.add_argument("--json", action="store_true", help="标准输出仅列筛选后的 JSON")
    args = p.parse_args()
    pkg = build(read(OUT / "definitions.json"))
    entries = pkg["records"]
    rows = [r for r in entries if matches(r, args)]
    stats = {
        "count": len(entries),
        "fingerprint": pkg["fingerprint"],
        "with_observations": sum(bool(r["observed_channels"]) for r in entries),
        "with_references": sum(bool(r["spot_check"]) for r in entries),
        "checks": sum(
            len(r["spot_check"]["checks"]) for r in entries if r["spot_check"]
        ),
        "channels": sum(len(r["observed_channels"]) for r in entries),
        "with_frames": sum(bool(r["witness"]) for r in entries),
    }
    for name, value in [("catalog", pkg), ("summary", stats)]:
        (OUT / f"{name}.json").write_text(
            json.dumps(value, indent=2, ensure_ascii=False, allow_nan=False) + "\n",
            "utf8",
        )
    if args.json:
        print(json.dumps(rows, ensure_ascii=False, allow_nan=False))
    elif not rows:
        print("未找到符合条件的实验。")
    else:
        for r in rows:
            if args.detail:
                show(r)
            elif args.word or args.domain or args.unit:
                print(r["id"], r["title"], "·", r["method"])
        print(f"命中 {len(rows)}/96，完整索引见 {OUT.as_posix()}/catalog.json")
    return int(not rows)


if __name__ == "__main__":
    sys.exit(main())
