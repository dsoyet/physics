"""Read-only replay of a station ID, recipe or comparison index.

task observer -- dist/paths/runs/WAV-01.json --check --check-window
task observer -- dist/paths/runs/QM-01.json --headless --check

--headless bypasses Vulkan startup. --check needs no Tk/display server.
"""

import argparse
import csv
import hashlib
import io
import json
import math
import re
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path


def build():
    proc = subprocess.run(
        [
            "cargo",
            "build",
            "--locked",
            "-p",
            "app",
            "--example",
            "observer",
            "--message-format=json-render-diagnostics",
        ],
        stdout=subprocess.PIPE,
        text=True,
        encoding="utf8",
        timeout=300,
        check=True,
    )
    for line in proc.stdout.splitlines():
        item = json.loads(line)
        if item.get("target", {}).get("name") == "observer" and item.get("executable"):
            return item["executable"]
    raise RuntimeError("missing observer")


def read(proc, tick, base=False, probe=False):
    prefix = b"probe " if probe else b"base " if base else b""
    proc.stdin.write(prefix + f"{tick}\n".encode())
    proc.stdin.flush()
    line = proc.stdout.readline(1 << 20)
    if not line:
        raise RuntimeError("Observer ended. Please verify the selected recipe.")
    data = json.loads(line)
    n = data["bytes"]
    if not 0 <= n <= 4 << 20 or data["tick"] != tick or (probe and n):
        raise ValueError("Bad frame header")
    image = proc.stdout.read(n)
    if n and (len(image) != n or not image.startswith(b"\x89PNG\r\n\x1a\n")):
        raise ValueError("Bad frame")
    return data, image


def require(ok, message):
    if not ok:
        raise ValueError(message)


def recording(source, side):
    """Keep both generations of single-run files readable. Never accept paths
    from a manifest, only the four integer fields emitted by the app."""
    paths = {}

    def load(path):
        require(
            path.is_file() and path.stat().st_size <= 20 * 1024 * 1024,
            "Bad recording size",
        )
        data = path.read_bytes()
        paths[path] = hashlib.sha256(data).hexdigest()
        return data

    path = Path(source)
    if not path.is_file():
        require(side == "B", "Select A only for a comparison")
        return source, None, paths
    data = json.loads(load(path))
    if isinstance(data, list):
        require(
            len(data) == 3
            and data[0] == "comparison@1"
            and re.fullmatch(r"[A-Z]{2,3}-\d\d", path.stem),
            "Unknown comparison",
        )
        key = data[1 if side == "B" else 2]
        require(
            isinstance(key, list)
            and len(key) == 4
            and all(type(x) is int and 0 <= x < 2**64 for x in key),
            "Invalid recording key",
        )
        run, tick, count, rev = key
        code = path.stem
        suffix = f"-r{rev}" if rev else ""
        path = path.with_name(f"{code}-{run}-{tick}-{count}{suffix}.json")
        require(
            not path.is_symlink() and path.resolve().parent == path.parent.resolve(),
            "Bad reference",
        )
        data = json.loads(load(path))
        require(
            data["experiment"] == code
            and data["run_id"] == run
            and data["tick"] == tick
            and len(data["samples"]) == count,
            "Mismatched comparison",
        )
    else:
        require(side == "B", "Select A only for a comparison")
    require(data["schema"] in (1, 2), "Unsupported recording version")
    if data["schema"] == 2:
        table = path.with_suffix(".csv")
        # A legacy latest file has no revision field. Only use its adjacent
        # archive if the full JSON is identical, otherwise it may be stale.
        if path.stem == data["experiment"] and all(
            type(v) is int for v in (data["run_id"], data["tick"])
        ):
            candidate = path.with_name(
                f"{path.stem}-{data['run_id']}-{data['tick']}-{len(data['samples'])}.csv"
            )
            sibling = candidate.with_suffix(".json")
            if (
                sibling.is_file()
                and not sibling.is_symlink()
                and json.loads(load(sibling)) == data
            ):
                table = candidate
        if table.exists():
            require(not table.is_symlink(), "CSV link rejected")
            rows = list(csv.DictReader(io.StringIO(load(table).decode("utf8"))))
            expected = [
                (
                    data["experiment"],
                    data["run_id"],
                    f"{data['run_id']}.{s['seq']}.{j}",
                    s["tick"],
                    name,
                    v,
                    u,
                    "simulation",
                )
                for s in data["samples"]
                for j, (name, v, u) in enumerate(s["readings"])
            ]
            actual = [
                (
                    r["experiment"],
                    int(r["run_id"]),
                    r["sample_id"],
                    int(r["tick"]),
                    r["channel"],
                    float(r["value"]),
                    r["unit"],
                    r["origin"],
                )
                for r in rows
            ]
            require(expected == actual, "CSV differs from recording")
    return str(path), data, paths


def inspect(frame, archive):
    """Cross-check every stored sample and return a separate sparse model
    trace. Missing channels stay missing, including unobserved trial bins."""
    start = frame(0)[0]
    end = start["end"]
    samples = []
    if archive:
        require(
            start["run_id"] == archive["run_id"]
            and start["id"] == archive["experiment"],
            "Wrong run",
        )
        if archive["schema"] == 2:
            require(end == archive["tick"], "Wrong clock")
            samples = archive["samples"]
        else:
            cp = archive["checkpoint"]
            actual = frame(end, probe=True)[0]["readings"]
            require(
                end == cp["tick"]
                and all(
                    abs(y[1] - cp[k]) < 1e-10
                    for y, k in zip(
                        actual, ("theta", "omega", "energy_j", "count"), strict=True
                    )
                ),
                "Checkpoint mismatch",
            )
    grid = {end * i // 24 for i in range(25)}
    points = {s["tick"] for s in samples}
    timeline = {}
    for tick in sorted(grid | points):
        row = frame(tick, probe=True)[0]
        require(
            row["id"] == start["id"]
            and row["run_id"] == start["run_id"]
            and row["end"] == end
            and row["unit"] == start["unit"],
            "Run switched",
        )
        require(all(u and math.isfinite(v) for _, v, u in row["readings"]), "Bad probe")
        timeline[tick] = row
    for s in samples:
        require(
            timeline[s["tick"]]["readings"] == s["readings"],
            "Desktop probe differs from archive",
        )
    return start, timeline, samples


def chart(timeline, samples, channel):
    series = []
    for tick, data in timeline.items():
        for name, v, u in data["readings"]:
            if (name, u) == channel:
                series.append((tick, v))
    marked = {
        s["tick"]
        for s in samples
        if any((k, u) == channel for k, _, u in s["readings"])
    }
    return series, marked


def observe(frame, first, timeline, samples, smoke=False):
    import tkinter as tk
    from tkinter import ttk

    root = tk.Tk()
    if smoke:
        root.withdraw()
    root.title(f"Physics   /   {first['id']}   {first['title']}   ·   只读复演")
    root.configure(bg="#071724")
    screen = tk.Label(root, bg="#071724", fg="#d7f7ff", font=("Microsoft YaHei UI", 16))
    screen.grid(row=0, column=0, sticky="nsew")
    panel = ttk.Frame(root, padding=8)
    panel.grid(row=0, column=1, sticky="nsew")
    ttk.Label(panel, text=f"模拟探针   ·   运行 {first['run_id']}").pack(anchor="w")
    metrics = tk.Listbox(
        panel,
        bg="#102535",
        fg="#7af0db",
        font=("Microsoft YaHei UI", 11),
        width=32,
        height=10,
        exportselection=False,
    )
    metrics.pack(fill="x", pady=6)
    note = ttk.Label(panel, wraplength=300)
    note.pack(anchor="w")
    title = ttk.Label(panel)
    title.pack(anchor="w", pady=6)
    graph = tk.Canvas(panel, width=305, height=170, bg="#081e2b", highlightthickness=0)
    graph.pack()
    ttk.Label(
        panel,
        text="青色为模型复算，金色为已采样本\n选择探针后点击图表定位，缺测处不补点",
    ).pack(anchor="w")
    marks = ttk.Combobox(
        panel,
        state="readonly",
        values=[f"#{s['seq']}   tick {s['tick']}" for s in samples],
    )
    if samples:
        marks.pack(fill="x", pady=8)
        marks.set("跳至已采样本")
    controls = ttk.Frame(root, padding=10)
    controls.grid(row=1, columnspan=2, sticky="ew")
    controls.columnconfigure(3, weight=1)
    clock = ttk.Label(controls, width=34, anchor="e")
    clock.grid(row=0, column=5)
    repeat = tk.BooleanVar(value=False)
    ttk.Checkbutton(controls, text="循环", variable=repeat).grid(row=0, column=4)
    end = first["end"]
    playing = False
    tick = -1
    desired = 0
    active = (first["readings"][0][0], first["readings"][0][2])
    channels = []
    saved = {s["tick"] for s in samples}

    def plot():
        series, marked = chart(timeline, samples, active)
        graph.delete("all")
        title.config(text=f"{active[0]}   /   {active[1]}")
        if not series:
            graph.create_text(150, 80, text="当前通道无记录", fill="white")
            return
        low = min(v for _, v in series)
        high = max(v for _, v in series)

        def xpos(t):
            return 14 + 276 * t / max(end, 1)

        graph.create_line(
            xpos(tick), 20, xpos(tick), 147, fill="#ffffff", tags="cursor"
        )
        for t, y in series:
            x = xpos(t)
            h = 83 if low == high else 140 - 110 * (y - low) / (high - low)
            radius = 5 if t in marked else 2
            graph.create_oval(
                x - radius,
                h - radius,
                x + radius,
                h + radius,
                fill="#ffc754" if t in marked else "#68ecda",
                outline="",
                tags="point",
            )
        graph.create_text(12, 12, anchor="w", text=f"{high:.6g}", fill="white")
        graph.create_text(12, 158, anchor="w", text=f"{low:.6g}", fill="white")
        graph.create_text(290, 158, anchor="e", text=f"tick 0 – {end}", fill="white")

    def select():
        nonlocal active
        if metrics.curselection():
            active = channels[metrics.curselection()[0]]
            plot()

    def jump(x):
        series, _ = chart(timeline, samples, active)
        if series:
            move(min(series, key=lambda p: abs(x - 14 - 276 * p[0] / max(end, 1)))[0])

    metrics.bind("<<ListboxSelect>>", lambda _: select())
    graph.bind("<Button-1>", lambda e: jump(e.x))
    marks.bind("<<ComboboxSelected>>", lambda _: move(samples[marks.current()]["tick"]))

    def run():
        nonlocal playing, desired
        if playing:
            move(tick)
            return
        desired = 0 if tick >= end else max(0, tick)
        playing = True
        toggle.config(text="暂停" if playing else "播放")

    def move(n):
        nonlocal desired, playing
        desired = max(0, min(end, n))
        playing = False
        toggle.config(text="播放")

    toggle = ttk.Button(controls, text="播放", command=run)
    toggle.grid(row=0, column=0)

    def replay():
        nonlocal desired, playing
        desired = 0
        playing = True
        toggle.config(text="暂停")

    restart = ttk.Button(controls, text="重演", command=replay)
    restart.grid(row=0, column=1)
    ttk.Button(controls, text="单步", command=lambda: move(tick + 1)).grid(
        row=0, column=2
    )
    slider = ttk.Scale(
        controls, from_=0, to=max(1, end), command=lambda v: move(round(float(v)))
    )
    slider.grid(row=0, column=3, sticky="ew", padx=8)
    root.bind("<space>", lambda e: run())
    root.bind("<Left>", lambda e: move(tick - 1))
    root.bind("<Right>", lambda e: move(tick + 1))

    def update():
        nonlocal tick, desired, playing
        if desired != tick:
            try:
                data, png = frame(desired)
            except Exception:
                root.destroy()
                raise
            tick = desired
            if png:
                screen.photo = tk.PhotoImage(data=png, format="png")
                screen.config(image=screen.photo, text="")
            else:
                screen.config(
                    image="",
                    text="无图形复算模式"
                    if data["mode"] == "headless"
                    else "图形设备不可用，仍可复算读数",
                )
            metrics.delete(0, "end")
            channels.clear()
            for name, v, u in data["readings"]:
                channels.append((name, u))
                metrics.insert("end", f"{name}   {v:.7g} {u}")
            if active in channels:
                metrics.selection_set(channels.index(active))
            note.config(text=data.get("note", ""))
            unit = "次" if data["unit"] == "trial" else data["unit"]
            clock.config(
                text=f"{'已采' if tick in saved else '复算'}  {tick}/{end}   ·   {data['time']:.6g} {unit}"
            )
            slider.configure(value=tick)
            plot()
        if playing:
            if desired == end:
                if repeat.get() and end:
                    desired = 0
                else:
                    move(end)
            else:
                desired = min(end, desired + max(1, end // 240))
        if not smoke:
            root.after(25, update)

    update()
    if smoke:
        try:
            root.update_idletasks()
            require(
                metrics.size() > 0 and graph.find_withtag("point"),
                "Missing desktop probes",
            )
            if end:
                if metrics.size() > 1:
                    metrics.selection_clear(0, "end")
                    metrics.selection_set(1)
                    # The hidden smoke window has no native pointer target.
                    select()
                    require(
                        active == channels[1] and graph.find_withtag("point"),
                        "Channel switch failed",
                    )
                toggle.invoke()
                update()
                update()
                if playing:
                    toggle.invoke()
                require(tick > 0 and not playing, "Pause failed")
                move(end)
                update()
                require(tick == end, "Seek failed")
                jump(14)
                update()
                require(tick == 0, "Chart selection failed")
                restart.invoke()
                update()
                require(tick == 0 and playing, "Replay failed")
                repeat.set(True)
                desired = end
                update()
                update()
                require(tick == 0 and playing, "Loop failed")
                if samples:
                    marks.current(len(samples) - 1)
                    marks.event_generate("<<ComboboxSelected>>")
                    root.update()
                    update()
                    require(
                        tick == samples[-1]["tick"] and not playing,
                        "Sample seek failed",
                    )
        finally:
            root.destroy()
    else:
        root.mainloop()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", nargs="?", default="MEC-01")
    parser.add_argument("--check", action="store_true")
    parser.add_argument(
        "--check-window", action="store_true", help="Drive hidden Tk controls and exit"
    )
    parser.add_argument(
        "--headless", action="store_true", help="Skip Vulkan device creation"
    )
    parser.add_argument(
        "--side", choices=("A", "B"), default="B", help="Track in an A/B index"
    )
    args = parser.parse_args()
    source, archive, paths = recording(args.source, args.side)
    argv = [build(), source]
    if args.headless:
        argv.append("--headless")
    with (
        ThreadPoolExecutor(1) as pool,
        subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc,
    ):

        def frame(tick, base=False, probe=False):
            try:
                return pool.submit(read, proc, tick, base, probe).result(timeout=15)
            except TimeoutError:
                proc.kill()
                raise

        try:
            start, timeline, samples = inspect(frame, archive)
            if not args.check or args.check_window:
                observe(frame, start, timeline, samples, args.check_window)
                if not args.check_window:
                    return
            tick = samples[-1]["tick"] if samples else start["end"] // 2
            data, image = frame(tick)
            require(
                data["readings"] == timeline[tick]["readings"],
                "Rendered and unrendered probes differ",
            )
            frame(start["end"] // 3)
            again, replayed = frame(tick)
            require(
                data == again and image == replayed,
                "Replay differs at the selected time",
            )
            if args.headless:
                require(not image and data["mode"] == "headless", "Unexpected renderer")
            if data.get("extra_rows"):
                baseline, raster = frame(tick, True)
                if baseline["readings"] != data["readings"] or raster == image:
                    raise ValueError("Inconsistent wave overlay")
                data["cpu_bytes"] = len(raster)
            if frame(0)[0] != start:
                raise ValueError("Unstable replay")
            for path, digest in paths.items():
                require(
                    hashlib.sha256(path.read_bytes()).hexdigest() == digest,
                    "Source changed during replay",
                )
            print(
                json.dumps(
                    {
                        "frame": data,
                        "matched_recording": bool(
                            archive and (samples or archive["schema"] == 1)
                        ),
                        "all_samples": len(samples),
                        "chart_ticks": len(timeline),
                        "repeat_equal": True,
                        "verified_unmodified": len(paths),
                        "checked_window": args.check_window,
                        "side": args.side,
                        "png_sha256": hashlib.sha256(image).hexdigest()
                        if image
                        else None,
                        "rendered": bool(image),
                    }
                )
            )
        finally:
            proc.stdin.close()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=5)


if __name__ == "__main__":
    main()
