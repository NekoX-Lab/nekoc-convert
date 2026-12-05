//! 行为校验：两个作品各按自己格式的语义（Kitten 4 或 Kitten N）在 NekoC 运行时里跑，
//! 使用虚拟时钟和固定随机种子，逐帧对比场景、变量、列表和角色状态，报告第一处分歧。
//! 这只能证明在 NekoC 对两个官方运行时的模型下行为一致，不能代替官方播放器实测。
use anyhow::{Context, Result};
use nekoc::engine::{Engine, Program};
use serde_json::{Value, json};
use std::time::Duration;

const EPS: f64 = 1e-6;

fn engine_for(project: &Value, seed: u64) -> Result<Engine> {
    let canonical = if nekoc::kitten4::is_kitten4(project) {
        nekoc::kitten4::to_neko(project)?.into_value()
    } else {
        project.clone()
    };
    let program = Program::compile(&canonical).context("编译失败")?;
    let mut engine = Engine::new(program);
    engine.use_virtual_clock();
    engine.set_random_seed(seed);
    engine.start();
    Ok(engine)
}

/// 角色按原型分组、按位置排序，克隆体的 id 不同也能对上。
fn actors(snapshot: &Value) -> Vec<Value> {
    let mut list: Vec<Value> = snapshot["actors"]
        .as_object()
        .map(|m| {
            m.values()
                .map(|a| {
                    json!({"prototype": a["prototype_id"], "x": a["x"], "y": a["y"],
                        "rotation": a["rotation"], "style": a["current_style_id"],
                        "scale": a["scale"], "scale_y": a["scale_y"], "visible": a["visible"]})
                })
                .collect()
        })
        .unwrap_or_default();
    let key = |a: &Value| {
        (a["prototype"].as_str().unwrap_or("").to_owned(),
            (a["x"].as_f64().unwrap_or(0.0) * 1e4) as i64,
            (a["y"].as_f64().unwrap_or(0.0) * 1e4) as i64)
    };
    list.sort_by_key(key);
    list
}

fn as_number(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) if !s.trim().is_empty() => s.trim().parse().ok(),
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        _ => None,
    }
}

/// 找第一处不同，返回 JSON 路径和两边的值。数值允许微小误差，"5" 与 5 视为相同。
fn diff(a: &Value, b: &Value, path: &str) -> Option<Value> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let keys: std::collections::BTreeSet<_> = x.keys().chain(y.keys()).collect();
            keys.into_iter().find_map(|k| {
                diff(x.get(k).unwrap_or(&Value::Null), y.get(k).unwrap_or(&Value::Null), &format!("{path}/{k}"))
            })
        }
        (Value::Array(x), Value::Array(y)) => {
            if x.len() != y.len() {
                return Some(json!({"path": path, "a_len": x.len(), "b_len": y.len()}));
            }
            x.iter().zip(y).enumerate().find_map(|(i, (p, q))| diff(p, q, &format!("{path}/{i}")))
        }
        _ if a == b => None,
        _ => match (as_number(a), as_number(b)) {
            (Some(p), Some(q)) if (p - q).abs() <= EPS * p.abs().max(q.abs()).max(1.0) => None,
            _ => Some(json!({"path": path, "a": a, "b": b})),
        },
    }
}

fn comparable(snapshot: &Value) -> Value {
    json!({"scene": snapshot["current_scene_id"], "variables": snapshot["variables"],
        "actors": actors(snapshot)})
}

pub fn compare(a: &Value, b: &Value, frames: u32, seed: u64) -> Result<Value> {
    let mut ea = engine_for(a, seed).context("作品 A")?;
    let mut eb = engine_for(b, seed).context("作品 B")?;
    let budget = Duration::from_millis(500);
    for frame in 0..=frames {
        if frame > 0 {
            let ra = ea.advance(1.0 / 60.0, 2_000_000, budget);
            let rb = eb.advance(1.0 / 60.0, 2_000_000, budget);
            match (ra, rb) {
                (Ok(_), Ok(_)) => {}
                (ra, rb) => {
                    return Ok(json!({"same": false, "frame": frame,
                        "a_error": ra.err().map(|e| format!("{e:#}")),
                        "b_error": rb.err().map(|e| format!("{e:#}"))}));
                }
            }
        }
        let (sa, sb) = (ea.oracle_snapshot(frame), eb.oracle_snapshot(frame));
        if let Some(d) = diff(&comparable(&sa), &comparable(&sb), "") {
            return Ok(json!({"same": false, "frame": frame, "first_difference": d}));
        }
    }
    Ok(json!({"same": true, "frames": frames, "seed": seed}))
}
