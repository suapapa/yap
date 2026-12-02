use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::HashSet;

const MAX_SCENES: usize = 100;
const SCENE_ID_MAX_CHARS: usize = 120;
const SCENE_NAME_MAX_CHARS: usize = 80;
const SCENE_DESCRIPTION_MAX_CHARS: usize = 240;
const SCENE_PROMPT_MAX_CHARS: usize = 4000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuiltInScene {
    pub id: &'static str,
    pub name_key: &'static str,
    pub description_key: &'static str,
    pub prompt_template: &'static str,
}

pub const BUILTIN_SCENES: &[BuiltInScene] = &[
    BuiltInScene {
        id: "builtin_clean_dictation",
        name_key: "scenes.builtin.cleanDictation.name",
        description_key: "scenes.builtin.cleanDictation.description",
        prompt_template: "Lightly clean the transcript for readability while preserving the speaker meaning, wording choices, and factual content. Do not add new information.",
    },
    BuiltInScene {
        id: "builtin_meeting_notes",
        name_key: "scenes.builtin.meetingNotes.name",
        description_key: "scenes.builtin.meetingNotes.description",
        prompt_template: "Rewrite the transcript as concise meeting notes with clear bullets, decisions, and action items. Preserve factual content and do not invent details.",
    },
    BuiltInScene {
        id: "builtin_professional_email",
        name_key: "scenes.builtin.professionalEmail.name",
        description_key: "scenes.builtin.professionalEmail.description",
        prompt_template: "Rewrite the transcript as a concise professional email body. Use a greeting when the recipient is spoken, clear body paragraphs, and a light closing when appropriate. Do not add facts or generate a subject unless requested.",
    },
    BuiltInScene {
        id: "builtin_support_reply",
        name_key: "scenes.builtin.supportReply.name",
        description_key: "scenes.builtin.supportReply.description",
        prompt_template: "Rewrite the transcript as a helpful customer support reply. Acknowledge the issue, give clear next steps, and avoid promising anything not stated.",
    },
    BuiltInScene {
        id: "builtin_technical_explanation",
        name_key: "scenes.builtin.technicalExplanation.name",
        description_key: "scenes.builtin.technicalExplanation.description",
        prompt_template: "Rewrite the transcript as a clear technical explanation. Preserve precise terms, organize the reasoning, and avoid oversimplifying important details.",
    },
    BuiltInScene {
        id: "builtin_code_comment",
        name_key: "scenes.builtin.codeComment.name",
        description_key: "scenes.builtin.codeComment.description",
        prompt_template: "Rewrite the transcript as a concise code review comment or inline engineering note. Keep it specific, actionable, and respectful.",
    },
    BuiltInScene {
        id: "builtin_product_spec_notes",
        name_key: "scenes.builtin.productSpecNotes.name",
        description_key: "scenes.builtin.productSpecNotes.description",
        prompt_template: "Rewrite the transcript as product spec notes with goals, requirements, edge cases, and open questions. Do not invent decisions that were not spoken.",
    },
];

/// Context-family default writing modes used when context adaptation is enabled.
pub const SYSTEM_SCENES: &[BuiltInScene] = &[
    BuiltInScene {
        id: "system_email",
        name_key: "scenes.system.email.name",
        description_key: "scenes.system.email.description",
        prompt_template: "Email system mode: produce an email body when there is enough content. Use a greeting when the recipient is spoken, concise body paragraphs, and a light closing when appropriate. Do not generate a subject unless explicitly requested.",
    },
    BuiltInScene {
        id: "system_work_chat",
        name_key: "scenes.system.work_chat.name",
        description_key: "scenes.system.work_chat.description",
        prompt_template: "Work chat system mode: keep it casual and concise. Use short sentences or simple line breaks when helpful. No greeting or sign-off.",
    },
    BuiltInScene {
        id: "system_personal_chat",
        name_key: "scenes.system.personal_chat.name",
        description_key: "scenes.system.personal_chat.description",
        prompt_template: "Personal chat system mode: keep the user's casual voice and short-message rhythm; do not turn it into business writing.",
    },
    BuiltInScene {
        id: "system_document",
        name_key: "scenes.system.document.name",
        description_key: "scenes.system.document.description",
        prompt_template: "Document system mode: use coherent paragraphs. Use short headings or bullet points when the spoken structure has sections, takeaways, or multiple items.",
    },
    BuiltInScene {
        id: "system_project_management",
        name_key: "scenes.system.project_management.name",
        description_key: "scenes.system.project_management.description",
        prompt_template: "Project update system mode: format as a compact update with bullets for progress, blockers, and next steps when spoken. Do not invent owners, deadlines, or ticket fields.",
    },
    BuiltInScene {
        id: "system_developer_collaboration",
        name_key: "scenes.system.developer_collaboration.name",
        description_key: "scenes.system.developer_collaboration.description",
        prompt_template: "Engineering note system mode: format as a concise review or engineering note. Use bullets for issue, impact, and suggestion when helpful. Preserve technical identifiers exactly.",
    },
    BuiltInScene {
        id: "system_prompt_or_code",
        name_key: "scenes.system.prompt_or_code.name",
        description_key: "scenes.system.prompt_or_code.description",
        prompt_template: "Prompt/code system mode: make the spoken request explicit and usable. Use compact bullets for goal, constraints, and output shape when implied, but never invent code or unstated requirements.",
    },
    BuiltInScene {
        id: "system_support",
        name_key: "scenes.system.support.name",
        description_key: "scenes.system.support.description",
        prompt_template: "Support reply system mode: write a clear, empathetic reply. Use short paragraphs or numbered steps when next actions are spoken. Do not invent policy, refund, or resolution claims.",
    },
    BuiltInScene {
        id: "system_social",
        name_key: "scenes.system.social.name",
        description_key: "scenes.system.social.description",
        prompt_template: "Social post system mode: keep the user's voice and make it readable as a short post. No hashtags, emoji, or calls to action unless spoken.",
    },
];

pub fn system_scene_id_for_family(family: &str) -> Option<&'static str> {
    let id = match family {
        "email" => "system_email",
        "work_chat" => "system_work_chat",
        "personal_chat" => "system_personal_chat",
        "document" => "system_document",
        "project_management" => "system_project_management",
        "developer_collaboration" => "system_developer_collaboration",
        "prompt_or_code" => "system_prompt_or_code",
        "support" => "system_support",
        "social" => "system_social",
        _ => return None,
    };
    Some(id)
}

pub fn system_scene_prompt(scene_id: &str) -> Option<&'static str> {
    SYSTEM_SCENES
        .iter()
        .find(|s| s.id == scene_id)
        .map(|s| s.prompt_template)
}

pub fn builtin_scene_prompt(scene_id: &str) -> Option<&'static str> {
    BUILTIN_SCENES
        .iter()
        .find(|s| s.id == scene_id)
        .map(|s| s.prompt_template)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CustomScene {
    pub id: String,
    pub name: String,
    pub description: String,
    pub prompt_template: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneImportReport {
    pub total_records: usize,
    pub imported: usize,
    pub skipped_invalid: usize,
    pub skipped_limit: usize,
    pub renamed_conflicts: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneImportResult {
    pub scenes: Vec<CustomScene>,
    pub skipped: usize,
    pub report: SceneImportReport,
}

pub fn is_reserved_scene_id(id: &str) -> bool {
    BUILTIN_SCENES.iter().any(|s| s.id == id) || SYSTEM_SCENES.iter().any(|s| s.id == id)
}

pub fn sanitize_scene_string(value: &str, max_chars: usize) -> String {
    value
        .replace('\0', "")
        .trim()
        .chars()
        .take(max_chars)
        .collect()
}

pub fn serialize_custom_scenes(scenes: &[CustomScene], exported_at: Option<&str>) -> String {
    let timestamp = exported_at.map_or_else(|| chrono::Utc::now().to_rfc3339(), str::to_string);
    let mapped: Vec<Value> = scenes
        .iter()
        .map(|s| {
            json!({
                "id": s.id,
                "name": s.name,
                "description": s.description,
                "promptTemplate": s.prompt_template,
                "source": "custom",
                "createdAt": s.created_at,
                "updatedAt": s.updated_at,
            })
        })
        .collect();
    let payload = json!({
        "version": 1,
        "exportedAt": timestamp,
        "scenes": mapped,
    });
    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
}

pub fn import_custom_scenes_json(
    json_str: &str,
    existing_ids: &HashSet<String>,
    mut create_id: impl FnMut() -> String,
    mut now_iso: impl FnMut() -> String,
) -> Result<SceneImportResult, String> {
    let parsed: Value = serde_json::from_str(json_str).map_err(|e| format!("Invalid JSON: {e}"))?;
    if let Some(obj) = parsed.as_object() {
        if let Some(ver) = obj.get("version") {
            if ver.as_i64() != Some(1) {
                return Err("Unsupported scene pack version".to_string());
            }
        }
    }
    let records: Vec<&Value> = if let Some(arr) = parsed.as_array() {
        arr.iter().collect()
    } else if let Some(arr) = parsed.get("scenes").and_then(Value::as_array) {
        arr.iter().collect()
    } else {
        return Err("Invalid scene pack structure".to_string());
    };

    let mut used_ids = existing_ids.clone();
    let mut scenes = Vec::new();
    let mut skipped_invalid = 0;
    let mut renamed_conflicts = 0;

    for record in records.iter().take(MAX_SCENES) {
        let Some(obj) = record.as_object() else {
            skipped_invalid += 1;
            continue;
        };
        let Some((scene, renamed)) =
            portable_record_to_custom_scene(obj, &used_ids, &mut create_id, &mut now_iso)?
        else {
            skipped_invalid += 1;
            continue;
        };
        used_ids.insert(scene.id.clone());
        if renamed {
            renamed_conflicts += 1;
        }
        scenes.push(scene);
    }

    let skipped_limit = records.len().saturating_sub(MAX_SCENES);
    let skipped = skipped_invalid + skipped_limit;
    Ok(SceneImportResult {
        report: SceneImportReport {
            total_records: records.len(),
            imported: scenes.len(),
            skipped_invalid,
            skipped_limit,
            renamed_conflicts,
        },
        scenes,
        skipped,
    })
}

fn read_str(obj: &Map<String, Value>, key: &str) -> String {
    obj.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn portable_record_to_custom_scene(
    obj: &Map<String, Value>,
    used_ids: &HashSet<String>,
    create_id: &mut impl FnMut() -> String,
    now_iso: &mut impl FnMut() -> String,
) -> Result<Option<(CustomScene, bool)>, String> {
    let name = sanitize_scene_string(&read_str(obj, "name"), SCENE_NAME_MAX_CHARS);
    let description =
        sanitize_scene_string(&read_str(obj, "description"), SCENE_DESCRIPTION_MAX_CHARS);
    let prompt_raw = {
        let camel = read_str(obj, "promptTemplate");
        if camel.is_empty() {
            read_str(obj, "prompt_template")
        } else {
            camel
        }
    };
    let prompt_template = sanitize_scene_string(&prompt_raw, SCENE_PROMPT_MAX_CHARS);
    if name.is_empty() || prompt_template.is_empty() {
        return Ok(None);
    }

    let imported_id = sanitize_scene_string(&read_str(obj, "id"), SCENE_ID_MAX_CHARS);
    let (id, renamed_conflict) = if !imported_id.is_empty() && !used_ids.contains(&imported_id) {
        (imported_id, false)
    } else {
        let mut generated = None;
        for _ in 0..MAX_SCENES {
            let candidate = sanitize_scene_string(&create_id(), SCENE_ID_MAX_CHARS);
            if !candidate.is_empty() && !used_ids.contains(&candidate) {
                generated = Some(candidate);
                break;
            }
        }
        let Some(new_id) = generated else {
            return Err("Could not generate a unique scene ID".to_string());
        };
        (new_id, !imported_id.is_empty())
    };

    let timestamp = now_iso();
    let created_raw = {
        let camel = read_str(obj, "createdAt");
        if camel.is_empty() {
            read_str(obj, "created_at")
        } else {
            camel
        }
    };
    let created_at = {
        let s = sanitize_scene_string(&created_raw, SCENE_ID_MAX_CHARS);
        if s.is_empty() {
            timestamp.clone()
        } else {
            s
        }
    };
    let updated_raw = {
        let camel = read_str(obj, "updatedAt");
        if camel.is_empty() {
            read_str(obj, "updated_at")
        } else {
            camel
        }
    };
    let updated_at = {
        let s = sanitize_scene_string(&updated_raw, SCENE_ID_MAX_CHARS);
        if s.is_empty() {
            timestamp
        } else {
            s
        }
    };

    Ok(Some((
        CustomScene {
            id,
            name,
            description,
            prompt_template,
            created_at,
            updated_at,
        },
        renamed_conflict,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_and_serialize_roundtrip() {
        let scene = CustomScene {
            id: "c1".into(),
            name: "Standup".into(),
            description: "Daily update".into(),
            prompt_template: "Summarize in 3 bullets.".into(),
            created_at: "2026-01-01T00:00:00Z".into(),
            updated_at: "2026-01-01T00:00:00Z".into(),
        };
        let json =
            serialize_custom_scenes(std::slice::from_ref(&scene), Some("2026-01-02T00:00:00Z"));
        let mut counter = 0;
        let result = import_custom_scenes_json(
            &json,
            &HashSet::new(),
            || {
                counter += 1;
                format!("gen_{counter}")
            },
            || "2026-01-03T00:00:00Z".into(),
        )
        .unwrap();
        assert_eq!(result.scenes, vec![scene]);
        assert_eq!(result.report.renamed_conflicts, 0);
    }

    #[test]
    fn import_renames_conflicting_ids() {
        let json =
            r#"{"version":1,"scenes":[{"id":"dup","name":"My Scene","promptTemplate":"Do x"}]}"#;
        let existing = HashSet::from(["dup".to_string()]);
        let result = import_custom_scenes_json(
            json,
            &existing,
            || "fresh_1".into(),
            || "2026-01-01T00:00:00Z".into(),
        )
        .unwrap();
        assert_eq!(result.scenes[0].id, "fresh_1");
        assert_eq!(result.report.renamed_conflicts, 1);
    }

    #[test]
    fn import_rejects_wrong_version() {
        let err = import_custom_scenes_json(
            r#"{"version":2,"scenes":[]}"#,
            &HashSet::new(),
            || "x".into(),
            || "now".into(),
        )
        .unwrap_err();
        assert!(err.contains("Unsupported"));
    }

    #[test]
    fn reserved_ids_cover_builtin_and_system_scenes() {
        assert!(is_reserved_scene_id("builtin_clean_dictation"));
        assert!(is_reserved_scene_id("system_email"));
        assert!(is_reserved_scene_id("system_prompt_or_code"));
        assert!(!is_reserved_scene_id("system_general"));
        assert!(!is_reserved_scene_id("custom_scene"));
    }

    #[test]
    fn system_scene_lookup_matches_family() {
        assert_eq!(
            system_scene_id_for_family("work_chat"),
            Some("system_work_chat")
        );
        assert_eq!(system_scene_id_for_family("general"), None);
        assert!(system_scene_prompt("system_email")
            .unwrap()
            .contains("Email system mode"));
        assert!(builtin_scene_prompt("builtin_meeting_notes")
            .unwrap()
            .contains("meeting notes"));
    }
}
