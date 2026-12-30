"""Cross-check actual inputs and traces. Passing this audit is not six-column acceptance."""
import csv
import hashlib
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys
from scope import check, labs


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def host_evidence(out):
    """Permit a documentation-only commit after the host rehearsal."""
    data = (Path(os.environ.get("PHYSICS_TOUR_DIR","dist/tour"))/"audit.json").read_bytes()
    entries = json.loads(data)
    host = entries[0]["revision"]
    build, apk = (out / "build.txt").read_text("utf8").split()
    require(all(re.fullmatch("[0-9a-f]{40}", rev) for rev in (build, host))
            and re.fullmatch("[0-9a-f]{64}", apk), "invalid build metadata")
    if build != host:
        diff = subprocess.run(
            ["git", "diff", "--quiet", host, build, "--", "app", "model", "view",
             "protocol", "patches", "Cargo.toml", "Cargo.lock", "AndroidManifest.xml",
             "tools/build.py", "tools/font.py"], timeout=10)
        require(diff.returncode == 0, "host rehearsal and APK have different sources")
    validate(entries, labs, host)
    return {e["id"]: e["states"] for e in entries}, {
        "host_revision": host, "apk_revision": build, "apk_sha256": apk,
        "host_sha256": hashlib.sha256(data).hexdigest(),
    }


def compare_first(row, state):
    """The logged Rust Debug tuple holds strings and a single finite f64."""
    key, run, step, tick, param, count, raw, _ = row
    require(raw.startswith("(") and raw.endswith(")"), key + " malformed tuple")
    channel, value, unit = json.loads("[" + raw[1:-1] + "]")
    name, expected, units = state["readings"][0]
    require(type(value) in (float, int) and math.isfinite(value)
            and math.isfinite(expected) and name and units, key + " invalid reading")
    # Same seed, tick and input. Only allow relative f64 platform drift.
    # No unit-independent absolute floor: sub-nanounit values matter too.
    limit = abs(expected) * 1e-9
    ok = (int(tick) == state["tick"] and float(param) == state["params"][0]
          and channel == name and unit == units and abs(value - expected) <= limit)
    return dict(id=key, run=run, step=int(step), tick=int(tick), samples=int(count),
                parameter=float(param), channel=channel, value=value, unit=unit,
                expected_parameter=state["params"][0], expected_tick=state["tick"],
                expected_channel=name, expected=expected, expected_unit=units,
                absolute_limit=limit, matched=ok)


def projections(log, out, ids=labs):
    rows = re.findall(
        r"TOUR projection id=(\S+) run=(\d+) step=(\d+) tick=(\d+) value=(\S+) samples=(\d+) reading=Some\((.+?)\) geometry=(\d+)", log
    )
    returns = re.findall(r"TOUR returned (\S+)", log)
    charts = re.findall(r"TOUR chart id=(\S+) run=(\d+) tick=(\d+) marks=(\d+)", log)
    tutor = re.findall(r"TOUR tutor id=(\S+) run=(\d+) tick=(\d+) gap=(\w+)", log)
    report = dict(rows=rows, returns=returns, charts=charts,tutor=tutor)
    target = out / "tour.json"
    target.write_text(json.dumps(report), "utf8")
    require(returns == ids, "missing, duplicate or out-of-order return")
    require([row[0] for row in rows] == [x for x in ids if x != 'MEC-01' for _ in range(2)], "unexpected load")
    expected_charts = [(key,run,tick) for key,run,step,tick,*_ in rows if step=="6"]
    require([(k,r,t) for k,r,t,n in charts if int(n)>0] == expected_charts,"chart sample linkage")
    require(tutor == [(*row, "true") for row in expected_charts], "tutor sample linkage or absent reference")
    require("TOUR failure" not in log and "DEV01_SCRIPT failure" not in log, "input failure")
    for a,b in zip(rows[::2],rows[1::2]):
        require(a[2:4]==("2","0") and b[2]=="6" and int(b[3])>1 and a[1]!=b[1] and a[4]!=b[4]
                and (a[5],b[5])==("0","1") and min(int(a[7]),int(b[7]))>0, a[0])
    if "MEC-01" in ids:
        require("DEV01_SCRIPT paused" in log and "period id=" in log, "pendulum")
    states, metadata = host_evidence(out)
    comparisons = [
        compare_first(row, states[row[0]][pos % 2]) for pos, row in enumerate(rows)
    ]
    failed = [(r["id"], r["step"]) for r in comparisons if not r["matched"]]
    report.update(metadata, first_readings=comparisons, mismatches=failed)
    target.write_text(json.dumps(report, ensure_ascii=False, allow_nan=False), "utf8")
    require(not failed, f"first-reading mismatch: {failed}")
    print("Matched submitted first readings with desktop states", len(comparisons))


def focus_recovery(log, out, resumed):
    """Match actual session transitions to the paused clock in the saved run."""
    require(resumed and log.count("DEV01 background attempt Ok(true)") == 1,
            "no confirmed background/foreground transition")
    before, after = log.split("DEV01 background attempt Ok(true)")
    gate = re.findall(r"DEV01_SCRIPT stage=2 target=Gate id=(\d+) ", before)
    require(len(gate) == 1 and "Session FOCUSED" in before, "unfocused or repeated gate")
    marker = re.search(r"DEV01_SCRIPT focus-resume id=(\d+) tick=(\d+) events=(\d+)", after)
    require(marker and marker[1] == gate[0], "missing resume or changed pendulum")
    states = re.findall(r"Session ([A-Z_]+)\b", after[:marker.start()])
    require(states and states[-1] == "FOCUSED" and "VISIBLE" in states[:-1],
            "no XR loss and recovery of focus")
    run, tick, events = map(int, marker.groups())
    path = out / "runs"
    _, (saved_id, last, revision) = json.loads((path / "recent.json").read_text("utf8"))
    require(saved_id == run and type(last) is int and type(revision) is int, "wrong recording")
    recipe = json.loads((path / f"{run}-{last}-{revision}.json").read_text("utf8"))
    commands = recipe["commands"]
    require(recipe["experiment"] == "MEC-01" and recipe["run_id"] == run
            and recipe["dt_seconds"] == [1, 240] and recipe["checkpoint"]["tick"] == last
            and all(c["source"] == "Script" and c["run_id"] == run and c["seq"] == i
                    for i, c in enumerate(commands)), "pendulum identity")
    actions = [c["action"] for c in commands]
    require(actions == [{"Release": recipe["initial"]}, "Gate", "Pause", "Resume", "Pause", "Step"]
            and commands[2]["tick"] == tick == commands[3]["tick"]
            and commands[4]["tick"] == commands[5]["tick"] == last - 1
            and 600 <= tick < last - 1, "clock advanced while paused or repeated release")
    samples = recipe["samples"]["rows"]
    require(len(samples) >= 21 and sum(s["tick"] <= tick for s in samples) == events
            and all(s["run_id"] == run and s["sample_id"] == i + 1 and s["negative"] == (i % 2 == 0)
                    for i, s in enumerate(samples))
            and all(a["tick"] < b["tick"] and a["time_s"] < b["time_s"]
                    for a, b in zip(samples, samples[1:])), "repeated or missing crossing")
    period = (samples[20]["time_s"] - samples[0]["time_s"]) / 10
    require(abs(period - 2.007022) < 0.010, "ten-period mean")
    report = dict(run=run, transition=states, pause_tick=tick, resume_tick=tick,
                  events_at_resume=events, total_events=len(samples), period_s=period)
    (out / "focus.json").write_text(json.dumps(report), "utf8")
    print("Verified focus transitions and paused experiment clock", tick, events)


def performance(out, log):
    rows=list(csv.DictReader((out/"frames.csv").open()))
    found=re.findall(r"DEV03 result hz=([\d.]+) n=(\d+)",log)
    require(len(found)==1 and "DEV03 invalid" not in log, "interruption")
    hz,count=found[0]
    hz=float(hz)
    ns=[int(r["submit_ns"]) for r in rows]
    require(hz>0 and len(ns)==int(count) and ns[0]==0 and 59e9<ns[-1]<60e9,"window")
    ticks=[int(r["tick"]) for r in rows]
    require(all(a<b for a,b in zip(ticks,ticks[1:])) and
            re.search(rf"DEV03 start hz=\S+ tick={ticks[0]} ",log) and
            int(re.search(r"DEV03 result .*?tick=(\d+)",log)[1])>ticks[-1],"stale or inactive")
    ms=sorted((y-x)/1e6 for x,y in zip(ns,ns[1:]))
    require(ms[0]>0,"nonmonotone")
    pct=lambda n:ms[math.ceil(n*len(ms)/100)-1]
    result={"hz":hz,"n":len(rows),"ms":[pct(n) for n in (50,95,99,100)],
            "app":len(rows)>=.99*60*hz and pct(95)<=1200/hz and pct(99)<=1500/hz}
    for key in ("stale","dropped"):
        v=[int(r[key]) for r in rows if r[key]]
        result[key]=(v[-1]-v[0])/(60*hz) if len(v)==len(rows) and v==sorted(v) else None
    (out/"judgement.json").write_text(json.dumps(result,indent=2))
    require(result["app"] and all(result[k] is not None and result[k]<=.01 for k in ("stale","dropped")),str(result))


def validate(entries,expected,revision):
    seen=set()
    # The first q04 candidate stopped at a quarter-window even for WAV-05.
    # Retain exactly that measurement point for its historical regression.
    early = revision == "f36e9f7b91df9bd23bf1ab50a840265e5c817b99"
    early_rel=early or revision in {
        "23ccf109748ca97b6c71e77e359ebafc333b8580",
        "6dd416ef08c883e6d69e5c986ebf900b3755c797",
        "877afb75b3732f95952b6252f75a6f8c976cc1ce",
    }
    for d in entries:
        i=d["id"]
        require(i not in seen and i in expected and d["revision"]==revision and d["returned"],i)
        seen.add(i)
        if i=="MEC-01":
            continue
        a,b=d["states"]
        r=d["recipe"]
        require(i==r["experiment"] and a["params"][0]!=b["params"][0] and
                a["params"][1:]==b["params"][1:] and b["params"]==r["params"] and
                b["tick"]==r["tick"]==max(1,r["clock"][1]//4)*(3 if (i=="WAV-05" and not early) or (i=="REL-03" and not early_rel) else 1) and b["readings"]==r["samples"][0]["readings"] and
                all(math.isfinite(v) and u for _,v,u in b["readings"]), i)
    require(seen==set(expected),"coverage")


def main():
    import copy
    check()
    ids=os.environ.get("PHYSICS_IDS","").split(",") if os.environ.get("PHYSICS_IDS") else labs
    require(len(set(ids))==len(ids) and set(ids)<=set(labs),"requested IDs")
    revision=subprocess.check_output(["git","rev-parse","HEAD"],timeout=10,text=True).strip()
    directory=Path(os.environ.get("PHYSICS_TOUR_DIR","dist/tour")).resolve()
    os.environ["PHYSICS_TOUR_DIR"]=str(directory)
    directory.mkdir(exist_ok=True,parents=True)
    for i in ids:
        (directory/f"{i}.json").unlink(missing_ok=True)
    subprocess.run(["cargo","test","-p","app","--lib","--locked","tour_evidence","--","--ignored","--nocapture"],check=True,timeout=300)
    entries=[]
    for i in ids:
        d=json.loads((directory/f"{i}.json").read_text("utf8"))
        d["revision"]=revision
        entries.append(d)
    validate(entries,ids,revision)
    if ids==labs:
        broken=copy.deepcopy(entries)
        broken[1]["states"][1]["readings"][0][1]+=1+abs(broken[1]["states"][1]["readings"][0][1])
        for bad in (entries[1:],entries+[entries[0]],broken,[dict(entries[0],revision="obsolete")]+entries[1:]):
            try:
                validate(bad,ids,revision)
            except ValueError:
                continue
            raise RuntimeError("false positive")
        print("Rejected missing, duplicate, corrupted and stale evidence")
    (directory/("audit.json" if ids==labs else "subset.json")).write_text(json.dumps(entries,ensure_ascii=False),"utf8")
    print("Validated routing and sample continuity",len(entries),revision)


if __name__=="__main__":
    main()
