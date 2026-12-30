//! Read the live, linked registry without advancing time or sampling a model.
//! The legacy pendulum is deliberately kept on its own schema and clock.
use anyhow::{Context, Result, ensure};
use model::{
    MAX_TICKS, Run,
    lab::{CATALOG, Recipe, lookup},
};
use protocol::{HZ, Params, Source};
use serde_json::{Value, json};
use std::{env, fs, path::PathBuf};

fn pendulum() -> Result<Value> {
    use std::f64::consts::FRAC_PI_3;
    let p = Params::default();
    let run = Run::new(1, p, Source::Headless)?;
    let recipe: Value = serde_json::from_str(&run.json()?)?;
    // Names and ranges reflect protocol::Params::valid. Knob snapping and
    // the two-point gravity switch are distinct from the accepted domain.
    let fields = [
        ("摆长", "m", "length_m", 0.25, 1., p.length_m),
        ("重力", "m/s^2", "gravity_m_s2", 0., 9.81, p.gravity_m_s2),
        (
            "初角",
            "rad",
            "angle_rad",
            -FRAC_PI_3,
            FRAC_PI_3,
            p.angle_rad,
        ),
    ];
    let params = fields.map(|(name, unit, key, min, max, default)| {
        json!({
            "name":name,"unit":unit,"field":key,"min":min,"max":max,"default":default,
            "step":null
        })
    });
    Ok(
        json!({"schema":recipe["schema"],"model":recipe["model"],"solver":recipe["solver"],
            "seed":null,"rng":recipe["rng"],"clock":[MAX_TICKS/HZ,MAX_TICKS,"s"],
            "dt_seconds":recipe["dt_seconds"],"params":params,
            "phase":"仅待发时设置。释放后锁定，复位或另开运行才能修改。",
            "trigger":"240 Hz 积分，开门后按穿越方向和插值时刻记录。零幅或零重力时禁用周期估计。",
            "question":"三种摆长的同向过门间隔能否给出同一个重力值？",
            "limit":"1 kg 质点，定长轻绳，无阻尼，静止释放。大角需用非线性模型。"
        }),
    )
}

fn define(index: usize) -> Result<Value> {
    if index == 0 {
        return pendulum();
    }
    let (s, _) = lookup(index).context("未注册模型")?;
    let r = Recipe::new(index, 1, Source::Headless).context("无默认配方")?;
    let id = CATALOG[index].0;
    ensure!(r.experiment == id && s.valid(&r.params));
    let phase = match id {
        "QM-01" => "从当前或回看时刻另建制备。理论叠层仅切显示，保持事件前缀。",
        "QO-01" => "改制备参数另建分支。换读出模式保留当前试次，从同一随机前缀重读。",
        "FLU-08" => "选声明的固定工况、探针与显示轨迹。只读已有时间片。",
        _ => "暂停后或回看时可调参。提交后从初态新开分支，旧记录只读。",
    };
    let trigger = if s.trials {
        "按试次顺序计数。采样记录当前前缀，未满的观测可缺测。"
    } else {
        "显式采样记录当前 tick。时间刻度沿用原配方，数值积分器的内部步长另查求解方法。"
    };
    Ok(
        json!({"schema":r.schema,"model":r.model,"solver":format!("model/src/lab/{}.rs::solve({})",id.split('-').next().unwrap().to_lowercase(),index%8+1),
       "seed":r.seed,"rng":r.rng,"clock":r.clock,"params":s.params,
       "question":s.question,"limit":s.limit,"phase":phase,"trigger":trigger}),
    )
}

fn main() -> Result<()> {
    let dir = PathBuf::from(env::args_os().nth(1).context("请提供输出目录")?);
    let mut rows = Vec::new();
    for (i, &(id, name)) in CATALOG.iter().enumerate() {
        rows.push(json!({"id":id,"title":name,"index":i,"definition":define(i)?}));
    }
    let bytes = serde_json::to_vec_pretty(&rows)?;
    fs::create_dir_all(&dir)?;
    let file = dir.join("definitions.json");
    if !file.try_exists()? || fs::read(&file)? != bytes {
        fs::write(file, bytes)?;
    }
    eprintln!(
        "已读取 {} 项模型定义。没有执行实验或生成新的样本。",
        rows.len()
    );
    Ok(())
}
