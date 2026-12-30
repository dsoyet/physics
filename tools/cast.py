"""EXT-22 classroom projection of a simulation archive.

task cast -- preview dist/paths/runs/QO-01.json
task cast -- receive 127.0.0.1 PORT
task cast -- check --window

Local only by default. A teacher can explicitly bind a private IPv4 address
on an isolated trusted network. The one-use pairing code is not encryption.
Neither side opens a socket before a specific user action.
"""

import argparse
import ipaddress
import json
import math
import secrets
import socket
import subprocess
import time
from pathlib import Path

from observer import recording, require

OUT = Path("dist/fork-diagram")
LIMIT = 192 * 1024
UNITS = {
    "QO-01": (
        "时延:fs 偏振夹角:rad 阈值读出:1",
        "双光子左:1 符合数:1 双光子右:1 符合率:1",
    ),
    "QM-01": ("标记角:rad 相位:rad 像素:1", "有效制备:1 像素次数:1 左界:mm 右界:mm"),
    "OPT-01": (
        "缝宽:um 缝距:um 波长:nm 屏坐标:mm",
        "点强:1 像素均强:1 像素左界:mm 像素右界:mm",
    ),
}


def validate(frame):
    require(
        set(frame) == {"id", "tick", "controls", "rows", "lines", "points"},
        "字段不允许",
    )
    controls, rows = UNITS[frame["id"]]
    n = frame["tick"]
    require(type(n) is int and 0 <= n <= 16384, "错误时刻")
    if frame["id"] == "QO-01" and n == 0:
        rows = rows.rsplit(" ", 1)[0]

    def number(x):
        return type(x) in (float, int) and math.isfinite(x)

    def vector(v):
        return len(v) == 3 and all(number(x) and abs(x) < 4 for x in v)

    for field, schema in [("controls", controls), ("rows", rows)]:
        for (name, value, unit), expected in zip(
            frame[field], schema.split(), strict=True
        ):
            require([name, unit] == expected.split(":") and number(value), "非公开通道")
    for key, bound in [("lines", 500), ("points", 12)]:
        require(len(frame[key]) <= bound, "图元超量")
        for a, b, c in frame[key]:
            require(vector(a) and type(c) is int and 0 <= c < 2**24, "图元无效")
            require(
                vector(b) if key == "lines" else number(b) and 0 < b < 1, "几何无效"
            )
    return frame


def prepare(source, side):
    path, r, _ = recording(source, side)
    require(r and r.get("experiment") in UNITS, "仅支持两站课和 HOM 的已保存配方")
    p = subprocess.run(
        [
            "cargo",
            "run",
            "--quiet",
            "--locked",
            "-p",
            "app",
            "--example",
            "cast",
            "--",
            path,
        ],
        check=True,
        stdout=subprocess.PIPE,
        timeout=180,
    )
    frames = [validate(json.loads(line)) for line in p.stdout.splitlines()]
    require(frames[0]["tick"] == 0 and frames[-1]["tick"] == r["tick"], "时间轴错误")
    return frames


def address(ip):
    host = ipaddress.IPv4Address(ip)
    require(
        host.is_loopback
        or any(
            host in ipaddress.ip_network(net)
            for net in ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16")
        ),
        "仅限本机或受信任的专用网络",
    )
    return str(host)


class Link:
    """Nonblocking Tk event loop. A slow viewer can drop display frames only."""

    def __init__(self):
        self.peer = self.server = None
        self.code = ""
        self.buf = b""
        self.paired = False
        self.deadline = 0

    def close(self):
        for item in (self.server, self.peer):
            if item:
                item.close()
        self.__init__()

    def start(self, host):
        self.close()
        self.server = socket.socket()
        self.server.bind((address(host), 0))
        self.server.listen(1)
        self.server.setblocking(False)
        self.code = secrets.token_hex(5)
        self.deadline = time.monotonic() + 60
        return self.server.getsockname()[1], self.code

    def join(self, host, port, code):
        self.close()
        require(len(code) == 10 and 0 < port < 65536, "配对信息无效")
        self.peer = socket.create_connection((address(host), port), timeout=2)
        self.peer.sendall(code.encode("ascii") + b"\n")
        self.peer.setblocking(False)
        self.deadline = time.monotonic() + 5

    def send(self, frame):
        if not self.peer:
            if time.monotonic() > self.deadline:
                raise TimeoutError
            try:
                self.peer, addr = self.server.accept()
            except BlockingIOError:
                return
            self.server.close()
            self.server = None
            self.peer.setblocking(False)
            self.deadline = time.monotonic() + 4
            address(addr[0])
        if not self.paired and time.monotonic() > self.deadline:
            raise TimeoutError
        try:
            data = self.peer.recv(32)
        except BlockingIOError:
            data = None
        if data is not None:
            require(data and not self.paired, "断流或接收端尝试发送命令")
            self.buf += data
            require(len(self.buf) <= 11, "未授权")
            if b"\n" in self.buf:
                require(
                    secrets.compare_digest(self.buf, self.code.encode() + b"\n"),
                    "配对失败",
                )
                self.paired = True
                self.buf = b""
                self.code = ""
        if not self.paired:
            return
        if not self.buf:
            self.buf = (
                json.dumps(validate(frame), separators=(",", ":")).encode() + b"\n"
            )
            require(len(self.buf) < LIMIT, "帧过长")
        try:
            self.buf = self.buf[self.peer.send(self.buf) :]
        except BlockingIOError:
            pass

    def receive(self):
        if time.monotonic() > self.deadline:
            raise TimeoutError
        try:
            packet = self.peer.recv(65536)
        except BlockingIOError:
            return None
        require(packet, "已结束")
        self.buf += packet
        *lines, self.buf = self.buf.split(b"\n")
        require(
            len(self.buf) < LIMIT and all(len(line) < LIMIT for line in lines), "超长"
        )
        if lines:
            self.deadline = time.monotonic() + 5
            return validate(json.loads(lines[-1]))
        return None


def draw(canvas, f):
    canvas.delete("all")

    def text(x, y, label, size=12, col="#ebf7ff"):
        canvas.create_text(
            x, y, text=label, font=("Microsoft YaHei UI", size), anchor="w", fill=col
        )

    def xy(p):
        x, y, z = p
        return 441 + 420 * x, 206 - 296 * (y + 0.28 * z)

    text(22, 24, f"{f['id']}   /   模拟回放     第 {f['tick']} 步", 13, "#70e4d2")
    text(22, 53, "     ".join(f"{k} {v:.5g} {u}" for k, v, u in f["controls"]))
    for a, b, c in f["lines"]:
        canvas.create_line(*xy(a), *xy(b), fill=f"#{c:06x}", width=2)
    for a, r, c in f["points"]:
        x, y = xy(a)
        d = 400 * r
        canvas.create_oval(x - d, y - d, x + d, y + d, fill=f"#{c:06x}", outline="")
    for j, (k, v, u) in enumerate(f["rows"]):
        x, y = 12 + j * 218, 355
        canvas.create_rectangle(x, y, x + 204, y + 103, fill="#15283c", outline="")
        text(x + 11, y + 25, k, 12, "#a7bed0")
        text(x + 11, y + 67, f"{v:.6g} {u}", 18)


def window(host, frames=None, port=0):
    import tkinter as tk

    root = tk.Tk()
    root.title("Physics　固定旁观视图")
    role = "预览" if frames else "只读接收"
    title = "仅共享已保存的模拟仪表与公开图元。限隔离可信网络，明文传输。"
    status = tk.StringVar(value=f"{role}　{title}")
    tk.Label(root, textvariable=status, font=("Microsoft YaHei UI", 11)).pack(pady=6)
    canvas = tk.Canvas(root, bg="#091524", width=880, height=470)
    canvas.pack()
    bar = tk.Frame(root)
    bar.pack(pady=5)
    link = Link()
    cursor = 0
    playing = False

    def stop():
        link.close()
        if not frames:
            canvas.delete("all")
        status.set(f"{role}　共享已停止。{title}")

    def start():
        try:
            if frames:
                n, code = link.start(host)
                status.set(
                    f"等待教师连接　{host}   端口 {n}    一次性配对码 {code}    60 秒内有效"
                )
            else:
                link.join(host, port, entry.get().strip())
                entry.delete(0, "end")
                status.set("正在等待公开视图")
        except (OSError, ValueError):
            stop()
            status.set("连接失败，已停止共享。")

    if frames:

        def scrub(n):
            nonlocal cursor
            cursor = int(n)
            draw(canvas, frames[cursor])

        def play():
            nonlocal playing
            playing = not playing

        slider = tk.Scale(
            bar,
            orient="horizontal",
            length=390,
            from_=0,
            to=len(frames) - 1,
            command=scrub,
            showvalue=False,
        )
        slider.pack(side="left")
        tk.Button(bar, text="播放 / 暂停", command=play).pack(side="left")
        scrub(0)
    else:
        tk.Label(bar, text="输入一次性配对码").pack(side="left")
        entry = tk.Entry(bar, show="•")
        entry.pack(side="left")
    tk.Button(bar, text="开始共享" if frames else "只读连接", command=start).pack(
        side="left"
    )
    tk.Button(bar, text="停止", command=stop).pack(side="left")

    def cycle():
        if playing and frames:
            slider.set((cursor + 1) % len(frames))
        if link.server or link.peer:
            try:
                if frames:
                    link.send(frames[cursor])
                    if link.paired:
                        status.set("共享中　" + title)
                else:
                    f = link.receive()
                    if f:
                        draw(canvas, f)
                        status.set("只读旁观　公开设备与读数")
            except (
                OSError,
                ValueError,
                TypeError,
                KeyError,
                RecursionError,
                OverflowError,
            ):
                stop()
                status.set("断流。已停止共享，本地复盘不受影响。")
        root.after(100, cycle)

    root.protocol("WM_DELETE_WINDOW", lambda: (stop(), root.destroy()))
    cycle()
    root.mainloop()


def check(window_test):
    root = None
    if window_test:
        import tkinter as tk

        root = tk.Tk()
        root.withdraw()
        canvas = tk.Canvas(root, width=880, height=470)
    results = {}
    for code in UNITS:
        frames = prepare(f"dist/paths/runs/{code}.json", "B")
        a, b = Link(), Link()
        require(not a.server and not a.peer, "默认已联网")
        host = "127.0.0.1"

        def join(a=a, b=b, host=host):
            n, token = a.start(host)
            b.join(host, n, token)

        def received(frame, a=a, b=b):
            a.send(frame)
            until = time.monotonic() + 2
            while time.monotonic() < until:
                item = b.receive()
                if item:
                    return item
                time.sleep(0.002)
                if not a.paired or a.buf:
                    a.send(frame)
            raise TimeoutError

        join()
        for f in [frames[0], frames[len(frames) // 2], frames[-1]]:
            g = received(f)
            require(g == f, "投屏读数不一致")
            if root:
                draw(canvas, g)
                require(
                    len(canvas.find_all()) >= len(f["lines"]) + 3 * len(f["rows"]),
                    "漏绘",
                )
        b.peer.sendall(b"set 0 10\n")
        try:
            a.send(frames[-1])
        except ValueError:
            a.close()
        else:
            raise AssertionError("接收端发回控制")
        b.close()
        join()
        require(received(frames[0]) == frames[0], "重连")
        b.close()
        try:
            a.send(frames[1])
        except (ValueError, OSError):
            a.close()
        else:
            raise AssertionError("断流未识别")
        for excluded in ("room", "voice", "identity", "seed", "predictions", "answers"):
            try:
                validate({**frames[1], excluded: "private"})
            except ValueError:
                continue
            raise AssertionError("禁用字段泄露")
        results[code] = {
            "frames": len(frames),
            "tick": frames[-1]["tick"],
            "rows": frames[-1]["rows"],
            "after_disconnect_local_tick": frames[1]["tick"],
            "checks": [
                "preview",
                "three_frames",
                "read_only",
                "rejoin",
                "disconnected",
                "six_exclusions",
            ],
        }
    if root:
        root.destroy()
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "cast.json").write_text(
        json.dumps(
            {
                "scope": "主机 TCP 回环，模拟配方复盘，不含头显或真实教室",
                "window": window_test,
                "results": results,
            },
            ensure_ascii=False,
            indent=2,
        )
        + "\n",
        "utf8",
    )
    print(results)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    sub = cli.add_subparsers(dest="action", required=True)
    prev = sub.add_parser("preview")
    prev.add_argument("recipe")
    prev.add_argument("--side", choices=["A", "B"], default="B")
    prev.add_argument("--bind", default="127.0.0.1")
    read = sub.add_parser("receive")
    read.add_argument("host")
    read.add_argument("port", type=int)
    sub.add_parser("check").add_argument("--window", action="store_true")
    args = cli.parse_args()
    if args.action == "preview":
        window(address(args.bind), prepare(args.recipe, args.side))
    elif args.action == "receive":
        window(address(args.host), port=args.port)
    else:
        check(args.window)


if __name__ == "__main__":
    main()
