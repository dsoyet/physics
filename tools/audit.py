"""Cross-check actual inputs and traces. Passing this audit is not six-column acceptance."""
import csv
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


def projections(log, out):
    rows = re.findall(
        r"TOUR projection id=(\S+) run=(\d+) step=(\d+) tick=(\d+) value=(\S+) samples=(\d+) reading=Some\((.+?)\) geometry=(\d+)", log
    )
    returns = re.findall(r"TOUR returned (\S+)", log)
    (out / "tour.json").write_text(json.dumps(dict(rows=rows, returns=returns)), "utf8")
    require(returns == labs, "missing, duplicate or out-of-order return")
    require([row[0] for row in rows] == [x for x in labs[1:] for _ in range(2)], "unexpected load")
    require("TOUR failure" not in log and "DEV01_SCRIPT failure" not in log, "input failure")
    for a,b in zip(rows[::2],rows[1::2]):
        require(a[2:4]==("2","0") and b[2:4]==("6","1") and a[1]!=b[1] and a[4]!=b[4]
                and (a[5],b[5])==("0","1") and min(int(a[7]),int(b[7]))>0, a[0])
    require("DEV01_SCRIPT paused" in log and "period id=" in log, "pendulum")


def performance(out, log):
    rows=list(csv.DictReader((out/"frames.csv").open()))
    found=re.findall(r"DEV03 result hz=([\d.]+) n=(\d+)",log)
    require(len(found)==1 and "DEV03 invalid" not in log, "interruption")
    hz,count=found[0]
    hz=float(hz)
    ns=[int(r["submit_ns"]) for r in rows]
    require(hz>0 and len(ns)==int(count) and ns[0]==0 and 59e9<ns[-1]<60e9,"window")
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
                b["tick"]==r["tick"]==1 and b["readings"]==r["samples"][0]["readings"] and
                all(math.isfinite(v) and u for _,v,u in b["readings"]), i)
    require(seen==set(expected),"coverage")


def main():
    import copy
    check()
    ids=os.environ.get("PHYSICS_IDS","").split(",") if os.environ.get("PHYSICS_IDS") else labs
    require(len(set(ids))==len(ids) and set(ids)<=set(labs),"requested IDs")
    revision=subprocess.check_output(["git","rev-parse","HEAD"],timeout=10,text=True).strip()
    directory=Path("dist/tour")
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
        broken[1]["states"][1]["readings"][0][1]+=1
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
