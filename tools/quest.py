import os
import subprocess as sp
import sys
from pathlib import Path


def launch():
    """Re-enter this script only in the synchronous worker of the pinned XR tool."""
    import hashlib
    import tempfile
    import urllib.request

    rev = "815aa071a15a1db4cf6b16393103cc629efc65bb"
    sha = "d6a10cb5473ac3f388fe172486af5e5e979903ef5dc459505f09036c7d7ea837"
    tool = Path("dist") / f"quest-test-{rev}.ps1"
    for path in (Path("../xr/quest-test.ps1"), tool):
        if (
            path.is_file()
            and hashlib.sha256(path.read_bytes().replace(b"\r\n", b"\n")).hexdigest()
            == sha
        ):
            tool = path
            break
    else:
        url = f"https://raw.githubusercontent.com/dsoyet/xr/{rev}/quest-test.ps1"
        with urllib.request.urlopen(url, timeout=20) as response:
            source = response.read()
        if hashlib.sha256(source).hexdigest() != sha:
            raise RuntimeError("XR test tool checksum mismatch")
        tool.parent.mkdir(exist_ok=True)
        with tempfile.NamedTemporaryFile(dir=tool.parent, delete=False) as tmp:
            tmp.write(source)
        Path(tmp.name).replace(tool)
    os.environ["ANDROID_SERIAL"] = os.environ["PHYSICS_ADB_TARGET"]
    worker = (
        "import runpy,sys;sys.path[0]='tools';"
        "runpy.run_path(sys.argv.pop(1),run_name='__quest__')"
    )
    raise SystemExit(
        sp.call(
            [
                "pwsh",
                "-NoProfile",
                "-File",
                str(tool),
                "-Project",
                "Physics",
                "-Executable",
                sys.executable,
                "-c",
                worker,
                *sys.argv,
            ]
        )
    )
