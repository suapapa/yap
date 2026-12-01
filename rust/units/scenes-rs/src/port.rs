//! The Rust port of `src/lib/scenes/`.

#![forbid(unsafe_code)]

mod js {
    pub use crate::js::*;
}
mod pinned;

use serde_json::{Map, Value, json};
use std::collections::HashSet;

const BUILTIN_IDS: [&str; 7] = [
    "builtin_clean_dictation",
    "builtin_meeting_notes",
    "builtin_professional_email",
    "builtin_support_reply",
    "builtin_technical_explanation",
    "builtin_code_comment",
    "builtin_product_spec_notes",
];

const FAMILIES: [&str; 10] = [
    "email",
    "work_chat",
    "personal_chat",
    "document",
    "project_management",
    "developer_collaboration",
    "prompt_or_code",
    "support",
    "social",
    "general",
];

fn clean_text(value: Option<&Value>, max_length: usize) -> String {
    let Some(Value::String(s)) = value else {
        return String::new();
    };
    let no_nul = s.replace('\0', "");
    no_nul.trim().chars().take(max_length).collect()
}

fn is_system_family_id(id: &str) -> bool {
    FAMILIES
        .iter()
        .any(|&family| family != "general" && id == format!("system_{family}"))
}

fn now_iso_utc() -> String {
    let ms = pinned::now_ms() as i64;
    let total_secs = ms.div_euclid(1000);
    let millis = ms.rem_euclid(1000);
    let days = total_secs.div_euclid(86_400);
    let sod = total_secs.rem_euclid(86_400);
    let hour = sod / 3600;
    let minute = (sod % 3600) / 60;
    let second = sod % 60;

    // Civil-from-days algorithm (Howard Hinnant)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);

    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

/// Port of `isReservedSceneId` (`src/lib/scenes/backupSceneMetadata.ts:22`).
pub fn is_reserved_scene_id(id: String) -> Result<bool, String> {
    Ok(BUILTIN_IDS.contains(&id.as_str()) || is_system_family_id(&id))
}

/// Port of `restoreActiveScene` (`src/lib/scenes/backupSceneMetadata.ts:39`).
pub fn restore_active_scene(value: Value) -> Result<Option<Value>, String> {
    let Some(obj) = value.as_object() else {
        return Ok(None);
    };
    let id = clean_text(obj.get("id"), 120);
    let name = clean_text(obj.get("name"), 80);
    let prompt = clean_text(obj.get("prompt_template"), 4000);
    let source = obj.get("source").and_then(Value::as_str);

    let valid_source = matches!(source, Some("custom" | "builtin" | "cloud"));
    if id.is_empty() || name.is_empty() || prompt.is_empty() || !valid_source {
        return Ok(None);
    }

    let mut out = Map::new();
    out.insert("id".to_string(), Value::String(id));
    out.insert("name".to_string(), Value::String(name));
    out.insert("prompt_template".to_string(), Value::String(prompt));
    out.insert(
        "source".to_string(),
        Value::String(source.unwrap_or_default().to_string()),
    );
    Ok(Some(Value::Object(out)))
}

/// Port of `restoreSystemOverrides` (`src/lib/scenes/backupSceneMetadata.ts:56`).
pub fn restore_system_overrides(value: Value) -> Result<Vec<Value>, String> {
    let items: Vec<Value> = match value {
        Value::Array(arr) => arr,
        Value::String(_) => return Ok(Vec::new()),
        _ => return Err("TypeError: value.slice is not a function".to_string()),
    };
    let mut seen = HashSet::new();
    let mut restored = Vec::new();
    for item in items.into_iter().take(100) {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let id = clean_text(obj.get("id"), 120);
        let prompt = clean_text(obj.get("prompt_template"), 4000);
        if !is_system_family_id(&id) || prompt.is_empty() || !seen.insert(id.clone()) {
            continue;
        }
        let mut out = Map::new();
        out.insert("id".to_string(), Value::String(id));
        out.insert("prompt_template".to_string(), Value::String(prompt));
        restored.push(Value::Object(out));
    }
    Ok(restored)
}

/// Port of `restoreFamilyAssignments` (`src/lib/scenes/backupSceneMetadata.ts:71`).
pub fn restore_family_assignments(value: Value) -> Result<Vec<Value>, String> {
    let items: Vec<Value> = match value {
        Value::Array(arr) => arr,
        Value::String(_) => return Ok(Vec::new()),
        _ => return Err("TypeError: value.slice is not a function".to_string()),
    };
    let mut seen = HashSet::new();
    let mut restored = Vec::new();
    for item in items.into_iter().take(100) {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let Some(family) = obj.get("family").and_then(Value::as_str) else {
            continue;
        };
        if !FAMILIES.contains(&family) {
            continue;
        }
        let scene_id = clean_text(obj.get("scene_id"), 120);
        if scene_id.is_empty() || !seen.insert(family.to_string()) {
            continue;
        }
        let mut out = Map::new();
        out.insert("family".to_string(), Value::String(family.to_string()));
        out.insert("scene_id".to_string(), Value::String(scene_id));
        restored.push(Value::Object(out));
    }
    Ok(restored)
}

fn insert_if_defined(map: &mut Map<String, Value>, key: &str, val: Option<&Value>) {
    if let Some(v) = val
        && !js::is_undefined(v)
    {
        map.insert(key.to_string(), v.clone());
    }
}

/// Port of `serializeCustomScenes` (`src/lib/scenes/sceneImportExport.ts:52`).
pub fn serialize_custom_scenes(scenes: Value, exported_at: Value) -> Result<String, String> {
    let scenes = match scenes {
        Value::Array(arr) => arr,
        _ => return Err("TypeError: scenes.map is not a function".to_string()),
    };
    let resolved_exported_at = if js::is_undefined(&exported_at) {
        Value::String(now_iso_utc())
    } else {
        exported_at
    };

    let mut mapped = Vec::with_capacity(scenes.len());
    for scene in &scenes {
        if scene.is_null() || js::is_undefined(scene) {
            return Err("TypeError: Cannot read properties of null or undefined".to_string());
        }
        let mut out = Map::new();
        if let Some(obj) = scene.as_object() {
            insert_if_defined(&mut out, "id", obj.get("id"));
            insert_if_defined(&mut out, "name", obj.get("name"));
            insert_if_defined(&mut out, "description", obj.get("description"));
            insert_if_defined(&mut out, "promptTemplate", obj.get("prompt_template"));
            out.insert("source".to_string(), Value::String("custom".to_string()));
            insert_if_defined(&mut out, "createdAt", obj.get("created_at"));
            insert_if_defined(&mut out, "updatedAt", obj.get("updated_at"));
        } else {
            out.insert("source".to_string(), Value::String("custom".to_string()));
        }
        mapped.push(Value::Object(out));
    }

    let payload = json!({
        "version": 1,
        "exportedAt": resolved_exported_at,
        "scenes": mapped,
    });
    serde_json::to_string_pretty(&payload).map_err(|e| format!("Error: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_ids_match_builtin_and_system_families() {
        assert!(is_reserved_scene_id("builtin_clean_dictation".into()).unwrap());
        assert!(is_reserved_scene_id("system_email".into()).unwrap());
        assert!(!is_reserved_scene_id("system_general".into()).unwrap());
        assert!(!is_reserved_scene_id("custom_1".into()).unwrap());
    }

    #[test]
    fn serialize_empty_scenes_uses_valid_iso() {
        let out = serialize_custom_scenes(json!([]), json!("2026-01-01T00:00:00.000Z")).unwrap();
        assert!(out.contains("\"version\": 1"));
        assert!(out.contains("\"exportedAt\": \"2026-01-01T00:00:00.000Z\""));
    }
}
