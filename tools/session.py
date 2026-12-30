"""Serial hardware window. Transport and identity live exclusively in device.py."""

import os
import re
import tempfile
import time
from contextlib import contextmanager
from pathlib import Path

from build import DIST, PKG, certificate, digest

TEST = PKG + ".test"
SHELL = (
    "com.oculus.vrshell",
    "com.oculus.systemux",
    "com.oculus.panelapp.settings",
    "com.oculus.panelapp.launcher",
    "com.oculus.panelapp.library",
    "com.oculus.shellenv",
    "com.oculus.panelapp.home",
)


def available(q, scripted):
    if (
        not q.awake
        or q.level < 12
        or not q.front
        or any(p not in SHELL for p in q.front)
    ):
        raise RuntimeError("device sleeping, battery low or foreground unavailable")
    for pkg in (PKG, TEST):
        if q.shell("pidof", pkg, "||", "true"):
            # The library can keep an empty release process after exit. The
            # separate script APK never replaces, stops or writes to it.
            if scripted and pkg == PKG:
                line = q.shell("pm", "list", "packages", "-U", PKG)
                uid = re.search(
                    r"^package:com\.dsoyet\.physics uid:(\d+)$", line, re.MULTILINE
                )
                if (
                    uid
                    and q.shell("cmd", "activity", "get-uid-state", uid[1])
                    == "19 (CACHED_EMPTY)"
                ):
                    continue
            raise RuntimeError(f"{pkg} already running")


def installed(q, pkg):
    line = q.shell("pm", "path", pkg, "||", "true")
    if not line:
        return None
    if not re.fullmatch(r"package:/[\w=+~./-]+/base\.apk", line):
        raise RuntimeError("unknown installed package layout")
    return line.removeprefix("package:")


def same_file(q, path, apk):
    return q.shell("sha256sum", path).split()[0].lower() == digest(apk)


def install(q, pkg, apk):
    signer = certificate(apk)
    if digest(apk) != apk.with_suffix(".sha256").read_text().split()[0]:
        raise ValueError("APK checksum mismatch")
    path = installed(q, pkg)
    if path:
        if pkg == TEST:
            raise RuntimeError("will not replace existing test package")
        if same_file(q, path, apk):
            print("Already installed", pkg, flush=True)
            return
        with tempfile.TemporaryDirectory(dir=DIST) as folder:
            old = Path(folder) / "base.apk"
            q.adb("pull", path, str(old), timeout=45)
            if signer != certificate(old):
                raise RuntimeError("existing signer mismatch")
    print("Installing", pkg, digest(apk), flush=True)
    result = q.adb("install", *(["-r"] if path else []), str(apk), timeout=90)
    if "Success" not in result or not same_file(q, installed(q, pkg), apk):
        raise RuntimeError("installation not verified")


@contextmanager
def owned(q, pkg, apk):
    # Test package must have been absent, and the installed file must
    # still match our exact build before we stop or uninstall anything.
    try:
        yield
    finally:
        if not q.checked:
            q.probe()
        path = installed(q, pkg)
        if path and same_file(q, path, apk):
            if q.shell("pidof", pkg, "||", "true"):
                q.shell("am", "force-stop", pkg)
            if pkg == TEST:
                print("Test cleanup", q.adb("uninstall", pkg, timeout=45))
                if installed(q, pkg):
                    raise RuntimeError("test package remains")


class MetricError(ValueError):
    pass


def window(q, mode, scene=None, profile=0):
    from scope import labs
    station=labs.index(scene or os.getenv("PHYSICS_SCENE","MEC-01")) if mode=="perf" else 0
    scripted = mode == "script"
    subset = os.getenv("PHYSICS_IDS", "") if scripted else ""
    requested = subset.split(",") if subset else labs
    ids = [i for i in labs if i in requested]
    if not ids or len(ids) != len(requested):
        raise ValueError("unknown or duplicate test ID")
    pkg = TEST if scripted else PKG
    apk = DIST / ("physics-test.apk" if scripted else "physics.apk")
    available(q, scripted)
    if scripted and installed(q, TEST):
        raise RuntimeError("test package already present")
    if mode == "install":
        install(q, pkg, apk)
        return
    out = DIST / (mode + time.strftime("-%Y%m%d-%H%M%S"))
    out.mkdir()
    print(out, flush=True)
    (out / "build.txt").write_text(
        apk.with_suffix(".build").read_text(encoding="utf8").splitlines()[0]
        + " "
        + digest(apk)
        + "\n",
        encoding="utf8",
    )
    if mode=="perf":
        (out/"scenario.txt").write_text(f"{labs[station]} {profile}\n")
        print("DEV03", labs[station], "quality", profile, flush=True)
        # Keep the previous diagnostics of an existing installation locally.
        old_csv=f"/sdcard/Android/data/{pkg}/files/frames.csv"
        if q.shell("test","-f",old_csv,"&&","echo","present","||","true")=="present":
            q.adb("pull",old_csv,str(out/"previous-frames.csv"))
    with owned(q, pkg, apk):
        install(q, pkg, apk)
        stamp = q.shell("date", "+%m-%d_%H:%M:%S.%3N").replace("_", " ")
        launch = ("am", "start", "-W", "-n", pkg + "/android.app.NativeActivity")
        flags = [part for i in ids for part in ("--ez",i,"true")] if subset else []
        print(
            q.shell(*launch, *(flags if scripted or mode=="catalog" else ("--ez", "example", "true","--ei","station",str(station),"--ei","quality",str(profile)))),
            flush=True,
        )
        deadline = time.monotonic() + (125 if scripted else 95)
        resumed = False

        samples = {}

        def logs():
            log = q.adb(
                "logcat", "-d", "-v", "threadtime", "-T", stamp, "Physics:I", "*:S"
            )
            (out / "session.log").write_text(log, encoding="utf8")
            launch_row = re.search(
                r"\d+:\d+:\d+\.\d+\s+(\d+)\s+\d+ I Physics\s*: .*XR launch", log
            )
            if not scripted and launch_row:
                raw = q.adb(
                    "logcat",
                    "-d",
                    "--pid",
                    launch_row[1],
                    "-v",
                    "threadtime",
                    "-T",
                    stamp,
                    "VrApi:I",
                    "*:S",
                )
                for line in raw.splitlines():
                    if "FPS=" in line and "Stale=" in line:
                        samples[line[:18]] = line
                (out / "vrapi.log").write_text(
                    "\n".join(samples.values()), encoding="utf8"
                )
            return log

        if mode == "catalog":
            # Ordinary launch, no extras or simulated input. The owned context
            # stops just this verified process. This does not certify in-app exit.
            until = time.monotonic()+18
            while time.monotonic()<until:
                time.sleep(1)
                log=logs()
                if "panicked" in log or "XR failed" in log:
                    break
                if ("XR launch example=None" in log and "XR first views=2" in log and
                    "DEV01 catalog focused replace=true domains=12 cards=[0, 1, 2, 3, 4, 5, 6, 7] tick=0" in log and
                    q.shell("pidof",pkg,"||","true")):
                    print("Ordinary focused catalog, two views, no automatic experiment",flush=True)
                    return
            raise RuntimeError("unconfirmed cold-start catalog")
        while time.monotonic() < deadline:
            time.sleep(1 if scripted else 3)
            log = logs()
            if any(
                token in log
                for token in (
                    "XR exit",
                    "XR failed",
                    "panicked",
                    "DEV01_SCRIPT failure",
                )
            ):
                break
            if scripted and "DEV01 background attempt Ok(true)" in log and not resumed:
                resumed = True
                time.sleep(1)
                print(q.shell(*launch), flush=True)
            if not q.shell("pidof", pkg, "||", "true"):
                log = logs()
                break
        print(
            "\n".join(
                l
                for l in log.splitlines()
                if re.search(
                    r"DEV0|XR end|XR first|XR exit|XR failed|Session |panicked|period id",
                    l,
                )
            )[-2400:],
            flush=True,
        )
        ends=re.findall(r"XR end nonempty=(\d+) empty=\d+ failed=(\d+) released=(\d+) acquired=(\d+) outstanding=(\d+)",log)
        if not ends or any(int(f) or int(o) or r!=a for n,f,r,a,o in ends) or not any(int(e[0]) for e in ends):
            raise RuntimeError("incomplete or unbalanced XR submissions")
        if (
            "XR exit" not in log
            or "outstanding=0" not in log
            or "failed=0" not in log
            or "XR first views=2" not in log
        ):
            raise RuntimeError("incomplete session. See local session.log")
        if scripted:
            from audit import focus_recovery, projections
            if "DEV01_SCRIPT stage=10" not in log:
                raise RuntimeError("script did not complete")
            # Collect both independent judgements even if one fails. Keep
            # the original log, input journal and per-station comparisons.
            errors = []
            try:
                projections(log, out, ids)
            except Exception as exc:
                errors.append(exc)
            if "MEC-01" not in ids:
                if errors:
                    raise errors[0]
                return
            q.adb(
                "pull",
                f"/sdcard/Android/data/{pkg}/files/runs",
                str(out / "runs"),
                timeout=30,
            )
            try:
                focus_recovery(log, out, resumed)
            except Exception as exc:
                errors.append(exc)
            if errors:
                raise ExceptionGroup("incomplete script evidence", errors)
        else:
            if "DEV03 export failed" in log or f"XR launch example=Some({station})" not in log or "DEV03 result" not in log:
                raise RuntimeError("invalid measurement")
            q.adb(
                "pull",
                f"/sdcard/Android/data/{pkg}/files/frames.csv",
                str(out / "frames.csv"),
            )
            from audit import performance
            if f"DEV03 load station={station} quality={profile} " not in log:
                raise ValueError("unconfirmed scene or profile")
            if profile==3 and "stereo=true" not in log:
                raise MetricError("unsupported multiview")
            if profile in (1,2) and not all(f"Fixed center eye={i} requested={profile} actual={profile}" in log for i in range(2)):
                raise MetricError("unsupported fixed center")
            if station==8 and f"field={str(profile!=4).lower()}" not in log:
                raise ValueError("unexpected grid mode")
            try:
                performance(out,log)
            except ValueError as exc:
                raise MetricError(str(exc)) from exc
