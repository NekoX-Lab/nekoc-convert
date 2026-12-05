//! Kitten 4 → Kitten N 积木映射：处理 NekoC 的 VM 改写后仍是 `kitten4_*` 内部类型、
//! 但 Kitten N 编辑器里有等价积木的情况。每条映射把类型、字段和输入改成 Kitten N 编辑器
//! 存盘的格式；没有等价写法的保持原样，由调用方报告为不支持。
use serde_json::{Value, json};

/// 对整棵工程做映射，返回改写的积木数。积木按所属角色/场景逐个处理，部分映射要知道“自己”是谁。
pub fn map_to_n(project: &mut Value) -> usize {
    let mut changed = 0;
    for section in ["actors/actorsDict", "scenes/scenesDict", "procedures/proceduresDict"] {
        let Some(owners) = project.pointer_mut(&format!("/{section}")).and_then(Value::as_object_mut) else {
            continue;
        };
        for (id, owner) in owners.iter_mut() {
            // 自制积木不属于某个角色，里面的“自己”无法静态确定。
            let me = (!section.starts_with("procedures")).then_some(id.as_str());
            let mut stack = vec![owner];
            while let Some(v) = stack.pop() {
                match v {
                    Value::Array(items) => stack.extend(items.iter_mut()),
                    Value::Object(_) => {
                        if v.get("id").is_some() && v.get("type").is_some() && map_block(v, me) {
                            changed += 1;
                        }
                        if let Value::Object(map) = v {
                            stack.extend(map.values_mut());
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    changed
}

fn kind(block: &Value) -> &str {
    block["type"].as_str().unwrap_or("")
}

fn field<'a>(block: &'a Value, key: &str) -> &'a str {
    block["fields"][key].as_str().unwrap_or("")
}

fn rename_input(block: &mut Value, from: &str, to: &str) {
    if let Some(inputs) = block.get_mut("inputs").and_then(Value::as_object_mut)
        && let Some(v) = inputs.remove(from)
    {
        inputs.insert(to.to_owned(), v);
    }
}

/// Kitten N 的特效作用域只有 0..6（颜色、透明度、亮度、像素化、马赛克、旋涡、灰度）。
fn kn_effect_scope(scope: &str) -> bool {
    matches!(scope, "0" | "1" | "2" | "3" | "4" | "5" | "6")
}

fn map_block(block: &mut Value, me: Option<&str>) -> bool {
    match kind(block) {
        // K4 移到最上/最下/上一层/下一层 → KN set_top_bottom_layer（target_layer 空表示自己所在层）。
        "self_change_layer" if matches!(field(block, "layer"), "top" | "peak" | "front" | "bottom" | "prev_layer" | "next_layer") => {
            // 官方 KN 编辑器的“最上层”取值是 peak（top/front 加载后会变成 ?，已用编辑器检查验证）。
            let layer = match field(block, "layer") {
                "top" | "front" => "peak",
                other => other,
            }
            .to_owned();
            block["type"] = json!("set_top_bottom_layer");
            block["fields"] = json!({"layer": layer, "target_layer": ""});
            true
        }
        // K4 显示/隐藏某个角色：目标就是自己时 → KN self_appear / self_gradually_show_hide。
        // 目标是别的角色时，KN 只能用“告诉”，会晚一帧生效，暂不映射。
        "kitten4_entity_visibility" => {
            let targets = block["visibility_targets"].as_array().cloned().unwrap_or_default();
            let Some(me) = me else { return false };
            if !matches!(field(block, "type"), "show" | "hide") {
                return false;
            }
            if targets.len() != 1 || targets[0].as_str() != Some(me) {
                return false;
            }
            let state = field(block, "type").to_owned();
            if let Some(map) = block.as_object_mut() {
                map.remove("visibility_targets");
            }
            match state.as_str() {
                "show" | "hide" => {
                    block["type"] = json!("self_appear");
                    block["fields"] = json!({"value": if state == "show" { "appear" } else { "disappear" }});
                    block["inputs"] = json!({});
                }
                // 渐显渐隐两边的时序不同（实测 K4 第 13 帧已隐藏、KN 仍可见），不映射。
                _ => return false,
            }
            true
        }
        // K4 设置特效：字段 scope、输入 val → KN self_set_effect：字段 scope、输入 value。
        "kitten4_set_effect" if kn_effect_scope(field(block, "scope")) => {
            block["type"] = json!("self_set_effect");
            rename_input(block, "val", "value");
            true
        }
        // K4 增加特效：输入 steps，字段 increase 为 decrease 时是减少 → KN self_change_effect 输入 value（减少时取负）。
        "kitten4_change_effect" if kn_effect_scope(field(block, "scope")) => {
            let decrease = field(block, "increase") == "decrease";
            if !matches!(field(block, "increase"), "" | "increase" | "decrease") {
                return false;
            }
            block["type"] = json!("self_change_effect");
            rename_input(block, "steps", "value");
            if let Some(fields) = block.get_mut("fields").and_then(Value::as_object_mut) {
                fields.remove("increase");
            }
            if decrease {
                let id = block["id"].as_str().unwrap_or("b").to_owned();
                let value = block["inputs"]["value"].take();
                block["inputs"]["value"] = json!({
                    "type": "math_arithmetic", "id": format!("{id}-neg"), "fields": {"type": "minus"},
                    "inputs": {"A": {"type": "math_number", "id": format!("{id}-zero"), "fields": {"NUM": "0"}, "inputs": {}},
                               "B": value}});
            }
            true
        }
        "kitten4_property" => map_property(block),
        // 同名积木，但 K4 的属性用编号，KN 用名字（KN 的 "0".."6" 是特效编号，含义不同）。
        "get_clone_index_property" => {
            let name = match field(block, "attribute") {
                "0" => "x",
                "1" => "y",
                "2" => "style_index",
                "5" | "16" => "width",
                "17" => "height",
                "7" => "0",
                "8" => "1",
                "10" => "3",
                "11" => "4",
                "12" => "5",
                "13" => "6",
                _ => return false,
            };
            block["fields"]["attribute"] = json!(name);
            let sprite = kn_sprite(field(block, "sprite"));
            block["fields"]["sprite"] = json!(sprite);
            true
        }
        _ => false,
    }
}

/// K4 的角色选择值用 `__self` 这类前缀，KN 用 `--self`。
fn kn_sprite(id: &str) -> String {
    match id.strip_prefix("__") {
        Some(rest) => format!("--{rest}"),
        None => id.to_owned(),
    }
}

/// K4 get/get_2/get_3（字段 sprite、attribute 为属性编号）→ KN 的坐标、外观、造型、特效读取积木。
/// 只映射两边取值定义相同的属性；方向（K4 归一到 ±180°，KN 不归一）、亮度（K4 加了 100）、造型名、私有变量等暂不映射。
fn map_property(block: &mut Value) -> bool {
    let sprite = kn_sprite(field(block, "sprite"));
    let (kind, fields) = match field(block, "attribute") {
        "0" => ("coordinate_of_sprite", json!({"sprite": sprite, "coordinate": "x"})),
        "1" => ("coordinate_of_sprite", json!({"sprite": sprite, "coordinate": "y"})),
        "5" | "16" => ("appearance_of_sprite", json!({"sprite": sprite, "appearance": "width"})),
        "17" => ("appearance_of_sprite", json!({"sprite": sprite, "appearance": "height"})),
        "2" => ("style_of_sprite", json!({"sprite": sprite})),
        "7" => ("effect_of_sprite", json!({"sprite": sprite, "effect": "0"})),
        "8" => ("effect_of_sprite", json!({"sprite": sprite, "effect": "1"})),
        "10" => ("effect_of_sprite", json!({"sprite": sprite, "effect": "3"})),
        "11" => ("effect_of_sprite", json!({"sprite": sprite, "effect": "4"})),
        "12" => ("effect_of_sprite", json!({"sprite": sprite, "effect": "5"})),
        "13" => ("effect_of_sprite", json!({"sprite": sprite, "effect": "6"})),
        _ => return false,
    };
    block["type"] = json!(kind);
    block["fields"] = fields;
    block["inputs"] = json!({});
    true
}
