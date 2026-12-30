"""Cross-check archived controller manipulations against storyboard predictions.
Read the two instrument archives returned by the ordinary application.
This checks interaction only. SCI-01..06 and rendering have separate tests.
"""

import json
from math import exp, isclose
from pathlib import Path

ROOT = Path("dist/controls/contrast")


def check(key, a, b):
    def eq(x, y):
        assert isclose(x, y, rel_tol=1e-9, abs_tol=1e-12), (key, x, y)

    match key:
        case "WAV-01":
            assert abs(a["两周期振幅"] / a["左振幅"] - 2) <= 0.01
            assert b["两周期振幅"] / b["左振幅"] < 0.01
            eq(b["左振幅"], a["左振幅"])
        case "OPT-01":
            # A 24 mm probe is near, but not at, the exact third order.
            # The point and a finite pixel must both match their own references.
            from math import atan, cos, pi, sin

            def light(x, width):
                arg = pi * sin(atan(x / 2000)) / 0.60
                return (sin(width * arg) / (width * arg) * cos(150 * arg)) ** 2

            for s, width in [(a, 40), (b, 50)]:
                eq(s["点强"], light(24, width))
                val = (
                    sum(light(23.9 + (i + 0.5) / 100000, width) for i in range(20000))
                    / 20000
                )
                assert abs(val - s["像素均强"]) < 1e-8
            eq(a["相位差"], b["相位差"])
            assert 0 < b["点强"] < b["像素均强"] < a["点强"]
        case "EM-01":
            eq(a["位置"], b["位置"])
            for k in ("开路电压", "单匝磁通", "法向磁场"):
                assert a[k] != 0
                eq(a[k], -b[k])
        case "QM-01":
            for s, v, d in [(a, 1, 0), (b, 0, 1)]:
                eq(s["理论可见度"], v)
                eq(s["路径区分度"], d)
                eq(s["有效制备"], 16384)
        case "QO-01" | "QO-01-polar":
            p = (1 - exp(-1)) / 2 if key == "QO-01" else 0.5
            for s, theory in [(a, 0), (b, p)]:
                eq(s["双光子左"] + s["符合数"] + s["双光子右"], 4096)
                eq(s["符合数"] / 4096, s["符合率"])
                eq(s["理论符合"], theory)
                assert (
                    abs(s["符合率"] - theory)
                    <= 5 * (theory * (1 - theory) / 4096) ** 0.5
                )
        case "REL-01":
            for s, sign in [(a, 1), (b, -1)]:
                eq(s["站台往返"], 5)
                eq(s["车厢左闪"] - s["车厢右闪"], 3 * sign)
        case "AST-01":
            eq(a["半幅一"], 15000)
            eq(a["半幅二"], 30000)
            eq(a["质量比"], 0.5)
            assert (
                "质量比" not in b
                and "投影质量" not in b
                and b["混合点"] == b["谱点"] + 1
            )
        case _:
            raise ValueError(key)


def main():
    reports = {}
    for label in [
        "WAV-01",
        "OPT-01",
        "EM-01",
        "QM-01",
        "QO-01",
        "QO-01-polar",
        "REL-01",
        "AST-01",
    ]:
        result = json.loads((ROOT / label / "report.json").read_bytes())
        a, b = result["a"], result["b"]
        assert (
            a["tick"] == b["tick"]
            and a["seed"] == b["seed"]
            and b["parent"] == [a["run_id"], a["tick"]]
        )
        vals = [{k: v for k, v, _ in case["samples"][0]["readings"]} for case in (a, b)]
        check(label, *vals)
        reports[label] = {
            "control": result["control"],
            "tick": a["tick"],
            "runs": [a["run_id"], b["run_id"]],
            "readings": vals,
        }
        print(label, result["control"], a["tick"])
    (ROOT / "audit.json").write_text(
        json.dumps(reports, indent=2, ensure_ascii=False) + "\n", "utf8"
    )


if __name__ == "__main__":
    main()
