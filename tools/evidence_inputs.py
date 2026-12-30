"""Join a handout to the actual synthetic paths, never to a name alone.

Fresh workspaces: task handout -- audit dist/paths dist/fork-handout.
The archived first package is supported read-only when its own visual
batch and the matching 95 student records are still available.
"""

import json
from pathlib import Path


def check(condition, message):
    if not condition:
        raise ValueError(message)


def teaching(visual, root=Path("dist")):
    preferred = root / "fork-handout"
    if (
        not preferred.exists()
        and visual["audit_revision"] == "9615239eb48d2be05f11e243452cebcee7460537"
    ):
        preferred = root / "handout-9615239"
    source = preferred / "audit.json"
    check(source.is_file(), "先运行 task handout -- audit dist/paths dist/fork-handout")
    report = json.loads(source.read_bytes())
    rows = {r["id"]: r for r in report["cases"]}
    check(
        report["matched"]
        == report["attempted"]
        == len(report["cases"])
        == len(rows)
        == 95
        and report["tolerance"] == 0
        and rows.keys() == visual["reports"].keys() - {"MEC-01"},
        "教学练习与当前离屏目录不符",
    )
    for code, row in rows.items():
        check(code.isascii() and code.replace("-", "").isalnum(), "实验编号无效")
        path = json.loads((root / "paths" / f"{code}.json").read_bytes())
        check(
            path["id"] == code
            and path["question"] == row["question"]
            and row["settings"] == [path[k]["params"][0] for k in ("a", "b")]
            and row["status"] == "通过"
            and row["closed_before_change"]
            and not row["teacher_answer_in_packet"]
            and not row["transfer_hint"],
            f"{code} 教学条件不匹配",
        )
        for visit, key in zip(row["checked"], ("a", "b", "resume"), strict=True):
            run = path[key]
            sample = run["samples"][-1]
            check(
                run["model"] == row["model"]
                and run["experiment"] == code
                and visit["path"] == key
                and visit["tick"] == run["tick"] == sample["tick"]
                and visit["seq"] == sample["seq"]
                and visit["measured"] == visit["expected"]
                and [visit["channel"], visit["measured"], visit["unit"]]
                in sample["readings"],
                f"{code} {key} 教学样本不匹配",
            )
    return rows


def retain(path, value):
    """Never overwrite a previous report with another experiment batch."""
    raw = json.dumps(value, indent=2, ensure_ascii=False, allow_nan=False) + "\n"
    if path.exists():
        check(
            json.loads(path.read_bytes()) == json.loads(raw),
            f"{path} 来源或结果已变，请在独立目录保存新证据",
        )
    else:
        with path.open("x", encoding="utf8") as out:
            out.write(raw)
