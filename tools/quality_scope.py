"""Line references are to the immutable 0.4 brief, never to the last run."""

import io
import re
import subprocess
import zipfile
from functools import cache
from pathlib import Path

from scope import check, labs, requirements, tasks

BASE = "a35ddd845ff4c8615900cd6c2f2755c7cb4f0836"
OWNER = {t["experiments"][0]: k for k, t in tasks.items() if t["kind"] == "experiment"}
EXT = [i for i in tasks if tasks[i]["kind"] == "capability"]
COLS = ["入口", "交互", "科学", "可视化", "回放", "教学"]
DIMENSIONS = [
    "装置与空间",
    "直接操作",
    "物理过程",
    "测量与反例",
    "对照与复演",
    "清晰度与可达性",
]
STAGES = [
    "card",
    "default",
    "action",
    "near",
    "before",
    "middle",
    "after",
    "readout",
    "replay",
    "counter",
    "return",
]
STEREO = {"default", "middle", "replay"}
FRAMES = [f"{s}-{e}.png" for s in STAGES for e in ("LR" if s in STEREO else "L")]


def require(ok, message):
    if not ok:
        raise ValueError(message)


def workspace_evidence(folder):
    """Only permit a chart assertion update in the test-only lesson module."""
    first = folder / "workspace.log"
    if not (folder / "workspace-recheck.log").is_file():
        return (first,)
    patch = folder / "lesson-assertions.diff"
    next_log = folder / "workspace-recheck.log"
    case = "gallery::lesson_tests::three_stations_preserve_clocks_prefixes_and_segmented_exports"
    old = first.read_text("utf8")
    new = next_log.read_text("utf8")
    diff = patch.read_text("utf8")
    require(
        re.findall(r"^test (\S+) \.\.\. FAILED$", old, re.MULTILINE) == [case]
        and "missing 两周期振幅  (mm)" in old,
        "unexpected initial failure",
    )
    require(
        diff.count("diff --git") == 1
        and diff.startswith(
            "diff --git a/app/src/lesson_tests.rs b/app/src/lesson_tests.rs"
        )
        and diff.count("\n-") == 2
        and 'self.text(&format!("{quantity}  ({unit})"));' in diff
        and "fmt(reading.1)" in diff
        and "reading.2.as_str()" in diff
        and "last.seq" in diff,
        "unrelated test change",
    )
    require(
        case + " ... ok" in new and "FAILED" not in new and new.count("0 failed") >= 4,
        "unsuccessful recheck",
    )
    return first, patch, next_log


@cache
def brief():
    check()
    files = subprocess.check_output(
        ["git", "archive", "--format=zip", BASE, "SPEC.md", "specs"], timeout=30
    )
    with zipfile.ZipFile(io.BytesIO(files)) as arc:
        docs = {
            k: arc.read(k).decode().splitlines()
            for k in arc.namelist()
            if k.endswith((".md", ".toml"))
        }
    for k in (
        "planning/tasks.toml",
        "planning/coverage.md",
        "planning/capabilities.md",
        "planning/FULL-ACP.md",
        "acceptance/full.md",
        "planning/visual-cases.md",
    ):
        path = "specs/" + k
        require(docs[path] == Path(path).read_text("utf8").splitlines(), path)
    return docs


def references(path, start=1, stop=None):
    lines = brief()[path]
    for number, line in enumerate(lines, 1):
        if number < start or not line or line.startswith("#"):
            continue
        if stop and number >= stop:
            break
        if line.startswith("|") and (
            re.fullmatch(r"[ |:-]+", line) or re.fullmatch(r"[ |:-]+", lines[number])
        ):
            continue
        yield f"{path}#L{number}"


def section(path, key):
    lines = brief()[path]
    start = next(
        i
        for i, line in enumerate(lines)
        if line.startswith(("## " + key + " ", "## " + key + "\u3000"))
    )
    end = next(
        (
            i + 1
            for i, line in enumerate(lines)
            if i > start and line.startswith(("## ", "### 模型核对", "### 覆盖其他"))
        ),
        None,
    )
    return list(references(path, start + 2, end))


def row(path, prefix):
    (n,) = (i for i, s in enumerate(brief()[path], 1) if s.startswith("| " + prefix))
    return f"{path}#L{n}"


def lab_scope(key):
    task = tasks[OWNER[key]]
    domain = section(task["spec"], key)
    require(domain, key)
    detail = task.get("detail")
    story = list(references(detail, 5)) if detail else []
    if detail == "specs/experiments/interference.md":
        # Two station-specific shots, the common transitions and applicable baselines.
        lines = {
            "WAV-01": {11, 12, 22, 28, 35},
            "OPT-01": {13, 14, 23, 29, 37},
            "QM-01": {15, 16, 23, 24, 30, 31},
        }[key] | {5, 18}
        story = [ref for ref in story if int(ref.split("#L")[1]) in lines]
        require(len(story) == len(lines), key)
    science = "specs/acceptance/science.md"
    extra = {"MEC-03": 41, "THM-08": 45, "QO-04": 46, "FLU-08": 47, "MAT-08": 48}
    checks = [
        row("specs/planning/visual-cases.md", "[" + key + " "),
        row("specs/planning/coverage.md", "[" + key + " "),
        f"{science}#L39",
        *([f"{science}#L{extra[key]}"] if key in extra else []),
        *task["acceptance"],
    ]
    return {"domain": domain, "storyboard": story, "other": checks}


@cache
def freeze():
    cover = "specs/planning/coverage.md"
    mapping = {}
    for key in requirements:
        ref = row(cover, "[" + key + " ")
        line = brief()[cover][int(ref.split("#L")[1]) - 1]
        link = re.search(r"\]\(([^)]+)\)", line)[1]
        path = (
            "SPEC.md"
            if link == "../../SPEC.md"
            else "specs/" + link.removeprefix("../")
        )
        if key.startswith(("LAB-", "AIT-")):
            parts = [row(path, key + " ")]
        elif key.startswith("ARC-"):
            parts = [
                f"{path}#L{i}"
                for i, s in enumerate(brief()[path], 1)
                if s.startswith("**" + key)
            ]
        else:
            parts = section(path, key)
        require(parts, key)
        mapping[key] = parts + [k for k, t in tasks.items() if key in t["acceptance"]]
    shapes = {}
    for line in brief()[cover]:
        fields = [v.strip() for v in line.split("|")]
        if len(fields) == 5 and fields[2].split("、")[0] in labs:
            shapes[fields[1]] = fields[2].split("、")
    require(len(shapes) == 15 and len(EXT) == 36 and len(mapping) == 79, "scope")
    experiments = {k: lab_scope(k) for k in labs}
    require(sum(bool(v["storyboard"]) for v in experiments.values()) == 8, "storyboard")
    return {
        "baseline": BASE,
        "labs": experiments,
        "requirements": mapping,
        "representations": shapes,
        "tasks": {
            k: (
                [row(t["spec"], k + " "), "positive", "refusal", "fallback"]
                if k in EXT
                else [*t["scope"], *t["acceptance"]]
            )
            for k, t in tasks.items()
            if t["kind"] != "experiment"
        },
    }
