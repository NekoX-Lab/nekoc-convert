use anyhow::{Result, bail, ensure};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// NekoC 内部表示里记录 Kitten 4 来源的字段。
const METADATA: &str = "_nekocKitten4";
/// 没有 Kitten N 对应积木的 Kitten 4 积木，以这个前缀原样保留在内部表示里。
const OPAQUE: &str = "kitten4::";

/// 统计不透明积木（转不到 Kitten N 的 Kitten 4 积木）的类型和次数。
pub fn opaque_blocks(project: &Value) -> BTreeMap<String, u64> {
    let mut out = BTreeMap::new();
    let mut stack = vec![project];
    while let Some(v) = stack.pop() {
        match v {
            Value::Array(items) => stack.extend(items),
            Value::Object(map) => {
                if let Some(kind) = map.get("type").and_then(Value::as_str).and_then(|t| t.strip_prefix(OPAQUE))
                    && map.contains_key("id")
                {
                    *out.entry(kind.to_owned()).or_default() += 1;
                }
                stack.extend(map.values());
            }
            _ => {}
        }
    }
    out
}

pub fn kitten4_to_n(source: &Value) -> Result<(Value, Value)> {
    ensure!(nekoc::kitten4::is_kitten4(source), "输入不是 Kitten 4 作品（需要 work_type=KITTEN 和 theatre）");
    let canonical = nekoc::kitten4::to_neko(source)?.into_value();
    let opaque = opaque_blocks(&canonical);
    if !opaque.is_empty() {
        bail!("这些 Kitten 4 积木在 Kitten N 里没有对应积木，暂时转不过去：{}", serde_json::to_string(&opaque)?);
    }
    // 以官方 0.27.4 空作品为底，补齐编辑器需要而内部表示里没有的字段。
    let mut project = nekoc::json::clone_value(&nekoc::bcmkn_compiler::default_template());
    let root = project.as_object_mut().unwrap();
    for (key, value) in canonical.as_object().unwrap() {
        if key != METADATA {
            root.insert(key.clone(), value.clone());
        }
    }
    nekoc::key_buttons::annotate(&mut project, None);
    let notes = json!({"from": "kitten4", "to": "kitten-n",
        "editorVersion": project["version"], "warning": WARNING});
    Ok((project, notes))
}

pub fn n_to_kitten4(source: &Value) -> Result<(Value, Value)> {
    ensure!(!nekoc::kitten4::is_kitten4(source), "输入已经是 Kitten 4 作品");
    ensure!(source.get(METADATA).is_none(), "输入带有 Kitten 4 来源元数据，请直接使用原 .bcm");
    let project = nekoc::kitten4::from_neko(source)?.into_value();
    let notes = json!({"from": "kitten-n", "to": "kitten4", "warning": WARNING});
    Ok((project, notes))
}

pub fn check(source: &Value) -> Result<Value> {
    if nekoc::kitten4::is_kitten4(source) {
        let canonical = nekoc::kitten4::to_neko(source)?.into_value();
        let opaque = opaque_blocks(&canonical);
        Ok(json!({"format": "kitten4", "convertible": opaque.is_empty(), "unsupported": opaque}))
    } else {
        Ok(match nekoc::kitten4::from_neko(source) {
            Ok(_) => json!({"format": "kitten-n", "convertible": true}),
            Err(e) => json!({"format": "kitten-n", "convertible": false, "error": format!("{e:#}")}),
        })
    }
}

const WARNING: &str = "结构已转换；行为是否一致请用 kconv verify 或 --verify-frames 校验，并在官方编辑器里打开确认";
