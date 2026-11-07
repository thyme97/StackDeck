//! JSON ⇄ YAML / TOML 互转（P2，DevToys 收官）——以 serde_json::Value 为中转。
//!
//! - 解析失败返回明确错误（含行列提示由上游库提供）
//! - 纯函数 + 往返单测（嵌套对象/数组/中文/布尔/null）

use serde_json::Value as Json;

fn parse_json(s: &str) -> Result<Json, String> {
    serde_json::from_str(s).map_err(|e| format!("JSON 解析失败: {e}"))
}

fn parse_yaml(s: &str) -> Result<Json, String> {
    let v: serde_yaml::Value =
        serde_yaml::from_str(s).map_err(|e| format!("YAML 解析失败: {e}"))?;
    serde_json::to_value(v).map_err(|e| format!("YAML 值转换失败: {e}"))
}

fn parse_toml(s: &str) -> Result<Json, String> {
    let v: toml::Value = toml::from_str(s).map_err(|e| format!("TOML 解析失败: {e}"))?;
    serde_json::to_value(v).map_err(|e| format!("TOML 值转换失败: {e}"))
}

fn to_yaml(v: &Json) -> Result<String, String> {
    serde_yaml::to_string(v).map_err(|e| format!("YAML 序列化失败: {e}"))
}

/// TOML 无 null 类型：递归剔除 null 值（对象删键、数组去项）
fn strip_nulls(v: &Json) -> Json {
    match v {
        Json::Object(m) => Json::Object(
            m.iter()
                .filter_map(|(k, val)| {
                    let cleaned = strip_nulls(val);
                    if cleaned.is_null() {
                        None
                    } else {
                        Some((k.clone(), cleaned))
                    }
                })
                .collect(),
        ),
        Json::Array(a) => Json::Array(a.iter().map(strip_nulls).filter(|x| !x.is_null()).collect()),
        other => other.clone(),
    }
}

fn to_toml(v: &Json) -> Result<String, String> {
    let tv = toml::Value::try_from(strip_nulls(v))
        .map_err(|e| format!("TOML 值转换失败（顶层须为表）：{e}"))?;
    toml::to_string_pretty(&tv).map_err(|e| format!("TOML 序列化失败: {e}"))
}

fn to_json_pretty(v: &Json) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

fn to_min_json(v: &Json) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

/// 统一入口：from/to ∈ json|yaml|toml（纯函数，供单测）
pub fn convert(from: &str, to: &str, text: &str) -> Result<String, String> {
    let v = match from {
        "json" => parse_json(text)?,
        "yaml" => parse_yaml(text)?,
        "toml" => parse_toml(text)?,
        _ => return Err(format!("不支持的源格式: {from}")),
    };
    match to {
        "json" => Ok(to_json_pretty(&v)),
        "json-min" => Ok(to_min_json(&v)),
        "yaml" => to_yaml(&v),
        "toml" => to_toml(&v),
        _ => Err(format!("不支持的目标格式: {to}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON_SAMPLE: &str = r#"{
  "name": "StackDeck 应用",
  "port": 8080,
  "debug": true,
  "tags": ["web", "rust"],
  "nested": { "host": "127.0.0.1", "retries": 3, "token": null }
}"#;

    #[test]
    fn test_json_to_yaml_to_json_roundtrip() {
        let yaml = convert("json", "yaml", JSON_SAMPLE).unwrap();
        assert!(yaml.contains("name: StackDeck 应用"));
        assert!(yaml.contains("port: 8080"));
        let back = convert("yaml", "json", &yaml).unwrap();
        let v: Json = serde_json::from_str(&back).unwrap();
        assert_eq!(v["port"], 8080);
        assert_eq!(v["nested"]["retries"], 3);
        assert!(v["nested"]["token"].is_null());
        assert_eq!(v["tags"][0], "web");
    }

    #[test]
    fn test_json_to_toml_to_json_roundtrip() {
        let toml_s = convert("json", "toml", JSON_SAMPLE).unwrap();
        assert!(toml_s.contains("port = 8080"));
        let back = convert("toml", "json", &toml_s).unwrap();
        let v: Json = serde_json::from_str(&back).unwrap();
        assert_eq!(v["name"], "StackDeck 应用");
        assert_eq!(v["nested"]["host"], "127.0.0.1");
        assert_eq!(v["debug"], true);
        // null 键被剔除（TOML 无 null 语义）
        assert!(v["nested"].get("token").is_none());
    }

    #[test]
    fn test_yaml_to_toml() {
        let yaml = "name: x\nserver:\n  host: 127.0.0.1\n  port: 5432\n";
        let toml_s = convert("yaml", "toml", yaml).unwrap();
        assert!(toml_s.contains("[server]"));
        assert!(toml_s.contains("port = 5432"));
        // null 被剔除（TOML 无 null）
        let t = convert("json", "toml", "{\"a\": null, \"b\": 1}").unwrap();
        assert!(!t.contains("a"));
        assert!(t.contains("b = 1"));
    }

    #[test]
    fn test_json_min_and_errors() {
        let min = convert("json", "json-min", "{\"a\": 1, \"b\": [2]}").unwrap();
        assert_eq!(min, r#"{"a":1,"b":[2]}"#);
        assert!(convert("json", "yaml", "{ bad json").is_err());
        assert!(convert("yaml", "json", ":\n: - broken").is_err());
        assert!(convert("toml", "json", "[unclosed").is_err());
        assert!(convert("xml", "json", "<a/>").is_err());
    }
}

#[tauri::command]
pub fn convert_format(from: String, to: String, text: String) -> Result<String, String> {
    convert(&from, &to, &text)
}
