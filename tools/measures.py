"""Check 30 spatial controls against the signed release's archived instruments.

Run after task paths, task controls and task bench. Use --batch NAME to
select one complete dist/bench/NAME directory. Only missing interactions
are collected. The original scientific thresholds and trials remain independent.
Names, units, ticks, control bounds, accepted control deltas and source matter.
Float comparison at equal settings uses roundoff allowance 1e-10 relative,
1e-12 absolute only for the selected parameter values. Fractions for the fixed
statistical experiments use the original 2% and 5% limits. See bench.py.
"""

import argparse
import hashlib
import json
import math
import re
import subprocess
import sys
from pathlib import Path

from evidence_inputs import retain

ROOT = Path("dist/fork-measures")
# Case names reference the preserved *inputs* in the physical plan. Omitted
# selections already have live controls evidence at the prescribed conditions.
PLAN = {
    "MEC-02": ("1-0 2-0 2-1", [240, 600]),
    "MEC-03": ("0 1", [300, 1200]),
    "MEC-04": ("1-0 0-0 0-1", [599, 601]),
    "MEC-05": ("0.5 1", [0, 600, 1200]),
    "MEC-06": ("12 24", list(range(0, 1201, 50))),
    "MEC-07": ("identical 1 2", [120, 400, 1200]),
    "MEC-08": ("1 2 stable", [1200]),
    "EM-02": ("0-0.6 1-0.6 1-0.4 1-0.2", [300]),
    "EM-03": ("0 1 2", [0, 1200]),
    "EM-04": ("1-1 1--1 2-1", [120]),
    "EM-05": ("1000 500", [100, 200]),
    "EM-06": ("40 50 60 damped", [0]),
    "EM-07": ("0 1", [0, 100, 200, 300, 400]),
    "EM-08": ("1-1", [0, 75]),
    "THM-02": ("0.5", [0, 1200]),
    "THM-03": ("300 350", [0, 300, 600, 900, 1200]),
    "THM-04": ("4-1000 16-1000 16-2000", [0, 600, 1200]),
    "THM-05": ("4101", [600, 1200]),
    "THM-07": ("1 2", [0, 50, 1200]),
    "THM-08": ("1 2", [0, 500, 1000, 1200]),
    "FLU-01": ("0-0.5 1-0.5 2-0.5 salt", [1200]),
    "FLU-02": ("0 0.5 0.8 neutral", [1200]),
    "FLU-03": ("inlet throat loss", [1200]),
    "FLU-05": ("1 2", [1200]),
    "FLU-08": ("lift 3", [130, 209]),
}
EXISTING = {"THM-01", "THM-06", "FLU-04", "FLU-06", "FLU-07"}
ALL = set(PLAN) | EXISTING


def data(path):
    return json.loads(Path(path).read_bytes())


def sha(file):
    return hashlib.sha256(Path(file).read_bytes()).hexdigest()


def require(ok, label):
    if not ok:
        raise ValueError(label)


def read_evidence(folder):
    meta = data(folder / "checks.json")
    for kind in ["inputs", "samples"]:
        require(sha(folder / f"{kind}.json") == meta[kind + "_sha256"], kind)
    for name, digest in meta["sources"].items():
        if name.startswith("model/src/"):
            require(sha(name) == digest, name)
    cases = {}
    for item in data(folder / "samples.json"):
        for r in item["recipes"]:
            run = r["run_id"]
            require(run not in cases, "duplicate run")
            cases[run] = r
    return meta, cases


def case_data(batch, lab, label):
    meta, cases = batch
    ids = meta["reports"][lab]["runs"][label]
    runs = [cases[n] for n in ids]
    seed = runs[0]["seed"]
    rows = {}
    for r in runs:
        require(
            r["experiment"] == lab
            and r["schema"] == 2
            and r["model"] == lab + "@1"
            and r["seed"] == seed
            and r["params"] == runs[0]["params"],
            lab,
        )
        for row in r["samples"]:
            require(row["tick"] not in rows, lab)
            rows[row["tick"]] = row["readings"]
    return runs[0]["params"], rows


def folder(lab, key):
    return ROOT / lab / key.replace(".", "p")


def collect(batches, selected):
    packets = []
    for lab in sorted(selected & set(PLAN)):
        keys, planned = PLAN[lab]
        for key in keys.split():
            ticks = [1200] if key == "damped" else planned
            params, rows = case_data(batches[lab], lab, key)
            require(set(ticks) <= rows.keys(), f"{lab} {key} missing reference")
            path = folder(lab, key)
            if not (path / "selection.json").exists():
                packets.append(
                    {
                        "experiment": lab,
                        "label": path.name,
                        "params": params,
                        "ticks": ticks,
                        "slow": lab == "MEC-02" and key == "2-0",
                    }
                )
    if packets:
        ROOT.mkdir(parents=True, exist_ok=True)
        attempt = len(list(ROOT.glob("requests-*.json"))) + 1
        while (ROOT / f"requests-{attempt}.json").exists():
            attempt += 1
        retain(ROOT / f"requests-{attempt}.json", packets)
        print(f"{len(packets)} new instrument cases")
        subprocess.run(
            ["cargo", "run", "--locked", "-p", "app", "--example", "measures"],
            input=json.dumps(packets).encode(),
            check=True,
            timeout=160,
        )


def batch_map(batch=None):
    """A fresh task bench already includes THM-08 resumption.
    Select one entire batch. Never fill holes from a different revision.
    """
    base = Path("dist/bench")
    revision = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], text=True, timeout=10
    ).strip()
    name = batch or revision[:12]
    require(
        re.fullmatch("[0-9a-f]{12}(?:-[0-9]+)?", name),
        "pass the full bench folder basename",
    )
    if not batch:
        require(
            not any(
                re.fullmatch(r"[0-9a-f]{12}-[0-9]+", v.name)
                for v in base.glob(name + "-*")
            ),
            "多个完整批次，请用 --batch 明确选择",
        )
    if batch or (base / name).exists():
        merged = read_evidence(base / name)
        meta = merged[0]
        require(
            meta["revision"].startswith(name[:12])
            and (batch or meta["revision"] == revision),
            "incorrect batch revision",
        )
        require(
            set(meta["reports"]) == ALL | {"EM-01"}
            and {"resume-1", "resume-2"} <= meta["reports"]["THM-08"]["runs"].keys(),
            "run full task bench",
        )
        require(
            all(
                meta["sources"].get(k) == sha(k)
                for k in (
                    "model/examples/bench.rs",
                    "tools/bench.py",
                    "model/src/lab.rs",
                    "model/src/lab/mec.rs",
                    "model/src/lab/em.rs",
                    "model/src/lab/flu.rs",
                    "model/src/lab/thm.rs",
                    "model/src/lab/flu/wake.rs",
                    "model/src/lab/flu/dfg.bin",
                )
            ),
            "stale bench sources",
        )
        return dict.fromkeys(ALL, merged)
    # Only the frozen split campaign has a separate continuation case.
    old = base / "4350ee5f7134"
    extra = base / "2cabfbc1eba6-THM-08"
    require(
        old.is_dir() and extra.is_dir(),
        "先执行 task bench，或传 --batch 完整批次目录名",
    )
    require(
        sha(old / "checks.json")
        == "1a7354dfde8d739ec1c79daffb48a93e50f025f11a8035a260ab4cece667ca94"
        and sha(extra / "checks.json")
        == "97652a53258c1799b96054fab1d4fbf78d9668b2528d029991e937ebf75879b2",
        "unexpected split batch",
    )
    original = read_evidence(old)
    extended = read_evidence(extra)
    return {i: extended if i == "THM-08" else original for i in ALL}


def warning():
    # Keep the original failure intact, bind any recheck to the exact app source.
    label = "1-0p4-r" + sha("app/src/gallery.rs")[:12]
    packet = {
        "experiment": "EM-02",
        "label": label,
        "params": [0.4, 1.0],
        "ticks": [300],
    }
    target = ROOT / "EM-02" / label
    target.parent.mkdir(parents=True, exist_ok=True)
    if not (target / "selection.json").exists():
        subprocess.run(
            ["cargo", "run", "--locked", "-p", "app", "--example", "measures"],
            input=json.dumps([packet]).encode(),
            check=True,
            timeout=120,
        )
    verdict = data(target / "warning.json")
    selected = data(target / "selection.json")
    print(target, verdict)
    require(
        all(verdict.get(mode) is True for mode in ("paired", "normal")),
        "singularity warning hidden",
    )
    require(
        [r[0] for r in selected["samples"][0]["readings"]] == ["负电荷位置"],
        "singular flux must stay absent",
    )


def near(x, v, tol=1e-10):
    require(abs(x - v) < tol, (x, v, tol))


def check_controls(lab, batch):
    # The first control was operated and cancelled through the same spatial
    # hit path as the device. Read its actual saved samples and the independent
    # +/- button path. Captures carry the same trial identity but distinct runs.
    root = Path("dist/controls") / lab
    control = data(root / "report.json")
    cross = data(f"dist/paths/{lab}.json")
    require(
        control["id"] == lab
        and "松开采用" in control["drag"]
        and control["preview"] == control["drag"],
        lab,
    )
    a, b = control["a"], control["b"]
    require(
        a["params"][1:] == b["params"][1:] and a["params"][0] != b["params"][0], lab
    )
    require(
        a["tick"] == b["tick"]
        and a["seed"] == b["seed"] == 4101
        and b["parent"] == [a["run_id"], a["tick"]],
        lab,
    )
    output = {}
    for tag, r in [("a", a), ("b", b)]:
        require(
            r["experiment"] == lab
            and r["model"] == lab + "@1"
            and r["schema"] == 2
            and r["units"] == a["units"],
            lab,
        )
        require(
            r["params"] == cross[tag]["params"]
            and r["samples"] == cross[tag]["samples"],
            lab,
        )
        matches = list((root / "runs").glob(f"{lab}-{r['run_id']}-*.json"))
        require(len(matches) == 1 and data(matches[0]) == r, lab)
        output[tag] = r
    if lab in PLAN:
        keys, planned = PLAN[lab]
        for key in keys.split():
            raw = data(folder(lab, key) / "selection.json")
            params, refs = case_data(batch, lab, key)
            ticks = [1200] if key == "damped" else planned
            require(
                raw["experiment"] == lab
                and raw["schema"] == 2
                and raw["model"] == a["model"]
                and raw["units"] == a["units"]
                and raw["clock"] == a["clock"]
                and raw["seed"] == 4101,
                lab,
            )
            require(
                [s["tick"] for s in raw["samples"]] == ticks
                and raw["tick"] == ticks[-1],
                lab,
            )
            for v, ref in zip(raw["params"], params, strict=True):
                near(v, ref, 1e-12)
            for idx, sample in enumerate(raw["samples"]):
                require(idx + 1 == sample["seq"], lab)
                for (name, x, unit), (channel, y, u) in zip(
                    sample["readings"], refs[sample["tick"]], strict=True
                ):
                    require(name == channel and unit == u and u, lab)
                    # Exact zero after ten decimal slider steps can round
                    # to +/-1e-16. Apply only the original bench.py absolute
                    # m/s and joule inequalities for those channels.
                    if (
                        y == 0
                        and lab in ("MEC-04", "MEC-05")
                        and name in ("甲横速", "乙横速", "总动能", "执行功")
                    ):
                        near(x, 0, 0.005 if u == "m/s" else 1e-10)
                    else:
                        require(
                            math.isclose(x, y, rel_tol=1e-10, abs_tol=0),
                            (lab, name, x, y),
                        )
            output[key] = raw
    return output


def step(f, x):
    """Fourth-order Richardson extrapolation of explicit midpoint.
    Six substeps on the fine path. Independent of the application's RK4.
    """

    def integrate(n):
        h = 1 / (240 * n)
        u = x
        v = tuple(a + h * b for a, b in zip(u, f(u)))
        for _ in range(1, n):
            u, v = v, tuple(a + 2 * h * b for a, b in zip(u, f(v)))
        return tuple((a + b + h * c) / 2 for a, b, c in zip(u, v, f(v)))

    return tuple((9 * b - a) / 8 for a, b in zip(integrate(2), integrate(6)))


def chaos(lab, rows):
    # Compare short-time quantities only. The first 10%-length threshold
    # crossing must agree to within 2 integration steps, the original archived
    # bracket is coarser. Never require the long trajectory to be pointwise equal.
    if lab == "MEC-08":
        state = (1.0, 1.0, 1.0)

        def flow(u):
            x, y, z = u
            return (10 * (y - x), x * (28 - z) - y, x * y - 8 * z / 3)

        for _ in range(240):
            state = step(flow, state)
        near(rows[12]["状态范数"], math.hypot(*state), 0.001)
        return math.hypot(*state)

    def pendulum(u):
        a, b, p, q = u
        c = math.cos(a - b)
        d = math.sin(a - b)
        # Solve the 2x2 mass matrix by Cramer's rule.
        w = -2 * 9.81 * math.sin(a) - d * q * q
        v = -9.81 * math.sin(b) + d * p * p
        return p, q, (w - c * v) / (2 - c * c), (2 * v - c * w) / (2 - c * c)

    def tip(state):
        a, b = state[:2]
        return math.sin(a) + math.sin(b), math.cos(a) + math.cos(b)

    a = (2.0, 2.0, 0.0, 0.0)
    b = (2.0, 2.0 + math.radians(0.01), 0.0, 0.0)
    for n in range(1, 240 * 20 + 1):
        a, b = step(pendulum, a), step(pendulum, b)
        separation = math.dist(tip(a), tip(b))
        if n == 480:
            near(rows[120]["端点距离"], separation, 1e-5)
        if separation > 0.1:
            near(rows[1200]["首次分离"], n / 240, 2 / 240)
            return n / 240
    raise ValueError("no threshold")


def describe(i, r, source):
    def read(k, field, j=-1):
        return next(v for n, v, _ in r[k]["samples"][j]["readings"] if n == field)

    def metric(label):
        return next(v["value"] for v in source["checks"] if v["test"] == label)

    v = read
    match i:
        case "MEC-02":
            a, b = v("1-0", "落地时刻"), v("2-0", "落地时刻")
            f = v("2-0", "水平位移") / v("1-0", "水平位移")
            near(a, b, 1 / 1200)
            near(f, 2, 0.02)
            require(v("2-1", "落地时刻") > a, i)
            return (
                f"慢放与常速落地 {b:.6f}、{a:.6f} s，射程比 {f:.3f}，有阻 {v('2-1', '落地时刻'):.5f} s",
                "接球盘落点操作未验。",
            )
        case "MEC-03":
            for k in ("0", "1"):
                near(v(k, "接触点速度"), 0, 1e-10)
            near(v("0", "甲速度"), v("1", "丙速度"))
            return (
                f"换芯前甲、换后丙 {v('1', '丙速度'):.5g} m/s，接触点静止",
                "截面质量分布与接触箭头未完整复核。",
            )
        case "MEC-04":
            loss = v("0-0", "总动能", 0) - v("0-0", "总动能")
            near(loss, 0.25)
            return (
                f"非弹性两盘各 {v('0-0', '甲横速'):.3g} m/s，损失 {loss:.3g} J，质心系余速绝对值 {abs(v('0-1', '甲横速')):.2g} m/s",
                "质心系用面板切换，标记手捏操作未验。",
            )
        case "MEC-05":
            return (
                f"停稳角速比 {v('0.5', '角速度') / v('1', '角速度'):.3g}，中段径向能 {v('0.5', '径向能', 1):.4g} J，执行功 {v('0.5', '执行功'):.3g} J",
                "等时角标和拖动受力的对应未验。",
            )
        case "MEC-06":
            return (
                f"24 扇区最大相对误差 {metric('12 area'):.4g} 到 {metric('24 area'):.4g}，近远速比 {metric('24 speed ratio'):.4g}",
                "立起与扇区叠放未验。",
            )
        case "MEC-07":
            return (
                f"相同初值末距 {v('identical', '端点距离'):.3g} m，粗细步分离 {v('1', '首次分离'):.5g}、{v('2', '首次分离'):.5g} s",
                "首次分离不能证明混沌，未作长期同轨断言。",
            )
        case "MEC-08":
            return (
                f"ρ=0.5 末范数 {v('stable', '状态范数'):.4g}，ρ=28 正翼占比 {v('1', '正翼占比'):.5g}、{v('2', '正翼占比'):.5g}",
                "无量纲。转动剖面的正向穿越事件未逐个追查。",
            )
        case "EM-02":
            return (
                f"球面与立方体通量 {v('0-0.6', '总通量'):.6g}、{v('1-0.6', '总通量'):.6g} V m，穿面暂停",
                "首次 x=0.4 m 时 A/B 提示遮住奇点，关 A 后可见。未核对同形加密。",
            )
        case "EM-03":
            return (
                f"直、弧、等势做功 {v('0', '场功'):.7g}、{v('1', '场功'):.7g}、{v('2', '场功'):.3g} nJ",
                "自由绘制两条路径和剖切未验。",
            )
        case "EM-04":
            return (
                f"横速翻倍半径比 {v('2-1', '回旋半径') / v('1-1', '回旋半径'):.4g}，反号角速度 {v('1--1', '角速度'):.4g} rad/s",
                "螺旋为解析解，无积分步长可减半。截面环手测未验。",
            )
        case "EM-05":
            return (
                f"1 RC 板压 {v('1000', '板压'):.6g} V，两电流差 {v('1000', '位移电流') - v('1000', '导线电流'):.2g} A",
                "积分环位置与跨面变形未验。",
            )
        case "EM-06":
            return (
                f"40、50、60 Hz 峰值 {v('50', '有效电流'):.4g} A，加倍电阻后 {v('damped', '有效电流'):.4g} A",
                "相量图半功率点与隐藏电感未验。",
            )
        case "EM-07":
            return (
                f"整周机械功和热量各 {metric('power balance'):.6g} J，开路电动势峰 {v('1', '电动势', 1):.5g} V",
                "手摇驱动和力矩触感未验。",
            )
        case "EM-08":
            return (
                f"双探针求速 {metric('time of flight'):.9g} m/s，能流比 {v('b', '平均能流') / v('a', '平均能流'):.5g}，驻波无峰时差",
                "三个独立比例尺未逐层核对。",
            )
        case "THM-01":
            speed = v("a", "乙方均根速") / v("a", "甲方均根速")
            energy = v("a", "乙平均动能") / v("a", "甲平均动能")
            near(v("b", "乙方均根速") / v("a", "乙方均根速"), math.sqrt(4 / 5))
            return (
                f"每箱 {int(v('a', '各箱样本'))} 份，四倍质量方均根速比 {speed:.5g}，能量比 {energy:.5g}",
                "保留各轴矩，逐粒子速度档和投影读图未验。",
            )
        case "THM-02":
            return (
                f"体积减半等温和绝热压比 {v('0.5', '等温压比'):.5g}、{v('0.5', '绝热压比'):.5g}",
                "快速手势是否正确区别准静态过程未验。",
            )
        case "THM-03":
            return (
                f"四段闭合积分效率 {metric('300 efficiency'):.6g}，冷源改至 350 K 后 {metric('350 efficiency'):.6g}",
                "沿时钟过四段，未验证手动连接每一热源。",
            )
        case "THM-04":
            return (
                f"1000 粒子平衡熵差 {v('4-1000', '平衡熵差预测'):.5g} J/K，改分箱不变，2000 粒子翻倍",
                "平衡熵差是解析预测。独立抽板与切片未验。",
            )
        case "THM-05":
            require(v("a", "独立轨迹") == 10000, i)
            near(v("b", "总均方位移") / v("a", "总均方位移"), 1.5)
            return (
                f"10000 轨迹，前半推断 D={v('4101', '总均方位移', 0) / 6:.4g} m²/s，2 s 总均方位移 {v('4101', '总均方位移'):.5g} m²",
                "单轨追踪和统计椭球抓放未验。",
            )
        case "THM-06":
            near(v("b", "对数幅比") / v("a", "对数幅比"), 4)
            near(v("b", "平均温度"), v("a", "平均温度"))
            return (
                f"模态 2 对 1 衰减时间比 {metric('decay time ratio'):.4g}，平均温度 {v('b', '平均温度'):.4g} K",
                "探针转动、展平及热流反向未完整核对。",
            )
        case "THM-07":
            return (
                f"热导翻倍弛豫时间比 {metric('double conductance'):.5g}，两平衡温度 {v('1', '热端温度'):.7g}、{v('2', '热端温度'):.7g} K",
                "热块接触动作和熵变面积未验。",
            )
        case "THM-08":
            return (
                f"质量加倍，融化平台 {metric('1 plateau'):.3g}、{metric('2 plateau'):.3g} s，中段恢复核对至 720 s",
                "界面仅示意质量分数，未核对头显逐步刮开操作。",
            )
        case "FLU-01":
            return (
                f"0.5 m 三容器 {v('0-0.5', '表压'):.5g} Pa，密度改为 1200 后 {v('salt', '表压'):.5g} Pa",
                "容器壁法向和跨容器切片未验。",
            )
        case "FLU-02":
            return (
                f"漂浮排量 {v('0', '排量'):.3g} m³，完全浸没后浮力 {v('0.5', '浮力'):.4g}、{v('0.8', '浮力'):.4g} N",
                "手压反馈与量筒副本未验。",
            )
        case "FLU-03":
            return (
                f"喉部速比 {metric('continuity'):.3g}，压降 {metric('static pressure'):.6g} Pa，有损总压损失 {v('loss', '总压损失'):.5g} Pa",
                "双手收窄及染料流线时窗未验。",
            )
        case "FLU-04":
            near(v("b", "流量") / v("a", "流量"), 16)
            return (
                f"两管 Re={v('a', '雷诺数'):.3g}、{v('b', '雷诺数'):.3g}，流量比 {metric('throughput'):.4g}",
                "双对数逐试次连线与剖面抽取未验。",
            )
        case "FLU-05":
            return (
                f"中面速度 {v('1', '切向速度'):.3g} m/s，板距减半剪应力 {v('1', '剪应力'):.4g} 到 {v('2', '剪应力'):.4g} Pa",
                "上板速度锁定和空间切片未验。",
            )
        case "FLU-06":
            near(v("b", "球速") / v("a", "球速"), 4, 0.04)
            return (
                f"末段位移求速比 {metric('terminal speed ratio'):.5g}，大球 Re={v('b', '雷诺数'):.4g}",
                "未验证用户移动两道测速门。",
            )
        case "FLU-07":
            for k in ("a", "b"):
                near(
                    r[k]["params"][0] ** 2 * 0.2**2 / (2 * v(k, "相对高度")), 9.81, 0.01
                )
            return (
                f"两转速拟合 g={metric('2 fitted gravity'):.5g}、{metric('4 fitted gravity'):.5g} m/s²",
                "共转视图切换和隐去重力提示未验。",
            )
        case "FLU-08":
            return (
                f"25–30 s，{len(source['details']['valleys'])} 个升力谷，取两谷间隔 {v('3', '模拟时刻') - v('3', '模拟时刻', 0):.4g} s",
                "二维给定工况。未证明原始格子求解器网格收敛，未验真实头显拖谷。",
            )
        case _:
            raise ValueError(i)


def report(batches):
    output = {}
    details = {}
    for lab in sorted(ALL):
        batch = batches[lab]
        source = batch[0]["reports"][lab]
        require(source["ok"] and source["checks"], lab)
        for item in source["checks"]:
            err = abs(item["expected"] - item["value"])
            require(
                item["error"] == err
                and item["ok"]
                and item["unit"]
                and (err < item["tolerance"] if item["tolerance"] else err == 0),
                lab,
            )
        r = check_controls(lab, batch)
        evidence, gap = describe(lab, r, source)
        if lab in ("MEC-07", "MEC-08"):
            samples = case_data(batch, lab, "1")[1]
            estimate = chaos(
                lab, {t: {k: v for k, v, _ in row} for t, row in samples.items()}
            )
            evidence += f"，独立积分{'分离秒数' if lab == 'MEC-07' else '首单位时间范数'} {estimate:.6g}"
        # A warning hidden by A/B fails even though standalone mode passes.
        passed = True
        if lab == "EM-02":
            w = data(folder(lab, "1-0.4") / "warning.json")
            passed = w["normal"] and w["paired"]
            if passed:
                gap = "奇点提示在普通与 A/B 模式均可见，仍缺同形网格加密操作。"
        output[lab] = {
            "interaction": passed,
            "science": True,
            "evidence": evidence,
            "gap": gap,
        }
        details[lab] = {
            "input": "synthetic Touch via Lab::frame",
            "runs": {
                k: {
                    "run": v["run_id"],
                    "settings": v["params"],
                    "units": v["units"],
                    "ticks": [s["tick"] for s in v["samples"]],
                }
                for k, v in r.items()
            },
            "source_revision": batch[0]["revision"],
            "reference_runs": source["runs"],
            "checks": source["checks"],
        }
    require(len(output) == 30, "incomplete report")
    for tag, doc in [("details", details), ("report", output)]:
        retain(ROOT / f"{tag}.json", doc)
    print(
        "30 labs,",
        sum(x["interaction"] for x in output.values()),
        "interaction,",
        sum(x["science"] for x in output.values()),
        "instrument benchmarks",
    )


def main(args):
    if args == ["--paired-warning"]:
        warning()
        return
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--batch", help="dist/bench 下的完整批次目录名，默认取本次提交")
    cli.add_argument("ids", nargs="*", help="仅补缺少的指定操作，完整后自动归档")
    opts = cli.parse_args(args)
    require(set(opts.ids) <= ALL, "unknown lab")
    selected = set(opts.ids) if opts.ids else ALL
    require(
        all(
            (Path("dist/controls") / lab / "report.json").is_file()
            and (Path("dist/paths") / f"{lab}.json").is_file()
            for lab in selected
        ),
        "请先运行 task paths 与 task controls",
    )
    batches = batch_map(opts.batch)
    collect(batches, selected)
    if opts.ids and any(
        not (folder(lab, key) / "selection.json").is_file()
        for lab, (keys, _) in PLAN.items()
        for key in keys.split()
    ):
        print("已补指定操作。其余题完成后再整批汇总。")
        return
    report(batches)


if __name__ == "__main__":
    main(sys.argv[1:])
