# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow==13.0.0"]
# ///
"""Isolated synthetic contract tests. No product receipts or scene files are used."""

import tempfile
import unittest
import zipfile
from math import radians
from pathlib import Path
from shutil import copyfile

from PIL import Image
from quality import DEVICE, MINIMUM, batch, report
from quality_frames import read, seal, sha, write
from quality_scope import COLS, DIMENSIONS, FRAMES, freeze
from scope import labs

KEY = "MEC-01"
REV = "fixture-only"


def build(root, suffix):
    p = root / "packages" / f"physics{suffix}.apk"
    p.parent.mkdir(exist_ok=True)
    with zipfile.ZipFile(p, "w") as archive:
        archive.writestr("assets/catalog.txt", "\n".join(labs))
    digest = sha(p)
    p.with_suffix(".build").write_text(
        f"{REV}\npackage: name='com.dsoyet.physics{suffix.replace('-', '.')}'\n", "utf8"
    )
    p.with_suffix(".sha256").write_text(digest, "utf8")
    return digest


def tour(root):
    rows = []
    for k in labs:
        readings = [["test", 1, "s"]]
        rows.append(
            {
                "id": k,
                "revision": REV,
                "input": "host ray",
                "events": ["test"],
                "returned": True,
                "states": [
                    {"params": [0.0]},
                    {
                        "params": [1.0],
                        "tick": 900 if k in {"WAV-05", "REL-03"} else 300,
                        "readings": readings,
                    },
                ],
                "recipe": {
                    "experiment": k,
                    "params": [1.0],
                    "clock": [4.0, 1200, "s"],
                    "tick": 900 if k in {"WAV-05", "REL-03"} else 300,
                    "samples": [{"readings": readings}],
                },
            }
        )
    (root / "tour").mkdir()
    write(root / "tour/audit.json", rows)


class SampleLink(unittest.TestCase):
    def test_explicit_ab_pair_requires_both_matching_channels_and_units(self):
        from quality_alignment import contrast_mention

        a = [("基频", 0.5, "Hz")]
        b = [("基频", 1.0, "Hz")]
        note = "第 1 组 0.5 s 基频 A 0.5、B 1 Hz"
        self.assertEqual(contrast_mention(note, a, b), list(b[0]))
        for fragment, replacement in (
            ("Hz", "s"),
            ("B 1", "B 1.2"),
            ("A 0.5", "A 0.4"),
            ("基频", "频差"),
        ):
            self.assertIsNone(
                contrast_mention(note.replace(fragment, replacement), a, b)
            )
        self.assertIsNone(contrast_mention(note, b, a))

    def test_capture_is_not_a_preview_or_stale_meter(self):
        from quality_alignment import verified_capture

        row = {"tick": 240, "seq": 1, "readings": [["速度", 2.0, "m/s"]]}
        frame = {**row, "preview": False, "measurement": row}
        self.assertTrue(verified_capture(frame))
        for change in (
            {"tick": 241},
            {"readings": [["速度", 2.01, "m/s"]]},
            {"readings": [["速度", 2.0, "m"]]},
            {"measurement": None},
            {"preview": True},
        ):
            self.assertFalse(verified_capture({**frame, **change}))


class Contract(unittest.TestCase):
    def setUp(self):
        run = tempfile.TemporaryDirectory()
        self.addCleanup(run.cleanup)
        self.root = root = Path(run.name)
        tour(root)
        build(root, "")
        apk = build(root, "-test")
        folder = root / KEY
        folder.mkdir()
        self.folder = folder
        self.manifest = folder / "manifest.json"
        frames = []
        for i, name in enumerate(FRAMES):
            # Tiny diagnostic pixels for the decoder. Never written to a run directory.
            image = Image.new("RGB", (2, 1))
            image.putpixel((1, 0), (127, i, 0))
            image.save(folder / name)
            stage, eye = name[:-4].split("-")
            frames.append(
                {
                    "id": KEY,
                    "stage": stage,
                    "eye": eye,
                    "file": name,
                    "run": 1,
                    "action": "fixture",
                    "tick": {"before": 0, "middle": 5, "after": 10}.get(stage, 6),
                    "readings": [["period", 2.007022, "s"]],
                }
            )
        write(
            self.manifest,
            {
                "id": KEY,
                "revision": REV,
                "source": "host",
                "camera": {"size": [2, 1]},
                "input": "fixture",
                "frames": frames,
            },
        )
        digest = seal(folder, REV, KEY, {})
        self.review = root / f"{REV[:7]}-{KEY}.md"
        self.review.write_text(
            f"ISOLATED CONTRACT FIXTURE /root/review {KEY} {REV} {digest} 2000-01-01 view_image\n"
            + " ".join(FRAMES)
            + "\n"
            + "\n".join(f"{d} | 相当 | fixture" for d in DIMENSIONS),
            "utf8",
        )
        spec = freeze()["labs"][KEY]
        obs = {}
        for fields in [*spec.values(), *MINIMUM.values(), DEVICE]:
            for name in fields:
                obs[name] = {
                    "source": "fixture",
                    "reference": "fixture",
                    "actual": name,
                    "expected": name,
                }
        targets = {e: [0, 0, 0.3, 1] for e in "LR"}
        obs["route"].update(
            actual=KEY, expected=KEY, card=targets, **{"return": targets}
        )
        for name in ("science", "sample", "device.measure"):
            obs[name].update(
                run=1,
                tick=6,
                channel="period",
                unit="s",
                actual=2.007022,
                expected=2.007022,
                tolerance=0.005 * 2.007022,
            )
        for name in DEVICE:
            obs[name].update(
                source="quest-test", apk_sha256=apk, run=1, tick=6, event="test"
            )
        obs["device.load"].update(actual=KEY, expected=KEY)
        obs["device.stereo"].update(actual=2, expected=2, unit="eyes", tolerance=0)
        self.check = root / "checks" / f"{KEY}.json"
        self.check.parent.mkdir()
        write(
            self.check,
            {
                "id": KEY,
                "revision": REV,
                "command": "test",
                "input": "fixture",
                "observations": obs,
            },
        )

    def score(self):
        return report(self.root, REV, {}, self.root)

    def test_intersection(self):
        status = self.score()
        for key in ["full", "visual", "reviewed", "minimum", "device", *COLS]:
            self.assertEqual(status["groups"][key], [KEY], key)
        self.assertEqual(len(status["remaining"]["full"]), 95)
        rows = list(status["labs"].values())
        with self.assertRaisesRegex(ValueError, "duplicate"):
            batch(rows + [rows[0]])
        self.review.write_text(
            self.review.read_text("utf8").replace("相当", "低于", 1), "utf8"
        )
        status = self.score()["groups"]
        self.assertEqual(status["returned"], [KEY])
        self.assertEqual(status["reviewed"], [KEY])
        self.assertFalse(status["full"])

    def test_missing_and_stale(self):
        data = read(self.manifest)
        for bad in (
            dict(data, revision="old"),
            dict(data, id="OPT-01"),
            dict(data, frames=data["frames"][:-1]),
            dict(data, frames=data["frames"] + [data["frames"][0]]),
        ):
            write(self.manifest, bad)
            self.assertFalse(self.score()["groups"]["reviewed"])
        write(self.manifest, data)
        right = self.folder / "middle-R.png"
        copyfile(self.folder / "middle-L.png", right)
        self.assertIn("repeated stereo eye", self.score()["issues"][KEY])
        right.unlink()
        self.assertFalse(self.score()["groups"]["reviewed"])

    def test_self_review(self):
        self.review.write_text(
            self.review.read_text("utf8").replace("/root/review", "/root"), "utf8"
        )
        self.assertFalse(self.score()["groups"]["reviewed"])

    def test_explicit_peer_measurement_is_not_full_approval(self):
        data = read(self.check)
        for field in ("geometry.before", "geometry.after", "sample"):
            del data["observations"][field]
        write(self.check, data)
        self.assertFalse(self.score()["groups"]["可视化"])
        manifest = read(self.manifest)
        old = sha(self.folder / "index.json")
        for frame in manifest["frames"]:
            frame["params"] = [1.0, radians(60), 9.81]
            angle = radians(-60 if frame["stage"] == "after" else 60)
            frame["readings"] = [["摆角", angle, "rad"], ["角速度", 0, "rad/s"]]
            frame["tick"] = {"before": 0, "middle": 129, "after": 258}.get(
                frame["stage"], 5400
            )
            if frame["stage"] == "readout":
                frame["readings"].append(["周期", 2.152875, "s"])
        write(self.manifest, manifest)
        (self.folder / "index.json").unlink()
        digest = seal(self.folder, REV, KEY, {})
        doc = (
            self.review.read_text("utf8")
            .replace(old, digest)
            .replace("清晰度与可达性 | 相当", "清晰度与可达性 | 低于")
        )
        doc = doc.replace(
            "物理过程 | 相当 | fixture", "物理过程 | 相当 | before +60° / after −60°"
        )
        doc = doc.replace(
            "测量与反例 | 相当 | fixture", "测量与反例 | 相当 | readout 周期 2.1529 s"
        )
        self.review.write_text(doc, "utf8")
        summary = self.score()["groups"]
        self.assertEqual(summary["可视化"], [KEY])
        self.assertFalse(summary["visual"])
        self.assertFalse(summary["full"])
        for bad in (
            doc.replace("2.1529", "1.0001"),
            doc.replace("before +60°", "one"),
            doc.replace("物理过程 | 相当", "物理过程 | 低于"),
        ):
            self.review.write_text(bad, "utf8")
            self.assertFalse(self.score()["groups"]["可视化"])

    def test_failed_checks(self):
        original = self.check.read_bytes()
        for c in [
            "route",
            "sample",
            "science",
            "device.measure",
            "device.stereo",
            "story",
            "left",
        ]:
            with self.subTest(c=c):
                self.check.write_bytes(original)
                data = read(self.check)
                obs = data["observations"]
                if c == "story":
                    del obs[freeze()["labs"][KEY]["storyboard"][3]]
                elif c == "route":
                    # The 0.3 front board at z=.15 lies in front of the button at z=.09.
                    obs[c]["return"]["R"] = [0, 0, 1 - 0.09, 1 - 0.15]
                elif c == "left":
                    obs["route"]["card"]["L"][0] = -1.1
                else:
                    obs[c]["actual"] += 1
                write(self.check, data)
                self.assertFalse(self.score()["groups"]["full"])


if __name__ == "__main__":
    unittest.main()
