"""QO-01 optical bench and diagram, driven by one read-only recording.

task diagram -- dist/paths/runs/QO-01.json
task diagram -- --check --check-window

The UI has no sample command or saved grade. The student selects an optical
component and a detector capture independently. The only model invocation
occurs while opening the file, before Tk starts.
"""

import argparse
import hashlib
import json
import math
import subprocess
from pathlib import Path

from observer import recording, require

OUT = Path("dist/fork-diagram")
DEFAULT = "dist/paths/runs/QO-01.json"
INK, PAPER, CYAN, GOLD = "#0a1422", "#e8f6ff", "#57dfd5", "#ffd67e"
MUTED, DECK = "#98b3ca", "#19314a"
NAMES = {"A": "光源 A", "B": "光源 B", "BS": "分束器", "C": "探测器 C", "D": "探测器 D"}


def load(source, side):
    path, original, hashes = recording(source, side)
    require(
        original is not None and original.get("model") == "QO-01@1",
        "请选择 QO-01 的测量记录",
    )
    proc = subprocess.run(
        [
            "cargo",
            "run",
            "--locked",
            "--quiet",
            "-p",
            "app",
            "--example",
            "diagram",
            "--",
            path,
        ],
        stdout=subprocess.PIPE,
        timeout=180,
        check=True,
    )
    data = json.loads(proc.stdout)
    require(
        data["run_id"] == original["run_id"] and data["end"] == original["tick"],
        "运行已改变",
    )
    require(data["params"] == original["params"][:3], "设置不一致")
    refs = [r for r in original["samples"] if r["tick"]]
    require(refs and len(refs) == len(data["samples"]), "缺少探测记录")
    for ref, s in zip(refs, data["samples"], strict=True):
        row = ref["readings"]
        require((s["tick"], s["seq"]) == (ref["tick"], ref["seq"]), "时刻不一致")
        require([a[1] for a in row[:3]] == s["histogram"], "三格计数不一致")
        require(
            [row[6][1], row[7][1]] == s["latch"] == data["trials"][ref["tick"] - 1],
            "探测不一致",
        )
        require(
            s["sample_ids"]
            == [f"{original['run_id']}.{ref['seq']}.{k}" for k in [6, 7]],
            "样本不一致",
        )
    return data, hashes


class View:
    """Drawing transforms never enter the recording or the trial counter."""

    def __init__(self, data):
        self.data = data
        self.flat = self.explode = self.unlocked = False
        self.element = "A"
        self.choice = None
        self.capture(0)

    @property
    def sample(self):
        return self.data["samples"][self.index]

    def capture(self, index):
        require(0 <= index < len(self.data["samples"]), "样本不存在")
        self.index = index
        self.tick = self.sample["tick"]

    def choose(self, i):
        require(0 <= i < 3, "格子不存在")
        self.choice = i
        if self.data["choices"][i]:
            self.unlocked = True

    def seek(self, tick):
        require(1 <= tick <= self.sample["tick"], "超出既有测量范围")
        self.tick = tick

    def state(self):
        s = self.sample
        return {
            "element": self.element,
            "anchor": self.data["anchors"][self.element],
            "run": self.data["run_id"],
            "params": self.data["params"],
            "capture": s["sample_ids"],
            "seq": s["seq"],
            "tick": self.tick,
            "latch": self.data["trials"][self.tick - 1],
            "unlocked": self.unlocked,
            "choice": self.choice,
            "count": sum(s["histogram"]),
            "end": self.data["end"],
        }

    def positions(self):
        # Local +x points right, +y up. Isometric device layout and a rectified schematic.
        def point(x, y, z):
            if self.flat:
                return (354 + 331 * x, 189 - 318 * y)
            return (354 + 300 * x + 116 * y, 189 - 263 * y - 110 * z)

        return {k: point(*v) for k, v in self.data["anchors"].items()}


class Window:
    def __init__(self, root, view):
        import tkinter as tk

        self.v = view
        root.title("Physics　双光子干涉 · 双视图复盘")
        root.configure(bg=INK)
        self.buttons = {}

        def bar():
            f = tk.Frame(root, bg=INK)
            f.pack(fill="x", padx=14, pady=7)
            return f

        def button(row, key, text, command):
            w = tk.Button(
                row,
                text=text,
                font=("Microsoft YaHei UI", 10),
                relief="flat",
                fg=PAPER,
                bg=DECK,
                activebackground=CYAN,
                activeforeground=INK,
                cursor="hand2",
                padx=9,
                pady=4,
                command=command,
            )
            w.pack(side="left", padx=3)
            self.buttons[key] = w

        head = bar()
        tk.Label(
            head,
            text="QO-01   /   双光子干涉",
            font=("Microsoft YaHei UI", 15, "bold"),
            bg=INK,
            fg=PAPER,
        ).pack(side="left", padx=(0, 25))
        button(head, "mode", "光路图", lambda: self.toggle("flat"))
        button(head, "explode", "拆开标注", lambda: self.toggle("explode"))
        button(head, "reset", "归位", self.home)
        tk.Label(
            head,
            text=f"模拟回放    ·    运行 {view.data['run_id']}",
            font=("Microsoft YaHei UI", 10),
            bg=INK,
            fg=MUTED,
        ).pack(side="right")
        self.c = tk.Canvas(
            root, width=964, height=447, bg=INK, borderwidth=0, highlightthickness=0
        )
        self.c.pack()
        self.c.bind("<Button-1>", self.select)
        row = bar()
        for key, label, delta in [
            ("previous", "上个样本", -1),
            ("next", "下个样本", 1),
        ]:
            button(row, key, label, lambda n=delta: self.jump(n))
        button(row, "latch", "回到锁存", lambda: self.jump(0))
        button(row, "back", "前一试次", lambda: self.seek(-1))
        button(row, "forward", "后一试次", lambda: self.seek(1))
        tk.Label(
            row,
            text="选哪个输出格作符合？",
            font=("Microsoft YaHei UI", 10),
            bg=INK,
            fg=PAPER,
        ).pack(side="left", padx=(14, 4))
        for i in range(3):
            button(row, i, "", lambda n=i: self.choose(n))
        self.draw()

    def home(self):
        self.v.flat = self.v.explode = False
        self.draw()

    def toggle(self, key):
        setattr(self.v, key, not getattr(self.v, key))
        self.draw()

    def jump(self, delta):
        self.v.capture(self.v.index + delta)
        self.draw()

    def seek(self, delta):
        self.v.seek(self.v.tick + delta)
        self.draw()

    def choose(self, i):
        self.v.choose(i)
        self.draw()

    def select(self, event):
        for k, (x, y) in self.v.positions().items():
            if math.hypot(x - event.x, y - event.y) < 32:
                self.v.element = k
                self.draw()
                return

    def draw(self):
        c, v = self.c, self.v
        c.delete("all")

        def text(x, y, msg, fg=PAPER, size=10, anchor="w"):
            c.create_text(
                x,
                y,
                text=msg,
                font=("Microsoft YaHei UI", size),
                fill=fg,
                anchor=anchor,
            )

        state = v.state()
        pin = v.positions()
        s = v.sample
        delay, angle, threshold = state["params"]
        unit = "点击" if threshold else "光子"
        latch = state["latch"]
        self.buttons["mode"].configure(text="切至光具座" if v.flat else "切至光路图")
        self.buttons["explode"].configure(text="收起标注" if v.explode else "拆开标注")
        for key, on in (
            ("previous", v.index > 0),
            ("next", v.index + 1 < len(v.data["samples"])),
            ("back", v.tick > 1),
            ("forward", v.tick < s["tick"]),
        ):
            self.buttons[key].configure(state="normal" if on else "disabled")
        if not v.flat:
            c.create_polygon(
                22, 349, 604, 349, 686, 32, 104, 32, fill="#102339", outline="#34516e"
            )
            for j in range(9):
                c.create_line(40 + j * 68, 337, 117 + j * 68, 42, fill="#19304a")
        text(18, 15, "光路图" if v.flat else "光具座", CYAN, 11)
        text(
            350,
            15,
            f"时延 {delay:g} fs      镜移 {s['mirror_um']:.4f} μm      偏振 {math.degrees(angle):.1f}°",
            MUTED,
            10,
            "n",
        )
        for k in ("A", "B", "C", "D"):
            start, end = (pin[k], pin["BS"]) if k in "AB" else (pin["BS"], pin[k])
            col = {"A": "#70aeff", "B": "#ff94ad"}.get(k, PAPER)
            c.create_line(*start, *end, fill=col, width=2)
            mid = [
                [a * (1 - r) + b * r for a, b in zip(start, end, strict=True)]
                for r in (0.45, 0.57)
            ]
            c.create_line(*mid[0], *mid[1], fill=col, width=2, arrow="last")
        for k, (x, y) in pin.items():
            col = GOLD if k == v.element else CYAN
            c.create_oval(
                x - 28,
                y - 28,
                x + 28,
                y + 28,
                fill=INK,
                outline=col,
                width=3 if k == v.element else 1,
            )
            if k == "BS":
                c.create_line(x - 18, y + 18, x + 18, y - 18, fill=col, width=5)
                c.create_line(
                    x - 14, y - 14, x + 14, y + 14, fill=PAPER, width=2, dash=(2, 3)
                )
            else:
                text(x, y, k, col, 15, "center")
            offset = 100 if v.explode else 40
            side = -1 if x > 354 else 1
            if v.explode:
                c.create_line(x + side * 29, y, x + side * 94, y, fill=col, dash=(3, 5))
            text(x + side * offset, y, NAMES[k], col, 10, "w" if side > 0 else "e")
            if k in "CD":
                text(x, y + 41, f"{latch['CD'.index(k)]} {unit}", PAPER, 11, "center")
        text(
            23,
            369,
            f"选中 {NAMES[v.element]}    局部锚点 {tuple(state['anchor'])}    ·    仅示意光路，无输出来源标记",
            MUTED,
        )
        text(
            23,
            399,
            f"捕获 #{s['seq']}   试次 {s['tick']}   C、D 样本   {'   /   '.join(s['sample_ids'])}",
        )
        text(
            23,
            428,
            f"回看试次 {v.tick}    C {latch[0]}   D {latch[1]}    {unit}    ·    回看不增删测量",
            GOLD,
        )
        c.create_rectangle(707, 8, 954, 439, fill="#102339", outline="")
        text(729, 35, "样本累计   /   模拟测量", CYAN, 11)
        text(729, 75, f"{sum(s['histogram'])} 次制备", PAPER, 16)
        cell_labels = ["2,0", "1,1", "0,2"] if not threshold else ["1,0", "1,1", "0,1"]
        for i, count in enumerate(s["histogram"]):
            y = 133 + 48 * i
            col = GOLD if i == v.choice else CYAN
            c.create_rectangle(730, y, 930, y + 6, fill=DECK, outline="")
            c.create_rectangle(
                730, y, 730 + 200 * count / s["tick"], y + 6, fill=col, outline=""
            )
            text(730, y - 16, f"{cell_labels[i]}     {unit}", col)
            text(930, y - 16, str(count), PAPER, 11, "e")
            self.buttons[i].configure(text=cell_labels[i], fg=col)
        if v.choice is None:
            text(730, 279, "先选一格，解锁符合率。", GOLD)
        elif not v.data["choices"][v.choice]:
            text(730, 279, "两端是否同时触发？", GOLD)
        else:
            text(730, 279, "已找到符合事件", GOLD)
        if v.unlocked:
            text(730, 316, f"符合率　{s['rate']:.4%}", PAPER, 12)
            lo, hi = s["interval"]
            text(730, 347, f"区间    {lo:.4%} 至 {hi:.4%}", MUTED)
            if s["p11"] is not None:
                text(730, 384, f"理论符合率  {s['p11']:.4%}")
            else:
                text(730, 384, "故障练习，模型隐藏")
            text(730, 416, "单次事件无法排除失配。", MUTED)


def check(v, root):
    if root:
        from types import SimpleNamespace

        w = Window(root, v)
        root.update_idletasks()
        w.select(SimpleNamespace(x=v.positions()["BS"][0], y=v.positions()["BS"][1]))
        for k in ["latch", 0, 1]:
            w.buttons[k].invoke()
    else:
        v.element = "BS"
        v.capture(0)
        v.choose(0)
        require(not v.unlocked, "误判不应解锁")
        v.choose(1)
    base = v.state()
    require(base["element"] == "BS" and base["unlocked"], "分束器或解锁状态异常")
    anchors = v.positions()
    for action in ("mode", "explode", "mode", "reset"):
        if root:
            w.buttons[action].invoke()
            require(bool(w.c.find_all()), "缺少画布图元")
        elif action == "reset":
            v.flat = v.explode = False
        elif action == "mode":
            v.flat = not v.flat
        else:
            v.explode = True
        require(v.state() == base, "切换改变了仪器")
        if v.flat:
            require(anchors != v.positions(), "光路变换未生效")
    require(not v.flat and not v.explode and v.positions() == anchors, "归位失败")
    if v.tick > 1:
        if root:
            w.buttons["back"].invoke()
            w.buttons["latch"].invoke()
        else:
            v.seek(v.tick - 1)
            v.capture(0)
        require(v.state() == base, "回看产生事件")
    for i, s in enumerate(v.data["samples"]):
        v.capture(i)
        require(v.state()["count"] == s["tick"], "累计窗口错误")
    for tick in (0, v.sample["tick"] + 1):
        try:
            v.seek(tick)
        except ValueError:
            continue
        raise AssertionError("越界")
    return base


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("recipe", nargs="?", default=DEFAULT)
    ap.add_argument("--side", choices=("A", "B"), default="B")
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--check-window", action="store_true")
    args = ap.parse_args()
    data, hashes = load(args.recipe, args.side)
    v = View(data)
    root = None
    if args.check_window or not args.check:
        import tkinter as tk

        root = tk.Tk()
        if args.check:
            root.withdraw()
    if args.check:
        base = check(v, root)
        if root:
            root.destroy()
        require(
            all(
                hashlib.sha256(p.read_bytes()).hexdigest() == d
                for p, d in hashes.items()
            ),
            "原档改变",
        )
        report = {
            "scope": "QO-01 模拟回放，主机只读切换，未验证头显或真人教学",
            "state": base,
            "captures": len(data["samples"]),
            "window": args.check_window,
            "digests": list(hashes.values()),
        }
        OUT.mkdir(parents=True, exist_ok=True)
        (OUT / f"diagram-{data['run_id']}.json").write_text(
            json.dumps(report, ensure_ascii=False, indent=2) + "\n", "utf8"
        )
        print(json.dumps(report, ensure_ascii=False))
    else:
        Window(root, v)
        root.mainloop()


if __name__ == "__main__":
    main()
