# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow==13.0.0"]
# ///
"""VIS-02 independent registration of existing left-eye frame artefacts.

Read-only. Keep visual.py's 2e-5 geometry tolerance and ±3 pixel/code rule.
Integers reconstructed from bar heights must agree within 0.01 counts (the
pre-existing histogram threshold). Sum n rounded vertices with n*EPS bound.
No missing or occluded reference is promoted to a positive ink result.
"""

import itertools
import json
import math
from hashlib import sha256
from pathlib import Path

from PIL import Image
from visual import EPS, ink, local

ROOT = Path("dist")
FR = ROOT / "frames"
GOLD, MINT, BLUE, PINK, WHITE = 0xFFBD59, 0x47ECD0, 0x64BCFF, 0xFF8698, 0xE4F2FF


def read(p):
    return json.loads(p.read_bytes())


def digest(p):
    return sha256(p.read_bytes()).hexdigest()


def check(condition, msg):
    if not condition:
        raise ValueError(msg)


def near(v, target, tol=EPS):
    check(abs(v - target) < tol, f"observed {v}, expected {target} ± {tol}")


class Frame:
    def __init__(self, lab, tag, record):
        self.lab = lab
        self.tag = tag
        path = FR / f"{lab}-{tag}.json"
        image = path.with_suffix(".png")
        check(
            digest(path) == record["data_sha256"]
            and digest(image) == record["png_sha256"],
            "stale geometry or image",
        )
        row = read(path)
        check(
            row["params"] == record["params"]
            and row["tick"] == record["tick"]
            and record["geometry"],
            "invalid selection",
        )
        self.p = row["params"]
        self.tick = row["tick"]
        self.v = {k: x for k, x, _ in row["readings"]}
        self.units = {k: u for k, _, u in row["readings"]}
        self.raw = row

        def point(q):
            return local(q, lab == "WAV-01")

        self.lines = [(point(p), point(q), c) for p, q, c in row["lines"][9:]]
        self.points = [(point(p), r / 0.88, c) for p, r, c in row["points"]]
        self.trace = {
            "frame": path.as_posix(),
            "tick": self.tick,
            "landmarks": [v["label"] for v in record["probes"]],
            "ink": record["pixel"],
            "sha256": record["png_sha256"],
        }

    def point(self, pos):
        check(
            any(math.dist(pos, p) < EPS for p, _, _ in self.points),
            f"{self.lab} missing point {pos}",
        )

    def line(self, a, b, color=None):
        check(
            any(
                (color is None or c == color)
                and math.dist(p, a) < EPS
                and math.dist(q, b) < EPS
                for p, q, c in self.lines
            ),
            f"{self.lab} missing line {a} {b}",
        )


def hist_pair(frames, report):
    # Independent count reconstruction for the built-in unfiltered five-line
    # mass source. First bin centre = 0.13 and spacing = 0.08 local units.
    bars = []
    for r in frames:
        check(
            r.p == [0, 10, 0, 1]
            and r.v["总数"] == r.v["窗内"] == r.v["入选"] == r.tick,
            "wrong mass sample",
        )
        check(
            r.v["窗起点"] == 70 and r.v["箱宽"] == 4 and r.units["箱宽"] == "GeV",
            "window",
        )
        hist = []
        raw = r.raw["lines"][9:]
        with Image.open(FR / f"HEP-05-{r.tag}.png") as image:
            px = image.load()
            for j in range(10):
                x = 0.13 + j * 0.08
                ((a, b, c),) = [
                    v
                    for v in raw
                    if v[2] == MINT and math.dist(local(v[0]), (x, -0.48, 0)) < EPS
                ]
                near(local(b)[0], x)
                near(local(b)[2], 0)
                v = (b[1] - a[1]) / 0.88 * max(1, r.tick)
                count = round(v)
                near(v, count, 0.01)
                hist.append(count)
                if count:
                    for ratio in (0.25, 0.5, 0.75):
                        check(
                            ink(
                                px,
                                tuple(a[k] + ratio * (b[k] - a[k]) for k in range(3)),
                                c,
                                False,
                            ),
                            f"missing visible bin {j}",
                        )
                else:
                    check(
                        a == b
                        and not any(
                            ink(px, (a[0], a[1] + 0.88 * h / 20, a[2]), c, False)
                            for h in range(1, 20)
                        ),
                        f"false count in bin {j}",
                    )
        expected = [0] * 10
        for i in range(r.tick):
            expected[(80 + (i % 5) * 5 - 70) // 4] += 1
        check(hist == expected and sum(hist) == r.tick, "mass bin frequencies")
        bars.append(
            {
                "tick": r.tick,
                "bins": hist,
                "nonempty": sum(n > 0 for n in hist),
                "total": sum(hist),
            }
        )
    check(bars[0]["tick"] == 0 < bars[1]["tick"], "invalid sequence")
    return {
        "id": "HEP-05",
        "original_pixel": report["pixel"],
        "original_initial_pixel": report["initial"]["pixel"],
        "occupancy": bars,
        "bar_check": True,
        "frames": [f.trace for f in frames],
        "scope": "原像素判据不变。另验空格全高无墨，非空格三个高度有墨，并按原始高度反算每个质量箱。",
    }


def verify(r, other):
    p, v = r.p, r.v
    match r.lab:
        case "MEC-02":
            check(p == [1, 1, 0, 0.5], "drag or preparation")
            n = int(v["已飞时间"] / 0.05) + 1
            for j in range(n):
                t = 0.05 * j
                x = -0.72 + 0.48 * t
                y = -0.48 + 0.5 * (1 - 9.81 * t * t / 2)
                r.point((x, y, 0))
                r.point((-0.72, y, 0.14))
                r.line((x, y, 0), (x, -0.48, -0.5 * t), GOLD)
                r.line((x, y, 0), (-0.72, y, -0.5 * t), BLUE)
            a = -0.72 + 0.48 * v["水平位移"]
            b = -0.48 + 0.5 * v["高度"]
            r.line((a, b, 0), (a + 0.052 * v["水平速度"], b, 0), GOLD)
            r.line((a, b, 0), (a, b + 0.032 * v["竖直速度"], 0), PINK)
            return (
                True,
                f"{n} 组等时球影与两套投影间隔 0.05 s，末速度 ({v['水平速度']:.4g}, {v['竖直速度']:.4g}) m/s",
                "未见空心残影与窗口交互。",
            )
        case "MEC-03":
            for j, k in enumerate("甲乙丙"):
                x = 0.56 + 0.14 * j
                y = -0.46 + 0.06 * v[k + "平动"]
                r.line((x, -0.46, 0), (x, y, 0), MINT)
                r.line((x, y, 0), (x, y + 0.06 * v[k + "转动"], 0), GOLD)
                near(v[k + "转动"] / v[k + "平动"], [0.4, 0.5, 1][j])
            return (
                True,
                f"三组能量柱反推惯量系数 0.4、0.5、1，球的平动 {v['甲平动']:.4g} J、转动 {v['甲转动']:.4g} J",
                "未见完整切向与法向分解、逐段做功和外力耗散标注。",
            )
        case "MEC-08":
            (x, y, z) = r.points[0][0]
            near(math.hypot(x / 0.023, y / 0.017, z / 0.018 + 25), v["状态范数"])
            path = [(a, b) for a, b, c in r.lines if c == MINT]
            near(math.dist(path[-1][1], (x, y, z)), 0)
            check(
                all(math.dist(a[1], b[0]) < EPS for a, b in itertools.pairwise(path)),
                "disjoint trace",
            )
            events = [q for q, _, c in r.points if c == GOLD]
            check(
                len(events) > 1 and all(abs(q[0]) < EPS for q in events),
                "crossing projection",
            )
            return (
                True,
                f"{len(path)} 段连续轨迹，末范数 {v['状态范数']:.5g}，正穿截面点 {len(events)} 枚",
                "未见同刻联跳与独立坐标、步长显示。",
            )
        case "EM-02":
            mid = next(a for a, _, c in r.points if c == GOLD)
            r.line(mid, [1.16 * x for x in mid], WHITE)
            near(v["总通量"] * 8.8541878128e-3, v["包围电量"], 0.001)
            near(v["总通量"], other.v["总通量"])
            check(
                v["面元贡献"] != other.v["面元贡献"] and v["面元贡献"] > 0, "local sign"
            )
            return (
                True,
                f"选中面元外法向与局部正通量 {v['面元贡献']:.5g} V m，闭面总量 {v['总通量']:.6g} V m",
                "未验手势翻转法向，初版 A/B 覆盖奇点说明。",
            )
        case "WAV-01":
            ring = (2.2 * p[2], 0.36, -0.43)
            for k, c in [("左", BLUE), ("右", PINK)]:
                a, b, _ = next(
                    (a, b, t)
                    for a, b, t in r.lines
                    if t == c and math.dist(a, ring) < EPS
                )
                near((b[0] - a[0]) / 0.052, v["瞬时" + k])
                near(math.dist(a, b) / 0.052, math.sqrt(0.3 / math.hypot(0.12, 0.3)))
                ring = b
            near(v["瞬时合成"], v["瞬时左"] + v["瞬时右"])
            a, b = read(ROOT / "controls/contrast/audit.json")["WAV-01"]["readings"]
            near(a["两周期振幅"] / a["左振幅"], 2, 0.01)
            check(b["两周期振幅"] / b["左振幅"] < 0.01, "not a node")
            return (
                True,
                f"首尾两相量的横投影合计 {v['瞬时合成']:.5g} mm，两周期反相对照振幅 {b['两周期振幅']:.3g} mm",
                "反相来自仪器档。分层冻结与包络叠合未拍到。",
            )
        case "FLU-08":
            loc = r.points[0][0]
            spin = v["涡量"]
            r.line(
                loc,
                (
                    loc[0],
                    loc[1] + math.copysign(0.014, spin),
                    max(-0.3, min(0.3, 0.005 * spin)),
                ),
                PINK if spin > 0 else BLUE,
            )
            series = [(a, b) for a, b, c in r.lines if c == GOLD]
            curve = [series[0][0]] + [b for _, b in series]
            near(curve[-1][0], -0.8 + 0.32 * (v["模拟时刻"] - 25))
            near(curve[-1][1], -0.48 + 0.1 * v["升力系数"])
            valleys = [
                i
                for i in range(1, len(curve) - 1)
                if curve[i - 1][1] > curve[i][1] <= curve[i + 1][1]
            ]
            check(
                len(valleys) >= 4
                and all(32 <= b - a <= 34 for a, b in itertools.pairwise(valleys)),
                "period",
            )
            return (
                True,
                f"曲线有 {len(valleys)} 个谷，{v['模拟时刻']:.4g} s 的探针涡量 {spin:.4g} /s，符号与柱高一致",
                "三种流迹的时间窗有离线核验，未见三线同时释放。",
            )
        case "QM-06":
            near(v["赤道密度"], 0)
            near(v["径向密度"], 0)
            check(p[:2] == [1.0, 2.0] and v["薄壳概率"] > 0, "2s node")
            hist = [
                (b[1] - a[1]) * 8192 / 6
                for a, b, c in r.lines
                if c == MINT and abs(a[1] + 0.36) < EPS
            ]
            near(sum(hist), v["径向样本"], 0.01)
            check(
                len(hist) == 80 and all(abs(q - round(q)) < 0.01 for q in hist),
                "shell counts",
            )
            return (
                True,
                f"2s 在 2a₀ 处体密度与径向密度为零，80 个柱反推 {round(sum(hist))} 次径向样本",
                "未验三维双手剥层、阈值与整体包围概率。",
            )
        case "QO-01":
            r.line((-0.2, 0.46, 0), (0.18, 0.46, 0), BLUE)
            r.line((0.18, 0.46, 0), (-0.2, 0.46, 0), PINK)
            near(v["双光子左"] + v["双光子右"] + v["符合数"], v["制备"])
            near(v["符合数"], 0)
            return (
                True,
                f"相反方向的两项振幅在零延迟闭合，{int(v['制备'])} 次制备中实测符合为零",
                "非零时延的正交末态分解与共同基底文字未验。",
            )
        case "QM-01":
            last = v["末次像素"]
            r.point(((last - 199.5) * 0.0045, 0.34, 0.22))
            bars = [
                (a, b) for a, b, c in r.lines if c == MINT and abs(a[1] + 0.46) < EPS
            ]
            scale = sum(b[1] - a[1] for a, b in bars)
            counts = [(b[1] - a[1]) * v["有效制备"] / scale for a, b in bars]
            check(
                all(abs(q - round(q)) < 0.01 for q in counts)
                and sum(map(round, counts)) == v["有效制备"],
                "prefix reconstruction",
            )
            idx = next(
                j
                for j, (a, b) in enumerate(bars)
                if round(a[0] / 0.0045 + 199.5) == p[2]
            )
            near(counts[idx], v["像素次数"], 0.01)
            return (
                False,
                f"末次落点第 {int(last)} 格，{len(counts)} 个非空格的前缀总数 {sum(map(round, counts))}",
                "两帧理论叠加均关闭。未验证理论包络上屏、提箱回看。",
            )
        case "QO-08":
            raw = [v[k] for k in ["对角差", "圆偏振差", "水平差"]]
            length = math.hypot(*raw)
            near(length, v["原始长度"])
            near(min(length, 1), v["拟合长度"])
            r.line((0, 0, 0), (0.48, 0, 0), GOLD)
            r.line((0, 0, 0), [0.3 * x for x in raw], PINK)
            r.point([0.3 * x / max(length, 1) for x in raw])
            return (
                True,
                f"对角基 {int(v['选基正向'])}/{int(v['基样本量'])}，原始向量长度 {length:.8f} 约束到 1",
                "未见三轴联合误差区、混态内矢量及常驻抽象空间标签。",
            )

        case "OPT-08":
            for f in (r, other):
                d = 0.02 * f.v["边带频率"]
                f.point((-d, 0, 0))
                f.point((d, 0, 0))
                r0 = 0.25 if f.p[0] == 0 else 1.0
                near(f.v["像面强度"], r0)
                f.line((0.36, -0.32, 0), (0.36, -0.32 + 0.6 * r0, 0), MINT)
            return (
                True,
                "±4 /m 两侧边带存在，屏蔽后像面探针强度从 1 变到 0.25",
                "独立圆孔移动与逐模播放未验。",
            )
        case "MAT-01":
            for f in (r, other):
                k = f.v["倒矢"]
                near(k * f.p[0], math.tau)
                d = 0.24e-10 * k / math.tau
                f.point(
                    (
                        0.36 + 0.24e-10 / f.p[1] - d * math.sin(f.p[2]),
                        d * math.cos(f.p[2]),
                        0,
                    )
                )
            return (
                True,
                f"晶距 {r.p[0]:.4g} m 对应倒矢 {r.v['倒矢']:.6g} /m",
                "晶体与倒格矢同步旋转、傅里叶约定常驻显示未验。",
            )
        case "MAT-08":
            grid = [
                b[1] - 0.1
                for a, b, c in r.lines
                if abs(a[1] - 0.1) < EPS and a[0] < 0 and c in (MINT, PINK)
            ]
            check(len(grid) == r.p[2] ** 2, "flux grid size")
            check(max(map(abs, grid)) < 0.35, "clipped flux")
            near(sum(grid) / math.tau, v["陈数"], len(grid) * EPS)
            weights = [
                (b[1] - a[1]) / 0.35
                for a, b, c in r.lines
                if c == GOLD and abs(a[1] + 0.57) < EPS
            ]
            near(sum(weights), 1, len(weights) * EPS)
            near(sum(weights[:2] + weights[-2:]), v["边界权重"], 4 * EPS)
            near(v["最小隙"], 0.6 * math.sqrt(3))
            return (
                True,
                f"{len(grid)} 格通量反推陈数 {sum(grid) / math.tau:.5g}，最小隙 {v['最小隙']:.6g} eV，边界权重 {v['边界权重']:.6g}",
                "最小隙来自仪器，未见有限链接合与开边界联动。",
            )
        case "REL-01":
            for side, x in [("左", -2), ("右", 2)]:
                t = v["接收" + side]
                near(t, abs(p[1] - x))
                r.line(
                    (0.5 + 0.16 * x, -0.22, 0),
                    (0.5 + 0.16 * p[1], -0.22 + 0.13 * t, 0),
                    GOLD,
                )
                near(v["车厢" + side + "闪"], -x * p[0] / math.sqrt(1 - p[0] ** 2))
            r.point((-0.48, -0.52 + 0.2 * v["光高度"], 0))
            r.point((-0.53 + 0.046 * v["光横坐标"], 0.13 + 0.18 * v["光高度"], 0))
            return (
                True,
                "车厢两闪相差 3 ns，站台接收分别 3、1 ns。两套光钟坐标与光路相符",
                "未验连续手动旋转同时面及用户视点稳定。",
            )
        case "THM-01":
            for j, k in enumerate("甲乙"):
                x = j - 0.5
                dots = [b for a, b, _ in r.lines if math.dist(a, (x, 0.13, 0)) < EPS]
                check(len(dots) == 64, "velocity representatives")
                for d in dots:
                    r.point(d)
                bars = [
                    (b[1] - a[1]) * 70000
                    for a, b, c in r.lines
                    if abs(a[1] + 0.53) < EPS and c == [MINT, PINK][j]
                ]
                check(
                    len(bars) == 20 and sum(map(round, bars)) == v["各箱样本"],
                    "gas histogram",
                )
                t = 6.64e-27 * (1 if not j else p[0]) * v[k + "方均根速"] ** 2 / 2
                near(t / v[k + "平均动能"], 1)
            return (
                True,
                f"每箱 64 个示例向量，20 个速率箱各还原 {int(v['各箱样本'])} 份，甲平均动能 {v['甲平均动能']:.5g} J",
                "未验局部放大、碰撞与压力同屏和抽样权重说明。",
            )
        case "AST-01":
            x = other.v["波长一"]
            other.line(
                (-0.5 + 3.9 * (x - 500), 0.43, 0),
                (-0.5 + 3.9 * (x - 500), 0.57, 0),
                MINT,
            )
            near(r.v["日期"], r.v["谱点"] / 8)
            check(r.v["混合点"] > 0 and "波长一" not in v and p[2] == 0, "hidden orbit")
            return (
                False,
                f"初谱线 {x:.6g} nm，第 {v['日期']:.5g} 天双线重合保留缺测",
                "两帧都未揭开轨道。不能据谱线推断轨道位置已上屏。",
            )
        case _:
            raise ValueError(r.lab)


def main():
    source = read(FR / "visual.json")
    reports = source["reports"]
    domain = {}
    for folder in ["fork-measures", "fork-skylab", "fork-photons"]:
        domain.update(read(ROOT / folder / "report.json"))
    contrast = read(ROOT / "controls/contrast/audit.json")

    def pair(lab):
        report = reports[lab]
        check(
            report["geometry"] and report["contrast"] and report["raster_change"], lab
        )
        return [Frame(lab, t, report[t]) for t in (report["reference"], "later")]

    categories = {}
    table = (
        Path("specs/planning/coverage.md")
        .read_text("utf8")
        .split("## 15 类表达的可见落点")[1]
        .split("## 79 个基线编号")[0]
    )
    for row in table.splitlines():
        fields = [v.strip() for v in row.split("|")]
        if len(fields) != 5 or fields[2].split("、")[0] not in reports:
            continue
        name, ids, scope = fields[1], fields[2].split("、"), fields[3]
        draws = {}
        for key in ids:
            a, b = pair(key)
            check(a.trace["ink"] and b.trace["ink"], key)
            try:
                good, summary, gap = verify(b, a)
            except (ValueError, StopIteration, KeyError) as error:
                good, summary, gap = (
                    False,
                    "关联核对未通过",
                    f"{type(error).__name__} {error}",
                )
            if key in domain:
                comparison = domain[key]["evidence"]
            else:
                comparison = contrast[key]["control"]
            draws[key] = {
                "minimum": good,
                "summary": summary,
                "gap": gap,
                "comparison": comparison,
                "frames": [a.trace, b.trace],
            }
        categories[name] = {
            "name": name,
            "ids": ids,
            "scope": scope,
            "result": "未测",
            "minimum": all(v["minimum"] for v in draws.values()),
            "evidence": "。".join(v["summary"] for v in draws.values()),
            "gap": "".join(v["gap"] for v in draws.values()),
            "draws": draws,
        }
    check(len(categories) == 15, "missing category")
    hep = hist_pair(pair("HEP-05"), reports["HEP-05"])
    result = {
        "revision": source["audit_revision"],
        "scope": "读取原离屏帧、提交前绘图几何、采样值和主机对照。minimum 只表示覆盖表列举的关联量。完整 VIS-02 与人工观看另计。",
        "categories": categories,
        "hep05": hep,
    }
    target = ROOT / "fork-representation"
    target.mkdir(exist_ok=True)
    (target / "report.json").write_text(
        json.dumps(result, ensure_ascii=False, indent=2, allow_nan=False) + "\n", "utf8"
    )
    print(
        "linked",
        sum(c["minimum"] for c in categories.values()),
        "of 15; HEP-05",
        hep["occupancy"],
    )
    for name, entry in categories.items():
        if not entry["minimum"]:
            print(name, entry["gap"])


if __name__ == "__main__":
    main()
