# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow==13.0.0"]
# ///
"""Validate only rendered evidence, never promote a laboratory to accepted.
Inputs from task tour and task frames. Projection follows the silent left eye.
Geometry tolerance 2e-5 local units covers f32 rotation/translation and JSON.
The line width is 0.008 m, about 3 px at this projection. Match ±3 px around
the projected center and ±3 sRGB codes for conversion, including known bead
shading. Occlusion is reported as missing evidence, never relaxed on failure.
"""

import json
import sys
from hashlib import sha256
from math import cos, dist, exp, hypot, isfinite, pi, sin, sqrt, tan, tau
from pathlib import Path

from PIL import Image
from scope import labs

FRAMES = Path("dist/frames")
AUDIT = Path("dist/tour/audit.json")
EPS = 2e-5


def local(point, water=False):
    x, y, z = [(a - b) / 0.88 for a, b in zip(point, [-0.46, 0.08, -0.08])]
    if water:
        y, z = cos(0.51) * y + sin(0.51) * z, cos(0.51) * z - sin(0.51) * y
    return x, y, z


def project(v):
    x, y, z = v
    scale = 512 / tan(0.59) / (1.25 - 0.62 * z)
    return int(832 + scale * (0.62 * x - 0.032)), int(
        512 - scale * (0.10 * -1 + 0.62 * y)
    )


def ink(image, p, c, bead):
    x, y = project(p)
    if not 3 <= x < 1661 or not 3 <= y < 1021:
        return False
    rgb = c.to_bytes(3, "big")
    shades = (
        [0.69 + 0.16 * s + 0.08 * i for i in range(4) for s in (-1, 1)]
        if bead
        else [1.0]
    )
    for shade in shades:
        a, b, d = [min(255, int(v * shade)) for v in rgb]
        for i in range(x - 3, x + 4):
            for j in range(y - 3, y + 4):
                u, v, w, _ = image[i, j]
                if max(abs(u - a), abs(v - b), abs(w - d)) <= 3:
                    return True
    return False


def feature(key, data, t):
    # Expected local-coordinate anchor from a virtual probe, event or control.
    p = data["params"]
    a = p[0]
    b = p[1] if len(p) > 1 else 0
    r = {k: v for k, v, _ in data["readings"]}
    match key:
        case "MEC-02":
            return "水平球", (-0.72 + 0.48 * r["水平位移"], -0.48 + 0.5 * r["高度"], 0)
        case "MEC-03":
            return "甲平动柱", (0.56, -0.46 + 0.06 * r["甲平动"], 0)
        case "MEC-04":
            return "甲横速", (0.55 * (-0.12 + r["甲横速"] * (t - 1)), 0, 0)
        case "MEC-05":
            return (
                "配重臂长",
                lambda x, y, z: (
                    abs(hypot(x / 0.5, z / 0.32) - sqrt(r["惯量"] / 2)) < EPS
                ),
            )
        case "MEC-06":
            return "近心焦点", (0.5 * a, 0, 0)
        case "MEC-07":
            return "末端两角", (
                0.225 * (sin(r["第一杆"]) + sin(r["第二杆"])),
                0.09 - 0.225 * (cos(r["第一杆"]) + cos(r["第二杆"])),
                0,
            )
        case "MEC-08":
            return (
                "状态范数",
                lambda x, y, z: (
                    abs(hypot(x / 0.023, y / 0.017, z / 0.018 + 25) - r["状态范数"])
                    < EPS
                ),
            )
        case "WAV-01":
            return "合成探针", (p[3] * 2.2, 0.07 * r["瞬时合成"], p[4] * 1.6 - 0.43)
        case "WAV-02":
            return "合成脉冲", (1.6 * b - 0.8, 0.22 * (r["入射"] + r["反射"]), 0.4)
        case "WAV-03":
            return "驻波位移", ((2 * p[2] - 1) * p[3] * 0.45, 0.32 * r["探针"], 0)
        case "WAV-04":
            return "管端声压", (-0.75, -0.42 + 0.12 * r["声压"], 0.32)
        case "WAV-05":
            return "运动声源", (0.03 * a * t, 0, 0)
        case "WAV-06":
            return "第二谱线", (0.062 * r["第二频率"] - 0.75, -0.55, 0.3)
        case "WAV-07":
            return "包络峰", (0.0225 * r["包络位置"], 0.34, 0)
        case "WAV-08":
            return "阵列相移", (
                -0.375,
                -0.46 + 0.1 * sin(tau * t - a),
                0.1 * cos(tau * t - a),
            )
        case "OPT-01":
            return "像面点强", (0.021 * p[3], 0.06 + 0.48 * r["点强"], 0.46)
        case "OPT-02" if "像距" in r:
            return "像高", (r["像距"], 0.14 * r["放大率"], 0)
        case "OPT-03":
            return "入射方向", (-0.58 * sin(a), -0.58 * cos(a), 0)
        case "OPT-04":
            return "中片角", (0, 0.3 * cos(a), 0.3 * sin(a))
        case "OPT-05":
            return "中央亮度", (0, -0.54 + 0.16 * r["中心强度"], 0.32)
        case "OPT-06":
            return "第一束", (-0.12 * cos(tau * t), 0.32 - 0.12 * sin(tau * t), 0)
        case "OPT-07":
            return "选中角", (0.72 * sin(p[2]), 0.72 * cos(p[2]) - 0.42, 0)
        case "OPT-08":
            return "像面倍率", (0.36, -0.32 + 0.6 * r["像面强度"], 0)
        case "EM-01":
            return "磁体位置", (4 * r["位置"], 0.16, 0)
        case "EM-02":
            return "负电荷", (a, 0, 0)
        case "EM-03":
            return "测试电荷", (1.4 * t / 4 - 0.7, 0.16 + a * 0.36 * sin(pi * t / 4), 0)
        case "EM-04":
            return (
                "回旋半径",
                lambda x, y, z: abs(hypot(y, z) - 0.7 * r["回旋半径"]) < EPS,
            )
        case "EM-05":
            return "板间场", (-0.14 + 0.055 * r["板压"], 0.08, 0)
        case "EM-06":
            return "电流峰", (0.08 + 0.008 * a, -0.35 + 0.4 * r["有效电流"], 0)
        case "EM-07":
            return "线框转角", (0.4 * cos(tau * a * t), 0.26, 0.4 * sin(tau * a * t))
        case "EM-08":
            return "电场", (0, 0.08 * a * cos(tau * 299792458 * t), 0)
        case "THM-01":
            return "速率球壳", (-0.5 + 0.07 * t, 0.13, 0)
        case "THM-02":
            return "活塞压缩", (-0.77, -0.45 + 0.8 / r["等温压比"], 0)
        case "THM-03":
            return "压容状态", (0.1 + 5 * r["体积"], -0.45 + 1.6e-6 * r["压强"], 0)
        case "THM-04":
            return "分箱边界", (-0.8 + 1.6 / a, -0.42, 0)
        case "THM-05":
            return "均方位移", (
                0.5 + 0.003 * round(r["时刻"] * 60),
                -0.45 + 6 * r["横均方位移"],
                0,
            ) if t else (0, 0, 0)
        case "THM-06":
            return (
                "温度峰",
                lambda x, y, z: abs(hypot(x, y) - (0.38 + 0.004 * r["振幅"])) < EPS,
            )
        case "THM-07":
            return "热流长度", (-0.27 + 0.0001 * r["热流"], -0.2, 0)
        case "THM-08":
            return "熔化界面", (-0.52, 0.9 * r["液相分数"] - 0.45, p[2] * 0.3)
        case "FLU-01":
            return "等压面", (-0.72, 0.5 - r["表压"] / r["压强梯度"], 0)
        case "FLU-02":
            return "浮力矢量", (
                -0.55,
                0.12 - 0.52 * (a + b) + 0.25 + 0.25 * r["浸没比"],
                0,
            )
        case "FLU-03":
            return "喉部面积", (0, 0.34 * sqrt(b / r["流速"]), 0)
        case "FLU-04":
            return "中心线", (-0.8 + 2 * r["中心速度"], 0, 0.18)
        case "FLU-05":
            return "中面流速", (-0.8 + 2 * r["切向速度"], 0, 0.18)
        case "FLU-06":
            return "落球位置", (-0.35, 0.45 - 4800 * r["下落距离"], 0)
        case "FLU-07":
            return "水面高度", lambda x, y, z: abs(y + 0.3 - 8 * r["相对高度"]) < EPS
        case "FLU-08" if t:
            return "升力曲线", (
                -0.8 + 0.32 * (r["模拟时刻"] - 25),
                -0.48 + 0.1 * r["升力系数"],
                0,
            )
        case "FLU-08":
            return "涡量网格", (
                -0.7 + r["网格横轴"] - 0.2525,
                -0.24 + 1.9 * (r["网格纵轴"] - 0.0125),
                0,
            )
        case "QM-01" if t:
            return "末次落点", ((r["末次像素"] - 199.5) * 0.0045, 0.34, 0.22)
        case "QM-01":
            return "路径基", (0.19 * cos(a), 0.4 + 0.19 * sin(a), -0.21)
        case "QM-02":
            return "零位置密度", (
                0,
                -0.22
                + 0.17 * exp(-0.5 * (r["中心"] / r["位置宽度"]) ** 2) / r["位置宽度"],
                0.28,
            )
        case "QM-03":
            return "四分之一井宽", (
                -0.15 * a,
                -0.38
                + 0.42 * (1 - 0.5 * b + sqrt(0.5) * (r["左半概率"] - 0.5) * 3 * pi / 4),
                0,
            )
        case "QM-04":
            return "势垒", (0, 0.28 * b, 0)
        case "QM-05":
            return (
                "相干态中心",
                lambda x, y, z: abs(x - 0.18 * r["中心"]) < EPS and y > 0.25,
            )
        case "QM-06":
            return "选中球壳", (-0.38 + 0.058 * b, 0, 0)
        case "QM-07":
            return (
                "分析器出口",
                lambda x, y, z: abs(abs(y) - 0.32) < EPS if t else abs(x + 0.85) < EPS,
            )
        case "QO-01" if t:
            return "符合率", (0.8 * a / 300, -0.18 + 0.56 * r["符合率"], -0.48)
        case "QO-02":
            return "左端口", (-0.55, 0.11, 0)
        case "QO-03":
            return "相位臂", (0.22 + 0.22 * cos(a), 0.22 * sin(a), 0)
        case "QO-04":
            nums = [v for k, v in r.items() if k.startswith("甲一乙一")]
            return "联合频率", (-0.71, -0.42 + 0.65 * nums[0] / max(1, sum(nums)), 0)
        case "QO-05":
            return "校正方向", (-0.76, 0.188 * (1 - 2 * (a % 2)), 0)
        case "QO-07" if t:
            return "实测激发", (1.6 * a / tau - 0.8, -0.46 + 0.45 * r["激发数"] / t, 0)
        case "QO-08" if t:
            return "原始估计", tuple(
                0.3 * r[k] for k in ["对角差", "圆偏振差", "水平差"]
            )
        case "REL-01":
            return "车载光钟", (-0.48, -0.52 + 0.2 * r["光高度"], 0)
        case "REL-02":
            k = 0.9 / (6 + (6 + r["同时长度"] / 2 + 5 * abs(a)) / (1 - abs(a)))
            return "等时右端", ((a * t * 299792458 + r["同时长度"] / 2) * k, 0.43, 0)
        case "REL-03":
            return "收信端", (-0.58 + 0.12 * (2.4 + a * t * 1e9), 0, 0)
        case "REL-04":
            return "地球钟", (-0.5, -0.55 + 0.11 * r["地球钟"], 0)
        case "REL-06":
            return "发射钟", (
                -0.4 + 0.1 * sin(tau * r["发射钟"]),
                -0.56 + 0.17 * a + 0.1 * cos(tau * r["发射钟"]),
                0,
            )
        case "REL-07":
            return "正像", (0.34 * cos(b) * r["正像"], 0.31 * sin(b) * r["正像"], 0)
        case "MAT-01":
            return "入射光", (-0.95 + 0.42 * (t % 1), 0, 0)
        case "MAT-02":
            return "110反射", (0.6, -0.57 + 0.04 * r["110强度"], 0)
        case "MAT-03":
            return "波包中心", (0.04 * r["包络中心"] - 0.94, 0.39, 0)
        case "MAT-08":
            return (
                "通量高度",
                lambda x, y, z: (
                    abs(y - (0.1 + min(0.35, max(-0.35, r["面元通量"])))) < EPS
                    and x < 0
                ),
            )
        case "HEP-01":
            return "跃迁位置", (
                -0.57,
                0.54 - 1.05 / a + (1.05 / a - 1.05 / b) * t / 5,
                0.04,
            )
        case "HEP-04":
            return "子粒子能量", (0.24 * t - 0.48, -0.46 + 0.077 * r["能量一"], 0)
        case "HEP-05" if "重建质量" in r:
            d = 0.42 / max(r["能量一"], r["能量二"])
            return "第一个事例动量", (
                -0.49 + d * r["横向一"],
                d * r["竖向一"],
                d * r["纵向一"],
            )
        case "HEP-05":
            return "首个质量格", (0.09 + 0.4 / b, -0.48, 0)
        case "AST-01" if "波长一" in r:
            return "主星谱线", (
                0.48 + 3.9 * (r["波长一"] - 500),
                -0.53 + 0.0066 * r["谱点"],
                0,
            )
        case "AST-02":
            return "光变降幅", (0.07 + 0.83 * t / 7200, 0.26 - 8 * r["降幅"], 0)
        case "AST-03":
            return (
                "角位置",
                lambda x, y, z: abs(x - 0.46 - 0.67 * b * r["角位置"]) < EPS,
            )
        case "AST-05" | "AST-08":
            return (
                "扫谱标记",
                lambda x, y, z: (
                    abs(x - 0.06 - 0.21 * (r["扫谱波长"] / r["峰波长"] - 0.15)) < EPS
                ),
            )
        case "AST-06":
            return "速度曲线", (0.05 + 0.87 * b, r["圆周速度"] / 500000 - 0.46, 0)
        case "QM-08":
            angle = tau * t * (1 - 2 * b)
            return "参数回路", (
                -0.4 + 0.44 * sin(a) * cos(angle),
                0.44 * cos(a),
                0.44 * sin(a) * sin(angle),
            )
        case "QO-01":
            return "光子入口", (-0.68, -0.36, 0)
        case "QO-06":
            return "正交角", (-0.42 + 0.31 * cos(a), 0.31 * sin(a), 0)
        case "QO-07":
            return "原子位置", (b * 1.6 - 0.8, 0.22 + 0.21 * sin(pi * b), -0.25)
        case "QO-08":
            return "测量基", tuple(0.48 * (i == b) for i in range(3))
        case "REL-05":
            return "横向球壳", (
                0,
                0.38 * (1 + t * t * r["横向梯度"] / 2),
                0,
            ) if b == 0 else (
                0.38 * 0.5 * t * t * (1 - (1 + a * a) ** -1.5) / a,
                0.38 * (1 + t * t * r["横向梯度"] / 2),
                0,
            )
        case "REL-08":
            h = p[2] * 0.5e-21 * cos(tau * t * 100)
            return "干涉臂", (
                0.42 * (cos(a) + h * (sin(a) if b else cos(a))),
                0.42 * (sin(a) + h * (cos(a) if b else -sin(a))),
                0,
            )
        case "MAT-04":
            return "轻粒子", (-0.90 + 0.12 * r["轻位移"], 0.24, 0)
        case "MAT-05":
            return "能带最低点", (0.05, -0.44 * a, 0)
        case "MAT-06":
            return "霍尔电压", (0.51 + 0.39 * a, 680 * r["电压"], 0)
        case "MAT-07":
            return "选态能级", (0.88, 0.14 + 0.13 * r["选态能量"], 0)
        case "HEP-02":
            hz = r["扫描频移"]
            line = lambda freq: exp(-0.5 * ((hz - freq) / p[2]) ** 2)
            h = r["中央分量"] * line(0) + r["单侧分量"] * (
                line(r["频移"]) + line(-r["频移"])
            )
            return "扫描谱线", (0.47 + 0.88 * hz / 1.1e10, -0.4 + 0.32 * h, 0)
        case "HEP-03":
            return "首个衰变", (-0.91 + 0.011 * (t >= r.get("首个寿命",float("inf"))), 0.38, 0)
        case "HEP-06":
            return "模式振幅", (0.54 - 0.03 * r["共轭模"], 0.28 + 0.21 * r["振幅"], 0)
        case "HEP-07":
            return "左电流", (-0.92 + 0.29 * b + 0.03 * r["左流"], -0.49, 0)
        case "HEP-08":
            x = sqrt(max(0, a)) + p[2] * r["微扰"]
            y = (1 - p[2]) * r["微扰"]
            return "势能增量", (
                0.5 * (x * cos(p[3]) - y * sin(p[3])),
                -0.38 + 0.24 * r["势能增量"] / (1 + abs(a)),
                0.38 * (x * sin(p[3]) + y * cos(p[3])),
            )
        case "AST-01":
            return "混合标记", (0.492, -0.53 + 0.0066 * r["谱点"], 0)
        case "AST-04":
            q = tau * t / 31557600
            for i in range(40):
                q = tau * t / 31557600 + a * sin(q)
            return "轨道位置", (
                0.42 * cos(q) - 0.41,
                0.42 * sqrt(1 - a * a) * sin(q),
                0,
            )
        case "AST-07":
            return "右上星系", (
                -0.47 + 0.114 * (2 - a) * r["尺度因子"],
                0.228 * r["尺度因子"],
                0,
            )
    return None, None


def secondary(key, data, t):
    p = data["params"]
    a = p[0]
    b = p[1] if len(p) > 1 else None
    r = {k: v for k, v, _ in data["readings"]}
    match key:
        case "MEC-06":
            return (
                "轨道半径",
                lambda x, y, z: abs(hypot(x - 0.5 * a, y, z) - 0.5 * r["半径"]) < EPS,
            )
        case "WAV-02":
            u = round(min(t, 2 - t) * 100) * 0.01
            return "入射峰", (1.6 * u - 0.8, 0.22 * exp(-(((u - t) / 0.09) ** 2)), -0.4)
        case "WAV-04":
            return "管口位移", (
                -0.43 * p[2] + 0.024 * r["位移"] * 1.2 * 340 * tau * r["基频"] / 1e6,
                0,
                0,
            )
        case "WAV-06":
            return "合成时标", (1.76 * t / 5 - 0.88, 0.14 * r["合成"], -0.01)
        case "OPT-06":
            u = tau * t
            v = u + tau * r["往返光程"] / p[2]
            return "反射相位", (
                0.12 * (cos(v) - cos(u)),
                0.32 + 0.12 * (sin(v) - sin(u)),
                0,
            )
        case "OPT-07":
            h = 0.72 + 0.18 * r["六百纳米"]
            return "六百纳米强度", (h * sin(p[2]), h * cos(p[2]) - 0.42, -0.3)
        case "EM-02":
            n = 12 if abs(a - 0.4) < 0.09 else 8
            j = min(int(t * n / 5), n - 1)

            def corner(i, j):
                q = (2 * i / n - 1, 2 * j / n - 1, 1)
                return [x * 0.4 * (b + (1 - b) / hypot(*q)) for x in q]

            return "选中面元", tuple(
                (x + y) / 2
                for x, y in zip(corner(n // 2, j), corner(n // 2 + 1, j + 1))
            )
        case "EM-06":
            d = (
                0.45
                * b
                * r["有效电流"]
                / (b * r["有效电流"] + r["电感电压"] + r["电容电压"])
            )
            return "电阻相角", (-0.48 + d * cos(tau * a * t), d * sin(tau * a * t), 0)
        case "THM-01":
            return "乙速率箱", (
                0.1 + 0.039 * 6 * sqrt(1.380649e-23 * b / (a * 6.64e-27)) / 1050,
                -0.53,
                0,
            )
        case "THM-04":
            return "隔板开度", (0, -0.46 + 0.9 * min(t, 1), 0)
        case "FLU-05":
            return "上边界流速", (-0.8 + 2 * r["剪应力"] * a / p[2], 20 * a, 0.18)
        case "QO-02" if t:
            return (
                "单光子末次点击",
                lambda x, y, z: dist((abs(x), y, z), (0.55, 0.11, 0.08)) < EPS,
            )
        case "QO-03" if t:
            return "单光子末次落点", (0.024 * ((t - 1) % 64) - 0.75, 0.5, 0.32)
        case "QO-06":
            return "噪声椭圆", (-0.42 + 0.2 * sqrt(r["模型方差"]), 0, 0)
        case "MAT-01":
            d = 0.24e-10 * r["倒矢"] / tau
            return "倒格点", (0.36 + 0.24e-10 / b - d * sin(p[2]), d * cos(p[2]), 0)
        case "MEC-03":
            d = 0.66 * (1.4 * r["甲平动"] / (9.81 * sin(a)) - 1)
            return "滚动球心", (
                d * cos(a) - 0.19 + 0.068 * sin(a),
                -0.022 - d * sin(a) + 0.068 * cos(a),
                -0.3,
            )
        case "EM-05":
            return "正极板端", (0.16, 0.325, 0.24)
        case "EM-08":
            return "半波长电场", (0.4, -0.08 * a * cos(tau * 299792458 * t), 0)
        case "THM-07":
            return "冷端温度", (0.8, 0.27 - 0.001 * (r["热端温度"] - r["冷端温度"]), 0)
        case "QO-04":
            return "甲一测量轴", (-0.71 + 0.17 * sin(a), 0.34 + 0.17 * cos(a), 0)
        case "MAT-07":
            return "绕数矢端", (
                0.21 + 0.14 * a * cos(tau * t / 6),
                0.14 + 0.14 * a * sin(tau * t / 6),
                0,
            )
    return None, None


def png(name, report):
    path = FRAMES / (name + ".png")
    report["png_sha256"] = sha256(path.read_bytes()).hexdigest()
    with Image.open(path) as im:
        if im.mode != "RGBA" or im.size != (1664, 1024):
            raise ValueError("unexpected render format")
        im.load()
        if all(x == y for x, y in im.getextrema()):
            raise ValueError("empty render")
        return im.copy()


def endpoints(data):
    for p, _, c in data["points"]:
        yield p, c, True
    for a, b, c in data["lines"][9:]:
        yield a, c, False
        yield b, c, False


def validate(audit, which, report):
    key = audit["id"]
    name = key + "-" + which
    payload = (FRAMES / (name + ".json")).read_bytes()
    report["data_sha256"] = sha256(payload).hexdigest()
    data = json.loads(payload)
    if labs[data["id"]] != key:
        raise ValueError("gallery ID mismatch")
    report["tick"] = tick = data["tick"]
    report["params"] = data["params"]
    duration, end, kind = audit["recipe"]["clock"]
    if not 0 <= tick <= end or bool(tick) == (which == "initial"):
        raise ValueError("unexpected tick")
    t = tick if kind == "trial" else duration * tick / end
    if which == "initial":
        state = audit["states"][0]
        report["tour_match"] = (
            data["readings"] == state["readings"]
            and data["params"] == state["params"]
            and len(data["points"]) == state["beads"]
            and len(data["lines"]) == state["lines"]
        )
    with png(name, report) as im:
        px = im.load()
        probes = []

        for pt, c, bead in endpoints(data):
            if not all(isfinite(a) for a in pt) or not 0 <= c < 2**24:
                raise ValueError("invalid geometry")
            if bead:
                probes.append((pt, c, True))
        for a, b, c in data["lines"][9:]:
            probes.append(([(i + j) / 2 for i, j in zip(a, b)], c, False))
        sampled = probes[:: max(1, (len(probes) + 63) // 64)]
        report["samples"] = len(sampled)
        report["hits"] = sum(ink(px, *p) for p in sampled)
        report["probes"] = []
        for label, goal in [feature(key, data, t), secondary(key, data, t)]:
            if label is None:
                continue
            result = {"label": label}
            report["probes"].append(result)
            if not callable(goal):
                result["expected"] = goal
            matches = []
            for pt, c, bead in endpoints(data):
                v = local(pt, key == "WAV-01")
                if goal(*v) if callable(goal) else dist(goal, v) < EPS:
                    matches.append(
                        {
                            "local": v,
                            "projected": project(pt),
                            "color": f"#{c:06x}",
                            "bead": bead,
                            "ink": ink(px, pt, c, bead),
                        }
                    )
            result["landmark"] = next(
                (m for m in matches if m["ink"]), matches[0] if matches else None
            )
        report["geometry"] = len(report["probes"]) > 0 and all(
            p["landmark"] for p in report["probes"]
        )
        report["pixel"] = report["geometry"] and any(
            p["landmark"]["ink"] for p in report["probes"]
        )
        values = {k: v for k, v, _ in data["readings"]}
        if key == "HEP-05" and t == 0:
            bins = data["lines"][9:]
            # A zero-trial histogram must have zero height everywhere. Compare
            # both geometry and the absence of colored pixels inside the bars.
            empty = all(
                a == b
                and not any(
                    ink(px, (a[0], a[1] + 0.88 * h / 20, a[2]), c, False)
                    for h in range(1, 20)
                )
                for a, b, c in bins
            )
            report["empty_histogram"] = (
                empty
                and report["hits"] == 0
                and len(bins) == data["params"][1]
                and values["总数"] == 0
            )
        if key == "QO-02":
            hits = sum(
                dist((abs(x), y, z), (0.55, 0.11, 0.08)) < EPS
                for x, y, z in (local(b[0]) for b in data["points"])
            )
            report["single_photon"] = hits
            if (
                hits != int(t > 0)
                or values["左计数"] + values["右计数"] != t
                or values["乘积和"] != 0
            ):
                raise ValueError("zero-delay isolated source")
        if key in {"QM-06", "QO-05", "QO-06", "HEP-05"}:

            def histogram(y):
                for a, b, c in data["lines"][9:]:
                    if c == 0x47ECD0 and abs(local(a)[1] - y) < EPS:
                        yield (b[1] - a[1]) / 0.88

            if key == "QM-06":
                n = sum(histogram(-0.36)) * 8192 / 6
                report["sample_reconstruction"] = n
                if abs(n - values["径向样本"]) > 0.01:
                    raise ValueError("radial count mismatch")
            elif key == "QO-05":
                q = [h / 0.6 for h in histogram(-0.47)]
                if (
                    len(q) != 4
                    or abs(sum(q) - int(t > 0)) > EPS
                    or (
                        t
                        and abs(abs(q[0] - q[1] + q[2] - q[3]) - values["样本向量长度"])
                        > EPS
                    )
                ):
                    raise ValueError("outcome vector mismatch")
                report["branch_fractions"] = q
            elif key == "QO-06":
                q = [h / 4 for h in histogram(-0.43)]
                if len(q) != 80 or abs(sum(q) - int(t > 0)) > EPS:
                    raise ValueError("incomplete variance histogram")
                report["histogram_integral"] = sum(q)
            else:
                n = sum(histogram(-0.48)) * t
                if abs(n - values["窗内"]) > 0.001:
                    raise ValueError("mass histogram mismatch")
                report["count_reconstruction"] = n
        if key == "QM-04":
            # Integrate only the visible 0<=x<=d barrier interval.
            prob = sum(
                0.2 * (b[1] - a[1]) / 0.88 / 5
                for a, b, c in data["lines"][9:]
                if c == 0x47ECD0 and -EPS <= 46 * local(a)[0] <= data["params"][0] + EPS
            )
            report["barrier_from_bars"] = prob
            if abs(prob - values["垒内概率"]) > EPS:
                raise ValueError("barrier integral mismatch")
    return data


def changed(a, b):
    for k in ("points", "lines"):
        if len(a[k]) != len(b[k]):
            return True
        for (p, q, c), (r, s, d) in zip(a[k], b[k]):
            if (
                c != d
                or dist(p, r) > EPS
                or (dist(q, s) if k == "lines" else abs(q - s)) > EPS
            ):
                return True
    return False


def raster_change(key, first, second, before, after):
    # Read only expected apparatus pixels. UI labels or file metadata may change
    # even on a stalled simulation. A witness has the predicted source color
    # at one condition and lacks it at the same projection in the other.
    with (
        Image.open(FRAMES / (key + "-" + first + ".png")) as left,
        Image.open(FRAMES / (key + "-" + second + ".png")) as right,
    ):
        a, b = left.load(), right.load()
        for label, src, dst, scene in [(first, a, b, before), (second, b, a, after)]:
            for pt, c, bead in endpoints(scene):
                if ink(src, pt, c, bead) and not ink(dst, pt, c, bead):
                    return {
                        "only_at": label,
                        "xy": project(pt),
                        "color": f"#{c:06x}",
                        "bead": bead,
                    }
    return None


def orthogonal(data):
    readings = {k: v for k, v, _ in data["readings"]}
    v, h, drag = data["params"]
    if drag:
        raise ValueError("vacuum projection check requires zero drag")
    # Reconstruct all the strobe pairs, plus both projections. Endpoints of
    # a projection must join the same source sample on that strobe tick.
    beads = [local(z) for z, _, _ in data["points"]]
    segments = [(local(a), local(b)) for a, b, _ in data["lines"][9:]]
    n = int(readings["已飞时间"] / 0.05) + 1
    for i in range(n):
        t = i * 0.05
        x, y = -0.72 + 0.48 * v * t, -0.48 + 0.5 * (h - 4.905 * t * t)
        for p in [(x, y, 0), (-0.72, y, 0.14)]:
            if not any(dist(p, b) < EPS for b in beads):
                raise ValueError("missing equal-time shadow")
        for p in [(x, -0.48, -0.5 * t), (-0.72, y, -0.5 * t)]:
            if not any(
                dist((x, y, 0), a) < EPS and dist(p, b) < EPS for a, b in segments
            ):
                raise ValueError("missing orthogonal projection")
    return {
        "strobe_pairs": n,
        "orthogonal_projections": 2 * n,
        "range": readings["水平位移"],
        "touchdown": readings.get("落地时刻"),
    }


def review(audit, report):
    key = audit["id"]
    seen = {}
    if key == "MEC-01":
        report["scope"] = "native PNG integrity only"
        for name in ["ready", "gate", "comparison"]:
            report[name] = {}
            png(name, report[name]).close()
        return
    for which in ["initial", "later", "changed"]:
        if which == "changed" and not (FRAMES / (key + "-changed.json")).exists():
            continue
        report[which] = {}
        seen[which] = validate(audit, which, report[which])
    a, b = seen["initial"], seen["later"]
    if key == "MEC-02":
        for label, scene in seen.items():
            report[label]["projections"] = orthogonal(scene)
        if "changed" in seen:
            orig = report["later"]["projections"]
            test = report["changed"]["projections"]
            if orig["touchdown"] and test["touchdown"]:
                report["touchdown_delta"] = test["touchdown"] - orig["touchdown"]
                report["range_ratio"] = test["range"] / orig["range"]
                if (
                    abs(report["touchdown_delta"]) > 1e-10
                    or abs(
                        report["range_ratio"]
                        - seen["changed"]["params"][0] / b["params"][0]
                    )
                    > 1e-10
                ):
                    raise ValueError("range/time relationship")
    if a["params"] != b["params"]:
        raise ValueError("later params differ from initial")
    report["time_geometry"] = changed(a, b)
    report["time_reading"] = a["readings"] != b["readings"]
    report["needs_control"] = not (report["time_geometry"] and report["time_reading"])
    if c := seen.get("changed"):
        report["control_geometry"] = changed(b, c)
        report["control_reading"] = b["readings"] != c["readings"]
        report["control"] = (
            b["tick"] == c["tick"]
            and b["params"] != c["params"]
            and report["control_geometry"]
            and report["control_reading"]
        )
    ref = "changed" if report["needs_control"] else "initial"
    report["distinct"] = (
        report.get("control", False) if report["needs_control"] else True
    )
    report["reference"] = ref
    report["raster_change"] = raster_change(key, ref, "later", seen[ref], b)
    for criterion in ("geometry", "pixel"):
        report[criterion] = (
            report["distinct"]
            and report["initial"]["tour_match"]
            and all(report[w][criterion] for w in ("later", ref))
            and report[ref]["png_sha256"] != report["later"]["png_sha256"]
        )
    report["contrast"] = (
        report["geometry"]
        and bool(report["raster_change"])
        and report["later"]["pixel"]
        and (report[ref]["pixel"] or report[ref].get("empty_histogram", False))
    )


def main(args):
    dataset = AUDIT.read_bytes()
    entries = json.loads(dataset)
    from audit import validate

    revision = entries[0]["revision"]
    validate(entries, labs, revision)
    audit = {a["id"]: a for a in entries}
    results = {}
    for key in args or labs:
        results[key] = report = {}
        try:
            review(audit[key], report)
        except (
            OSError,
            IndexError,
            KeyError,
            ValueError,
            TypeError,
            ArithmeticError,
        ) as exc:
            report["error"] = f"{type(exc).__name__}: {exc}"
    rows = {k: r for k, r in results.items() if k != "MEC-01"}
    totals = {
        m: sum(bool(r.get(m)) for r in rows.values())
        for m in [
            "needs_control",
            "control",
            "distinct",
            "geometry",
            "pixel",
            "contrast",
        ]
    }
    totals["errors"] = [k for k, r in results.items() if "error" in r]
    totals["no_match"] = [
        k for k, r in rows.items() if not r.get("initial", {}).get("tour_match")
    ]
    totals["no_contrast"] = [k for k, r in rows.items() if not r.get("distinct")]
    totals["no_landmark"] = [
        k
        for k, r in rows.items()
        if r.get("initial", {}).get("tour_match")
        and r.get("distinct")
        and not r.get("geometry")
    ]
    totals["no_pixel"] = [
        k for k, r in rows.items() if r.get("geometry") and not r.get("pixel")
    ]
    totals["no_raster_change"] = [
        k for k, r in rows.items() if not r.get("raster_change")
    ]
    totals["pixel_with_change"] = sum(
        r.get("pixel", False) and bool(r.get("raster_change")) for r in rows.values()
    )
    print(totals)
    out = {
        "audit_revision": revision,
        "audit_sha256": sha256(dataset).hexdigest(),
        "scope": "Offline projection and color at a model landmark, excluding nine floor lines. Time pairs require changed geometry and readings. Static cases use a different parameter at equal tick. Missing or occluded targets need review. No judgment of comfort, numerical validity or six-column acceptance.",
        "totals": totals,
        "reports": results,
    }
    (FRAMES / ("visual-sample.json" if args else "visual.json")).write_text(
        json.dumps(out, ensure_ascii=False, indent=2, allow_nan=False), "utf8"
    )
    return (
        1
        if totals["errors"]
        or totals["no_match"]
        or totals["no_landmark"]
        or totals["no_contrast"]
        else 0
    )


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
