//! MEC-01 uses the original gate event stream, not the generic Recipe clock.
use super::{RULE, save};
use anyhow::{Result, ensure};
use model::{Run, mentor::Evidence};
use protocol::{Action, HZ, Params, Source};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

const CASES: usize = 7;
const WINDOW: usize = 25;
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    first: Option<i8>,
    revisions: Vec<i8>,
    events: Vec<usize>,
    period_s: Option<f64>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    pendulum_gate_rule: u8,
    rounds: [Choice; CASES],
}
fn experiment(i: usize) -> Result<Run> {
    // The last task branches from the 0.5 m, 5° case. Only gravity changes.
    let p = Params {
        length_m: [0.25, 0.5, 1.0][if i == 6 { 1 } else { i % 3 }],
        angle_rad: if (3..6).contains(&i) {
            60f64.to_radians()
        } else {
            5f64.to_radians()
        },
        ..Params::default()
    };
    let mut run = if i == 6 {
        let parent = Run::new(2, p, Source::Example)?;
        parent.branch(
            7,
            Params {
                gravity_m_s2: p.gravity_m_s2 / 4.,
                ..p
            },
            Source::Example,
        )?
    } else {
        Run::new((i + 1) as u64, p, Source::Example)?
    };
    run.apply(Action::Gate)?;
    run.advance(36 * HZ);
    ensure!(run.track(None).events.len() >= WINDOW);
    Ok(run)
}

fn interval(run: &Run, ids: &[usize]) -> Result<f64> {
    ensure!(ids.len() == 11 && ids.iter().all(|n| (1..=WINDOW).contains(n)));
    let idx = ids.iter().map(|n| n - 1).collect::<Vec<_>>();
    let e = Evidence::gates(run.track(None), &idx, 1, false)?;
    ensure!(e.samples.iter().all(|y| y.negative == Some(true)));
    Ok(run.pair(idx[0], idx[10])? / 10.)
}
fn heading(i: usize, run: &Run) -> String {
    let p = run.track(None).params;
    format!(
        "## R{}　摆长 {} m，释放角 {:.0}°\n\n",
        i + 1,
        p.length_m,
        p.angle_rad.to_degrees()
    )
}

pub(super) fn generate(dir: &Path) -> Result<()> {
    let mut lesson = String::from(
        "# 光门上的单摆\n\n模拟一只静止释放的理想单摆，六轮重力相同。● 表示向负角穿过最低点，○ 表示反向。\n\n**直观**　摆长拉到四倍，长摆一次往返时短摆往返几次？先作预测，再利用下表修订。\n\n**定量**　比较相邻两次与相邻两次同向过门。提示一　从第一个实心点开始。提示二　找出十个完整往返的首尾时刻，保留全部同向点的编号。\n\n**进阶**　用前三轮给 T² 和摆长作过原点的直线拟合，估算重力。再用后三轮检验小角模型。哪种原因能解释两组偏差？\n\n纸面填写或在 gates.json 的 rounds 中按顺序作答。first 与 revisions 记录相对 R1 的周期方向，-1、0、1 分别为变短、难以区分、变长，可跳过。events 填事件序号，period_s 填平均周期，单位为秒，保留六位小数。\n\n",
    );
    let mut transfer = String::from(
        "# 独立迁移练习\n\n与 R2 相比只改变重力。请独立测量十次往返的平均周期，记录选取的事件编号并说明依据。首次预测 ______　修订 ______　周期 ______ s　计算过程与解释 ____________________\n\n",
    );
    let mut key = String::from(
        "# 单摆复核稿\n\nMEC-01，过门规则第 1 版。使用 240 Hz 非线性单摆的插值事件，独立制备，静止释放，无阻尼。先发训练页，收回后再发迁移页。预测只记录，不按猜测方向评分。原始选区和数值另由 check-gates 校验。小角反演及解释交教师审阅。\n\n",
    );
    for i in 0..CASES {
        let run = experiment(i)?;
        let h = heading(i, &run);
        let sheet = if i == 6 { &mut transfer } else { &mut lesson };
        *sheet += &h;
        *sheet += "|事件|方向|时刻（s）|\n|---:|---|---:|\n";
        let track = run.track(None);
        for e in track.events.iter().take(WINDOW) {
            let sign = if e.negative { "●" } else { "○" };
            *sheet += &format!("|{}|{sign}|{:.10}|\n", e.sample_id, e.time_s);
        }
        *sheet += "\n编号 ______　计算过程 _____________________　周期 ______ s\n\n";
        let ids = track
            .events
            .iter()
            .filter(|e| e.negative)
            .map(|e| e.sample_id as usize)
            .take(11)
            .collect::<Vec<_>>();
        let period = interval(&run, &ids)?;
        key += &h;
        key += &format!(
            "重力 {} m/s²。示例选区 R{} 的 {:?}，首尾差除以十，平均周期 {period:.6} s。\n\n",
            track.params.gravity_m_s2,
            i + 1,
            ids
        );
    }
    key += "[ ] 事件方向与选区　[ ] 复算　[ ] 解释　[ ] 迁移独立完成\n\n评语及理由 ____________________\n";
    let blank = Answer {
        pendulum_gate_rule: RULE,
        rounds: Default::default(),
    };
    fs::create_dir(dir)?;
    let student = dir.join("student");
    let teacher = dir.join("teacher");
    fs::create_dir(&student)?;
    fs::create_dir(&teacher)?;
    save(&student.join("training.md"), lesson)?;
    save(&student.join("transfer.md"), transfer)?;
    save(
        &student.join("gates.json"),
        serde_json::to_vec_pretty(&blank)?,
    )?;
    save(&teacher.join("review.md"), key)?;
    println!("已生成七轮模拟过门记录。请分开发放训练页和迁移页。");
    Ok(())
}
pub(super) fn check(bytes: &[u8]) -> Result<String> {
    let answers: Answer =
        serde_json::from_slice(bytes).map_err(|_| anyhow::anyhow!("未识别的过门作答"))?;
    ensure!(answers.pendulum_gate_rule == RULE, "复核规则不兼容");
    let mut review = String::from(
        "# 单摆匿名复核\n\n过门规则第 1 版。重新计算每一轮光门事件。只复核选区与平均周期，不能证明作答时是否获得提示。\n\n",
    );
    for (i, a) in answers.rounds.iter().enumerate() {
        ensure!(
            a.revisions.len() <= 20
                && (a.first.is_some() || a.revisions.is_empty())
                && a.first
                    .iter()
                    .chain(&a.revisions)
                    .all(|n| (-1..=1).contains(n))
        );
        ensure!(a.events.len() <= WINDOW && a.period_s.is_none_or(|t| t.is_finite() && t >= 0.));
        let run = experiment(i)?;
        review += &heading(i, &run);
        let first = a.first.map_or("跳过".into(), |x| x.to_string());
        review += &format!(
            "预测 {first}，修订 {:?}，引用本轮事件 {:?}。\n\n",
            a.revisions, a.events
        );
        if a.events.is_empty() {
            review += "待补选区。\n\n";
        } else if let Ok(t) = interval(&run, &a.events) {
            let supplied = match a.period_s {
                Some(y) if format!("{y:.6}") == format!("{t:.6}") => "按六位小数一致",
                Some(_) => "请复查时间差、间隔数与单位",
                None => "待补周期",
            };
            review += &format!("方向与间隔正确。首尾时差除以十得到 {t:.6} s，{supplied}。\n\n");
        } else {
            review += "选区不符。核对是否有连续十一枚负向过门记录，避免重复、漏点和反向过门。\n\n";
        }
    }
    review += "教师采纳或驳回及理由 ____________________\n";
    Ok(review)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transfer_uses_new_gravity_and_ten_full_periods() -> Result<()> {
        let ids = (1..=21).step_by(2).collect::<Vec<_>>();
        let base = experiment(1)?;
        let other = experiment(6)?;
        let t = interval(&other, &ids)?;
        assert!((t / interval(&base, &ids)? / 2. - 1.).abs() <= 0.005);
        let mut a = Answer {
            pendulum_gate_rule: RULE,
            rounds: Default::default(),
        };
        a.rounds[6].events = ids;
        a.rounds[6].period_s = Some(t);
        assert!(check(&serde_json::to_vec(&a)?)?.contains("按六位小数一致"));
        a.rounds[6].events[1] -= 1;
        assert!(check(&serde_json::to_vec(&a)?)?.contains("选区不符"));
        Ok(())
    }
}
