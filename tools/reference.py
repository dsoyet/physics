"""F03 independent spot checks of measurements from the real host input tour.

A single sample checks only pointwise identities or counting consistency.
No extrapolation to distribution, long-time, counterexample, device or rubric passes.
No imports from the simulation and no expected values fitted to tour output.
"""

import argparse
import cmath
import itertools
import json
import math
import struct
import subprocess
import sys
from collections import Counter
from math import cos, exp, hypot, pi, sin, sqrt, tau
from pathlib import Path

from scope import labs, tasks

ROOT = Path("dist/tour")
EPS = 8.8541878128e-12
C = 299792458
AU = 149597870700
PC = AU * 648000 / pi


def require(condition, message):
    if not condition:
        raise ValueError(message)


def orbit_speed(e, period, axis, time):
    # Independent bisection of the monotone Kepler equation, then vis-viva.
    a, b = 0.0, tau
    for _ in range(64):
        m = (a + b) / 2
        if m - e * sin(m) < tau * time / period:
            a = m
        else:
            b = m
    distance = axis * (1 - e * cos(m))
    mu = (tau / period) ** 2 * axis**3
    return sqrt(mu * (2 / distance - 1 / axis))


def chaos(code, p, time):
    # Only a very short interval. Modified midpoint with Richardson
    # extrapolation, independent of RK4 and its step size.
    def step(state):
        if code == "MEC-08":
            x, y, z = state
            return (10 * (y - x), x * (p[0] - z) - y, x * y - 8 * z / 3)
        x, y, a, b = state
        # Equal masses, lengths, Euler-Lagrange form with mass matrix.
        s, c = sin(x - y), cos(x - y)
        u = -19.62 * sin(x) - s * b * b
        v = -9.81 * sin(y) + s * a * a
        return a, b, (u - c * v) / (2 - c * c), (2 * v - c * u) / (2 - c * c)

    def run(n):
        h = time / n
        x = (1.0, 1.0, 1.0) if code == "MEC-08" else (p[1], p[1], 0.0, 0.0)
        for _ in range(n):
            mid = [a + h * d / 2 for a, d in zip(x, step(x))]
            x = [a + h * d for a, d in zip(x, step(mid))]
        return x

    require(0 <= time < 0.1, "only first short trajectory")
    return [(4 * a - b) / 3 for a, b in zip(run(512), run(256))]


def wake(p, t, check):
    # Independent little-endian decoder. Reconstruct signed curl and
    # separately extract all consecutive minima from the full input table.
    blob = Path("model/src/lab/flu/dfg.bin").read_bytes()
    require(blob[:8] == b"DFG2D2v1" and len(blob) == 8 + 501 * 3206, "flow shape")
    lift = []
    for j in range(501):
        i, value = struct.unpack_from("<Hf", blob, 8 + j * 3206)
        require(i == j and math.isfinite(value), "flow index")
        lift.append(value)
    lows = [j for j in range(1, 500) if lift[j - 1] > lift[j] < lift[j + 1]]
    require(len(lows) > 1, "missing lift troughs")
    frame = math.floor(t * 100 + 0.5)
    x = min(range(80), key=lambda k: abs(0.2525 + 0.02 * k - p[0]))
    y = min(range(20), key=lambda k: abs(0.0125 + 0.02 * k - p[1]))

    def vel(i, j):
        return struct.unpack_from("bb", blob, 14 + frame * 3206 + 2 * (80 * j + i))

    circulation = (
        vel(x + 1, y)[1] - vel(x - 1, y)[1] - vel(x, y + 1)[0] + vel(x, y - 1)[0]
    )
    check("涡量", circulation * 0.025 / 0.04, "1/s")
    check("升力系数", lift[frame], "1")
    return {
        "trough_times_s": [25 + i / 100 for i in lows],
        "within_0.32_to_0.34_s": all(
            32 <= b - a <= 34 for a, b in itertools.pairwise(lows)
        ),
    }


def verify(row):
    code = row["id"]
    m = row["recipe"]
    before, after = row["states"]
    sample = m["samples"][-1]
    duration, ticks, mode = m["clock"]
    t = sample["tick"] * duration / ticks
    p = m["params"]
    a = p[0]
    b = p[1] if len(p) > 1 else None
    require(
        m["experiment"] == code and m["schema"] == 2 and m["model"] == code + "@1",
        "recipe identity",
    )
    require(
        sample["tick"] == after["tick"] == m["tick"] and 0 < sample["tick"] <= ticks,
        "wrong tick",
    )
    require(
        before["params"] != p
        and after["params"] == p
        and after["readings"] == sample["readings"],
        "no matching change and sample",
    )
    require(
        "Some(PanelAction(Sample))" in row["events"] and m["parent"],
        "missing input or branch",
    )
    require(
        len(p) == len(m["units"]) and all(m["units"]) and all(map(math.isfinite, p)),
        "bad parameter data",
    )
    r = {key: value for key, value, _ in sample["readings"]}
    units = {key: unit for key, _, unit in sample["readings"]}
    require(
        len(r) == len(sample["readings"])
        and all(map(math.isfinite, r.values()))
        and all(units.values()),
        "invalid readings",
    )
    checks = []

    def compare(name, actual, expected, unit, tol=None):
        # F00 analytic floating point identity. Use tighter absolute budget
        # than 1e-9 for sub-nanounit data. Special tolerances cited inline.
        if tol is None:
            tol = 1e-9 * abs(expected) if expected else 1e-9
        error = abs(expected - actual)
        require(all(map(math.isfinite, (actual, expected, error, tol))), "nonfinite")
        checks.append(
            {
                "channel": name,
                "actual": actual,
                "expected": expected,
                "unit": unit,
                "error": error,
                "absolute_limit": tol,
                "passed": error <= tol,
            }
        )

    def check(k, expected, unit="1", tol=None):
        require(units.get(k) == unit, "missing or wrong unit " + k)
        compare(k, r[k], expected, unit, tol)

    details = {}
    match code:
        case "MEC-02":
            require(not p[2], "drag not supported")
            check("水平位移", a * t, "m")
            check("高度", b - 9.81 * t * t / 2, "m")
        case "MEC-03":
            for label, inertia in zip("甲乙丙", (0.4, 0.5, 1.0)):
                check(label + "速度", 9.81 * sin(a) * t / (1 + inertia), "m/s")
                check(label + "转动", inertia * r[label + "平动"], "J")
        case "MEC-04":
            check("横动量", r["甲横速"] + b * r["乙横速"], "kg m/s")
            check("总动能", 0.5, "J")
        case "MEC-05":
            check("角动量", 2 * b, "kg m^2/s")
            check("转动能", r["角动量"] ** 2 / (2 * r["惯量"]), "J")
            check("执行功", r["转动能"] + r["径向能"] - b * b, "J", 1e-9)
        case "MEC-06":
            check("速率", orbit_speed(a, tau, 1.0, t), "m/s")
        case "MEC-07":
            x, y, *_ = chaos(code, p, t)
            check("第一杆", x, "rad")
            check("第二杆", y, "rad")
        case "MEC-08":
            # Local RK4 bound scales as (h*L)^4, h=1/240 and L≈40.
            check("状态范数", hypot(*chaos(code, p, t)), "1", 0.001)
        case "WAV-01":
            check("瞬时合成", r["瞬时左"] + r["瞬时右"], "mm")
            check("合成最大", (r["合成最大"] - r["合成最小"]) / 2, "mm")
        case "WAV-02":
            check("端斜率" if a else "端位移", 0, "mm/m" if a else "mm")
            check("往返差", 2 * (1 - b), "s")
        case "WAV-03":
            check("基频", sqrt(a) / (2 * p[3]), "Hz")
            check("三阶", 3 * r["基频"], "Hz")
        case "WAV-04":
            check("基频", 340 / (4 if a else 2) / p[2], "Hz")
            check("次峰", (3 if a else 2) * r["基频"], "Hz")
        case "WAV-05":
            for side, sign in (("左", -1), ("右", 1)):
                check(side + "探头", 1 / (r[side + "次达"] - r[side + "首达"]), "Hz")
                check(side + "间距", (340 - sign * a) / b, "m")
        case "WAV-06":
            compare("频差", abs(r["第二频率"] - r["第一频率"]), a, "Hz")
            check("包络", 2 * abs(cos(pi * a * t + b / 2)), "Pa")
        case "WAV-07":
            check("相速", sqrt(9.81 * a / tau), "m/s")
            compare("群相速比", r["群速"] / r["相速"], 0.5, "1", 0.02)
        case "WAV-08":
            check("探针幅比", abs(sum(cmath.exp(1j * j * a) for j in range(8))) / 8)
        case "OPT-01":
            angle = math.atan2(p[3], 2000)
            check("屏角", angle, "rad")
            arg = pi * a * 1000 * sin(angle) / p[2]
            check("包络", (sin(arg) / arg) ** 2)
            check("点强", r["包络"] * cos(pi * b * 1000 * sin(angle) / p[2]) ** 2)
        case "OPT-02":
            check("像距", a * b / (a - b), "m")
            check("放大率", -r["像距"] / a)
        case "OPT-03":
            compare("Snell", sin(r["临界角"]) * b, 1, "1")
            if b * sin(a) > 1:
                check("反射率", 1)
                check("法向透射率", 0)
        case "OPT-04":
            check("末强", r["初强"] * sin(2 * a) ** 2 / 4)
        case "OPT-05":
            check("中心强度", cos(tau * a / b) ** 2)
        case "OPT-06":
            # Lossless symmetric cavity, Airy intensity form.
            q = ((1 - b) / (1 + b)) ** 2
            finesse = 4 * q / (1 - q) ** 2
            check("反射率", 1 - 1 / (1 + finesse * sin(tau * a * b / p[2]) ** 2))
        case "OPT-07":
            for k, w in (("六百纳米", 600), ("四百纳米", 400)):
                phase = tau * b * sin(p[2]) / w
                check(
                    k,
                    abs(sum(cmath.exp(1j * j * phase) for j in range(int(a))) / a) ** 2,
                )
        case "OPT-08":
            check(
                "像面强度",
                abs(
                    0.5
                    + a
                    * 0.25
                    * sum(cmath.exp(1j * tau * b * p[2] * j) for j in (-1, 1))
                )
                ** 2,
            )
        case "EM-01":
            x = p[3] + a * t
            phi = b * 1e-4 / (1 + (x / 0.05) ** 2) ** 1.5
            check("单匝磁通", phi, "Wb")
            check("面元积分", phi, "Wb", 1e-6)
            check("开路电压", 300 * phi * x * a * p[2] / (0.05**2 + x**2), "V")
        case "EM-02":
            compare(
                "高斯面包围电量", r["总通量"] * EPS * 1e9, r["包围电量"], "nC", 0.01
            )
        case "EM-03":
            v = (
                1e-9
                / (4 * pi * EPS)
                * (1 / hypot(0.7 - b, 0.16) - 1 / hypot(0.7 + b, 0.16))
            )
            check("场功", v - r["电势"], "nJ", 0.001)
        case "EM-04":
            compare("横速", r["回旋半径"] * tau / r["周期"], a, "m/s")
            check("动能", (a * a + 1) / 2, "J")
        case "EM-05":
            check("板压", 5 * (1 - exp(-t / (a * b))), "V")
            check("位移电流", (5 - r["板压"]) / a, "A")
        case "EM-06":
            compare(
                "电源有效值",
                hypot(b * r["有效电流"], r["电感电压"] - r["电容电压"]),
                10,
                "V",
            )
        case "EM-07":
            check("机械输入", -tau * a * r["反扭矩"], "W")
            check("焦耳热功率", r["负载电流"] ** 2 * b, "W")
        case "EM-08":
            compare("传播速度", b / r["峰时差"], C, "m/s")
            compare("场幅比", r["电场幅值"] / r["磁场幅值"], C, "m/s")
        case "THM-01":
            check("各箱样本", 100000)
            compare("平均动能比", r["乙平均动能"] / r["甲平均动能"], 1, "1", 0.02)
            for k in "甲乙":
                compare(
                    k + "均方速度",
                    r[k + "方均根速"] ** 2,
                    sum(r[k + x + "均方"] for x in "横纵深"),
                    "m^2/s^2",
                )
        case "THM-02":
            check("绝热压比", r["等温压比"] ** (5 / 3))
            check("绝热温度", b * r["等温压比"] ** (2 / 3), "K")
        case "THM-03":
            # The first tour step lies in the hot isothermal leg.
            check("气体做功", r["吸热"], "J", 1e-9)
            compare("摩尔温度", r["压强"] * r["体积"] / 8.314462618, a, "K")
        case "THM-04":
            compare("粒子数", r["左侧数"] + r["右侧数"], b, "1")
            check("平衡熵差预测", b * 1.380649e-23 * math.log(2), "J/K")
        case "THM-05":
            compare(
                "均方投影和",
                sum(r[k + "均方位移"] for k in "横纵深"),
                r["总均方位移"],
                "m^2",
            )
            check("独立轨迹", 10000)
        case "THM-06":
            check("平均温度", 300, "K", 0.03)
            check("对数幅比", -b * (tau * a) ** 2 * t)
        case "THM-07":
            check("热流", a * (r["热端温度"] - r["冷端温度"]), "W")
            compare("恒定热容温度和", r["热端温度"] + r["冷端温度"], b + 300, "K")
        case "THM-08":
            compare("输入热", r["潜热"] + r["升温热量"], b * t, "J")
            check("液相分数", r["潜热"] / (300000 * a))
        case "FLU-01":
            check("表压", 9.81 * a * b, "Pa", 5)
        case "FLU-02":
            check("浸没比", a, "1", 0.01)
            check("浮力", 9810 * r["排量"], "N")
        case "FLU-03":
            check("流速", b / a, "m/s")
            check("静压降", 500 * (r["流速"] ** 2 - b**2), "Pa")
        case "FLU-04":
            check("流量", pi * a**4 * 1000 / (8 * b), "m^3/s")
            check("中心速度", 2 * r["平均速度"], "m/s")
        case "FLU-05":
            check("剪应力", b * p[2] / a, "Pa")
            check("切向速度", b * p[3], "m/s")
        case "FLU-06":
            check("预测终速", 2 * 1000 * 9.81 * a * a / (9 * b), "m/s")
            check("雷诺数", 2000 * a * r["预测终速"] / b)
        case "FLU-07":
            check("相对高度", (a * b) ** 2 / 19.62, "m")
        case "FLU-08":
            details = wake(p, t, check)

        case "QM-01":
            check("理论可见度", cos(a))
            check("路径区分度", sin(a))
            check("像素次数", int(r["末次像素"] == p[2]))
        case "QM-02":
            check("中心", b * t)
            check("位置宽度", hypot(a, t / (2 * a)))
            check("动量宽度", 1 / (2 * a))
        case "QM-03":
            check("能级差", 3 * pi * pi / (2 * a * a))
            check("拍频周期", 4 * a * a / (3 * pi))
        case "QM-04":
            compare(
                "概率总和",
                sum(r[k + "概率"] for k in ["左侧", "右侧", "垒内"]),
                1,
                "1",
                0.002,
            )
        case "QM-05":
            check("中心", a * cos(b * t))
            check("宽度", sqrt(0.5 / b))
            check("激发态密度", 0)
        case "QM-06":
            require(a == 2, "requires 2p_z")
            check("赤道密度", 0, "1/a0^3")
            check("径向密度", b**4 * exp(-b) / 24, "1/a0")
        case "QM-07":
            check("理论中率", cos(a / 2) ** 2)
            check("初数", t)
            require(0 <= r["末数"] <= r["中数"] <= t, "branch counts")
        case "QM-08":
            omega = tau * (1 - cos(a))
            check("回路立体角", omega, "sr")
            compare(
                "几何相位模2π",
                math.remainder(r["闭合几何相位"] + omega / 2, tau),
                0,
                "rad",
            )
        case "QO-01":
            check("理论符合", (1 - exp(-((a / 100) ** 2)) * cos(b) ** 2) / 2)
            compare("输出事件", r["双光子左"] + r["双光子右"] + r["符合数"], t, "1")
            compare("末次总光子", r["末次左光子"] + r["末次右光子"], 2, "1")
        case "QO-02":
            require(t == 1, "requires a single pair")
            check("总脉冲", t)
            check("配对数", 1)
            check("乘积和", r["左计数"] * r["右计数"])
        case "QO-03":
            check("理论左率", cos(a / 2) ** 2)
            compare("总输出", r["左口"] + r["右口"], t, "1")
        case "QO-04":
            check("总试次", t)
            for i, name in enumerate(["甲一乙一", "甲一乙二", "甲二乙一", "甲二乙二"]):
                compare(
                    name + "总数",
                    sum(r[name + k] for k in ["正正", "正负", "负正", "负负"]),
                    (int(t) + 3 - i) // 4,
                    "1",
                )
        case "QO-05":
            require(b == p[2] == 0, "uncorrected channel only")
            check("模型合态长度", 0)
            compare("等权保真度", sum(r["保真" + k] for k in "零一二三") / 4, 0.5, "1")
        case "QO-06":
            variance = math.cosh(2 * b) - cos(2 * a) * math.sinh(2 * b)
            check("模型方差", p[2] * variance + 1 - p[2])
        case "QO-07":
            compare("总激发数", r["激发数"] + r["光子数"], t, "1")
            compare("模型总激发", r["激发概率"] + r["平均光子"], 1, "1")
        case "QO-08":
            check("基样本量", t)
            check("对角差", 2 * r["选基正向"] / t - 1)
        case "REL-01":
            half = 2 / sqrt(1 - a * a)
            check("站台反射", half, "ns")
            check("站台往返", 2 * half, "ns")
            check("反射位置", a * half, "光ns")
            check("回返位置", 2 * a * half, "光ns")
            for side, sign in (("左", 1), ("右", -1)):
                check("车厢" + side + "闪", sign * a * half, "ns")
                check("接收" + side, 2 + sign * b, "ns")
        case "REL-02":
            check("同时长度", 10 * sqrt(1 - a * a), "m")
        case "REL-03":
            check("频率比", sqrt((1 - a) / (1 + a)))
        case "REL-04":
            check("地球钟", t / 31557600, "yr")
            check("旅行钟", t * sqrt(1 - a * a) / 31557600, "yr")
        case "REL-05":
            check("径向梯度", 2 / (1 - a * a) ** 2, "1/s^2")
            for k in ["横向", "纵深"]:
                check(k + "梯度", -((1 + a * a) ** (-1.5)), "1/s^2")
        case "REL-06":
            q = (1 - 1 / a) / (1 - 1 / b)
            check("频率比", sqrt(q))
            check("波峰间隔比", 1 / sqrt(q))
        case "REL-07":
            compare("像位置和", r["正像"] + r["负像"], a, "θE")
            compare("像位置积", r["正像"] * r["负像"], -1, "θE²")
        case "REL-08":
            diff = 1e-21 * cos(2 * a) * cos(100 * tau * t)
            check("差分", diff)
            compare("正交臂和", r["臂一"] + r["臂二"], 0, "1", 1e-30)
        case "MAT-01":
            check("入射波矢", tau / b, "1/m")
            check("倒矢", tau / a, "1/m")
            # Readouts name the first peak. p[2] rotates the actual crystal.
            grazing = math.asin(b / (2 * a))
            check("掠射角", math.degrees(grazing), "deg")
            check("散射角", math.degrees(2 * grazing), "deg")
        case "MAT-02":
            check("100强度", (1 - a) ** 2)
            check("110强度", (1 + a) ** 2)
        case "MAT-03":
            check("角频率", sqrt(2 - 2 * cos(a)), "rad/s")
            check("群速", sin(a) / sqrt(2 - 2 * cos(a)), "m/s")
        case "MAT-04":
            require(b == 0 and p[2] == 1, "zone center optic mode")
            compare("位移加权和", r["轻位移"] + a * r["重位移"], 0, "m")
            check("光学支", sqrt(2 * (1 + 1 / a)), "rad/s")
            check("声学支", 0, "rad/s")
        case "MAT-05":
            check("带宽", 4 * abs(a), "eV")
            check("态数", b)
            check("归一积分", 1)
        case "MAT-06":
            h = (2 * p[2] - 1) * a / b / 1.602176634e-19
            check("霍尔项", h, "V")
            check("电压", h + p[3], "V")
        case "MAT-07":
            check("体隙", 2 * abs(a - 1), "eV")
            check("绕数", int(a > 1))
        case "MAT-08":
            # Opposite signs of the masses at K and K' give |C|=1.
            d = 0.3 * sqrt(3) * sin(a)
            require(abs(b) != abs(d), "gap closing")
            check("最小隙", 2 * min(abs(b + d), abs(b - d)), "eV")
            compare("陈数绝对值", abs(r["陈数"]), int((b + d) * (b - d) < 0), "1")
        case "HEP-01":
            gap = 13.6 * (b**-2 - a**-2)
            check("能级差", gap, "eV")
            check("真空波长", 1240 / gap, "nm")
        case "HEP-02":
            check("中央分量", sin(b) ** 2)
            check("单侧分量", (1 + cos(b) ** 2) / 2)
        case "HEP-03":
            q = exp(-t * 1e6 / (a if b else 1))
            check("理论存活", q)
            check("存活率", r["存活数"] / 4096)
            compare("二项存活率", r["存活率"], q, "1", 4 * sqrt(q * (1 - q) / 4096))
        case "HEP-04" | "HEP-05":
            E, *mom = [
                r[k + "一"] + r[k + "二"] for k in ["能量", "横向", "竖向", "纵向"]
            ]
            mass = sqrt((E - hypot(*mom)) * (E + hypot(*mom)))
            check("重建质量", mass, "GeV")
            if code == "HEP-04":
                compare("四动量质量", mass, a, "GeV")
                check("静系动量", sqrt((a / 2) ** 2 - 1.5**2), "GeV")
        case "HEP-06":
            check("模频率", hypot(a, b))
        case "HEP-07":
            check("净流入", r["左流"] - r["右流"], tol=1e-9)
            # Orthogonality over the periodic box eliminates cross terms.
            # Each complex mode contributes ω |A|² and 2ω² |A|².
            modes = [(1, 1), (2, 0.5)]
            check("总荷", tau * sum(hypot(1, k) * amp**2 for k, amp in modes))
            check("总能量", 2 * tau * sum((1 + k * k) * amp**2 for k, amp in modes))
        case "HEP-08":
            check("径向曲率", 8 * a * b)
            check("切向曲率", 0)
        case "AST-01":
            v = b * sin(a) * cos(tau * r["谱点"] / 80)
            check("视速一", v, "m/s")
            check("视速二", -2 * v, "m/s")
            check("波长一", 500 * (1 + v / C), "nm")
            check("波长二", 500 * (1 - 2 * v / C), "nm")
        case "AST-02":
            d = hypot(3 * t / 7200 - 1.5, a)
            check("中心距", d, "R")
            if d >= 1 + b:
                check("通量", 1)
                check("降幅", 0)
        case "AST-03":
            check("年视差", PC / a, "arcsec")
            check("距离", a / PC, "pc")
        case "AST-04":
            check("速率", orbit_speed(a, 31557600, AU, t), "m/s")
        case "AST-05" | "AST-08":
            if code == "AST-05":
                temp = a
                check("光度", 4 * pi * b * b * 5.670374419e-8 * a**4, "W")
            else:
                expansion = 1 + (a - 1) * t / 1e17
                temp = b / expansion
                check("红移", expansion - 1)
            check("温度", temp, "K")
            compare("维恩常数", r["峰波长"] * temp, 2.897771955e-3, "m K", 1e-9)
        case "AST-06":
            compare(
                "轨道引力参数",
                r["圆周速度"] ** 2 * r["半径"],
                6.67430e-11 * r["包围质量"],
                "m^3/s^2",
            )
        case "AST-07":
            check("拟合斜率", 70 * b, "km/s/Mpc")
            check("右上固有", r["右上共动"] * r["尺度因子"], "Mpc")
    spec = next(
        k
        for k in tasks.values()
        if k["kind"] == "experiment" and code in k["experiments"]
    )
    return {
        "id": code,
        "task": spec["id"],
        "spec": spec["spec"],
        "params": p,
        "units": m["units"],
        "tick": sample["tick"],
        "model": m["model"],
        "run_id": m["run_id"],
        "source": m["source"],
        "parent": m["parent"],
        "time": t,
        "mode": mode,
        "seed": m["seed"],
        "seq": sample["seq"],
        "checks": checks,
        "details": details,
        "passed": bool(checks)
        and all(c["passed"] for c in checks)
        and details.get("within_0.32_to_0.34_s", True),
    }


def validate(rows, expected, revision):
    require(Counter(row["id"] for row in rows) == Counter(expected), "tour IDs")
    require(
        len(revision) == 40 and all(c in "0123456789abcdef" for c in revision),
        "revision",
    )
    require(
        all(row["revision"] == revision and row["returned"] for row in rows),
        "changed revision or no return",
    )


def negative_controls(rows, expected, revision):
    import copy

    for bad in (
        rows[1:],
        rows + [rows[0]],
        [dict(rows[0], revision="stale")] + rows[1:],
    ):
        try:
            validate(bad, expected, revision)
        except ValueError:
            continue
        raise RuntimeError("accepted invalid batch")
    # Simulate a coherent but unphysical measurement in both copies.
    corrupted = copy.deepcopy(next(row for row in rows if row["id"] == "MEC-02"))
    for readings in (
        corrupted["recipe"]["samples"][-1]["readings"],
        corrupted["states"][1]["readings"],
    ):
        next(x for x in readings if x[0] == "高度")[1] += 1
    require(not verify(corrupted)["passed"], "accepted one metre height error")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", type=Path, default=ROOT / "audit.json")
    parser.add_argument("--output", type=Path, default=ROOT / "reference.json")
    parser.add_argument("--revision")
    parser.add_argument(
        "--only", nargs="+", choices=labs, help="Explicit subset for a targeted rerun"
    )
    args = parser.parse_args()
    expected = args.only or labs
    require(
        len(expected) == len(set(expected)) and set(expected) != {"MEC-01"},
        "requested IDs",
    )
    if args.only:
        require(
            args.output.resolve() != (ROOT / "reference.json").resolve(),
            "choose a separate subset output",
        )
    rows = json.loads(args.input.read_text(encoding="utf8"))
    revision = (
        args.revision
        or subprocess.check_output(
            ["git", "rev-parse", "HEAD"], text=True, timeout=10
        ).strip()
    )
    validate(rows, expected, revision)
    if not args.only:
        negative_controls(rows, expected, revision)
    results = []
    for row in rows:
        code = row["id"]
        require(row["revision"] == revision, "changed revision")
        source = json.loads(
            (args.input.parent / (code + ".json")).read_text(encoding="utf8")
        )
        require(
            source == {k: v for k, v in row.items() if k != "revision"},
            "changed input " + code,
        )
        if code == "MEC-01":
            continue
        try:
            result = verify(row)
        except (KeyError, ValueError, ArithmeticError, IndexError) as e:
            result = {"id": code, "passed": False, "error": str(e), "checks": []}
        results.append(result)
        if not result["passed"]:
            print(
                code,
                result.get("error", result.get("details")),
                [c for c in result["checks"] if not c["passed"]],
            )
    passed = sum(k["passed"] for k in results)
    report = {
        "revision": revision,
        "input": args.input.name,
        "scope": __doc__,
        "subset": bool(args.only),
        "controls": []
        if args.only
        else ["missing", "duplicate", "stale", "corrupted_height"],
        "command": ["uv", "run", "--no-project", "python", *sys.argv],
        "excluded": {"MEC-01": "no sample recipe, use pendulum suite"},
        "checked": len(results),
        "passed": passed,
        "check_count": sum(len(k["checks"]) for k in results),
        "results": results,
    }
    args.output.write_text(
        json.dumps(report, ensure_ascii=False, indent=2, allow_nan=False) + "\n",
        encoding="utf8",
    )
    print(f"{passed}/{len(results)} point checks, {report['check_count']} measurements")
    return int(passed != len(results))


if __name__ == "__main__":
    sys.exit(main())
