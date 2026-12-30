"""Incremental DATA-04 checks using the actual exported app records."""

import json
import sqlite3
import sys
from hashlib import sha256
from pathlib import Path

from journal import (
    apply,
    database,
    delete,
    encode,
    export,
    insert,
    inspect,
    load,
    read,
    replay,
)


def check(out):
    out.mkdir()
    path = out / "lab.sqlite"
    db = database(path, create=True)
    original = Path("dist/science/run-6.json")
    files = [original] + [
        min(Path(f"dist/controls/{i}/runs").glob(i + "-*.json"))
        for i in ("WAV-01", "QM-01", "THM-08")
    ]
    before = [sha256(f.read_bytes()).hexdigest() for f in files]
    rejected = []

    def reject(reason, action):
        snapshot = db.serialize()
        try:
            with db:
                action()
        except (ValueError, sqlite3.Error):
            rejected.append(reason)
        else:
            raise AssertionError(reason)
        assert db.serialize() == snapshot

    with db:
        pend, water, photons, heat = [insert(db, read(f)) for f in files]
    absent = read(files[2])
    absent["schema"] += 1
    assert inspect(absent)["count"] > 0
    reject("future version", lambda: insert(db, absent))
    reject("duplicate ID", lambda: insert(db, read(files[1])))
    with db:
        n = load(db, pend)[0]["checkpoint"]["tick"]
        apply(db, pend, 0, {"op": "sample", "tick": n + 240})
    assert replay(db, pend)[0]["tick"] == n + 240
    old = read(files[2])
    item = {
        "op": "branch",
        "id": 601,
        "at": 1000,
        "field": 0,
        "value": 1.5707963267948966,
        "unit": "rad",
    }
    reject("wrong units", lambda: apply(db, photons, 0, {**item, "unit": "deg"}))
    reject("invalid phase", lambda: apply(db, photons, 0, {**item, "value": -1}))
    reject(
        "beyond parent", lambda: apply(db, photons, 0, {**item, "at": old["tick"] + 1})
    )
    with db:
        child = apply(db, photons, 0, item)
    assert old == load(db, photons)[0]
    with db:
        apply(db, child, 0, {"op": "predict", "value": -1})
    with db:
        apply(db, child, 1, {"op": "sample", "tick": 16384})
    reject(
        "stale revision", lambda: apply(db, child, 1, {"op": "sample", "tick": 16384})
    )
    note = {
        "op": "note",
        "author": "学生",
        "text": "请复查第一个像素区间与总试次",
        "sample": "601.1.0",
    }
    reject(
        "unknown citation", lambda: apply(db, child, 2, {**note, "sample": "601.9.0"})
    )
    reject("missing confirmation", lambda: delete(db, photons, 0, ""))
    with db:
        apply(db, child, 2, note)
    with db:
        delete(db, photons, 0, "--confirm")
    db.close()
    db = database(path)
    assert not db.execute("select 1 from events where run=?", (photons,)).fetchall()
    state, events = replay(db, child)
    assert (
        state["record"]["parent"] == [int(photons), 1000]
        and len(state["record"]["samples"]) == 1
    )
    assert len(events) == 4 and state["record"]["seed"] == old["seed"]
    export(db, child, out / "independent")
    assert read(out / "independent/recipe.json") == state["record"]
    assert (out / "independent/samples.csv").read_text("utf8") == state["csv"]
    db.execute("PRAGMA query_only=ON")
    reject("failed write", lambda: apply(db, child, 3, {"op": "predict", "value": 1}))
    db.execute("PRAGMA query_only=OFF")
    db.execute("BEGIN IMMEDIATE")
    db.execute("UPDATE events SET tick=tick+1 WHERE run=? AND seq=2", (child,))
    try:
        replay(db, child)
    except ValueError:
        rejected.append("modified history")
    else:
        raise AssertionError("bad history")
    db.rollback()
    assert state == replay(db, child)[0]
    assert (
        water != heat
        and len(before) == 4
        and before == [sha256(f.read_bytes()).hexdigest() for f in files]
    )
    db.close()
    result = {
        "sources": before,
        "rejected": rejected,
        "pendulum": [n, n + 240],
        "branch": state["record"]["parent"],
        "events": len(events),
        "trials": state["tick"],
        "unchanged": True,
    }
    (out / "report.json").write_text(encode(result) + "\n", "utf8")
    print(json.dumps(result, ensure_ascii=False))


if __name__ == "__main__":
    check(Path(sys.argv[1]))
