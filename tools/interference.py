"""SCI-07 instrument checks for WAV, OPT, QM and QO, cases 02 through 08.

cargo run --locked --release -p model --example interference
uv run --no-project python -B tools/interference.py

Read simulation recipes and independently evaluate physical identities. Preserve
the first maximum error and tick per quantity, including finite-sample errors.
For probabilities at N=16384 use 0.025 absolute, g2 0.2, Gaussian variance
6% relative and CHSH S 0.1. These are fixed regression tolerances, not CIs.
Exact identities use 1e-9 unless quadrature or spatial sampling is specified.
"""

import cmath
import hashlib
import itertools
import json
import math
import subprocess
from math import cos, exp, hypot, pi, sin, sqrt, tau
from pathlib import Path
from statistics import NormalDist, linear_regression

from optics import receipt, require

OUT = Path("dist/interference")
EPS = 1e-9


class Run:
    """Keep the full sequence in the source JSON, report worst residuals."""

    def __init__(self, item, code, parents):
        r = item["recipe"]
        ticks = [s["tick"] for s in r["samples"]]
        self.id, self.p, self.rows = receipt(item, code, ticks, selected_seq=len(ticks))
        self.trace = item["trace"]
        self.code = code
        self.last = self.rows[-1]
        self.tick = ticks[-1]
        self.ticks = ticks
        duration, end, unit = r["clock"]
        stat = code.startswith("QO") or code == "QM-07"
        require(unit == ("trial" if stat else "s"), code)
        if stat:
            n = 65536 if code == "QO-04" else 16384
            require(
                ticks == [0, 1, 2, 3, 4, 64, 1024, n] and duration == end == n, code
            )
        else:
            require(
                end == 1200 and ticks == sorted(set(ticks)) and len(ticks) >= 6, code
            )
        require(
            ticks[0] == 0 and ticks[-1] == end and item["selected_seq"] == len(ticks),
            code,
        )
        self.times = [tick * duration / end for tick in ticks]
        if parents:
            sources = [p for p in parents if [p.id, p.tick] == r["parent"]]
            require(len(sources) == 1 and self.id == parents[-1].id + 1, self.id)
            changes = sum(a != b for a, b in zip(sources[0].p, self.p, strict=True))
            require(changes == 1, (code, self.id, changes))
        else:
            require(r["parent"] is None, code)
        self.worst = {}
        self.report = {
            "run": self.id,
            "model": r["model"],
            "parent": r["parent"],
            "inputs": self.p,
            "units": r["units"],
            "seed": r["seed"],
            "clock": r["clock"],
            "sample_count": len(ticks),
            "worst": self.worst,
        }

    def points(self):
        for tick, t, y in zip(self.ticks, self.times, self.rows, strict=True):
            self.tick = tick
            self.row = y
            yield t, y

    def check(self, key, expected, actual=None, tol=EPS, kind="identity"):
        if actual is None:
            actual = self.row[key]
        err = abs(actual - expected)
        d = {
            "tick": self.tick,
            "expected": expected,
            "actual": actual,
            "abs_error": err,
            "limit": tol,
            "comparison": kind,
        }
        require(math.isfinite(err) and err <= tol, (self.code, self.id, key, d))
        if key not in self.worst or err > self.worst[key]["abs_error"]:
            self.worst[key] = d

    def rate(self, key, value, prob, tolerance=0.025):
        self.check(
            key, prob, value, 0 if prob == 0 or prob == 1 else tolerance, "sampling"
        )

    def histogram(self, gain, n):
        bars = [dy * n / gain for dy in self.trace]
        require(all(abs(h - round(h)) < 1e-7 and h >= 0 for h in bars), self.id)
        counts = list(map(round, bars))
        self.check("图形计数和", n, sum(counts), 0, "geometry")
        return counts

    def interval(self, successes, n):
        if n == 0:
            require({"区间下限", "区间上限"}.isdisjoint(self.row), self.id)
            return
        # Score interval endpoints solve (k-np)^2 = z² np(1-p).
        z = 1.96
        b = 2 * successes + z * z
        root = z * sqrt(z * z + 4 * successes * (1 - successes / n))
        self.check("区间下限", (b - root) / (2 * (n + z * z)))
        self.check("区间上限", (b + root) / (2 * (n + z * z)))


def hbt(r):
    source, lag, dark, sat = r.p
    require(len(r.trace) == 16384 - int(lag), r.id)
    # For thermal light: P(empty at one port)=2/3 and P(vacuum)=1/2,
    # hence coincidence probability after two threshold detectors is 1/6.
    if lag:
        ideal = 1
    elif sat:
        require(source == 2 and dark == 0, r.id)
        ideal = 1.5
    elif dark:
        require(source == 0, r.id)
        ideal = (dark + dark**2) / (0.5 + dark) ** 2
    else:
        ideal = source
    for t, y in r.points():
        n = max(0, int(t - lag))
        pairs = r.trace[:n]
        x = sum(a for a, _ in pairs)
        z = sum(b for _, b in pairs)
        both = sum(a * b for a, b in pairs)
        r.check("总脉冲", t)
        r.check("配对数", n)
        r.check("左计数", x)
        r.check("右计数", z)
        r.check("乘积和", both)
        r.check("模型关联", ideal)
        if x * z:
            r.check("二阶关联", (both / n) / ((x / n) * (z / n)))
        else:
            require("二阶关联" not in y, r.id)
    r.check("样本关联", ideal, r.last["二阶关联"], 0 if ideal == 0 else 0.2, "sampling")
    for key in ["左计数", "右计数"]:
        r.check(
            key + "均值",
            1 / 3 if sat else 0.5 + dark,
            r.last[key] / n,
            0.05,
            "sampling",
        )


def events(r, spin):
    a, switch = r.p
    require(
        len(r.trace) == 16384 and set(r.trace) <= ({-1, 0, 1} if spin else {-1, 1}),
        r.id,
    )
    if spin:
        prob = (1 + (1 if switch else -1) * cos(a)) / 2
    else:
        prob = cos(a / 2) ** 2 if switch else 0.5
    for t, y in r.points():
        detected = r.trace[: int(t)]
        yes = detected.count(1)
        seen = len(detected) - detected.count(0)
        if spin:
            r.check("初数", t)
            r.check("中数", seen)
            r.check("末数", yes)
            r.check("理论中率", prob)
            for key, den in [("末级条件", seen), ("联合频率", t)]:
                if den:
                    r.check(key, yes / den)
                else:
                    require(key not in y, r.id)
        else:
            r.check("左口", yes)
            r.check("右口", detected.count(-1))
            r.check("理论左率", prob)
            r.interval(yes, t)
    if spin:
        r.rate("中级样本比", seen / t, prob)
        r.rate("联合频率与理论", yes / t, prob**2, 0.02)
        if seen:
            r.rate("末级条件与理论", yes / seen, prob, 0.03)
    else:
        r.rate("样本左率", yes / t, prob)


def chsh(r):
    require(len(r.trace) == 65536, r.id)
    tables = [[0] * 4 for _ in range(4)]
    start = 0
    for t, y in r.points():
        for i in range(start, int(t)):
            g, a, b = r.trace[i]
            require(g == i % 4 and a in (0, 1) and b in (0, 1), (r.id, i))
            tables[g][2 * a + b] += 1
        start = int(t)
        r.check("总试次", t)
        estimates = []
        for g, counts in enumerate(tables):
            key = "甲" + "一二"[g // 2] + "乙" + "一二"[g % 2]
            for suffix, m in zip(["正正", "正负", "负正", "负负"], counts, strict=True):
                r.check(key + suffix, m)
            size = sum(counts)
            if size:
                pp, pm, mp, mm = counts
                estimates.append(
                    ((pp + pm) / size, (pp + mp) / size, 2 * (pp + mm) / size - 1, size)
                )
        if t >= 4:
            s = sum(
                e * (1 if j < 3 else -1) for j, (_, _, e, _) in enumerate(estimates)
            )
            se = sqrt(sum((1 - e * e) / k for _, _, e, k in estimates))
            r.check("联合量", s)
            r.check("标准误估计", se)
        else:
            require({"联合量", "标准误估计"}.isdisjoint(y), r.id)
    target = 0
    for g, (pa, pb, e, k) in enumerate(estimates):
        angle = r.p[g // 2] - r.p[2 + g % 2]
        ideal = 0 if r.p[4] else 2 * cos(angle) ** 2 - 1
        target += (1 if g < 3 else -1) * ideal
        require(k == 16384, r.id)
        r.rate(f"甲正{g}", pa, 0.5)
        r.rate(f"乙正{g}", pb, 0.5)
        r.check(f"E{g}", ideal, e, 0.05, "sampling")
    r.check("S与期望", target, s, 0.1, "sampling")
    r.report.update(
        joint_counts=tables,
        p_a_p_b_E_N=estimates,
        S_interval_normal95=[s - 1.96 * se, s + 1.96 * se],
    )


def teleport(r):
    state, send, swap = r.p
    a, b = [(1, 0), (0, 1), (1, 1), (1, -1), (1, 1j), (1, -1j)][int(state)]
    scale = sqrt(abs(a) ** 2 + abs(b) ** 2)
    a, b = a / scale, b / scale

    def pauli(j, x, y):
        if j & 1:
            x, y = y, x
        return (x, -y) if j & 2 else (x, y)

    fid = []
    for j in range(4):
        correction = ([1, 0, 2, 3] if swap else [0, 1, 2, 3])[j] if send else 0
        x, y = pauli(correction, *pauli(j, a, b))
        fid.append(abs(a.conjugate() * x + b.conjugate() * y) ** 2)
    for t, y in r.points():
        for suffix, prob in zip("零一二三", fid, strict=True):
            r.check("保真" + suffix, prob)
        r.check("模型合态长度", abs(sum(fid) / 2 - 1))
        require(("样本向量长度" in y) == bool(t), r.id)
    counts = r.histogram(0.6, 16384)
    for j, c in enumerate(counts):
        r.rate(f"贝尔分支{j}", c / 16384, 0.25)
    r.check(
        "样本向量长度",
        abs(sum((2 * f - 1) * n for f, n in zip(fid, counts, strict=True)) / 16384),
    )
    r.report["bell_counts"] = counts


def homodyne(r):
    angle, squeeze, eta = r.p
    # Rotate a quadrature by twice the local oscillator angle in the
    # covariance tensor, then couple the unmeasured vacuum port.
    var = 1 + eta * (
        math.cosh(2 * squeeze) - math.sinh(2 * squeeze) * cos(2 * angle) - 1
    )
    for t, y in r.points():
        r.check("模型方差", var)
        require(("差分方差" in y) == (t >= 2), r.id)
    bars = r.histogram(4, 16384)
    require(len(bars) == 80, r.id)
    normal = NormalDist(0, sqrt(var))
    worst = max(
        abs(sum(bars[:i]) / 16384 - normal.cdf(0.2 * i - 8)) for i in range(1, 80)
    )
    r.check("差分直方图累积偏差", 0, worst, 0.016, "sampling")
    r.check("方差倍率", 1, r.last["差分方差"] / var, 0.06, "sampling")


def cavity(r):
    time, position = r.p
    p = (1 + cos(2 * time * sin(pi * position))) / 2
    for n, y in r.points():
        r.check("激发概率", p)
        r.check("平均光子", 1 - p)
        k = y["激发数"]
        require(k.is_integer() and 0 <= k <= n, r.id)
        r.check("光子数", n - k)
        r.interval(k, n)
    r.rate("样本激发率", k / n, p)


def tomography(r):
    pure, basis = map(int, r.p)
    keys = ["对角差", "圆偏振差", "水平差"]
    for t, y in r.points():
        n = int((t + 2 - basis) // 3)
        k = y["选基正向"]
        require(0 <= k <= n and k.is_integer(), r.id)
        r.check("基样本量", n)
        r.interval(k, n)
        if n:
            r.check(keys[basis], (k - (n - k)) / n)
        else:
            require(keys[basis] not in y, r.id)
        if t >= 3:
            length = hypot(*(y[key] for key in keys))
            r.check("原始长度", length)
            r.check("拟合长度", min(1, length))
        else:
            require({"原始长度", "拟合长度"}.isdisjoint(y), r.id)
    r.rate("选基正向率", k / n, 1 if pure and basis == 0 else 0.5)
    for key, x in zip(keys, r.trace, strict=True):
        r.check("拟合球面" + key, y[key] / max(1, length), x / 0.3, EPS, "geometry")
    fit = hypot(*r.trace) / 0.3
    eigen = [(1 + fit) / 2, (1 - fit) / 2]
    require(min(eigen) >= -EPS and abs(sum(eigen) - 1) < EPS, r.id)
    r.report["eigenvalues"] = eigen


def gaussian(r):
    width, momentum, probe = r.p
    for t, y in r.points():
        r.check("动量宽度", 0.5 / width)
        r.check("中心", momentum * t)
        r.check("初宽回推", width**2, y["位置宽度"] ** 2 - (y["动量宽度"] * t) ** 2)
        # Log derivative of a Gaussian with complex width.
        d = 1j * momentum - (probe - momentum * t) / (2 * width**2 + 1j * t)
        r.check("相位梯度", d.imag)
    slope, intercept = linear_regression(
        [t * t for t in r.times], [y["位置宽度"] ** 2 for y in r.rows]
    )
    r.check("宽度平方斜率", 1 / (4 * width**2), slope)
    r.check("宽度平方截距", width**2, intercept)


def well(r):
    length, p, phi, mix = r.p
    e1, e2 = [(j * pi / length) ** 2 / 2 for j in (1, 2)]

    # Integrate left-half Born density using complex amplitudes instead of
    # substituting the solver's analytic cross term.
    def integral(n):
        waves = []
        for i in range(n):
            x = (i + 0.5) / (2 * n)
            waves.append((sqrt(p) * sin(pi * x), sqrt(1 - p) * sin(tau * x)))
        return waves

    grids = [integral(n) for n in (128, 256)]
    for t, y in r.points():
        r.check("能级差", e2 - e1)
        r.check("拍频周期", tau / (e2 - e1))
        phase = cmath.exp(1j * (phi - (e2 - e1) * t))
        coarse, fine = [
            sum(a * a + b * b if mix else abs(a + b * phase) ** 2 for a, b in grid)
            / len(grid)
            for grid in grids
        ]
        r.check("左半概率", fine, None, 4e-6, "quadrature")
        require(abs(fine - y["左半概率"]) <= abs(coarse - y["左半概率"]) + 1e-12, r.id)
    ys = [y["左半概率"] for y in r.rows]
    if mix or p == 1:
        r.check("静态振幅", 0, max(ys) - min(ys))
    else:
        crossings = []
        for j in range(len(ys) - 1):
            if ys[j] > 0.5 >= ys[j + 1]:
                crossings.append(
                    r.times[j]
                    + (r.times[j + 1] - r.times[j])
                    * (ys[j] - 0.5)
                    / (ys[j] - ys[j + 1])
                )
        r.check(
            "向下过零周期",
            tau / (e2 - e1),
            crossings[1] - crossings[0],
            0.002,
            "time interpolation",
        )


def barrier(r):
    d, h = r.p
    normal = NormalDist(1, 0.1)

    # Incident spectral density integrated against the plane-wave
    # transmission coefficient; no phase matching from the product.
    def transmit(n):
        dk = 1.2 / n
        result = 0
        for j in range(n):
            k = 0.4 + (j + 0.5) * dk
            energy = k * k / 2
            u = abs(h - energy)
            trig = math.sinh if h > energy else sin
            barrier = trig(d * sqrt(2 * u))
            result += dk * normal.pdf(k) / (1 + h * h * barrier**2 / (4 * energy * u))
        return result

    limit = transmit(2048)
    tail = 1 - normal.cdf(sqrt(2 * h))
    for t, y in r.points():
        r.check(
            "三区概率和",
            1,
            y["右侧概率"] + y["左侧概率"] + y["垒内概率"],
            0.002,
            "finite domain",
        )
        r.check("高能尾", tail, None, 1e-5, "spectral truncation")
    r.check("透射谱加密", limit, transmit(1024), 1e-8, "quadrature")
    r.check(
        "分离后透射", limit, r.last["右侧概率"], 0.002, "finite time vs infinite time"
    )
    require(
        r.rows[0]["左侧概率"] > 0.99
        and r.last["右侧概率"] > tail
        and r.last["垒内概率"] < 0.002,
        r.id,
    )


def oscillator(r):
    x, omega, probe = r.p
    for t, y in r.points():
        r.check("中心", x * cos(omega * t))
        r.check("宽度", sqrt(1 / (2 * omega)))
        r.check(
            "激发态密度", 2 * omega * probe**2 * NormalDist(0, y["宽度"]).pdf(probe)
        )
    roots = [t for t, y in zip(r.times, r.rows, strict=True) if abs(y["中心"]) < EPS]
    r.check("过零角频率", omega, pi / (roots[1] - roots[0]))


def orbital(r):
    state, x, _, _ = r.p

    def radial(u):
        return [
            4 * u**2 * exp(-2 * u),
            u**2 * (2 - u) ** 2 * exp(-u) / 8,
            u**4 * exp(-u) / 24,
        ][int(state)]

    rho = [exp(-2 * x) / pi, (2 - x) ** 2 * exp(-x) / (32 * pi), 0][int(state)]

    def shell(start, count=64):
        return (
            sum(radial(start + (j + 0.5) * 0.25 / count) for j in range(count))
            * 0.25
            / count
        )

    for t, y in r.points():
        r.check("赤道密度", rho)
        r.check("径向密度", radial(x))
        r.check("薄壳概率", shell(x, 256), None, 1e-5, "quadrature")
        r.check("径向样本", int(t * 1024))
    bins = r.histogram(6, 8192)
    require(len(bins) == 80, r.id)
    masses = [shell(0.25 * j) for j in range(80)]
    residual = max(
        abs(sum(masses[:i]) / sum(masses) - sum(bins[:i]) / 8192) for i in range(1, 81)
    )
    r.check("径向经验分布偏差", 0, residual, 0.03, "sampling plus finite grid")


def berry(r):
    colat, reverse, fast = r.p
    direction = -1 if reverse else 1
    areasign = direction * 4 * pi * sin(colat / 2) ** 2
    # Bargmann phase from adjacent normalized spinors on the same loop.
    n = 8192
    overlap = (
        cos(colat / 2) ** 2 + cmath.exp(1j * direction * tau / n) * sin(colat / 2) ** 2
    )
    geometric = -n * cmath.phase(overlap)
    for _, y in r.points():
        r.check("回路立体角", areasign)
        if fast:
            require({"闭合几何相位", "末态投影"}.isdisjoint(y), r.id)
        else:
            r.check(
                "闭合相位模整周",
                0,
                math.remainder(y["闭合几何相位"] - geometric, tau),
                1e-6,
                "finite spinor loop",
            )
            r.check("末态投影", 1)


def lens(r):
    obj, focal, screen = r.p
    for _, y in r.points():
        if obj == focal:
            require({"像距", "放大率"}.isdisjoint(y) and r.trace == 0, r.id)
            r.check("清晰实像", 0)
            continue
        r.check("焦距回推", focal, 1 / (1 / obj + 1 / y["像距"]))
        r.check("放大率", focal / (focal - obj))
        r.check("清晰实像", int(abs(y["像距"] - screen) < EPS and obj > focal))
        require((r.trace > 1) == (obj < focal), r.id)


def dielectric(r):
    theta, index, depth = r.p
    kz = cmath.sqrt(1 - (index * sin(theta)) ** 2)
    kr = index * cos(theta)
    amp = (kr - kz) / (kr + kz)
    for _, y in r.points():
        r.check("折射率回推", index, 1 / sin(y["临界角"]))
        r.check("反射率", abs(amp) ** 2)
        r.check("法向透射率", kz.real / kr * abs(1 + amp) ** 2)
        r.check("相对场幅", abs((1 + amp) * cmath.exp(1j * tau * depth * kz)))
        if kz.imag:
            r.check("衰减深度波长比", 1 / (tau * kz.imag))
            require(
                y["反射率"] == 1 and y["法向透射率"] == 0 and y["相对场幅"] > 0, r.id
            )
        else:
            require("衰减深度波长比" not in y, r.id)


def polarizers(r):
    a, insert = r.p
    for _ in r.points():
        r.check("初强", 1)
        r.check("中强", (1 + cos(2 * a)) / 2 if insert else 1)
        r.check("末强", sin(2 * a) ** 2 / 4 if insert else 0)


def mirror(r):
    d, wavelength, _ = r.p
    for _, y in r.points():
        r.check("中心强度", cos(tau * d / wavelength) ** 2)
        r.check("周期数", abs(d) / (wavelength / 2))
        r.check("相位回推位移", d, y["相位"] * wavelength / (2 * tau))


def film(r):
    d, index, wavelength = r.p
    # Sum reflected complex electric fields by number of round trips.
    r12 = (1 - index) / (1 + index)
    delay = cmath.exp(1j * 2 * tau * index * d / wavelength)
    reflected = r12
    for j in range(1, 24):
        reflected -= (1 - r12 * r12) * r12 ** (2 * j - 1) * delay**j
    for _ in r.points():
        r.check("反射率", abs(reflected) ** 2)
        r.check("往返光程", 2 * index * d)
        r.check("上界面相变", cmath.phase(complex(r12, 0)))


def grating(r):
    count, d, theta = r.p

    def power(u, wavelength):
        return (
            abs(
                sum(
                    cmath.exp(1j * tau * j * d * u / wavelength)
                    for j in range(int(count))
                )
                / count
            )
            ** 2
        )

    for _, y in r.points():
        for name, lam in [("六百纳米", 600), ("四百纳米", 400)]:
            r.check(name, power(sin(theta), lam))
        width = y["六百纳米半宽正弦"]
        r.check("主峰旁首零点", 0, power(1200 / d + width, 600))
        r.check("宽度回推缝数", count, 600 / (width * d))


def fourier(r):
    transmit, cycles, probe = r.p
    # Propagate periodic amplitude via a 128-point DFT. Restrict the aperture
    # before inverse transformation and square only in the detector plane.
    field = [cos(pi * cycles * j / 128) ** 2 for j in range(128)]
    modes = [0, -cycles, cycles] if transmit else [0]
    dft = [
        sum(a * cmath.exp(-1j * tau * j * k / 128) for j, a in enumerate(field)) / 128
        for k in modes
    ]

    def image(x):
        return (
            abs(
                sum(
                    c * cmath.exp(-1j * tau * x * k)
                    for c, k in zip(dft, modes, strict=True)
                )
            )
            ** 2
        )

    for _ in r.points():
        r.check("像面强度", image(probe))
        r.check("物面强度", cos(pi * cycles * probe) ** 4)
        r.check("边带频率", cycles)
    require(len(r.trace) == 129, r.id)
    for j, v in enumerate(r.trace):
        r.check("全像面强度", image(j / 128), v / 0.6, EPS, "geometry")


def reflection(r):
    free, x = r.p
    for t, y in r.points():
        r.check("端斜率" if free else "端位移", 0)
        r.check("入射", exp(-(((t - x) / 0.09) ** 2)))
        r.check("反射", (1 if free else -1) * exp(-(((t - 2 + x) / 0.09) ** 2)))
    peaks = [
        max(range(len(r.rows)), key=lambda i: abs(r.rows[i][key]))
        for key in ["入射", "反射"]
    ]
    j, k = peaks
    ratio = r.rows[k]["反射"] / r.rows[j]["入射"]
    r.check("反射峰比", 1 if free else -1, ratio, 0.02, "sampled extrema")
    r.check("往返差", r.times[k] - r.times[j])
    r.check("峰位回推波速", 1, 2 * (1 - x) / r.last["往返差"])


def standing(r):
    tension, mode, x, length = r.p
    speed = sqrt(tension)
    for t, y in r.points():
        r.check("波速", speed)
        r.check("基频", speed / (2 * length))
        r.check("峰间距回推波速", speed, (y["三阶"] - y["一阶"]) * length)
        r.check("二阶", (y["三阶"] + y["一阶"]) / 2)
        r.check("包络", abs(sin(pi * mode * x)))
        r.check(
            "探针",
            sum(
                sin(pi * mode * (x + direction * t * speed / length)) / 2
                for direction in (-1, 1)
            ),
        )


def tube(r):
    closed, x, length = r.p
    f = 340 / (length * (4 if closed else 2))
    for (t, y), left in zip(r.points(), r.trace, strict=True):
        r.check("基频", f)
        r.check("次峰", f + 340 / (2 * length))
        time = cos(tau * f * t)
        phi = tau * f * length * x / 340
        pressure = cos(phi) if closed else -sin(phi)
        particle = -sin(phi) if closed else -cos(phi)
        r.check("声压", pressure * time)
        r.check("位移", particle * time * 1e6 / (1.2 * 340 * tau * f))
        r.check(
            "左端粒子位移方向",
            0 if closed else -time,
            (left + 0.43 * length) / 0.024,
            EPS,
            "geometry",
        )
        r.check("由峰比识管型", closed, round(y["次峰"] / y["基频"]) - 2)


def doppler(r):
    velocity, f = r.p[:2]
    for _, y in r.points():
        r.check("源频", f)
        for side, sign in [("右", 1), ("左", -1)]:
            step = y[side + "次达"] - y[side + "首达"]
            r.check(side + "探头", 1 / step)
            r.check(side + "间距", step * 340)
            r.check(side + "反推速度", velocity, sign * 340 * (1 - f * step))
        if velocity:
            r.check("前方频率比", 1.25, max(y["右探头"], y["左探头"]) / f)
            r.check("后方频率比", 5 / 6, min(y["右探头"], y["左探头"]) / f)


def beats(r):
    difference, phase, base = r.p
    for t, y in r.points():
        amplitude = cmath.exp(1j * tau * base * t) + cmath.exp(
            1j * (tau * t * (base + difference) + phase)
        )
        r.check("合成", amplitude.real)
        r.check("包络", abs(amplitude))
        r.check("第一频率", base)
        if difference:
            r.check("第二频率", base + difference)
        else:
            require("第二频率" not in y, r.id)
    require(
        {round((x + 0.75) / 0.062, 8) for x in r.trace} == {base, base + difference},
        r.id,
    )
    if difference:
        peaks = [
            t for t, y in zip(r.times, r.rows, strict=True) if abs(y["包络"] - 2) < EPS
        ]
        require(len(peaks) == round(5 * difference) + 1, r.id)
        for a, b in itertools.pairwise(peaks):
            r.check("包络峰间距", 1 / difference, b - a, 0.01, "sampled extrema")


def dispersion(r):
    length, sigma, linear = r.p
    for _, y in r.points():
        r.check("相速", sqrt(9.81 * length / tau))
        r.check("包络宽下界", True, y["二阶包络宽"] + EPS >= length / (tau * sigma))
    slopes = [
        linear_regression(r.times, [y[key] for y in r.rows]).slope
        for key in ["包络位置", "波峰位置"]
    ]
    r.check("群速", slopes[0])
    r.check("相速回推", slopes[1], r.last["相速"])
    r.check(
        "群相速比",
        1 if linear else 0.5,
        slopes[0] / slopes[1],
        EPS if linear else 0.02,
        "narrow band",
    )


def array(r):
    phase, spacing, disabled, probe = r.p
    sources = [j for j in range(8) if j + 1 != disabled]

    def amplitude(theta):
        delta = tau * spacing * sin(theta) - phase
        # Pair correlations, no complex phasor accumulation.
        power = (
            sum(cos((j - k) * delta) for j in sources for k in sources)
            / len(sources) ** 2
        )
        return sqrt(max(0, power))

    for _, y in r.points():
        r.check("探针幅比", amplitude(probe), None, 2e-8)
        r.check("主峰幅度", 1, amplitude(y["主峰角"]))
        if spacing == 0.5:
            r.check("主峰角", math.asin(phase / pi), None, pi / 180, "angle scan")
    require(len(r.trace) == 160, r.id)
    for j, (x, y, z) in enumerate(r.trace):
        r.check(
            "角图",
            amplitude((j - 80) * pi / 160),
            hypot(x, y + 0.31, z) / 0.84,
            2e-8,
            "geometry",
        )


CHECKS = {
    "WAV": [reflection, standing, tube, doppler, beats, dispersion, array],
    "OPT": [lens, dielectric, polarizers, mirror, film, grating, fourier],
    "QM": [
        gaussian,
        well,
        barrier,
        oscillator,
        orbital,
        lambda r: events(r, True),
        berry,
    ],
    "QO": [
        hbt,
        lambda r: events(r, False),
        chsh,
        teleport,
        homodyne,
        cavity,
        tomography,
    ],
}
EXPECTED_COUNTS = {
    "WAV": [3, 5, 5, 3, 4, 4, 6],
    "OPT": [5, 6, 5, 7, 6, 6, 5],
    "QM": [5, 5, 3, 4, 7, 5, 5],
    "QO": [7, 5, 3, 18, 6, 7, 6],
}


def contrast(code, runs):
    a, b, c = runs[:3]

    def column(key):
        return [r.last[key] for r in runs]

    match code:
        case "WAV-02":
            ok = a.p[0] == 0 and b.p[0] == 1 and a.last["往返差"] != c.last["往返差"]
        case "WAV-03":
            ok = (
                b.p[2] == 1 / 3
                and c.p[2] == 2 / 3
                and max(b.last["包络"], c.last["包络"]) < 0.01
            )
            runs[3].check("四倍张力基频比", 2, runs[3].last["基频"] / a.last["基频"])
        case "WAV-04":
            ok = a.p[0] == 0 and b.p[0] == 1 and a.last["基频"] == 2 * b.last["基频"]
        case "WAV-05":
            ok = a.p[0] == 68 and b.p[0] == -68 and a.last["右探头"] == b.last["左探头"]
        case "WAV-06":
            ok = a.p[0] == 2 and b.p[0] == c.p[0] == 0 and c.p[1] == pi
        case "WAV-07":
            ok = a.p[2] == 0 and b.p[2] == 1
        case "WAV-08":
            ok = (
                b.p[0] == -c.p[0] != 0
                and runs[4].p[3] == pi / 2
                and runs[4].last["探针幅比"] == 1
            )
            for j in range(1, 160):
                x, y, z = b.trace[j]
                u, v, w = c.trace[-j]
                c.check("相移反向镜像", 0, hypot(x + u, y - v, z - w), EPS, "geometry")
        case "OPT-02":
            ok = (
                a.last["放大率"] == -1
                and b.last["像距"] < 0
                and "像距" not in c.last
                and sum(column("清晰实像")) == 2
            )
        case "OPT-03":
            ok = (
                a.last["反射率"] == 1 > c.last["反射率"]
                and runs[3].last["相对场幅"] > runs[4].last["相对场幅"]
            )
        case "OPT-04":
            ok = [round(x, 8) for x in column("末强")[:4]] == [0.25, 0, 0, 0]
        case "OPT-05":
            ok = sorted(column("周期数")) == [0, 0.25, 0.25, 0.5, 0.5, 1, 1]
            for j in range(1, 4):
                runs[j].check(
                    "反向等强", runs[-j].last["中心强度"], runs[j].last["中心强度"]
                )
        case "OPT-06":
            minima = [r.p[0] for r in runs if r.last["反射率"] < EPS]
            ok = minima == [0, 200, 400] and a.last["反射率"] > 0.1
        case "OPT-07":
            ok = all(
                abs(r.last[k] - 1) < EPS
                for r in runs[1:4]
                for k in ("六百纳米", "四百纳米")
            )
            width = column("六百纳米半宽正弦")
            ok = ok and width[2] > width[1] > width[3]
        case "OPT-08":
            ok = (
                a.last["像面强度"] > c.last["像面强度"]
                and b.last["像面强度"] == runs[3].last["像面强度"]
            )
        case "QM-02":
            ok = (
                b.p[0] < a.p[0] < c.p[0]
                and b.worst["宽度平方斜率"]["actual"]
                > a.worst["宽度平方斜率"]["actual"]
            )
        case "QM-03":
            ok = (
                a.p[3] == 0
                and b.p[3] == 1
                and c.last["拍频周期"] == 4 * a.last["拍频周期"]
            )
        case "QM-04":
            ok = b.p[0] > a.p[0] and b.last["右侧概率"] < a.last["右侧概率"]
        case "QM-05":
            ok = (
                a.last["激发态密度"] == 0 < c.last["激发态密度"]
                and a.last["宽度"] > b.last["宽度"]
            )
        case "QM-06":
            ok = (
                a.p[0] == 1
                and c.p[0] == 2
                and a.rows == b.rows
                and c.rows == runs[3].rows
            )
            ok = (
                ok
                and runs[5].last["赤道密度"] > runs[6].last["赤道密度"]
                and runs[5].last["径向密度"] == 0
            )
        case "QM-07":
            ok = (
                a.p[0] == pi / 2
                and b.last["末数"] == 16384
                and "末级条件" not in c.last
            )
        case "QM-08":
            ok = (
                abs(a.last["闭合几何相位"] + b.last["闭合几何相位"]) < EPS
                and "闭合几何相位" not in c.last
            )
        case "QO-02":
            ok = column("模型关联")[:3] == [0, 1, 2] and a.trace[4:] != runs[3].trace
            for first, offset in [(a, runs[3]), (c, runs[4])]:
                require(
                    offset.trace
                    == [
                        [x[0], y[1]]
                        for x, y in zip(first.trace[4:], first.trace[:-4], strict=True)
                    ],
                    offset.id,
                )
        case "QO-03":
            ok = (
                a.last["左口"] == b.last["右口"] == 16384
                and runs[3].trace == runs[4].trace
            )
        case "QO-04":
            ok = (
                abs(a.worst["S与期望"]["expected"] - sqrt(8)) < EPS
                and b.worst["S与期望"]["expected"] == 0
            )
        case "QO-05":
            ok = {tuple(r.p) for r in runs} == {
                (i, j, k) for i in range(6) for j, k in [(0, 0), (1, 0), (1, 1)]
            }
            require(all(r.last["模型合态长度"] == 0 for r in runs[:6]), code)
        case "QO-06":
            v = column("模型方差")
            ok = abs(v[0] * v[1] - 1) < EPS and v[2] * v[3] > 1 and v[0] < v[2] < 1
        case "QO-07":
            ok = (
                a.last["激发数"] == 0
                and runs[4].last["激发数"] == runs[5].last["激发数"] == 16384
            )
        case "QO-08":
            ok = (
                a.last["原始长度"] > 1
                and a.last["拟合长度"] == 1
                and runs[3].last["原始长度"] < 0.05
            )
            for group in (runs[:3], runs[3:]):
                for tick, rows in zip(
                    a.ticks, zip(*(r.rows for r in group), strict=True), strict=True
                ):
                    common = [
                        {
                            k: v
                            for k, v in row.items()
                            if k not in ("基样本量", "选基正向", "区间下限", "区间上限")
                        }
                        for row in rows
                    ]
                    require(
                        common[0] == common[1] == common[2]
                        and sum(y["基样本量"] for y in rows) == tick,
                        code,
                    )
        case _:
            raise ValueError(code)
    require(ok, (code, "counterexample"))


def reject_corrupt(code, check, r):
    # Perturb a copy after CSV receipt so the science check must catch this
    # fault independently of recipe identity and serialization.
    import copy

    fault = copy.deepcopy(r)
    if code == "QO-04":
        fault.trace[1][0] = 0
    elif code == "QM-07":
        fault.last["末级条件"] = fault.last["联合频率"]
    elif code in ("QO-02", "QO-03", "QO-06", "QO-08", "QM-06", "OPT-08"):
        if code == "QO-02":
            fault.trace[0][0] += 1
        else:
            fault.trace[0] += 1
    else:
        key = next(k for k in fault.last if k in fault.worst)
        fault.last[key] += 1
    try:
        check(fault)
    except ValueError:
        return True
    raise ValueError((code, "undetected corrupt copy"))


def main():
    results = {}
    for domain, checks in CHECKS.items():
        for i, check in enumerate(checks):
            code = f"{domain}-{i + 2:02}"
            result = results[code] = {"checked": False}
            try:
                raw = (OUT / (code + ".json")).read_bytes()
                result["sha256"] = hashlib.sha256(raw).hexdigest()
                runs = []
                for item in json.loads(raw):
                    r = Run(item, code, runs)
                    check(r)
                    runs.append(r)
                require(len(runs) == EXPECTED_COUNTS[domain][i], code)
                contrast(code, runs)
                result["runs"] = [r.report for r in runs]
                result["rejected_corrupt_copy"] = reject_corrupt(code, check, runs[0])
                result["checked"] = True
                print(code, len(runs), "runs checked")
            except (
                ValueError,
                KeyError,
                TypeError,
                IndexError,
                ArithmeticError,
                StopIteration,
                OSError,
            ) as exc:
                result["failure"] = str(exc)
                print(code, exc)
    report = {
        "revision": subprocess.check_output(
            ["git", "rev-parse", "HEAD"], text=True, timeout=10
        ).strip(),
        "criteria": __doc__,
        "scope": "Only host instrument samples, pre-render geometry and recipe consistency. No XR, AI, user or complete experiment verdict.",
        "gaps": [
            "QO-02 clipped bars require successive counter differences. QO-05 and QO-06 use histogram geometry. No unbinned photocurrent export.",
            "QM-04 compares a finite-time packet to an asymptotic analytic spectrum. Product grid refinements and cumulative flux are not checked.",
            "QM-08 checks the closed-loop prediction. No nonadiabatic transition dynamics measured.",
            "QO-04 intervals are approximate under independent trials. CHSH refers to simulated pairs only.",
        ],
        "experiments": results,
    }
    (OUT / "report.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2, allow_nan=False), "utf8"
    )
    print(
        "Runs",
        sum(len(v.get("runs", [])) for v in results.values()),
        "samples",
        sum(r["sample_count"] for v in results.values() for r in v.get("runs", [])),
    )
    return int(len(results) != 28 or not all(x["checked"] for x in results.values()))


if __name__ == "__main__":
    raise SystemExit(main())
