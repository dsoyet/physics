"""Read-only local classroom instruments for HEP-05 and AST-03/05.

task catalog-data -- check --window
task catalog-data -- HEP-05 local.json --beta 0.6 --pt 5
task catalog-data -- AST-05 local.json
task catalog-data -- AST-03 --headless

JSON follows task dataset. CSV needs --source, --version and either the
headers id, parallax_mas, parallax_error_mas, temperature_K, temperature_error_K,
luminosity_W, luminosity_error_W (missing pairs allowed), or the dimuon
headers Event,Q1,E1,px1,py1,pz1,Q2,E2,px2,py2,pz2 and --units GeV --selection
TEXT. Only use data you may access. The source label is a declaration, not
authentication. No requests or file writes containing imported observations.
"""

import argparse
import csv
import io
import json
import math
import random
import subprocess
import tempfile
from pathlib import Path

from observer import require

OUT = Path("dist/fork-data")
SIGMA = 5.670374419e-8
MU = 0.1056583755
STAR_COLUMNS = {"parallax": "mas", "temperature": "K", "luminosity": "W"}
MAX = 8_000_000


def sample(pairs):
    """Deterministic *simulated* classroom data using the HEP-05 series."""
    data = {"source": "synthetic", "version": "1"}
    if pairs:
        data.update(units="GeV", selection="合成、无噪声、异号成对", events=[])
        gen = random.Random(4101)
        for i in range(100):
            energy = (80 + 5 * (i % 5)) / 2
            p = math.sqrt(energy**2 - MU**2)
            c, phi = gen.uniform(-1, 1), gen.uniform(0, math.tau)
            a = p * math.sqrt(1 - c * c)
            v = [a * math.cos(phi), a * math.sin(phi), p * c]
            data["events"].append(
                {
                    "event": i + 1,
                    "minus": [energy, *v],
                    "plus": [energy, *[-k for k in v]],
                }
            )
    else:
        data.update(
            units=list(STAR_COLUMNS.values()),
            stars=[
                {
                    "id": "A",
                    "parallax": [100, 1],
                    "temperature": [5800, 80],
                    "luminosity": [3.8e26, 2e25],
                },
                {
                    "id": "B",
                    "parallax": [-1, 1],
                    "temperature": [4100, 160],
                    "luminosity": [7e25, 9e24],
                },
                {
                    "id": "C",
                    "parallax": [5, 2],
                    "temperature": [8100, 300],
                    "luminosity": [1.8e27, 2e26],
                },
                {"id": "D", "temperature": [4800, 200]},
                {"id": "E", "parallax": [50, 10], "luminosity": [6e25, 3e24]},
                {
                    "id": "F",
                    "parallax": [0, 1],
                    "temperature": [4400, 120],
                    "luminosity": [2.5e27, 6e26],
                },
            ],
        )
    return data


def read(path, pairs, source="", version="", selection="", units=""):
    require(path.is_file() and path.stat().st_size <= MAX, "文件不存在或超出 8 MB")
    s = path.read_text("utf-8-sig")
    if path.suffix.lower() == ".json":
        return json.loads(s)
    require(path.suffix.lower() == ".csv", "请选择 JSON 或 CSV")
    obj = {"source": source, "version": version}
    rows = csv.DictReader(io.StringIO(s))
    keys = rows.fieldnames or []
    require(keys and len(keys) == len(set(keys)), "空表或重名表头")
    if pairs:
        obj.update(units=units, selection=selection, events=[])
    else:
        obj.update(units=list(STAR_COLUMNS.values()), stars=[])
    for index, row in enumerate(rows, 1):
        require(index <= 20000 and None not in row, "行数或列数越界")
        if pairs:
            vectors = {}
            for n in "12":
                charge = float(row["Q" + n])
                require(charge in (-1, 1), "无效电荷")
                vectors["minus" if charge < 0 else "plus"] = [
                    float(row[k + n]) for k in ("E", "px", "py", "pz")
                ]
            require(len(vectors) == 2, "要求异号对")
            obj["events"].append({"event": int(row["Event"]), **vectors})
        else:
            star = {"id": row["id"]}
            for name, u in STAR_COLUMNS.items():
                value = row.get(f"{name}_{u}")
                error = row.get(f"{name}_error_{u}")
                if value or error:
                    require(value and error, "每个观测值均需同单位误差")
                    star[name] = [float(value), float(error)]
            require(len(star) > 1, "缺少带单位的星表列")
            obj["stars"].append(star)
    return obj


def finite(x):
    return type(x) in (float, int) and math.isfinite(x)


def label(s):
    return type(s) is str and s.strip() and len(s) <= 240 and s.isprintable()


def validate(obj, pairs):
    require(label(obj["source"]) and label(obj["version"]), "缺来源或版本")
    fields = {"selection", "events"} if pairs else {"stars"}
    require(set(obj) == fields | {"source", "version", "units"}, "无效表头")
    key = "events" if pairs else "stars"
    rows = obj[key]
    require(type(rows) is list and 0 < len(rows) <= 20000, "行数错误")
    require(
        obj["units"] == ("GeV" if pairs else list(STAR_COLUMNS.values())), "单位错误"
    )
    seen = set()
    if pairs:
        require(label(obj["selection"]), "缺筛选条件")
    for row in rows:
        if pairs:
            ident = row["event"]
            require(
                type(ident) is int
                and 0 <= ident < 2**64
                and set(row) == {"event", "minus", "plus"},
                "事例错误",
            )
            for sign in ("minus", "plus"):
                e, x, y, z = row[sign]
                require(
                    all(finite(v) for v in (e, x, y, z))
                    and MU <= e < 1e5
                    and abs(math.hypot(MU, x, y, z) - e) <= 0.002,
                    "四动量离壳，检查单位",
                )
        else:
            ident = row["id"]
            require(
                label(ident) and set(row) <= {"id", *STAR_COLUMNS}, "星表标识或字段错误"
            )
            for col in STAR_COLUMNS:
                if row.get(col) is None:
                    continue
                val, err = row[col]
                require(finite(val) and finite(err) and err > 0, "无效测量或误差")
                if col == "temperature":
                    require(100 <= val <= 1e6, "温度越界")
                if col == "luminosity":
                    require(1e10 <= val < 1e50, "光度越界")
                require(
                    all(math.isfinite(u) for u in (val + err, val - err)), "误差不适用"
                )
        require(ident not in seen, "标识重复")
        seen.add(ident)


def star_values(star):
    """Conditional distance and effective radius with linearized independent errors."""
    d = {"id": star["id"], "pc": None, "m": None}
    if star.get("parallax"):
        q, s = star["parallax"]
        if q > 0 and q >= 5 * s:
            dist = 1000 / q
            d["pc"] = [dist, dist * (s / q)]
    if star.get("temperature") and star.get("luminosity"):
        temp, dt = star["temperature"]
        lum, dl = star["luminosity"]
        radius = math.sqrt(lum / (4 * math.pi * SIGMA)) / temp**2
        d["m"] = [radius, radius * math.hypot(dl / (2 * lum), 2 * dt / temp)]
    require(all(finite(v) for k in ("pc", "m") for v in d[k] or []), "传播误差越界")
    return d


def boost(q, b):
    # Light-cone components. Compare with the native Cartesian transform.
    e, x, y, z = q
    f = math.sqrt((1 + b) / (1 - b))
    plus, minus = (e + x) * f, (e - x) / f
    return [(plus + minus) / 2, (plus - minus) / 2, y, z]


def mass(pair):
    e, x, y, z = (a + b for a, b in zip(*pair, strict=True))
    p = math.hypot(x, y, z)
    require(e >= p, "总四动量不可用")
    return math.sqrt((e - p) * (e + p))


def groups(obj, beta, pt):
    require(abs(beta) <= 0.8 and 0 <= pt <= 100, "速度比或横动量阈值越界")
    bins = [[] for _ in range(10)]
    rows = []
    for i, event in enumerate(obj["events"]):
        raw = [event[sign] for sign in ("minus", "plus")]
        shifted = [boost(v, beta) for v in raw]
        m0, m1 = mass(raw), mass(shifted)
        require(abs(m1 - m0) < 1e-6 * max(1, m0), "换系误差过大")
        keep = all(math.hypot(v[1], v[2]) >= pt for v in shifted)
        if keep and 70 <= m0 < 110:
            bins[int((m0 - 70) / 4)].append(i)
        rows.append(
            {
                "m": m0,
                "after": m1,
                "keep": keep,
                "boosted": shifted,
                "event": event["event"],
            }
        )
    return rows, bins


def native():
    p = subprocess.run(
        [
            "cargo",
            "build",
            "--locked",
            "-p",
            "model",
            "--example",
            "dataset",
            "--message-format=json-render-diagnostics",
        ],
        stdout=subprocess.PIPE,
        check=True,
        timeout=180,
    )
    for line in p.stdout.splitlines():
        item = json.loads(line)
        if item.get("target", {}).get("name") == "dataset" and item.get("executable"):
            return item["executable"]
    raise RuntimeError("dataset executable not found")


def check_native(binary, data, pairs, beta, pt):
    """Route through the same native importers. Never change the source document."""
    raw = json.dumps(data, ensure_ascii=False, allow_nan=False).encode()
    require(len(raw) <= MAX, "规范化后超出 8 MB")
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "source.json"
        path.write_bytes(raw)

        def probe(mode, i):
            cmd = [binary, mode, str(path), str(i), str(beta), str(pt)]
            p = subprocess.run(cmd, capture_output=True, timeout=20, check=False)
            require(p.returncode == 0, "数据未通过仪器校验")
            return json.loads(p.stdout)

        if pairs:
            table, bins = groups(data, beta, pt)
            chosen = next((batch[0] for batch in bins if batch), 0)
            result = probe("HEP-05", chosen)
            require(
                result["event_ids_by_bin"]
                == [[table[n]["event"] for n in batch] for batch in bins],
                "边界分箱不一致",
            )
            rows = {k: v for k, v, _ in result["frame"]["readings"]}
            require(
                rows["总数"] == len(table)
                and rows["入选"] == sum(t["keep"] for t in table),
                "筛选分母变化",
            )
            if table[chosen]["keep"]:
                require(
                    math.isclose(
                        rows["重建质量"],
                        table[chosen]["after"],
                        rel_tol=1e-6,
                        abs_tol=1e-6,
                    ),
                    "事例不符",
                )
        else:
            stars = [star_values(s) for s in data["stars"]]
            for mode, col, name in [
                ("AST-03", "pc", "距离"),
                ("AST-05", "m", "黑体半径"),
            ]:
                i = next((j for j, d in enumerate(stars) if d[col]), 0)
                values = probe(mode, i)
                r = {k: v for k, v, _ in values["frame"]["readings"]}
                if not stars[i][col]:
                    require(name not in r, "缺测却有估计")
                else:
                    expected = stars[i][col]
                    require(
                        math.isclose(expected[0], r[name], rel_tol=1e-9)
                        and math.isclose(expected[1], r["传播误差"], rel_tol=1e-9),
                        "换算或误差不一致",
                    )


BG = "#081626"
WHITE = "#e8f4ff"
CYAN = "#49edd3"
GOLD = "#ffc468"
SOFT = "#90acc8"


def pair_text(v):
    if v is None:
        return "缺测"
    return f"{v[0]:.6g} ± {v[1]:.3g}"


class Chart:
    def __init__(self, root, data, mode, beta, pt, notice):
        import tkinter as tk

        self.data = data
        self.pairs = mode == "HEP-05"
        self.hr = mode == "AST-05"
        self.index = 0
        self.bin = None
        root.title("Physics　仪器数据复核")
        root.config(bg=BG)
        tk.Label(
            root,
            text=notice + "    " + data["source"] + "    版本 " + data["version"],
            fg=GOLD,
            bg=BG,
            font=("Microsoft YaHei UI", 11),
            wraplength=930,
        ).pack(pady=6)
        body = tk.Frame(root, bg=BG)
        body.pack()
        self.listbox = tk.Listbox(
            body,
            width=21,
            height=19,
            bg="#11283c",
            fg=WHITE,
            selectbackground="#226877",
            font=("Microsoft YaHei UI", 10),
            highlightthickness=0,
            exportselection=False,
        )
        scroll = tk.Scrollbar(body, command=self.listbox.yview)
        self.listbox.configure(yscrollcommand=scroll.set)
        self.listbox.bind("<<ListboxSelect>>", self.select)
        self.listbox.pack(side="left")
        scroll.pack(side="left", fill="y")
        self.c = tk.Canvas(body, bg=BG, width=710, height=366, highlightthickness=0)
        self.c.pack(side="left")
        self.c.bind("<Button-1>", self.click)
        bar = tk.Frame(root, bg=BG)
        bar.pack(pady=4)
        self.info = tk.StringVar()
        tk.Label(
            root,
            textvariable=self.info,
            bg=BG,
            fg=WHITE,
            font=("Microsoft YaHei UI", 10),
            justify="left",
            anchor="w",
            wraplength=930,
        ).pack(fill="x", padx=15, pady=8)
        if self.pairs:
            self.beta = tk.DoubleVar(value=beta)
            self.pt = tk.DoubleVar(value=pt)
            for title, var in [("速度比 β", self.beta), ("最小横动量 GeV", self.pt)]:
                tk.Label(bar, text=title, bg=BG, fg=SOFT).pack(side="left")
                tk.Entry(bar, textvariable=var, width=9).pack(side="left", padx=6)
            tk.Button(bar, text="换系并筛选", command=self.refilter).pack(side="left")
            tk.Button(bar, text="全部事例", command=lambda: self.show(None)).pack(
                side="left"
            )
            self.refilter()
        else:
            self.stars = [star_values(r) for r in data["stars"]]
            for hr, title in [(False, "视差与误差"), (True, "赫罗图")]:
                tk.Button(
                    bar, text=title, command=lambda value=hr: self.switch(value)
                ).pack(side="left")
            self.show(None)

    def refilter(self):
        import tkinter as tk

        try:
            beta, pt = self.beta.get(), self.pt.get()
            rows, bins = groups(self.data, beta, pt)
        except (tk.TclError, ValueError, OverflowError):
            self.info.set(
                "采纳失败，保留原读数。速度比限 ±0.8，横动量下限在 0 至 100 GeV 之间。"
            )
            return
        self.rows, self.bins = rows, bins
        self.applied = (beta, pt)
        self.show(None)

    def switch(self, hr):
        self.hr = hr
        self.draw()

    def show(self, which):
        self.bin = which
        rows = self.rows if self.pairs else self.stars
        self.ids = self.bins[which] if which is not None else list(range(len(rows)))
        self.listbox.delete(0, "end")
        if self.index not in self.ids:
            self.index = self.ids[0] if self.ids else None
        for i in self.ids:
            if self.pairs:
                r = rows[i]
                self.listbox.insert(
                    "end", f"{r['event']}    " + ("入选" if r["keep"] else "剔除")
                )
            else:
                self.listbox.insert("end", rows[i]["id"])
        self.highlight()

    def highlight(self):
        if self.index is not None:
            j = self.ids.index(self.index)
            self.listbox.selection_clear(0, "end")
            self.listbox.selection_set(j)
            self.listbox.see(j)
        self.draw()

    def select(self, _):
        if self.listbox.curselection():
            self.index = self.ids[self.listbox.curselection()[0]]
            self.draw()

    def click(self, e):
        if self.pairs:
            if 62 <= e.x < 672 and 49 <= e.y <= 310:
                self.show((e.x - 62) // 61)
        elif self.coords:
            d, i = min(
                (math.hypot(x - e.x, y - e.y), i) for i, (x, y) in self.coords.items()
            )
            if d <= 10:
                self.index = i
                self.highlight()

    def text(self, x, y, label, fg=WHITE, anchor="w"):
        self.c.create_text(
            x, y, text=label, fill=fg, anchor=anchor, font=("Microsoft YaHei UI", 10)
        )

    def draw(self):
        self.c.delete("all")
        if self.pairs:
            self.histogram()
        else:
            self.scatter()

    def histogram(self):
        beta, pt = self.applied
        total = len(self.rows)
        selected = sum(r["keep"] for r in self.rows)
        shown = sum(len(v) for v in self.bins)
        self.text(
            18,
            22,
            f"β {beta:g}    两条横动量均 ≥ {pt:g} GeV     入选 {selected}/{total}     窗内 {shown}/{total}",
            CYAN,
        )
        high = max(1, max(map(len, self.bins)))
        for j, items in enumerate(self.bins):
            x = 62 + 61 * j
            top = 310 - 224 * len(items) / high
            color = GOLD if self.bin == j or self.index in items else CYAN
            self.c.create_rectangle(x + 2, top, x + 59, 310, fill=color, width=0)
            self.text(x + 30, top - 14, str(len(items)), color, "center")
            self.text(x, 327, str(70 + 4 * j), SOFT, "center")
        self.text(672, 327, "110", SOFT, "center")
        self.text(350, 351, "质量 GeV    左闭右开，点选柱子回查事例", WHITE, "center")
        desc = f"原筛选　{self.data['selection']}。选择和横动量截断会改变样本构成，不能据峰高推断总体产额。"
        if self.index is not None:
            row = self.rows[self.index]
            desc += f"\n事例 {row['event']}　质量 {row['m']:.9g} → {row['after']:.9g} GeV　换系后四动量按 E、px、py、pz 排列，单位 GeV"
            for sign, vector in zip(["负", "正"], row["boosted"], strict=True):
                desc += f"\n{sign}缪子　" + "    ".join(f"{v:.7g}" for v in vector)
        else:
            desc += "\n此箱暂无事例。"
        self.info.set(desc)

    def scatter(self):
        # Plot only measured columns. Never replace a missing parallax, T
        # or L with a model point. Clip the lower 1σ whisker at the log axis.
        data = self.data["stars"]
        pts = {}
        for j, row in enumerate(data):
            if self.hr and row.get("temperature") and row.get("luminosity"):
                pts[j] = (*row["temperature"], *row["luminosity"])
            elif not self.hr and row.get("parallax"):
                pts[j] = (*row["parallax"], j + 1, 0)
        self.coords = {}
        title = (
            "温度 K 向右递减　纵轴光度 W（对数）"
            if self.hr
            else "横轴视差 mas　纵轴为目录序号"
        )
        self.text(20, 20, f"{title}    误差线 ±1σ    可绘 {len(pts)}/{len(data)}", CYAN)
        if pts:
            lo = min(x - dx for x, dx, y, dy in pts.values())
            hi = max(x + dx for x, dx, y, dy in pts.values())
            base = min(y - dy if y > dy else y * 0.1 for x, dx, y, dy in pts.values())
            log = math.log10 if self.hr else float
            low = log(base)
            high = log(max(y + dy for x, dx, y, dy in pts.values()))
            if high == low:
                low -= 0.5
                high += 0.5
            if lo == hi:
                lo -= 0.5
                hi += 0.5

            def sx(n):
                t = (n - lo) / (hi - lo)
                return 108 + 552 * (1 - t if self.hr else t)

            def sy(n):
                return 308 - 245 * (log(max(base, n)) - low) / (high - low)

            for j in range(5):
                u = j / 4
                self.text(
                    108 + 552 * u,
                    331,
                    f"{lo + (hi - lo) * (1 - u if self.hr else u):.4g}",
                    SOFT,
                    "center",
                )
                y = 308 - 245 * u
                value = low + (high - low) * u
                self.c.create_line(104, y, 675, y, fill="#1e3c53")
                self.text(93, y, f"{10**value if self.hr else value:.3g}", SOFT, "e")
            for i in sorted(pts, key=lambda n: n == self.index):
                x, dx, y, dy = pts[i]
                cx, cy = sx(x), sy(y)
                self.coords[i] = (cx, cy)
                color = GOLD if i == self.index else CYAN
                self.c.create_line(sx(x - dx), cy, sx(x + dx), cy, fill=color)
                self.c.create_line(cx, sy(y - dy), cx, sy(y + dy), fill=color)
                self.c.create_oval(
                    cx - 4, cy - 4, cx + 4, cy + 4, fill=color, outline=BG
                )
        if self.hr and any(y <= dy for x, dx, y, dy in pts.values()):
            self.text(350, 353, "延至非正光度的误差线截于下边界", GOLD, "center")
        row = data[self.index]
        fit = self.stars[self.index]
        d = pair_text(fit["pc"]) if fit["pc"] else "无有效视差，禁止取倒数"
        self.info.set(
            f"{row['id']}   视差 {pair_text(row.get('parallax'))} mas    距离 {d} pc"
            f"\n温度 {pair_text(row.get('temperature'))} K    光度 {pair_text(row.get('luminosity'))} W"
            f"\n按黑体反推半径 {pair_text(fit['m'])} m    "
            + "所选行缺绘图列。 " * (self.index not in pts)
            + "\n仅正视差且信噪比至少为 5 时估距。距离与半径误差按独立小误差线性传播。"
        )


def load(binary, obj, pairs, beta, pt):
    validate(obj, pairs)
    check_native(binary, obj, pairs, beta, pt)
    return obj


def check(binary, window):
    pairs, stars = sample(True), sample(False)
    OUT.mkdir(parents=True, exist_ok=True)
    for name, item in (("pairs", pairs), ("stars", stars)):
        (OUT / (name + ".json")).write_text(
            json.dumps(item, ensure_ascii=False, indent=2) + "\n", "utf8"
        )
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "sample.csv"
        path.write_text(
            "Event,Q1,E1,px1,py1,pz1,Q2,E2,px2,py2,pz2\n12,1,45,45,0,0,-1,45,-45,0,0\n",
            "utf8",
        )
        row = read(path, True, "synthetic", "1", "异号", "GeV")
        load(binary, row, True, 0.6, 0)
        require(row["events"][0]["plus"][1] == 45, "电荷和动量串位")
        path.write_text("id,parallax_mas,parallax_error_mas\nA,100,1\n", "utf8")
        row = read(path, False, "synthetic", "1")
        load(binary, row, False, 0, 0)
        require(star_values(row["stars"][0])["m"] is None, "缺测半径")
    load(binary, pairs, True, 0.6, 0)
    load(binary, pairs, True, -0.8, 30)
    load(binary, stars, False, 0, 0)
    table, bins = groups(pairs, 0.6, 0)
    allowed, bins_cut = groups(pairs, -0.8, 30)
    for j, r in enumerate(table):
        require(
            abs(r["m"] - (80 + 5 * (j % 5))) < 1e-9 and abs(r["after"] - r["m"]) < 1e-9,
            "合成质量变化",
        )
    require(
        sum(map(len, bins)) == 100
        and sum(map(len, bins_cut)) == sum(v["keep"] for v in allowed) < 100,
        "计数不符",
    )
    derived = [star_values(s) for s in stars["stars"]]
    require(derived[0]["pc"] == [10, 0.1] and derived[4]["pc"] == [20, 4], "视差限值")
    for i in (1, 2, 3, 5):
        require(derived[i]["pc"] is None, "低信噪视差错误反演")
    t, dt = stars["stars"][0]["temperature"]
    lum, dl = stars["stars"][0]["luminosity"]
    r, dr = derived[0]["m"]
    require(
        math.isclose(4 * math.pi * r * r * SIGMA * t**4, lum, rel_tol=1e-9)
        and math.isclose(
            (dr / r) ** 2, (2 * dt / t) ** 2 + (dl / (2 * lum)) ** 2, rel_tol=1e-9
        ),
        "半径传播",
    )
    bad = [
        (True, {**pairs, "source": ""}),
        (True, {**pairs, "events": []}),
        (True, {**pairs, "selection": ""}),
        (True, {**pairs, "units": "MeV"}),
        (True, {**pairs, "events": [pairs["events"][0]] * 2}),
        (True, {**pairs, "events": [{**pairs["events"][0], "minus": [1, 80, 0, 0]}]}),
        (False, {**stars, "units": ["arcsec", "K", "W"]}),
        (False, {**stars, "version": ""}),
        (False, {**stars, "stars": [{"id": "A", "parallax": [10, -1]}]}),
        (False, {**stars, "stars": [{"id": "A", "luminosity": [float("nan"), 1]}]}),
    ]
    for flag, item in bad:
        try:
            validate(item, flag)
        except ValueError:
            continue
        raise AssertionError("invalid data accepted")
    if window:
        import tkinter as tk
        from types import SimpleNamespace

        root = tk.Tk()
        root.withdraw()
        bench = Chart(root, pairs, "HEP-05", 0.6, 0, "合成")
        bench.click(SimpleNamespace(x=62 + 5 * 61 + 10, y=280))
        require(
            bench.bin == 5 and bench.index == 2 and "事例 3" in bench.info.get(),
            "峰值回查失败",
        )
        bench.pt.set(100)
        bench.refilter()
        require(not any(bench.bins), "截断失败")
        bench.beta.set(1)
        bench.refilter()
        require(bench.applied == (0.6, 100), "越界输入改变筛选")
        hr = Chart(root, stars, "AST-05", 0, 0, "合成")
        require(
            set(hr.coords) == {0, 1, 2, 5} and hr.coords[2][0] < hr.coords[1][0],
            "错误赫罗图",
        )
        x, y = hr.coords[1]
        hr.click(SimpleNamespace(x=x, y=y))
        hr.switch(False)
        require(
            hr.index == 1 and "禁止取倒数" in hr.info.get() and 3 not in hr.coords,
            "负视差或缺测",
        )
        root.destroy()
    report = {
        "scope": "合成教学数据和本机离线仪器。真实 CMS、星表及头显未测。",
        "window": window,
        "count": len(table),
        "peak_bin_events": [table[j]["event"] for j in bins[5]],
        "max_error_GeV": max(abs(x["after"] - x["m"]) for x in table),
        "passed_pt30_beta_minus08": sum(map(len, bins_cut)),
        "rejected": len(bad),
        "stars": derived,
    }
    (OUT / "report.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2) + "\n", "utf8"
    )
    print(json.dumps(report, ensure_ascii=False))


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("mode", choices=["HEP-05", "AST-03", "AST-05", "check"])
    ap.add_argument("file", nargs="?", type=Path)
    for key in ["source", "version", "selection", "units"]:
        ap.add_argument("--" + key, default="")
    ap.add_argument("--beta", type=float, default=0)
    ap.add_argument("--pt", type=float, default=0)
    ap.add_argument("--window", action="store_true")
    ap.add_argument("--headless", action="store_true")
    args = ap.parse_args()
    binary = native()
    if args.mode == "check":
        check(binary, args.window)
        return
    pairs = args.mode == "HEP-05"
    require(abs(args.beta) <= 0.8 and 0 <= args.pt <= 100, "筛选参数越界")
    notice = "合成演示"
    failed = False
    if args.file:
        try:
            data = read(
                args.file, pairs, args.source, args.version, args.selection, args.units
            )
            load(binary, data, pairs, args.beta, args.pt)
            notice = (
                "合成演示"
                if data["source"].strip().lower().startswith("synthetic")
                else "本地导入　来源由提供者声明，未独立核实"
            )
        except (
            ValueError,
            TypeError,
            KeyError,
            OverflowError,
            OSError,
            RecursionError,
            csv.Error,
        ):
            failed = True
            notice = "未能导入，请核对来源、单位、误差和字段。已切回合成演示。"
    if failed or not args.file:
        data = load(binary, sample(pairs), pairs, args.beta, args.pt)
    if args.headless:
        print(notice)
        summary = (
            groups(data, args.beta, args.pt)[0]
            if pairs
            else [star_values(s) for s in data["stars"]]
        )
        print(
            json.dumps(
                {
                    "source": data["source"],
                    "version": data["version"],
                    "count": len(summary),
                    "first": summary[0],
                },
                ensure_ascii=False,
            )
        )
    else:
        import tkinter as tk

        root = tk.Tk()
        Chart(root, data, args.mode, args.beta, args.pt, notice)
        root.mainloop()
    if failed:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
