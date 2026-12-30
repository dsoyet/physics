# /// script
# dependencies = ["pillow==13.0.0"]
# ///
"""Only device gateway. No system image capture, wake commands or global settings."""

import io
import ipaddress
import os
import re
import subprocess as sp
import sys
import time
from pathlib import Path

from PIL import Image

PKG = "com.dsoyet.physics"
TEST = PKG + ".test"
DIST = Path("dist")
BUDGET = DIST / "connection-attempts"
IDENTITY = ("Quest 3", "eureka", "Oculus")


def app_frame(data):
    # Only accepts in-process offscreen exports, never falls back to a device command.
    with Image.open(io.BytesIO(data), formats=["PNG"]) as img:
        if img.width * img.height > 10_000_000:
            raise ValueError("oversize")
        img.load()
        low, high = img.convert("L").getextrema()
        if high - low < 64:
            raise ValueError("blank")


def command(*args, timeout=12):
    return sp.check_output(
        args,
        timeout=timeout,
        stderr=sp.PIPE,
        text=True,
        encoding="utf8",
        errors="replace",
    ).strip()


class Quest:
    def __init__(self, address, run=command, sleep=time.sleep, ledger=BUDGET):
        host, port = address.rsplit(":", 1)
        if not ipaddress.IPv4Address(host).is_private or port != "5555":
            raise ValueError("Set PHYSICS_ADB_TARGET to authorized Wi-Fi endpoint")
        self.address, self.run, self.sleep, self.ledger = address, run, sleep, ledger
        self.checked = False

    def _adb(self, *args, timeout=12):
        return self.run("adb", "-s", self.address, *args, timeout=timeout)

    def online(self):
        for row in self.run("adb", "devices", "-l").splitlines():
            fields = row.split()
            if fields[:1] == [self.address]:
                if fields[1] == "offline":
                    return False
                if (
                    fields[1] != "device"
                    or "model:Quest_3" not in fields
                    or "device:eureka" not in fields
                ):
                    raise RuntimeError("unauthorized or unexpected endpoint")
                return True
        return False

    def check(self):
        self.checked = False
        for delay in (0, 2, 5, None):
            if self.online():
                actual = tuple(
                    self._adb("shell", "getprop", "ro.product." + prop)
                    for prop in ("model", "device", "manufacturer")
                )
                if actual != IDENTITY:
                    raise RuntimeError("identity mismatch")
                self.checked = True
                return
            n = int(self.ledger.read_text()) if self.ledger.exists() else 0
            if delay is None or n >= 9:
                raise ConnectionError("target offline")
            self.sleep(delay)
            self.ledger.write_text(str(n + 1))
            try:
                self.run("adb", "connect", self.address, timeout=8)
            except (sp.CalledProcessError, sp.TimeoutExpired):
                pass

    def adb(self, *args, timeout=12):
        if not self.checked:
            raise RuntimeError("unchecked target")
        try:
            return self._adb(*args, timeout=timeout)
        except (sp.CalledProcessError, sp.TimeoutExpired):
            self.checked = False
            raise

    def shell(self, *args):
        return self.adb("shell", *args)

    def probe(self):
        self.check()
        power = self.shell("dumpsys", "power")
        battery = self.shell("dumpsys", "battery")
        self.awake = "mWakefulness=Awake" in power
        self.level = int(re.search(r"level: (\d+)", battery)[1])
        self.packages = set(self.shell("pm", "list", "packages", PKG).splitlines())
        focus = self.shell(
            "dumpsys", "window", "|", "grep", "mCurrentFocus", "||", "true"
        )
        self.front = re.findall(r" ([\w.]+)/", focus)
        print(
            "Quest 3 verified. Awake",
            self.awake,
            "Battery",
            self.level,
            "Packages",
            sorted(self.packages),
            "Focus",
            self.front,
            "Android",
            self.shell("getprop", "ro.build.version.release"),
            "Operator-enabled",
            self.shell("getprop", "debug.oculus.experimentalEnabled") == "1",
            flush=True,
        )


def offline():
    import tempfile

    with tempfile.TemporaryDirectory(dir=DIST) as tmp:
        ledger = Path(tmp) / "budget"
        target = "192.0.2.9:5555"
        good = target + " device model:Quest_3 device:eureka"
        other = "phone device model:Phone device:p"
        calls = []

        def fake(*args, **kw):
            calls.append(args)
            if args == ("adb", "devices", "-l"):
                return next(rows)
            if args == ("adb", "connect", target):
                assert kw == {"timeout": 8}
                return ""
            assert args[:5] == ("adb", "-s", target, "shell", "getprop")
            return next(props)

        q = Quest(target, fake, lambda _: None, ledger)
        for row in ("", other, good.replace("Quest_3", "Phone"), good):
            rows, props = iter([row] * 4), iter(["Quest 3", "eureka", "wrong"])
            try:
                q.check()
                raise AssertionError("unexpected admission")
            except (ConnectionError, RuntimeError):
                assert not q.checked
        rows, props = iter([target + " offline", other + "\n" + good]), iter(IDENTITY)
        q.check()
        assert q.checked and ledger.read_text() == "7"
        size = len(calls)
        for data in (b"", b"\x89PNG\r\n\x1a\n"):
            try:
                app_frame(data)
                raise AssertionError("accepted invalid image")
            except OSError:
                pass
        assert len(calls) == size
        from session import digest, owned

        apk = Path(tmp) / "test.apk"
        apk.write_bytes(b"synthetic")
        actions = [
            (("shell", "pm", "path", TEST, "||", "true"), "package:/app/base.apk"),
            (("shell", "sha256sum", "/app/base.apk"), digest(apk)),
            (("shell", "pidof", TEST, "||", "true"), "42"),
            (("shell", "am", "force-stop", TEST), ""),
            (("uninstall", TEST), "Success"),
            (("shell", "pm", "path", TEST, "||", "true"), ""),
        ]

        def cleanup(*args, **kw):
            cmd, result = actions.pop(0)
            assert args == ("adb", "-s", target, *cmd)
            calls.append(args)
            return result

        q.run = cleanup
        try:
            with owned(q, TEST, apk):
                raise TimeoutError("simulated crash")
        except TimeoutError:
            pass
        assert not actions
        print(
            "offline guard OK",
            len(calls),
            "commands including crash cleanup, no capture or forwards",
        )


if __name__ == "__main__":
    offline()
    mode = sys.argv[1]
    if mode == "frames":
        for name in ("ready", "gate", "comparison"):
            app_frame((DIST / "frames" / (name + ".png")).read_bytes())
    elif mode == "probe":
        Quest(os.environ["PHYSICS_ADB_TARGET"]).probe()
    elif mode != "offline":
        from quest import launch

        sys.stdout.flush()
        launch()

elif __name__ == "__quest__":
    mode = sys.argv[1]
    q = Quest(os.environ["PHYSICS_ADB_TARGET"], ledger=DIST / "q04-connection-attempts")
    q.probe()
    from session import window, MetricError

    if mode in ("verify","perf") and os.getenv("PHYSICS_SCENES"):
        from scope import labs
        plan = []
        for word in os.environ["PHYSICS_SCENES"].split(","):
            name, _, profile = word.partition("/")
            item = name, int(profile or "0")
            if name not in labs or item in plan or item[1] not in range(5):
                raise ValueError("invalid or duplicate scene")
            plan.append(item)
        if mode == "verify":
            window(q,"script")
        if mode=="verify":
            time.sleep(2)
            q.probe()
            window(q,"catalog")
        failures = []
        for j, (scene, profile) in enumerate(plan):
            if j or mode == "verify":
                time.sleep(2)
                q.probe()
            try:
                window(q, "perf", scene, profile)
            except MetricError as error:
                # Keep separate metric verdicts. Never ignore a transport,
                # installation, process, ownership or identity failure.
                failures.append(error)
                print("DEV03", scene, profile, error, flush=True)
        if failures:
            raise ExceptionGroup("DEV03 metric gates", failures)
        raise SystemExit(0)
    for name in ["script", "perf"] if mode == "verify" else [mode]:
        if name not in ("script", "perf", "install","catalog"):
            raise ValueError(name)
        if name == "perf" and mode == "verify":
            time.sleep(2)
            q.probe()
        window(q, name)
