"""Validate the FULL dispatch graph and print selected entries."""
from pathlib import Path
import graphlib, sys, re, tomllib, collections

plan = tomllib.loads(Path("specs/planning/tasks.toml").read_text("utf8"))
tasks = {t["id"]:t for t in plan["task"]}
labs = [t["experiments"][0] for t in tasks.values() if t["kind"]=="experiment"]
milestones = [i for i in tasks if re.fullmatch("W0[1-4]|A0[1-4]|M04[a-d]|T0[1-3]",i)]
requirements = sorted(set.union(*(set(t["acceptance"]) for t in tasks.values())))
def check():
    assert len(tasks)==len(plan["task"])==147 and len(milestones)==15
    assert len(set(labs))==len(labs)==96 and "MEC-01" in labs
    assert list(sorted(collections.Counter(i.split("-")[0] for i in labs).values()))==[8]*12
    assert len(requirements)==79
    assert set(i for i in tasks if i.startswith("EXT-"))=={f"EXT-{n:02}" for n in range(1,37)}
    graph={}
    for i,t in tasks.items():
        graph[i]=t["depends_on"]+t.get("verify_after",[])
        assert set(graph[i])<=tasks.keys()
        for k in ("spec","detail","milestone"):
            if k in t: assert Path(t[k]).is_file()
    list(graphlib.TopologicalSorter(graph).static_order())
    for file,ids in [("specs/catalog.md",labs),(plan["coverage"],labs+requirements),("specs/planning/capabilities.md",[i for i in tasks if i.startswith("EXT-")])]:
        data=Path(file).read_text("utf8")
        assert all(i in data for i in ids)
if __name__=="__main__":
    check()
    print("147 tasks, 96 experiments, 36 extensions, 79 requirements, 15 milestones")
    for i in sys.argv[1:]: print(tasks[i])
