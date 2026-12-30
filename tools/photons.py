"""Audit supplementary *host* input paths for four domains, 02..08.

Run the photons example after task paths, controls, interference, reference
and visual. Existing SCI-07 results are reused by digest; they are not
regenerated, nor does input agreement substitute for an independent check.
Matching ticks, trial seeds, channel names, units and counts must agree.
Only floating point dial rounding up to 1e-10 and scalar readings up to
1e-9 absolute are allowed, as in the source identity checks. Per-problem
science tolerances remain those declared in tools/interference.py.

Outputs are column evidence. No complete experiment, Quest or teacher verdict.
"""

import csv
import hashlib
import json
import math
import subprocess
from pathlib import Path

DIST = Path("dist")
OUT = DIST / "fork-photons"
IDS = {f"{group}-{i:02}" for group in ("WAV", "OPT", "QM", "QO") for i in range(2, 9)}


def read(path):
    return json.loads(path.read_bytes())


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def require(cond, why):
    if not cond:
        raise ValueError(why)


def identity(row):
    err = abs(row["actual"] - row["expected"])
    return math.isfinite(err) and err == row["abs_error"] and err <= row["limit"]


def prior(code, benchmark, visual, teaching, reference):
    file = DIST / "interference" / (code + ".json")
    require(digest(file) == benchmark["sha256"], "原仪器样本摘要不符")
    prior_rows = read(file)
    require(
        benchmark["checked"] and benchmark["rejected_corrupt_copy"],
        "未通过独立复算及反例",
    )
    for packet, audit in zip(prior_rows, benchmark["runs"], strict=True):
        rec = packet["recipe"]
        require(
            packet["restored"]
            and packet["tamper_rejected"]
            and audit["model"] == rec["model"] == code + "@1"
            and audit["run"] == rec["run_id"]
            and audit["inputs"] == rec["params"]
            and audit["clock"] == rec["clock"]
            and audit["units"] == rec["units"]
            and audit["sample_count"] == len(rec["samples"])
            and audit["seed"] == rec["seed"]
            and audit["worst"]
            and all(identity(x) for x in audit["worst"].values()),
            "仪器原始样本、来源或误差无效",
        )
    controls = read(DIST / "controls" / code / "report.json")
    path = read(DIST / "paths" / (code + ".json"))
    require(
        controls["id"] == path["id"] == reference["id"] == code
        and controls["preview"] == controls["drag"]
        and controls["control"] in controls["preview"]
        and "松开采用" in controls["drag"]
        and controls["b"]["parent"] == [controls["a"]["run_id"], controls["a"]["tick"]],
        "未找到原抓取与取消案例",
    )
    for key in ("a", "b"):
        a, b = controls[key], path[key]
        require(
            a["params"] == b["params"]
            and a["samples"] == b["samples"]
            and a["seed"] == b["seed"]
            and a["source"] == "Manual",
            "抓取记录与按钮操作不同",
        )
    require(
        path["resume"]["tick"] > path["a"]["tick"]
        and "Load" in path["keys"]
        and path["missing"]
        and path["question"]
        and path["hint"]
        and teaching["id"] == code
        and teaching["status"] == "通过"
        and teaching["closed_before_change"]
        and not teaching["teacher_answer_in_packet"]
        and not teaching["transfer_hint"],
        "缺少回放或隐藏答案的练习",
    )
    require(
        reference["checks"] and all(c["passed"] for c in reference["checks"]),
        "独立样本未通过",
    )
    require(
        visual["geometry"] and visual["pixel"] and visual["contrast"],
        "原视觉见证不完整",
    )
    for frame in (visual["reference"], "later"):
        ref = visual[frame]
        for suffix, key in (("png", "png_sha256"), ("json", "data_sha256")):
            require(
                digest(DIST / "frames" / f"{code}-{frame}.{suffix}") == ref[key],
                "帧摘要过期",
            )
    return [p["recipe"] for p in prior_rows]


def capture(code, recipes):
    target = OUT / code
    visits = read(target / "visits.json")
    cases = {}
    saved = []
    max_error = 0
    previous = None
    for visit in visits:
        case = visit["index"]
        ref = recipes[case]
        require(
            case not in cases and visit["reference"] == ref["run_id"], "重复或过期基准"
        )
        name = visit["file"]
        require(
            name.startswith(code + "-")
            and all(x.isdigit() for x in name.split("-")[2:]),
            "归档路径错误",
        )
        file = target / "runs" / (name + ".json")
        csv_file = file.with_suffix(".csv")
        rec = read(file)
        require(
            rec["source"] == "Manual"
            and rec["experiment"] == code
            and all(
                rec[k] == ref[k]
                for k in ("seed", "model", "units", "clock", "rng", "schema")
            )
            and all(
                abs(a - b) < 1e-10
                for a, b in zip(rec["params"], ref["params"], strict=True)
            ),
            "参数、模型或随机流不符",
        )
        action = visit["action"]
        if previous:
            changed = [
                i
                for i, (x, y) in enumerate(
                    zip(rec["params"], previous["params"], strict=True)
                )
                if abs(x - y) > 1e-10
            ]
            require(
                changed == [action["field"]]
                and action["unit"] == rec["units"][changed[0]]
                and action["input"] in ("drag", "panel")
                and action["steps"] != 0
                and rec["run_id"] != previous["run_id"],
                "对照改变多个变量",
            )
            if action["input"] == "drag" or abs(action["steps"]) == 1:
                require(
                    rec["parent"] == [previous["run_id"], previous["tick"]],
                    "父运行不匹配",
                )
        previous = rec
        samples = {s["tick"]: s["readings"] for s in ref["samples"]}
        records = rec["samples"]
        require(
            records
            and records[-1]["tick"] == rec["tick"]
            and all(r["seq"] == i + 1 for i, r in enumerate(records)),
            "采样次序不符",
        )
        cases[case] = []
        expected = []
        for row in records:
            group = {}
            for j, (current, source) in enumerate(
                zip(row["readings"], samples[row["tick"]], strict=True)
            ):
                key, value, unit = current
                error = abs(value - source[1])
                require(
                    key == source[0] and unit and unit == source[2] and error <= 1e-9,
                    "读数或量纲不符",
                )
                max_error = max(max_error, error)
                group[key] = value
                expected.append(
                    (key, unit, value, row["tick"], f"{rec['run_id']}.{row['seq']}.{j}")
                )
            cases[case].append(group)
        with csv_file.open(encoding="utf8", newline="") as f:
            for row, (key, unit, value, tick, identity_id) in zip(
                csv.DictReader(f), expected, strict=True
            ):
                require(
                    row["experiment"] == code
                    and int(row["run_id"]) == rec["run_id"]
                    and row["sample_id"] == identity_id
                    and int(row["tick"]) == tick
                    and row["channel"] == key
                    and row["unit"] == unit
                    and row["origin"] == "simulation"
                    and float(row["value"]) == value,
                    "CSV 与抓取结果不符",
                )
        saved.append(
            {
                **visit,
                "run": rec["run_id"],
                "ticks": [r["tick"] for r in records],
                "json_sha256": digest(file),
                "csv_sha256": digest(csv_file),
            }
        )
    require(len(cases) >= 2, "缺少对照")
    return cases, saved, max_error


def summarize(code, rows):
    def val(i, key, j=-1):
        return rows[i][j][key]

    def group(indices, key, j=-1):
        return "/".join(f"{val(i, key, j):.6g}" for i in indices)

    match code:
        case "WAV-02":
            return (
                f"固定/自由端反射峰 {group([0, 1], '反射')} mm，端位移与自由端斜率均为零。",
                "完整时空图与隐藏边界任务未验。",
            )
        case "WAV-03":
            return (
                f"三阶内节点包络均小于 1e-14 mm，张力四倍时基频 {group([0, 3], '基频')} Hz。",
                "手动落点标记和改弦长的教学操作未验。",
            )
        case "WAV-04":
            return (
                f"基频 {group([0, 1], '基频')} Hz，次峰 {group([0, 1], '次峰')} Hz，闭端位移 {val(1, '位移', 0):g} µm。",
                "隐藏端口后的自主辨管和腕图未验。",
            )
        case "WAV-05":
            return (
                f"反向后右探头 {group([0, 1], '右探头')} Hz，左探头 {group([0, 1], '左探头')} Hz。",
                "通过反向运动换前后关系，未独立移动两个接收器。",
            )
        case "WAV-06":
            intervals = [
                next(
                    t
                    for t, r in zip([0.25, 0.5, 1], rows[i][1:], strict=True)
                    if abs(r["包络"] - 2) < 1e-9
                )
                for i in (0, 3)
            ]
            return (
                f"差频 2/1 Hz，强峰间隔 {intervals[0]:g}/{intervals[1]:g} s。仅有双源谱线。",
                "遮去频谱后的独立解释未验。",
            )
        case "WAV-07":
            ratios = [val(i, "群速") / val(i, "相速") for i in [0, 1]]
            return (
                f"深水/线性群相速比 {ratios[0]:.6g}/{ratios[1]:.6g}。",
                "双手联动谱宽及时间图过门标记未验。",
            )
        case "WAV-08":
            return (
                f"相位梯度反向主峰 {group([1, 2], '主峰角')} rad，间距一波长时正侧/端射幅比 {group([3, 4], '探针幅比')}。",
                "半球剖切及目标方向拖动未验。",
            )
        case "OPT-02":
            return (
                f"实像/虚像像距 {group([0, 1], '像距')} m，焦点无有限像距。",
                "双手同时移动屏与物的独立验收未做。",
            )
        case "OPT-03":
            return (
                f"越过临界角后法向透射率 {val(0, '法向透射率'):g}，相对场幅 {val(0, '相对场幅'):.6g}。",
                "场相位传播及剖面放大交互未验。",
            )
        case "OPT-04":
            return (
                f"中片 0°/45°/90° 末强 {group([1, 0, 2], '末强')}，首片后归一。",
                "分段场强箭头标度未验。",
            )
        case "OPT-05":
            return (
                f"镜移 0/150/300/−300 nm，中心强度 {group([0, 5, 6, 1], '中心强度')}。",
                "手轮倍率与隐藏方向操作未验。",
            )
        case "OPT-06":
            return (
                f"膜厚 0/100/200/300/400 nm，反射率 {group([1, 0, 3, 4, 5], '反射率')}。",
                "白光谱及颜色近似说明未验。",
            )
        case "OPT-07":
            return (
                f"30° 两级重合，缝数 8/16，半宽正弦 {group([1, 3], '六百纳米半宽正弦')}。",
                "独立一级谱旁证未通过手柄操作复现。",
            )
        case "OPT-08":
            return (
                f"两处遮挡后强度 {group([1, 3], '像面强度')}，放行后 {group([0, 2], '像面强度')}。",
                "边带屏蔽已核，独立圆孔移动和逐模播放未验。",
            )
        case "QM-02":
            return (
                f"初宽 1/0.5，自然单位 t=2 宽度 {group([0, 1], '位置宽度')}，动量宽度 {group([0, 1], '动量宽度')}。",
                "独立动量测量批次与双手压窄未验。",
            )
        case "QM-03":
            return (
                f"混合左半概率 {val(1, '左半概率'):g}，阱宽翻倍周期 {group([0, 2], '拍频周期')}（自然单位）。",
                "单次随机相位制备与能量条双手操作未验。",
            )
        case "QM-04":
            return (
                f"垒宽翻倍后透射 {group([0, 1], '右侧概率')}，高能尾 {val(0, '高能尾'):.6g}。",
                "独立加密验证透射谱与三区概率，未验产品网格加密及有符号净通量。",
            )
        case "QM-05":
            return (
                f"中心探针激发态密度 {val(0, '激发态密度'):g}，离轴 {val(2, '激发态密度'):.6g}，宽度 {val(2, '宽度'):.6g}（自然单位）。",
                "经典小球同步和相空间坐标辨识未验。",
            )
        case "QM-06":
            return (
                f"2a₀ 球壳 2s/2p 径向密度 {group([0, 2], '径向密度')} a₀⁻¹，阈值变化后不变。",
                "穿核剖面及房间尺度手动缩放未验。",
            )
        case "QM-07":
            return (
                f"x 轴联合/条件概率 {val(0, '联合频率'):.6g}/{val(0, '末级条件'):.6g}，中级通过 {val(0, '中数'):g}/16384。",
                "仅核对虚拟计数与筛选，视角旋转保持性未验。",
            )
        case "QM-08":
            return (
                f"反向闭合相位 {group([0, 1], '闭合几何相位')} rad，非绝热时不报预测。",
                "未验实际跃迁动力学及干涉条纹位移。",
            )
        case "QO-02":
            return (
                f"三源 g²(0) {group([0, 1, 2], '二阶关联')}，暗计数/饱和后 {group([5, 6], '二阶关联')}。",
                "计数协议与延迟已核，动态图上误差条未验。",
            )
        case "QO-03":
            return (
                f"相移 0/π 左口 {group([0, 1], '左口')} 次，撤去后 {group([3, 4], '左口')}/16384。",
                "固定记录的表达基底切换未验。",
            )
        case "QO-04":
            return (
                f"65536 次，纠缠/混态 CHSH {group([0, 1], '联合量')}，纠缠标准误 {val(0, '标准误估计'):.6g}。",
                "模拟关联，未验证手工配对及四表联动。",
            )
        case "QO-05":
            return (
                f"未发消息合态长度 {val(0, '模型合态长度'):g}，发送后首分支保真 {group([6, 7], '保真零')}。",
                "六种输入有主机复算，手柄换表仅验证第一输入，真实课堂未测。",
            )
        case "QO-06":
            return (
                f"正交差分方差 {group([0, 1], '差分方差')}，效率半数时 {group([2, 3], '差分方差')}。",
                "独立相位抽样与直方图有证据，原始两路电流未导出。",
            )
        case "QO-07":
            return (
                f"第一次极小及移至波节，激发数 {group([0, 5], '激发数')}/16384。",
                "独立时长交互完成，时间点误差区间的空间联动未验。",
            )
        case "QO-08":
            return (
                f"纯态/混态对角差 {group([0, 3], '对角差')}，纯态向量长度 {val(0, '原始长度'):.8g} 约束至 {val(0, '拟合长度'):g}。",
                "正视抓点重叠须侧向操作，三轴不确定区域未验。",
            )
    raise ValueError(code)


def main():
    benchmark = read(DIST / "interference/report.json")
    visual = read(DIST / "frames/visual.json")
    teacher = {x["id"]: x for x in read(DIST / "handout-9615239/audit.json")["cases"]}
    reference = read(DIST / "tour/reference.json")
    points = {x["id"]: x for x in reference["results"]}
    require(visual["audit_revision"] == reference["revision"], "离屏与主机版本不同")
    require(set(benchmark["experiments"]) == IDS, "缺失实验")
    # The protocol revision only added a panel action. Reject any change to
    # the samples, solver, recorder or dependency graph without reassessment.
    changed = subprocess.check_output(
        [
            "git",
            "diff",
            "--name-only",
            benchmark["revision"],
            "--",
            "model/src/lab",
            "model/src/lab.rs",
            "Cargo.lock",
            "model/Cargo.toml",
        ],
        text=True,
        timeout=10,
    )
    require(not changed, f"求解或依赖变化，需重核 {changed}")
    summary = {}
    detail = {}
    for code in sorted(IDS):
        try:
            cases = prior(
                code,
                benchmark["experiments"][code],
                visual["reports"][code],
                teacher[code],
                points[code],
            )
            rows, receipts, error = capture(code, cases)
            evidence, gap = summarize(code, rows)
            summary[code] = {
                "interaction": True,
                "science": True,
                "evidence": evidence,
                "gap": gap,
            }
            detail[code] = {
                "receipts": receipts,
                "max_readout_delta": error,
                "host_cases": len(cases),
                "solver_receipt": benchmark["experiments"][code]["sha256"],
                "control_sha256": digest(DIST / "controls" / code / "report.json"),
                "bound": 1e-9,
            }
        except (
            ValueError,
            KeyError,
            IndexError,
            OSError,
            ArithmeticError,
            TypeError,
            StopIteration,
        ) as err:
            summary[code] = {
                "interaction": False,
                "science": False,
                "evidence": "未通过证据关联",
                "gap": str(err),
            }
            print(code, err)
    for name, data in (("report", summary), ("audit", detail)):
        (OUT / f"{name}.json").write_text(
            json.dumps(data, indent=2, ensure_ascii=False, allow_nan=False) + "\n",
            encoding="utf8",
        )
    print(
        len(detail),
        "subjects",
        sum(len(d["receipts"]) for d in detail.values()),
        "input conditions",
    )
    require(detail.keys() == IDS, "未完成对照")


if __name__ == "__main__":
    main()
