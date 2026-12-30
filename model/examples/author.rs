//! EXT-14/15. An editable, bounded pendulum lesson. Only the teacher sees
//! the draft and unlocked answers. Playback uses immutable recorded ticks.
use anyhow::{Context, Result, bail, ensure};
use model::{
    Run,
    mentor::{Evidence, inference::Job},
};
use protocol::{Action, HZ, Source};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::Write,
    path::Path,
    time::{Duration, Instant},
};

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Shot {
    topic: String,
    anchor: String,
    layer: String,
    pause: bool,
    question: String,
    hint: String,
    teacher: String,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Draft {
    schema: u8,
    model: String,
    apparatus: String,
    origin: u64,
    prompt: String,
    length_m: f64,
    gravity_m_s2: f64,
    angle_rad: f64,
    counter_angle_deg: f64,
    license: String,
    version: u32,
    shots: Vec<Shot>,
    suggestion: Option<(String, String)>,
}
const LICENSE: &str = "Physics 自制矢量示意 · 仅限本地教学";
const MODEL: &str = "pendulum-nonlinear@1";
const ASK: &str = "为选中的过门事件提出一个可验证的问题。不要透露周期、方向或答案。";
fn read(path: &str) -> Result<String> {
    ensure!(fs::metadata(path)?.is_file() && fs::metadata(path)?.len() <= model::MAX_BYTES as u64);
    Ok(fs::read_to_string(path)?)
}
fn save(path: &str, bytes: &[u8]) -> Result<()> {
    let mut out = fs::File::create_new(path)?;
    out.write_all(bytes)?;
    out.sync_all()?;
    Ok(())
}
fn make(run: &Run, prompt: &str) -> Result<Draft> {
    ensure!(!prompt.trim().is_empty() && prompt.chars().count() <= 240);
    let t = run.track(None);
    let p = t.params;
    let mut other = if p.angle_rad.abs() > 0.4 { 5. } else { 60. };
    if let Some((prefix, _)) = prompt.split_once('°') {
        let num: String = prefix
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        other = num.parse().context("请在角度符号前写数值")?;
    }
    let phase = prompt.contains("半周期") || prompt.contains("方向");
    let mut shots = vec![];
    for (topic, anchor, layer, q, h, n) in [
        (
            "预测",
            "摆球",
            "摆角",
            if phase {
                "第二次过门时，摆球是否已经完成一次往返？"
            } else {
                "换一个释放角，同一根绳子的十次往返用时会变吗？"
            },
            "先标出释放位置和初速度。",
            "静止释放。计时从第一个负向过门起。",
        ),
        (
            "起点",
            "光门",
            "事件",
            "此时能开始计数吗？",
            "记下穿过光门时的方向。",
            "起点只确定时间零点。",
        ),
        (
            "反向",
            "光门",
            "事件",
            "这两个时间戳足以量出一个完整周期吗？",
            "比较光门两次记录的运动方向。",
            "反向过门间隔是半周期。",
        ),
        (
            "计时",
            "时间轴",
            "事件",
            "哪些点可以组成十个完整往返？",
            "让起点和终点的运动方向相同。",
            "连续 11 个同向时间戳只有 10 个间隔。",
        ),
        (
            "反例",
            "摆球",
            "对照",
            "只改变释放角。两组过门时刻在哪里分开？",
            "核对摆长和重力，再用相同方向的事件复算。",
            "小角周期与振幅无关的近似在大摆角下产生系统偏差。",
        ),
    ] {
        shots.push(Shot {
            topic: topic.into(),
            anchor: anchor.into(),
            layer: layer.into(),
            pause: true,
            question: q.into(),
            hint: h.into(),
            teacher: n.into(),
        })
    }
    if prompt.contains("能量") {
        shots[1].layer = "能量".into();
        shots[1].question = "过门时动能与势能各处在什么位置？".into();
    }
    Ok(Draft {
        schema: 1,
        model: MODEL.into(),
        apparatus: if prompt.contains("单摆") || prompt.contains("光门") || prompt.contains("过门")
        {
            "MEC-01"
        } else {
            "未登记"
        }
        .into(),
        origin: t.now.run_id,
        prompt: prompt.into(),
        length_m: p.length_m,
        gravity_m_s2: p.gravity_m_s2,
        angle_rad: p.angle_rad,
        counter_angle_deg: other,
        license: LICENSE.into(),
        version: 1,
        shots,
        suggestion: None,
    })
}
fn measure(t: protocol::Track) -> Result<(Vec<usize>, f64)> {
    let indices = t
        .events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.negative)
        .take(11)
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    ensure!(
        indices.len() == 11 && indices.windows(2).all(|p| p[1] == p[0] + 2),
        "缺连续十一枚负向事件"
    );
    let period = (t.events[indices[10]].time_s - t.events[indices[0]].time_s) / 10.;
    let (mut x, mut y) = (1., (t.params.angle_rad / 2.).cos());
    for _ in 0..8 {
        (x, y) = ((x + y) / 2., (x * y).sqrt());
    }
    let reference = std::f64::consts::TAU * (t.params.length_m / t.params.gravity_m_s2).sqrt() / x;
    ensure!((period / reference - 1.).abs() <= 0.005, "AGM 基准未通过");
    Ok((indices, period))
}
fn track(t: protocol::Track, indices: &[usize]) -> Value {
    let end = t.events[indices[10]].tick;
    json!({"length":t.params.length_m,"angle":t.params.angle_rad.to_degrees(),"g":t.params.gravity_m_s2,
      "frames":t.history.iter().take(end as usize+1).map(|s|[s.theta,s.omega]).collect::<Vec<_>>(),
      "marks":t.events.iter().take(indices[10]+1).map(|e|json!([e.tick,e.sample_id,e.time_s,e.negative])).collect::<Vec<_>>()})
}
fn lesson(run: &Run, d: &Draft, teacher: bool) -> Result<Value> {
    let a = run.track(None);
    ensure!(
        d.schema == 1
            && d.model == MODEL
            && d.apparatus == "MEC-01"
            && d.origin == a.now.run_id
            && d.version > 0,
        "装置、版本或运行不符"
    );
    ensure!(d.license == LICENSE, "示意图无本地使用许可");
    ensure!(
        a.params.length_m == d.length_m
            && a.params.gravity_m_s2 == d.gravity_m_s2
            && a.params.angle_rad == d.angle_rad,
        "原运行参数只读"
    );
    ensure!(d.shots.len() == 5);
    let (idx, pa) = measure(a)?;
    let mut p = a.params;
    p.angle_rad = d.counter_angle_deg.to_radians();
    ensure!(
        p.valid() && p.angle_rad > 0. && ((p.angle_rad > 0.4) != (a.params.angle_rad.abs() > 0.4)),
        "请配对小角与大角"
    );
    let mut branch = run.branch(
        d.origin.checked_add(1).context("运行编号")?,
        p,
        Source::Example,
    )?;
    branch.apply(Action::Gate)?;
    branch.advance(model::MAX_TICKS);
    let b = branch.track(None);
    let (counter, pb) = measure(b)?;
    let mut shots = vec![];
    let stops = [
        0,
        a.events[idx[0]].tick,
        a.events[idx[0] + 1].tick,
        a.events[idx[10]].tick,
        b.events[counter[10]].tick,
    ];
    let source = make(run, "单摆")?;
    for (i, shot) in d.shots.iter().enumerate() {
        ensure!(
            shot.topic == source.shots[i].topic
                && matches!(shot.anchor.as_str(), "摆球" | "光门" | "时间轴")
                && matches!(shot.layer.as_str(), "事件" | "摆角" | "对照" | "能量"),
            "未知镜次、装置或图层"
        );
        for s in [&shot.hint, &shot.question, &shot.teacher] {
            ensure!(
                !s.trim().is_empty()
                    && s.chars().count() <= 200
                    && !s.chars().any(char::is_control),
                "字幕无效"
            );
        }
        // Student data is constructed explicitly. Edited teacher-only notes,
        // the source prompt, inference drafts and computed answers stay out.
        let mut public = json!({"topic":shot.topic,"question":shot.question,"hint":shot.hint,"anchor":shot.anchor,"layer":shot.layer,"pause":shot.pause,"tick":stops[i],"track":usize::from(i==4)});
        if teacher {
            public["note"] = json!(shot.teacher)
        }
        shots.push(public);
    }
    let mut result = json!({"version":d.version,"hz":HZ,"shots":shots,"tracks":[track(a,&idx),track(b,&counter)],"license":d.license,"model":MODEL});
    if teacher {
        result["teacher"] = json!({"period":[pa,pb],"run":d.origin,"suggestion":d.suggestion,"costTicks":model::MAX_TICKS});
    }
    Ok(result)
}
fn html(content: &Value) -> String {
    let safe = content
        .to_string()
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026");
    include_str!("author/player.html").replace("__LESSON__", &safe)
}
fn main() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    ensure!(
        args.len() >= 2,
        "draft RUN PROMPT NEW.json | preview RUN DRAFT NEW.html | adopt RUN DRAFT NEW.html --confirm | evidence RUN | suggest RUN DRAFT MODEL NEW.json --confirm-local"
    );
    let run = Run::restore(&read(&args[1])?)?;
    match args[0].as_str() {
        "draft" if args.len() == 4 => {
            let d = make(&run, &args[2])?;
            save(&args[3], &serde_json::to_vec_pretty(&d)?)?;
            if let Err(err) = lesson(&run, &d, true) {
                println!("保留草稿，无法采用。{err}")
            } else {
                println!(
                    "草稿，5 镜。离线模拟一条对照，最多 {0} 步。可编辑对照角、问题、图层、锚点与停顿。",
                    model::MAX_TICKS
                )
            }
        }
        "preview" | "student" | "adopt" => {
            let adopt = args[0] == "adopt";
            ensure!(
                if adopt {
                    args.len() == 5 && args[4] == "--confirm"
                } else {
                    args.len() == 4
                },
                "采用需教师确认"
            );
            let d: Draft = serde_json::from_str(&read(&args[2])?)?;
            let data = lesson(&run, &d, args[0] == "preview")?;
            ensure!(Path::new(&args[3]).extension().is_some_and(|e| e == "html"));
            let page = html(&data);
            save(&args[3], page.as_bytes())?;
            println!(
                "本地{}，版本 {}，5 镜，原记录只读。",
                if adopt { "学生课件" } else { "预览" },
                d.version
            );
        }
        "evidence" | "suggest" => {
            let t = run.track(None);
            let (idx, _) = measure(t)?;
            let e = Evidence::gates(t, &idx[..2], 1, false)?;
            if args[0] == "evidence" {
                println!("{}", json!({"selected":e,"question":ASK}));
                return Ok(());
            }
            ensure!(args.len() == 6 && args[5] == "--confirm-local");
            let mut d: Draft = serde_json::from_str(&read(&args[2])?)?;
            lesson(&run, &d, true)?;
            let job = Job::start(&e, ASK, &args[3], 11434, true)?;
            let start = Instant::now();
            loop {
                if let Some(out) = job.poll() {
                    d.suggestion = Some((args[3].clone(), out?));
                    save(&args[4], &serde_json::to_vec_pretty(&d)?)?;
                    break;
                }
                ensure!(start.elapsed() < Duration::from_secs(22));
                std::thread::sleep(Duration::from_millis(90));
            }
        }
        _ => bail!("参数无效，未写入"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::Params;

    #[test]
    fn locked_material_and_unmeasured_drafts_are_not_adopted() -> Result<()> {
        let mut r = Run::new(9, Params::default(), Source::Example)?;
        let d = make(&r, "单摆半周期 60°")?;
        ensure!(lesson(&r, &d, true).is_err());
        r.apply(Action::Gate)?;
        r.advance(3000);
        let snapshot = r.json()?;
        for (key, val) in [
            ("apparatus", json!("unregistered")),
            ("version", json!(0)),
            ("origin", json!(88)),
            ("counter_angle_deg", json!(5)),
            ("license", json!("")),
        ] {
            let mut changed = serde_json::to_value(&d)?;
            changed[key] = val;
            ensure!(lesson(&r, &serde_json::from_value(changed)?, false).is_err());
        }
        let mut edit = d.clone();
        edit.shots[0].teacher = "教师答案不得出现在学生端".into();
        edit.shots[1].question = "</script><script>bad()</script>".into();
        edit.suggestion = Some(("mock".into(), "未审阅".into()));
        let student = lesson(&r, &edit, false)?;
        let teacher = lesson(&r, &edit, true)?;
        ensure!(
            student["tracks"] == teacher["tracks"]
                && student["shots"].as_array().unwrap().len() == 5
        );
        let output = html(&student);
        ensure!(
            !output.contains("教师答案不得")
                && !output.contains("未审阅")
                && !output.contains("<script>bad")
        );
        for i in [4, 1, 0, 3, 2, 4] {
            let step = &student["shots"][i];
            let frames = &student["tracks"][step["track"].as_u64().unwrap() as usize]["frames"];
            ensure!(frames[step["tick"].as_u64().unwrap() as usize].is_array());
        }
        ensure!(snapshot == r.json()?);
        Ok(())
    }
}
