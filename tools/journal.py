"""Local, transactional journal of desktop operations on copies of Physics runs.

Use a new database. Source files never become owned by the journal. Every
successful operation carries a run, tick, sequence and prior revision. Import
is an explicit checkpoint: we never infer historical commands from samples.
"""

import csv
import io
import json
import math
import os
import sqlite3
import subprocess
import sys
from pathlib import Path

VERSION = 1
APP_ID = 0x50585931
LIMIT = 20 * 1024 * 1024


def require(test, reason):
    if not test:
        raise ValueError(reason)


def unique(pairs):
    result = {}
    for name, value in pairs:
        require(name not in result, "重复字段")
        result[name] = value
    return result


def encode(obj):
    return json.dumps(obj, ensure_ascii=False, allow_nan=False, separators=(",", ":"))


def read(path):
    path = Path(path)
    require(path.is_file() and path.stat().st_size <= LIMIT, "文件不存在或太大")
    data = json.loads(path.read_bytes(), object_pairs_hook=unique)
    require(isinstance(data, dict), "请输入单轮 JSON，不接受位置索引")
    encode(data)
    return data


def inspect(record):
    # Future records may only expose bounded, identifiable sample rows.
    run = record.get("run_id")
    require(type(run) is int and 0 < run < 2**64, "运行编号无效")
    require(isinstance(record.get("experiment"), str), "缺实验编号")
    samples = record.get("samples")
    rows = []
    if isinstance(samples, dict):
        require(
            samples.get("unit") == "s" and samples.get("channel") == "gate", "不明时基"
        )
        for e in samples["rows"]:
            require(e["run_id"] == run and e["tick"] > 0, "过门归属错误")
            rows.append([e["sample_id"], e["tick"], "光门", e["time_s"], "s"])
    elif isinstance(samples, list):
        for e in samples:
            for channel, value, unit in e["readings"]:
                rows.append([e["seq"], e["tick"], channel, value, unit])
    require(0 < len(rows) <= 100000, "没有可辨认的测量")
    for seq, tick, key, value, unit in rows:
        require(
            type(seq) is int
            and seq > 0
            and type(tick) is int
            and tick >= 0
            and type(value) in (float, int)
            and math.isfinite(value)
            and all(
                isinstance(v, str) and 0 < len(v) <= 96 and v.isprintable()
                for v in (key, unit)
            ),
            "样本字段无效",
        )
    return {
        "mode": "只读，来源和版本未核实，不执行配方",
        "run": run,
        "count": len(rows),
        "first": rows[:12],
    }


def engine(record, action):
    bin_dir = Path(os.getenv("CARGO_TARGET_DIR", "target")) / "debug/examples"
    exe = bin_dir / ("replay.exe" if os.name == "nt" else "replay")
    data = encode({"record": record, "action": action}).encode()
    require(len(data) <= LIMIT + 4096, "输入超限")
    reply = subprocess.run(
        [exe], input=data, capture_output=True, timeout=45, check=False
    )
    require(
        reply.returncode == 0,
        "记录、参数或版本不允许重演。可用 inspect 只读检查。"
        + reply.stderr.decode("utf8", "replace")[:200],
    )
    return json.loads(reply.stdout)


def database(path, *, create=False):
    p = Path(path)
    if create:
        with p.open("xb"):
            pass
    require(p.is_file() and p.stat().st_size < 512 * 1024**2, "档案不存在或超过上限")
    db = sqlite3.connect(p, timeout=3)
    db.execute("PRAGMA trusted_schema=OFF")
    db.execute("PRAGMA foreign_keys=ON")
    if create:
        db.executescript(f"""
            BEGIN;
            PRAGMA application_id={APP_ID};
            PRAGMA user_version={VERSION};
            CREATE TABLE runs(id TEXT PRIMARY KEY, original TEXT NOT NULL, current TEXT NOT NULL, revision INTEGER NOT NULL);
            CREATE TABLE events(run TEXT REFERENCES runs(id) ON DELETE CASCADE, seq INTEGER, tick INTEGER, payload TEXT NOT NULL, PRIMARY KEY(run,seq));
            COMMIT;
        """)
    require(
        db.execute("PRAGMA application_id").fetchone()[0] == APP_ID
        and db.execute("PRAGMA user_version").fetchone()[0] == VERSION,
        "不支持的档案版本",
    )
    return db


def insert(db, record, base=None):
    state = engine(record, {"op": "read"})
    entry = state["record"]
    key = str(entry["run_id"])
    require(int(key) > 0 and record == entry, "导入必须无损")
    content = encode(entry)
    db.execute("INSERT INTO runs VALUES(?,?,?,0)", (key, content, content))
    action = base or {"op": "import"}
    db.execute(
        "INSERT INTO events VALUES(?,?,?,?)", (key, 0, state["tick"], encode(action))
    )
    return key


def load(db, key):
    r = db.execute("SELECT current,revision FROM runs WHERE id=?", (key,)).fetchone()
    require(r is not None, "找不到该运行")
    value = json.loads(r[0])
    require(str(value["run_id"]) == key and 0 <= r[1] <= 512, "索引与运行不符")
    return value, r[1]


def target(record, action):
    require(set(action) == {"op", "sample", "text", "author"}, "批注字段无效")
    require(
        all(
            isinstance(action[k], str)
            and action[k].isprintable()
            and 0 < len(action[k].strip()) <= limit
            for k, limit in [("author", 32), ("text", 240)]
        ),
        "无效批注",
    )
    result = engine(record, {"op": "read"})
    found = [
        r
        for r in csv.DictReader(io.StringIO(result["csv"]))
        if r["sample_id"] == action["sample"]
    ]
    require(len(found) == 1, "批注必须指向本轮现有样本")
    return result, int(found[0]["tick"])


def apply(db, key, revision, action):
    db.execute("BEGIN IMMEDIATE")
    record, rev = load(db, key)
    require(
        type(revision) is int and revision == rev and rev < 512,
        "已更新或已达上限，拒绝重复命令",
    )
    # Reject even valid-looking cached states if their accepted history diverges.
    replay(db, key)
    op = action["op"]
    if op == "note":
        result, tick = target(record, action)
    else:
        require(op in ("predict", "sample", "branch"), "未登记动作")
        result = engine(record, action)
        tick = result["tick"]
    if op == "branch":
        # The child gets an independent, validated initial checkpoint;
        # the parent is neither revised nor needed to replay the child.
        return insert(
            db, result["record"], {**action, "parent": key, "parent_revision": rev}
        )
    require(str(result["record"]["run_id"]) == key, "运行归属错误")
    db.execute(
        "UPDATE runs SET current=?, revision=? WHERE id=?",
        (encode(result["record"]), rev + 1, key),
    )
    db.execute(
        "INSERT INTO events VALUES(?,?,?,?)", (key, rev + 1, tick, encode(action))
    )
    return key


def replay(db, key):
    final, rev = load(db, key)
    raw = db.execute("SELECT original FROM runs WHERE id=?", (key,)).fetchone()[0]
    state = engine(json.loads(raw), {"op": "read"})
    events = []
    for seq, tick, payload in db.execute(
        "SELECT seq,tick,payload FROM events WHERE run=? ORDER BY seq", (key,)
    ):
        require(seq == len(events) and seq <= rev, "动作缺失或乱序")
        action = json.loads(payload)
        op = action["op"]
        if seq == 0:
            require(op in ("import", "branch"), "首条动作无效")
            if op == "branch":
                r = state["record"]
                require(
                    action["at"] == 0 or r["experiment"] != "MEC-01",
                    "初始分支位置有误",
                )
                parent = r["parent"]
                parent_id = parent["run_id"] if isinstance(parent, dict) else parent[0]
                origin = parent["tick"] if isinstance(parent, dict) else parent[1]
                require(
                    str(parent_id) == action["parent"]
                    and origin == action["at"]
                    and str(action["id"]) == key,
                    "父运行不符",
                )
                if r["experiment"] == "MEC-01":
                    names = ("length_m", "angle_rad", "gravity_m_s2")
                    values = [r["initial"][n] for n in names]
                    units = ["m", "rad", "m/s²"]
                else:
                    values = r["params"]
                    units = r["units"]
                j = action["field"]
                require(
                    type(j) is int
                    and 0 <= j < len(values)
                    and action["value"] == values[j]
                    and action["unit"] == units[j],
                    "分支量与初态不符",
                )
        elif op == "note":
            state, anchor = target(state["record"], action)
            require(anchor == tick, "批注锚点失效")
        else:
            require(op in ("sample", "predict"), "无效历史动作")
            state = engine(state["record"], action)
        if op != "note":
            require(tick == state["tick"], "时间戳不符")
        events.append(
            {
                "run": key,
                "tick": tick,
                "seq": seq,
                "revision": seq - 1 if seq else None,
                "source": "desktop",
                "action": action,
            }
        )
    require(len(events) == rev + 1 and final == state["record"], "重演与快照不符")
    return state, events


def export(db, key, out):
    state, events = replay(db, key)
    path = Path(out)
    path.mkdir()
    for name, text in (
        ("recipe.json", encode(state["record"])),
        ("samples.csv", state["csv"]),
        ("events.jsonl", "".join(encode(e) + "\n" for e in events)),
    ):
        with (path / name).open("x", encoding="utf8", newline="") as f:
            f.write(text)
    return {"revision": len(events) - 1, "events": len(events), "tick": state["tick"]}


def delete(db, key, rev, confirm):
    require(confirm == "--confirm", "须确认删除本档案中的单轮副本")
    db.execute("BEGIN IMMEDIATE")
    require(load(db, key)[1] == int(rev), "版本已改变")
    db.execute("DELETE FROM runs WHERE id=?", (key,))
    return {"removed": key}


def main(args):
    match args:
        case ["inspect", file]:
            return inspect(read(file))
        case ["init", path]:
            db = database(path, create=True)
            db.close()
            return {"version": VERSION}
        case [path, *rest]:
            db = database(path)
        case _:
            raise ValueError(
                "init DB | inspect RUN.json | DB list/import/apply/export/delete"
            )
    try:
        with db:
            match rest:
                case ["import", file]:
                    return insert(db, read(file))
                case ["list"]:
                    return db.execute(
                        "SELECT id,revision FROM runs ORDER BY rowid"
                    ).fetchall()
                case ["apply", key, rev, file]:
                    return apply(db, key, int(rev), read(file))
                case ["export", key, out]:
                    return export(db, key, out)
                case ["delete", key, rev, confirm]:
                    return delete(db, key, rev, confirm)
                case _:
                    raise ValueError(
                        "DB list | import RUN.json | apply ID REV ACTION.json | export ID NEW | delete ID REV --confirm"
                    )
    finally:
        db.close()


if __name__ == "__main__":
    try:
        print(encode(main(sys.argv[1:])))
    except (
        ValueError,
        KeyError,
        TypeError,
        IndexError,
        OverflowError,
        sqlite3.Error,
        OSError,
        subprocess.TimeoutExpired,
    ) as e:
        raise SystemExit(str(e)) from None
