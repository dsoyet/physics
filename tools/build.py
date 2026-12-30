"""Rebuild the pinned XR adapter and sign the app with its own local identity."""

import hashlib
import os
import re
import secrets
import subprocess as sp
import sys
from pathlib import Path
from zipfile import ZipFile

DIST = Path("dist")
XR = DIST / "xr"
REV = "eb0d57b61a2520b2a01fd1f6486e852eb61a1106"
PATCH = Path("patches/xr.patch").resolve()
AAR = DIST / "loader.aar"
SDK = Path(os.environ["ANDROID_HOME"])
BT = SDK / "build-tools/36.0.0"
SIGN = ("java", "-jar", BT / "lib/apksigner.jar")
PKG = "com.dsoyet.physics"


def run(*cmd, timeout=120, **kw):
    return sp.run(cmd, check=True, timeout=timeout, **kw)


def read(*cmd):
    return run(*cmd, stdout=sp.PIPE).stdout.decode("utf8", errors="replace").strip()


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def prepare():
    DIST.mkdir(exist_ok=True)
    if not XR.exists():
        run(
            "git",
            "clone",
            "--no-checkout",
            os.environ.get("PHYSICS_XR_SOURCE", "https://github.com/dsoyet/xr.git"),
            XR,
        )
        run("git", "-C", XR, "-c", "core.autocrlf=false", "checkout", "--detach", REV)
    git = ("git", "-C", XR, "-c", "core.autocrlf=false")
    if read(*git, "rev-parse", "HEAD") != REV:
        raise ValueError("unexpected XR revision")
    # Check the entire tracked diff, including unrelated local edits.
    if not read(*git, "status", "--porcelain", "-uno"):
        run(*git, "apply", PATCH)
    if (
        run(*git, "diff", "--binary", "HEAD", stdout=sp.PIPE).stdout
        != PATCH.read_bytes()
    ):
        raise ValueError("unexpected XR changes. Move dist/xr aside and retry")
    if not AAR.exists():
        run(
            "curl.exe",
            "-fsSL",
            "--retry",
            "2",
            "https://repo.maven.apache.org/maven2/org/khronos/openxr/openxr_loader_for_android/1.1.67/openxr_loader_for_android-1.1.67.aar",
            "-o",
            AAR,
        )
    if (
        digest(AAR)
        != "0922d6c2ab25191437cc67658e853abae85d4e7e8987730b2f334e8053ba712e"
    ):
        raise ValueError("loader hash mismatch")
    run("uv", "run", "tools/font.py")


def signing_key():
    folder = Path(os.environ["LOCALAPPDATA"]) / "Physics/signing"
    folder.mkdir(parents=True, exist_ok=True)
    key, password = folder / "physics.p12", folder / "password"
    if not key.exists() and not password.exists():
        password.write_text(secrets.token_urlsafe(36))
        run(
            "keytool",
            "-genkeypair",
            "-storetype",
            "PKCS12",
            "-keystore",
            key,
            "-storepass:file",
            password,
            "-alias",
            "physics",
            "-keyalg",
            "RSA",
            "-keysize",
            "3072",
            "-validity",
            "10000",
            "-dname",
            "CN=Physics Local",
        )
    return key, password


def certificate(apk):
    details = read(*SIGN, "verify", "--print-certs", apk)
    return re.search(r"certificate SHA-256 digest: (\w+)", details)[1]


def voice_dex():
    """Compile only the enhanced NativeActivity and its recognizer listener."""
    from tempfile import TemporaryDirectory
    api = SDK / "platforms/android-36/android.jar"
    with TemporaryDirectory(dir=DIST) as scratch:
        root = Path(scratch)
        run("javac", "-encoding", "UTF-8", "--release", "11", "-cp", api,
            "-d", root, "app/src/speech/VoiceActivity.java")
        run("java", "-cp", BT / "lib/d8.jar", "com.android.tools.r8.D8",
            "--lib", api, "--min-api", "29", "--output", root,
            *sorted(root.rglob("*.class")))
        return (root / "classes.dex").read_bytes()


def build(scripted, enhanced=False):
    from scope import check, labs
    check()
    triple = "aarch64-linux-android"
    clang = (
        Path(os.environ["ANDROID_NDK_HOME"])
        / "toolchains/llvm/prebuilt/windows-x86_64/bin"
    )
    os.environ["CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"] = str(
        clang / (triple + "29-clang.cmd")
    )
    flags = ["--features", "scripted" if scripted else "enhanced"] if scripted or enhanced else []
    run(
        "cargo",
        "build",
        "--locked",
        "--release",
        "--target",
        triple,
        "-p",
        "app",
        *flags,
        timeout=1800,
    )
    lib = (
        Path(os.getenv("CARGO_TARGET_DIR", "target")) / triple / "release/libphysics.so"
    )
    if (b"DEV01_SCRIPT" in lib.read_bytes()) != scripted:
        raise ValueError("unexpected input adapter")
    pkg = PKG + (".test" if scripted else ".plus" if enhanced else "")
    apk = DIST / ("physics-test.apk" if scripted else "physics-plus.apk" if enhanced else "physics.apk")
    manifest = Path("AndroidManifest.xml")
    extra = {"android.permission.INTERNET","com.oculus.permission.HAND_TRACKING"} if enhanced else set()
    if scripted or enhanced:
        xml = manifest.read_text(encoding="utf8")
        if enhanced:
            extra.add("android.permission.RECORD_AUDIO")
            xml = (xml.replace('android:hasCode="false"', 'android:hasCode="true"')
                   .replace("android.app.NativeActivity", ".VoiceActivity")
                   .replace("<queries>", '<uses-permission android:name="android.permission.RECORD_AUDIO"/>\n    <queries><intent><action android:name="android.speech.RecognitionService"/></intent>'))
            xml=xml.replace("<queries>", '<uses-permission android:name="android.permission.INTERNET"/><uses-permission android:name="com.oculus.permission.HAND_TRACKING"/><uses-feature android:name="oculus.software.handtracking" android:required="false"/><uses-feature android:name="com.oculus.feature.PASSTHROUGH" android:required="false"/>\n    <queries>')
        manifest = DIST / "AndroidManifest.xml"
        manifest.write_text(
            xml.replace(PKG, pkg).replace("Physics ", "Physics Test " if scripted else "Physics Plus "), encoding="utf8"
        )
    base, aligned = DIST / "base.apk", DIST / "aligned.apk"
    run(
        BT / "aapt2.exe",
        "link",
        "-I",
        SDK / "platforms/android-36/android.jar",
        "--manifest",
        manifest,
        "-o",
        base,
    )
    abi = "lib/arm64-v8a/"
    with ZipFile(base, "a") as out, ZipFile(AAR) as loader:
        if enhanced:
            out.writestr("classes.dex", voice_dex())
        out.write(lib, abi + "libphysics.so")
        out.writestr(
            abi + "libopenxr_loader.so",
            loader.read("jni/arm64-v8a/libopenxr_loader.so"),
        )
        out.writestr("META-INF/LICENSE", loader.read("META-INF/LICENSE"))
        out.write(DIST / "OFL.txt", "assets/OFL.txt")
        binary = lib.read_bytes()
        if any(i.encode() not in binary for i in labs):
            raise ValueError("compiled catalog missing entries")
        out.writestr("assets/catalog.txt", "\n".join(labs))
    run(BT / "zipalign.exe", "-f", "4", base, aligned)
    key, password = signing_key()
    run(
        *SIGN,
        "sign",
        "--ks",
        key,
        "--ks-pass",
        "file:" + str(password),
        "--out",
        apk,
        aligned,
    )
    run(BT / "zipalign.exe", "-c", "4", apk)
    info = read(BT / "aapt2.exe", "dump", "badging", apk)
    permissions = re.findall("uses-permission: name='([^']+)'", info)
    if (
        f"package: name='{pkg}'" not in info
        or "native-code: 'arm64-v8a'" not in info
        or "application-debuggable" in info
        or set(permissions)
        != {
            "org.khronos.openxr.permission.OPENXR",
            "org.khronos.openxr.permission.OPENXR_SYSTEM",
            *extra,
        }
    ):
        raise ValueError(info)
    with ZipFile(apk) as z:
        if sorted(n for n in z.namelist() if n.endswith(".so")) != [
            abi + "libopenxr_loader.so",
            abi + "libphysics.so",
        ]:
            raise ValueError("unexpected native library")
    print(pkg, "verified signer", certificate(apk))
    evidence = digest(apk) + "  " + apk.name
    print(evidence)
    apk.with_suffix(".sha256").write_text(evidence + "\n")
    apk.with_suffix(".build").write_text(
        read("git", "rev-parse", "HEAD") + "\n" + info, encoding="utf8"
    )


if __name__ == "__main__":
    prepare()
    if sys.argv[1] != "prepare":
        build(sys.argv[1] == "scripted", sys.argv[1] == "enhanced")
