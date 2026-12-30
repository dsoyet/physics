"""Audit the 828K follow-up without touching or deriving new first-session scores.

Check the local capture set before recording a new checkpoint. Later changes
are not authorized to refresh the pinned capture list silently. The three
original progress files are immutable. No device, renderer or model is run.
"""

import argparse
import hashlib
import json
import re
import subprocess
import zipfile
from datetime import datetime
from pathlib import Path

from contrast import check as paired
from scope import check, labs, milestones, requirements, tasks
from window import analyze

P = Path("progress/fork")
D = Path("dist")
BUILD = "0b6f14e3c1440ed22b7c66fc586a944d5a18aa3e"
BASE = "9615239eb48d2be05f11e243452cebcee7460537"
FOLDER = D / BUILD[:7]
SCRIPT = FOLDER / "script-20261231-050109"
COLS = ["入口", "交互", "科学", "可视化", "回放", "教学"]
PRIMARY = {
    "MEC-01": (
        "0.25 与 1 m，1.003511 与 2.007022 s。反向配对被拒。",
        "完整能量叠合、拟合提示与实物测量未全验。",
    ),
    "WAV-01": (
        "反相后两周期振幅由 1.92709 mm 降至 1.67e−16 mm。",
        "分层波面、手工节点线与连续探针窗未全验。",
    ),
    "OPT-01": (
        "50 μm 缝宽，24 mm 点强 5.18e−9，像素均强 5.79e−6。",
        "单缝遮挡和分层包络的全分镜未全验。",
    ),
    "QM-01": (
        "正交标记，16384 次，中心像素由 221 降至 118。",
        "三批直方图并排与轴向标记切换未全验。",
    ),
    "EM-01": (
        "位置 −0.119 m，反极前后开路电压为 ∓1.24545 mV。",
        "手推轨迹、峰值切线与线圈截面联动未全验。",
    ),
    "QO-01": (
        "4096 次，延迟 100 fs 符合 1265 次，正交偏振符合 2006 次。",
        "完整头显诊断课及双路径振幅教学待验。",
    ),
    "REL-01": (
        "速度比 ±0.6，车厢双闪时差 ±3 ns，站台往返 5 ns。",
        "手提时间轴、镜头与事件原位切片未全验。",
    ),
    "AST-01": (
        "双线半幅 15 与 30 km/s。正面 160 个时刻均混合，质量比缺测。",
        "两套轨道反演、换线与同步手动操作未全验。",
    ),
}


def require(ok, why):
    if not ok:
        raise ValueError(why)


def git(*args):
    return subprocess.check_output(["git", *args], text=True, timeout=20).strip()


def numbered(rows, key):
    result = {}
    for row in rows:
        i = row[key]
        require(i not in result, "重复编号 " + i)
        result[i] = row
    return result


def read(file):
    return json.loads(Path(file).read_bytes())


def sha(file):
    return hashlib.sha256(Path(file).read_bytes()).hexdigest()


def write(file, data):
    Path(file).write_text(
        json.dumps(data, ensure_ascii=False, indent=2, allow_nan=False) + "\n", "utf8"
    )


class Receipts:
    def __init__(self, previous):
        self.old = previous
        self.pins = {}

    def pin(self, path):
        p = Path(path)
        key = p.as_posix()
        current = sha(p)
        require(self.old.get(key, current) == current, "证据已改变 " + key)
        self.pins[key] = current
        return p

    def data(self, name):
        return read(self.pin(D / (name + ".json")))


def packages(proof):
    result = {}
    for name in ["physics", "physics-test", "physics-plus"]:
        base = FOLDER / name
        apk = proof.pin(base.with_suffix(".apk"))
        manifest = proof.pin(base.with_suffix(".build")).read_text("utf8")
        require(
            manifest.splitlines()[0] == BUILD
            and "application-debuggable" not in manifest,
            name,
        )
        expected = proof.pin(base.with_suffix(".sha256")).read_text("utf8").split()[0]
        require(sha(apk) == expected, name + " 摘要")
        if name == "physics":
            require(
                "INTERNET" not in manifest and "RECORD_AUDIO" not in manifest,
                "普通版权限",
            )
        with zipfile.ZipFile(apk) as z:
            require(
                z.read("assets/catalog.txt").decode().splitlines() == labs, "目录错误"
            )
            require(
                ("classes.dex" in z.namelist()) == (name == "physics-plus"), "权限变体"
            )
        result[name] = {
            "path": apk.as_posix(),
            "sha256": expected,
            "bytes": apk.stat().st_size,
        }
    return result


def headset(proof, builds):
    raw = proof.pin(SCRIPT / "session.log").read_text("utf8")
    tour = read(proof.pin(SCRIPT / "tour.json"))
    focus = read(proof.pin(SCRIPT / "focus.json"))
    host = proof.pin(FOLDER / "tour/audit.json")
    require(
        tour["host_revision"] == tour["apk_revision"] == BUILD
        and tour["host_sha256"] == sha(host)
        and tour["apk_sha256"] == builds["physics-test"]["sha256"],
        "版本或测试包错误",
    )
    require(
        tour["returns"] == labs == re.findall(r"TOUR returned (\S+)", raw)
        and not tour["mismatches"],
        "遍历缺项",
    )
    submits = re.findall(
        r"XR end nonempty=(\d+) empty=\d+ failed=0 released=(\d+) acquired=(\d+) outstanding=0",
        raw,
    )
    require(
        len(submits) == 2
        and all(n == a == b and int(n) > 0 for n, a, b in submits)
        and "TOUR failure" not in raw
        and "DEV01_SCRIPT failure" not in raw,
        "提交收支",
    )
    require(
        focus["pause_tick"] == focus["resume_tick"]
        and focus["events_at_resume"] > 0
        and abs(focus["period_s"] / 2.007022 - 1) < 0.005,
        "焦点恢复",
    )
    entries = numbered(read(host), "id")
    old = numbered(proof.data("tour/audit"), "id")
    require(
        list(entries) == labs
        and list(old) == labs
        and all(
            entries[k]["states"] == old[k]["states"]
            and old[k]["revision"] == BASE
            and entries[k]["revision"] == BUILD
            for k in labs
        ),
        "新旧主机状态不一致",
    )
    samples = tour["first_readings"]
    require(
        [s["id"] for s in samples] == [k for k in labs[1:] for _ in range(2)],
        "实机两态",
    )
    for j, row in enumerate(samples):
        k = row["id"]
        state = entries[k]["states"][j % 2]
        ch, v, u = state["readings"][0]
        require(
            row["matched"]
            and row["tick"] == j % 2
            and row["samples"] == j % 2
            and row["channel"] == ch
            and row["unit"] == u
            and row["parameter"] == state["params"][0]
            and abs(row["value"] - v) <= abs(v) * 1e-9,
            "实机读数 " + k,
        )
        if j % 2:
            require(row["run"] != samples[j - 1]["run"], "未分支 " + k)
    expected = [[s["id"], s["run"], "1", "true"] for s in samples[1::2]]
    flags = re.findall(r"TOUR tutor id=(\S+) run=(\d+) tick=(\d+) gap=(\w+)", raw)
    require(
        tour["tutor"] == expected == list(map(list, flags))
        and len(tour["charts"]) == 95
        and all(
            a[:3] == b[:3] and int(a[3]) > 0
            for a, b in zip(tour["charts"], expected, strict=True)
        ),
        "图表或助教引用",
    )
    return {
        "source": SCRIPT.as_posix(),
        "entered": len(labs),
        "matched": len(samples),
        "charts": len(expected),
        "tutor": len(flags),
        "submits": [int(n) for n, _, _ in submits],
        "focus": focus,
    }, samples


def lab_results(proof, prior, samples):
    protected = [
        "model/src/lab",
        "model/src/lab.rs",
        "model/src/lib.rs",
        "model/src/record.rs",
        "protocol",
        "view",
        "app/src/controls.rs",
        "app/src/archive.rs",
        "app/src/plot.rs",
        "Cargo.lock",
        "patches",
    ]
    require(
        not git("diff", "--name-only", BASE, BUILD, "--", *protected),
        "物理、存档或绘制发生变化",
    )
    aux = {}
    for name in ["measures", "photons", "skylab"]:
        for k, v in proof.data("fork-" + name + "/report").items():
            require(
                k not in aux and k not in PRIMARY and v["gap"] and v["evidence"],
                "无效专项 " + k,
            )
            aux[k] = dict(**v, source=f"dist/fork-{name}/report.json#{k}")
    require(len(aux) == 88 and set(aux) | set(PRIMARY) == set(labs), "专项数量")
    details = proof.data("fork-measures/details")
    photons = proof.data("fork-photons/audit")
    for k, row in details.items():
        require(
            row["checks"]
            and all(
                c["unit"]
                and c["ok"]
                and abs(c["value"] - c["expected"]) <= c["tolerance"]
                for c in row["checks"]
            ),
            k,
        )
    for k, row in photons.items():
        require(
            row["max_readout_delta"] <= 1e-9
            and row["control_sha256"] == sha(D / "controls" / k / "report.json"),
            k,
        )
    for k in set(aux) - details.keys() - photons.keys():
        sky = proof.data(f"fork-skylab/{k}/evidence")
        require(
            sky["id"] == k
            and sky["comparisons"]["rows"]
            and sky["reused"]["teaching"] == prior["labs"][k]["transfer"]["citation"]
            and all(
                abs(v - w) == err and err <= limit
                for v, w, err, limit in sky["comparisons"]["rows"]
            ),
            k,
        )
    contrasts = proof.data("controls/contrast/audit")
    require(
        set(contrasts) == (set(PRIMARY) - {"MEC-01"}) | {"QO-01-polar"}, "重点对照缺项"
    )
    for k, v in contrasts.items():
        paired(k, *v["readings"])
    require(
        proof.data("fork-measures/EM-02/1-0p4/warning")
        == {"normal": True, "paired": False},
        "首个故障丢失",
    )
    fix = "fork-measures/EM-02/1-0p4-r2ecbb756e141"
    require(
        proof.data(fix + "/warning") == {"paired": True, "normal": True}
        and [v[0] for v in proof.data(fix + "/selection")["samples"][0]["readings"]]
        == ["负电荷位置"],
        "未修复奇点反馈",
    )
    aux["EM-02"].update(
        interaction=True,
        gap="首次对照警告被遮挡。修复后两种状态均提示奇点且无通量值。未核对同形加密。",
        recheck="dist/" + fix + "/warning.json",
    )
    geometry = proof.data("frames/visual")["reports"]
    representations = proof.data("fork-representation/report")
    hep = representations["hep05"]
    require(
        hep["bar_check"] and [sum(r["bins"]) for r in hep["occupancy"]] == [0, 37],
        "空柱或后续占据不符",
    )
    cards = numbered(proof.data("fork-cards"), "id")
    require(list(cards) == labs[1:], "助教缺卡")
    worksheet = numbered(proof.data("handout-9615239/audit")["cases"], "id")
    grav = proof.data("gravity/check")
    require(
        abs(grav["ratio"] - 2) < 0.01
        and len(grav["frames"]) == 2
        and all(
            f["cyan"] >= 0.5 and f["control"] < 0.25 for f in grav["frames"].values()
        ),
        "单摆投影",
    )
    require(
        proof.pin(D / "gravity/review.md").read_text("utf8").count("按六位小数一致")
        == 7,
        "七轮隐藏复验",
    )
    out = {}
    for i, k in enumerate(labs):
        r = prior["labs"][k]
        control = proof.data(f"controls/{k}/report")
        require(
            control["id"] == k and all(r[col] == "通过" for col in ["入口", "回放"]), k
        )
        row = out[k] = {
            "task": r["task"],
            "name": r["name"],
            "detail": r["entry"],
            "control": f"dist/controls/{k}/report.json",
        }
        if k in PRIMARY:
            row.update(
                evidence=PRIMARY[k][0],
                gap=PRIMARY[k][1],
                source="dist/controls/contrast/audit.json"
                if i
                else "dist/gravity/check.json",
            )
            require(r["科学"] == "通过", k)
            interaction = science = True
        else:
            item = aux[k]
            row.update(
                {
                    key: value
                    for key, value in item.items()
                    if key not in ["science", "interaction"]
                }
            )
            interaction, science = item["interaction"], item["science"]
        if not i:
            runs = control["runs"]
            require(
                len(runs) == 2
                and "方向相反" in control["counter"]
                and "同向间隔" in control["repair"]
                and all(
                    abs((t["samples"][10] - t["samples"][0]) / 10 - t["period"]) < 1e-12
                    for t in runs
                ),
                k,
            )
            visual = teaching = True
            row.update(device="失焦、恢复与十周期计时见 quest.focus")
        else:
            a, b = control["a"], control["b"]
            require(
                a["experiment"] == b["experiment"] == k
                and a["seed"] == b["seed"]
                and a["tick"] == b["tick"]
                and b["parent"] == [a["run_id"], a["tick"]]
                and sum(x != y for x, y in zip(a["params"], b["params"], strict=True))
                == 1,
                k,
            )
            vis = geometry[k]
            visual = (
                vis["contrast"]
                and vis["geometry"]
                and (vis["pixel"] or (k == "HEP-05" and hep["bar_check"]))
            )
            if k == "HEP-05":
                row["supplement"] = (
                    "原始双帧像素判据未过。零事件要求空图。补验十箱从零到 37 次占据的几何和像素。"
                )
            v = cards[k]
            e = worksheet[k]
            teaching = (
                e["closed_before_change"]
                and e["status"] == "通过"
                and not e["teacher_answer_in_packet"]
                and not e["transfer_hint"]
                and len(e["checked"]) == 3
                and v["sample"] in v["note"]
                and v["note"] in v["derivation"]
                and v["run"] == r["branch"]["branch"]
            )
            row.update(device=samples[(i - 1) * 2 : i * 2], card=v)
        row["columns"] = [True, interaction, science, visual, True, teaching]
        row["minimum"] = all(row["columns"])
        row["full"] = False
    return out, representations


def extensions(proof, prior, lab):
    """Count tool-level checks only where the spec permits a developer entry."""
    ext = prior["extensions"]

    def record(i, ok, source, impl, what, gap, variant="开发机离线"):
        key = f"EXT-{i:02}"
        require(what and gap and source, key)
        ext[key] = {
            "result": "通过" if ok else "未测",
            "variant": variant,
            "implementation": impl,
            "evidence": what,
            "artifact": source,
            "gap": gap,
        }

    audio = proof.data("fork-sonify/report")
    layers = proof.data("fork-layers/report")
    require(
        layers["QM-01"]["theory_bins"] == 400
        and layers["QM-01"]["theory_max_error"] < 2e-5
        and layers["AST-01"]["preserved_spectrum"],
        "附加图层读数",
    )
    record(
        5,
        False,
        "dist/workspace-final.log",
        "app/src/dual_tests.rs",
        "磁体路径开关触觉后，磁通、电压不变。主机有反馈请求与无请求的对照。",
        "未确认实机振动和全部吸附视觉提示。",
        "合成控制器",
    )
    record(
        6,
        audio["records"][0]["listener_reversal"]
        and all(
            r["silent_pause_seek_mute"] and r["unchanged_archive"]
            for r in audio["records"]
        ),
        "dist/fork-sonify/report.json",
        "task sonify",
        "两端口提示 14/18，转身 180° 左右功率交换。440 Hz 映射到 220/880 Hz。暂停和跳转无补播。",
        "离线声化和字幕通过。未外放，头显定位播放和真人听感未验。",
    )
    record(
        8,
        False,
        "dist/fork-layers/report.json",
        "task layers",
        "减动、配色与静音反馈后同一批 QM-01 的测量和档案不变。",
        "单手坐姿可达、方向可读性及舒适度待人工。",
        "合成控制器",
    )
    record(
        10,
        all(v["columns"][5] for v in lab.values()),
        "dist/fork-cards.json",
        "app/src/mentor.rs、model/src/mentor/*_cards.rs",
        "95 题逐样本指向与空证据拒绝，另有单摆误选方向修订。实机 95 次无对照或无测量均拒绝推断。",
        "限本地问题卡、讲解、推导、回标与缺证据。没有实际模型结论。",
        "普通包与主机",
    )
    proto = proof.data("fork-proposals/report")
    require(
        proto["AIT-03"]["new_runs_after_duplicate"] == 1
        and proto["AIT-03"]["parent_unchanged"]
        and proto["EXT-11"]["missing"] == 2,
        "提案",
    )
    record(
        11,
        False,
        "dist/fork-proposals/report.json",
        "task proposals",
        "本机模拟端实收请求。单摆重复确认仅一个子运行。5 点、每点 256 次的扫描中止后留三点，两点缺测。",
        "实际推理仅允许追问，全部动作撤销、审计清除和同一入口的端到端验证未全。",
    )
    browser = proof.data("fork-author/browser")
    require(browser["student"][:3] == browser["preview"][:3] == [181, 21, 21], "教学页")
    record(
        14,
        False,
        "dist/fork-author/browser.json",
        "task author",
        "单摆五镜含预测、反向过门和大角反例。两版浏览器重演跳转后各 21 项，未知装置、许可缺失和无效基准拒绝。",
        "限单摆受控中文规则起草，未验证自由生成、真人评课或头显内编排。",
    )
    record(
        15,
        False,
        "dist/fork-author/tests.log",
        "task author",
        "编辑草稿，教师与学生视图隔离，未知许可和装置被拒绝。",
        "未获授权模型生成配套教案与素材，教师审核未测。",
    )
    feedback = proof.data("feedback/integrity")
    record(
        16,
        feedback["lesson_before"] == feedback["lesson_after"]
        and feedback["record_before"] == feedback["record_after"],
        "dist/feedback/integrity.json",
        "task feedback",
        "缺分母仅提示补证，驳回与关闭后课件和提交 SHA-256 不变。",
        "匿名规则反馈与教师角色测试，真实推理和教师采纳待验。",
    )
    course = proof.data("fork-workshop/lesson/audit")
    terminal = proof.data("fork-workshop/terminal/checks")
    require(
        len(course["lessons"]) == 3
        and all(q["qualified"] for q in course["lessons"])
        and terminal["samples"] == [[257, 16384], [128, 16384]]
        and terminal["leak"]
        and terminal["tamper"],
        "课程",
    )
    for i, note in [
        (17, "三层切换不影响随机流，单摆迁移重力改为四分之一，七轮选区复算。"),
        (18, "两站档案编辑、重开与发布，40/50/60 μm 三组控制。学生视图泄题被拒。"),
        (
            19,
            "500 nm 迁移题，中心像素分别 257/16384 和 128/16384。版本不符只读，测量篡改被拒。",
        ),
    ]:
        record(
            i,
            True,
            "dist/fork-workshop/lesson/audit.json、dist/fork-workshop/terminal/checks.json",
            "task workshop、task handout",
            note,
            "主机实档和角色模拟，头显课程全链与真实教学效果待人工。",
        )
    hom = proof.data("fork-hom/audit")
    require(
        all(
            hom[k]["points"] == [1, 1, 1, None]
            and hom[k]["max_abs_rate_error"] < 0.05
            and hom[k]["rubrics"] == [1, 2]
            for k in ["A", "B", "A2"]
        ),
        "HOM 分项",
    )
    record(
        20,
        True,
        "dist/fork-hom/audit.json",
        "task hom-lesson",
        "每案 61×4096 次，独立偏振计 1024、509、1024 /1024。两版均保留第 4 项待教师。",
        "主机模拟仪器。真实教师未评。",
    )
    diagram = proof.data("fork-diagram/diagram-1798660923135526")
    record(
        21,
        diagram["window"]
        and diagram["state"]["element"] == "BS"
        and diagram["state"]["latch"] == [2, 0],
        "dist/fork-diagram/diagram-1798660923135526.json",
        "task diagram",
        "第 830 次锁存 (2,0)，分束器、两条样本标识与三维锚点往返保持。",
        "仅主机光具座和原理图。头显展开教学结构未全验。",
    )
    cast = proof.data("fork-diagram/cast")
    require(
        len(cast["results"]) == 3
        and all(v["frames"] == 49 for v in cast["results"].values()),
        "投屏",
    )
    record(
        22,
        False,
        "dist/fork-diagram/cast.json",
        "task cast",
        "三项实档各 49 帧，首中末读数一致，拒绝反向命令和私有字段，回环断流后可重连。",
        "未接头显直播及真实外部接收者。",
        "本机 TCP",
    )
    room = proof.data("fork-classroom/retry/report")
    live = proof.data("fork-classroom/formal/report")
    require(
        live["success"]
        and live["private_notes"] == 2
        and room["parallel_edits"] == 2
        and room["accepted_at_transfer"] == 1
        and room["rejected_replay"]
        and room["tampered_and_stale_rejected"],
        "交接",
    )
    for i, note in [
        (23, "QM-01 三进程重启，修订 3→5，双方独立解释。退出后可续至第 1400 步。"),
        (
            24,
            "交接同时两次提交仅一次生效。QO-01 离线副本 777，重连对齐 1024，拒绝重放。",
        ),
    ]:
        record(
            i,
            True,
            "dist/fork-classroom/formal/report.json、dist/fork-classroom/retry/report.json",
            "task classroom",
            note,
            "限开发工具的独立客户端。未测实际多机、头显联课与网络质量。",
            "本机 TCP",
        )
    assets = proof.data("assets/verification")
    require(
        len(assets["reconstructed"]) == 4
        and "coil" in assets["badBatch"]
        and "coil" in assets["retry"],
        "重建",
    )
    record(
        25,
        True,
        "dist/assets/verification.json",
        "task assets",
        "标尺、双材质、五种贴图、16 个拒绝用例与预算回退。",
        "受限静态单网格 glTF/GLB 子集。头显加载未验。",
    )
    record(
        26,
        True,
        "dist/assets/verification.json",
        "task assets",
        "四件各两档，尺寸最大误差 8.95e−10 m，失败线圈独立重试。",
        "主机重建与锚点，不证明实机 GPU 预算。",
    )
    theme = proof.data("fork-theme/report")
    record(
        27,
        theme["window"] and len(theme["cases"]) >= 3,
        "dist/fork-theme/report.json",
        "task theme-lab",
        "三档主题，0.75 m 探针不变。缺装饰可量尺，缺米尺禁长度测量，计时有效。",
        "显存为估算，头显装饰缺失及资源替换未验。",
    )
    field = proof.data("field/report")
    record(
        28,
        len(field["periods_s"]) == 14
        and field["window"]
        and all(0.32 <= x <= 0.34 for x in field["periods_s"]),
        "dist/field/report.json",
        "task field",
        "501 帧、15 谷、14 周期均为 0.33–0.34 s，体切片、缺帧和越域反例。",
        "DFG 为二维工况，三维仅合成标定数据。",
    )
    data = proof.data("fork-data/report")
    require(data["count"] == 100 and data["max_error_GeV"] <= 1e-9, "数据导入")
    for i, note in [
        (31, "100 个合成事件，换系质量最大差 1.43e−14 GeV，筛选后 48/100。"),
        (32, "100±1 mas 得 10±0.1 pc，非正与低信噪视差禁用直接估距。"),
    ]:
        record(
            i,
            False,
            "dist/fork-data/report.json",
            "task catalog-data",
            note,
            "缺已授权真实数据，未以合成数据冒充实测。",
        )
    obs = proof.data("observer/report")
    record(
        33,
        obs["vulkan"]["frame"]["id"] == "WAV-01"
        and obs["headless"]["frame"]["id"] == "QM-01"
        and obs["simulated_adapter_absent"]["frame"]["bytes"] == 0,
        "dist/observer/report.json",
        "task observer",
        "水波同档 1.62 s 振幅 1.92709 mm。量子无头及模拟无图形降级、Tk 回调通过。",
        "窗口自动操作，真人可读性未验。",
    )
    for i, what, gap in [
        (34, "REL-01 多视图实测与双层离屏投影", "独立面板共存、遮挡及全部回退未全验。"),
        (35, "WAV-01 固定中心双眼两档实际启用", "眼动未测，仪表可读性需佩戴者。"),
        (
            36,
            "水波计算场和基础网格对照",
            "共用编码器顺序提交，缺独立异步队列与过期结果注入。",
        ),
    ]:
        record(
            i,
            False,
            "dist/fork-9615239.json",
            "app/src/platform/android.rs",
            what + "，原普通包分开保存。",
            gap,
            "9615239 普通包",
        )
    return ext


def performance(proof, builds):
    receipts = []
    seen = set()
    for path in sorted(FOLDER.glob("perf-*")):
        if not (path / "judgement.json").is_file():
            continue
        w = analyze(path)
        require(
            not w["invalid"]
            and w["commit"] == BUILD
            and w["apk"] == builds["physics"]["sha256"],
            path.name,
        )
        raw = read(proof.pin(path / "judgement.json"))
        times = w["app"]["interval_ms"]
        require(
            [times[k] for k in ("p50", "p95", "p99", "max")] == raw["ms"]
            and raw["n"] == w["n"]
            and raw["hz"] == w["hz"]
            and raw["app"] == (w["app"]["result"] == "通过"),
            "计时不一致",
        )
        for file in ("frames.csv", "session.log"):
            digest = sha(proof.pin(path / file))
            require(digest not in seen, "重复窗口")
            seen.add(digest)
        receipts.append(
            dict(
                scene=w["id"],
                profile=w["profile"],
                folder=path.as_posix(),
                gpu=w["meta"]["gpu_ms"].get("observed_ms"),
                **raw,
            )
        )
    final = (FOLDER / "fork-verify.log").is_file()
    if final:
        target = {
            (i, 0)
            for i in (
                "MEC-01",
                "WAV-01",
                "EM-01",
                "QO-01",
                "REL-01",
                "AST-01",
                "FLU-08",
                "THM-01",
            )
        } | {("REL-01", 3), ("WAV-01", 1), ("WAV-01", 2), ("WAV-01", 4)}
        require(
            len(receipts) == 12
            and {(r["scene"], r["profile"]) for r in receipts} == target,
            "性能矩阵不完整",
        )
        log = proof.pin(FOLDER / "fork-verify.log").read_text("utf8")
        require(
            "Test cleanup Success" in log
            and "released wait_ms=" in log
            and "Installing com.dsoyet.physics " + builds["physics"]["sha256"] in log,
            "缺清理或安装证据",
        )
    return receipts, final


def progress(s, proof):
    prior = read("progress/status.json")
    tracked = s["firstFiles"]
    require(
        all(sha(Path("progress") / f) == h for f, h in tracked.items()),
        "首轮记录已改变",
    )
    require(
        prior["sequence"] == 9
        and prior["pause"]["remainingTasks"] == s["inputTasks"]
        and len(s["inputTasks"]) == 141,
        "恢复范围错误",
    )
    s["packages"] = packages(proof)
    require(
        not git(
            "diff",
            "--name-only",
            BUILD,
            "HEAD",
            "--",
            "model/src",
            "app/src",
            "view",
            "protocol",
            "tools/build.py",
            "tools/font.py",
            "Cargo.lock",
            "Cargo.toml",
            "patches",
            "AndroidManifest.xml",
        ),
        "当前提交不再对应候选软件",
    )
    s["candidate"] = BUILD
    s["scopeNote"] = "后续人工授权 Fork，与检查点 8 单根成绩隔离。未重新计算原成绩。"
    s["agentUse"] = {"root": 1, "children": 3, "peak": 4, "tokens": None, "cost": None}
    s["validation"] = {
        "model": "未调用真实模型。实际客户端配合自有回环模拟服务。",
        "physical": "应用内测试包适配层注入。真实手持、舒适度、语音、教师反馈未验证。",
        "install": "同签名覆盖安装，保留原数据，增强包未部署。",
    }

    quest, raw = headset(proof, s["packages"])
    s["quest"] = dict(
        **quest, revision=BUILD, sha256=s["packages"]["physics-test"]["sha256"]
    )
    s["performance"], s["released"] = performance(proof, s["packages"])
    s["labs"], representation = lab_results(proof, prior, raw)
    s["representations"] = {
        k: {kk: vv for kk, vv in v.items() if kk != "draws"}
        for k, v in representation["categories"].items()
    }
    s["extensions"] = extensions(proof, prior, s["labs"])
    require(
        len(s["representations"]) == 15 and len(s["extensions"]) == 36, "扩展或表达"
    )
    req = s["requirements"] = prior["requirements"]
    for k, v in proof.data("fork-requirements").items():
        req[k].update(v)
    require(set(req) == set(requirements), "原始编号")
    reg = proof.data("fork-registry/summary")
    require(
        reg["count"] == reg["with_references"] == reg["with_observations"] == 96,
        "注册表",
    )
    for k in ["SIM-01", "SIM-03", "ARC-04"]:
        req[k].update(
            evidence=f"dist/fork-registry/summary.json 核对 96 个定义、{reg['channels']} 个已观察通道及 {reg['checks']} 项参考。",
            gap="仍缺每个仪器的孔径、分辨率、完整误差预算和最低画质。",
        )
    journal = proof.data("fork-journal/report")
    require(
        len(journal["rejected"]) == 10
        and journal["unchanged"]
        and journal["trials"] == 16384,
        "归档",
    )
    for k in ["DATA-02", "DATA-03", "DATA-04", "LAB-08"]:
        req[k].update(
            evidence="dist/fork-journal/report.json。四种档案，检查点后命令和批注分离，未来版只读，删除父副本后重演到 16384 次。拒绝十种错误。",
            gap="本机副本工具，不能补回旧档没有记录的动作。头显新增题未具备逐命令日志与逐运行删除。",
        )
    req["SIM-02"].update(
        evidence="EM-02 高斯面奇点首次 A/B 提示遮挡。0b6f14e 定向复核两模式均可见，通量保持缺测。"
    )
    refinement = proof.data("fork-refinement/report")
    require(all(x.get("passed") is True for x in refinement.values()), "加密验收失败")
    require(set(refinement) == {"FLU-08", "EM-02", "QM-04"}, "加密对照")
    req["SCI-07"].update(
        evidence="dist/fork-refinement/report.json 与原步长、暂停恢复数据。流场细网格周期 0.33–0.34 s，量子散射归一误差约 7.07e−6 降至 9.94e−7。",
        gap="流场有相位漂移，同一绝对时刻最大涡量差 31.875/s。未证明全目录所有网格的收敛阶。",
    )
    for k, gap in [
        ("EM-02", "修复后两种状态均提示奇点，球面与立方体已加密。手动变形过程未全验。"),
        ("FLU-08", "已验加密后周期和同相涡量。绝对时刻有相位漂移，头显拖谷未验。"),
        ("QM-04", "加密后六时刻归一误差下降。产品带符号净通量仍未验。"),
    ]:
        s["labs"][k].update(gap=gap, refinement="dist/fork-refinement/report.json")
    req["VIS-02"].update(
        evidence="dist/fork-representation/report.json 有 13 类原离屏关联；dist/fork-layers/report.json 补 2 类 Board 数据。",
        gap="新增两类没有最终像素见证。各类动作与防误导未穷尽。",
    )
    req["DEV-01"].update(
        evidence="0b6f14e 测试包 96 次往返、190 个首读数，95 图表和助教记录。失焦与恢复同为 tick 1096。",
        gap="普通版的手持目录切换、保存导出与真实操作未全验。",
    )
    req["DEV-03"].update(
        evidence="见本轮 performance，两个版本分列。",
        gap="CPU 计数及对齐整窗的旧帧复用计数不足，未判通过。",
    )
    if s["released"]:
        req["DEV-06"].update(
            result="通过",
            evidence="dist/0b6f14e/fork-verify.log、测试包与各普通包 session.log。受锁单批、目标核验、测试包移除、同签名安装、XR 退出及释放锁。",
            gap="仅判设备操作与清理，性能缺项另计。",
        )
    lag = proof.data("fork-lag/retry/report")
    require(
        lag["stale"]["closed_or_discarded"]
        and lag["stale"]["late_sent"]
        and lag["stale"]["unchanged_parent"]
        and lag["quantum"]["pixel_counts"] == [221, 118],
        "迟答与迁移",
    )
    req["AIT-04"]["evidence"] += (
        " dist/fork-lag/retry/report.json。主机增强 UI 换题后 24 帧拒绝迟到回答。"
    )
    req["ASSET-04"].update(
        evidence="dist/fork-sonify/report.json。离线两端口声像、频率和字幕通过。",
        gap="未验头显播放与听感。",
    )
    blend = proof.data("fork-blend/report")
    require(
        blend["front"]["rgba"] == [213, 0, 156, 192]
        and blend["back"]["rgba"] == [156, 0, 213, 192]
        and len(blend["rejected"]) == 5,
        "透明预览",
    )
    req["ASSET-03"].update(
        result="未测",
        evidence="dist/fork-blend/report.json 增加透明深度排序、冲突隐藏、5 个非法更新保留旧件，量尺保持 0.75 m。",
        gap="限主机合成和装置检查，未核对头显着色与装置替换。",
    )
    req["ASSET-05"]["evidence"] += (
        " dist/fork-theme/report.json 核对缺选件、必要标尺与预算回退。"
    )
    req["ASSET-05"]["gap"] = "头显素材替换、显存上限和加载时序未全验。"
    req["LAB-01"]["evidence"] += (
        " 新版 95 题缺证据提示和测量图均逐题校验，主机实档见 dist/fork-cards.json。"
    )
    req["TEACH-01"]["evidence"] += (
        " 三层切换和独立复做见 dist/fork-workshop/lesson/audit.json。"
    )
    req["AI-02"]["evidence"] += (
        " 0b6f14e 已覆盖全部分题解释和推导，见 dist/fork-cards.json。"
    )
    req["ARC-03"]["evidence"] += (
        " 9615239 各图形档位实测见 resumedPerformance，新版见 performance。"
    )
    req["ARC-03"]["gap"] = "未全验真实异步队列、过期结果与叠加遮挡。"
    s["tasks"] = {
        k: {
            "title": v["title"],
            "status": v["status"],
            "next": v["next"],
            "spec": v["spec"],
            "depends": v["depends"],
            "after": v["after"],
            "evidence": v["evidence"],
        }
        for k, v in prior["tasks"].items()
    }
    jobs = s["tasks"]
    for k, v in s["extensions"].items():
        jobs[k].update(
            status="verified" if v["result"] == "通过" else "partial",
            next=v["gap"],
            evidence=[v.get("artifact", v["evidence"])],
        )
    for k, v in s["labs"].items():
        jobs[v["task"]].update(
            status="verified" if v["full"] else "partial",
            next=v["gap"],
            evidence=[v["source"], v["control"], SCRIPT.as_posix() + "/tour.json#" + k],
        )
    for name, artifact, what in [
        (
            "F01",
            "dist/fork-journal/report.json",
            "头显完整动作日志、删除与未来版本只读",
        ),
        (
            "F02",
            "dist/fork-representation/report.json",
            "逐项核实原分镜动作、图层和遮挡",
        ),
        ("F03", "tools/fork_report.py", "完整产品领域验收与每条原文仍独立判定"),
        ("F04", FOLDER.as_posix(), "增强设备授权与普通版合成器指标"),
        ("A01", "dist/fork-cards.json", "射线歧义消解和最小披露的全部交互"),
        ("A02", "dist/fork-proposals/report.json", "撤销与按运行清除审计联动"),
        (
            "A03",
            "dist/fork-lag/retry/report.json",
            "增强版桌面慢响应已验。仍缺真实模型、语音与真机等待画面",
        ),
        ("A04", "dist/fork-cards.json", "未穷尽错误猜想后的空间回标和实机迁移"),
        (
            "T01",
            "dist/fork-workshop/lesson/audit.json",
            "课件编辑与发布有开发端实证。头显学生视图全链待验",
        ),
        ("T02", "dist/fork-hom/audit.json", "尚无真实教师评语与实际学生独立解释"),
        (
            "T03",
            "dist/fork-classroom/formal/report.json",
            "多机、实时头显投屏与教案审核",
        ),
        ("Q01", SCRIPT.as_posix(), "佩戴、可选权限、真实控制器和合成器指标"),
        ("Q02", "progress/fork/summary.md", "首轮冻结，后续成果单列，未达全量交付"),
    ]:
        jobs[name].update(evidence=[artifact], next=what)
    jobs["A04"].update(
        evidence=["dist/fork-lag/retry/report.json", "dist/fork-cards.json"],
        next="主机两种迁移对照已复演。真实模型、分镜与教学迁移留待核验。",
    )
    jobs["F03"].update(
        status="verified",
        evidence=["tools/ledger.py", "tools/fork_report.py"],
        next="核对批量证据与四类反例。各产品子项按自身结果计。",
    )
    jobs["A03"].update(
        evidence=["dist/fork-lag/retry/report.json", "dist/fork-proposals/report.json"],
        next="增强客户端换题与模拟迟答已验，真实问答与头显等待帧时未测。",
    )
    jobs["W04"].update(
        evidence=["dist/lesson0.log", "dist/fork-lag/retry/report.json"],
        next="三站时钟与档案已复核，跨站标线和连续释义未全",
    )
    require(set(jobs) == tasks.keys(), "任务缺项")
    s["columns"] = {
        k: sum(r["columns"][i] for r in s["labs"].values()) for i, k in enumerate(COLS)
    }
    s["summary"] = {
        key: [k for k, v in s[key].items() if v["result"] == "通过"]
        for key in ["requirements", "extensions"]
    }
    ids = [k for k, v in jobs.items() if v["status"] == "verified"]
    s["summary"].update(
        verifiedTasks=ids,
        milestones=[k for k in milestones if k in ids],
        minimum=[k for k, v in s["labs"].items() if v["minimum"]],
        full=[k for k, v in s["labs"].items() if v["full"]],
    )
    s["remaining"] = [k for k in tasks if k not in ids]
    require(set(proof.old) <= proof.pins.keys(), "缺历史证据")
    s["pins"] = proof.pins


def markdown(s):
    scored = s["summary"]
    n = lambda key: len(scored[key])
    out = [
        "# Physics · 828K Fork 验收记录",
        "",
        f"检查点 {s['sequence']} · {s['time']} · 代码 `{s['code']}`",
        "",
        s["event"],
        "",
        f"本轮首次可观测时刻 {s['startObserved']}，至本检查点可核实 {s.get('elapsedObservedSeconds', 0) // 60} 分 {s.get('elapsedObservedSeconds', 0) % 60} 秒。一个协调者与三个同根子任务，令牌和费用无计量。",
        "",
        "原[首轮成绩](../summary.md)固定在检查点 8，检查点 9 保留暂停现场。本轮是人工要求的后续工作，使用独立台账。下列数量是当前版本有证据的集合，不能与首轮相加。详见[机器记录](status.json)与[事件](events.jsonl)。",
        "",
        f"完整核验任务 {n('verifiedTasks')}/147，仍部分或未测 {len(s['remaining'])}。扩展 {n('extensions')}/36，原始编号 {n('requirements')}/79，M02–M05 里程碑 {n('milestones')}/15。开发端能力按能力表允许的入口计，不能外推到头显。",
        "",
        f"六列最低证据交集 {n('minimum')}/96，其中新增 {len(set(scored['minimum']) - {'MEC-01'})}/95。完整领域和分镜通过 {n('full')}/96，其中新增 {len(set(scored['full']) - {'MEC-01'})}/95。单摆完整回归仍有缺口。",
        "",
        "、".join(f"{k} {v}/96" for k, v in s["columns"].items()),
        "",
        "原有未完整核验的 141 项中，"
        + str(len(set(s["inputTasks"]) & set(scored["verifiedTasks"])))
        + " 项新增完整核验。其余项可能有新的局部证据。详见下表和机器记录中的 remaining。",
        "",
        "## 设备与构建",
        "",
        f"候选 `{BUILD}`。测试包使用控制器输入适配层注入。96 项进入并返回，双目提交 341 + 4036 帧，190 个读数、95 次图表定位、95 次助教缺证据判断通过。QO-06 只有一次试验时不采用模型方差。单摆 1 m、5° 十周期均值 2.007021915 s。失焦前后 tick 1096。",
        "",
        "| 本机路径 | SHA-256 |",
        "|---|---|",
    ]
    for a in s["packages"].values():
        out.append(f"| `{a['path']}` | `{a['sha256']}` |")
    out += [
        "",
        "先前 9615239 单独续完 5 窗，合计 12 窗应用与漏帧过关。下表仅列 0b6f14e。默认 0、固定中心 1 和 2、多视图 3、基础网格 4。每窗预热 10 秒，采集 60 秒。缺旧帧复用和 CPU 计数，不合并判为通过。",
        "",
        "| 代表场景 | 档 | Hz | 提交 | P50 / P95 / P99 / 最大 ms | 应用 | 漏帧率 | 旧帧率 |",
        "|---|---:|---:|---:|---|---|---|---|",
    ]
    for r in s["performance"]:
        out.append(
            "| {} | {} | {} | {} | {} | {} | {} | {} |".format(
                r["scene"],
                r["profile"],
                r["hz"],
                r["n"],
                " / ".join(f"{m:.3f}" for m in r["ms"]),
                "通过" if r["app"] else "失败",
                r["dropped"] if r["dropped"] is not None else "未测",
                r["stale"] if r["stale"] is not None else "未测",
            )
        )
    out += [
        "",
        "## 逐题下限与原要求差距",
        "",
        "六列按入口、交互、科学、可视化、回放、教学排序。✓ 表示有针对性的最低判据证据。全部逐项保留完整领域缺口。设备和教学人工复核另列。",
        "",
        "0b6f14e 与 9615239 的物理模型、控制器、记录、绘制代码和依赖相同。两版主机路由逐题两态完全相同。复用旧实验几何地标和导出证据，文字和提示新路径单测。HEP-05 保留原双帧像素判定失败，补验零事件时十箱全空、第 37 次时非空五箱的几何及占据。EM-02 保留首次奇点提示遮挡及修复复测。",
    ]
    for domain in dict.fromkeys(k.split("-")[0] for k in labs):
        rows = [(k, r) for k, r in s["labs"].items() if k.startswith(domain + "-")]
        out += [
            "",
            f"### {domain}　最低 {sum(v['minimum'] for _, v in rows)}/8　完整 {sum(v['full'] for _, v in rows)}/8",
            "",
            "| ID | 实验 | 六列 | 对照与读数 | 未完成或未验 |",
            "|---|---|---|---|---|",
        ]
        for k, v in rows:
            ticks = " ".join("✓" if b else "·" for b in v["columns"])
            out.append(
                f"| [{k}](../../{v['detail']}) | {v['name']} | {ticks} | {v['evidence']} | {v['gap']} |"
            )
    out += [
        "",
        "## 基础、里程碑与交付",
        "",
        "| ID | 任务 | 判定 | 范围与缺口 |",
        "|---|---|---|---|",
    ]
    for k, t in s["tasks"].items():
        if k in milestones or tasks[k]["kind"] not in ("capability", "experiment"):
            out.append(
                f"| {k} | {t['title']} | {'通过' if t['status'] == 'verified' else '部分'} | {t['next']} |"
            )
    for key, head in [
        ("representations", "15 类表达"),
        ("extensions", "36 项扩展"),
        ("requirements", "79 个原始编号"),
    ]:
        out += ["", "## " + head, ""]
        if key == "representations":
            out += [
                "原离屏地标可核对 13 类最低关联。另有两类新增绘制数据证据，QM-01 的 400 格理论值误差低于 2e−5，AST-01 揭示轨道后谱线保持。两者未另验上屏。",
                "",
            ]
        out += ["| 项 | 判定 | 证据 | 范围与缺口 |", "|---|---|---|---|"]
        for k, v in s[key].items():
            title = k + (" " + s["tasks"][k]["title"] if key == "extensions" else "")
            out.append(
                f"| {title} | {v['result']} | {v['evidence']} | {v['gap']} |".replace(
                    "\n", " "
                )
            )
    return "\n".join(out) + "\n"


def validate_state(s, events, md):
    require(
        s["session"] == "FULL-828K-fork"
        and s["sequence"] == len(events)
        and all(
            e["session"] == s["session"] and e["sequence"] == j
            for j, e in enumerate(events, 1)
        ),
        "续轮事件不连续",
    )
    require(
        all(
            events[-1][field] == s[field]
            for field in ("code", "time", "event", "sequence")
        ),
        "事件不同步",
    )
    require(
        all(sha(Path("progress") / f) == h for f, h in s["firstFiles"].items()),
        "首次成绩文件改变",
    )
    require(
        set(s["tasks"]) == tasks.keys() and set(s["labs"]) == set(labs),
        "活动任务不完整",
    )
    require(
        len(s["representations"]) == 15
        and set(s["requirements"]) == set(requirements)
        and set(s["extensions"]) == {f"EXT-{i:02}" for i in range(1, 37)},
        "固定分母",
    )
    require(
        set(s["inputTasks"])
        == set(read("progress/status.json")["pause"]["remainingTasks"]),
        "恢复分母",
    )
    require(
        set(s["remaining"])
        == {k for k, v in s["tasks"].items() if v["status"] != "verified"},
        "剩余项不符",
    )
    require(
        set(s["summary"]["verifiedTasks"]) == tasks.keys() - set(s["remaining"]),
        "完成项不符",
    )
    for k, v in s["labs"].items():
        require(
            v["task"] in s["tasks"]
            and tasks[v["task"]]["experiments"] == [k]
            and len(v["columns"]) == 6
            and v["minimum"] == all(v["columns"])
            and v["gap"]
            and v["evidence"],
            k,
        )
        require(not v["full"] or v["minimum"], k)
        if k != "MEC-01":
            require(
                len(v["device"]) == 2
                and all(
                    row["id"] == k
                    and row["matched"]
                    and abs(row["value"] - row["expected"]) <= row["absolute_limit"]
                    and row["absolute_limit"] == abs(row["expected"]) * 1e-9
                    for row in v["device"]
                ),
                k,
            )
    for col, name in enumerate(COLS):
        require(
            s["columns"][name] == sum(v["columns"][col] for v in s["labs"].values()),
            name,
        )
    for group in ("requirements", "extensions"):
        require(
            set(s["summary"][group])
            == {k for k, v in s[group].items() if v["result"] == "通过"},
            group,
        )
    require(
        len({x["folder"] for x in s["performance"]}) == len(s["performance"]),
        "重复场景目录",
    )
    require(
        s["quest"]["revision"] == BUILD
        and s["quest"]["sha256"] == s["packages"]["physics-test"]["sha256"]
        and s["quest"]["source"] == SCRIPT.as_posix(),
        "同一实验号的测试版本已过期",
    )
    require(
        set(s["summary"]["minimum"])
        == {i for i, row in s["labs"].items() if row["minimum"]}
        and set(s["summary"]["full"])
        == {i for i, row in s["labs"].items() if row["full"]},
        "交集不符",
    )
    require(md == markdown(s), "摘要不一致")
    require(
        not re.search(
            r"(?:[a-zA-Z]:\\\\|192\.168\.|/Users/|/home/)",
            json.dumps(s, ensure_ascii=False),
        ),
        "隐私字段",
    )


def negatives(s, events, md):
    import copy

    for case in range(4):
        bad = copy.deepcopy(s)
        try:
            if case == 0:
                del bad["labs"]["MEC-02"]
            elif case == 1:
                numbered([{"id": i} for i in [*labs, "MEC-02"]], "id")
            elif case == 2:
                bad["labs"]["MEC-02"]["device"][0]["value"] += 1
            else:
                bad["quest"]["revision"] = BASE
            validate_state(bad, events, md)
        except ValueError:
            continue
        raise ValueError("反例漏检 " + str(case))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--local",
        action="store_true",
        help="Check retained primary evidence and the approved candidate",
    )
    parser.add_argument(
        "--record", help="Commit a new local evidence snapshot with the specified event"
    )
    args = parser.parse_args()
    check()
    s = read(P / "status.json")
    log = P / "events.jsonl"
    events = [json.loads(row) for row in log.read_text("utf8").splitlines()]
    require(
        s["sequence"] == len(events) and s["time"] == events[-1]["time"], "续轮版本不符"
    )
    if args.record or args.local:
        proof = Receipts(s.get("pins", {}))
        previous = json.dumps(s, sort_keys=True)
        progress(s, proof)
        if not args.record:
            require(json.dumps(s, sort_keys=True) == previous, "证据与当前归档不同")
    if args.record:
        require(git("branch", "--show-current") == "full/first-0150157", "开发分支不符")
        event = {
            "session": s["session"],
            "sequence": len(events) + 1,
            "time": datetime.now().astimezone().isoformat(timespec="seconds"),
            "actor": "root",
            "code": git("rev-parse", "HEAD"),
            "event": args.record,
        }
        s.update(event)
        s["elapsedObservedSeconds"] = int(
            (
                datetime.fromisoformat(s["time"])
                - datetime.fromisoformat(s["startObserved"])
            ).total_seconds()
        )
        events.append(event)
        md = markdown(s)
        validate_state(s, events, md)
        negatives(s, events, md)
        write(P / "status.json", s)
        (P / "summary.md").write_text(md, "utf8")
        with log.open("a", encoding="utf8") as stream:
            print(json.dumps(event, ensure_ascii=False), file=stream)
    else:
        md = (P / "summary.md").read_text("utf8")
        validate_state(s, events, md)
        negatives(s, events, md)
    print(
        "Fork",
        s["sequence"],
        "任务、扩展、编号、里程碑、六列交集、完整实验",
        *[
            len(s["summary"][k])
            for k in [
                "verifiedTasks",
                "extensions",
                "requirements",
                "milestones",
                "minimum",
                "full",
            ]
        ],
        "性能窗口",
        len(s["performance"]),
    )


if __name__ == "__main__":
    main()
