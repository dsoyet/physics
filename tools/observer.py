"""Run a read-only desktop observer using the app renderer over anonymous pipes."""

import argparse
import json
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


def read(proc, tick, base=False):
    proc.stdin.write((b"base " if base else b"") + f"{tick}\n".encode())
    proc.stdin.flush()
    line = proc.stdout.readline(1 << 20)
    if not line:
        raise RuntimeError("Observer ended. Please verify the selected recipe.")
    data = json.loads(line)
    n = data["bytes"]
    if not 0 <= n <= 4 << 20 or data["tick"] != tick:
        raise ValueError("Bad frame header")
    image = proc.stdout.read(n)
    if n and (len(image) != n or not image.startswith(b"\x89PNG\r\n\x1a\n")):
        raise ValueError("Bad frame")
    return data, image


def observe(frame):
    import tkinter as tk
    from tkinter import ttk

    first, _ = frame(0)
    root = tk.Tk()
    root.title(f"Physics   /   {first['id']}   {first['title']}   ·   只读复演")
    root.configure(bg="#071724")
    screen = tk.Label(root, bg="#071724", fg="#d7f7ff", font=("Microsoft YaHei UI", 16))
    screen.grid(row=0, column=0, sticky="nsew")
    metrics = tk.Label(
        root,
        bg="#102535",
        fg="#7af0db",
        font=("Microsoft YaHei UI", 11),
        width=28,
        padx=12,
        pady=16,
        anchor="nw",
        justify="left",
    )
    metrics.grid(row=0, column=1, sticky="nsew")
    controls = ttk.Frame(root, padding=10)
    controls.grid(row=1, columnspan=2, sticky="ew")
    controls.columnconfigure(3, weight=1)
    clock = ttk.Label(controls, width=34, anchor="e")
    clock.grid(row=0, column=4)
    end = first["end"]
    playing = False
    tick = -1
    desired = 0

    def run():
        nonlocal playing, desired
        if desired >= end:
            desired = 0
        playing = not playing
        toggle.config(text="暂停" if playing else "播放")

    def move(n):
        nonlocal desired, playing
        desired = max(0, min(end, n))
        playing = False
        toggle.config(text="播放")

    toggle = ttk.Button(controls, text="播放", command=run)
    toggle.grid(row=0, column=0)
    ttk.Button(controls, text="重演", command=lambda: (move(0), run())).grid(
        row=0, column=1
    )
    ttk.Button(controls, text="单步", command=lambda: move(desired + 1)).grid(
        row=0, column=2
    )
    slider = ttk.Scale(
        controls, from_=0, to=max(1, end), command=lambda v: move(round(float(v)))
    )
    slider.grid(row=0, column=3, sticky="ew", padx=8)
    root.bind("<space>", lambda e: run())
    root.bind("<Left>", lambda e: move(desired - 1))
    root.bind("<Right>", lambda e: move(desired + 1))

    def update():
        nonlocal tick, desired, playing
        if desired != tick:
            data, png = frame(desired)
            tick = desired
            if png:
                screen.photo = tk.PhotoImage(data=png, format="png")
                screen.config(image=screen.photo)
            else:
                screen.config(text="图形设备不可用，仍可复算读数")
            msg = f"模拟探针   ·   运行 {data['run_id']}\n\n"
            msg += "\n".join(f"{name}   {v:.6g} {u}" for name, v, u in data["readings"])
            metrics.config(text=msg + "\n\n" + data.get("note", ""))
            clock.config(text=f"{tick}/{end}   ·   {data['time']:.6g} {data['unit']}")
            slider.configure(value=tick)
        if playing:
            if desired == end:
                playing = False
                toggle.config(text="播放")
            else:
                desired = min(end, desired + max(1, end // 240))
        root.after(25, update)

    update()
    root.mainloop()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", nargs="?", default="MEC-01")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    with (
        ThreadPoolExecutor(1) as pool,
        subprocess.Popen(
            [build(), args.source], stdin=subprocess.PIPE, stdout=subprocess.PIPE
        ) as proc,
    ):

        def frame(tick, base=False):
            return pool.submit(read, proc, tick, base).result(timeout=15)

        try:
            if not args.check:
                observe(frame)
                return
            start = frame(0)[0]
            tick = start["end"] // 2
            sample = None
            if Path(args.source).is_file():
                archive = json.loads(Path(args.source).read_bytes())
                if archive["schema"] == 2 and archive["samples"]:
                    sample = archive["samples"][-1]
                    tick = sample["tick"]
            data, image = frame(tick)
            if sample and data["readings"] != sample["readings"]:
                raise ValueError("Desktop probe differs from archive")
            if data.get("extra_rows"):
                baseline, raster = frame(tick, True)
                if baseline["readings"] != data["readings"] or raster == image:
                    raise ValueError("Inconsistent wave overlay")
                data["cpu_bytes"] = len(raster)
            if frame(0)[0] != start:
                raise ValueError("Unstable replay")
            print(
                json.dumps(
                    {
                        "frame": data,
                        "matched_recording": bool(sample),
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
