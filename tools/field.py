"""EXT-28. task field -- [local.pfield] [--check [--check-window]]

PFIELD01 + little-endian u32 JSON byte count + UTF-8 header + contiguous payload.
Run --check to export a FLU-08 package and a small scalar calibration volume.
For external scalar grids use the latter as a template or import encode().
X runs fastest, then Y, Z and finally time. Each '1' of present contributes
one whole frame, '0' means a gap, never a zero-valued observation. Scalar
nodes are little-endian finite f32. SI coordinates, seconds and nearest-node
sampling apply throughout. No network, file references, plugins or compression.
"""

import argparse
import json
import math
import struct
from hashlib import sha256
from itertools import pairwise
from pathlib import Path

LAB = Path("model/src/lab/flu")
WAKE = LAB / "dfg.bin"
OUT = Path("dist/field")
LIMIT = 8 << 20
MAGIC = b"PFIELD01"
DFG_SHA = "e5c6f7592f7b187c3064d8bdbfd4df311a3cd78c0b165079840bef876fac19a5"
DFG = {
    "case": "FLU-08 DFG 2D-2 Re=100",
    "source": "model/src/lab/flu/rebuild.rs D2Q9 BGK",
    "rights": "项目自算，仅供项目内复验",
    "encoding": "DFG2D2v1",
    "channel": "涡量",
    "unit": "1/s",
    "shape": [80, 20],
    "origin_m": [0.2525, 0.0125],
    "spacing_m": [0.02, 0.02],
    "axes": "XY",
    "sampling": "nearest-half-up",
    "t0_s": 25,
    "dt_s": 0.01,
    "present": "1" * 501,
    "model": {
        "channel_m": [2.2, 0.41],
        "cylinder_xyr_m": [0.2, 0.2, 0.05],
        "mean_m_s": 1,
        "nu_m2_s": 0.001,
        "solver_dx_m": 0.005,
        "solver_dt_s": 0.00025,
        "inlet": "parabolic, 1s ramp",
        "outlet": "zero gradient",
        "walls": "halfway",
        "storage": "u16 index, f32 CL (1), i8 uv (0.025 m/s), little endian",
        "vorticity": "central difference, interior nodes",
        "dye": "bilinear velocity, explicit Euler, dt=0.01 s",
    },
}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def read(path, limit=LIMIT):
    require(path.is_file() and path.stat().st_size <= limit, "文件缺失或超限")
    with path.open("rb") as f:
        data = f.read(limit + 1)
    require(len(data) <= limit, "文件超限")
    return data


def canonical(meta):
    return json.dumps(
        meta, sort_keys=True, allow_nan=False, separators=(",", ":")
    ).encode()


def encode(meta, body):
    digest = sha256(canonical(meta) + body).hexdigest()
    header = canonical(dict(meta, sha256=digest))
    return MAGIC + struct.pack("<I", len(header)) + header + body


def unique(pairs):
    result = dict(pairs)
    require(len(result) == len(pairs), "元数据重复键")
    return result


def finite(value, lo, hi):
    return type(value) in (int, float) and lo <= value <= hi


def validate(m):
    require(m.keys() in [DFG.keys(), DFG.keys() - {"model"}], "缺少字段或额外字段")
    require(
        type(m["present"]) is str
        and 1 <= len(m["present"]) <= 1024
        and set(m["present"]) <= {"0", "1"}
        and "1" in m["present"],
        "帧掩码",
    )
    if m["encoding"] == "DFG2D2v1":
        require(
            len(m["present"]) == 501
            and canonical(dict(m, present=DFG["present"])) == canonical(DFG),
            "DFG 工况不匹配",
        )
        return 3206
    require(
        m["encoding"] == "f32le"
        and "model" not in m
        and m["sampling"] == "nearest-half-up",
        "未知模型或插值",
    )
    for k in ["case", "source", "rights", "channel", "unit"]:
        s = m[k]
        require(
            type(s) is str and s.isprintable() and s.strip() and len(s) <= 128,
            "内容标识",
        )
    require(
        m["unit"] in ["Pa", "K", "m", "m/s", "1/s", "T", "V", "V/m", "kg/m³", "1"],
        "未识别单位",
    )
    shape = m["shape"]
    require(
        type(shape) is list
        and 2 <= len(shape) <= 3
        and all(type(n) is int and 2 <= n <= 128 for n in shape)
        and m["axes"] == "XYZ"[: len(shape)],
        "坐标系或网格尺寸",
    )
    for k, lo, hi in [("origin_m", -1e6, 1e6), ("spacing_m", 1e-8, 1e6)]:
        require(
            type(m[k]) is list
            and len(m[k]) == len(shape)
            and all(finite(x, lo, hi) for x in m[k]),
            "坐标或间距",
        )
    require(finite(m["t0_s"], -1e6, 1e6) and finite(m["dt_s"], 1e-8, 1e6), "时钟")
    return 4 * math.prod(shape)


def decode(blob):
    require(12 <= len(blob) <= LIMIT, "场文件大小")
    if blob.startswith(b"DFG2D2v1"):
        require(sha256(blob).hexdigest() == DFG_SHA, "未知 DFG 版本或损坏的原始流场")
        m, body = DFG.copy(), blob[8:]
    else:
        require(blob.startswith(MAGIC), "场版本")
        n = struct.unpack_from("<I", blob, 8)[0]
        require(0 < n <= 16384 and 12 + n <= len(blob), "元数据超限或不完整")
        try:
            m = json.loads(blob[12 : 12 + n].decode("utf8"), object_pairs_hook=unique)
            require(type(m) is dict, "元数据对象")
            digest = m.pop("sha256", None)
            body = blob[12 + n :]
            require(
                digest == sha256(canonical(m) + body).hexdigest(), "工况或数据校验失败"
            )
        except RecursionError as exc:
            raise ValueError("元数据嵌套过深") from exc
    stride = validate(m)
    require(len(body) == stride * m["present"].count("1"), "记录长度")
    # The packaged witness ties the declared benchmark to its actual solver output.
    # A user-supplied scalar volume never acquires that identity by naming it.
    if m["encoding"] == "DFG2D2v1":
        reference = read(WAKE)
        require(sha256(reference).hexdigest() == DFG_SHA, "基准版不匹配")
    frames = []
    offset = 0
    maximum = 0.0
    for i, present in enumerate(m["present"]):
        if present == "0":
            frames.append(None)
            continue
        row = body[offset : offset + stride]
        offset += stride
        if m["encoding"] == "DFG2D2v1":
            index, lift = struct.unpack_from("<Hf", row)
            a = 8 + i * stride
            require(
                index == i
                and math.isfinite(lift)
                and 128 not in row[6:]
                and row == reference[a : a + stride],
                "DFG 标号、速度、升力或来源不符",
            )
            maximum = 4 * 127 * 0.025 / 0.04
        else:
            for (value,) in struct.iter_unpack("<f", row):
                require(math.isfinite(value), "非有限体数据")
                maximum = max(maximum, abs(value))
        frames.append(row)
    return Grid(m, frames, maximum or 1)


def nearest(q, origin, step, count):
    if not finite(q, origin, origin + step * (count - 1)):
        return None
    return math.floor((q - origin) / step + 0.5)


def velocity(row, x, y):
    u, v = struct.unpack_from("bb", row, 6 + 2 * (x + 80 * y))
    return u / 40, v / 40


class Grid:
    def __init__(self, m, frames, peak):
        self.m, self.frames, self.peak = m, frames, peak
        self.shape = m["shape"]
        self.wake = m["encoding"] == "DFG2D2v1"
        self.lift = (
            [None if r is None else struct.unpack_from("<f", r, 2)[0] for r in frames]
            if self.wake
            else []
        )
        self.valleys = []
        for i in range(1, len(self.lift) - 1):
            a, b, c = self.lift[i - 1 : i + 2]
            if None not in (a, b, c) and a > b <= c:
                self.valleys.append(i)
        self.periods = [
            (a, b)
            for a, b in pairwise(self.valleys)
            if None not in self.lift[a:b] and 32 <= b - a <= 34
        ]
        if self.wake and None not in frames:
            require(
                len(self.valleys) >= 14 and len(self.periods) == len(self.valleys) - 1,
                "升力周期不合格",
            )
        if self.wake:
            # True global colour limit, independent of time and probe position.
            self.peak = (
                max(
                    abs(self.value(i, (x, y)))
                    for i, f in enumerate(frames)
                    if f
                    for x in range(1, 79)
                    for y in range(1, 19)
                )
                or 1
            )

    def time(self, i):
        return self.m["t0_s"] + i * self.m["dt_s"]

    def xyz(self, p):
        return [
            o + k * d
            for o, k, d in zip(self.m["origin_m"], p, self.m["spacing_m"], strict=True)
        ]

    def probe(self, t, p):
        i = nearest(t, self.m["t0_s"], self.m["dt_s"], len(self.frames))
        require(len(p) == len(self.shape), "探针维度")
        q = [
            nearest(*args)
            for args in zip(p, self.m["origin_m"], self.m["spacing_m"], self.shape)
        ]
        require(i is not None and None not in q, "超出时间或空间采样域")
        return self.sample(i, q)

    def value(self, i, p):
        require(
            0 <= i < len(self.frames)
            and len(p) == len(self.shape)
            and all(type(k) is int and 0 <= k < n for k, n in zip(p, self.shape)),
            "网格越界",
        )
        row = self.frames[i]
        if row is None:
            return None
        x, y = p[:2]
        if self.wake:
            if x in (0, 79) or y in (0, 19):
                return None
            return (
                velocity(row, x + 1, y)[1]
                - velocity(row, x - 1, y)[1]
                - velocity(row, x, y + 1)[0]
                + velocity(row, x, y - 1)[0]
            ) / 0.04
        z = p[2] if len(p) == 3 else 0
        return struct.unpack_from(
            "<f", row, 4 * (x + self.shape[0] * (y + self.shape[1] * z))
        )[0]

    def sample(self, i, q):
        value = self.value(i, q)
        row = {
            "index": i,
            "s": self.time(i),
            "node_m": self.xyz(q),
            "value": value,
            "unit": self.m["unit"],
            "status": "缺帧"
            if self.frames[i] is None
            else "边界无中心差分"
            if value is None
            else "有效",
        }
        if self.wake:
            cycle = next(((a, b) for a, b in self.periods if a <= i < b), None)
            row.update(
                lift=self.lift[i],
                phase_turns=(i - cycle[0]) / (cycle[1] - cycle[0]) if cycle else None,
            )
        return row

    def plane(self, i, p, axes):
        a, b = axes
        point = list(p)
        for y in range(self.shape[b]):
            point[b] = y
            for x in range(self.shape[a]):
                point[a] = x
                yield x, y, self.value(i, point)

    def dye(self, i, height, mode):
        require(
            self.wake and 0 <= i < len(self.frames) and mode in (1, 2, 3), "染料参数"
        )
        start = max(i - 50, 0)
        if self.frames[i] is None or (mode != 1 and None in self.frames[start:i]):
            return []
        trace = []
        for born in range(start, i + 1) if mode == 3 else [start]:
            x, y = 1.0, float(height)
            if mode != 3:
                trace.append((x, y))
            for k in [i] * 90 if mode == 1 else range(born, i):
                if not 0 <= x < 79 or not 0 <= y < 19:
                    break
                a, b = int(x), int(y)
                u, v = x - a, y - b
                corners = [
                    velocity(self.frames[k], a + dx, b + dy)
                    for dy in (0, 1)
                    for dx in (0, 1)
                ]
                weights = [(1 - u) * (1 - v), u * (1 - v), (1 - u) * v, u * v]
                dx, dy = (
                    sum(w * z for w, z in zip(weights, col)) for col in zip(*corners)
                )
                x, y = x + dx * 0.5, y + dy * 0.5
                if not 0 <= x <= 79 or not 0 <= y <= 19:
                    break
                if mode != 3:
                    trace.append((x, y))
            if mode == 3:
                trace.append((x, y) if 0 <= x <= 79 and 0 <= y <= 19 else None)
        return trace


def window(g, check=False):
    import tkinter as tk
    from tkinter import ttk

    root = tk.Tk()
    root.title("预计算场观察台  ·  EXT-28")
    if check:
        root.withdraw()
    m = g.m
    title = (
        "DFG 2D-2  ·  二维切片，仅 Re=100 工况"
        if g.wake
        else f"外部标量场，来源未审  ·  {m['case']}"
    )
    ttk.Label(root, text=title + "    " + m["source"], wraplength=920).pack()
    ttk.Label(
        root,
        text=f"轴 {m['axes']}  ·  原点 {m['origin_m']} m  ·  间距 {m['spacing_m']} m / {m['dt_s']:g} s  ·  最近节点和帧",
    ).pack()
    bar = ttk.Frame(root)
    bar.pack()
    c = tk.Canvas(root, width=940, height=490, bg="#0b1521", highlightthickness=0)
    c.pack()
    text = ttk.Label(root)
    text.pack()
    t = tk.IntVar(value=0)
    mode = tk.IntVar(value=0)
    axis = tk.StringVar(value="XY")
    point = [
        tk.IntVar(value=v) for v in ([12, 9] if g.wake else [n // 2 for n in g.shape])
    ]
    last = len(g.frames) - 1
    selected = None
    anchor = None
    xy = None
    active = False
    timer = None

    def graph(data, top, label, color):
        peak = max((abs(v) for v in data if v is not None), default=0) or 1
        c.create_text(12, top, text=f"{label}  ±{peak:.5g}", anchor="w", fill=color)
        c.create_line(150, top, 910, top, fill="#415470")
        prev = None
        for i, value in enumerate(data):
            x = 150 + 760 * i / max(1, last)
            if i == t.get():
                c.create_line(x, top - 36, x, top + 36, fill="white")
            if value is None:
                c.create_line(x, top - 32, x, top + 32, fill="#773346", dash=(2, 3))
                prev = None
                continue
            y = top - 32 * value / peak
            if prev:
                c.create_line(*prev, x, y, fill=color, width=2)
            else:
                c.create_oval(x - 2, y - 2, x + 2, y + 2, fill=color)
            if data is g.lift and i in g.valleys:
                c.create_oval(x - 3, y - 3, x + 3, y + 3, fill="white")
            prev = (x, y)

    def paint(*_):
        nonlocal xy
        c.delete("all")
        i = t.get()
        p = [v.get() for v in point]
        row = g.sample(i, p)
        a, b = axes = tuple(m["axes"].index(s) for s in axis.get())
        nx, ny = g.shape[a], g.shape[b]
        dx, dy = m["spacing_m"][a], m["spacing_m"][b]
        scale = min(884 / (nx * dx), 246 / (ny * dy))
        sx, sy = scale * dx, scale * dy
        x0, y0 = 470 - sx * nx / 2, 154 + sy * ny / 2
        xy = (a, b, x0, y0, sx, sy)
        c.create_text(
            470,
            14,
            text=f"{axis.get()} 切片  ·  蓝负 / 红正  ±{g.peak:.5g} {m['unit']}  ·  空白为缺测  ·  拖动定位探针",
            fill="white",
        )
        for x, y, z in g.plane(i, p, axes):
            if z is None:
                continue
            v = round(205 * abs(z) / g.peak)
            color = (
                f"#{44 + (v if z > 0 else 0):02x}3542"
                if z > 0
                else f"#2035{50 + v:02x}"
            )
            c.create_rectangle(
                x0 + sx * x,
                y0 - sy * y,
                x0 + sx * (x + 1),
                y0 - sy * (y + 1),
                fill=color,
                outline="",
            )
        if g.frames[i] is None:
            c.create_text(470, 140, text="该帧空缺，停止插值", fill="#ff9080")
        elif g.wake and mode.get():
            for h, col in [(6, "#6af4d0"), (13, "#ffda69")]:
                path = g.dye(i, h, mode.get())
                if not path:
                    c.create_text(
                        470, 142, text="采样窗有缺帧，暂停染料轨迹", fill="white"
                    )
                    break
                prev = None
                for node in path:
                    if node is None:
                        prev = None
                        continue
                    x, y = node
                    here = (x0 + sx * (x + 0.5), y0 - sy * (y + 0.5))
                    if prev:
                        c.create_line(*prev, *here, fill=col, width=2)
                    else:
                        c.create_oval(
                            here[0] - 4, here[1] - 4, here[0] + 4, here[1] + 4, fill=col
                        )
                    prev = here
        x, y = x0 + sx * (p[a] + 0.5), y0 - sy * (p[b] + 0.5)
        c.create_oval(x - 5, y - 5, x + 5, y + 5, outline="white", width=2)
        c.create_text(
            470,
            297,
            text=f"{g.time(0):g} s     ←   拖动时间曲线回看"
            + ("，从一个谷值拖到相邻谷值选取一个周期" if g.wake else "")
            + f"   →     {g.time(last):g} s",
            fill="white",
        )
        if selected:
            u, v = selected
            c.create_rectangle(
                150 + 760 * u / last,
                311,
                150 + 760 * v / last,
                477,
                fill="#28495a",
                outline="",
            )
        if g.wake:
            graph(g.lift, 351, "升力系数 (1)", "#ffda69")
        graph(
            [g.value(j, p) for j in range(last + 1)],
            438,
            m["channel"] + " (" + m["unit"] + ")",
            "#6af4d0",
        )
        coords = ", ".join(f"{v:.9g}" for v in row["node_m"])
        info = f"{row['s']:.9g} s    ({coords}) m    "
        info += (
            row["status"]
            if row["value"] is None
            else f"{m['channel']} {row['value']:.7g} {m['unit']}"
        )
        if g.wake and g.lift[i] is not None:
            info += f"    升力系数 {g.lift[i]:+.6f}"
            if row["phase_turns"] is not None:
                info += f"    谷间相位 {360 * row['phase_turns']:.1f}°"
        if selected:
            duration = (selected[1] - selected[0]) * 0.01
            info += f"    T {duration:.2f} s   f {1 / duration:.3g} Hz"
        text.config(text=info)
        return row

    def stop():
        nonlocal active, timer
        active = False
        if timer:
            root.after_cancel(timer)
            timer = None
        play.config(text="播放")

    def step():
        nonlocal timer
        if not active:
            return
        a, b = selected or (0, last)
        j = t.get() + 1
        if j > b or j < a:
            if not selected:
                stop()
                return
            j = a
        t.set(j)
        paint()
        if g.frames[j] is None:
            stop()
        else:
            timer = root.after(65, step)

    def toggle():
        nonlocal active
        if active:
            stop()
        elif g.frames[t.get()] is not None:
            if t.get() == last:
                t.set(0)
            active = True
            play.config(text="暂停")
            step()

    def reset():
        nonlocal selected
        stop()
        selected = None
        paint()

    def click(x, y, drag=False):
        nonlocal selected, anchor
        stop()
        if not drag:
            selected = anchor = None
        a, b, x0, y0, sx, sy = xy
        if 310 <= y <= 480 and 150 <= x <= 910:
            j = round((x - 150) * last / 760)
            if g.valleys and y <= 390:
                v = min(g.valleys, key=lambda k: abs(k - j))
                if abs(v - j) <= 5:
                    j = v
                    if not drag:
                        anchor = v
                    elif anchor is not None:
                        pair = tuple(sorted((v, anchor)))
                        selected = pair if pair in g.periods else None
            t.set(j)
        else:
            u, v = math.floor((x - x0) / sx), math.floor((y0 - y) / sy)
            if 0 <= u < g.shape[a] and 0 <= v < g.shape[b]:
                point[a].set(u)
                point[b].set(v)
        return paint()

    def change(*_):
        stop()
        paint()

    c.bind("<Button-1>", lambda event: click(event.x, event.y))
    c.bind("<B1-Motion>", lambda event: click(event.x, event.y, True))
    play = ttk.Button(bar, text="播放", command=toggle)
    play.pack(side="left")
    ttk.Button(bar, text="取消截取", command=reset).pack(side="left")
    if g.wake:
        for k, name in enumerate(("涡量", "流线", "随体轨迹", "连续迹线")):
            ttk.Radiobutton(
                bar, text=name, value=k, variable=mode, command=change
            ).pack(side="left")
    elif len(point) == 3:
        for name in ("XY", "XZ", "YZ"):
            ttk.Radiobutton(
                bar, text=name, value=name, variable=axis, command=change
            ).pack(side="left")
    for label, var, end in [
        ("帧", t, last),
        *zip(m["axes"], point, [s - 1 for s in g.shape]),
    ]:
        tk.Scale(
            root,
            from_=0,
            to=end,
            variable=var,
            label=label,
            orient="horizontal",
            length=220,
            command=change,
        ).pack(side="left", padx=4)
    paint()
    if not check:
        root.mainloop()
        return
    try:
        root.update_idletasks()
        if g.periods:
            start, end = g.periods[0]
            click(150 + 760 * start / last, 350)
            snap = click(150 + 760 * end / last, 350, True)
            require(selected == (start, end) and snap["index"] == end, "相邻谷值选区")
            for k in [1, 2, 3]:
                mode.set(k)
                paint()
            toggle()
            require(t.get() == start, "截取区间回放")
            stop()
        if len(point) == 3:
            for name in ("XZ", "YZ", "XY"):
                axis.set(name)
                paint()
                a, b, x, y, sx, sy = xy
                snap = click(x + 0.5 * sx, y - 0.5 * sy)
                require(
                    all(snap["node_m"][d] == m["origin_m"][d] for d in [a, b]),
                    "切面探针定位",
                )
        if None in g.frames:
            t.set(g.frames.index(None))
            require(paint()["status"] == "缺帧", "缺帧提示")
        return True
    finally:
        root.destroy()


def checks(g, blob, ui):
    report = {
        "sha256": sha256(blob).hexdigest(),
        "metadata": g.m,
        "empty": [i for i, f in enumerate(g.frames) if f is None],
        "peak": g.peak,
        "window": window(g, True) if ui else None,
    }
    if not g.wake:
        report["status"] = "external scalar, provenance and science unverified"
        return report
    report.update(
        valleys=[g.sample(i, [12, 9]) for i in g.valleys],
        periods_s=[0.01 * (j - i) for i, j in g.periods],
    )
    if report["empty"]:
        report["status"] = "incomplete DFG, gaps excluded"
        return report
    report["status"] = "FLU-08 imported reference, full 25..30 s"
    phase_delta = max(
        abs(g.value(b, [12, 9]) - g.value(a, [12, 9])) for a, b in g.periods
    )
    require(phase_delta <= 10, "同相涡量偏差超限")
    report["max_same_phase_delta_per_s"] = phase_delta
    report["source"] = {
        "tool": sha256(read(Path(__file__))).hexdigest(),
        "generator": sha256(read(LAB / "rebuild.rs")).hexdigest(),
        "data": DFG_SHA,
        "rebuild": "rustc -O --edition 2024 model/src/lab/flu/rebuild.rs -o dist/field/flow.exe && dist/field/flow.exe dist/field/rebuilt.bin",
        "limits": "Existing sampled 2D field only. No solver rerun, mesh convergence, hardware or human test.",
    }
    ah = Path("dist/paths/runs/FLU-08.json")
    if ah.is_file():
        recipe = json.loads(read(ah, 1 << 20))
        require(
            recipe["model"] == "FLU-08@1"
            and recipe["source"] == "Headless"
            and recipe["clock"] == [5.0, 1200, "s"]
            and recipe["samples"],
            "主机档案版本",
        )
        rows = []
        for s in recipe["samples"]:
            probe = g.probe(25 + s["tick"] * 5 / 1200, recipe["params"][:2])
            require(
                [(k, u) for k, v, u in s["readings"]]
                == [
                    ("升力系数", "1"),
                    ("涡量", "1/s"),
                    ("模拟时刻", "s"),
                    ("网格横轴", "m"),
                    ("网格纵轴", "m"),
                ],
                "仪器通道或单位",
            )
            err = max(
                abs(v - e)
                for (_, v, _), e in zip(
                    s["readings"],
                    [probe["lift"], probe["value"], probe["s"], *probe["node_m"]],
                    strict=True,
                )
            )
            require(err < 1e-9, "归档与网格读数不符")
            rows.append({"tick": s["tick"], "max_abs_error": err, "probe": probe})
        report["host"] = {"run_id": recipe["run_id"], "samples": rows}
    i = g.valleys[len(g.valleys) // 2]
    report["dye_grid_nodes"] = {}
    for mode in [1, 2, 3]:
        for h in [6, 13]:
            trace = g.dye(i, h, mode)
            require(
                len(trace) > 1 and trace[-1] and trace[0] != trace[-1], "染料路径缺失"
            )
            report["dye_grid_nodes"][f"mode{mode}_y{h}"] = {
                "frame": i,
                "count": len(trace),
                "first": trace[0],
                "last": trace[-1],
            }
    body = b"".join(g.frames)
    bundle = encode(DFG, body)
    (OUT / "FLU-08.pfield").write_bytes(bundle)
    external = decode(read(OUT / "FLU-08.pfield"))
    require(
        g.frames == external.frames and g.periods == external.periods,
        "导入后流场或相位有变",
    )
    # One hole inside a cycle must break both the measured phase and all
    # streaklines with injection histories that cross the hole.
    a, b = g.periods[1]
    hole = a + 2
    mask = "1" * hole + "0" + "1" * (500 - hole)
    gap = decode(
        encode(dict(DFG, present=mask), body[: hole * 3206] + body[(hole + 1) * 3206 :])
    )
    require(
        gap.probe(gap.time(hole), [0.5, 0.2])["status"] == "缺帧"
        and gap.lift[hole] is None
        and not gap.dye(b, 6, 3)
        and not gap.dye(b, 13, 2)
        and gap.dye(b, 6, 1)
        and (a, b) not in gap.periods
        and gap.sample(hole + 1, [12, 9])["phase_turns"] is None,
        "缺帧误用",
    )
    require(
        g.value(0, [0, 17]) is None and g.value(0, [12, 19]) is None, "边界越域差分"
    )
    # A known, synthetic 2 x 3 x 4 cube checks scalar indexing, never DFG physics.
    meta = {
        "case": "合成坐标校准",
        "source": "tools/field.py",
        "rights": "项目内校准",
        "encoding": "f32le",
        "channel": "索引",
        "unit": "1",
        "shape": [2, 3, 4],
        "origin_m": [0, 0, 0],
        "spacing_m": [1, 2, 3],
        "axes": "XYZ",
        "sampling": "nearest-half-up",
        "t0_s": 0,
        "dt_s": 1,
        "present": "101",
    }
    values = struct.pack("<48f", *range(48))
    cube = encode(meta, values)
    (OUT / "calibration.pfield").write_bytes(cube)
    scalar = decode(read(OUT / "calibration.pfield"))
    require(
        scalar.probe(1, [0, 0, 0])["status"] == "缺帧"
        and scalar.probe(2, [0.5, 4, 9])["value"] == 47,
        "单位或缺帧校验",
    )
    for axes in [(0, 1), (0, 2), (1, 2)]:
        for x, y, value in scalar.plane(2, [0, 0, 0], axes):
            require(
                value == 24 + x * [1, 2, 6][axes[0]] + y * [1, 2, 6][axes[1]],
                "外部体切片寻址",
            )
    if ui:
        window(scalar, True)
        window(gap, True)
    bad = [
        ("工况", encode(dict(DFG, case="Re=101"), body)),
        ("伪造网格", encode(DFG, body[:-1] + bytes([body[-1] ^ 1]))),
        ("截断", cube[:-1]),
        ("网格大小", encode(dict(meta, shape=[128, 128, 128]), values)),
        ("过大维数", encode(dict(meta, shape=[2, 3, 4, 1]), values)),
        ("负步长", encode(dict(meta, dt_s=-1), values)),
        ("缺少来源", encode(dict(meta, source=""), values)),
        ("外部路径", encode(dict(meta, href="x"), values)),
        ("非有限场", encode(meta, struct.pack("<f", math.inf) + values[4:])),
        ("插值", encode(dict(meta, sampling="extend"), values)),
        ("掩码", encode(dict(meta, present="111"), values)),
        ("头长度", MAGIC + struct.pack("<I", 65536)),
        ("重复键", MAGIC + struct.pack("<I", 13) + b'{"x":1,"x":2}'),
    ]
    tests = {name: lambda blob=blob: decode(blob) for name, blob in bad}
    tests.update(
        {
            "时间早": lambda: g.probe(24.999, [0.5, 0.2]),
            "时间晚": lambda: g.probe(30.001, [0.5, 0.2]),
            "域外": lambda: g.probe(26, [0.25, 0.2]),
            "异常坐标": lambda: g.probe(26, [math.nan, 0.2]),
        }
    )
    for name, attempt in tests.items():
        try:
            attempt()
        except ValueError:
            continue
        raise ValueError(f"反例误通过 {name}")
    report["negative_tests"] = list(tests)
    report["missing_frame_test"] = {
        "index": hole,
        "rejected_cycle": [a, b],
        "dye_gap": True,
    }
    report["synthetic_scalar_calibration"] = "2x3x4 XY/XZ/YZ, frames 0 and 2, gap 1"
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", nargs="?", type=Path, default=WAKE)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--check-window", action="store_true")
    parser.add_argument(
        "--probe", nargs="+", type=float, help="t x y [z] in seconds and metres"
    )
    args = parser.parse_args()
    try:
        blob = read(args.package)
        grid = decode(blob)
        if args.probe:
            t, *p = args.probe
            print(json.dumps(grid.probe(t, p), ensure_ascii=False, allow_nan=False))
        if args.check or args.check_window:
            OUT.mkdir(exist_ok=True, parents=True)
            report = checks(grid, blob, args.check_window)
            path = OUT / ("report.json" if args.package == WAKE else "import.json")
            path.write_text(
                json.dumps(report, ensure_ascii=False, allow_nan=False, indent=2),
                "utf8",
            )
            print(f"{report['status']} -> {path}")
        elif not args.probe:
            window(grid)
    except (ValueError, OSError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
