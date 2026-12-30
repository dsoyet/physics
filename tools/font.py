# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow==13.0.0"]
# ///
"""Build the Physics glyph atlas. Source and derivative under SIL OFL 1.1."""

from hashlib import sha256
from pathlib import Path
from shutil import which
from subprocess import run

from PIL import Image, ImageDraw, ImageFont

OUT = Path("dist")
BASE = "https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/"


def save(path: Path, data: bytes):
    if not path.exists() or path.read_bytes() != data:
        path.write_bytes(data)


def asset(name, url, digest):
    path = OUT / name
    if not path.exists():
        run(
            [
                which("curl.exe") or "curl",
                "-fsSL",
                "--retry",
                "2",
                "--max-time",
                "90",
                BASE + url,
                "-o",
                str(path),
            ],
            check=True,
            timeout=300,
        )
    if sha256(path.read_bytes()).hexdigest() != digest:
        raise ValueError(f"Invalid {path}, remove and retry")
    return path


def main():
    OUT.mkdir(exist_ok=True)
    otf = asset(
        "Noto.otf",
        "Sans/OTF/SimplifiedChinese/NotoSansCJKsc-Medium.otf",
        "ca094f6b0001fb048ca39ddd797a0cdb0179e1e55c6561e111c49c3e6a61d7b7",
    )
    license_file = asset(
        "font-license",
        "LICENSE",
        "6a73f9541c2de74158c0e7cf6b0a58ef774f5a780bf191f2d7ec9cc53efe2bf2",
    )
    save(
        OUT / "OFL.txt",
        (
            "Physics glyph atlas derived from Noto Sans CJK SC Medium 2.004\n"
            "© 2014-2021 Adobe (http://www.adobe.com/).\n"
        ).encode()
        + license_file.read_bytes(),
    )
    chars = set(map(chr, range(32, 127)))
    for folder in ["view/src", "app/src", "model/src"]:
        for path in Path(folder).rglob("*"):
            if path.suffix not in (".rs",".java"):
                continue
            chars.update(c for c in path.read_text(encoding="utf8") if ord(c) >= 128)
    font = ImageFont.truetype(otf, 40)
    table = bytearray()
    atlas = Image.new("L", (48 * 32, 48 * ((len(chars) + 31) // 32)))
    draw = ImageDraw.Draw(atlas)
    for i, c in enumerate(sorted(chars)):
        # Each glyph has a common baseline and independent advance.
        width = round(font.getlength(c))
        table += ord(c).to_bytes(4, "little") + bytes([width])
        draw.text(
            (i % 32 * 48 + 24, i // 32 * 48 + 39), c, anchor="ms", font=font, fill=255
        )
    save(OUT / "font.bin", table)
    save(OUT / "font.r8", atlas.tobytes())
    print(f"Physics atlas {len(chars)} glyphs")


if __name__ == "__main__":
    main()
