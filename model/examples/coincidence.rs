//! QO-01 host instrument. One raw trial index names both detector views.
//! The classifier sees public counts only, never the controller or its seed.
use anyhow::{Context, Result, bail, ensure};
use model::{
    course::Hom,
    lab::{CATALOG, Recipe, qo, uniform},
    mentor::Scan,
};
use protocol::Source;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, io::Write, path::Path};

const OUTPUT: &str = "dist/coincidence";
const USAGE: &str = "task coincidence 运行两个离线模拟样例
task coincidence -- preview 种子 [起点fs 终点fs 每点试次 [执行点数]] 仅预览，退出即拒绝
task coincidence -- scan 种子 [起点fs 终点fs 每点试次 [执行点数]] 确认采样
task coincidence -- calibrate 档案.json [平行通过数 总数] 缺参数时模拟独立偏振分析器
task coincidence -- view 档案.json zero或时延fs pnr或threshold或both [首试次 末试次]
时延按 10 fs 网格，默认 -300 至 300 fs，每点 4096 次。试次从 1 起。";

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Grid {
    seed: u32,
    low: i32,
    high: i32,
    n: u32,
    take: usize,
}

#[derive(Debug, Serialize)]
struct Choice {
    fs: i32,
    prediction: [f64; 2],
    combined_se: f64,
    separation: f64,
}

impl Grid {
    fn parse(args: &[String]) -> Result<Self> {
        ensure!(matches!(args.len(), 1 | 4 | 5), USAGE);
        let (low, high, n) = if args.len() == 1 {
            (-300, 300, 4096)
        } else {
            (args[1].parse()?, args[2].parse()?, args[3].parse()?)
        };
        let mut grid = Self {
            seed: args[0].parse()?,
            low,
            high,
            n,
            take: 0,
        };
        grid.take = args
            .get(4)
            .map(|s| s.parse())
            .transpose()?
            .unwrap_or(grid.rank()?.len());
        grid.rank()?;
        Ok(grid)
    }

    fn rank(self) -> Result<Vec<Choice>> {
        ensure!(
            (-300..=300).contains(&self.low)
                && (self.low..=300).contains(&self.high)
                && self.low % 10 == 0
                && self.high % 10 == 0
                && (1..=4096).contains(&self.n),
            "范围、步长或试次超限"
        );
        let mut grid = vec![];
        for fs in (self.low..=self.high).step_by(10) {
            // A replayed prefix of the nominal pulse train adds no evidence.
            if fs == 0 && self.n <= 64 {
                continue;
            }
            let t = fs as f64;
            let a = (1. - (-((t + 60.) / 100.).powi(2)).exp()) / 2.;
            let b = (1. - 0.5 * (-(t / 100.).powi(2)).exp()) / 2.;
            let se = ((a * (1. - a) + b * (1. - b)) / self.n as f64).sqrt();
            grid.push(Choice {
                fs,
                prediction: [a, b],
                combined_se: se,
                separation: (a - b).abs() / se,
            });
        }
        ensure!(
            !grid.is_empty() && self.take <= grid.len(),
            "无新测点或超出计划点数"
        );
        grid.sort_by(|a, b| b.separation.total_cmp(&a.separation));
        Ok(grid)
    }

    fn key(self) -> String {
        format!(
            "{}_{}_{}_{}_{}",
            self.seed, self.low, self.high, self.n, self.take
        )
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    recipe: Recipe,
    // One digit per joint event, D photon number. C + D = 2 in this ideal model.
    d: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    grid: Grid,
    nominal: Batch,
    sweep: Vec<Batch>,
}

#[derive(Debug, PartialEq, Serialize)]
struct Counts {
    cells: [u32; 3],
    photons: [u32; 2],
    clicks: [u32; 2],
}

fn pair(d: u8) -> Result<([u32; 2], [u32; 2])> {
    ensure!(matches!(d, b'0'..=b'2'), "无效端口数");
    let d = (d - b'0') as u32;
    let p = [2 - d, d];
    Ok((p, p.map(|v| v.min(1))))
}

fn counts(raw: &str) -> Result<Counts> {
    ensure!((1..=4096).contains(&raw.len()), "试次缺失或超限");
    let mut tally = Counts {
        cells: [0; 3],
        photons: [0; 2],
        clicks: [0; 2],
    };
    let mut coincidences = 0;
    for d in raw.bytes() {
        let (p, c) = pair(d)?;
        tally.cells[p[1] as usize] += 1;
        coincidences += c[0] * c[1];
        for j in 0..2 {
            tally.photons[j] += p[j];
            tally.clicks[j] += c[j];
        }
    }
    ensure!(coincidences == tally.cells[1]);
    Ok(tally)
}

impl Batch {
    fn collect(mut recipe: Recipe, n: u32) -> Result<Self> {
        recipe.tick = n as u64;
        recipe.measure()?;
        let mut d = String::with_capacity(n as usize);
        for i in 0..recipe.tick {
            let (c, v) = qo::photon_pair(&recipe.params, recipe.seed, i);
            ensure!(c + v == 2);
            d.push((b'0' + v as u8) as char);
        }
        let batch = Self { recipe, d };
        batch.verify()?;
        Ok(batch)
    }

    fn verify(&self) -> Result<()> {
        let r = &self.recipe;
        ensure!(
            self.d.len() as u64 == r.tick && r.samples.len() == 1 && r.samples[0].tick == r.tick
        );
        let tally = counts(&self.d)?;
        let (pnr, threshold) = pair(self.d.as_bytes()[self.d.len() - 1])?;
        // Verify the frozen view against both existing product instruments.
        // This check occurs during collection, never when toggling views.
        let mut t = r.clone();
        t.params[2] = 1.;
        let f = t.frame(t.tick)?;
        let a = &r.samples[0].readings;
        let b = &f.readings;
        for j in 0..6 {
            ensure!(a[j].1 == b[j].1);
        }
        for j in 0..3 {
            ensure!(a[j].1 == tally.cells[j] as f64);
        }
        for j in 0..2 {
            ensure!(a[6 + j].1 == pnr[j] as f64 && b[6 + j].1 == threshold[j] as f64);
            ensure!(a[8 + j].1 == tally.photons[j] as f64 / r.tick as f64);
            ensure!(b[8 + j].1 == tally.clicks[j] as f64 / r.tick as f64);
        }
        Ok(())
    }

    fn observation(&self) -> Result<Observation> {
        let t = counts(&self.d)?;
        let n = self.d.len() as u32;
        Ok(Observation {
            id: self.recipe.run_id,
            fs: self.recipe.params[0] as i32,
            k: t.cells[1],
            n,
            rate: t.cells[1] as f64 / n as f64,
            wilson95: [
                self.recipe.samples[0].readings[4].1,
                self.recipe.samples[0].readings[5].1,
            ],
        })
    }

    fn view(&self, mode: &str, first: usize, last: usize) -> Result<Value> {
        ensure!(matches!(mode, "pnr" | "threshold" | "both"), USAGE);
        ensure!(
            first > 0 && first <= last && last <= self.d.len(),
            "选区超出试次"
        );
        let window = self.d.get(first - 1..last).context("无效试次")?;
        let mut rows = vec![];
        for (i, d) in window.bytes().enumerate() {
            let (p, c) = pair(d)?;
            let mut row = json!({"trial":first+i, "coincidence":c[0]*c[1]});
            if mode != "pnr" {
                row["clicks_CD"] = json!(c);
            }
            if mode != "threshold" {
                row["photons_CD"] = json!(p);
            }
            rows.push(row);
        }
        let tally = counts(window)?;
        let mut result = json!({"run":self.recipe.run_id,"fs":self.recipe.params[0],"tick":self.recipe.tick,
            "selected":rows.len(),"coincidences":tally.cells[1],"trials":rows});
        if mode != "pnr" {
            result["total_clicks_CD"] = json!(tally.clicks);
        }
        if mode != "threshold" {
            result["total_photons_CD"] = json!(tally.photons);
        }
        Ok(result)
    }
}

fn nominal(seed: u32) -> Result<Batch> {
    let index = CATALOG
        .iter()
        .position(|e| e.0 == "QO-01")
        .context("缺少实验")?;
    let mut r = Recipe::new(index, 1, Source::Headless).context("缺少实验")?;
    r.seed = seed as u64;
    r.params[3] = 1.;
    Batch::collect(r, 64)
}

impl Archive {
    fn acquire(grid: Grid) -> Result<Self> {
        let rank = grid.rank()?;
        let nominal = nominal(grid.seed)?;
        let r = &nominal.recipe;
        let mut scan = Scan::new(r, rank.iter().map(|c| c.fs as f64).collect(), grid.n as u64)?;
        let mut sweep = vec![];
        for (i, choice) in rank.iter().take(grid.take).enumerate() {
            let b = Batch::collect(r.branch(i as u64 + 2, r.tick, 0, choice.fs as f64)?, grid.n)?;
            ensure!(scan.step() && scan.results[i] == Some(counts(&b.d)?.cells));
            if choice.fs == 0 {
                ensure!(b.d.starts_with(&nominal.d));
            }
            sweep.push(b);
        }
        Ok(Self {
            grid,
            nominal,
            sweep,
        })
    }

    fn load(path: &str, audit: bool) -> Result<Self> {
        ensure!(fs::metadata(path)?.len() <= 1_000_000);
        let archive: Self = serde_json::from_slice(&fs::read(path)?)?;
        let rank = archive.grid.rank()?;
        ensure!(archive.sweep.len() == archive.grid.take);
        let base = &archive.nominal.recipe;
        for (j, b) in std::iter::once(&archive.nominal)
            .chain(&archive.sweep)
            .enumerate()
        {
            let r = &b.recipe;
            let (fs, n) = if j == 0 {
                (0, 64)
            } else {
                (rank[j - 1].fs, archive.grid.n)
            };
            ensure!(
                r.experiment == "QO-01"
                    && r.params == [fs as f64, 0., 0., 1.]
                    && r.seed == archive.grid.seed as u64
                    && r.run_id == j as u64 + 1
                    && r.tick == n as u64
                    && r.parent == (j > 0).then_some((base.run_id, base.tick))
            );
            let stored = counts(&b.d)?;
            ensure!(
                r.model == "QO-01@1"
                    && r.rng == "splitmix64@1"
                    && r.schema == 2
                    && b.d.len() as u64 == r.tick
                    && r.samples.len() == 1
                    && r.samples[0].tick == r.tick
                    && r.samples[0].readings.len() >= 10
                    && (0..3).all(|i| r.samples[0].readings[i].1 == stored.cells[i] as f64)
            );
            if audit {
                Recipe::restore(&serde_json::to_string(r)?)?;
                ensure!(
                    b.d.bytes()
                        .enumerate()
                        .all(|(i, d)| d
                            == b'0' + qo::photon_pair(&r.params, r.seed, i as u64).1 as u8),
                    "试次失配"
                );
                b.verify()?;
            }
        }
        Ok(archive)
    }
}

#[derive(Serialize)]
struct Observation {
    id: u64,
    fs: i32,
    k: u32,
    n: u32,
    rate: f64,
    wilson95: [f64; 2],
}

#[derive(Serialize)]
struct Calibration {
    source: &'static str,
    passed: u32,
    total: u32,
    transmission: f64,
    angle_interval_deg: [f64; 2],
    compatible: [bool; 2],
}

// Simulate a separate polarizer aligned with input C's reference axis.
// Only this instrument receives the simulated controller's configuration.
// The diagnostic receives a noisy count, never Hom::reveal or its angle.
fn polarimeter(seed: u32) -> Result<Calibration> {
    let mut controller = Hom::new(seed as u64);
    controller.calibrate();
    let p = controller
        .calibration
        .context("模拟仪器不可用")?
        .to_radians()
        .cos()
        .powi(2);
    let k = (0..1024)
        .filter(|&i| uniform(0xa930_0000_0000_0000 | seed as u64, i) < p)
        .count();
    calibration(k as u32, 1024, "独立随机流的模拟偏振分析器，理想马吕斯定律")
}

// Hoeffding plus a union bound across all planned settings and one independent
// polarimeter. The plotted Wilson bars are pointwise, not the decision rule.
fn error_bound(n: u32, tests: usize) -> f64 {
    ((40. * tests as f64).ln() / (2. * n as f64)).sqrt()
}

fn calibration(k: u32, n: u32, source: &'static str) -> Result<Calibration> {
    ensure!((1..=4096).contains(&n) && k <= n, "校准缺分母或计数越界");
    let x = k as f64 / n as f64;
    let margin = error_bound(n, 62);
    let angle = |v: f64| v.clamp(0., 1.).sqrt().acos().to_degrees();
    Ok(Calibration {
        source,
        passed: k,
        total: n,
        transmission: x,
        angle_interval_deg: [angle(x + margin), angle(x - margin)],
        compatible: [k == n, (x - 0.5).abs() <= margin],
    })
}

fn classify(rank: &[Choice], data: &[Observation], cal: Option<&Calibration>) -> Result<Value> {
    ensure!(data.len() <= rank.len());
    let mut rejected: [Vec<u64>; 2] = [vec![], vec![]];
    for (c, o) in rank.iter().zip(data) {
        ensure!(o.fs == c.fs && o.n > 0 && o.k <= o.n && o.rate == o.k as f64 / o.n as f64);
        for (j, p) in c.prediction.iter().enumerate() {
            if (*p == 0. && o.k > 0) || (o.rate - p).abs() > error_bound(o.n, 62) {
                rejected[j].push(o.id);
            }
        }
    }
    let scan_ok = rejected.each_ref().map(|ids| ids.is_empty());
    let verdict = match (scan_ok, cal.map(|c| c.compatible)) {
        _ if data.is_empty() || data.iter().all(|o| o.fs == 0) => {
            "证据不足。名义零点不能区分时延与偏振，请补采另一时延。"
        }
        (_, None) => "仅有扫描，仍需独立校准偏振。不可据单条凹陷唯一归因。",
        ([true, false], Some([true, false])) => "在两候选内，扫描和独立校准共同支持时延多 60 fs。",
        ([false, true], Some([false, true])) => "在两候选内，扫描和独立校准共同支持偏振固定 45°。",
        (s, Some(c)) if !(s[0] && c[0] || s[1] && c[1]) => {
            "证据冲突。检查校准、设定、混合故障与模型假设，暂不归因。"
        }
        _ => "证据不足。扩展时延范围或增加独立校准试次后再比较。",
    };
    Ok(
        json!({"compatible_scan":scan_ok,"excluded_by_run":rejected,"calibration":cal,"verdict":verdict,
        "minimum_observed":data.iter().min_by(|x,y|x.rate.total_cmp(&y.rate)),
        "next":rank.get(data.len()),"missing_fs":rank[data.len()..].iter().map(|v|v.fs).collect::<Vec<_>>() }),
    )
}

fn preview(grid: Grid, b: &Batch) -> Result<Value> {
    let order = grid.rank()?;
    let total = grid.n as usize * grid.take;
    let overlap = if order.iter().take(grid.take).any(|v| v.fs == 0) {
        64
    } else {
        0
    };
    Ok(json!({
        "source":"QO-01@1 离线模拟。平衡、无损、独立制备。原始批次仅含互斥的 20、11、02。",
        "question":"凹陷偏浅应先扫时延还是校准偏振？",
        "nominal":b.observation()?,
        "hypotheses":["平行，时延多 60 fs","偏振固定 45°，时延准确"],
        "decision":classify(&order,&[],None)?,
        "preview":{"range_fs":[grid.low,grid.high],"trials":grid.n,"points":grid.take,
            "total":total,"additional_unique_trials":total-overlap,"reuse_nominal":overlap,
            "hold":"指令偏振平行，输入各一光子，原分流和读出窗。原记录不改，退出预览即可取消。"},
        "priority":"各时延按两候选符合率预测差的绝对值除以合成二项标准误降序。用于设计，不是测量显著性。",
        "order":order
    }))
}

fn report(a: &Archive, cal: Option<&Calibration>) -> Result<Value> {
    let rank = a.grid.rank()?;
    let observed = a
        .sweep
        .iter()
        .map(Batch::observation)
        .collect::<Result<Vec<_>>>()?;
    let mut v = preview(a.grid, &a.nominal)?;
    v["criterion"] = json!(
        "图示为逐点 95% Wilson 区间。筛查用 62 项联合 Hoeffding 界 sqrt(ln(2480)/(2N))，理论概率 0 或 1 时严格检查。名义 64 次仅用于提示，避免在零点重复计入。两种检查各自均区分且一致才支持候选。"
    );
    v["scan"] = json!({"observations":observed,"diagnosis":classify(&rank,&observed,None)?});
    v["readout"] = json!({
        "method":"同一试次的光子数按每端上限一次映射为点击。cells 顺序为 20、11、02，端口顺序为 C、D。",
        "zero":counts(&a.nominal.d)?,
        "runs":a.sweep.iter().map(|b| Ok(json!({"id":b.recipe.run_id,"tally":counts(&b.d)?}))).collect::<Result<Vec<_>>>()?
    });
    if cal.is_some() {
        v["updated"] = classify(&rank, &observed, cal)?;
    }
    Ok(v)
}

// Identical confirmations reuse the same file. Never replace a previous batch.
fn save(key: &str, suffix: &str, bytes: &[u8]) -> Result<String> {
    fs::create_dir_all(OUTPUT)?;
    let name = format!("{OUTPUT}/{key}{suffix}.json");
    match fs::File::create_new(&name) {
        Ok(mut file) => file.write_all(bytes)?,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            ensure!(
                fs::metadata(&name)?.len() == bytes.len() as u64 && fs::read(&name)? == bytes,
                "同名记录不一致，保留原记录"
            );
        }
        Err(e) => return Err(e.into()),
    }
    Ok(name)
}

fn scan(grid: Grid) -> Result<String> {
    let name = format!("{OUTPUT}/{}.json", grid.key());
    let a = if Path::new(&name).exists() {
        let saved = Archive::load(&name, true)?;
        ensure!(saved.grid.key() == grid.key(), "计划与旧档不符");
        saved
    } else {
        let a = Archive::acquire(grid)?;
        save(&grid.key(), "", &serde_json::to_vec(&a)?)?;
        a
    };
    let v = report(&a, None)?;
    let evidence = save(&grid.key(), "-scan", &serde_json::to_vec_pretty(&v)?)?;
    println!(
        "原始试次 {name}，扫描 {evidence}。{} 点，每点 {} 次。{}",
        grid.take, grid.n, v["scan"]["diagnosis"]["verdict"]
    );
    Ok(name)
}

fn calibrate(path: &str, external: Option<(u32, u32)>) -> Result<()> {
    let a = Archive::load(path, true)?;
    let (cal, suffix) = match external {
        None => (polarimeter(a.grid.seed)?, "-sim".to_owned()),
        Some((k, n)) => (
            calibration(k, n, "手动录入偏振计数，来源未核实")?,
            format!("-input-{k}-{n}"),
        ),
    };
    let v = report(&a, Some(&cal))?;
    let evidence = save(&a.grid.key(), &suffix, &serde_json::to_vec_pretty(&v)?)?;
    println!(
        "校准 {}/{}，{} 记录 {evidence}",
        cal.passed, cal.total, v["updated"]["verdict"]
    );
    Ok(())
}

fn main() -> Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match args.first().map(String::as_str) {
        None => {
            for seed in ["5101", "5102"] {
                let path = scan(Grid::parse(&[seed.into()])?)?;
                calibrate(&path, None)?;
            }
        }
        Some("preview") => {
            let grid = Grid::parse(&args[1..])?;
            println!(
                "{}",
                serde_json::to_string_pretty(&preview(grid, &nominal(grid.seed)?)?)?
            );
        }
        Some("scan") => {
            scan(Grid::parse(&args[1..])?)?;
        }
        Some("calibrate") if args.len() == 2 => calibrate(&args[1], None)?,
        Some("calibrate") if args.len() == 4 => {
            calibrate(&args[1], Some((args[2].parse()?, args[3].parse()?)))?
        }
        Some("view") if matches!(args.len(), 4 | 6) => {
            // Read stored pulses only. No sampling, re-seeding or replay on display changes.
            let a = Archive::load(&args[1], false)?;
            let b = if args[2] == "zero" {
                &a.nominal
            } else {
                let fs = args[2].parse::<i32>()?;
                a.sweep
                    .iter()
                    .find(|b| b.recipe.params[0] == fs as f64)
                    .context("尚未采集该点")?
            };
            let (start, end) = if args.len() == 6 {
                (args[4].parse()?, args[5].parse()?)
            } else {
                (1, b.d.len())
            };
            println!(
                "{}",
                serde_json::to_string_pretty(&b.view(&args[3], start, end)?)?
            );
        }
        Some("help" | "--help") => println!("{USAGE}"),
        _ => bail!(USAGE),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_window_different_readouts() -> Result<()> {
        let b = nominal(5102)?;
        let before = serde_json::to_vec(&b)?;
        let a = b.view("pnr", 1, 64)?;
        let t = b.view("threshold", 1, 64)?;
        assert!(a.get("total_clicks_CD").is_none() && t.get("total_photons_CD").is_none());
        let mut cells = [0; 3];
        for i in 0..64 {
            let p = &a["trials"][i];
            let c = &t["trials"][i];
            assert_eq!(p["trial"], c["trial"]);
            assert_eq!(p["coincidence"], c["coincidence"]);
            let d = p["photons_CD"][1].as_u64().unwrap() as usize;
            cells[d] += 1;
            assert_eq!(c["clicks_CD"], json!([[1, 0], [1, 1], [0, 1]][d]));
            assert_eq!(c["coincidence"], u8::from(d == 1));
        }
        assert!(cells.iter().all(|n| *n > 0));
        assert_eq!(t["coincidences"], 16);
        let window = b.view("both", 13, 19)?;
        assert_eq!(window["selected"], 7);
        assert_eq!(window["tick"], 64);
        assert_eq!(
            window["trials"][0]["photons_CD"],
            a["trials"][12]["photons_CD"]
        );
        assert_eq!(
            window["trials"][0]["clicks_CD"],
            t["trials"][12]["clicks_CD"]
        );
        assert!(b.view("threshold", 0, 1).is_err() && b.view("pnr", 1, 65).is_err());
        assert_eq!(before, serde_json::to_vec(&b)?);
        assert!(counts("3").is_err() && counts("").is_err());
        Ok(())
    }

    #[test]
    fn ranked_sampling_obeys_domain_budget_and_frozen_evidence() -> Result<()> {
        let grid = Grid::parse(&["5101".into()])?;
        let rank = grid.rank()?;
        assert_eq!(rank.len(), 61);
        assert_eq!(rank[0].fs, -70);
        assert!(rank.windows(2).all(|v| v[0].separation >= v[1].separation));
        // Verify scores independently with the public ideal solver and
        // a fixed 45 degree polarizer rather than its hidden-fault flag.
        for choice in &rank {
            let t = choice.fs as f64;
            if t + 60. > 300. {
                continue;
            }
            let p = |t: f64, angle: f64| {
                qo::solve(1, &[t, angle, 0., 0.], 0., 5101)
                    .readings
                    .into_iter()
                    .find(|r| r.0 == "理论符合")
                    .unwrap()
                    .1
            };
            let (a, b) = (p(t + 60., 0.), p(t, std::f64::consts::FRAC_PI_4));
            let score = (a - b).abs() * 64. / ((a + b) - a * a - b * b).sqrt();
            assert!((choice.separation - score).abs() < 1e-10);
        }
        assert!(Grid { take: 62, ..grid }.rank().is_err());
        assert!(Grid { n: 4097, ..grid }.rank().is_err());
        assert!(Grid { low: -310, ..grid }.rank().is_err());
        assert!(Grid { low: 1, ..grid }.rank().is_err());
        let partial = Archive::acquire(Grid { take: 2, ..grid })?;
        let v = report(&partial, None)?;
        assert_eq!(
            v["scan"]["diagnosis"]["missing_fs"]
                .as_array()
                .unwrap()
                .len(),
            59
        );
        assert_eq!(v["scan"]["diagnosis"]["next"]["fs"], rank[2].fs);
        assert!(v.get("updated").is_none());
        let text = serde_json::to_string(&v)?;
        for key in ["seed", "recipe", "teacher", "hidden", "answer"] {
            assert!(!text.contains(key));
        }
        Ok(())
    }

    #[test]
    fn independent_calibration_updates_or_refuses() -> Result<()> {
        for (seed, proof, conflicting) in [(5101, "时延多", 512), (5102, "偏振固定", 1024)] {
            let grid = Grid {
                seed,
                low: -100,
                high: 100,
                n: 4096,
                take: 3,
            };
            let a = Archive::acquire(grid)?;
            let v = report(&a, Some(&polarimeter(seed)?))?;
            assert!(
                v["decision"]["verdict"]
                    .as_str()
                    .unwrap()
                    .contains("证据不足")
            );
            assert!(
                v["scan"]["diagnosis"]["verdict"]
                    .as_str()
                    .unwrap()
                    .contains("仍需")
            );
            assert!(v["updated"]["verdict"].as_str().unwrap().contains(proof));
            let weak = report(&a, Some(&calibration(1, 1, "反例")?))?;
            assert!(
                weak["updated"]["verdict"]
                    .as_str()
                    .unwrap()
                    .contains("证据不足")
            );
            let conflict = report(&a, Some(&calibration(conflicting, 1024, "反例")?))?;
            assert!(
                conflict["updated"]["verdict"]
                    .as_str()
                    .unwrap()
                    .contains("冲突")
            );
            let only = Archive::acquire(Grid {
                take: 1,
                low: 0,
                high: 0,
                ..grid
            })?;
            assert!(only.sweep[0].d.starts_with(&only.nominal.d));
            let v = report(&only, Some(&polarimeter(seed)?))?;
            assert!(
                v["updated"]["verdict"]
                    .as_str()
                    .unwrap()
                    .contains("证据不足")
            );
            assert_eq!(v["preview"]["additional_unique_trials"], 4032);
        }
        let tiny = Grid {
            seed: 5101,
            low: -60,
            high: -60,
            n: 1,
            take: 1,
        };
        let pulse = Archive::acquire(tiny)?;
        let v = report(&pulse, Some(&polarimeter(tiny.seed)?))?;
        assert_eq!(v["scan"]["observations"][0]["k"], 0);
        assert!(
            v["updated"]["verdict"]
                .as_str()
                .unwrap()
                .contains("证据不足")
        );
        assert!(calibration(0, 0, "反例").is_err());
        assert!(calibration(5, 4, "反例").is_err());
        Ok(())
    }
}
