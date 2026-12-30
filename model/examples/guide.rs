//! Offline teacher preparation from an explicit pair of archived captures.
//! Never send an archive, teacher annotations or a student's writing to a provider.
use anyhow::{Context, Result, bail, ensure};
use model::{
    Run,
    lab::Recipe,
    mentor::{Evidence, inference::Job},
};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::Write,
    path::Path,
    time::{Duration, Instant},
};

const ASK: &str = "针对选中的模拟样本，写一个可由学生用仪器独立复验的中文追问。不要给出答案。";
#[derive(Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
struct Anchor {
    sample: String,
    tick: u64,
    quantity: String,
    unit: String,
    value: f64,
    direction: Option<bool>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lesson {
    schema: u32,
    experiment: String,
    model: String,
    run: u64,
    version: u32,
    selection: [u64; 2],
    anchors: Vec<Anchor>,
    question: String,
    transfer: String,
    teacher_note: String,
    assumptions: String,
    provider: Option<String>,
    candidate: Option<String>,
}
fn text(p: &str) -> Result<String> {
    ensure!(fs::metadata(p)?.is_file() && fs::metadata(p)?.len() <= model::MAX_BYTES as u64);
    Ok(fs::read_to_string(p)?)
}
fn save<T: Serialize>(path: &str, item: &T) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(item)?;
    let mut f = fs::File::create_new(path)?;
    f.write_all(&bytes)?;
    f.sync_all()?;
    Ok(())
}

fn evidence(input: &str, ids: [u64; 2]) -> Result<Evidence> {
    ensure!(
        ids[0] > 0 && ids[0] < ids[1],
        "请按先后次序选择两个不同的样本号"
    );
    if let Ok(r) = Recipe::restore(input) {
        let first = Evidence::selected(&r, ids[0], 1, false)?;
        let second = Evidence::selected(&r, ids[1], 1, false)?;
        let mut selected = first.clone();
        selected.samples.clear();
        // Keep only common public channels, two observations per quantity.
        for a in &first.samples {
            if let Some(b) = second
                .samples
                .iter()
                .find(|b| a.name == b.name && a.unit == b.unit && a.tick < b.tick)
            {
                selected.samples.extend([a.clone(), b.clone()]);
                if selected.samples.len() == 6 {
                    break;
                }
            }
        }
        ensure!(!selected.samples.is_empty(), "缺少可比较的公开样本，请补测");
        Ok(selected)
    } else {
        let r = Run::restore(input)?;
        let mut e = Evidence::gates(
            r.track(None),
            &[(ids[0] - 1).try_into()?, (ids[1] - 1).try_into()?],
            1,
            false,
        )?;
        e.controls.clear();
        Ok(e)
    }
}

fn draft(e: &Evidence, ids: [u64; 2], prompt: String) -> Result<Lesson> {
    ensure!(
        !prompt.trim().is_empty()
            && prompt.chars().count() <= 240
            && !prompt.chars().any(char::is_control)
    );
    let anchors = e
        .samples
        .iter()
        .map(|s| Anchor {
            sample: s.id.clone(),
            tick: s.tick,
            quantity: s.name.clone(),
            unit: s.unit.clone(),
            value: s.value,
            direction: s.negative,
        })
        .collect();
    Ok(Lesson {
        schema: 1,
        experiment: e.experiment.clone(),
        model: e.model.clone(),
        run: e.run,
        version: 1,
        selection: ids,
        anchors,
        question: e.question.clone(),
        transfer: prompt,
        teacher_note: e.hint(2),
        assumptions: e.limit.clone(),
        provider: None,
        candidate: None,
    })
}

fn verify(input: &str, lesson: &Lesson) -> Result<Evidence> {
    ensure!(
        lesson.schema == 1 && lesson.version > 0,
        "不兼容版本，仅可阅读原文"
    );
    let e = evidence(input, lesson.selection)?;
    let expected = draft(&e, lesson.selection, lesson.transfer.clone())?;
    ensure!(
        lesson.model == e.model
            && lesson.run == e.run
            && lesson.experiment == e.experiment
            && expected.anchors == lesson.anchors
            && expected.assumptions == lesson.assumptions,
        "样本、模型或假设已改变，不能沿用该教案"
    );
    ensure!(
        !lesson.question.trim().is_empty()
            && lesson.question.chars().count() <= 240
            && !lesson.question.chars().any(char::is_control)
    );
    Ok(e)
}

fn student(lesson: &Lesson) -> serde_json::Value {
    // Use an allowlist. Suggestions must first be reviewed and manually edited
    // into the assignment by the teacher. No hidden fields in the artifact.
    let points:Vec<_>=lesson.anchors.iter().map(|v|serde_json::json!({"sample":v.sample,"tick":v.tick,"quantity":v.quantity,"unit":v.unit})).collect();
    serde_json::json!({"schema":1,"experiment":lesson.experiment,"model":lesson.model,"version":lesson.version,
      "source":"模拟仪器 · 离线复验","questions":[lesson.question,"逐一回看两个时刻，抄录带单位读数，说明能否比较。",lesson.transfer],
      "checkpoints":points,"submit":["初始预测","样本号与计算","修订理由","迁移复验"]})
}
fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let get = |j| args.get(j).map(String::as_str).context("缺少参数");
    let input = text(get(1)?)?;
    match get(0)? {
        "draft" if args.len() == 6 => {
            let ids = [get(2)?.parse()?, get(3)?.parse()?];
            let e = evidence(&input, ids)?;
            save(get(5)?, &draft(&e, ids, get(4)?.into())?)
        }
        "preview" | "export" | "suggest" => {
            let mut lesson: Lesson = serde_json::from_str(&text(get(2)?)?)?;
            let e = verify(&input, &lesson)?;
            match get(0)? {
                "preview" if args.len() == 3 => {
                    println!("{}", serde_json::to_string_pretty(&student(&lesson))?)
                }
                "export" if args.len() == 5 && get(4)? == "--confirm" => {
                    save(get(3)?, &student(&lesson))?
                }
                "suggest" if args.len() == 5 || args.len() == 6 => {
                    let model = get(3)?;
                    println!(
                        "本机 Ollama · 127.0.0.1:11434 · {model} · 最多 180 tokens / 20 s\n{ASK}\n{}",
                        serde_json::to_string_pretty(&e)?
                    );
                    if args.len() == 5 {
                        return Ok(());
                    }
                    ensure!(
                        get(5)? == "--allow-local" && !Path::new(get(4)?).exists(),
                        "未授权或输出已存在"
                    );
                    let job = Job::start(&e, ASK, model, 11434, true)?;
                    let start = Instant::now();
                    loop {
                        if let Some(answer) = job.poll() {
                            lesson.candidate = Some(answer?);
                            lesson.provider = Some(model.into());
                            lesson.version = lesson.version.checked_add(1).context("版本号溢出")?;
                            save(get(4)?, &lesson)?;
                            break;
                        }
                        ensure!(
                            start.elapsed() < Duration::from_secs(22),
                            "推理超时，原稿未变"
                        );
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
                _ => bail!("请先预览，导出学生版须明确确认"),
            }
            Ok(())
        }
        _ => bail!(
            "draft RUN FIRST SECOND QUESTION NEW | preview RUN DRAFT | suggest RUN DRAFT MODEL NEW [--allow-local] | export RUN DRAFT NEW --confirm"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::{Action, Params, Source};
    #[test]
    fn public_pair_excludes_answers_and_rejects_rebinding() -> Result<()> {
        let mut r = Run::new(1, Params::default(), Source::Headless)?;
        r.apply(Action::Gate)?;
        r.advance(720);
        let source = r.json()?;
        let e = evidence(&source, [1, 2])?;
        ensure!(e.controls.is_empty());
        let mut d = draft(&e, [1, 2], "只改变释放角，结论会变吗？".into())?;
        d.candidate = Some("hidden".into());
        d.teacher_note = "answer".into();
        let blob = student(&d).to_string();
        ensure!(
            !["hidden", "answer", "direction", "value", "provider"]
                .iter()
                .any(|k| blob.contains(k))
        );
        verify(&source, &d)?;
        d.anchors[0].tick += 1;
        ensure!(verify(&source, &d).is_err());
        Ok(())
    }
    #[test]
    fn only_observed_common_quantities() -> Result<()> {
        let mut r = Recipe::new(12, 2, Source::Headless).unwrap();
        r.tick = 500;
        r.measure()?;
        r.tick = 1100;
        r.measure()?;
        let body = serde_json::to_string(&r)?;
        let e = evidence(&body, [1, 2])?;
        ensure!(e.samples.iter().all(|s| !s.name.ends_with("探头")));
        ensure!(evidence(&body, [1, 3]).is_err());
        Ok(())
    }
}
