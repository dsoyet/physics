# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow==13.0.0"]
# ///
"""EXT-27 CPU preview with metrical GLBs and the existing pendulum recording.

Run after task assets -- build and task science.
task theme-lab
task theme-lab -- --check --window
task theme-lab -- --pane dist/assets/candidate.glb [--back]

No device surface, screenshots or GPU readback. The frame is drawn from
meters, camera-independent recorded gate times and validated prop vertices.
"""

import argparse
import hashlib
import json
import math
import shutil
import tempfile
import time
from io import BytesIO
from pathlib import Path
from struct import iter_unpack

from asset_checks import read_glb
from assets import FAILURES, OUTPUT, probe
from PIL import Image, ImageDraw

HIGH, BASE, LOW = "精细", "普通", "省电"
NIGHT, SAND = "深海", "暖砂"
THEMES = {
    NIGHT: ("#071829", "#173148", "#def4ff", "#54edcf", "#ffca6a"),
    SAND: ("#28211f", "#493b34", "#fff2d9", "#96f5dd", "#ffbe76"),
}
NAMES = {
    "pane": "导入件",
    "pendulum": "摆球",
    "ruler": "米尺",
    "coil": "线圈",
    "lattice": "晶格",
}
OUT = Path("dist/fork-theme")
LEN = 420
PIVOT = (310, 71)


def ensure(valid, reason):
    if not valid:
        raise ValueError(reason)


def timed(start):
    return round((time.perf_counter() - start) * 1000, 3)


def take(name, path, status, level):
    """Static generated triangle subset, checked by assets.probe first."""
    doc, get = read_glb(path)
    ensure(
        hashlib.sha256(path.read_bytes()).hexdigest() == status["sha256"], "输入已改变"
    )
    extras = doc["extras"]
    ensure(extras["unit"] == "m" and extras["up"] == "+Y", "轴或单位错误")
    mesh = doc["meshes"][0]["primitives"]
    ensure(
        len(mesh) == 1 and mesh[0].get("mode", 4) == 4 and "indices" not in mesh[0],
        "需要程序生成的三角形",
    )
    attr = mesh[0]["attributes"]

    def unpack(k):
        a = doc["accessors"][attr[k]]
        ensure(a["componentType"] == 5126 and a["type"] == "VEC3", "非法顶点")
        return list(iter_unpack("<fff", get(a["bufferView"])))

    positions = unpack("POSITION")
    n = len(positions)
    ensure(n % 3 == 0 and 0 < n <= 120000, "顶点预算不足")
    with Image.open(BytesIO(get(doc["images"][0]["bufferView"]))) as image:
        tex = image.convert("RGB")
    status["triangles"] = n // 3
    status["texels"] = tex.size
    anchors = extras["anchors"]
    if name == "ruler":
        ensure(
            tex.size == (1000, 64)
            and anchors["pivot"] == [0, 0, 0]
            and anchors["end"] == [1, 0, 0]
            and n == 6
            and positions[1][0] - positions[0][0] == 1,
            "未校准",
        )
        for j in range(100):
            bars = sum(tex.getpixel((10 * j, i)) == (12, 31, 57) for i in range(64))
            ensure(bars == (24 if j % 10 else 48), "缺失刻线")
        return tex.transpose(Image.Transpose.ROTATE_270).resize(
            (42, LEN), Image.Resampling.LANCZOS
        )
    if name == "pendulum":
        ensure(
            anchors["cord"] == [0, 0.04, 0]
            and all(abs(math.hypot(*p) - 0.04) < 1e-7 for p in positions),
            "摆球尺寸错误",
        )
    # Orthographic projection with a fixed oblique camera for the
    # illustrative props. Data-bearing ruler and pendulum use the same scale.
    scale = LEN if name == "pendulum" else 1010
    radius = math.ceil(0.042 * scale) if name == "pendulum" else 69
    yaw = 0 if name == "pendulum" else 0.52
    co, si = math.cos(yaw), math.sin(yaw)

    def xyz(p):
        x, y, z = p
        return (radius + scale * (co * x + si * z), radius - scale * y, co * z - si * x)

    surface = Image.new("RGBA", (radius * 2 + 1, radius * 2 + 1))
    paint = ImageDraw.Draw(surface)
    vertices = [xyz(p) for p in positions]
    order = sorted(range(0, n, 3), key=lambda j: sum(w[2] for w in vertices[j : j + 3]))
    # Non-scale materials in this generated batch have a single albedo.
    albedo = tex.getpixel((0, 0)) if level != LOW else (121, 186, 194)
    for j in order:
        tri = vertices[j : j + 3]
        value = 0.87 + max(-0.28, min(0.28, sum(v[2] for v in tri) * 2))
        paint.polygon(
            [(a, b) for a, b, _ in tri],
            fill=tuple(min(255, int(value * c)) for c in albedo),
        )
    return surface


def load(root, name, level, budget):
    start = time.perf_counter()
    far = level == LOW or (level == BASE and name in ("coil", "lattice"))
    folder = root / "far" if far else root
    required = "scale" if name == "ruler" else None
    result = probe(folder, name, budget, required=required)
    if result["state"] != "loaded" and far:
        result = probe(root, name, budget, required=required)
    texture = None
    if result["state"] == "loaded":
        path = (root / "far" if result["level"] == "far" else root) / (name + ".glb")
        try:
            texture = take(name, path, result, level)
        except FAILURES:
            result = {
                "state": "blocked" if required else "neutral",
                "id": name,
                "required": required,
            }
    result["prepareMs"] = timed(start)
    # Paths in exceptions remain local and never enter reports.
    result.pop("warnings", None)
    return result, texture


PANE = 129
PANE_CENTRE = (670, 245)
DEPTH_EPS = 1e-7  # metres, near float32 resolution around one metre


def linear(code):
    v = code / 255
    return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4


def srgb(v):
    return round(
        255 * (12.92 * v if v <= 0.0031308 else 1.055 * v ** (1 / 2.4) - 0.055)
    )


def edge(a, b, p):
    return (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])


def covered(a, b, w):
    # Half-open edges avoid compositing a shared diagonal twice.
    if abs(w) > 1e-9:
        return w > 0
    return (a[1], a[0]) < (b[1], b[0])


def pane_surface(doc, get, back):
    """CPU orthographic base-colour preview, never a source of scale or measurements."""

    def attrib(index):
        a = doc["accessors"][index]
        fmt = {5121: "B", 5123: "H", 5125: "I", 5126: "f"}[a["componentType"]]
        width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}[a["type"]]
        return list(iter_unpack("<" + fmt * width, get(a["bufferView"])))

    primitives = doc["meshes"][0]["primitives"]
    positions = {p["attributes"]["POSITION"] for p in primitives}
    bounds = []
    for i in positions:
        a = doc["accessors"][i]
        bounds.extend((a["min"], a["max"]))
    xmin, ymin, _ = map(min, zip(*bounds))
    xmax, ymax, _ = map(max, zip(*bounds))
    scale = (PANE - 4) / max(xmax - xmin, ymax - ymin, 1e-9)
    mid = (PANE - 1) / 2
    sign = -1 if back else 1

    def project(q):
        x, y, z = q
        return (
            mid + sign * scale * (x - (xmin + xmax) / 2),
            mid + scale * (y - (ymin + ymax) / 2),
            sign * z,
        )

    opaque = {}
    transparent = {}
    maps = {}
    triangles = 0
    work = 0
    for slot, p in enumerate(primitives):
        material = doc["materials"][p["material"]]
        mode = material.get("alphaMode", "OPAQUE")
        pbr = material["pbrMetallicRoughness"]
        factor = pbr.get("baseColorFactor", [1] * 4)
        tex = None
        if "baseColorTexture" in pbr:
            ix = doc["textures"][pbr["baseColorTexture"]["index"]]["source"]
            if ix not in maps:
                with Image.open(BytesIO(get(doc["images"][ix]["bufferView"]))) as img:
                    maps[ix] = img.convert("RGBA")
            tex = maps[ix]
        points = [project(q) for q in attrib(p["attributes"]["POSITION"])]
        uv = attrib(p["attributes"]["TEXCOORD_0"])
        indices = (
            [v[0] for v in attrib(p["indices"])]
            if "indices" in p
            else range(len(points))
        )
        triangles += len(indices) // 3
        ensure(triangles <= 40000, "装饰面数超限")
        for j in range(0, len(indices), 3):
            ids = list(indices[j : j + 3])
            tri = [points[k] for k in ids]
            area = edge(*tri)
            if abs(area) < 1e-9 or (area < 0 and not material.get("doubleSided")):
                continue
            if area < 0:
                area = -area
                tri.reverse()
                ids.reverse()
            xs, ys, _ = zip(*tri)
            x1, x2 = max(0, math.ceil(min(xs))), min(PANE - 1, math.floor(max(xs)))
            y1, y2 = max(0, math.ceil(min(ys))), min(PANE - 1, math.floor(max(ys)))
            work += max(0, x2 - x1 + 1) * max(0, y2 - y1 + 1)
            ensure(work <= 1_000_000, "装饰覆盖超限")
            edges = [(tri[1], tri[2]), (tri[2], tri[0]), (tri[0], tri[1])]
            for x in range(x1, x2 + 1):
                for y in range(y1, y2 + 1):
                    xy = (x, y)
                    ws = [edge(a, b, xy) for a, b in edges]
                    if not all(covered(a, b, w) for (a, b), w in zip(edges, ws)):
                        continue
                    depth = sum(w * q[2] for w, q in zip(ws, tri)) / area
                    rgba = (255, 255, 255, 255)
                    if tex:
                        u, v = (
                            sum(w * uv[k][axis] for k, w in zip(ids, ws)) / area
                            for axis in (0, 1)
                        )
                        rgba = tex.getpixel(
                            (int((u % 1) * tex.width), int((v % 1) * tex.height))
                        )
                    alpha = factor[3] * rgba[3] / 255
                    colour = tuple(
                        linear(channel) * f for channel, f in zip(rgba[:3], factor[:3])
                    )
                    if mode == "BLEND" and alpha > 0:
                        stack = transparent.setdefault(xy, [])
                        ensure(len(stack) < 12, "透明层数超限")
                        stack.append((depth, slot, colour, alpha))
                    elif (
                        mode == "OPAQUE"
                        or (
                            mode == "MASK" and alpha >= material.get("alphaCutoff", 0.5)
                        )
                    ) and (xy not in opaque or depth > opaque[xy][0]):
                        opaque[xy] = (depth, colour)

    # Use the nearest opaque fragment as a depth limit. Crossed material
    # slots or coplanar transparent fragments are ambiguous at this precision.
    # Fall back to opaque-only for the entire optional prop, never paint a
    # misleading subset over the apparatus.
    order = set()
    ambiguous = False
    for xy, stack in transparent.items():
        stack.sort(key=lambda v: v[0])
        z = opaque[xy][0] if xy in opaque else -math.inf
        for j, (d, slot, _, _) in enumerate(stack):
            if abs(d - z) <= DEPTH_EPS:
                ambiguous = True
            if d <= z:
                continue
            for prior, other, _, _ in stack[:j]:
                if prior <= z:
                    continue
                if abs(d - prior) <= DEPTH_EPS or (slot, other) in order:
                    ambiguous = True
                if slot != other:
                    order.add((other, slot))
    output = Image.new("RGBA", (PANE, PANE))
    for xy in opaque.keys() | transparent.keys():
        z, rgb = opaque.get(xy, (-math.inf, (0.0, 0.0, 0.0)))
        alpha = float(xy in opaque)
        if not ambiguous:
            for d, _, src, a in transparent.get(xy, ()):
                if d > z:
                    rgb = tuple(a * s + (1 - a) * v for s, v in zip(src, rgb))
                    alpha = a + (1 - a) * alpha
        if alpha:
            output.putpixel(
                (xy[0], PANE - 1 - xy[1]),
                tuple(srgb(min(1, max(0, c / alpha))) for c in rgb)
                + (round(alpha * 255),),
            )
    return output, {
        "triangles": triangles,
        "blendHidden": ambiguous,
        "back": back,
        "order": [list(pair) for pair in sorted(order)] if not ambiguous else [],
    }


def load_pane(path, back, budget):
    start = time.perf_counter()
    try:
        ensure(path.suffix == ".glb", "请先导入 GLB")
        stat = probe(path.parent, path.stem, budget)
        ensure(stat["state"] == "loaded", "素材不可用")
        ensure(
            hashlib.sha256(path.read_bytes()).hexdigest() == stat["sha256"], "校验不符"
        )
        doc, get = read_glb(path)
        tex, meta = pane_surface(doc, get, back)
        stat.update(meta, prepareMs=timed(start))
        stat.pop("warnings", None)
        return stat, tex
    except FAILURES:
        return {"state": "neutral", "prepareMs": timed(start)}, None


def archive(path):
    raw = path.read_bytes()
    ensure(len(raw) <= 2000000, "记录过大")
    data = json.loads(raw)
    s = data["samples"]
    rows = s["rows"]
    ensure(
        data["schema"] == 1
        and data["experiment"] == "MEC-01"
        and data["model"] == "pendulum-nonlinear@1"
        and s["origin"] == "simulated"
        and s["quality"] == "valid"
        and s["unit"] == "s"
        and s["channel"] == "gate"
        and data["dt_seconds"] == [1, 240],
        "单摆记录不兼容",
    )
    ensure(
        0.25 <= data["initial"]["length_m"] <= 1
        and abs(data["initial"]["angle_rad"]) <= math.pi / 3,
        "参数越界",
    )
    for i, row in enumerate(rows):
        ensure(
            row["run_id"] == data["run_id"]
            and row["sample_id"] == i + 1
            and row["tick"] - 1 <= 240 * row["time_s"] <= row["tick"]
            and (not i or rows[i - 1]["time_s"] < row["time_s"]),
            "过门事件错误",
        )
    return data, hashlib.sha256(raw).hexdigest()


class Bench:
    def __init__(self, root, recording, budget, pane=None, back=False):
        self.pane = pane
        self.back = back
        self.base = root
        self.run, self.sha = recording
        self.budget = budget
        self.theme = NIGHT
        self.decor = True
        self.level = BASE
        self.pick = 0
        self.probe_m = 0.5

    def setup(self):
        start = time.perf_counter()
        self.textures = {}
        self.stats = {}
        left = self.budget
        for name in ("ruler", "pendulum", "lattice", "coil"):
            if (self.pane or not self.decor) and name in ("lattice", "coil"):
                continue
            item, image = load(self.base, name, self.level, left)
            self.stats[name] = item
            if image is not None:
                self.textures[name] = image
                left -= item["estimatedGpuBytes"]
        if self.pane and self.decor:
            item, image = load_pane(self.pane, self.back, left)
            self.stats["pane"] = item
            if image is not None:
                self.textures["pane"] = image
                left -= item["estimatedGpuBytes"]
        self.ms = timed(start)
        ensure(left >= 0, "超出预算")

    def read(self):
        p = self.run["initial"]
        event = self.run["samples"]["rows"][self.pick - 1] if self.pick else None
        # No replacement scale or guessed readout if calibration is absent.
        valid = "ruler" in self.textures
        return {
            "run": self.run["run_id"],
            "sample": self.pick,
            "time_s": event["time_s"] if event else 0,
            "negative": event["negative"] if event else None,
            "probe_m": self.probe_m if valid else None,
            "scale_enabled": valid,
            "theta": 0 if event else p["angle_rad"],
            "length_m": p["length_m"],
        }

    def position(self, y):
        if "ruler" not in self.textures:
            return
        self.probe_m = max(0, min(1, round((y - PIVOT[1]) / LEN, 2)))

    def report(self):
        loaded = [x for x in self.stats.values() if x["state"] == "loaded"]
        return {
            "theme": self.theme,
            "level": self.level,
            "decor": self.decor,
            "prepareMs": self.ms,
            "budget": self.budget,
            "assets": self.stats,
            "estimatedGpuBytes": sum(x["estimatedGpuBytes"] for x in loaded),
            "primitiveDraws": sum(x["drawCalls"] for x in loaded),
            "triangles": sum(x["triangles"] for x in loaded),
            "reading": self.read(),
            "archiveSHA": self.sha,
        }


class Window:
    def __init__(self, root, bench):
        import tkinter as tk

        self.b = bench
        root.title("Physics　装置与仪表 · 桌面复查")
        self.c = tk.Canvas(root, width=880, height=573, highlightthickness=0)
        self.c.pack()
        self.c.bind("<Button-1>", self.point)
        self.c.bind("<B1-Motion>", self.point)
        bar = tk.Frame(root)
        bar.pack(pady=5)
        self.buttons = {}
        for name, cmd in [
            ("主题", self.theme),
            ("装饰", self.decoration),
            ("画质", self.detail),
            ("前一过门", lambda: self.step(-1)),
            ("后一过门", lambda: self.step(1)),
            ("回到初态", self.reset),
        ]:
            self.buttons[name] = tk.Button(bar, text=name, command=cmd, padx=12, pady=4)
            self.buttons[name].pack(side="left", padx=4)
        self.draw()

    def point(self, e):
        if e.x < 190:
            self.b.position(e.y)
            self.draw()

    def step(self, n):
        self.b.pick = (self.b.pick + n) % (1 + len(self.b.run["samples"]["rows"]))
        self.draw()

    def reset(self):
        self.b.pick = 0
        self.draw()

    def theme(self):
        self.b.theme = NIGHT if self.b.theme == SAND else SAND
        self.draw()

    def decoration(self):
        self.b.decor = not self.b.decor
        self.b.setup()
        self.draw()

    def detail(self):
        b = self.b
        b.level = {BASE: HIGH, HIGH: LOW, LOW: BASE}[b.level]
        b.setup()
        self.draw()

    def draw(self):
        from PIL import ImageTk

        b, c = self.b, self.c
        bg, card, ink, mint, amber = THEMES[b.theme]
        data = b.read()
        r = b.report()
        t0 = time.perf_counter()
        self.images = []
        c.delete("all")
        c.configure(bg=bg)

        def text(x, y, title, color=ink, sz=11, anchor="w"):
            c.create_text(
                x,
                y,
                text=title,
                font=("Microsoft YaHei UI", sz),
                fill=color,
                anchor=anchor,
            )

        def icon(name, x, y):
            photo = ImageTk.PhotoImage(b.textures[name])
            self.images.append(photo)
            c.create_image(x, y, image=photo)

        c.create_rectangle(480, 14, 865, 552, fill=card, outline="")
        text(21, 28, f"MEC-01   /   单摆     {b.theme}  ·  {b.level}", mint, 15)
        px, py = PIVOT
        if data["scale_enabled"]:
            icon("ruler", 83, py + LEN / 2)
            for i in range(0, 101, 50 if b.level == LOW else 10):
                text(53, py + i * LEN / 100, f"{i / 100:.1f}", ink, 9, "e")
            y = py + data["probe_m"] * LEN
            c.create_line(105, y, 455, y, dash=(4, 5), fill=mint)
            c.create_polygon(105, y, 117, y - 6, 117, y + 6, fill=mint)
            text(127, y - 9, f"{data['probe_m']:.2f} m", mint, 10)
            text(21, 532, "拖动量尺上的探针    ·    刻度 0.01 m", mint)
        else:
            text(21, 532, "米尺缺失或损坏，长度探针已禁用。", amber)
        d = LEN * data["length_m"]
        x, y = px + d * math.sin(data["theta"]), py + d * math.cos(data["theta"])
        if x > 446 or x < 172:
            px += min(0, 446 - x) + max(0, 172 - x)
            x = px + d * math.sin(data["theta"])
        c.create_line(px, py, x, y, fill=ink, width=2)
        c.create_oval(px - 4, py - 4, px + 4, py + 4, fill=mint)
        if "pendulum" in b.textures:
            icon("pendulum", x, y)
        else:
            c.create_oval(x - 16, y - 16, x + 16, y + 16, outline=mint, width=2)
            text(x, y + 33, "球心示意", amber, 9, "center")
        if b.level != LOW:
            text(px, py - 16, "悬点", ink, 9, "center")
        text(505, 43, "模拟记录    /    只读", mint, 13)
        line = (
            "初始条件"
            if not b.pick
            else f"过门 #{b.pick}    " + ("负向" if data["negative"] else "正向")
        )
        text(505, 84, line + "    " + f"{data['time_s']:.6f} s", ink, 13)
        text(
            505,
            123,
            f"设定摆长 {data['length_m']:.2f} m   摆角 {math.degrees(data['theta']):.2f}°",
        )
        if data["scale_enabled"]:
            text(505, 158, f"长度探针    {data['probe_m']:.2f} m", mint, 13)
        else:
            text(505, 158, "长度探针    禁用", amber, 13)
        if b.decor and b.pane:
            stat = b.stats["pane"]
            label = "导入件未加载，保留仪器"
            if "pane" in b.textures:
                icon("pane", *PANE_CENTRE)
                side = "背面" if b.back else "正面"
                label = (
                    "透明层相交或同深，已隐藏"
                    if stat["blendHidden"]
                    else f"导入件 · {side} · 颜色与透明度示意"
                )
            text(670, 324, label, amber, 10, "center")
        elif b.decor:
            for j, name in enumerate(("coil", "lattice")):
                cx = 583 + 175 * j
                if name in b.textures:
                    icon(name, cx, 246)
                    caption = NAMES[name] + "  ·  示意放大"
                else:
                    caption = NAMES[name] + "  ·  未加载"
                text(cx, 316, caption, amber, 10, "center")
        else:
            text(505, 230, "装饰关闭    ·    测量保持独立", ink)
        text(505, 360, f"主机装配 {b.ms:.1f} ms    图元批次 {r['primitiveDraws']}")
        text(
            505,
            395,
            f"约 {r['estimatedGpuBytes'] / 2**20:.2f} MiB / {b.budget / 2**20:.2f} MiB   ·   {r['triangles']} 三角形",
        )
        if b.level == HIGH:
            for j, (name, stat) in enumerate(b.stats.items()):
                level = {"near": "近", "far": "远"}.get(stat.get("level"), "缺")
                text(
                    505,
                    429 + j * 22,
                    f"{NAMES[name]}   {level}    {stat.get('triangles', 0)} 面    {stat['prepareMs']:.1f} ms",
                    ink,
                    9,
                )
        else:
            text(505, 456, "估算含网格与贴图，未测头显显存。", ink, 10)
        text(505, 530, "桌面绘制，不含 XR 提交。", amber, 10)
        self.last = {"tkItems": len(c.find_all()), "tkBuildMs": timed(t0)}


def verify(base, recording, path, window):
    result = {}
    main = Bench(base, recording, 8 << 20)
    main.setup()
    main.pick = 1
    main.position(PIVOT[1] + LEN * 0.75)
    baseline = main.read()
    ensure(baseline["probe_m"] == 0.75 and baseline["negative"], "探针校准错误")
    ui = None
    if window:
        import tkinter as tk

        root = tk.Tk()
        root.withdraw()
        ui = Window(root, main)

    def capture(name, b):
        if ui:
            ui.b = b
            ui.draw()
            ensure(ui.last["tkItems"] > 10, "画布不完整")
        result[name] = b.report()
        if ui:
            result[name].update(ui.last)

    for level in (BASE, HIGH, LOW):
        if level != BASE:
            if ui:
                ui.buttons["画质"].invoke()
            else:
                main.level = level
                main.setup()
        require_levels = {"ruler", "pendulum", "coil", "lattice"}
        ensure(set(main.textures) == require_levels and main.level == level, "素材未齐")
        capture(level, main)
        ensure(baseline == main.read(), "画质影响读数")
    ensure(
        result[LOW]["triangles"]
        < result[BASE]["triangles"]
        < result[HIGH]["triangles"],
        "细分未生效",
    )
    ensure(
        result[LOW]["estimatedGpuBytes"]
        < result[BASE]["estimatedGpuBytes"]
        < result[HIGH]["estimatedGpuBytes"],
        "资源档位",
    )
    ensure(result[LOW]["assets"]["ruler"]["texels"] == (1000, 64), "刻度降采样")
    if ui:
        ui.buttons["主题"].invoke()
        ui.buttons["装饰"].invoke()
    else:
        main.theme = SAND
        main.decor = False
        main.setup()
    ensure(
        main.theme == SAND and not main.decor and baseline == main.read(),
        "主题影响仪器",
    )
    capture("decorOff", main)
    with tempfile.TemporaryDirectory() as temp:
        # Two subsets with files deliberately omitted. Never change the real pack.
        for name, omit in [("noCoil", "coil"), ("noScale", "ruler")]:
            tmp = Path(temp) / name
            tmp.mkdir()
            for asset in NAMES:
                if asset != omit:
                    for suffix in ("json", "glb"):
                        src = base / f"{asset}.{suffix}"
                        shutil.copyfile(src, tmp / src.name)
            test = Bench(tmp, recording, 8 << 20)
            test.level = HIGH
            test.theme = SAND
            test.pick = 1
            test.setup()
            test.position(PIVOT[1] + LEN * 0.75)
            if omit == "ruler":
                ensure(
                    test.read()["probe_m"] is None
                    and test.stats["ruler"]["state"] == "blocked",
                    "缺必要刻度仍可读",
                )
                ensure(test.read()["time_s"] == baseline["time_s"], "计时停用")
            else:
                ensure(
                    test.read() == baseline and "coil" not in test.textures,
                    "装饰缺失影响读数",
                )
            capture(name, test)
    # Tight budget must retain the scale and downgrade or drop decoration first.
    limited = Bench(base, recording, 1 << 20)
    limited.level = HIGH
    limited.pick = 1
    limited.setup()
    limited.position(PIVOT[1] + LEN * 0.75)
    ensure(
        limited.read() == baseline
        and limited.stats["lattice"]["level"] == "far"
        and "coil" not in limited.textures,
        "超额降级",
    )
    capture("oneMiB", limited)
    if ui:
        ui.buttons["后一过门"].invoke()
        ensure(limited.pick == 2 and not limited.read()["negative"], "不能继续")
        root.destroy()
    ensure(hashlib.sha256(path.read_bytes()).hexdigest() == main.sha, "原档变化")
    OUT.mkdir(exist_ok=True, parents=True)
    payload = {
        "scope": "主机 CPU 绘图，图元批次与显存按通过校验的 GLB 清单估算，Tk 图元计数独立。未测头显。",
        "window": window,
        "cases": result,
    }
    (OUT / "report.json").write_text(
        json.dumps(payload, indent=2, ensure_ascii=False) + "\n", "utf8"
    )
    for name, r in result.items():
        print(
            name,
            r["prepareMs"],
            r["primitiveDraws"],
            r["estimatedGpuBytes"],
            r["reading"]["probe_m"],
        )


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--pane", type=Path, help="已导入并带清单的 GLB 示意件")
    cli.add_argument("--back", action="store_true", help="从背面查看导入件")
    cli.add_argument("--check", action="store_true")
    cli.add_argument("--window", action="store_true")
    cli.add_argument("--run", type=Path, default=Path("dist/science/run-3.json"))
    cli.add_argument("--budget-kib", type=int, default=8192)
    args = cli.parse_args()
    ensure(not args.back or args.pane, "--back 需要 --pane")
    ensure(not args.check or not args.pane, "透明预览增量检查请用 test_blend.py")
    record = archive(args.run)
    if args.check:
        verify(OUTPUT, record, args.run, args.window)
    else:
        import tkinter as tk

        ensure(args.budget_kib > 0, "无效资源预算")
        b = Bench(OUTPUT, record, args.budget_kib * 1024, args.pane, args.back)
        b.setup()
        root = tk.Tk()
        Window(root, b)
        root.mainloop()


if __name__ == "__main__":
    main()
