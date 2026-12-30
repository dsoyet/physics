"""Reuse archived UI sessions and independent cosmos references for 30 labs.
Run after task paths, task controls, task cosmos, task visual and
task handout -- audit dist/paths dist/fork-handout.
Supplement only omitted key contrasts through the actual application input
mapping. See specs/planning/coverage.md and the four domain documents.
Reference budgets: existing cosmos absolute 1e-9*max(1, abs(x)) unless a
case has a tighter physical tolerance (weak strain or charge). The overlay
test allows 2e-5 bench units for f32 rotation, matching tools/visual.py.
"""

import hashlib
import json
import math
import subprocess
from pathlib import Path

from cosmos import AU, fingerprint, plan, require, validate
from evidence_inputs import retain, teaching

ROOT = Path("dist/fork-skylab")
PLAN = [
    ("REL-02", "camera", [0, 6], 243),
    ("REL-03", "near", [-12], 1200),
    ("REL-04", "reunion", [], 1200),
    ("REL-05", "uniform", [0, -1], 243),
    ("REL-06", "exchange", [8, -8], 243),
    ("REL-07", "axis", [-5], 243),
    ("REL-08", "null", [3], 243),
    ("AST-02", "full", [], 600),
    ("AST-02", "graze", [10], 600),
    ("AST-02", "miss", [12], 600),
    ("AST-03", "zoom", [0, 4], 243),
    ("AST-04", "stack", [0, 1, 1], 243),
    ("AST-05", "hot", [12, -3], 243),
    ("AST-06", "central", [0, -15], 243),
    ("AST-06", "extended", [1, -15], 243),
    ("AST-07", "freeze", [0, -1], 243),
    ("AST-08", "receive", [], 1200),
    ("HEP-02", "axis", [0, -6], 243),
    ("HEP-03", "lab", [0, 1], 486),
    ("HEP-04", "boost", [0, 6], 243),
    ("HEP-05", "bins", [0, 2], 100),
    ("HEP-06", "blind", [0, 2], 243),
    ("HEP-08", "tangent", [0, 0, -1], 243),
    ("MAT-01", "absent", [0, 15], 243),
    ("MAT-03", "edge", [8], 243),
    ("MAT-04", "equal", [-4, 16], 243),
    ("MAT-05", "double", [0, 8], 243),
    ("MAT-05", "smooth", [0, 0, 0, 2], 243),
    ("MAT-06", "reverse", [-10], 243),
    ("MAT-06", "dense", [0, 2], 243),
    ("MAT-07", "critical", [-8], 243),
    ("MAT-07", "trivial", [-13], 243),
    ("MAT-08", "reverse", [-12], 243),
    ("MAT-08", "critical", [-6], 243),
]


def acquire():
    todo = [
        row for row in PLAN if not (ROOT / row[0] / row[1] / "capture.json").exists()
    ]
    if todo:
        subprocess.run(
            ["cargo", "run", "--locked", "-p", "app", "--example", "skylab"],
            input=json.dumps(todo).encode(),
            check=True,
            timeout=240,
        )


def read(rel):
    return json.loads(Path(rel).read_bytes())


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def old():
    """Fresh cosmos already contains all 32. Only the original batch
    without a source manifest needs the two separately corrected Wien cases.
    """
    result = {}
    base = Path("dist/cosmos")
    historical = (
        read(base / "inputs.json")["revision"]
        == "268b42daad50611626c1f65390acfe9fc5439e84"
    )
    folders = ["cosmos", "cosmos/wien"] if historical else ["cosmos"]
    for folder in folders:
        root = Path("dist") / folder
        manifest = read(root / "inputs.json")
        report = read(root / "report.json")
        require(report["revision"] == manifest["revision"], "cosmos version")
        require(report["archive"] == "samples.jsonl", "unexpected cosmos archive")
        if historical and folder == "cosmos":
            # This original package predates source metadata. Its
            # original bytes plus the explicit correction batch are fixed.
            require(
                digest(root / "inputs.json")
                == "7cef32638f7591a75d5ebfccfcebd6e1a4a56beb019245dd25a9a02c9f2954ae"
                and digest(root / "samples.jsonl")
                == "5b743e9915a9773a60712cde0c1ae015980ddc237943b0986dfe19dbdbd64064"
                and digest(root / "report.json")
                == "ed813ff641d106ba12b57da122e35fe62c4b71dda921e40097e2bfd0b3b24156",
                "unrecognised legacy archive",
            )
        else:
            selected = plan()
            if historical:
                require(
                    manifest["revision"] == "4350ee5f71344c64adf74992be56e6a824e2e713",
                    "wrong correction batch",
                )
                selected = {
                    k: v for k, v in selected.items() if k[0] in {"AST-05", "AST-08"}
                }
            require(
                manifest["runs"] == list(selected.values())
                and manifest["source_sha256"] == fingerprint(selected),
                "stale cosmos inputs",
            )
            require(
                manifest["archive_sha256"] == digest(root / report["archive"]),
                "cosmos checksum",
            )
        raw = [
            json.loads(b) for b in (root / report["archive"]).read_bytes().splitlines()
        ]
        validate(manifest["runs"], raw)
        for r in report["results"]:
            code = r["code"]
            if code in {"AST-01", "REL-01"} or (
                historical and ((folder == "cosmos") == (code in {"AST-05", "AST-08"}))
            ):
                continue
            require(
                code not in result and any(x["code"] == code for x in manifest["runs"]),
                "duplicate or unknown ID",
            )
            checks = r["checks"]
            require(r["passed"] and not r["error"] and checks, "incomplete checks")
            for query in checks:
                require(query["passed"], "failed measurement")
                if "quantity" in query:
                    error = abs(query["actual"] - query["reference"])
                    require(
                        query["unit"]
                        and error == query["absolute_error"] <= query["absolute_limit"],
                        "changed budget",
                    )
            runs = [x["run"] for x in raw if x["run"]["experiment"] == code]
            require([run["run_id"] for run in runs] == r["runs"], "wrong runs")
            result[code] = {
                "path": (root / "report.json").as_posix(),
                "revision": report["revision"],
                "checks": len(checks),
                "runs": r["runs"],
                "measured": sum(len(run["samples"]) for run in runs),
            }
    require(len(result) == 30, "missing experiment")
    return result


def values(run):
    require(
        run["samples"] and run["tick"] == run["samples"][-1]["tick"], "stale sample"
    )
    return {
        k: v for k, v, u in run["samples"][-1]["readings"] if u and math.isfinite(v)
    }


def compare(code, raw, extra):
    a, b = (values(raw[k]) for k in ("a", "b"))
    x = {key: values(v["run"]) for key, v in extra.items()}
    p, q = (raw[k]["params"] for k in ("a", "b"))
    tests = []

    def eq(u, v, tol=None):
        budget = 1e-9 * max(1, abs(v)) if tol is None else tol
        err = abs(u - v)
        require(math.isfinite(err) and err <= budget, f"{code} {u} vs {v}")
        tests.append([u, v, err, budget])

    match code:
        case "REL-02":
            r = x["camera"]
            eq(a["同时长度"], 6)
            eq(r["同时长度"], a["同时长度"])
            eq(b["同时长度"], 10 * math.sqrt(1 - q[0] ** 2))
            require(a["角宽"] != r["角宽"], "camera unchanged")
            label = f"平移相机后杆长 {r['同时长度']:.4g} m，角宽 {a['角宽']:.4g}→{r['角宽']:.4g} rad"
        case "REL-03":
            for t, w in [(a, 0.5), (x["near"], 2)]:
                eq(1 / t["接收间隔"], w)
                eq(t["首达位置"] / t["首达时刻"], 1)
            label = f"远离、接近时接收间隔 {a['接收间隔']:.3g} 和 {x['near']['接收间隔']:.3g} ns"
        case "REL-04":
            for r, h in [(a, p), (b, q)]:
                eq(r["旅行钟"] / r["地球钟"], math.sqrt(1 - h[0] ** 2))
            r = x["reunion"]
            eq(r["地球钟"], 10)
            eq(r["旅行钟"], 6)
            label = f"重逢时地球 {r['地球钟']} yr，旅行者 {r['旅行钟']} yr"
        case "REL-05":
            for r, h in [(a, p), (b, q)]:
                eq(r["径向梯度"], 2 / (1 - h[0] ** 2) ** 2)
                eq(r["纵深梯度"], r["横向梯度"])
            for k in ["径向梯度", "纵深梯度", "横向梯度"]:
                eq(x["uniform"][k], 0)
            label = f"点质量径向梯度 {a['径向梯度']:.6g} s⁻²，均匀场三轴为零"
        case "REL-06":
            eq(a["频率比"] * x["exchange"]["频率比"], 1)
            eq(b["频率比"] ** 2, (1 - 1 / q[0]) / (1 - 1 / q[1]))
            label = (
                f"互换半径，频率比 {a['频率比']:.5g} 和 {x['exchange']['频率比']:.5g}"
            )
        case "REL-07":
            for r, h in [(a, p), (b, q)]:
                eq(r["正像"] * r["负像"], -1)
                eq(r["正像"] + r["负像"], h[0])
            eq(x["axis"]["环半径"], 1)
            label = f"双像位置和 {b['正像'] + b['负像']:.5g} θE，光轴上半径 1 θE"
        case "REL-08":
            eq(x["null"]["差分"], 0, 1e-30)
            eq(b["差分"], a["差分"] * math.cos(2 * q[0]), 1e-30)
            eq(a["臂一"], -a["臂二"], 1e-30)
            label = f"转臂 45°，差分 {x['null']['差分']:.3g}，显示放大 {a['放大']:.1g}"
        case "AST-02":
            for key, d in [
                ("full", 0.01),
                ("graze", 0.004893870157441443),
                ("miss", 0),
            ]:
                eq(x[key]["降幅"], d)
                eq(x[key]["通量"] + d, 1)
            label = f"完整、擦边、盘外降幅 {x['full']['降幅']:.3%}、{x['graze']['降幅']:.4%}、0"
        case "AST-03":
            for r in [a, b, x["zoom"]]:
                eq(r["距离"] * r["年视差"], 1)
            eq(a["角位置"], x["zoom"]["角位置"])
            eq(x["zoom"]["角放大"], 3)
            label = f"星图放大 3 倍后年视差 {a['年视差']} 角秒，距离 {a['距离']} pc"
        case "AST-04":
            for r, h in [(a, p), (b, q), (x["stack"], p)]:
                eq(r["选中扫面"], math.pi * AU**2 * math.sqrt(1 - h[0] ** 2) / 24)
                eq(r["最新扫面"], r["选中扫面"])
            segments = extra["stack"]["sectors"]
            require(
                len(segments) == 44 and segments[0][2] != segments[-1][2], "curved cuts"
            )
            for i in [20, 42]:
                start, end, _ = segments[i]
                eq(math.dist(start, segments[20][0]), 0, 2e-5)
                eq(start[1], end[1], 2e-5)
                require(end[0] > start[0], "reference ray flipped")
            require(
                math.dist(segments[0][0], segments[22][0]) > 0.01, "identical outlines"
            )
            label = f"两片曲边各 20 段，同起始方向，面积各 {a['选中扫面']:.5g} m²"
        case "AST-05":
            r = x["hot"]
            eq(a["光度"] / r["光度"], 1)
            eq(a["峰波长"] / r["峰波长"], 2)
            eq(b["光度"] / a["光度"], (q[0] / p[0]) ** 4)
            label = f"半径变为四分之一且温度翻倍，光度仍为 {r['光度']:.5g} W"
        case "AST-06":
            eq(a["圆周速度"], b["圆周速度"])
            eq(x["central"]["圆周速度"] / x["extended"]["圆周速度"], 2)
            eq(x["extended"]["包围质量"] / b["包围质量"], 0.25)
            label = f"外缘速度 {a['圆周速度']:.4g} m/s，四分之一半径处速度比为 2"
        case "AST-07":
            eq(a["拟合斜率"], b["拟合斜率"])
            eq(a["右上固有"] / b["右上固有"], math.sqrt(8 / 5))
            eq(x["freeze"]["拟合斜率"], 0)
            label = f"换原点斜率 {b['拟合斜率']:.4g} km/s/Mpc，冻结后为零"
        case "AST-08":
            eq(a["温度"] * a["峰波长"] / (b["温度"] * b["峰波长"]), 1)
            eq(x["receive"]["温度"], p[1] / 2)
            eq(x["receive"]["红移"], 1)
            label = f"尺度翻倍，接收温度 {x['receive']['温度']:.5g} K，红移 1"
        case "HEP-01":
            for r, h in [(a, p), (b, q)]:
                eq(r["真空波长"], 1240 / (13.6 * (1 / h[1] ** 2 - 1 / h[0] ** 2)))
            label = f"固定末态 2，波长 {a['真空波长']:.4g}→{b['真空波长']:.4g} nm"
        case "HEP-02":
            eq(a["频移"] / b["频移"], p[0] / q[0])
            eq(x["axis"]["中央分量"], 0)
            eq(x["axis"]["频移"], a["频移"])
            label = f"轴向中央分量 {x['axis']['中央分量']:.3g}，频移 {a['频移']:.5g} Hz"
        case "HEP-03":
            eq(a["存活数"], b["存活数"])
            eq(x["lab"]["首个寿命"] / a["首个寿命"], 2)
            eq(x["lab"]["存活数"], a["存活数"])
            label = f"同种子 243、486 步两系各存活 {a['存活数']:.0f}/{a['总数']:.0f}"
        case "HEP-04":
            for r, m in [(a, p[0]), (b, q[0]), (x["boost"], p[0])]:
                eq(
                    (r["能量一"] + r["能量二"]) ** 2
                    - sum(
                        (r[k + "一"] + r[k + "二"]) ** 2
                        for k in ["横向", "竖向", "纵向"]
                    ),
                    m**2,
                )
            label = f"静系动量 {a['静系动量']} GeV，换系后质量 {x['boost']['重建质量']:.4g} GeV"
        case "HEP-05":
            eq(a["重建质量"], b["重建质量"])
            eq(x["bins"]["箱宽"], a["箱宽"] / 2)
            eq(x["bins"]["窗内"], 100)
            eq(x["bins"]["事例"], a["事例"])
            label = (
                f"改 20 箱后窗内 {x['bins']['窗内']:.0f}，首例 {a['重建质量']:.4g} GeV"
            )
        case "HEP-06":
            for r, k in [(a, 1), (b, 2), (x["blind"], 3)]:
                eq(r["模频率"] ** 2 - k * k, 1)
            label = f"由前两模解得质量 1，第三模角频率 {x['blind']['模频率']:.6g}（自然单位）"
        case "HEP-07":
            for k in a:
                eq(a[k], b[k])
            eq(a["净流入"], a["左流"] - a["右流"])
            label = f"相位转 15°，总荷 {b['总荷']:.6g}，净流入 {b['净流入']:.6g}（自然单位）"
        case "HEP-08":
            for r, h in [(a, p), (b, q)]:
                eq(r["径向曲率"], 8 * h[1] * h[0])
                eq(r["切向曲率"], 0)
            eq(x["tangent"]["势能增量"], a["微扰"] ** 4)
            label = f"径向曲率 {a['径向曲率']}，切向 {a['切向曲率']}（自然单位）"
        case "MAT-01":
            for r, h in [(a, p), (b, q)]:
                eq(math.sin(math.radians(r["掠射角"])), h[1] / (2 * h[0]))
            require("掠射角" not in x["absent"], "forbidden order")
            label = f"掠射角 {a['掠射角']:.4g}°，散射角 {a['散射角']:.4g}°，0.5 nm 无峰"
        case "MAT-02":
            for r, h in [(a, p), (b, q)]:
                eq(r["100强度"], (1 - h[0]) ** 2)
                eq(r["110强度"], (1 + h[0]) ** 2)
            label = f"中心散射因子 {q[0]}，100 强度从零恢复至 {b['100强度']}"
        case "MAT-03":
            for r, h in [(a, p), (b, q)]:
                eq(r["群速"], math.cos(h[0] / 2))
            eq(x["edge"]["群速"], 0)
            eq(x["edge"]["角频率"], 2)
            label = f"边界角频率 2 rad/s，群速 {x['edge']['群速']:.3g} m/s"
        case "MAT-04":
            for r, h in [(a, p), (b, q)]:
                eq(r["轻位移"] + h[0] * r["重位移"], 0)
            eq(x["equal"]["光学支"], x["equal"]["声学支"])
            label = f"等质量折叠边界两支同为 {x['equal']['光学支']:.5g} rad/s"
        case "MAT-05":
            for r, h in [(a, p), (b, q)]:
                eq(r["带宽"], 4 * abs(h[0]))
            eq(x["double"]["态数"], 2 * a["态数"])
            eq(x["double"]["带宽"], a["带宽"])
            eq(x["smooth"]["态数"], a["态数"])
            label = f"16→32 格点，带宽保持 {a['带宽']} eV，改能量窗态数不变"
        case "MAT-06":
            eq((a["电压"] + x["reverse"]["电压"]) / 2, p[3], 3e-14)
            eq(a["霍尔项"], 2 * x["dense"]["霍尔项"], 1e-13)
            label = f"消偏后霍尔项 {a['霍尔项']:.5g} V，浓度翻倍后减半"
        case "MAT-07":
            eq(a["绕数"], 1)
            eq(x["trivial"]["绕数"], 0)
            require("绕数" not in x["critical"], "undefined winding")
            eq(x["critical"]["体隙"], 0)
            label = f"胞间跃迁 1.8 eV 绕数 1，端权重 {a['边界权重']:.4g}，闭隙未定义"
        case "MAT-08":
            eq(abs(a["陈数"]), 1)
            eq(x["reverse"]["陈数"], -a["陈数"])
            require("陈数" not in x["critical"], "undefined Chern")
            eq(x["critical"]["最小隙"], 0)
            label = (
                f"相位反转，陈数 {a['陈数']:.0f}→{x['reverse']['陈数']:.0f}，闭隙未定义"
            )
        case _:
            raise ValueError(code)
    return label, tests


GAPS = {
    "REL": [
        "两端独立印章与同步光路",
        "实体接收站刻痕及声化联动",
        "折返前后光信号直接选时",
        "主轴随时钟变化的联动图",
        "悬停平台与本地标准谱",
        "同束像面和光路同步高亮",
        "探针与偏振动态联动",
    ],
    "AST": [
        "光变最低点直接回看",
        "两张星图与日期基线",
        "手持扇面叠放",
        "曝光与色域可读性",
        "多半径弧线叠合",
        "切换原点前后散点并列",
        "伪彩标尺和光峰锁定",
    ],
    "HEP": [
        "拖动仪器与遮线预测",
        "偏振与光谱钉选",
        "置信带和单例重放",
        "双手动量矢量闭合",
        "圈选峰区与真实 CMS 数据",
        "场切片与相轨迹联动",
        "可移动边界与相位针",
        "探针轴与曲率联动",
    ],
    "MAT": [
        "晶体与倒空间同步旋转",
        "相量与峰区同步高亮",
        "格点选中后的时序联动",
        "双支选择和质心逐帧高亮",
        "核宽调节及能窗拖动",
        "探头剖面上的等势线",
        "手动剪开与逐态回看",
        "条带态点击与实空间联动",
    ],
}


def main():
    prior = old()
    frames = read("dist/frames/visual.json")
    students = teaching(frames)
    visual = frames["reports"]
    require(
        all((Path("dist/controls") / lab / "report.json").is_file() for lab in prior),
        "先完成 task controls",
    )
    acquire()
    report = {}
    for code, science in prior.items():
        raw = read(f"dist/controls/{code}/report.json")
        a, b = raw["a"], raw["b"]
        require(
            raw["id"] == code
            and a["experiment"] == b["experiment"] == code
            and a["model"] == b["model"] == code + "@1"
            and b["parent"] == [a["run_id"], a["tick"]]
            and a["tick"] == b["tick"]
            and a["seed"] == b["seed"]
            and a["units"] == b["units"]
            and sum(u != v for u, v in zip(a["params"], b["params"], strict=True)) == 1,
            f"invalid branch {code}",
        )
        require(
            raw["control"] in raw["preview"] and raw["preview"] == raw["drag"],
            "drag not applied",
        )
        extra = {}
        for lab, name, steps, tick in PLAN:
            if lab != code:
                continue
            v = read(ROOT / code / name / "capture.json")
            r = v["run"]
            require(
                v["steps"] == steps
                and r["tick"] == tick
                and r["model"] == a["model"]
                and r["seed"] == a["seed"]
                and r["units"] == a["units"]
                and r["experiment"] == code,
                "supplement mismatch",
            )
            extra[name] = v
        label, checks = compare(code, raw, extra)
        instruction = students[code]
        path = read(f"dist/paths/{code}.json")
        require(
            path["id"] == code
            and all(
                k in path["keys"]
                for k in ["Menu", "Rewind", "Save", "Load", "Sample", "Compare"]
            )
            and path["resume"]["tick"] > path["a"]["tick"]
            and instruction["closed_before_change"]
            and instruction["status"] == "通过"
            and not instruction["teacher_answer_in_packet"],
            "replay or teaching trace",
        )
        pic = visual[code]
        field, suffix = code.split("-")
        gap = GAPS[field][int(suffix) - (2 if field in ("AST", "REL") else 1)]
        report[code] = {
            "interaction": True,
            "science": True,
            "evidence": label,
            "gap": "待核实或补齐" + gap + "。",
        }
        data = {
            "scope": "合成控制器与主机仪器，未测真实设备或完整分镜",
            "id": code,
            "archive": science,
            "control": raw["control"],
            "control_runs": [a["run_id"], b["run_id"]],
            "new_runs": {k: v["run"]["run_id"] for k, v in extra.items()},
            "comparisons": {
                "columns": ["measured", "reference", "error", "absolute_limit"],
                "rows": checks,
            },
            "reused": {
                "entry": path["id"],
                "replay": path["resume"]["tick"],
                "teaching": instruction["citation"],
                "offscreen": {k: pic[k] for k in ("geometry", "contrast", "pixel")},
            },
        }
        folder = ROOT / code
        folder.mkdir(parents=True, exist_ok=True)
        retain(folder / "evidence.json", data)
    retain(ROOT / "report.json", report)
    print(len(report), len(PLAN), sum(t["checks"] for t in prior.values()))


if __name__ == "__main__":
    main()
