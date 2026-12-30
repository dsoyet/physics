//! Reuse host input-path observations. This checks a teaching workflow only.
//! It is neither a numerical oracle nor evidence of human learning or headset input.
use super::*;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct PathCase {
    id: String,
    question: String,
    a: Recipe,
    b: Recipe,
    resume: Recipe,
    cursor: u64,
    missing: String,
    hint: String,
    explanation: String,
    keys: Vec<String>,
    source: String,
}

fn input(src: &Path, id: &str) -> Result<PathCase> {
    let raw = read(
        src.join(format!("{id}.json"))
            .to_str()
            .context("未识别的目录")?,
    )?;
    let case: PathCase =
        serde_json::from_slice(&raw).map_err(|_| anyhow::anyhow!("主机记录不可读"))?;
    let PathCase { a, b, resume, .. } = &case;
    ensure!(
        case.source == "host synthetic right trigger" && case.id == id,
        "来源不符"
    );
    for r in [a, b, resume] {
        ensure!(r.experiment == id && matches!(r.source, protocol::Source::Headless));
        Recipe::restore(&serde_json::to_string(r)?)
            .map_err(|_| anyhow::anyhow!("原始样本不能复算"))?;
    }
    ensure!(a.samples.len() == 1 && b.samples.len() == 1 && resume.samples.len() == 2);
    ensure!(
        a.tick == b.tick
            && a.tick > case.cursor
            && a.tick < resume.tick
            && a.samples[0].tick == a.tick
            && b.samples[0].tick == b.tick
            && resume.samples[1].tick == resume.tick
            && b.parent == Some((a.run_id, case.cursor))
            && a.params[0] != b.params[0]
            && a.params[1..] == b.params[1..]
            && a.seed == b.seed
            && a.run_id == resume.run_id
            && a.params == resume.params
            && a.seed == resume.seed
            && a.samples[0] == resume.samples[0],
        "分支或续做不符"
    );
    let spec = lookup(a.index()?).context("未注册")?.0;
    let name = &a.samples[0].readings[0].0;
    ensure!(
        case.question == spec.question
            && case.missing.contains("证据不足")
            && case.hint.contains("#1 ")
            && case.hint.contains(name)
            && case.explanation.contains(spec.question)
            && case.explanation.contains(name)
            && case.explanation.contains("#s1.0"),
        "缺少原题或样本引用"
    );
    let closed = case
        .keys
        .iter()
        .rposition(|key| key == "Mentor(13)")
        .context("未关闭助教")?;
    let tail = &case.keys[closed + 1..];
    ensure!(
        case.keys[..closed].iter().any(|s| s == "Mentor(3)")
            && !tail.iter().any(|s| s.starts_with("Mentor("))
            && tail.iter().any(|s| s.starts_with("Change("))
            && tail.iter().any(|s| s == "Load")
            && tail.iter().filter(|s| s.as_str() == "Sample").count() >= 2,
        "助教关闭后未见调参与取样"
    );
    Ok(case)
}

fn one(src: &Path, dir: &Path, id: &str) -> Result<Value> {
    let case = input(src, id)?;
    let a = &case.a;
    let b = &case.b;
    let resume = &case.resume;
    let (x, y) = (a.params[0], b.params[0]);
    let mut cards = vec![];
    for r in [a, resume] {
        let mut c = Card::pin(r, r.tick)?;
        c.range = [x.min(y), x.max(y)];
        c.transfer = !cards.is_empty();
        // Test with a private canary. The public side receives no archive.
        c.answer = "PRIVATE_ANSWER_DO_NOT_COPY".into();
        cards.push(c);
    }
    let lesson = Lesson {
        schema: 1,
        version: 1,
        cards,
    };
    let (blank, sheet, key) = draft(&lesson)?;
    let public = serde_json::to_string_pretty(&blank)?;
    let second = sheet.split_once("## T2 · 迁移").context("缺迁移页")?.1;
    ensure!(
        sheet.contains(&case.question)
            && !second.contains("提示")
            && !sheet.contains("PRIVATE_ANSWER_DO_NOT_COPY"),
        "题意或分层不符"
    );
    for field in [
        "answer",
        "hint",
        "rubric",
        "seed",
        "run_id",
        "predictions",
        "samples",
        "PRIVATE_ANSWER_DO_NOT_COPY",
    ] {
        ensure!(!public.contains(field), "学生副本出现受限字段");
    }
    // Replay from the distributed format, reversing A/B in the later exercise.
    // No explanation, prediction or proposed student judgment is generated.
    let mut p: Practice = serde_json::from_str(&public)?;
    p.tasks[0].settings = vec![x, y];
    p.tasks[1].settings = vec![y, x];
    let log = repeat(p)?;
    let mut checked = vec![];
    for (name, r, index, step, k) in [
        ("a", a, 0, 0, 0),
        ("b", b, 0, 0, 1),
        ("resume", resume, 1, 1, 1),
    ] {
        let expected = sample_at(r, index)?;
        let got = &log.samples[step][k];
        ensure!(
            expected.channel == got.channel
                && expected.unit == got.unit
                && expected.value == got.value
                && expected.trials == got.trials
                && got.seq == 1,
            "离线读数未复现"
        );
        checked.push(json!({"path":name,"seq":expected.seq,"tick":r.tick,
            "replay":reference(step,k,got),"channel":got.channel,"unit":got.unit,
            "expected":expected.value,"measured":got.value,"trials":got.trials}));
    }
    let target = dir.join(id);
    fs::create_dir(&target)?;
    let student = target.join("student");
    let teacher = target.join("teacher");
    fs::create_dir(&student)?;
    fs::create_dir(&teacher)?;
    save(&student.join("practice.json"), public)?;
    save(&student.join("worksheet.md"), sheet)?;
    save(&teacher.join("review.md"), key)?;
    save(
        &teacher.join("simulation.json"),
        serde_json::to_vec_pretty(&log)?,
    )?;
    let spec = lookup(a.index()?).context("未注册")?.0;
    let primary = &a.samples[0].readings[0];
    Ok(
        json!({"id":id,"model":a.model,"question":spec.question,"status":"通过",
        "missing":"证据不足","citation":"#s1.0","cited_reading":primary,
        "closed_before_change":true,"transfer_hint":false,"teacher_answer_in_packet":false,
        "control":spec.params[0].name,"unit":spec.params[0].unit,"settings":[x,y],
        "checked":checked,"new_branch":log.samples[1][0],
        "same_value":log.samples[0][0].value==log.samples[0][1].value}),
    )
}

pub(super) fn run(src: &Path, dir: &Path, ids: &[String]) -> Result<()> {
    let all = &CATALOG[1..];
    ensure!(
        ids.iter()
            .enumerate()
            .all(|(i, s)| all.iter().any(|(id, _)| id == s) && !ids[..i].contains(s)),
        "实验未登记或重复"
    );
    fs::create_dir(dir)?;
    let mut cases = vec![];
    let mut matched = 0;
    for &(id, _) in all {
        if !ids.is_empty() && !ids.iter().any(|s| s == id) {
            continue;
        }
        let row = match one(src, dir, id) {
            Ok(entry) => {
                matched += 1;
                entry
            }
            Err(e) => {
                eprintln!("{id} 复核未通过，{e}");
                json!({"id":id,"status":"失败","reason":e.to_string()})
            }
        };
        cases.push(row);
    }
    let n = cases.len();
    let audit = json!({
        "rule": RULE,
        "scope":"主机合成触发器与离线模拟。只审核本地提示、缺证据、关闭助教后重做，未验证真实学生、模型或头显。",
        "inputs":"task paths 的逐项存档。按 ID 取 a、b、resume，学生副本隐藏答案及迁移提示，变式取续做时刻并交换对照次序。",
        "criterion":"题目、样本引用、来源与操作顺序一致。三项公开读数按名称、单位、值、适用分母精确复现。新分支无归档参照，不计科学验证。",
        "tolerance":0,"matched":matched,"attempted":n,"cases":cases
    });
    save(&dir.join("audit.json"), serde_json::to_vec_pretty(&audit)?)?;
    println!("匿名复验 {matched}/{n}，仅为主机工具链与模拟数据。");
    ensure!(matched == n, "请查看 audit.json 中的失败条目");
    Ok(())
}
